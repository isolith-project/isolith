#!/usr/bin/env bash
# UI-H3 wave-H: deterministic real-binary screenshots of the customised
# command toolbar and of the reset result at 1600x1000, byte-identical across
# two independent app launches (the .sha256 is the determinism oracle), driven
# through the XTEST injector.
#
#   customised : the real binary launched with a CUSTOMISED persisted
#                arrangement (toolbar.conf in the config dir, the same
#                settings surface the app itself writes): 'save' removed, so
#                the row shows five command buttons (undo, redo, sk:solve,
#                view:frame, search) instead of the shipped six.
#   reset      : the SAME customised binary launch, then a click on the row's
#                Reset control. The persisted file reverts to the shipped
#                default and the row shows all six buttons again (save /
#                "Request an interchange" back) - the reset result.
#
# The two frames must DIFFER (customised is five buttons, reset is six), and
# each must be pixel-identical across its two captures. Screenshots are whole
# 1600x1000 frames (app window 1280x800 at origin of the 1600x1000x24 Xvfb
# screen, no WM, NorthWest gravity) as the card requires.
#
# Usage: bash capture_ui_h3.sh
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel)"
cd "$ROOT"
P="workstreams/modeler/ui/proof/UI-H3"
mkdir -p "$P"
INJ="$(gcc -O2 -o /tmp/ui_h3_inject "$P/ui_h3_inject.c" -lX11 -Wl,-l:libXtst.so.6 && echo /tmp/ui_h3_inject)"
[ -n "$INJ" ] || { echo "capture: injector build failed" >&2; exit 1; }
BIN="$ROOT/target/debug/isolith"
[ -x "$BIN" ] || { echo "capture: binary missing: $BIN" >&2; exit 1; }
SCREEN="1600x1000x24"
WORK="$(mktemp -d)"; trap 'rm -rf "$WORK"' EXIT
RAW="$WORK/raw.xwd"

# The customised seed: the shipped default minus 'save' (the last default
# command) - written through the app's own settings surface (toolbar.conf),
# i.e. exactly what the app writes when a user removes 'save' and restarts.
cat > "$WORK/seed_custom.txt" <<'CFG'
commands=undo,redo,sk:solve,view:frame,search
CFG

# Reset control centre in the customised (five-command) row, in screen pixels
# (probed from the AccessKit tree: x0=962.7-13w -> the Reset node centre is
# (844.5,10.0); the click point below is (844,10)).
RESET_X="844"; RESET_Y="10"
NEUTRAL_X=1400; NEUTRAL_Y=900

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

launch_once() {
    # usage: launch_once <out.png> <seed.conf|-> <inner-script-lines...>
    local out="$1" seed="$2"; shift 2
    local attempt
    for attempt in 1 2 3 4 5; do
        rm -f "$RAW"
        local cfg
        cfg="$(mktemp -d)"
        if [ "$seed" != "-" ]; then cp "$seed" "$cfg/toolbar.conf"; fi
        # Build the inner script with the injector/bin/cfg already expanded.
        local inner
        inner="ISOLITH_CONFIG_DIR='$cfg' '$BIN' &\nAPP=\$!\nfound=0\n"
        inner+="for i in \$(seq 1 160); do\n"
        inner+="  if xwininfo -root -tree 2>/dev/null | grep -qi 'Isolith'; then found=1; break; fi\n"
        inner+="  sleep 0.25\ndone\n"
        inner+="[ \"\$found\" -eq 1 ] || { echo 'capture: window not found' >&2; kill \$APP 2>/dev/null; exit 1; }\n"
        inner+="sleep 2\n"
        local line
        for line in "$@"; do inner+="$line\n"; done
        inner+="sleep 0.8\nxwd -root -out '$RAW'\n"
        inner+="kill \$APP 2>/dev/null\nwait \$APP 2>/dev/null\nexit 0\n"
        if CFG="$cfg" xvfb-run -a -s "-screen 0 $SCREEN" bash -c "$(printf '%b' "$inner")" \
            && [ -s "$RAW" ] && python3 "$WORK/xwd2png.py" "$RAW" "$out" 1600 1000; then
            rm -rf "$cfg"
            return 0
        fi
        rm -rf "$cfg"
    done
    echo "capture: FATAL: launch/capture failed after 5 attempts" >&2
    exit 1
}

capture_twice() {
    # usage: capture_twice <outname> <seed|-> <inner-script-lines...>
    local outname="$1" seed="$2"; shift 2
    launch_once "$WORK/a.png" "$seed" "$@"
    HA="$(sha256sum "$WORK/a.png" | awk '{print $1}')"
    launch_once "$WORK/b.png" "$seed" "$@"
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
}

NEUTRAL="'$INJ' \"\$DISPLAY\" move '$NEUTRAL_X' '$NEUTRAL_Y' 2>/dev/null || true"

# customised: seeded customised arrangement, no clicks (pointer to neutral so
# no button is hovered).
capture_twice "customised.png" "$WORK/seed_custom.txt" "$NEUTRAL"

# reset: same customised seed, click the row Reset control, then neutral.
RST="'$INJ' \"\$DISPLAY\" click '$RESET_X' '$RESET_Y' || exit 1"
capture_twice "reset.png" "$WORK/seed_custom.txt" "$RST" "$NEUTRAL"

echo "capture(UI-H3): ok"
