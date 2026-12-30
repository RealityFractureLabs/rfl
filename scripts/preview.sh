#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
python3 - <<'PY'
from pathlib import Path
import base64
import shutil
out = Path("target/preview")
out.mkdir(parents=True, exist_ok=True)
for name in ("index.html", "host.js"):
    shutil.copyfile(Path("preview") / name, out / name)
wasm = base64.b64encode(Path("stage/game.wasm").read_bytes()).decode("ascii")
(out / "game.js").write_text(f"self.RFL_WASM='{wasm}';\n", encoding="utf-8")
PY
