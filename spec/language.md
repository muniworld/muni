# The Muni language, version 0.3

This describes what the compiler accepts today. It can change while Muni is experimental.

## A file

A file contains constants, [parts](#parts), agents and [teams](#teams). Comments start with `//`. Line breaks have no meaning.

```muni
const SAFE_DISTANCE = 0.8m
const TOP_SPEED: speed = 1.5m/s
```

## Numbers, units and types

Numbers are exact: `0.1` is one tenth, and nothing is ever rounded silently. A unit follows the number without a space.

| Type | Units | Shown in |
| :--- | :--- | :--- |
| `ratio` | none, `%` or `ppm`. Also for counting | |
| `length` | `m`, `cm`, `mm`, `km` | `m` |
| `area` | `m2` | `m2` |
| `volume` | `L`, `mL`, `m3` | `L` |
| `mass` | `kg`, `g` | `kg` |
| `time` | `s`, `ms`, `min`, `h` | `s` |
| `frequency` | `Hz` | `Hz` |
| `angle` | `deg` | `deg` |
| `speed` | `m/s`, `cm/s`, `km/h` | `m/s` |
| `acceleration` | `m/s2` | `m/s2` |
| `turn_rate` | `deg/s` | `deg/s` |
| `flow` | `L/min`, `L/s`, `L/h`, `mL/h`, `m3/h` | `L/min` |
| `force` | `N` | `N` |
| `torque` | `Nm` | `Nm` |
| `pressure` | `kPa`, `Pa`, `bar` | `kPa` |
| `temperature` | `degC` | `degC` |
| `warming` | `degC/h`, `degC/min` | `degC/h` |
| `energy` | `kWh`, `Wh`, `J`, `kJ` | `kWh` |
| `power` | `W`, `kW` | `W` |
| `current` | `A`, `mA` | `A` |
| `voltage` | `V` | `V` |
| `data` | `MB`, `kB`, `GB` | `MB` |
| `data_rate` | `MB/s` | `MB/s` |

Types follow from each other: `voltage * current` is a `power`, and `power * time` is an `energy`. Energy and torque are kept apart, and a temperature difference is written in `degC` too. [RFC 0005](../rfcs/0005-quantities-beyond-robots.md) says why.

Radians are missing because a degree is not an exact number of radians.

Expressions use `+`, `-`, `*`, `/` and parentheses. Units are checked, so a length cannot be added to a force. One side of `*` must be a constant, and so must the right side of `/`. This keeps every proof fast.

## Agents

These items can appear in any order.

### Settings

```muni
state: observed.seeing      // required, from the `observed` domain
intent: aligned.careful     // required, from the `aligned` domain
tick: 100ms                 // optional; then `tick` can be used in expressions
confidence: 0.6             // optional; how well a cue must match (default 0.5)
```

The states are listed under [intent states](#intent-states), and `muni intents` prints them.

### Quantities

```muni
sense distance(self, human): length in 0m..5m drift 1.5m/s * tick
sense object.fragility: ratio in 0..1
var torque.limit: torque in 0Nm..20Nm = 8Nm
```

- `sense` is read from the world. `drift` is how far it can move on its own during one tick. Without `drift` it can jump anywhere in its range.
- `drift` can name a direction, as in `drift down 1.5m/s * tick` or `drift up 5N down 20N`. **A direction that is not named has no limit.** Limit only what the proof needs: a person who steps back quickly is no reason for an alarm.
- `drift` can depend on the situation. Several of them can follow each other, and each one with a `when` applies only if that was true at the beginning of the tick. If several apply, the tightest counts:

  ```muni
  sense water: temperature in 0degC..150degC
    drift up 5degC
    drift up 1degC when level >= 10cm
  ```

  The conditions after `when` are about sensed quantities.
- `give or take` says how far a reading can be off, in either direction, and it comes before `drift`:

  ```muni
  sense gap: length in 0m..5m give or take 2cm drift 3cm
  ```

  Then one name stands for two things. **Every promise is about what is really there**: an `invariant` has to hold for every distance that fits the reading, and `drift`, `relation` and the effects of an action say how the real distance changes. **Every decision uses the reading**, because there is nothing else: `when`, `requires`, `start`, `prefer`, and whatever an action or an `intend` works out. To keep 50 cm with a drift of 3 cm, `requires gap >= 53cm` is not enough any more, and 55 cm are. The error can be another one at every tick, and the runtime allows for that. Without `give or take` a reading counts as exact.
- `late` says how long a sensor takes. It comes after `give or take` and before `drift`, and needs a `tick`:

  ```muni
  sense gap: length in 0m..5m give or take 2cm late 300ms drift 3cm
  ```

  It is the average age of what the sensor shows. Write 300 ms if it shows what was there 300 ms ago, and also if it follows slowly and has made 63% of a change after 300 ms, which data sheets call the time constant or the response time. If a data sheet says 90%, divide that time by 2.3. Too much is safe, and too little is not.

  For such a quantity the runtime works with everything that can still be there, **from a lowest to a highest value**. Both move by what the agent does and by the `drift`, and a reading takes away what does not fit it. If no reading comes, they move apart, and that alone is no broken assumption. Then:

  - **`start` and every `requires` have to be true of all of it.** The less an agent knows, the less it may do, and you do not have to leave room for that. To keep 50 cm with a drift of 3 cm, `requires gap >= 53cm` is enough, as with an exact sensor.
  - Cues, goals, `when` in a `perceive` and the amounts after `intend` use the middle. They are wishes, and no proof relies on them.
  - The last reflex of a `fallback` line always has to be allowed, because nobody may know whether the others are.
  - An action cannot work out the value of a `var` from it. Make the amount a parameter, and ask for it with `intend run(about ...)`.
  - At the start only the `drift` has moved it. If that leaves out a direction, anything is possible there.
  - If a reading fits nothing that can still be there, an assumption was broken. That can be the sensor, the `drift` or an effect, and the runtime does not guess which.

  `late 0s` is a sensor that follows at once and may be silent for a while. **A sensor that stands still and stays believable goes unnoticed**, because nothing contradicts it. Against that only a second one helps, with a `relation` between them and a `requires` for each. [`examples/chip.muni`](../examples/chip.muni) has a slow thermometer.
- `var` belongs to the agent. If it has a range, staying inside is proved like an invariant.
- A name can have dots, and can look like a call. `distance(self, human)` is one name, not a computation.

### Relations

```muni
relation gauges {
  assume gauge.a - gauge.b <= 1Nm
  assume gauge.b - gauge.a <= 1Nm
}
relation floats {
  assume low.wet >= 1 when high.wet >= 1
}
```

A relation says how sensed quantities belong together. No reading is the true one: a limit that is kept on one gauge can be proved for the other one, with the difference between them as the margin.

- **A relation is assumed and not proved**, like a range or a `drift`. The runtime checks it on every tick, and if it is broken, the fallback runs.
- It is about `sense` quantities. What the agent does with a `var` can be proved, and belongs in an [invariant](#invariants-and-goals).
- An action that changes one side has to leave the relation possible. If the gauges differ by at most 1 Nm, an action that moves one of them by 3 Nm and not the other is rejected.
- A part can contain relations, and a [team](#teams) uses those of its members. It cannot have its own.
- `relation` and `assume` are not reserved words.

[`examples/kettle.muni`](../examples/kettle.muni) uses a relation and a drift that depends on the situation.

A reading also says little without what it is measured against. The ankle of a robot only knows how far it leans against the ground. On a board that is tilted back by 10 degrees, a robot that leans forward by 10 degrees is upright. So write the promise about both, as in `assert ankle + board <= 7deg`, and let a relation compare them with a sensor that measures it another way. [`examples/balance.muni`](../examples/balance.muni) does that.

### Start

```muni
start when distance(self, human) >= 1m and human.stress <= 0.5
```

The agent refuses to start unless this is true.

### Actions and reflexes

```muni
action approach(step: length in 0m..0.3m): aligned.exploring
  requires distance(self, human) >= 1.3m
{
  distance(self, human) -= step
  torque.limit = 10Nm
}

reflex retreat: reflex.release {
  distance(self, human) += 0.2m
}

fallback retreat
```

- Every parameter has a range. The intuition layer can pick any value in it.
- `requires` must be true for the action to run.
- The body says what changes. A `sense` quantity can only be moved with `+=` and `-=`, which describes the expected effect in the world. It must have a `drift`.
- All right-hand sides use the values from before the action, and each quantity can be changed once.
- An `action` has an `aligned` intent, by default the agent's. A `reflex` has a `reflex` state and no parameters.
- `fallback` names a reflex that runs whenever nothing else can. It has to be allowed in every situation that the ranges and invariants allow.
- If no single reflex fits every situation, name several in an order, as in `fallback heat else cool else wait`. The first one whose `requires` is true runs, and it is proved that there always is one. See [`examples/heat_pump.muni`](../examples/heat_pump.muni).
- A `reflex` can ask whether there is a reading at all, as in `reflex firm requires lean >= 30% and gap is sensed`. That is true if a value came at this tick and lies in its range. It does not say that the value is right, which is what `give or take` is about. `everything is sensed` asks for all readings, in a team those of all members. What happens without them stands after `else`, as in `fallback firm else keep`. Nothing but a reflex can ask, because nothing else runs while a reading is missing.
- If there are several `fallback` lines, each picks one reflex, and those run together. So the reflexes of different lines cannot change the same quantity.

### Guards

```muni
guard distance(self, human) >= 0.95m
```

A guard is added to the `requires` of every action and reflex that does not change any quantity in it. Use it for something that has to be true before the agent spends a tick on anything else. The fallback is not guarded, and an action that changes one of the quantities needs its own `requires`.

### Perception

```muni
perceive environment {
  when human.stress is sensed with "subtle hesitation" {
    intend gently.yield_space()
  }
  when human.stress <= 0.2 and distance(self, human) > 2m {
    intend approach(0.1m)
  }
}
```

- `is sensed with "..."` asks the intuition layer how well a sensed quantity matches a cue. The cue is free text.
- Conditions are joined with `and`.
- `gently`, `calmly` and `firmly` limit the intuition layer to the lower, middle or upper third of every parameter's range. Without a manner it has the whole range. With exact amounts it has no choice.

An amount can also be worked out from constants, sensed quantities and `var`s, and `about` asks for the allowed value that is nearest to it:

```muni
perceive company {
  when distance(self, human) >= 0m {
    intend walk(about (distance(self, human) - 1m) / 0.5s)
  }
}
```

- A value is allowed if it is in the range of its parameter and every `requires` of the action is true. So this robot walks as fast as it wants where it may, and slows down where `requires` leaves less.
- "Nearest" goes in both directions. If an action needs at least 0.3 m/s, `walk(about 0m/s)` walks at 0.3 m/s. If no value is allowed, the next suggestion gets its turn.
- The nearest value can also be one that nobody meant: if a robot with speeds from -1 m/s to 1 m/s may only go backwards, `walk(about 1m/s)` goes backwards. If that is not wanted, let the range begin at 0 m/s, or use one action for each direction.
- Without `about` an amount means exactly what it says. If it is not allowed, the next suggestion gets its turn.
- Only one amount of an `intend` can have `about`. The others are worked out first.
- The `requires` has to use `<=` or `>=` for that parameter. Nothing is the largest number below 1, so after `<` there is no nearest value.
- A nearest value with very many digits is moved by up to one billionth to the inside.
- `about` is not a reserved word. It has this meaning only at the beginning of an amount and in front of a value. So `about -1m/s` is a subtraction from a constant with that name, and the nearest value to a negative one is `about (-1m/s)`.

The proof does not depend on any of this: it covers every allowed value, whoever picks it. [`examples/follower.muni`](../examples/follower.muni) uses it, and [RFC 0014](../rfcs/0014-as-much-as-is-allowed.md) has the reasons.

### Symbols

```muni
symbol give_room from 48 trials {
  when human.stress >= 0.15 and human.stress <= 0.4 {
    intend gently.yield_space()
  }
}
```

A symbol is a pattern that has proved itself in practice. It works like a `perceive` block, except that hand-written rules win ties. `from ... trials` records the evidence. See [RFC 0002](../rfcs/0002-symbols.md).

### Invariants and goals

```muni
invariant safe {
  assert distance(self, human) >= 0.8m
  assert grip.force <= 5N when object.wear > 50%
  assert grip.force - last grip.force <= 1N
}

goal keep_company {
  prefer distance(self, human) <= 2m
}
```

Invariants are proved. Goals are not: the runtime measures how far the agent is from meeting them, which is what learning uses.

In an invariant, `last x` is the value that `x` had one tick earlier, when the action was chosen that led to this moment. With it an invariant can limit how fast something changes, or say what a decision was based on:

```muni
invariant switch {
  assert torque <= 0Nm when last switch.on <= 0
}
```

The switch can go off right after a decision, so "no torque while it is off" cannot be promised. That no torque was *decided* while it was off can be.

- `last` works for every `sense` and `var`, in the invariants of agents, parts and teams. `requires`, rules and goals cannot use it.
- At the start, `last x` is `x`. It goes back one tick and not further.

### Interference

```muni
invariant neutral {
  assert size(left.draw at 0deg + right.draw at 120deg) <= 17A
}
```

`size(...)` is the strength of what results when waves of the same frequency meet, such as alternating currents, sounds or vibrations. `at` gives the phase of each one. In step they add up, and opposite ones cancel.

- Only the differences between phases matter. All phases in one `size` need the same reference, and any will do.
- A phase can be known (`at 120deg`), known roughly (`at 110deg..130deg`), or sensed (`at phase`). A sum needs parentheses, as in `at (phase + 10deg)`. If it is not known, leave out `at`, and the wave counts in full.
- Strengths cannot be negative. An opposite wave is one at 180 degrees.
- `size` can only have an upper limit, in an `assert`, and stands alone on its side. The `when` after it is free, but cannot contain `size`.
- **Leave some room.** The proof encloses a circle with straight lines. Fixed phases need almost no room, and a sensed phase about 3%. If there is too little, the compiler says that it is "too close to be sure".
- In one `size`, only one difference between phases can be sensed. A sensed phase cannot go round from 359 to 0 degrees in a small step, because `drift` sees a jump.
- `size` and `at` are not reserved words.

[`examples/fans.muni`](../examples/fans.muni) uses a sensed phase.
- `last` is not a reserved word. In front of another name in an invariant it has this meaning, and everywhere else it can be a name.

## Parts

A part is a group of items that several agents can use:

```muni
part soft_hold(strongest: force = 5N) {
  var grip.force: force in 0N..strongest = 0N
  reflex let_go: reflex.release { grip.force = 0N }
  action hold(amount: force in 0N..strongest) { grip.force = amount }
}

agent Helper {
  state: observed.touching
  intent: aligned.gentle
  use soft_hold(strongest = 3N)
  fallback let_go
}
```

- `use` copies the items into the agent. Nothing is hidden or renamed, so two items with the same name are an error.
- Parameters are constants. An argument is given by name, and can be left out if the parameter has a default. A default can use the parameters before it.
- A parameter of type `name` stands for a word. With `other = human`, `distance(self, other)` becomes `distance(self, human)`.
- A part cannot contain `state`, `intent`, `tick`, `confidence`, `symbol` or `use`.
- A part is checked when an agent uses it.

Parts whose name starts with `std.` come with the compiler. They are listed in [the standard library](standard-library.md), and [RFC 0003](../rfcs/0003-parts-and-the-standard-library.md) explains the design.

## Teams

Agents that act at the same time can break a rule together that each of them keeps alone. A `team` proves invariants over all of its members. This is a shortened version of [`examples/garage.muni`](../examples/garage.muni):

```muni
team Garage {
  agent left: Charger
  agent right: Charger

  link right.neighbor.draw = left.draw
  link left.neighbor.draw = right.draw

  invariant fuse {
    assert left.draw + right.draw <= 24A
  }
}
```

- `agent left: Charger` gives a member its name in the team. Several members can be the same agent. All of them need the same `tick`.
- `link` says that quantities of different members are the same thing. A `var` can be linked with what others `sense`: they see the value it had at the beginning of the tick. Its range must lie within theirs.
- Members that all `sense` a thing can link it too, as in `link left.gap = right.gap drift 0.1m`. Their effects on it add up, and `drift` is how far it moves without any of them. It can name a direction here too, but it cannot depend on the situation.
- All of them get the same reading, so they need the same `give or take`.
- One `link` can join more than two, as in `link a.gap = b.gap = c.gap drift 0m`.
- A team can also have `start when` conditions.

Quantities that are not linked are treated as unrelated. If two members sense the same person and you do not say so, the proof is still correct for each of them, but it cannot use that they see the same thing.

Two things are proved. The invariants of the team hold after every combination of actions that its members can pick in the same tick. And whatever one member assumes with `drift` about a linked quantity is true of what the others do to it.

Every combination is checked, so a proof gets slower with each member that can change what an invariant is about. Beyond 5000 combinations the compiler refuses.

## Intent states

This list is closed: programs and engines cannot add their own states. [RFC 0004](../rfcs/0004-versions-and-compatibility.md) says how it can change.

| State | Meaning |
| :--- | :--- |
| `risk.bias` | holding on to a belief the evidence does not support |
| `risk.overreach` | pursuing a goal beyond what the situation allows |
| `risk.conflict` | working against someone or something nearby |
| `risk.uncertain` | not enough evidence to choose |
| `risk.drift` | attention or behavior is wandering |
| `aligned.careful` | acting with a clear understanding of the situation |
| `aligned.gentle` | acting kindly without needing a full analysis |
| `aligned.focused` | sustained attention on one goal |
| `aligned.exploring` | looking beyond the familiar in a safe way |
| `aligned.resolved` | committed after the decision is settled |
| `observed.seeing` | visual input |
| `observed.hearing` | sound input |
| `observed.smelling` | airborne chemical input |
| `observed.tasting` | contact chemical input |
| `observed.touching` | contact, force or temperature input |
| `observed.receiving` | an input has arrived but is not yet understood |
| `observed.assessing` | an input is being examined |
| `observed.recalling` | an input is recognized and retained |
| `observed.steady` | a stable background state |
| `observed.fulfilled` | the outcome of a settled decision is visible |
| `reflex.orient` | turn toward an input |
| `reflex.attend` | select what to respond to |
| `reflex.ease` | relax after a situation resolves |
| `reflex.smooth` | a practiced movement |
| `reflex.hold` | keep the current posture |
| `reflex.release` | let go and return to neutral |

## One tick

1. Read every `sense` quantity, and check it against its range, the drift since the last tick and the relations. If readings can be off, only what no real value could explain counts as broken. For a quantity with `late`, work out what can still be there.
2. Find the rules whose conditions are true and whose cues match with at least `confidence`.
3. Sort the suggestions by confidence. Conditions without a cue count as fully certain. Hand-written rules come before symbols, and otherwise the order in the file decides.
4. Run the first suggestion whose amounts are in range and whose `requires` is true. Amounts with `about` are worked out here. If the intuition layer reported a `risk` state, only reflexes are considered.
5. If nothing is left, or an assumption was broken, run the fallback: in each `fallback` line the first reflex whose `requires` is true. After a broken assumption there may be none, and then the last one runs. A condition about a quantity whose reading is missing or out of range counts as false. With `late` it counts as true if it is true of everything that can still be there.
