# RFCs

An RFC records a decision about Muni and the reasons for it. The [`spec/`](../spec/) folder says what is true today, and the RFCs say why.

| Number | Title | Status |
| :--- | :--- | :--- |
| [0001](0001-dual-layer-execution.md) | Dual-layer execution | accepted, implemented in version 0.1 |
| [0002](0002-symbols.md) | Symbols | accepted, implemented in version 0.1 apart from learning |
| [0003](0003-parts-and-the-standard-library.md) | Parts and the standard library | accepted, implemented in version 0.2 |
| [0004](0004-versions-and-compatibility.md) | Versions and compatibility | accepted, in force since version 0.2 |
| [0005](0005-quantities-beyond-robots.md) | Quantities beyond robots | accepted, implemented in version 0.3 |
| [0006](0006-the-world-protocol.md) | The world protocol | accepted, implemented in version 0.3 |
| [0007](0007-teams.md) | Teams | accepted, implemented in version 0.3 |
| [0008](0008-short-numbers.md) | Short numbers | accepted, implemented in version 0.3.1 |
| [0009](0009-fallbacks-that-fit-the-situation.md) | Fallbacks that fit the situation | accepted, implemented in version 0.3.2 |
| [0010](0010-drift-in-one-direction.md) | Drift in one direction | accepted, implemented in version 0.3.3 |
| [0011](0011-the-value-before.md) | What a decision was based on | accepted, implemented in version 0.3.3 |
| [0012](0012-or.md) | `or` after `when` | proposed |
| [0013](0013-relations-and-interference.md) | Relations and interference | accepted, implemented in version 0.3.3 |
| [0014](0014-as-much-as-is-allowed.md) | As much as is allowed | accepted, implemented in the version after 0.3.3 |
| [0015](0015-what-a-reading-says.md) | What a reading says | accepted in part: `give or take` and `is sensed` are implemented in the version after 0.3.3 |
| [0016](0016-what-was-done-and-what-came-of-it.md) | What was done, and what came of it | accepted, implemented in the version after 0.3.3 |
| [0017](0017-what-can-still-be-there.md) | What can still be there | accepted, implemented in the version after 0.3.3 |

## When to write one

Write an RFC for a change that programs, engines or proofs depend on:

- new syntax, or a new meaning for existing syntax,
- anything that a proof assumes or the kernel accepts,
- the list of intent states, or the engine protocol,
- a new module of the standard library, or a changed promise of an existing part.

Fixing a bug, improving a message, making something faster or adding an example does not need one.

## How it works

1. Copy the headings below into a file with the next free number, and open a pull request. The status is `proposed`.
2. Discuss it there. An RFC that changes what a proof means has to say why proofs stay correct.
3. It is merged as `accepted` or `rejected`. Rejected ideas are kept, so that the reasons are not lost.
4. When it is implemented, the status names the version, and the [change log](../CHANGELOG.md) says what changed for others. A later RFC can replace it, and then the status names that one.

Headings: Status, Problem, Proposal, Why this is safe, Alternatives, Open questions.
