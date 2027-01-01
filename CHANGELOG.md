# Changes

The rules for what may change are in [RFC 0004](rfcs/0004-versions-and-compatibility.md).

## Next

Programs that were accepted before should still be, and do the same.

- `intend walk(about 1m/s)` runs with the value nearest to 1 m/s that the `requires` of `walk` allows, so a program no longer needs a staircase of smaller and smaller numbers. An amount can use what is sensed, as in `about (gap - 1m) / 1s` ([RFC 0014](rfcs/0014-as-much-as-is-allowed.md)). `about` is still free as a name. [A robot that walks with somebody](examples/follower.muni) uses both.
- `sense gap: length in 0m..5m give or take 2cm drift 3cm` says how far a reading can be off. Nothing is known to a hundred percent, so a program can say what it does not know instead of hiding it. Invariants are then proved for what is really there, and not only for what the sensor shows ([RFC 0015](rfcs/0015-what-a-reading-says.md)).
- A `reflex` can ask whether there is a reading, as in `requires lean >= 30% and gap is sensed`, or `everything is sensed` for all of them. `give`, `take` and `everything` are still free as names.
- `sense gap: length in 0m..5m give or take 2cm late 300ms drift 3cm` says how long a sensor takes. The runtime then keeps the lowest and the highest value that can still be there, from the readings and from what the agent did itself, and an action runs only if it is allowed for everything between them. So an agent gets more careful the less it knows, and a reading that does not come is no broken assumption for such a sensor ([RFC 0017](rfcs/0017-what-can-still-be-there.md)). `late` is still free as a name. [A chip with a slow thermometer](examples/chip.muni) uses it.
- [Experience](spec/experience.md): `muni run --experience <file>` can write down what was done in a situation and what came of it, and how often. It names no causes, and no decision depends on it ([RFC 0016](rfcs/0016-what-was-done-and-what-came-of-it.md)).
- A new example, [a robot on a tilting board](examples/balance.muni), uses both. Its ankle alone does not know what is upright.
- [A guide for coding AIs](spec/writing-muni.md): a complete program, the rules, common mistakes with their messages, and what to do when a proof fails.
- [Web pages](https://muniworld.org/) about the language, with the manual and the examples, which can be read without running scripts. The first page opens with the silent old man of [the story](docs/story.md): try to make him talk, and then try to make a robot bump into a person.
- `muni check` shows the mistakes of several items at once, and says what to write instead for the mistakes that are made most, such as `state: assessing`, `assert a >= 0 and a <= 1` or a number without a unit. They come from programs that AI models wrote after reading one page about Muni.
- `muni check` warns about more ways to [get stuck](spec/guarantees.md#when-a-proof-says-little): also if each action lacks something else, as in a robot that only ever walks backwards because nothing that it may do then slows it down. It was proved, and it was of no use.
- Messages no longer lose a parenthesis at the end of a condition, as in `(a - b) / 2s <= 1m/s`.

Rust: `parser::parse` and `lexer::lex` return a list of messages instead of one. The `args` of `model::Intend` are linear expressions instead of numbers, and it has `about`, as `ast::Intend` does. `Quantity` has an `error`, `Condition` has `sensed`, and `linear::Var` has a new variant `Error`. `ast::Item::Sense` has `error`, and `ast::Item::Action` has `sensed`. `proof::starting_point` also returns how far each reading is off, and `SimWorld::real` says what is there. `TickRecord` has `missing`, for quantities without a reading, and `muni_runtime::Experiences` is new. `Quantity` and `ast::Item::Sense` have `late`, `TickRecord` has `there`, with what can still be there, and `Command` has `varies`, for effects that depend on such a quantity.

## 0.3.3

Programs that were accepted before should still be, and do the same. In 24,000 random changes of the examples, all 5,282 programs that 0.3.2 accepted are accepted with the same proofs and messages.

- `drift` can name a direction, as in `drift down 1.5m/s * tick` or `drift up 5N down 20N`. A direction that is not named has no limit, so a person who leaves quickly no longer counts as a broken assumption ([RFC 0010](rfcs/0010-drift-in-one-direction.md)). The [observer](examples/observer.muni) uses it.
- In an invariant, `last x` is the value of `x` one tick earlier, as in `assert torque - last torque <= 2Nm`. So an invariant can say what a decision was based on, without a copy that somebody has to keep up to date ([RFC 0011](rfcs/0011-the-value-before.md)). `last` is still free as a name.
- `relation` says how sensed quantities belong together, as in `assume gauge.a - gauge.b <= 1Nm` for two gauges on one arm. The proof can use it, and the runtime reports when it is broken. A relation that an action would make impossible is rejected ([RFC 0013](rfcs/0013-relations-and-interference.md)). `relation` and `assume` are still free as names.
- A `drift` can depend on the situation, as in `drift up 5degC drift up 1degC when level >= 50cm`.
- A new example, [a kettle](examples/kettle.muni) with both.
- `size(left.draw at 0deg + right.draw at 120deg) <= 17A` limits the strength of waves that meet, such as the currents on a shared wire. In step they add up, and opposite ones cancel. The phase can be fixed, known roughly, sensed or unknown ([RFC 0013](rfcs/0013-relations-and-interference.md)). `size` and `at` are still free as names. [Two fans on one bed](examples/fans.muni) use it.
- The [programs of earlier versions](compatibility/) are part of the tests: they have to be accepted and do the same as with the version that they come from.

Rust: the `drift` of `Kind::Sense` is a `Drift` with an `up` and a `down` instead of a number. `ast::Expr` and `linear::Var` have a new variant `Last`, and `ast::Item` has `Relation`. `ast::Item::Sense` has a list of drifts, `Quantity` has `limits` and `Agent` has `relations`. `ast::Expr` also has `Size`, `Assert` has a `piece`, and `Diagnostic` has `too_coarse`. Renaming in `Lin` and `Atom` returns an `Option`.

Intent states and the protocols: no changes.

## 0.3.2

Programs that were accepted before should still be, and do the same. The two versions gave the same proofs for 24,000 random changes of the examples.

Language:

- A `fallback` can name several reflexes in an order, as in `fallback heat else cool else wait`. The first one that is allowed runs, and it is proved that there always is one ([RFC 0009](rfcs/0009-fallbacks-that-fit-the-situation.md)).
- The reflex of a `fallback` can have a `requires`, if that is true in every allowed situation.
- A new example, [a heat pump](examples/heat_pump.muni) whose compressor has to rest before it turns around.

Rust: `Agent::fallback` is a `Fallback` instead of an index.

Intent states and the protocols: no changes.

## 0.3.1

Programs that were accepted before should still be, and do the same. In a comparison on 220,000 random problems, the new search proved everything that the old one did.

Proofs:

- Much faster with many sensors. A program with 10 of them that took 6 seconds takes 4 milliseconds. What does not depend on each other is proved separately, and the search skips cases that do not matter.
- The search for one proof stops after a fixed amount of work, where it could go on for minutes before.
- `python3 planted/planted.py` puts known mistakes into the trusted code and checks that the tests notice them. Before, they missed 7 of 17. Nothing false is known to have been accepted.

Language:

- Warnings for programs that are proved but may not mean what they seem to, such as an invariant that the range of a sensor already contains. They are listed in [guarantees and limits](spec/guarantees.md#when-a-proof-says-little).
- An agent that scales a `var` in every tick no longer stops after a while ([RFC 0008](rfcs/0008-short-numbers.md)).

Intent states and the protocols: no changes.

## 0.3.0

Language:

- Types and units for heat, electricity, fluids and data, and longer units of time ([RFC 0005](rfcs/0005-quantities-beyond-robots.md)).
- Values are shown in the unit that people use, such as `kWh`.
- **Can break programs:** where `km/h` divided `1km` by a constant called `h`, it is now a unit. The same goes for the other new units with a `/`.

- `team` proves invariants over several agents that act at the same time ([RFC 0007](rfcs/0007-teams.md)).

Standard library: `keep_warm`, `keep_charge` and `keep_level`.

Worlds:

- A world can be a program in any language, over the new [world protocol](spec/world-protocol.md) ([RFC 0006](rfcs/0006-the-world-protocol.md)).
- [`bridges/`](bridges/) has a helper for Python, a simulated room, and a cart in the MuJoCo physics engine.

[`playground/`](playground/) checks and runs programs in a browser.

Intent states and the engine protocol: no changes.

## 0.2.0

Language:

- `part` and `use` share pieces of agents, and `guard` holds back actions that ignore a condition ([RFC 0003](rfcs/0003-parts-and-the-standard-library.md)).
- An agent can have several `fallback` lines, whose reflexes run together.
- **Can break programs:** `part`, `use` and `guard` are reserved words. A program that uses one of them as a name has to rename it.

Standard library: the first seven [parts](spec/standard-library.md).

Intent states and the engine protocol: no changes. The protocol is still version 1.

## 0.1.0

The first version, with intent types, units, the proof core, symbols, the reference runtime and version 1 of the engine protocol.
