# RFC 0011: What a decision was based on

Status: accepted, implemented in version 0.3.3

## Problem

An invariant speaks about one moment. Many promises are about two: what was known when the agent decided, and what came of it.

- **When the switch is off, the arm does not push harder.** The switch can go off right after the decision, so "off *now*, so no push *now*" cannot be promised. What can be promised is that no push was *decided* while it was off.
- **The force never rises by more than 2 Nm in one tick.**

Today the author has to keep a copy of the old value, and update it in every action:

```muni
var switch.seen: ratio in 0..1 = 1
reflex off { torque = 0Nm switch.seen = switch.on }
action more requires torque <= 10Nm and switch.on >= 1 { torque += 2Nm switch.seen = switch.on }
invariant switch { assert torque <= 0Nm when switch.seen <= 0 }
```

That is long, and it has a hole. The invariant is about the copy, and nobody proves that the copy is true. Suppose that in `more` the update is forgotten and the condition asks the copy:

```muni
action more requires torque <= 10Nm and switch.seen >= 1 { torque += 2Nm }
```

This program is **proved**, and every tick reports that the invariant holds. It also keeps pushing after the switch is off:

```text
tick 1   switch on    more   torque 2Nm
tick 2   switch off   more   torque 4Nm
tick 3   switch off   more   torque 6Nm
```

## Proposal

In an invariant, `last x` is the value that `x` had one tick earlier, when the action was chosen that led to this moment:

```muni
invariant switch { assert torque <= 0Nm when last switch.on <= 0 }
invariant smooth { assert torque - last torque <= 2Nm }
```

- It works for everything that is sensed and for every `var`, in the invariants of agents, parts and teams.
- For something sensed, it is the reading on which the decision was based.
- **At the start, `last x` is `x`.** Nothing has happened yet.
- It goes back one tick, and `last last x` is an error.
- `last` with a constant is an error, because a constant never changes.

Now the runtime keeps the old value, and nobody can forget to. If `more` does not ask whether the switch is on, the program is rejected:

```text
error: cannot prove that `torque <= 0Nm` holds after `more`
   = counterexample: torque = 5Nm, torque becomes 7Nm
```

### Names

`last` is not reserved. It has this meaning only in an invariant and in front of a name, where two names in a row were an error until now. A constant or a sensor with the name `last` still works. No existing program changes its meaning.

### Elsewhere

- **The runtime** remembers one more value for each quantity, and checks these invariants on every tick like all others. If one is broken, only the fallback may run, as today.
- **`requires`, `when` in rules, and `goal`** cannot use `last`. See the open questions.

## Why this is safe

The proof already has names for both moments. It looks at a state *before* an action and the state *after* it. For an invariant, "now" is the state after, so `last x` is simply `x` in the state before. At the start, both are the same.

One thing must not happen. An invariant with `last` says something about the past, and the proof of the next step must not take it for something about the present. So it is proved after every action, but it is not among the facts that other proofs may use. Leaving out a fact can only make a proof harder.

The kernel does not change. Two pieces of trusted code do: which of the two states a name means, and the check in the runtime. Both get tests and [planted mistakes](../planted/).

## What was tried

This was measured with a prototype.

- All tests pass without a change, including the [programs of earlier versions](../compatibility/).
- 4,000 random programs with four kinds of invariants about the tick before: 1,345 were accepted. Each ran four times against a simulator that was written separately. The invariants were checked twice, by the runtime and by a second check on the recorded numbers. None broke.
- With a mistake planted in the proof (`last x` means `x` now), the same test failed. It also failed with one in the runtime (the old value is never updated).

## Alternatives

- **Leave it to a `var`.** That is today, with the hole above. A warning could find some of these mistakes, but not know which copy is meant to be true.
- **Other words.** `old x` and `before x` say the same. `old` could be mistaken for a value that is out of date, which is another problem of sensors.
- **Name the new value instead**, as in `next torque - torque <= 2Nm`. Then an invariant would be about the future, and it could not be checked at the moment that it speaks about.
- **A special form for rates**, as in `assert torque rises 2Nm`. It covers the second example and not the first.

## Open questions

- **Should `requires` and rules be able to use it?** A rule such as "when the distance has become smaller" would be useful. But then what an agent does depends on something that its recorded values do not show, and at the start and after a missing reading it needs a meaning of its own.
- **Should it go back further?** "Heated for three ticks, and nothing has changed" needs more than one step back. That is a promise about several ticks, and needs its own RFC.
- **Should an invariant with `last` help other proofs?** It could, for what it says about values that did not change. No program so far needed it.
