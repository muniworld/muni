# RFC 0014: As much as is allowed

Status: accepted, implemented in the version after 0.3.3

## Problem

Here is a robot that walks towards somebody. It should walk at 1 m/s, and slower if that would bring it too close:

```muni
action walk(v: speed in 0m/s..1m/s)
  requires gap - v * tick >= 55cm
{
  gap -= v * tick
  pace = v
}
```

The proof covers every speed that `requires` allows. But a rule cannot ask for "1 m/s, or as much of it as is allowed". It asks for a number, and if that number is not allowed, the next one in the list gets its turn:

```muni
when gap >= 0m { intend walk(1m/s) intend walk(0.5m/s) intend walk(0.25m/s) intend walk(0m/s) }
```

So the robot goes down a staircase that somebody had to guess:

| Gap | Allowed | Today | Wanted |
| :--- | :--- | :--- | :--- |
| 70cm | up to 1.5m/s | 1m/s | 1m/s |
| 64cm | up to 0.9m/s | 0.5m/s | 0.9m/s |
| 58cm | up to 0.3m/s | 0.25m/s | 0.3m/s |
| 57cm | up to 0.2m/s | 0m/s | 0.2m/s |

It is worse if the wanted value depends on what is sensed, as in "the further away, the faster". The numbers in a rule have to be constants, so the value has to move into an action of its own. That action needs more actions beside it for all the situations in which its value is not allowed, and each of them repeats the same `requires`. In a program for a robot that walks beside a person, four actions say almost the same. One was forgotten at first, and the robot walked backwards for ever.

## Proposal

Two things, both only in the arguments after `intend`.

**1. `about x` asks for the allowed value that is nearest to `x`.**

```muni
when gap >= 0m { intend walk(about 1m/s) }
```

**2. An argument can use what is sensed, and every `var`.**

```muni
when gap >= 0m { intend walk(about (gap - 1m) / 1s) }
```

- A value is allowed if it is in the range of the parameter and every `requires` of the action is true with it.
- If `x` is allowed, `about x` is `x`. If nothing is allowed, the next suggestion gets its turn, as today.
- Without `about`, an argument means exactly what it says. If it is not allowed, or outside of the range, the next suggestion gets its turn.
- "Nearest" goes in both directions. If the action needs at least 0.3 m/s, `walk(about 0m/s)` walks at 0.3 m/s.
- One argument of an `intend` can have `about`. The others are worked out first.
- The units are checked, as everywhere. One side of `*` has to be a constant, as everywhere.
- A `<` or `>` has no nearest value: nothing is the largest number below 1. So if the `requires` of the action compares that parameter with `<` or `>`, `about` is an error that says to use `<=` or `>=`.

### Names

`about` is not reserved. It has this meaning only at the beginning of an argument and in front of a value, where it is an error today. A constant with the name `about` still works. So `about -1m/s` is a subtraction, and the other meaning needs parentheses, as in `about (-1m/s)`.

No existing program changes its meaning.

## Why this is safe

**No proof changes.** It is already proved that the action keeps every invariant for *every* value of its parameters that `requires` allows. Who picks the value does not matter. Today it is a number in the program or the intuition layer, and with `about` it is a small calculation.

That calculation does not have to be trusted either. After it, the runtime checks `requires` with the value that came out, exactly as it does for a suggestion of the intuition layer. If the calculation were wrong, the action would not run.

It is also simple. Each `requires` is a comparison with straight lines. With everything else known, it says "at least this" or "at most that" about the parameter. The allowed values are what lies between the largest lower limit and the smallest upper one.

The nearest value can have many digits. Then it is moved a little to the inside, as in [RFC 0008](0008-short-numbers.md).

## What was tried

Before it was implemented, with the compiler of version 0.3.3:

- The `walk` above is proved as it stands.
- Both new forms are errors, so they are free to get a meaning.
- In the program for the robot that walks beside a person, one action with a parameter took the place of the four. All invariants are still proved, and it has 161 lines instead of 191. Only the rule that says which speed it should want could not be written.

After it was implemented:

- In 3,000 random programs, `about` gave the same value as a search through all values, which is a test now.
- The robot that walks beside a person needs 174 lines instead of 191, and was simulated in 140 walks of five minutes within its design. It broke no rule, as before, and kept the distance that the person likes more often in all seven situations: from 89.4% to 90.9% of the time on a quiet walk, and from 17.9% to 27.4% in a crowded corridor.
- The first try was worse than the old program. It had one action for both directions, and when somebody else stood in the way, only going backwards was allowed. So the nearest value to "forwards" was backwards, and the robot walked away from the person whom it should support. With one action for each direction it does what was meant. The manual warns about this.

## Alternatives

- **Leave it out.** A longer staircase comes closer. But every step is a number that somebody has to choose, and it does not help if the wanted value is sensed.
- **Always take the nearest value**, without a word for it. It is shorter, but programs of today would do something else. And sometimes "this or nothing" is meant: a dose that was prescribed should not silently become another one.
- **`min` and `max` in expressions**, as in `walk(min(1m/s, (gap - 55cm) / tick))`. This says the limit a second time, next to the `requires`. If one is changed and the other is not, the action stops running, and nothing says why. In the body of an action, `min` would also make proofs harder.
- **Other words.** `up to 1m/s` reads well, but only goes down. `nearest 1m/s` sounds like a place. `at most` sounds like a limit, and it is a wish.

## Open questions

- **Should `gently`, `calmly` and `firmly` do this too?** If what the intuition layer picks is not allowed, the next suggestion gets its turn today. The nearest allowed value would often be better, but it would change what existing programs do. It could be written as `intend about gently.walk()`, and can be added later.
- **Should the record say that a value was changed?** Whoever reads a trace would like to see "wanted 1 m/s, allowed 0.3 m/s". That adds a field to the format.
- **Should two arguments have `about`?** Then "nearest" needs a rule for which of them gives way first.
