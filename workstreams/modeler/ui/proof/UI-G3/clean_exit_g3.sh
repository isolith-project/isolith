#!/usr/bin/env bash
# UI-G3: real-binary clean-exit path for the autosave marker lifecycle.
#
# Session 1: a launch whose previous exit left a marker + recovery file (the
# pre-seeded state) but is closed WITHOUT answering the offer (nothing dirty):
# the real WM_DELETE_WINDOW reaches eframe's on_exit, which clears the unclean
# marker and removes the recovery file. Session 2 relaunches on the same
# config dir: no marker, no offer.
#
# Evidence written to transcript/clean-exit/ and a screen frame of session 2
# (the plain shell, no recovery modal) under proof/UI-G3/.
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel)"
cd "$ROOT"
P="workstreams/modeler/ui/proof/UI-G3"
OUT="$P/transcripts/clean-exit"
mkdir -p "$OUT"
if command -v fuser >/dev/null 2>&1; then
  fuser -k 29113/tcp 2>/dev/null || true
fi
sleep 0.6
INJ="$(gcc -O2 -o /tmp/g3_inject "$P/autosave_g3_inject.c" -lX11 -Wl,-l:libXtst.so.6 && echo /tmp/g3_inject)"
[ -n "$INJ" ] || { echo "injector build failed" >&2; exit 1; }
BIN="$ROOT/target/debug/isolith"
PDM="$ROOT/target/debug/oep-pdm"
SCREEN="1600x1000x24"
WORK="$(mktemp -d)"
trap 'fuser -k 29113/tcp 2>/dev/null || true; rm -rf "$WORK"' EXIT
CFG="$WORK/cfg"
RAW="$WORK/raw.xwd"
FIXED_PORT=29113

cat > "$WORK/xwd2png.py" <<'PY'
import struct, sys
import PIL.Image
def main(src, dst, w, h):
    data = open(src, "rb").read()
    le = int.from_bytes(data[0:4], "little"); be = int.from_bytes(data[0:4], "big")
    he = "<" if 100 <= le <= 1000 else (">" if 100 <= be <= 1000 else None)
    def u32(o): return struct.unpack_from(he + "I", data, o)[0]
    hs, pf, pd, W, H = u32(0), u32(8), u32(12), u32(16), u32(20)
    bpp, bpl, nc = u32(44), u32(48), u32(76); d0 = hs + nc * 12
    order = "<I" if u32(28) == 0 else ">I"
    rm, gm, bm = u32(56), u32(60), u32(64)
    rj = (rm & -rm).bit_length() - 1; gj = (gm & -gm).bit_length() - 1; bj = (bm & -bm).bit_length() - 1
    pxs = bpp // 8
    img = PIL.Image.new("RGB", (W, H)); px = img.load()
    for y in range(H):
        base = d0 + y * bpl
        for x in range(W):
            p = struct.unpack_from(order, data, base + x * pxs)[0]
            px[x, y] = ((p & rm) >> rj, (p & gm) >> gj, (p & bm) >> bj)
    img.save(dst, "PNG")
main(sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4]))
PY

mkdir -p "$CFG/vault"
SVC_PORT=$(( 23500 + RANDOM % 1000 ))
"$PDM" --addr "127.0.0.1:$SVC_PORT" --persist-dir "$CFG/vault" --no-auth >/dev/null 2>&1 &
SVC=$!
for i in $(seq 1 60); do
  if python3 - "$SVC_PORT" <<'PY' >/dev/null 2>&1
import sys, http.client
c = http.client.HTTPConnection("127.0.0.1", int(sys.argv[1]), timeout=2)
c.request("GET", "/api/v1/health"); r = c.getresponse(); sys.exit(0 if r.status==200 else 1)
PY
  then break; fi
  sleep 0.2
done
python3 "$P/seed_recovery_g3.py" --port "$SVC_PORT" --cfg "$CFG" > "$OUT/00-seed.txt" 2>&1
kill "$SVC" 2>/dev/null; wait "$SVC" 2>/dev/null

