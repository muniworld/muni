# World protocol, version 1

A world is a program that carries out what an agent decides and tells it what is sensed afterwards: a physics simulator, a building, a pump, a machine. Like an [engine](engine-protocol.md), it reads and writes one JSON object per line on its standard input and output.

```bash
muni run examples/room.muni --simulator "python3 bridges/room.py"
```

## Messages

The runtime greets the world once, and the world answers with the first values:

```json
{"type":"hello","protocol":1,"agent":"Room","tick":600,"senses":[{"name":"office.temperature","unit":"degC","low":-30,"high":60}]}
{"type":"hello","protocol":1,"name":"my-simulator","values":{"office.temperature":21}}
```

Then each action gets one answer, which repeats its `id`:

```json
{"type":"act","id":1,"action":"warm","args":{"by":0.5},"expected":{"office.temperature":0.5}}
{"type":"values","id":1,"values":{"office.temperature":21.4}}
```

| Field | Meaning |
| :--- | :--- |
| `tick` | The length of a tick in seconds. Missing if the agent does not declare one |
| `senses` | What the agent wants to know, with the unit that `values` and `expected` use, and the declared range |
| `args` | The parameters of the action, in the unit that values of their [type](language.md#numbers-units-and-types) are shown in |
| `expected` | How the action is declared to change what is sensed. Often this is all that a simulator needs. If the change depends on something whose sensor is [`late`](language.md#quantities), it is worked out for the middle of what can be there, so a simulator should work it out itself |
| `values` | What is sensed after the action was carried out and one tick has passed |

The members of a [team](language.md#teams) act at the same time, so they share one message. Its names say which member is meant, and `expected` already adds up what they do to the same thing:

```json
{"type":"act","id":1,"action":"left.come_closer + right.stay","args":{"left.by":0.2},"expected":{"left.gap":-0.2}}
```

If something is wrong the world answers `{"type":"error","message":"..."}`, which stops it.

## Rules

- Do what was asked, then let one tick pass, then measure. The answer must describe the world and not the wish: if a motor was too weak, say where it got to.
- Leave out a value that could not be measured. It counts as a sensor that failed.
- A world that exits, sends something else or takes longer than the limit is stopped, and every sensor counts as failed.
- Fields that are not listed here may be added later, so ignore the ones you do not know. [RFC 0004](../rfcs/0004-versions-and-compatibility.md) applies here as well.
- Write diagnostics to standard error.

## What a run tells you

The proof holds as long as the world behaves as declared. A simulator that does not copy your declarations is how you find out whether it does. Each reading is compared with what the assumptions allow. `ASSUMPTION BROKEN` means that a `drift` is too small, or that an action does not have its stated effect.

Values are rounded to nine decimals. If a `drift` has no room for measurement errors, even those will break it. Write how far a reading can be off with `give or take`, and it has room for them.

[`bridges/`](../bridges/) has a helper for Python and two worlds to start from. In Rust, implement `World` from [`interfaces/`](../interfaces/).
