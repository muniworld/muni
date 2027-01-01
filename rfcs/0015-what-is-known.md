# RFC 0015: What is known

Status: proposed

## Problem

A robot walks beside a person and lends an arm. One agent walks and one holds, and they are a team. Then one of two things happens:

| What happens | What the arm should do |
| :--- | :--- |
| The wheels brake less than expected | Hold the person who stumbles. All readings are there, and only the wheels are to blame |
| A reading is missing | Not hold harder. Nobody knows what is going on |

In both cases the runtime holds every suggestion back and runs the fallback of every member, because the proof no longer covers what happens. So both answers have to be in the fallback, and the fallback has to tell the two cases apart.

[RFC 0009](0009-fallbacks-that-fit-the-situation.md) left this open. It can be done today, but only with a trick.

### What works today

A condition about a reading that is missing counts as false. So a condition that is always true otherwise asks whether the reading is there:

```muni
reflex hold_firmly
  requires lean >= 30% and gap >= 0m and other >= 0m and wheels >= -1m/s
    and hesitation >= 0 and fatigue >= 0 and alone >= 0
{ ... }

fallback hold_firmly else keep
```

We tried it with the robot in a simulator, and it does what it should. With weak brakes the arm caught 66% of the stumbles instead of 28%, as many as with good brakes. With missing readings it never held harder. But:

- **It does not say what it means.** `gap >= 0m` looks like a leftover. Whoever tidies up removes it, the program is still proved, and the robot holds on although it knows nothing. Nothing warns.
- **It depends on a number elsewhere.** The number has to be the lower end of the range. If the range changes from `0m..5m` to `-1m..5m`, the condition means something else. And `gap >= gap` looks even more like "is it there", but is always true.
- **It is long.** The arm has to sense six things that are none of its business, and the team has to link each of them. That is six lines with `sense`, six with `link`, and six conditions in every reflex that asks.

This is the second program that needed it. In a building, the ventilation should run at full power while the thermometer of the heating is silent.

## Proposal

Two conditions for the `requires` of a `reflex`:

```muni
reflex a_little requires room is known { air -= 3% }
reflex hold_firmly requires lean >= 30% and everything is known { ... }
```

**1. `x is known`** is true if this tick has a usable reading of `x`. A reading is not usable if it is missing or outside of its range. One that only moved faster than its `drift` is known, because it is the best that there is. This is what [RFC 0009](0009-fallbacks-that-fit-the-situation.md) calls usable, so nothing new is decided here.

**2. `everything is known`** is true if that holds for every reading. In a team these are the readings of all members, so nobody has to sense and link what they do not use.

The robot becomes:

```muni
reflex hold_firmly
  requires lean >= 30% and everything is known
{ ... }

fallback hold_firmly else keep
```

- **Only in the `requires` of a `reflex`.** As soon as a reading is missing, only the fallback runs. In a rule or an `action` the answer would always be yes, so it is an error there that says so. It is also an error in an invariant, a `start` and a `guard`.
- **Only about a `sense`.** A `var` is always known, and asking is an error.
- **There is no word for the opposite.** The order says it: what comes after `else` runs when the reflex before it may not.
- **The warning about a reflex that can never have its turn** leaves out the ones that come after a reflex with `is known`. Their turn comes when a reading is missing.

Neither `known` nor `everything` is reserved. They have this meaning only in `is known`, which is an error today. If an agent has a quantity with the name `everything`, then `everything is known` asks about that one. No existing program changes its meaning.

## Why this is safe

**The proof does not use it.** A proof is about ticks in which the assumptions hold, and then every reading is known. So the compiler leaves the condition out, which is the same as calling it true:

- Every reflex still has to keep all invariants with the rest of its `requires` alone. `is known` never helps to prove that.
- It is still proved that some reflex of each `fallback` line is allowed in every situation that the assumptions allow.

The kernel does not change. What is new and trusted is small: the runtime already keeps a list of readings that are not usable, and now a condition can look at it. In a team the list of the others is passed on. Planted mistakes should check that it is not ignored, not turned around and not limited to one member.

Without a usable reading nothing is promised, as before. This only makes it easier to say what should be tried.

## What was tried

Nothing of the new syntax is implemented yet. With the compiler of today:

- `room is known` and `everything is known` are errors, so they are free to get a meaning.
- The trick was measured in the program for the robot, in 20 walks of five minutes for each of ten situations. With it, the arm catches 66% of the stumbles with weak brakes instead of 28%. With missing readings it broke no rule. Without the conditions about the readings, it held harder while it did not know enough in 11 ticks.

The new words would do the same as the trick. What they change is that the program says it, and that it is shorter. So this RFC makes programs easier to read and harder to break by accident. It does not make anything possible that was impossible.

## Alternatives

- **Leave it out** and describe the trick in the manual. It costs nothing, but the reader still has to know it, and a condition that looks useless will be removed some day.
- **Warn about conditions that are always true.** Without another way to ask, this would warn about the trick itself.
- **A fallback for each kind of trouble**, as in `on missing room`. It reads well, but it is a second way to choose a reflex beside the order.
- **Let the other members go on** if only one of them has a broken assumption. Then the arm would not need to ask at all. But a team is proved together: what one member does relies on what it knows about the others. It would take a proof of its own that the trouble cannot spread.
- **Other words.** `gap exists` is not true, because the gap exists and only the reading does not. `gap is missing` needs a `not`, or a fallback written the other way round. `gap is there` is too casual.

## Open questions

- **Is `everything is known` needed?** It saves the most, but it says less: one sensor that does not matter is enough to make it false. Without it, a member has to sense and link whatever it asks about.
- **Should it be possible to ask whether a reading moved faster than its `drift`?** As in `gap is as expected`. Then a fallback could tell trouble with the wheels from trouble with the gap. No program has needed it so far.