# --- Session 1: launch with the offer, close WITHOUT answering it (nothing
# dirty) -> a real clean exit clears marker + recovery. ---
cat > "$WORK/s1.sh" <<EOF
#!/usr/bin/env bash
BIN="$BIN"; INJ="$INJ"; CFG="$CFG"; DISP="\$DISPLAY"
fuser -k $FIXED_PORT/tcp 2>/dev/null || true; sleep 0.6
(cd "$ROOT" && ISOLITH_CONFIG_DIR="\$CFG" ISOLITH_OEP_PDM_LOCAL_PORT=$FIXED_PORT "\$BIN") &
APP=\$!
for i in \$(seq 1 300); do
  if xwininfo -root -tree 2>/dev/null | grep -qi 'Isolith'; then found=1; break; fi
  sleep 0.25
done
[ "\${found:-0}" -eq 1 ] || { echo 's1: window not found' >&2; exit 1; }
sleep 4.0
echo "S1_MARKER_BEFORE=\$(test -f "\$CFG/autosave/exit_unclean.marker" && echo present || echo absent)"
echo "S1_RECOVERY_BEFORE=\$(test -f "\$CFG/autosave/recovery.json" && echo present || echo absent)"
"\$INJ" "\$DISP" close || exit 1            # WM_DELETE_WINDOW, nothing dirty
for i in \$(seq 1 60); do
  kill -0 \$APP 2>/dev/null || break
  sleep 0.2
done
echo "S1_APP_EXITED=\$(kill -0 \$APP 2>/dev/null && echo no || echo yes)"
echo "S1_MARKER_AFTER=\$(test -f "\$CFG/autosave/exit_unclean.marker" && echo present || echo absent)"
echo "S1_RECOVERY_AFTER=\$(test -f "\$CFG/autosave/recovery.json" && echo present || echo absent)"
wait \$APP 2>/dev/null || true
fuser -k $FIXED_PORT/tcp 2>/dev/null || true
exit 0
EOF
xvfb-run -a -s "-screen 0 $SCREEN" bash "$WORK/s1.sh" > "$OUT/01-session1.txt" 2>&1
s1rc=$?
echo "session1 rc=$s1rc" >> "$OUT/01-session1.txt"

# --- Session 2: relaunch on the same config dir; NO offer may appear. ---
cat > "$WORK/s2.sh" <<EOF
#!/usr/bin/env bash
BIN="$BIN"; INJ="$INJ"; CFG="$CFG"; DISP="\$DISPLAY"; RAW="$RAW"
fuser -k $FIXED_PORT/tcp 2>/dev/null || true; sleep 0.6
(cd "$ROOT" && ISOLITH_CONFIG_DIR="\$CFG" ISOLITH_OEP_PDM_LOCAL_PORT=$FIXED_PORT "\$BIN") &
APP=\$!
for i in \$(seq 1 300); do
  if xwininfo -root -tree 2>/dev/null | grep -qi 'Isolith'; then found=1; break; fi
  sleep 0.25
done
[ "\${found:-0}" -eq 1 ] || { echo 's2: window not found' >&2; exit 1; }
sleep 4.0
"\$INJ" "\$DISP" move 1400 900
sleep 0.5
xwd -root -out "\$RAW"
kill \$APP 2>/dev/null; wait \$APP 2>/dev/null
fuser -k $FIXED_PORT/tcp 2>/dev/null || true
exit 0
EOF
xvfb-run -a -s "-screen 0 $SCREEN" bash "$WORK/s2.sh" > "$OUT/02-session2.txt" 2>&1
s2rc=$?
echo "session2 rc=$s2rc" >> "$OUT/02-session2.txt"
python3 "$WORK/xwd2png.py" "$RAW" "$P/clean-exit-relaunch.png" 1600 1000
HA="$(sha256sum "$P/clean-exit-relaunch.png" | awk '{print $1}')"
printf '%s\n' "$HA" > "$P/clean-exit-relaunch.png.sha256"

echo "=== session 1 (clean exit) ==="
grep -E "S1_" "$OUT/01-session1.txt"
echo "=== session 2 (relaunch) ==="
grep -E "S2|found|rc=" "$OUT/02-session2.txt"
echo "relaunch frame (no recovery modal): $P/clean-exit-relaunch.png sha256 $HA"
