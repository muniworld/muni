# RFC 0016: What was done, and what came of it

Status: accepted, implemented in the version after 0.3.3. [Experience](../spec/experience.md) describes the format.

## Problem

Muni has an intuition layer: an engine that looks at a reading and says how well it matches a cue. It answers from the present alone. The question holds one value, the cue and what the agent says about itself, and nothing about earlier ticks or about causes. That is how intuition works in people too. Somebody who has held many hands does not go through them one by one. They look at this hand, now.

But people got there by doing it many times and seeing what came of it. In Muni nothing of that is kept. The built-in engine compares a word in the cue with a number, and it is the same after a thousand walks as before the first. An engine from elsewhere brings its own experience, and it is not about this robot and these people.

Most of what is needed exists already, in pieces:

| What | Where it is today | What is missing |
| :--- | :--- | :--- |
| The situation | `values` in the record of a tick, as in `muni run --trace` | A reading that did not come looks like the last one that did |
| What was suggested and done | `candidates`, `action`, `args`, `fallback` | |
| What came of it | The record of the next tick | Nothing puts the two together. `muni practice` does, but only keeps how far the goals were |
| Where it comes from | | Nothing says whether it happened in a simulator or on a device |
| How often | | Each tick stands alone |

It is tempting to add what caused the result. This proposal does not, because a cause would be a guess. What was there, what was done and what came of it are facts.

## Proposal

**1. An experience is one line of JSON.**

```json
{"from":"simulator","agent":"Follower","situation":{"distance(self, human)":2.75,"human.hand":0.5},"suggestion":[{"action":"walk","verdict":"ran"},{"action":"walk","verdict":"outranked"}],"did":{"action":"walk","args":{"pace":1.2},"fallback":false},"noticed":[],"result":{"situation":{"distance(self, human)":2.75,"human.hand":0.5},"noticed":[],"goal_gap":0.35,"kept":true},"times":4}
```

| Field | Meaning |
| :--- | :--- |
| `from` | `device` or `simulator` |
| `situation` | What was read and what the agent knows itself, in base units. `null` if no reading came |
| `suggestion` | What the intuition layer and the rules suggested, and what became of it |
| `did` | What ran. In a team one entry for each member |
| `noticed` | What was broken, as the runtime reported it |
| `result` | What was read one tick later, what was noticed then, how far the goals were, and whether every invariant held |
| `times` | How often exactly this happened |

There is no field for a cause. A program that is tested with faults on purpose may say at the beginning of a run which ones it put in. That is also something that was done.

**2. The same act can have different results, and all of them are kept.**

Lines are counted together only if the situation, the act **and the result** are the same. Otherwise the first result would stand for all the others. A broken assumption or a broken invariant is never counted together with anything else, so it cannot get lost in a large number.

**3. The runtime only writes.**

It never reads experiences, and no decision depends on them. They are written if somebody asks for it. Whoever makes an engine can read them between two runs, as `muni practice` already does with its lessons. In the moment of a decision an engine still sees only the present.

## Why this is safe

- Nothing that is accepted, proved or run changes. The record is written after the decision.
- What an engine learns from it can only change what it suggests. It cannot change a `requires`, an `invariant`, a `drift` or any other line of the program, and every suggestion is still checked against the proof. So an engine that learned something wrong is less useful and not less safe.
- Experience is no reason to trust a declaration more. A `drift` that was never exceeded in a million ticks is still an assumption.
- Readings can say a lot about people: when somebody is tired, or when they are at home. So nothing is kept unless somebody asks, it stays in the file that they name, and the manual has to say so.

## What was tried

[The robot that walks with somebody](../examples/follower.muni) walked 20 times for 1,000 ticks in the simulator. Distances were rounded to 10 cm and speeds to 0.1 m/s. A result counted as good if all goals were met one tick later.

- Of 19,980 moments, 98% belonged to a situation and an act that had both a good and a bad result at some time. So a record that keeps one result for each situation would be wrong nearly everywhere.
- Little experience misleads. For the 14 cases that were seen at least 100 times and had both results, we drew a few of their moments at random and asked whether more than half had gone well:

| Moments | How far off the share of good results is, on average | How often "mostly good" and "mostly bad" are mixed up |
| :--- | :--- | :--- |
| 1 | 36% | 28% |
| 3 | 20% | 20% |
| 10 | 10% | 13% |
| 30 | 6% | 6% |
| 100 | 3% | 3% |

That is why `times` belongs to the record: whoever uses it can see how little something is based on.

This was a simulator, which moves people at random. It says nothing about how real people react, and nothing about whether an engine gets better with such a record.

## Alternatives

- **Keep the record of every tick**, as `--trace` does. It has nearly everything, and everybody who reads it has to put the ticks together again and to guess which readings were missing. It also grows without end.
- **Write down what made the difference.** That needs a guess about causes, or many repetitions with one thing changed. It can be worked out from the record later, by whoever wants to, and does not have to be part of it.
- **Let the runtime weigh its suggestions by experience.** Then a decision would depend on a file that grows, two runs of the same program would differ, and nobody could repeat what happened.

## Decided while it was implemented

- **How alike two situations have to be.** Values are rounded to a twentieth of their range, or to what stands after `give or take` if that is more. In the 20 walks, 19,980 moments then became 2,908 lines. With a hundredth of the range there were 18,816, so nearly nothing was counted. Lines about something broken are not rounded.
- **`muni practice` keeps its own lessons.** They say what the engine answered to each cue, which it needs to learn. An experience says what the agent did.

## Open questions

- **Is one tick later soon enough?** What somebody feels about being held shows after seconds and not after 100 ms.
