# RFC 0010: Drift in one direction

Status: accepted, implemented in version 0.3.3

## Problem

`drift` says how far a quantity can move by itself in one tick, and it always means both directions:

```muni
sense distance(self, human): length in 0m..5m drift 1.5m/s * tick
```

A person cannot come closer faster than 1.5 m/s, and a robot that keeps its distance relies on that. But nothing relies on how fast they leave. When they step out of the door, the sensor jumps from 2 m to 5 m, the runtime reports a broken assumption, and the agent takes its fallback, although the world has only become safer.

Many quantities are like that:

| Quantity | Limited, because safety depends on it | Free |
| :--- | :--- | :--- |
| Distance to a person | getting smaller | getting larger |
| Power that a house draws | rising, when things are switched on | falling, when they are switched off |
| Water in a tank that must not run over | rising with the rain | falling |
| Load on an arm | rising, when somebody leans on it | falling, when they let go |

Today an author has two bad choices. A true `drift` gives false alarms, and people learn to ignore alarms. A `drift` that is large enough for both directions makes the proof fail, or the agent far too careful.

## Proposal

`drift` can name a direction:

```muni
sense distance(self, human): length in 0m..5m drift down 1.5m/s * tick
sense house.power: power in 0kW..10kW drift up 3.5kW
sense arm.load: force in 0N..50N drift up 5N down 20N
```

- `up` limits how far it can rise in one tick, and `down` how far it can fall. The order does not matter.
- **A direction that is not named has no limit**, apart from the range.
- `drift 10cm` still means both directions.
- Without `drift`, a quantity can still jump anywhere. The difference is that an action cannot have an effect on such a quantity, and it can on one with a limit in one direction.
- Sizes are never negative. For `drift -1m`, the error suggests `down`.

A `link` in a team can use it too, as in `link left.gap = right.gap drift down 0.1m`.

### Forgetting a direction is safe

A missing direction means "anything can happen", and not "nothing happens". So if the proof does need it, the program is rejected, and the counterexample shows why:

```text
error: cannot prove that `distance(self, human) >= 0.8m` holds after `step_back`
   = counterexample: distance(self, human) = 2.9m, distance(self, human) drifts by -2.7m, distance(self, human) becomes 0.4m
   = help: nothing limits how far `distance(self, human)` can fall in one tick. If something does, add `down ...` to its `drift`
```

### Names

`up` and `down` are not reserved. They are directions only after `drift` and in front of a size, so a constant with the name `up` still works, even as `drift up`. No existing program changes its meaning.

### Elsewhere

- **The runtime** reports a broken assumption only for a limited direction.
- **Teams** prove what each member assumes about the others for the limited directions only. If a linked quantity has a free direction, a member that assumes a limit there is rejected.
- **The simulated world** moves up to the end of the range in a free direction, so `--world worst` and `--world random` try that too.
- **The standard library** does not change. See the open questions.

## Why this is safe

A `drift` is an assumption, and the proof uses it as two facts: the change is at most this much, and at least minus that much. With a free direction, one of the two facts is left out. A proof with fewer facts is harder to find, and what it shows is true in more worlds. Nothing that was unprovable becomes provable by leaving out a fact.

The kernel does not change. Three pieces of trusted code do: which of the two facts the proof may use, what members of a team have to prove about each other, and which readings the runtime calls a broken assumption. Each gets tests and [planted mistakes](../planted/), above all a direction without a limit that is treated as one that never moves.

What an author writes stays an assumption about the world. A direction should be left free because the proof does not need it, and not because it is unlikely to matter.

## What was tried

This was measured with a prototype, before the RFC was accepted.

- All tests pass without a change, including the [programs of earlier versions](../compatibility/).
- A robot follows a person for an hour. Every ten seconds the person steps out of its view. With `drift 1.5m/s * tick` the runtime reported 359 broken assumptions in 36,000 ticks. With `drift down 1.5m/s * tick` it reported none, and the invariant held in both.
- 12,000 random programs with limits in one or both directions: 1,848 were accepted, 685 of them with a free direction. Each ran 12 times against a simulator that was written separately and goes as far as the declaration allows. No invariant broke. With a mistake planted in the prototype, a free direction downwards that counts as standing still, the same test failed.

## Alternatives

- **A range of changes**, as in `drift -20cm..10cm`. It is short and exact, but a free direction needs yet another sign, and the minus is easy to overlook.
- **`rises 3.5kW` and `falls 20N` instead of `drift`.** They read well, but they would be two more reserved words, and two ways to say what `drift` says.
- **An unnamed direction stands still.** Then `drift up 3.5kW` would promise that the power never falls. That is almost never meant, and forgetting it would make a proof easier instead of harder.
- **No alarm if the change made things safer**, without new syntax. The runtime would have to know what "safer" is for every invariant, and the proof would still use a fact that was not true.
- **Sense the quantity without `drift`.** Then no action can have an effect on it, and nothing about its next value can be proved.

## Open questions

- **Should the parts of the standard library leave a direction free?** `keep_distance` needs only the fall of the distance, and would raise fewer false alarms. The examples are still proved with that change. But a program may rely on the limit in the other direction, and that program would then be rejected. So it has to be a new parameter, or wait for a version that may break programs.
- **Should there be a warning for a limit that no proof needs?** It could suggest the free direction. But an author may want the alarm.
- **Should a limit depend on the situation**, such as "at most 1.5 m/s, and 0.3 m/s while the door is closed"?
