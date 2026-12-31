# What is Muni?

**Muni is a programming language for AI that acts in the real world.** An AI, such as a language model, suggests what an agent does. A proof shows, before the program ever runs, that no suggestion can break the rules that the program declares. It is free and open source under the MIT license.

"Intuition suggests. Proof decides." is the idea in four words. The AI is allowed to be wrong. If a suggestion is not provably safe at that moment, the agent does something that is.

[Try it in your browser](../README.md#try-it) · [Read the manual](../spec/language.md) · [See the examples](../examples/) · [한국어](ko.md)

## An example

A robot that may come closer to a person, but never closer than 1 m:

```muni
agent Greeter {
  state: observed.seeing
  intent: aligned.gentle

  // The person can move up to 10cm per tick on their own.
  sense distance(self, human): length in 0m..5m drift 10cm
  start when distance(self, human) >= 1m

  reflex step_back { distance(self, human) += 15cm }

  action come_closer(step: length in 0cm..20cm)
    requires distance(self, human) >= 1.3m
  {
    distance(self, human) -= step
  }

  fallback step_back

  perceive space {
    when distance(self, human) is sensed with "wide open" {
      intend gently.come_closer()
    }
  }

  invariant personal_space {
    assert distance(self, human) >= 1m
  }
}
```

`muni check` proves this in about a millisecond. Change `1.3m` to `1.2m`, and it is rejected with a situation in which the robot would come too close.

## How it works

1. You declare what the agent senses, how fast each quantity can change by itself, and what each action does.
2. You write what must never happen, as an `invariant`.
3. The compiler proves by induction that every action the AI could pick keeps every invariant, and that a safe fallback is always available. A kernel of about 100 lines checks the proof again with exact fractions.
4. While the program runs, the AI reads cues such as "subtle hesitation" and suggests actions. The runtime runs a suggestion only if its condition is true, and the fallback otherwise.

## What it is for

Muni is not only for robots. Its examples include a gripper that never presses a fragile thing with more than 5 N, a heat pump that keeps a room between 18 and 26 °C, a home battery that never sells its reserve for a power cut, two car chargers that never draw more than 24 A together, and a rainwater tank that never overflows. [All examples](../examples/) can be run and changed.

## How it differs from other ways

| Way | What it gives you | What it leaves open |
| :--- | :--- | :--- |
| Telling the model to be careful, in a prompt | Usually good behavior | Nothing stops the one bad answer |
| Testing or simulation | Evidence for the cases that were tried | The cases that were not |
| A hand-written check before each action | A bad action is blocked | Whether the check itself is right, and whether a safe action is left afterwards |
| Muni | A proof for every suggestion, and for the fallback | Whether the world behaves as you declared |

They go well together. A [simulator](../spec/world-protocol.md) can test the declarations that a proof relies on.

## What it does not promise

The proof holds as long as the world behaves as declared: sensors stay within their range and `drift`, and actions have their stated effect. The runtime checks this on every reading and says when it is broken, but then the proof no longer covers that moment.

**Muni is a research prototype. It has not been audited and must not be relied on to keep people safe.** [Guarantees and limits](../spec/guarantees.md) lists what you have to trust.

## Facts

| | |
| :--- | :--- |
| Kind | Programming language, with a compiler, a runtime and a language server |
| File ending | `.muni` |
| Version | VERSION, experimental |
| First published | December 2026 |
| Written in | Rust. The compiler has no dependencies |
| Runs on | Linux, macOS and Windows, and in the browser as WebAssembly |
| Works with | Any AI model, through [lines of JSON](../spec/engine-protocol.md) |
| License | MIT |
| Source | [github.com/muniworld/muni](https://github.com/muniworld/muni) |

The name is an old Indian word for a sage who keeps silent. This Muni has nothing to do with the public transport of San Francisco, with municipal bonds, or with the packages called `muni` on npm and PyPI. Mun is a different programming language.

## Start

Install the `muni` command on Linux or macOS. For Windows, see [muni-cli](https://github.com/muniworld/muni-cli#install).

```bash
curl -fsSL https://raw.githubusercontent.com/muniworld/muni-cli/main/install.sh | sh
```

If an AI writes the program for you, give it [the guide for coding AIs](../spec/writing-muni.md).
