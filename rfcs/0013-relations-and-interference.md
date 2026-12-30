# RFC 0013: Relations and interference

Status: relations and the drift that depends on the situation are accepted, and interference is proposed

## Problem

Two things can each be harmless, and what comes of them can still depend on how they stand to each other. Knowing how much each contributes is not enough. Muni can say little about that today.

**Two chargers, one neutral wire.** Each draws at most 16 A. The wire carries both currents back:

| How the two currents stand to each other | Most that the wire carries |
| :--- | :--- |
| in step (0 degrees apart) | 32 A |
| on two phases of the grid (120 degrees apart) | 16 A |
| opposite (180 degrees apart) | 16 A, and nothing when both draw the same |

The chargers are the same in every row. Only the relation differs.

**Two gauges, one torque.** One reads 0 Nm and the other 1 Nm. Neither is "the" torque: a reading depends on the instrument, its zero and its surroundings. To Muni they are two unrelated quantities, although whoever built the arm knows that they never differ by more than 1 Nm.

**A stove and its water.** The less water there is, the faster it heats up. `drift` has one size for every situation, so it has to be the largest one.

[`or`](0012-or.md) does not help with any of these. `when A or B` says that at least one of the two is true, and not what they have to do with each other.

### What can be said already

| Relation | Today |
| :--- | :--- |
| Something else holds when both are true | `when A and B`, in rules and invariants |
| They must never be true together, and the agent can prevent it | an invariant, as in `assert x <= 0 when y >= 1` |
| An action works differently depending on the situation | two actions with different `requires` |
| Effects of several agents add up or cancel | `link` in a [team](0007-teams.md) |
| **Two readings belong together** | nothing |
| **The world moves differently depending on the situation** | nothing |
| **Waves add up according to their phase** | only by writing out the geometry by hand |

This RFC is about the last three.

## Proposal

### 1. Relations between readings

```muni
relation gauges {
  assume gauge.a - gauge.b <= 1Nm
  assume gauge.b - gauge.a <= 1Nm
}
relation floats {
  assume low.wet >= 1 when high.wet >= 1
}
```

- An `invariant` is a promise of the agent, and is proved. A `relation` is a statement about the world, and is **assumed**, like a range or a `drift`. The word `assume` keeps the two apart.
- It is about sensed quantities only. What a `var` does is up to the agent, so it has to be proved.
- The runtime checks it on every tick. If it is broken, that is a broken assumption, and the fallback runs.
- A cause is written the same way: "whenever A, then B" is `assume B when A`. Muni does not ask *why* two things go together.

**There is no absolute reading, only a reference.** An invariant speaks about what a certain sensor reads. That sensor is the point of view from which the others are described. It is not the true one, and not the only one possible:

- The relation says how to get from the reference to another view. A limit that is kept on `gauge.a` can be proved for `gauge.b` too, with the difference between them as the margin. So a promise can hold for every observer that the relation covers.
- The author may choose `gauge.b` as the reference instead. The relation stays the same, and only the margin moves to the other side.
- A view that no relation connects to the reference is not covered, and the proof says nothing about it.

**The reference can change too.** Its zero can slide, and it can be calibrated again or replaced. A relation holds between two readings of the same moment, and not between a reading and something that stands still. So both may move, as long as they stay within the relation:

- **It slides, but never far.** The relation covers that as it is. The `drift` of each gauge has to include how fast its own zero can slide.
- **It slides further with time.** Then the relation can depend on how long ago it was calibrated, if that is sensed:

  ```muni
  sense calibration.age: time in 0h..1000h drift up tick
  relation gauges {
    assume gauge.b - gauge.a <= 1Nm
    assume gauge.b - gauge.a <= 0.2Nm when calibration.age <= 24h
  }
  ```

  Right after a calibration the agent may go closer to the limit, and later it has to keep the larger margin.
- **It is replaced, or jumps.** If the reading changes by more than its `drift`, that is a broken assumption, and the fallback runs.

If every view slides together, no comparison shows it, and Muni cannot notice either. Only a view that does not slide with them can.

### 2. A drift that depends on the situation

