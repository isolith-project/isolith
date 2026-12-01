#!/usr/bin/env bash
# UI-H2 wave-H: deterministic real-binary screenshots of the keymap overlay at
# 1600x1000, byte-identical across two independent app launches (the .sha256
# is the determinism oracle), driven through the XTEST injector.
#
#   viewport : plain viewport context - the `?` overlay opened fresh shows the
#              global surfaces (no Sketch group).
#   sketch   : a datum plane is clicked first (entering sketch mode), then the
#              `?` overlay opens and adds the Sketch group (Ctrl+Enter Solve
#              Sketch, Ctrl+D Feature) - the two frames must DIFFER at the
#              Sketch group, each entry a real active binding.
#
# The app window is 1280x800 (config::WINDOW_SIZE) mapped at the origin of a
# 1600x1000x24 Xvfb screen (no WM, NorthWest gravity), so captured frames are
# 1600x1000 as the card requires (the UI-G1 precedent).
#
# Usage: bash capture_ui_h2.sh <viewport|sketch>
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel)"
cd "$ROOT"
P="workstreams/modeler/ui/proof/UI-H2"
MODE="${1:?usage: capture_ui_h2.sh <viewport|sketch>}"
INJ="$(gcc -O2 -o /tmp/ui_h2_inject "$P/ui_h2_inject.c" -lX11 -Wl,-l:libXtst.so.6 && echo /tmp/ui_h2_inject)"
[ -n "$INJ" ] || { echo "capture: injector build failed" >&2; exit 1; }
BIN="$ROOT/target/debug/isolith"
[ -x "$BIN" ] || { echo "capture: binary missing: $BIN" >&2; exit 1; }
SCREEN="1600x1000x24"
# Viewport centre in the default 1280x800 shell (model_tree 0..240,
# properties 980..1280, so viewport x in 240..980 y in 32..774 -> 610,403).
CLICK_X="${CLICK_X:-610}"
CLICK_Y="${CLICK_Y:-403}"
WORK="$(mktemp -d)"; trap 'rm -rf "$WORK"' EXIT
RAW="$WORK/raw.xwd"

cat > "$WORK/xwd2png.py" <<'PY'
import struct, sys
import PIL.Image
def main(src, dst, w, h):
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
    img.save(dst, "PNG")
if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4]))
PY

NEUTRAL_X=1400; NEUTRAL_Y=900

cat > "$WORK/capture_once.sh" <<EOF
#!/usr/bin/env bash
BIN="$BIN"; INJ="$INJ"; RAW="$RAW"; DISP="\$DISPLAY"
CLICK_X=$CLICK_X; CLICK_Y=$CLICK_Y
NEUTRAL_X=$NEUTRAL_X; NEUTRAL_Y=$NEUTRAL_Y
(cd "$ROOT" && ISOLITH_CONFIG_DIR="\$CFG" "$BIN") &
APP=\$!
found=0
for i in \$(seq 1 160); do
  if xwininfo -root -tree 2>/dev/null | grep -qi 'Isolith'; then found=1; break; fi
  sleep 0.25
done
if [ "\$found" -ne 1 ]; then echo 'capture: window not found' >&2; kill \$APP 2>/dev/null; exit 1; fi
sleep 1.5
EOF

if [ "$MODE" = "viewport" ]; then
  { echo '"$INJ" "$DISP" type "?" || exit 1'
    echo 'sleep 1'
    echo '"$INJ" "$DISP" move $NEUTRAL_X $NEUTRAL_Y || exit 1'
    echo 'sleep 0.6'
    echo 'xwd -root -out "$RAW" || exit 1'
    echo 'kill $APP 2>/dev/null'
    echo 'wait $APP 2>/dev/null'
    echo 'exit 0'
  } >> "$WORK/capture_once.sh"
elif [ "$MODE" = "sketch" ]; then
  { echo '"$INJ" "$DISP" click $CLICK_X $CLICK_Y || exit 1'
    echo 'sleep 1'
    echo '"$INJ" "$DISP" type "?" || exit 1'
    echo 'sleep 1'
    echo '"$INJ" "$DISP" move $NEUTRAL_X $NEUTRAL_Y || exit 1'
    echo 'sleep 0.6'
    echo 'xwd -root -out "$RAW" || exit 1'
    echo 'kill $APP 2>/dev/null'
    echo 'wait $APP 2>/dev/null'
    echo 'exit 0'
  } >> "$WORK/capture_once.sh"
else
  echo "usage: capture_ui_h2.sh <viewport|sketch>" >&2
  exit 2
fi
chmod +x "$WORK/capture_once.sh"

capture_once() {
    local out="$1" cfgoverride="$2" attempt
    for attempt in 1 2 3 4 5; do
        rm -f "$RAW"
        if CFG="$cfgoverride" xvfb-run -a -s "-screen 0 $SCREEN" bash "$WORK/capture_once.sh" \
            && [ -s "$RAW" ] \
            && python3 "$WORK/xwd2png.py" "$RAW" "$out" 1600 1000; then
            return 0
        fi
    done
    echo "capture: FATAL: launch/capture failed after 5 attempts" >&2
    exit 1
}

# A fresh config dir per run so the two captures are fully independent
# launches.
CFG_A="$(mktemp -d)"
CFG_B="$(mktemp -d)"
capture_once "$WORK/a.png" "$CFG_A"
HA="$(sha256sum "$WORK/a.png" | awk '{print $1}')"
capture_once "$WORK/b.png" "$CFG_B"
HB="$(sha256sum "$WORK/b.png" | awk '{print $1}')"
if [ "$HA" != "$HB" ]; then
    echo "capture($MODE): nondeterminism: two captures differ
  A: $HA
  B: $HB" >&2
    exit 1
fi
OUT="$P/$MODE.png"
cp "$WORK/a.png" "$OUT"
printf '%s\n' "$HA" > "$P/$MODE.png.sha256"
echo "capture($MODE): ok"
echo "  $P/$MODE.png"
echo "  sha256 $HA"
rm -rf "$CFG_A" "$CFG_B"
