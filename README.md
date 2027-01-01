<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
  <img src="assets/logo.svg" alt="Muni" width="300">
</picture>

### Intuition suggests. Proof decides.

**Muni is a small programming language for AI that acts in the real world, near people.**

**As Rust guards memory, Muni guards what an AI does.** Both find the mistake before anything runs. Muni's proof holds as long as the world behaves as you [declared](#what-is-and-is-not-guaranteed).

[![CI](https://github.com/muniworld/muni/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/muniworld/muni/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-2b2a63)](LICENSE)
[![Status: experimental](https://img.shields.io/badge/status-experimental-e4442b)](spec/guarantees.md)
[![Contributions welcome](https://img.shields.io/badge/contributions-welcome-00794a)](CONTRIBUTING.md)
[![Good first issues](https://img.shields.io/github/issues/muniworld/muni/good%20first%20issue?label=good%20first%20issues&color=00794a)](https://github.com/muniworld/muni/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)

**English** · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md) · [Español](README.es.md) · [ไทย](README.th.md) · [Türkçe](README.tr.md)

[**muniworld.org**](https://muniworld.org/) · [Playground](https://muniworld.org/playground/) · [Install](#try-it) · [Examples](#what-people-can-build) · [Language](spec/language.md) · [Contribute](CONTRIBUTING.md) · [The story](docs/story.md)

</div>

![A robot that must stay 0.8 m away from people is proved. After changing one number, Muni rejects it and shows the situation in which it would come too close.](assets/demo.gif)

You would like an AI to notice that someone hesitates, and to act on it. You would not like to bet anyone's safety on whether it guessed right.

With Muni you do not have to. You write down what an agent senses, what it may do, and what must never happen. Then:

- An **intuition layer** reads cues such as "subtle hesitation" and suggests what to do. It can be a lookup table or a large model, and **it is allowed to be wrong**.
- A **proof core** shows, before the program ever runs, that no suggestion can break your rules. It takes a few milliseconds.

If a suggestion is not provably safe at that moment, the agent does something that is.

```mermaid
flowchart LR
  W([The world]) -- cues --> I[Intuition<br/>may be wrong]
  I -- suggests --> P{Provably safe<br/>right now?}
  P -- yes --> A[Do it]
  P -- no --> F[Do the<br/>safe fallback]
  A --> W
  F --> W
```

## The story behind it

A village has no bridge, only forty-two stepping stones. A child called Sori can hear how people feel, and is sometimes wrong. An old man called Muni hardly ever speaks, and knocks on every stone before anyone steps on one.

| In the story | In Muni |
| :--- | :--- |
| Sori, who reads people and may be wrong | The intuition layer |
| Knocking on every stone before the first step | The proof |
| The rope at the willow, pulled once every day | The fallback |
| The staff, held out to anyone who doubts | The kernel, which anyone can check again |

[Read the story](docs/story.md). It takes five minutes, in English, 한국어, 日本語, 简体中文 or Español.

## Try it

**[Open the playground](https://muniworld.org/playground/)** and change a program in your browser. There is nothing to install, and nothing you write is sent anywhere.

To use Muni on your own computer, install the `muni` command on Linux or macOS:

```bash
curl -fsSL https://raw.githubusercontent.com/muniworld/muni-cli/main/install.sh | sh
```

For Windows, or to build it with Rust, see [muni-cli](https://github.com/muniworld/muni-cli#install).

```bash
muni new greeter.muni
```

```bash
muni run greeter.muni --world worst
```

`--world worst` simulates a person who always moves in the least convenient way. Now change `1.3m` to `1.2m` in the file and run it again: Muni refuses, and shows you when it would go wrong.

If an AI writes programs for you, give it [the guide for coding AIs](spec/writing-muni.md). It fits on one page and lists the usual mistakes.

## What people can build

Muni is not only for robots. Each of these is a complete program that you can run and change:

| Example | What is proved, whatever the AI suggests |
| :--- | :--- |
| [A robot near a person](examples/observer.muni) | It never comes closer than 0.8 m |
| [A robot that walks with somebody](examples/follower.muni) | It never comes closer than 0.5 m, and otherwise walks as fast as that allows |
| [A robot on a tilting board](examples/balance.muni) | It never leans more than 7 degrees, although none of its sensors is exact |
| [A chip that computes](examples/chip.muni) | It never gets hotter than 85 °C, although its thermometer is seconds behind |
| [A gripper](examples/gripper.muni) | It holds fragile things with at most 5 N |
| [A shared room](examples/room.muni) | It stays between 18 and 25 °C, while people's comfort decides the rest |
| [A heat pump](examples/heat_pump.muni) | The room stays between 18 and 26 °C, although the compressor always gets its rest |
| [A kettle](examples/kettle.muni) | It never boils over, by either of two thermometers that disagree a little |
| [Two fans on one bed](examples/fans.muni) | They never shake it with more than 4 N, because they run fast only when they cancel each other |
| [A home battery](examples/battery.muni) | The reserve for a power cut is never sold |
| [Two car chargers on one fuse](examples/garage.muni) | Together they never draw more than 24 A |
| [A rainwater tank](examples/tank.muni) | It never overflows, and the pump never runs dry |
| [A cart with real physics](examples/cart.muni) | The same proof, tested in the MuJoCo physics engine |

Do you know a system that belongs here? [Tell us about it](https://github.com/muniworld/muni/issues/new?template=example.yml), even if you do not write code.

## A closer look

This is a shortened version of [`examples/observer.muni`](examples/observer.muni).

```muni
agent Observer {
  state: observed.seeing
  intent: aligned.careful

  // What the robot senses, and how fast it can change on its own.
  sense distance(self, human): length in 0m..5m drift 0.15m
  sense human.stress: ratio in 0..1 drift 0.1

  start when distance(self, human) >= 1m

  // The one response that is safe in every situation.
  reflex retreat {
    distance(self, human) += 0.2m
  }

  action yield_space(step: length in 0.15m..0.4m): aligned.gentle {
    distance(self, human) += step
  }

  action approach(step: length in 0m..0.3m): aligned.exploring
    requires distance(self, human) >= 1.25m
  {
    distance(self, human) -= step
  }

  fallback retreat

  // Intuition: suggestions, from nuance and context.
  perceive environment {
    when human.stress is sensed with "subtle hesitation" {
      intend gently.yield_space()
    }
    when human.stress <= 0.2 {
      intend calmly.approach()
    }
  }

  // Proof: what holds at every tick, whatever is suggested.
  invariant safe_boundary {
    assert distance(self, human) >= 0.8m
  }
}
```

Change `1.25m` to `1.2m`, and the program is rejected with a situation in which it would fail:

```text
error: cannot prove that `distance(self, human) >= 0.8m` holds after `approach`
   = counterexample: distance(self, human) = 1.20625m, step = 0.2875m, ...
```

## Key ideas

**Intent is part of the type system.** Every state belongs to one of four domains, and the compiler enforces what each may do.

| Domain | Meaning | Rule |
| :--- | :--- | :--- |
| `risk` | Something is off | Can be reported, but never declared as an intent. While it is reported, only reflexes run |
| `aligned` | Constructive, goal-directed behavior | The only domain an `action` or an agent's intent can have |
| `observed` | What is perceived | Describes the agent's state, never an action |
| `reflex` | A fixed response | Has no parameters, so there is nothing for intuition to choose |

**Manner is safe by construction.** `gently`, `calmly` and `firmly` pick from the lower, middle and upper third of an action's range. The whole range is proved, so nuance changes how an action feels and never whether it is safe.

**Proofs are simple arithmetic.** The prover looks for numbers to multiply your assumptions by so that they add up to a contradiction. A [kernel of about 100 lines](compiler/src/proof/kernel.rs) redoes the multiplication and addition with exact fractions. Only the kernel decides what counts as proved.

**Common behavior is ready to use.** `use std.space.keep_distance(other = human)` adds a proven way of keeping a distance. The [standard library](spec/standard-library.md) is copied into your agent and proved together with it, so you do not have to trust it.

**Agents can share a rule.** Two chargers that each behave well can still blow a fuse together. A [`team`](spec/language.md#teams) proves what holds when all of its members act at the same time, whatever each of them chooses.

**Assumptions can be tested.** A simulator in any language can be [the world of an agent](spec/world-protocol.md). When its physics do not match what you declared, the run says which assumption was broken. It can also [write down](spec/experience.md) what was done and what came of it.

**The vocabulary can grow.** A `symbol` is a pattern that worked often enough to be written down as a plain rule. It goes through the same checks as everything else, so learning cannot weaken a proof.

## What is and is not guaranteed

If `muni check` accepts a program, its invariants hold at every tick **as long as the world behaves as declared**: sensors stay within their range and `drift`, and actions have their stated effect. The runtime checks these assumptions on every reading. When one is broken it says so and runs the fallback, but the proof no longer covers that moment.

Muni is a research prototype. It has not been audited and must not be relied on to keep people safe. [Guarantees and limits](spec/guarantees.md) lists what you have to trust.

## Questions

**Why not just tell a model to be careful?** You can, and it will usually listen. A Muni rule holds for every suggestion, including the ones that nobody tested.

**Do I need to know how to prove things?** No. You write the rule, and the prover does the rest. When it fails you get a concrete situation and not a formula.

**Which models does it work with?** Any. An intuition engine is a program that reads and writes [lines of JSON](spec/engine-protocol.md), in the language of your choice.

**Can I use it in a product?** Not to keep people safe. It is a research prototype, and we would like you to help us find out where it breaks.

## Join in

Muni is young, so one person can still shape it. You do not need to know formal methods, and some of the most useful work is not code:

- **Tell us how words feel.** The [survey](https://muniworld.org/survey/) takes five minutes and needs no knowledge at all. Your first impressions become the numbers that the intuition layer uses.
- **Break it.** Find a program that is proved and still breaks its rule. That is the most valuable report we can get.
- **Bring a system you know**, such as a greenhouse, an elevator or an infusion pump, as an [example](https://github.com/muniworld/muni/issues/new?template=example.yml).
- **Connect something**: a model, a simulator, an editor.
- **Translate** a README, or tell us how a cue such as "subtle hesitation" sounds in your language. [Offer a translation](https://github.com/muniworld/muni/issues/new?template=translation.yml).

[CONTRIBUTING](CONTRIBUTING.md) shows how to start in five minutes. The [good first issues](https://github.com/muniworld/muni/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22) are small, well described tasks to begin with. Questions are welcome too: [SUPPORT](SUPPORT.md) says where to ask. If you like the idea, a star helps others to find it.

## Repository

| Folder | Contents |
| :--- | :--- |
| [`spec/`](spec/language.md) | The language, its standard library, its guarantees, [a guide for coding AIs](spec/writing-muni.md), and the protocols for engines and simulators |
| [`roadmap/`](roadmap/v1.md) | What comes next, and how we know that it is done |
| [`rfcs/`](rfcs/) | Design decisions, and [how to propose one](rfcs/README.md) |
| [`examples/`](examples/) | Programs to start from, including one that is wrong on purpose |
| [`compatibility/`](compatibility/) | The programs of every released version, and a test that they still mean the same |
| [`bridges/`](bridges/) | Simulators as the world of an agent, including one with real physics |
| [`compiler/`](compiler/) | Parser, intent types and proof core, with no dependencies |
| [`interfaces/`](interfaces/) | How to connect a robot, a simulator or your own intuition layer |
| [`playground/`](playground/) | The compiler in a web page, to try programs without installing anything |
| [`site/`](site/) | Turns the manual into web pages |
| [`survey/`](survey/) | The questions about how words feel, and a tool to read the answers |
| [`assets/`](assets/) | The logo and pictures |
| [`runtime/`](runtime/) | Runs proven agents, with a reference intuition layer and a simulated world |

## Roadmap

Muni is meant for every system that acts in the real world, not only for robots. [Version 1](roadmap/v1.md) completes the core. More kinds of quantities, physics simulation, safety across several agents, a playground and ready-made binaries are done. Values that come from many people are still missing, and [five minutes of your time](https://muniworld.org/survey/) help.

## Why the name

*Muni* is an old Indian word for a sage who keeps silent. In the logo, the dot of the **i** has moved and sits quietly on the **m**. [The story](docs/story.md) above is where the language and its name come from.

[![Dawn at a wide river. Stepping stones lead across it, and an old man and a child sit side by side on the bank.](assets/story.svg)](docs/story.md)

Muni was inspired by Rust, by Anthropic's Rattle, and by the runtime-assurance approach of pairing an untrusted controller with a verified one.

## License

[MIT](LICENSE)
