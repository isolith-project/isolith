#!/usr/bin/env bash
# UI-H5B wave-H: deterministic real-binary screenshots of the model tree
# BOUND to the open document, at 1600x1000, byte-identical across two
# independent app launches (the .sha256 is the determinism oracle), driven
# through the XTEST injector.
#
#   sample-part-tree : a FRESH config dir (no onboarding.conf) launches into
#                      the first-run guidance; ONE CLICK on the guidance's
#                      "Open the sample part" button (centre 480,180) opens the
#                      bundled sample part. The model tree must now name the
#                      SAMPLE PART's own part, body and feature (ISO-SPART-001,
#                      body "base", feature "base extrusion"), never the demo
#                      import's edpart / step-shell-1 / step-import.
#   second-doc-tree  : the same fresh launch + sample-part click, then Ctrl+O,
#                      which the doc panel maps to re-importing the committed
#                      demo STEP - a DIFFERENT document. The model tree must
#                      re-bind and change its rows to that document's contents
#                      (edpart / step-shell-1 / step-import), proving the tree
#                      re-reads the live document instead of seeding once.
#
# Each frame must be pixel-identical across its two captures (the .sha256
# proves it). Screenshots are whole 1600x1000 frames (app window 1280x800 at
# the origin of the 1600x1000x24 Xvfb screen, no WM, NorthWest gravity). The
# same-flow crops of the tree column (x 0..480, y 30..800) are written next to
# each frame as *-tree-crop.png for legible row quoting in PROOF.md; they are
# DERIVED from the captured frame, never independently captured.
#
# Click coordinates come from the AccessKit bounding box of the real app at
# 1280x800 (same as UI-H5): the "Open the sample part" button centre (480,180).
#
# Usage: bash capture_ui_h5b.sh
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel)"
cd "$ROOT"
P="workstreams/modeler/ui/proof/UI-H5B"
mkdir -p "$P"
INJ="$(gcc -O2 -o /tmp/ui_h5b_inject "$P/ui_h5b_inject.c" -lX11 -Wl,-l:libXtst.so.6 && echo /tmp/ui_h5b_inject)"
[ -n "$INJ" ] || { echo "capture: injector build failed" >&2; exit 1; }
BIN="$ROOT/target/debug/isolith"
[ -x "$BIN" ] || { echo "capture: binary missing: $BIN" >&2; exit 1; }
SCREEN="1600x1000x24"
WORK="$(mktemp -d)"; trap 'rm -rf "$WORK"' EXIT
RAW="$WORK/raw.xwd"
export BIN INJ RAW

cat > "$WORK/xwd2png.py" <<'PY'
import struct, sys
import PIL.Image
def main(src, dst, w, h, crop=None):
    with open(src, "rb") as fh:
        data = fh.read()
    le = int.from_bytes(data[0:4], "little")
    be = int.from_bytes(data[0:4], "big")
    he = "<" if 100 <= le <= 1000 else (">" if 100 <= be <= 1000 else None)
    assert he, "cannot determine header byte order"
    def u32(o): return struct.unpack_from(he + "I", data, o)[0]
    hs, fv, pf, pd = u32(0), u32(4), u32(8), u32(12)
    W, H = u32(16), u32(20)
    bpp = u32(44); bpl = u32(48); nc = u32(76)
    assert (pf, pd, W, H) == (2, 24, w, h), f"unexpected pixmap {pf} {pd} {W}x{H}"
    d0 = hs + nc * 12
    order = "<I" if u32(28) == 0 else ">I"
    rm, gm, bm = u32(56), u32(60), u32(64)
    rj = (rm & -rm).bit_length() - 1
    gj = (gm & -gm).bit_length() - 1
    bj = (bm & -bm).bit_length() - 1
    pxs = bpp // 8
    img = PIL.Image.new("RGB", (W, H)); px = img.load()
    for y in range(H):
        base = d0 + y * bpl
        for x in range(W):
            p = struct.unpack_from(order, data, base + x * pxs)[0]
            px[x, y] = ((p & rm) >> rj, (p & gm) >> gj, (p & bm) >> bj)
    if crop is not None:
        x0, y0, x1, y1 = crop
        img = img.crop((x0, y0, x1, y1))
    img.save(dst, "PNG")
if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4]))
PY

