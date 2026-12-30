#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
command -v wasm-tools >/dev/null || { echo 'wasm-tools required (cargo install wasm-tools)' >&2; exit 2; }
wasm-tools validate stage/game.wasm
python3 - <<'PY'
import json, pathlib
p=pathlib.Path('stage')
manifest=json.loads((p/'game.json').read_text())
module=p/'game.wasm'
assert manifest.get('engine') == 'wasm-v1'
names=[c['action'] for c in manifest['controls']]
assert len(set(names)) == len(names) and all(len(n) <= 32 for n in names), 'Iris takes no action name over 32 characters'
assert module.is_file() and 0 < module.stat().st_size <= 4*1024*1024
print(f"manifest: valid wasm-v1; module: {module.stat().st_size} bytes")
PY
