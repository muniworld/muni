# Experience, version 1

`muni run --experience <file>` writes down what was done and what came of it. The file grows from run to run, so experience can pile up. This page says what is in it. [RFC 0016](../rfcs/0016-what-was-done-and-what-came-of-it.md) says why.

Each line is one JSON object:

```json
{"from":"simulator","agent":"Follower","situation":{"distance(self, human)":2.75,"human.hand":0.5},"suggestion":[{"action":"walk","verdict":"ran"},{"action":"walk","verdict":"outranked"}],"did":{"action":"walk","args":{"pace":1.2},"fallback":false},"noticed":[],"result":{"situation":{"distance(self, human)":2.75,"human.hand":0.5},"noticed":[],"goal_gap":0.35,"kept":true},"times":4}
```

| Field | Meaning |
| :--- | :--- |
| `from` | `device` or `simulator` |
| `agent` | The agent, or the team |
| `situation` | The value of every quantity when the decision was made, in base units. `null` if no reading came. In a team the member comes first, as in `left.draw` |
| `suggestion` | What the intuition layer and the rules suggested, the surest first, and what became of it: `ran`, `outranked`, `not_safe_now` or `held_back` |
| `did` | The action that ran, its amounts, and whether it was the fallback. In a team this is one entry for each member, by its name |
| `noticed` | What the runtime reported as broken in this situation |
| `result` | One tick later: the `situation` then, what was `noticed`, how far the goals were from being met, and whether every invariant was `kept` |
| `times` | How often exactly this happened |

There is no field for a cause. It would be a guess, and the others are what happened.

## What is counted together

- Two moments are the same only if the situation, the act **and the result** are. The same act can end well or badly, and then there are two lines.
- Readings are hardly ever equal to the last digit. So every value and amount is rounded to a twentieth of its range, or to what stands after `give or take` if that is more. `goal_gap` is rounded up, so 0 always means that every goal was met.
- **If an assumption or an invariant was broken, before or after, the line is not rounded and stands alone.** It cannot get lost in a large number.
- The last tick of a run is missing, because nobody knows what came of it.

## Using it

- **Look at `times` before you believe a line.** What happened three times says little about the next time.
- Keep one file for each program. If its ranges change, the steps do too.
- Lines that are not like the one above are kept as they are. A test can write there which fault it put in, for example. Fields that are not listed here may be added later, so ignore the ones you do not know.
- **The runtime never reads this file.** A decision depends on the present, and two runs of one program stay the same. Whoever builds an [engine](engine-protocol.md) can learn from the file between two runs. That changes what the engine suggests, and never what is allowed.
- Experience does not prove anything. A `drift` that was never exceeded is still an assumption.

**These files can say a lot about people**: when somebody is at home, tired or in a hurry. Nothing is written unless you ask for it, and it stays in the file that you name. Ask the people it is about, and delete what you do not need.

In Rust, `Experiences` from [`runtime/`](../runtime/) does all of this, and `Experience` from [`interfaces/`](../interfaces/) is one line.