# One template for every inner script: $CFG (fresh config dir) is exported by
# the launcher. Quoted heredoc: $BIN/$INJ/$RAW/$DISPLAY/$CFG/$APP expand at
# RUNTIME inside the launched bash, never at write time.
cat > "$WORK/boot.sh" <<'EOF'
ISOLITH_CONFIG_DIR="$CFG" "$BIN" &
APP=$!
found=0
for i in $(seq 1 160); do
  if xwininfo -root -tree 2>/dev/null | grep -qi 'Isolith'; then found=1; break; fi
  sleep 0.25
done
[ "$found" -eq 1 ] || { echo 'capture: window not found' >&2; kill $APP 2>/dev/null; exit 1; }
sleep 2.5
EOF
cat > "$WORK/sample.sh" <<'EOF'
"$INJ" "$DISPLAY" click 480 180 || { echo 'sample click failed' >&2; kill $APP 2>/dev/null; exit 1; }
sleep 2.0
EOF
cat > "$WORK/ctrlo.sh" <<'EOF'
"$INJ" "$DISPLAY" ctrl-o || { echo 'ctrl-o failed' >&2; kill $APP 2>/dev/null; exit 1; }
sleep 2.0
EOF
cat > "$WORK/neutral.sh" <<'EOF'
"$INJ" "$DISPLAY" move 1400 900 2>/dev/null || true
sleep 0.8
xwd -root -out "$RAW"
kill $APP 2>/dev/null
wait $APP 2>/dev/null
exit 0
EOF

launch_once() {
    # usage: launch_once <out.png> <scene-script>
    # Run one fresh-profile launch (its own config dir) under Xvfb, capture the
    # whole 1600x1000 root into $out.png. Retries on transient capture failure.
    local out="$1" scene="$2"
    # The config dir PATH is fixed per FRAME (not per capture temp name): the
    # two captures of a pair must show the same resolved default local-vault
    # path, `default:<config>/vault` (same discipline as UI-H5). Each launch
    # still gets a FRESH config dir: it is wiped before every launch.
    local cfg="$WORK/cfg-$(basename "$scene" .sh)"
    local attempt
    for attempt in 1 2 3 4 5; do
        rm -f "$RAW"
        rm -rf "$cfg"
        mkdir -p "$cfg"
        if CFG="$cfg" xvfb-run -a -s "-screen 0 $SCREEN" bash "$scene" \
            && [ -s "$RAW" ] && python3 "$WORK/xwd2png.py" "$RAW" "$out" 1600 1000; then
            return 0
        fi
    done
    echo "capture: FATAL: $out failed after 5 attempts" >&2
    exit 1
}

capture_twice() {
    # usage: capture_twice <outname> <step-files...>
    local outname="$1"; shift 1
    local scene="$WORK/$(basename "$outname").sh"
    : > "$scene"
    cat "$WORK/boot.sh" >> "$scene"
    local s
    for s in "$@"; do cat "$WORK/$s.sh" >> "$scene"; done
    cat "$WORK/neutral.sh" >> "$scene"
    launch_once "$WORK/a.png" "$scene"
    HA="$(sha256sum "$WORK/a.png" | awk '{print $1}')"
    launch_once "$WORK/b.png" "$scene"
    HB="$(sha256sum "$WORK/b.png" | awk '{print $1}')"
    if [ "$HA" != "$HB" ]; then
        echo "capture($outname): nondeterminism: two captures differ
  A: $HA
  B: $HB" >&2
        exit 1
    fi
    cp "$WORK/a.png" "$P/$outname"
    printf '%s\n' "$HA" > "$P/$outname.sha256"
    echo "capture($outname): ok  sha256 $HA"
    # Derived tree-column crop (0,30)-(480,800) for legible row quoting,
    # cropped from the captured PNG with PIL. Named <outname>-crop.png so for
    # sample-part-tree.png the crop is sample-part-tree-crop.png.
    local base="${outname%.png}"
    python3 - "$WORK/a.png" "$P/$base-crop.png" <<'PY'
import sys
import PIL.Image
img = PIL.Image.open(sys.argv[1])
img.crop((0, 30, 480, 800)).save(sys.argv[2])
PY
}

capture_twice "sample-part-tree.png" sample
capture_twice "second-doc-tree.png" sample ctrlo

echo "capture(UI-H5B): ok"
