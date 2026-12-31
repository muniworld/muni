# For coding agents

Muni is a programming language in which an AI suggests what an agent does, and a proof shows before the program runs that no suggestion can break its rules.

**To write a Muni program**, read [the guide for coding AIs](spec/writing-muni.md) first. Do not guess the syntax from other languages, and check every program with `muni check`.

**To change this repository**, read [CONTRIBUTING](CONTRIBUTING.md). In short:

- `cargo test` and `cargo clippy --all-targets -- -D warnings` have to pass.
- New syntax, or anything that a proof relies on, starts with an [RFC](rfcs/README.md).
- Do not change the [kernel](compiler/src/proof/kernel.rs) without a very good reason.
- Programs in the manual, the guide and the web pages are tested. When an error message changes, update the table in the guide.
- The web pages are made by [`site/build.py`](site/build.py). GitHub Pages publishes them, and the Worker in [`worker/`](worker/index.js) shows them at [muniworld.org](https://muniworld.org/).
