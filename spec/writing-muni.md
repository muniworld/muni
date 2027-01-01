# Writing Muni: a guide for coding AIs

This is for an AI that writes Muni for someone, and for anyone who wants the language on one page. Muni is new, so do not guess its syntax from other languages. Use what is shown here, and look up the rest in the [manual](language.md).

Muni is a programming language in which an AI suggests what an agent does, and a proof shows before the program runs that no suggestion can break its rules.

## How to work

1. Ask what must **never** happen, with numbers and units. That becomes an `invariant`. Do not invent a safety limit: if nobody gave you one, ask, or say clearly that it is a placeholder.
2. Start from the program below or from the [closest example](../examples/), and change one thing at a time.
3. Run `muni check file.muni`. The exit code is 0 only if everything is proved.
4. Fix the **first** error and check again. Later errors are often caused by the first one.
5. When it is proved, run `muni run file.muni --world worst` to see that it is also useful. A program that always falls back is safe and does nothing.
6. Tell the person which numbers you assumed: every range, every `drift` and the effect of every action. The proof is only as true as they are.

**Never make a proof pass by weakening the rule** or by declaring a smaller `drift` than the real one. Change what the agent may do instead.

Install the command on Linux or macOS, and see [muni-cli](https://github.com/muniworld/muni-cli#install) for Windows:

```bash
curl -fsSL https://raw.githubusercontent.com/muniworld/muni-cli/main/install.sh | sh
```

Without a computer to install it on, the [playground](https://muniworld.org/playground/) has the same compiler.

## A complete program

This is proved as it stands.

```muni
// A greenhouse. An AI decides when to heat. The plants never freeze or cook.
agent Greenhouse {
  state: observed.assessing
  intent: aligned.careful
  tick: 1min

  // Measured. `drift` is how far it can move by itself in one tick.
  sense air: temperature in -20degC..60degC drift 0.5degC
  sense leaves.droop: ratio in 0..1 drift 5%
  // Set by the program. Staying in the range is proved too.
  var heater: power in 0kW..2kW = 0kW

  start when air >= 12degC and air <= 28degC

  // Reflexes have no parameters. Together these two cover every temperature.
  reflex warm_up requires air <= 20degC {
    air += 1degC
    heater = 2kW
  }
  reflex let_air_in requires air >= 20degC {
    air -= 1degC
    heater = 0kW
  }
  fallback warm_up else let_air_in

  // The AI may pick any `share` in the range, so `requires` leaves room for
  // the effect (up to 1degC) and the drift (0.5degC).
  action heat(share: ratio in 0..1)
    requires air >= 10.5degC and air + share * 1degC <= 29.5degC
  {
    air += share * 1degC
    heater = share * 2kW
  }
  action rest requires air >= 10.5degC and air <= 29.5degC {
    heater = 0kW
  }

  // What the AI is asked, and what it may suggest. The first allowed one runs.
  perceive plants {
    when leaves.droop is sensed with "cold and limp" {
      intend gently.heat()
      intend rest
    }
    when air >= 15degC and air <= 25degC {
      intend rest
    }
  }

  invariant alive {
    assert air >= 10degC
    assert air <= 30degC
  }
}
```

## The rules that matter most

- **Numbers carry units, without a space**: `0.5degC`, `2kW`, `1.5m/s`. Only a `ratio` has none. The type comes after the colon and is a word such as `temperature` or `power`.
- **There are no semicolons, `if`, loops, functions, `or`, `!`, `min` or `max`.** Line breaks have no meaning.
- **For several cases, write several reflexes, actions or `when` blocks**, each with its own condition.
- **Conditions are joined with `and`**, without parentheses around them. Each compares two sides once. This holds for `requires`, `when`, `start when` and `guard`.
- **One side of `*` must be a constant**, and so must the right side of `/`.
- **A `sense` quantity is moved with `+=` or `-=`**, because an action only pushes the world. It then needs a `drift`. A `var` can also be set with `=`.
- **Every right-hand side uses the values from before the action.** Each quantity is changed at most once in an action.
- **Every parameter has a range**, and the AI may pick any value in it.
- **States have two parts**: `state` is `observed.` and a word, `intent` is `aligned.` and a word. `muni intents` lists them. `observed.assessing` and `aligned.careful` fit most programs.

## The order of a program

| Item | Shape |
| :--- | :--- |
| Constant, outside the agent | `const LIMIT = 30degC` |
| Measured quantity | `sense name: type in low..high drift amount` |
| A sensor that is not exact, or slow | `sense name: type in low..high give or take error late time drift amount` |
| Own quantity | `var name: type in low..high = start` |
| Condition for starting | `start when a >= 1m and b <= 0.5` |
| Fixed response | `reflex name requires condition { changes }` |
| What the AI can choose | `action name(p: type in low..high) requires condition { changes }` |
| Safe response | `fallback first else second else third` |
| When to ask the AI | `perceive name { when x is sensed with "a cue" { intend gently.action() } }` |
| What must never fail | `invariant name { assert x <= 5N }` |
| What would be nice | `goal name { prefer x <= 2m }` |

In an `invariant`, write one `assert` for each rule. An `assert` can have a condition, as in `assert speed <= 1m/s when gap <= 2m`.

`gently`, `calmly` and `firmly` pick from the lower, middle and upper third of the range of every parameter. `intend heat()` leaves the whole range open, and `intend heat(0.2)` fixes it.

## Common mistakes

Each of these is the program above with one thing changed, and the message that `muni check` gives. A test keeps this table true.

| Instead of | Write | Message | Why |
| :--- | :--- | :--- | :--- |
| `state: assessing` | `state: observed.assessing` | ``expected two parts such as `observed.assessing`, found `assessing` `` | A state has two parts |
| `intent: careful` | `intent: aligned.careful` | ``expected two parts such as `aligned.careful`, found `careful` `` | The same |
| `tick: 1min;` | `tick: 1min` | ``unexpected character `;` `` | Nothing ends with a semicolon |
| `tick: 60` | `tick: 1min` | `expected time, found ratio` | A number without a unit is a `ratio` |
| `assert air >= 10` | `assert air >= 10degC` | `expected temperature, found ratio` | The same |
| `-20 degC..60 degC` | `-20degC..60degC` | ``expected `..`, found `degC` `` | No space before a unit |
| `assert air <= 30°C` | `assert air <= 30degC` | ``unexpected character `°` `` | Units are written in plain letters |
| `heater: kW in` | `heater: power in` | ``unknown type `kW` `` | The type is a word, and the unit belongs to the numbers |
| `power in 0kW..2kW` | `power in 0kW..2kW = 0kW` | ``expected `=`, found `start` `` | A `var` needs a value to start with |
| `heat(share: ratio)` | `heat(share: ratio in 0..1)` | ``expected `in`, found `)` `` | The AI needs to know its limits |
| `leaves.droop is "cold and limp"` | `leaves.droop is sensed with "cold and limp"` | ``expected `sensed`, found a text`` | The words are `is sensed with` |
| `leaves.droop = 1` | `leaves.droop is sensed with "cold and limp"` | ``expected a comparison such as `>=`, found `=` `` | `=` only changes a `var` |
| `(air >= 12degC) and` | `air >= 12degC and` | ``expected `)`, found `>=` `` | Parentheses are for arithmetic |
| `air >= 15degC or air <= 25degC` | `air >= 15degC and air <= 25degC` | ``expected `{`, found `or` `` | For "or", write two `when` blocks |
| `air >= 15degC && air <= 25degC` | `air >= 15degC and air <= 25degC` | ``unexpected character `&` `` | It is the word `and` |
| `assert air >= 10degC and air <= 30degC` | `assert air >= 10degC` | ``expected `assert`, found `and` `` | One `assert` for each rule |
| `assert 10degC <= air <= 30degC` | `assert air >= 10degC` | ``expected `assert`, found `<=` `` | The same |
| `air = 20degC` | `air += 1degC` | `a sensed quantity cannot be set directly` | An action pushes the world and cannot decide what a sensor shows |
| `share * heater` | `share * 2kW` | `cannot multiply two changing values` | One side has to be a constant |
| `rest()` | `intend rest` | ``expected `intend`, found `rest` `` | The program suggests, it does not call |
| `fallback rest` | `fallback warm_up else let_air_in` | `` `rest` cannot be the fallback`` | Only a `reflex` can, because the AI has no say in it |

## When the world surprises it

While a reading is missing or an assumption is broken, only the `fallback` runs, and no `action` does. So the `fallback` must be able to bring everything that moves to rest, from any state that the program allows: also a robot that is going backwards. `fallback stand else stop_backing else brake` tries the calmest first. A program can be proved without this and still never recover.

## When it cannot be proved

`cannot prove that ... holds after ...` comes with a counterexample: numbers with which one step breaks the rule. Read it as a story. Before the step the value was allowed, then the action moved it, then the world drifted.

| What you see | What to do |
| :--- | :--- |
| `holds after` an action | Let its `requires` leave room for the largest effect **and** the drift. For a limit of 30 with a step of up to 1 and a drift of 0.5, that is `air + share * 1degC <= 29.5degC` |
| `holds after` a reflex | The same, or split it into two reflexes for different situations |
| `there are situations in which no fallback is allowed` | The `requires` of the reflexes in the `fallback` line have to cover every value that the ranges and invariants allow. Let them overlap at the edge |
| `holds when the agent starts` | Add the condition to `start when` |
| The counterexample starts in a situation that can never happen | Say so with one more `invariant`. It is proved too |
| Something needs time to stop | Let the invariant keep room for that, as in `assert gap >= 2m + 1.5s * speed` |
| `this quantity can jump, so an effect on it means nothing` | Give the `sense` a `drift` |

Changing the numbers a little at random rarely helps. Work out the room that is needed: **room = largest effect + largest drift**.

## Newer features

These need version 0.3.3 of the compiler. `muni --version` tells you which one you have. If it is older, use `cargo install --git https://github.com/muniworld/muni-cli`, or do without them.

- `drift down 1.5m/s * tick` limits one direction only, and `drift up 5degC drift up 1degC when level >= 10cm` depends on the situation.
- `last x` in an invariant is the value one tick earlier: `assert torque - last torque <= 2Nm`.
- `relation gauges { assume a - b <= 1Nm }` says how sensed quantities belong together.
- `assert size(left at 0deg + right at 120deg) <= 17A` limits what results when waves meet.

These need the version after 0.3.3:

- `intend walk(about (gap - 1m) / 1s)` runs with the allowed value nearest to what is asked for. Use it instead of a list of smaller and smaller numbers. If only negative values are allowed, the nearest one is negative, so give each direction its own action if that would be wrong. The `requires` has to compare that parameter with `<=` or `>=`.
- `sense gap: length in 0m..5m give or take 2cm drift 3cm` says how far a reading can be off. The invariants are then about the real gap, and every `requires` needs that much more room. Ask the person how exact their sensor is, and do not make the number up.
- `reflex firm requires lean >= 30% and gap is sensed {}` runs only if there is a reading. `everything is sensed` asks for all of them. Put what happens without it after `else` in the `fallback`. Only a `reflex` can ask this.

## Before you hand it over

- `muni check` says `proved`, and you have run it. If you could not run it, say that the program is unchecked.
- There is no warning that you have not explained. A warning often means that the proof says less than it seems to.
- At least one `invariant` says what the person asked for, in their numbers.
- You have listed the assumptions, and said that Muni is a research prototype that must not be relied on to keep people safe. [Guarantees and limits](guarantees.md) has the details.

## More

- [The language](language.md), [its standard library](standard-library.md), and [what is guaranteed](guarantees.md)
- [Examples](../examples/), all of them proved except `rejected.muni`
- [Connecting a model](engine-protocol.md) or [a simulator](world-protocol.md), with lines of JSON
- [Experience](experience.md): what was done and what came of it, written down by a run