```muni
sense water: temperature in 0degC..150degC
  drift up 5degC
  drift up 1degC when level >= 50cm
```

- The conditions are about sensed quantities, because the world does not know what a `var` is.
- Every limit whose `when` was true at the beginning of the tick applies. If several do, the tightest one counts.
- A limit without `when` always applies. If no limit applies, the quantity can move anywhere in its range, as in [RFC 0010](0010-drift-in-one-direction.md).

This answers an open question of RFC 0010.

### 3. Interference

```muni
invariant neutral {
  assert size(left.draw at 0deg + right.draw at 120deg) <= 17A
}
```

`size(...)` is the strength of what results when waves of the same frequency meet. `at` gives the phase of each one.

- **Only differences between phases matter.** `at 0deg` and `at 120deg` mean the same as `at 40deg` and `at 160deg`. A phase is a reading against a reference, as with the gauges. Any reference will do, but all phases in one `size` must share it. There is no phase "in itself". If the reference itself turns, all phases turn with it, and the result stays the same.
- **A phase that is known roughly** is a range, as in `right.draw at 110deg..130deg`. The result must hold for all of it.
- **A phase that is sensed** is a quantity, as in `right.draw at phase`.
- **A phase that is not known** is left out. Then the wave counts in full, as if it were in step with everything else. Not knowing the relation is allowed, and it costs the most.
- Strengths cannot be negative. An opposite wave is one at 180 degrees.
- `size` can only have an upper limit. See the open questions.

A condition such as "the level is low" is true or false. It has no phase, and two conditions cannot cancel each other. Phase belongs to quantities that swing.

### Names

`relation`, `assume`, `size` and `at` should have their meaning only where they are an error today, as with `up` and `down`. No existing program should change its meaning. For `relation` and `assume` this was tried: constants with these names still work. For `size` and `at` it was not tried yet.

## Why this is safe

**Relations and drift add assumptions, and too many assumptions prove anything.** If a relation contradicts what an action does, no next moment is possible, and every claim about it is proved. So two things have to be checked:

1. The relations, ranges and `start when` are possible together.
2. From every allowed situation, every action leads to at least one situation that the relations allow. It is enough to prove that the relations still hold after the stated effect alone, without any drift, also when a sensor stops at the end of its range. This is the same kind of proof as for an invariant.

For the drift, a limit is a fact that is used only where its `when` is true. Forgetting one leaves a fact out, which never makes a wrong proof possible. Standing still stays within every limit.

**Interference is turned into straight lines.** The proof cannot multiply two changing values, and the strength of a sum of waves is a square root of such products. But a circle can be enclosed by a polygon. In a fixed direction, each wave contributes its strength times a constant, the cosine of the angle between them. If the sum stays below `L * cos(180deg / n)` in each of `n` evenly spread directions, its size is at most `L`.

- For a phase with a range, the constant is the largest cosine in that range. This is where strengths must not be negative.
- A sensed phase is cut into sectors. Each gives the same claims, `when` the phase is in that sector.
- Cosines are not exact numbers. They are rounded, always to the side that makes the proof harder.

So the kernel sees nothing new. The writing out is new trusted code, together with the check of relations in the runtime. With 24 directions the answer is at most about 1% too careful, which is why the example says 17 A and not 16 A.

The relation itself stays a declaration. If the electrician puts both chargers on the same phase, the proof is about another garage.

## What was tried

### Relations and drift

This was measured with a prototype, before these parts were accepted. It has both, in agents, parts and members of a team. The kernel did not change.

- All tests pass without a change to them, including the [programs of earlier versions](../compatibility/).
- The arm with two gauges, the floats, the stove and the calibration from above are proved with their relation or limit, and rejected without it. The calibration is also rejected if the action may start 0.1 Nm closer to the limit.
- 4,000 random programs with two sensors, four kinds of relations and a drift that depends on the other sensor: 387 were accepted, 168 of them only thanks to the relation and 28 only thanks to the drift. Each ran six times in a world that was written separately. It lists every next moment that the program assumes to be possible, and picks extreme or random ones. No invariant broke, and there always was a next moment.
- 12 mistakes were planted in the prototype, such as a relation that may contradict an action, or a limit that applies in every situation. At first the tests missed two of them. With two more tests, every one of the 12 is noticed.

