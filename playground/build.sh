#!/bin/sh
# Builds the playground as one file that also works without a network:
#   rustup target add wasm32-unknown-unknown
#   playground/build.sh          (writes target/playground/index.html)
set -eu
cd "$(dirname "$0")/.."
cargo build --locked -p muni-playground --target wasm32-unknown-unknown --profile web
python3 - <<'PY'
import base64, json, pathlib
names = ["observer", "follower", "balance", "room", "heat_pump", "kettle", "chip", "fans", "battery", "garage", "tank", "gripper", "cart", "rejected"]
examples = [{"name": n, "source": pathlib.Path(f"examples/{n}.muni").read_text("utf-8")} for n in names]
wasm = pathlib.Path("target/wasm32-unknown-unknown/web/muni_playground.wasm").read_bytes()
page = pathlib.Path("playground/page.html").read_text("utf-8")
for mark, text in [("EXAMPLES_JSON", json.dumps(examples, ensure_ascii=False).replace("<", "\\u003c")), ("WASM_BASE64", base64.b64encode(wasm).decode())]:
    assert page.count(mark) == 1, mark
    page = page.replace(mark, text)
out = pathlib.Path("target/playground/index.html")
out.parent.mkdir(parents=True, exist_ok=True)
out.write_text(page, "utf-8")
print(out, f"{len(page) // 1024} kB")
PY
