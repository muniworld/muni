# Guarantees and limits

## The guarantee

Suppose `muni check` accepts a program, and suppose that while it runs:

- each `sense` quantity and its reading are within the declared range, and they differ by at most what stands after `give or take`, or not at all without it,
- a sensor with `late` shows a mixture of what was there before, which is on average no older than that, and before the start only the `drift` moved it,
- between ticks each quantity changes by the action's stated effect plus at most its `drift`, in the directions and situations that it limits, and a sensor at the end of its range stays there,
- every `relation` is true at every tick,
- exactly one action or reflex runs per tick.

Then every `invariant` and every range of a `var` is true at every tick, for every possible behavior of the intuition layer. It is true of what is really there, and not only of what the sensors show. Where an invariant says `last`, it means the values on which the action one tick earlier was decided, and at the start those of the start.

The proof is by induction. The invariants hold at the start. Each action keeps them whenever its `requires` is true, for every value of its parameters, and in every situation there is a fallback whose `requires` is true. An invariant with `last` is proved after every action like the others, but no other proof relies on it. Assumptions that contradict each other would prove anything. So it is also proved that every action, and every combination of actions in a team, leaves at least one next moment in which all relations are true. The runtime only runs an action when its `requires` is true of the readings. If a reading can be off, the proof covers every real value that fits it. If a sensor is late, the `requires` has to be true of everything that can still be there. For a team, the step is one action of every member, in every combination.

## What happens when an assumption is broken

The runtime compares every reading with what the assumptions allow. If readings can be off, it reports only what no real values could explain, so a sensor that is worse than declared can go unnoticed. If a reading is missing, unless its sensor is `late`, or if it is outside, or if a `relation` is not true, the tick is marked with the reason, every suggestion is held back, and the fallback runs. The same happens while an invariant is false. In a team this holds back every member, because they are proved together. If the fallback has an order, the last reflex runs when no other one is allowed, so put there what is best when nothing is known. The fallback also has to lead back. Suppose that a robot drives backwards, and its fallback knows how to brake but not how to stop going backwards. Once the wheels do not do quite what they were told, only the fallback may run, and the robot may back away for ever. So for every `var` that describes a movement, let the fallback try first to bring it to rest. All of this is a best effort: outside its assumptions the proof says nothing.

## What you have to trust

- **Your declarations.** A `drift`, a `give or take` or a `late` that is too small, a `relation` that is not true, a phase that is not the real one, or an effect that the robot does not have, makes the proof meaningless. Invariants say only what you wrote. Parts of the standard library declare things too, such as how fast someone can come closer, and you choose those numbers.
- **The kernel** (`compiler/src/proof/kernel.rs`) and the exact arithmetic below it. The prover is not trusted, since the kernel checks its output.
- **The step from program to proof** (`compiler/src/proof/mod.rs`), the parser, the copying of parts (`compiler/src/parts.rs`), the straight lines for `size` (`compiler/src/waves.rs`), the type checker, and the part of the runtime that works out what can still be there (`runtime/src/late.rs`). If these misread a program, the wrong statement is proved. Tests compare them with simulated runs of random programs in a worst-case world, which is evidence and not a proof. To see whether the tests would notice, [`planted/`](../planted/planted.py) puts known mistakes into this code, one at a time, and every one of them has to make a test fail.
- **The runtime** that picks and carries out actions, and the Rust compiler that builds all of this.

The intuition layer is not trusted. It can return nonsense, crash or hang. An engine in a separate process that takes too long is stopped.

## When a proof says little

A program can be proved and still not mean what you think. The compiler warns when it sees one of these:

| Warning | Why it matters |
| :--- | :--- |
| `x >= 1m` is assumed here and not proved | The range of a sensor is an assumption. If the range starts at `1m`, the invariant holds no action back. Make the range as wide as what could really happen |
| the relations already say an invariant | A relation is assumed, so nothing about this invariant was proved |
| an invariant never has to hold | Its `when` contradicts the declared ranges |
| an action or a rule can never run | Its conditions contradict each other, an invariant or a range |
| a reflex can never have its turn | In its `fallback` line, one that is always allowed comes before it |
| a goal can never be reached | It contradicts an invariant or a range |
| an agent can get stuck | There is a situation in which every action lacks something, and the fallback never leads out of it. Only the fallback runs from then on |

No warning does not mean that a program is useful, and an agent can get stuck in ways that the compiler does not find. These are the cases that can be found for certain.

## What is not covered

- **Time.** Muni does not prove that a tick finishes in time.
- **What no sensor shows.** A promise holds as far as the declared errors are true, and nobody can prove those. If all sensors that a `relation` connects are wrong by the same amount, the runtime cannot notice.
- **Between ticks.** Invariants are about the moments when the agent reads its sensors.
- **Longer stretches of time.** With `last` an invariant can compare two ticks that follow each other. A promise about three or more needs a `var` that the actions keep up to date, and the proof does not know what that `var` is meant to stand for.
- **Liveness.** A program that always falls back is safe and useless. The compiler finds one simple way to get there and warns. `goal` measures progress but proves nothing.
- **Agents outside a team.** A [team](language.md#teams) is proved together. Any other agent is part of the environment, and must be covered by `drift`.
- **Members of a team that do not keep time together.** The proof assumes that they sense the same moment and act in the same tick. If they run on different machines, something has to make sure of that.
- **Nonlinear facts.** Products of two changing values are rejected. The one exception is the `size` of waves, which is proved with straight lines that are a little too careful.
- **Waves of different frequencies.** `size` is about waves that share one frequency. If they do not, their phase keeps changing, and it has to be sensed or left out.
- **Very large proofs.** The prover gives up at a limit and reports the claim as not proved. It never guesses.

A `var` that needs more and more digits, as in `x = x * 0.9`, is moved to a neighbour with nine decimals, but only if every range and invariant stays true ([RFC 0008](../rfcs/0008-short-numbers.md)). If a number still becomes too long or too large to represent, the agent stops with an error. A robot needs its own safe behavior for when its controller stops.

Muni has not been audited. Do not rely on it to keep people safe.
