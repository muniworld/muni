# RFC 0015: What a reading says

Status: accepted in part. `give or take` and `is sensed` are implemented in the version after 0.3.3. What the record says about influence (the second part of the proposal) is not accepted and not implemented.

## Problem

Nothing is known to a hundred percent. A thermometer that shows 20 degrees says "about 20 degrees". Most of the time the small rest does not matter. But sometimes it decides everything: the scale tips at one point, and the last percent is what tips it. So the question is not only how large an uncertainty is, but **how much influence it has: what could it change?**

Muni treats a reading as if it were the thing itself. That shows in three places.

**1. A promise is about the reading, not about the world.** This robot is proved to stay 50 cm away:

```muni
sense gap: length in 0m..5m drift 3cm
action walk(v: speed in -1m/s..1m/s) requires gap - v * tick >= 53cm { gap -= v * tick }
invariant far { assert gap >= 50cm }
```

If its sensor shows 2 cm too much, it comes as near as 48 cm. The proof is right and every reading is at least 50 cm, but the person is nearer. In a simulation of 20,000 ticks this was so in 13,277 of them. The runtime reported one broken assumption, at the moment when the error began, and nothing after that.

**2. At a limit, the error decides.** An arm holds a person who leans by 30% or more:

| The person really leans by | The arm holds | It changes its mind, in 1,000 ticks |
| :--- | :--- | :--- |
| 27% | never | 0 times |
| 29% | 26% of the time | 382 times |
| 30% | 52% of the time | 474 times |
| 31% | 77% of the time | 357 times |
| 33% | 99% of the time | once |

The readings were off by up to 2%. At 27% and at 33% that means nothing. Near 30% it is the only thing that matters, and nobody is told.

The influence can also be proportional. We looked at a robot that walks beside a person and lends an arm, in 36,000 simulated ticks. At each of them we asked what it would have done with a reading at either end of its error:

| Uncertain reading | Error | Ticks in which it changed nothing | Ticks in which it changed a lot |
| :--- | :--- | :--- | :--- |
| How far the person leans | 5% | 100% | 0% |
| The distance to the person | 0.5 cm | 26% | 0%, but the speed by 2 cm/s on average |
| A guess how much the person hesitates | 15% | 91% | 9% |
| A guess how tired the person is | 15% | 99.6% | 0.4% |

"A lot" is 5 N or 0.1 m/s. The size of the error does not tell its influence. The error in how far somebody leans changed nothing, because in this simulator nobody leans by about 30%: they stand or they stumble.

**3. A reading that is missing cannot be asked about.** When an assumption is broken, only the fallback runs. A robot that lends an arm should go on holding if only its wheels do not do what they should, but not if a reading is missing. [RFC 0009](0009-fallbacks-that-fit-the-situation.md) left this open.

### What works today

- **Room for the error, by hand.** Somebody adds 2 cm to the invariant and twice 2 cm to the `drift`, because one reading can be too high and the next one too low. Then `requires` needs 59 cm instead of 53 cm. That is safe, and it is more than necessary: 55 cm are enough. And nothing in the program says which part of a number is for the error.
- **Two limits.** "Hold from 30%, let go below 25%, otherwise stay as it is" changes its mind once instead of 474 times. This needs nothing new and belongs in the manual. It does not take the decision away from the last percent: somebody who leans by 29% is held from the first reading above 30% on.
- **A condition that is always true.** A condition about a missing reading counts as false, so `requires gap >= 0m` asks whether there is one. It works, but it looks like a leftover. Whoever tidies up removes it, the program is still proved, and the robot acts although it has no reading. Nothing warns.
- **Saying what a reading is measured against.** Even a perfect reading says little without that. If a robot stands on a board that is tilted back by 10 degrees and leans forward by 10 degrees against the board, it is upright. Its ankle only knows the board:

  ```muni
  sense ankle: angle in -40deg..40deg drift 0deg
  sense board: angle in -15deg..15deg drift 1deg

  invariant upright {
    assert ankle + board <= 8deg
    assert ankle + board >= -8deg
  }
  ```

  With `assert ankle <= 8deg` instead, the program is proved as well, and in a simulation it stood at a right angle to the board and 10 degrees off against gravity, without any alarm. With the sum it was upright. If a third sensor measures the body against gravity, a `relation` connects all three, as in `assume ankle + board - body <= 1deg`. When the sensor of the board slowly went wrong by 5 degrees, the program without the third sensor leaned by 5 degrees and noticed nothing. The one with the `relation` raised an alarm as soon as the sensor was off by 2 degrees, although it could not say which of the three was wrong. No view is the right one by itself, but they have to fit together. So this needs no new syntax, only an example.

## Proposal

**1. `give or take` says how far a reading can be off.**

```muni
sense gap: length in 0m..5m give or take 2cm drift 3cm
```

- **Promises are about what is really there.** An `invariant` has to hold for every distance that fits the reading. So do `drift`, `relation` and the effects of an action: they say how the real distance changes.
- **Decisions use the reading**, because there is nothing else. That is `when`, `requires`, `start`, `prefer` and the amounts after `intend`.
- With this line, the robot above is rejected with 53 cm and with 54 cm, and proved with 55 cm: 50 cm, 3 cm for the drift and 2 cm for the error.
- The error can be another one at every tick. So the runtime lets a reading move by the `drift` and twice the error before it reports a broken assumption.
- Without `give or take` everything stays as it is. It is a promise by whoever writes the program, like `drift`, and no proof can check it.

**2. The runtime can say how much influence the uncertainty had.** *(Not accepted.)*

If somebody asks for it, the runtime repeats each decision with every reading at both ends of its error, and the record names the readings that would have changed it:

```text
lean = 30.4%, give or take 2% -> hold   could have been: let_go (lean)
gap = 1.2m, give or take 2cm  -> walk(v=0.8m/s)   could have been: 0.72m/s..0.88m/s (gap)
```

- The first line is a scale that tips, and the second is an influence in proportion. Both can be seen.
- It changes nothing that the agent does. It was proved that every one of these answers is safe. But whoever looks at the record, or decides which sensor to improve, can see where the last percent decided.
- Only readings that the assumptions allow are tried. Otherwise it would show what happens when an assumption is broken.
- It looks at one reading at a time and at both ends. Two small errors that only tip the scale together are not found. If a decision is only remembered and has its effect later, the later effect is not shown.
- It costs two more decisions for each reading, so it is off unless somebody asks.

**3. `is sensed` asks whether there is a reading.**

```muni
reflex hold_firmly requires lean >= 30% and everything is sensed { ... }
fallback hold_firmly else keep
```

- `gap is sensed` is true if a reading came at this tick and lies in its range. `everything is sensed` asks for all readings, in a team those of all members.
- It does not say that the reading is right. An earlier draft said `is known`, and that promised too much.
- It can only stand in the `requires` of a `reflex`. Anything else does not run while a reading is missing, so there it is an error that says so.
- What should happen without a reading stands after `else`. So the last reflex of a `fallback` line cannot ask: it also runs when its `requires` is false.
- A reflex that comes after one with `is sensed` gets no warning that it can never have its turn.
- Members of a team that link a sensor get the same reading, so they have to write the same `give or take`.

None of the new words is reserved. Each of the three forms is an error today, so no existing program changes its meaning.

## Why this is safe

**`give or take`** makes promises stronger. The proof gets two quantities instead of one, what is there and what is read, and the sentence that they differ by at most the error. That is linear, like a `relation`, so the kernel does not change. New and trusted is the step that decides where a program means which of the two. A mistake there could prove too much, so it needs planted mistakes: an error that is ignored, that only goes in one direction, or that is used for the wrong quantity.

**What the record says about influence** is worked out beside the decision and changes nothing.

**`is sensed`** is not used by any proof. Proofs are about ticks in which every reading is there, so the condition counts as true and never helps. The reflex has to keep every invariant without it, and some reflex of each `fallback` line still has to be allowed.

What stays as it is: if a sensor is off by more than it was said to be, nothing is promised. Saying how far it can be off does not make that certain either.

## What was tried

Before anything was implemented:

- All three forms were errors, so they were free to get a meaning.
- The proof for `give or take` was written by hand, with a `relation` between what is there and what is read. The compiler rejected it with 54 cm and proved it with 55 cm. Such a program cannot run outside of a simulator, because nobody can sense what is really there. That is what the new words are for.
- In 20 simulated walks of 1,000 ticks, with a reading that can be off by up to 2 cm:

| | Nearest, really | Ticks nearer than 50 cm | Average distance |
| :--- | :--- | :--- | :--- |
| The error is ignored, always 2 cm too much | 48.0 cm | 13,277 | 49.5 cm |
| The error is ignored, changing | 48.0 cm | 3,523 | 57.9 cm |
| Room by hand, changing | 54.0 cm | 0 | 57.5 cm |
| As proposed, always 2 cm too much | 50.0 cm | 0 | 51.5 cm |
| As proposed, changing | 50.0 cm | 0 | 53.5 cm |

- With a changing error, the program that ignores it also raised an alarm in 7,263 of 20,000 ticks, because its readings moved more than the `drift` allows. The other two raised none.
- The influence of each reading, in the table at the top, was worked out the same way as proposed, with a copy of the whole team for each question: 2 walks of five minutes in each of 6 situations.
- The robot on the tilted board was simulated as described.
- The condition that is always true was measured with the robot that lends an arm: with weak brakes it caught 66% of the stumbles instead of 28%, and it broke no rule when readings were missing.

With the implementation:

- The compiler rejects the robot with 54 cm and proves it with 55 cm, as worked out by hand.
- 500 random programs with two sensors that can be off, a relation, a `drift` that depends on the situation, and amounts and fallbacks that use the readings. Those that were proved ran in 20 worlds each, which keep what is there apart from what they show and share no code with the runtime. No promise was broken about what is there, and there was no false alarm. The same was done with 200 teams.
- This found one mistake on the way: a quantity that stops at the end of its range can still be read a little away from it, and the runtime called that a broken assumption.
- [`examples/balance.muni`](../examples/balance.muni) is the robot on the tilting board, with errors, a third sensor and `is sensed`.

## Alternatives

- **Only describe it in the manual**: room by hand, two limits, and the condition that is always true. It costs nothing. But the room is larger than needed, and what the numbers are for stays hidden.
- **Probabilities**, as in "with 99% certainty". It sounds closer to the truth. But a promise that holds in 99% of all ticks is broken every few seconds, and the 1% is exactly where it matters. A bound says less about what is likely and more about what can happen.
- **Take the careful side by itself when it is close.** The compiler cannot know which side that is. Holding somebody who does not need it and letting go of somebody who does are both mistakes. The author can say it, with two limits or a `requires` that leaves room.
- **Other words.** `off by 2cm` sounds as if it were always wrong. `within 2cm` sounds like a range. `error 2cm` sounds like a fault. For `is sensed`: `is known` promises too much, and `is there` is about the thing and not about the reading.

## Open questions

- **Should the error be able to depend on the situation**, like `drift`? Many sensors are worse the further away something is.
- **Should a rule be able to ask whether an uncertainty could tip its decision**, for example to look again before it acts?
