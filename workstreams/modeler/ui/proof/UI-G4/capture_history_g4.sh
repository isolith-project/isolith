#!/usr/bin/env bash
# UI-G2 wave-G: deterministic real-binary screenshots of the revision history
# panel and the restore confirmation at 1600x1000, byte-identical across two
# independent app launches (the .sha256 is the determinism oracle), driven
# through the XTEST injector.
#
#   history : the history panel open showing HistPart's THREE revisions
#             (rev 3/2/1, each with timestamp, author, size, sha256 digest),
#             after opening the item in the vault panel and opening History.
#   restore : same session, a revision is selected and its Restore confirmation
#             block is shown (names the source revision 1 and that a NEW
#             revision will be published on top).
#
# The app window is 1280x800 (config::WINDOW_SIZE) mapped at the origin of a
# 1600x1000x24 Xvfb screen (no WM, NorthWest gravity), so captured frames are
# 1600x1000 as the card requires (the UI-E6 precedent).
#
# Usage: bash capture_history_g2.sh <history|restore|probe>
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel)"
cd "$ROOT"
P="workstreams/modeler/ui/proof/UI-G4"
MODE="${1:?usage: capture_history_g2.sh <history|restore|probe>}"
# Clean any leftover oep-pdm from a previous capture/session at the pinned
# loopback port: the app spawns the local vault there, and a stale service
# would answer health and serve the WRONG persist dir (the deterministic
# captures must open THIS vault). Targeted by port, never by pattern, so the
# capturing shell itself is never matched.
if command -v fuser >/dev/null 2>&1; then
  fuser -k 29113/tcp 2>/dev/null || true
elif command -v lsof >/dev/null 2>&1; then
  lsof -ti tcp:29113 | xargs -r kill 2>/dev/null || true
fi
sleep 0.6
INJ="$(gcc -O2 -o /tmp/history_g4_inject "$P/history_g4_inject.c" -lX11 -Wl,-l:libXtst.so.6 && echo /tmp/history_g4_inject)"
[ -n "$INJ" ] || { echo "capture: injector build failed" >&2; exit 1; }
BIN="$ROOT/target/debug/isolith"
PDM="$ROOT/target/debug/oep-pdm"
[ -x "$BIN" ] || { echo "capture: binary missing: $BIN" >&2; exit 1; }
[ -x "$PDM" ] || { echo "capture: oep-pdm binary missing: $PDM" >&2; exit 1; }
SCREEN="1600x1000x24"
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

# A fresh config dir with a pre-seeded local vault (HistPart only, THREE
# revisions), reopened by the app on launch.
CFG="$WORK/cfg"
mkdir -p "$CFG"
vaultdir="$CFG/vault"
mkdir -p "$vaultdir"
svcport=$(( 22000 + RANDOM % 20000 ))
"$PDM" --addr "127.0.0.1:$svcport" --persist-dir "$vaultdir" --no-auth >/dev/null 2>&1 &
SVC=$!
for i in $(seq 1 60); do
  if python3 - "$svcport" <<'PY' >/dev/null 2>&1
import sys, http.client
c = http.client.HTTPConnection("127.0.0.1", int(sys.argv[1]), timeout=2)
c.request("GET", "/api/v1/health"); r = c.getresponse(); sys.exit(0 if r.status==200 else 1)
PY
  then break; fi
  sleep 0.2
done
python3 "$P/seed_history_g4.py" --port "$svcport" --persist "$vaultdir" --only HistPart
kill "$SVC" 2>/dev/null; wait "$SVC" 2>/dev/null
cat > "$CFG/vault.conf" <<EOF
mode=local
path=$vaultdir
EOF

# Toggle / button coordinates (probe-calibrated on this layout).
TOGGLE_X=1247; TOGGLE_Y=15        # Vault (top-right)
HIST_X=1245; HIST_Y=40            # History (top-right, below Vault)
# After the vault panel opens: HistPart row, Open button (probe2 vaultopen).
OPEN_PART_X=585; OPEN_PART_Y=250   # "Open HistPart"
# History panel (left of center): revision rows, newest first (rev 3 first).
# Selecting the TOP row (rev 3, y~218) keeps its Preview/Restore buttons inside
# the scroll area's visible view (a selected BOTTOM row would push them below
# the 300px fold and clip them in the capture).
R1_SELECT_X=30; R1_SELECT_Y=218    # select the rev 3 head button (top row)
RESTORE_X=218; RESTORE_Y=273       # "Restore revision 3" inside the selected row
NEUTRAL_X=1400; NEUTRAL_Y=900
FIXED_PORT=29113