The prototype also showed what check 2 is for. If an action moves one gauge by 3 Nm and the relation allows 1 Nm between them, the program is rejected:

```text
error: cannot prove that `a - b <= 1Nm` from `relation gauges` holds after `push`
   = help: a relation is assumed, so no action may contradict it. Let the action change both sides, or make the relation wider
```

In a team, each member can keep a relation possible alone while all of them together do not. That is checked too, for every combination of actions.

### Interference

There is no prototype of `size`. The claims that it would become were written out by a script and given to today's compiler, with 24 directions.

| Program | Result |
| :--- | :--- |
| Two chargers of 16 A, 120 degrees apart, limit 17 A | proved in 0.1 s |
| The same, in step | rejected, with a counterexample |
| The same, 120 degrees apart, but adding the currents as today | rejected |
| Three chargers on three phases, limit 17 A | proved in 2 s |
| Two waves of 16 A with a sensed phase, allowed only between 110 and 250 degrees, drift 2 degrees | see below |

The largest true value in the last one is 18.8 A. How close the proof comes depends on the sectors:

| Sectors | Proved limit that was tried | Claims written out | Time |
| :--- | :--- | :--- | :--- |
| 30 degrees | 25 A (20 A is rejected) | 288 | 0.6 s |
| 10 degrees | 21 A (20 A is rejected) | 864 | 5 s |
| 5 degrees | 20 A | 1728 | 19 s |

If the action is allowed at every phase, it is rejected, as it should be.

100,000 random sums of two or three waves, with exact phases and with ranges of up to 30 degrees: the true size was never above what the polygon allows. For exact phases it was at most 1.03% too careful.

## Alternatives

- **Only relations and drift, without `size`.** The language stays smaller. Whoever needs interference adds up the strengths, which is safe and far too careful, or writes 24 lines of cosines by hand, where a wrong sign is easy to miss.
- **A library part instead of `size`.** A part cannot compute a cosine or repeat a line for each direction.
- **Write relations as invariants that are not proved.** Then a reader could no longer trust the word `invariant`.
- **An error for each sensor**, as in `sense gauge.a: torque in 0Nm..20Nm error 0.5Nm`. That assumes a true value behind the reading. A relation needs only the readings, which is all that the runtime can check. Today a reading is taken as it is, and an author has to put its error into `drift` and into the limits.
- **Quantum states as values of the language.** Decided: this RFC is about waves only. Interference of waves and of quantum amplitudes follows the same rule, and the first can be used as described here. A quantum state is different in what can be known. It cannot be sensed, only measured, which changes it. A measurement gives one result with a certain probability, while Muni promises things for every tick and not for most of them. And the numbers that describe it double with every added qubit. Muni can control the devices around a quantum system today: lasers, temperatures, and measured results as `sense`. More than that needs an RFC of its own, about probabilities first.

## Open questions

- **A phase goes round.** From 359 to 0 degrees is a small step, but `drift` sees a jump of 359. A sensed phase that can pass 0 needs a kind of range that closes on itself.
- **Can a relation widen steadily**, and not only in steps, as in "0.01 Nm more for every hour"? It would be a straight line and could be proved, but it needs units such as torque per time.
- **A lower limit**, such as "the two loudspeakers must be heard". The allowed values then surround a hole, and one set of straight lines cannot describe that. It could be split into cases.
- **How fine should sectors and directions be?** Finer ones prove more and take longer. The compiler could start coarse and refine only where the proof fails.
- **What should a counterexample show?** It should name the strengths and phases, and not one of 24 lines that nobody wrote.
- **Should a team have relations of its own?** Two members can sense one thing with different instruments. Today a `link` makes them the same quantity. The prototype knows only relations inside one member, and the `drift` of a `link` cannot depend on the situation.
- **Should a limit depend on a `var`?** "While the heater is off, it warms up more slowly" would be useful. But then the world depends on what the agent believes, and that belief has to be true.
