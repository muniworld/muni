# RFC 0017: What can still be there

Status: accepted, implemented in the version after 0.3.3

## Problem

A sensor does not show the world. What it shows is itself a result: something was there, and some time later a needle moved. It can move late, it can stop moving, it can be silent, and what it is measured against can be unclear. Often several of these happen together, and from a single reading nobody can tell which.

So the question is not how to get a better number. It is **what an agent should do while it does not know exactly what is there.**

### What works today

| What is unclear | What a program can say | What happens then |
| :--- | :--- | :--- |
| The reading is a little off | `give or take 2cm` | Promises hold for everything that fits the reading |
| It is unclear what the reading is measured against | The promise is about both, as in `assert ankle + board <= 7deg` | The sum counts, and no view has to be the right one |
| One of two sensors is wrong | A `relation` between them, and a `requires` for each | The fallback runs as soon as they do not fit together, and until then an action has to be safe for both |
| No reading comes | `is sensed` in a reflex | The fallback runs, from the first tick on |
| **The reading is late** | Nothing | The promise is broken, and the program is proved |
| **Nothing comes for a moment, or several of these happen together** | Only the fallback | The agent forgets what it knew a moment ago |

### Late is not a little off

A chip has to stay below 85 degC. A good platinum thermometer is off by 0.3 degC, but it needs 9.4 seconds to follow most of a change. A cheaper sensor that is off by 0.5 degC and follows at once is the safer one. How far a late sensor is behind depends on how fast the thing changes, so no fixed number after `give or take` describes it: it is too small when something happens, and too large when nothing does.

The agent is often the one who makes it change. It turns the power up, the reading does not move yet, and it turns the power up again.

## Proposal

**1. `late` says how long a sensor takes.**

```muni
sense gap: length in 0m..5m give or take 2cm late 300ms drift 3cm
```

- It stands after `give or take` and before `drift`.
- It is the average age of what the sensor shows. That covers a sensor that shows what was there 300 ms ago, and one that follows slowly and has made 63% of a change after 300 ms, as data sheets say it. It also covers anything between the two, as long as a change shows step by step and never overshoots.
- It is a promise by whoever writes the program, like `drift`, and no proof can check it. `late 0s` is allowed.

**2. The runtime keeps everything that can still be there.**

For a quantity with `late`, it no longer works with one number but with a lowest and a highest one. At every tick

- both move by what the agent itself did and by the `drift`,
- a reading that comes takes away what does not fit it, with its error and its age,
- if no reading comes, nothing is taken away, and the two move apart.

So an agent that has not seen anything for a moment still knows something, and a little less at every tick.

**3. An action runs only if it is allowed for all of it.**

- `start` and `requires` have to be true from the lowest to the highest value. The less an agent knows, the more careful it gets, and nobody has to write that down.
- If no action is left, the fallback runs, as always. The last reflex of a `fallback` line has to be safe everywhere, because it may be unclear whether the others are allowed.
- `when`, and amounts that are only wishes, use the middle. Nothing that is proved depends on them.
- An action cannot use a late quantity to work out an amount by itself. It takes the amount as a parameter, and `about` or the runtime makes it fit.

**4. If nothing can be there any more, something is wrong.**

If a reading fits nothing that is still possible, an assumption was broken. The record says so and the fallback runs. Which one it was, it does not say: the sensor, the `drift` and the brakes look the same from here.

A missing reading is then no broken assumption by itself, but only for quantities with `late`. `gap is sensed` still tells whether one came at this tick.

## Why this is safe

- The real value is always between the two numbers, as long as what was declared is true. So a `requires` that holds for all of them also holds for the real one. The proof can then treat the name as what is really there, as it did before `give or take`. The kernel does not change.
- New and trusted is the code in the runtime that moves the two numbers. It only adds and compares exact numbers. It needs tests that share no code with it, and planted mistakes: an age that is ignored, an act that is forgotten, a range that gets smaller without a reading.
- How far a late reading can be behind follows from its average age alone: whatever mixture of older moments it shows, it cannot be further behind than the quickest changes that fit this average. Nothing has to be known about how the sensor works.

