#!/usr/bin/env bash
set -euo pipefail
if [[ -f "$HOME/.cargo/env" ]]; then
  # shellcheck disable=SC1091
  source "$HOME/.cargo/env"
fi
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DX="${DIOXUS_CLI:-}"
if [[ -z "$DX" ]]; then
  if [[ -x "$HOME/.local/dioxus-cli-0.7.10/dx" ]]; then
    DX="$HOME/.local/dioxus-cli-0.7.10/dx"
  else
    DX="dx"
  fi
fi
cd "$ROOT"
rm -rf "$ROOT/dist"
"$DX" bundle --web --release --out-dir "$ROOT/dist"
if [[ -f "$ROOT/dist/public/index.html" ]]; then
  shopt -s dotglob
  mv "$ROOT/dist/public/"* "$ROOT/dist/"
  rmdir "$ROOT/dist/public"
fi
mkdir -p "$ROOT/dist/fonts" "$ROOT/dist/assets"
cp "$ROOT/public/mark.svg" "$ROOT/dist/mark.svg"
cp "$ROOT/public/assets/mark.svg" "$ROOT/dist/assets/mark.svg"
cp "$ROOT/public/fonts/AtkinsonHyperlegibleNext-Variable.ttf" "$ROOT/dist/fonts/AtkinsonHyperlegibleNext-Variable.ttf"
python3 - <<PY
from pathlib import Path
import re
dist = Path("$ROOT/dist")
html = (dist / "index.html").read_text()
js_name = re.search(r"saveadish-ui-[^\"/]+\\.js", html).group(0)
js = (dist / "assets" / js_name).read_text()
wasm_name = re.search(r"saveadish-ui_bg-[^\"/]+\\.wasm", js).group(0)
keep = {js_name, wasm_name}
for path in (dist / "assets").iterdir():
    if path.suffix in {".js", ".wasm"} and path.name not in keep:
        path.unlink()
print(f"Using {js_name} and {wasm_name}")
PY
test -f "$ROOT/dist/index.html"
echo "Built $ROOT/dist"
