# Playground

Write a Muni program in a browser, see at once whether it is proved, and run it in a simulated world. The page contains the real compiler and runtime as WebAssembly. Nothing is sent anywhere.

**[Open it](https://muniworld.org/playground/)**, or build it yourself. You need Rust, Python 3 and the WebAssembly target:

```bash
rustup target add wasm32-unknown-unknown
```

```bash
playground/build.sh
```

This writes `target/playground/index.html`, a single file that also works without a network. Open it in any browser.

| File | Contents |
| :--- | :--- |
| `src/lib.rs` | Requests and answers as JSON |
| `page.html` | The page, in English and Korean |
| `build.sh` | Puts the page, the examples and the compiler into one file |
| `test.mjs` | Runs every example in the finished page |