cat > "$WORK/capture_once.sh" <<EOF
#!/usr/bin/env bash
BIN="$BIN"; INJ="$INJ"; RAW="$RAW"; CFG="$CFG"; DISP="\$DISPLAY"
TOGGLE_X=$TOGGLE_X; TOGGLE_Y=$TOGGLE_Y; HIST_X=$HIST_X; HIST_Y=$HIST_Y
OPEN_PART_X=$OPEN_PART_X; OPEN_PART_Y=$OPEN_PART_Y
R1_SELECT_X=$R1_SELECT_X; R1_SELECT_Y=$R1_SELECT_Y
RESTORE_X=$RESTORE_X; RESTORE_Y=$RESTORE_Y
NEUTRAL_X=$NEUTRAL_X; NEUTRAL_Y=$NEUTRAL_Y
(cd "$ROOT" && ISOLITH_CONFIG_DIR="\$CFG" ISOLITH_OEP_PDM_LOCAL_PORT="$FIXED_PORT" "\$BIN") &
APP=\$!
found=0
for i in \$(seq 1 160); do
  if xwininfo -root -tree 2>/dev/null | grep -qi 'Isolith'; then found=1; break; fi
  sleep 0.25
done
if [ "\$found" -ne 1 ]; then echo 'capture: window not found' >&2; kill \$APP 2>/dev/null; exit 1; fi
sleep 1.5
# The vault reopens on launch (vault.conf mode=local). Open History; the panel
# auto-loads the first catalogue item (HistPart, seed: --only HistPart).
"\$INJ" "\$DISP" click \$HIST_X \$HIST_Y || exit 1
sleep 1
"\$INJ" "\$DISP" move \$NEUTRAL_X \$NEUTRAL_Y || exit 1
sleep 0.6
EOF

if [ "$MODE" = "probe" ]; then
  { echo 'xwd -root -out "$RAW" || exit 1'
    echo 'kill $APP 2>/dev/null'; echo 'wait $APP 2>/dev/null'
    echo 'fuser -k 29113/tcp 2>/dev/null || true'
    echo 'exit 0'
  } >> "$WORK/capture_once.sh"
elif [ "$MODE" = "history" ]; then
  { echo 'xwd -root -out "$RAW" || exit 1'
    echo 'kill $APP 2>/dev/null'; echo 'wait $APP 2>/dev/null'
    echo 'fuser -k 29113/tcp 2>/dev/null || true'
    echo 'exit 0'
  } >> "$WORK/capture_once.sh"
elif [ "$MODE" = "restore" ]; then
  { echo '"$INJ" "$DISP" click $R1_SELECT_X $R1_SELECT_Y || exit 1'
    echo 'sleep 0.6'
    echo '"$INJ" "$DISP" click $RESTORE_X $RESTORE_Y || exit 1'
    echo 'sleep 0.8'
    echo '"$INJ" "$DISP" move $NEUTRAL_X $NEUTRAL_Y || exit 1'
    echo 'sleep 0.6'
    echo 'xwd -root -out "$RAW" || exit 1'
    echo 'kill $APP 2>/dev/null'; echo 'wait $APP 2>/dev/null'
    echo 'fuser -k 29113/tcp 2>/dev/null || true'
    echo 'sleep 0.3'
    echo 'exit 0'
  } >> "$WORK/capture_once.sh"
else
  echo "usage: capture_history_g2.sh <history|restore|probe>" >&2
  exit 2
fi
chmod +x "$WORK/capture_once.sh"

capture_once() {
    local out="$1" attempt
    for attempt in 1 2 3 4 5; do
        rm -f "$RAW"
        if xvfb-run -a -s "-screen 0 $SCREEN" bash "$WORK/capture_once.sh" \
            && [ -s "$RAW" ] \
            && python3 "$WORK/xwd2png.py" "$RAW" "$out" 1600 1000; then
            return 0
        fi
    done
    echo "capture: FATAL: launch/capture failed after 5 attempts" >&2
    exit 1
}

if [ "$MODE" = "probe" ]; then
    capture_once "$P/probe-history.png"
    echo "PROBE -> $P/probe-history.png"
    exit 0
fi

capture_once "$WORK/a.png"
HA="$(sha256sum "$WORK/a.png" | awk '{print $1}')"
capture_once "$WORK/b.png"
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
