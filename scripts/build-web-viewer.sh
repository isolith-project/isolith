#!/usr/bin/env bash
# WEB-VIEWER-SPIKE build: compile the oep-web-viewer wasm (a wasm32 build of
# the oep-viewer CPU rasterizer + the spike crate's STL reader) and inject it
# as base64 into docs-site/viewer.html.
#
# Output: docs-site/viewer.html — ONE self-contained file that renders a
# dropped STL in the browser with zero network (works from file:// and from
# the air-gap oep-docs static server, offline).
#
# Usage: scripts/build-web-viewer.sh [wasm-profile]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PROFILE="${1:-release}"
TARGET="wasm32-unknown-unknown"
NAME="oep_web_viewer"
SRC="$ROOT/target/$TARGET/$PROFILE/$NAME.wasm"
TEMPLATE="$ROOT/docs-site/viewer.template.html"
OUT="$ROOT/docs-site/viewer.html"

# 1. Build wasm32.
if ! rustup target list --installed | grep -q "$TARGET"; then
  rustup target add "$TARGET"
fi
echo "[build-web-viewer] cargo build -p oep-web-viewer --$PROFILE --target $TARGET"
(cd "$ROOT" && CARGO_PROFILE_RELEASE_LTO=true CARGO_PROFILE_RELEASE_OPT_LEVEL="s" \
  cargo build -p oep-web-viewer --"$PROFILE" --target "$TARGET")

[ -f "$SRC" ] || { echo "missing $SRC" >&2; exit 1; }

B64="$(base64 -w0 "$SRC")"
B64_TMP="$(mktemp)"
printf '%s' "$B64" > "$B64_TMP"
trap 'rm -f "$B64_TMP"' EXIT

# 2. Inject into the page (base64 via a temp file: too large for argv).
python3 - "$TEMPLATE" "$OUT" "$B64_TMP" <<'PY'
import sys
tpl, out, b64path = sys.argv[1], sys.argv[2], sys.argv[3]
b64 = open(b64path, encoding="ascii").read().strip()
html = open(tpl, encoding="utf-8").read()
assert "__OEP_WASM_BASE64__" in html, "template placeholder missing"
html = html.replace("__OEP_WASM_BASE64__", b64)
open(out, "w", encoding="utf-8").write(html)
PY

WASM_BYTES="$(stat -c %s "$SRC")"
HTML_BYTES="$(stat -c %s "$OUT")"
echo "[build-web-viewer] ok: $NAME.wasm $WASM_BYTES bytes -> viewer.html $HTML_BYTES bytes (self-contained)"
echo "[build-web-viewer] proof: SHA256 wasm $(sha256sum "$SRC" | cut -d' ' -f1)"
