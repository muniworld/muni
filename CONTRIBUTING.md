# Contributing to Muni

Thank you for looking. Questions, doubts and half-finished ideas are welcome, in any language.

## Ways to help

| If you… | You could… |
| :--- | :--- |
| have five minutes | answer the [survey](https://muniworld.org/survey/) about how words feel |
| like to break things | look for a program that is proved and still breaks its rule |
| know a real system well | [describe it](https://github.com/muniworld/muni/issues/new?template=example.yml), and we work out the rule together |
| work with models or simulators | connect one through the [engine](spec/engine-protocol.md) or [world](spec/world-protocol.md) protocol, in any language |
| write Rust | pick one of the first tasks below |
| speak another language | correct or add a README, starting with a [translation issue](https://github.com/muniworld/muni/issues/new?template=translation.yml) |
| are new here | tell us where you got stuck. You only see it for the first time once |

## Start

You need [Rust](https://rustup.rs) 1.82 or later.

```bash
git clone https://github.com/muniworld/muni
```

```bash
cd muni && cargo test
```

To try a program from the examples folder, install the [`muni` command](https://github.com/muniworld/muni-cli) and run it:

```bash
muni run examples/room.muni --world worst
```

To see a change to the compiler in a browser, build the [playground](playground/).

## First tasks

None of these needs a deep knowledge of the prover. The [good first issues](https://github.com/muniworld/muni/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22) describe them in more detail. Comment on one to say that you are working on it, so that nobody does it twice.

- **An example from a new field**, such as [a greenhouse](https://github.com/muniworld/muni/issues/13), [a train or elevator door](https://github.com/muniworld/muni/issues/14) or a swimming pool. Start from [`examples/room.muni`](examples/room.muni).
- **[A bridge to another simulator](https://github.com/muniworld/muni/issues/16).** [`bridges/room.py`](bridges/room.py) shows how little is needed.
- **[An intuition engine that asks a language model](https://github.com/muniworld/muni/issues/15).** The [protocol](spec/engine-protocol.md) is one line of JSON for each question.
- **A clearer error message.** If one confused you, that is reason enough.
- **[Muni in your language](https://github.com/muniworld/muni/issues/17).** A README, or [the story](docs/story.md) that the language comes from.
- **Editor support** for your editor. Colors for Visual Studio Code are in [muni-cli](https://github.com/muniworld/muni-cli/tree/main/editors/vscode), and `muni lsp` works with any language server client.

## Before you open a pull request

These two commands should pass. CI runs them as well.

```bash
cargo test
```

```bash
cargo clippy --all-targets -- -D warnings
```

- If you change the kernel, the proofs or the runtime, also run `python3 planted/planted.py`. It takes a few minutes. If you add code that a promise depends on, plant a mistake in it.
- Keep a pull request to one thing. Small ones are reviewed sooner.
- A bug fix comes with a test that failed before.
- New syntax, or anything that a proof relies on, starts with an [RFC](rfcs/README.md). An issue is enough to find out whether an idea is worth one.
- The [kernel](compiler/src/proof/kernel.rs) decides what counts as proved, so it stays small. A change to it needs a very good reason.
- You may use AI tools. You answer for what you send, so please read and understand it first.

By contributing you agree that your work is released under the [MIT license](LICENSE). Please follow our [code of conduct](CODE_OF_CONDUCT.md).