### What it does not solve

- **A sensor that stops moving and stays believable.** If it shows one metre and a person could be standing still, nothing contradicts it. No program can notice that with this sensor alone. A second sensor can, and a `relation` and a `requires` for each of them already say so today.
- **A wrong `late`, `drift` or `give or take`.** Nothing is promised then.
- **Sensors that overshoot**, and values that go up and down a lot within one tick.

## What was tried

Before anything was implemented, these were simulations with the rules written by hand, and not proofs.

**The chip**, 200 runs of 100 minutes with an AI that always asks for full power. Each cell says in how many runs the chip got hotter than 85 degC, and the average power:

| | Platinum, 9.4 s | Thermistor, 15 s |
| :--- | :--- | :--- |
| Only the error is known | 199, 671 W | 199, 671 W |
| The limit is 3 degC lower | 4, 648 W | 40, 649 W |
| As proposed | 0, 662 W | 0, 660 W |

Fixed room costs more power and still breaks the rule. With a sensor that follows at once, the proposal does exactly the same as a program with `give or take`.

**A robot behind a person**, which has to stay 50 cm away and would like to be at 60 cm. It sees to 2 cm, and the person comes up to 3 cm closer in 100 ms. 200 runs of one minute, and a run counts as broken if the robot was nearer than 50 cm once:

| | `give or take` as today | Fixed room for the worst case | As proposed |
| :--- | :--- | :--- | :--- |
| 300 ms late | 200 broken, average distance 244 cm | 0, 111 cm | 0, 66 cm |
| One second of every ten without a reading | 0, 68 cm, an alarm in each run | 0, 81 cm, an alarm in each run | 0, 60 cm, no alarm |
| Both | 192, 294 cm | 0, 119 cm | 0, 69 cm |
| The sensor stops moving | 120 | 108 | 107 |
| The sensor stops moving, and there is a second one | | | 0 |
| All of it together, and a second sensor | | | 0, 116 cm |

- The late sensor made today's robot both dangerous and shy: it believed its `drift` was broken and backed away again and again.
- The sensor that stops moving is the row that this proposal does not change. Only the second sensor does.
- A sensor that shows what was there 300 ms ago was tried as well, and as proposed there were no broken runs either.

`late` was an error in this place, so no program changes its meaning.

With the implementation:

- 240 random programs with two late sensors, errors, effects that depend on what is there, and fallbacks that nobody knows to be allowed. The 158 that were proved ran in 32 worlds each, which share no code with the runtime. They mix earlier moments in the way that hides most, and in half of them a quarter of the readings never came. At every tick, what was there was within what the runtime thought possible, every promise held, and there was no false alarm.
- This found two mistakes on the way. Where the runtime shortened what it remembers about old ticks, it could take a distance for a little smaller than it can be.
- A reading also has to be allowed to be as old as the moment right before a tick began, because something can change at the very beginning of a tick. So at the start, 300 ms with ticks of 100 ms count as four times the `drift`.
- [`examples/chip.muni`](../examples/chip.muni) is the chip with the platinum thermometer.

## Decided while it was implemented

- **What counts at the start.** Only the `drift` has moved the quantity. If a direction of it has no limit, everything is possible in that direction, and an agent that needs to know more does not start. Nobody has to promise that the sensor was still.
- **Cues and goals** use the middle too, like `when`.

## Alternatives

- **A larger `give or take`.** It works if somebody finds the worst case and proves that nothing moves faster. It then pays for the worst case in every tick.
- **Let the program estimate** what is there, with a `var` that it moves by itself. Nothing connects this `var` with the world, so no promise about the world follows from it.
- **The most likely value**, as filters in robots work it out. It is a better single number, and useful as a wish. But a promise about the most likely case is broken in the others.
- **Stop as soon as anything is unclear.** That is right for a saw. A robot that holds somebody must not let go because a reading came late.

## Open questions

- **Should missing readings be bridged for every quantity, and not only for those with `late`?** It would be simpler to explain, and it would change what existing programs do.
- **Should an agent be able to do something in order to know more**, such as to slow down until the two numbers are close again? It could ask how far apart they are.
