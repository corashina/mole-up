#!/bin/sh
# Builds dist/index.html, a single page that holds the whole game.
set -e
cd "$(dirname "$0")"
cargo build --release --target wasm32-unknown-unknown
wasm-bindgen --target no-modules --no-typescript --out-dir target/web target/wasm32-unknown-unknown/release/mole_prototype.wasm
mkdir -p dist
python3 -I - <<'P'
import base64, gzip, pathlib
glue = pathlib.Path("target/web/mole_prototype.js").read_text()
# The page passes the code in directly, so the lookup of a separate file is not needed (and fails in frames).
glue = glue.replace("script_src = new URL(document.currentScript.src, location.href).toString();", "")
raw = pathlib.Path("target/web/mole_prototype_bg.wasm").read_bytes()
packed = gzip.compress(raw, 9)
page = pathlib.Path("page.html").read_text()
page = page.replace("/*GLUE*/", glue.replace("</script", "<\\/script")).replace("/*WASM*/", base64.b64encode(packed).decode())
pathlib.Path("dist/index.html").write_text(page)
print(f"wasm {len(raw)/1e6:.2f} MB, gzipped {len(packed)/1e6:.2f} MB, page {len(page)/1e6:.2f} MB")
P
