#!/usr/bin/env bash
# UI-G2 probing: open the vault panel only and snapshot, to calibrate.
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel)"; cd "$ROOT"
P="workstreams/modeler/ui/proof/UI-G2"
INJ="$(gcc -O2 -o /tmp/history_g2_inject "$P/history_g2_inject.c" -lX11 -Wl,-l:libXtst.so.6 && echo /tmp/history_g2_inject)"
BIN="$ROOT/target/debug/isolith"
PDM="$ROOT/target/debug/oep-pdm"
SCREEN="1600x1000x24"
WORK="$(mktemp -d)"; trap 'rm -rf "$WORK"' EXIT
RAW="$WORK/raw.xwd"
CFG="$WORK/cfg"; mkdir -p "$CFG"
vaultdir="$CFG/vault"; mkdir -p "$vaultdir"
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
python3 "$P/seed_history_g2.py" --port "$svcport" --persist "$vaultdir"
kill "$SVC" 2>/dev/null; wait "$SVC" 2>/dev/null
cat > "$CFG/vault.conf" <<EOF
mode=local
path=$vaultdir
EOF

MODE="${1:-vault}"
TOGGLE_X=1247; TOGGLE_Y=15
HIST_X=1245; HIST_Y=40

run_once() {
  local out="$1" action="$2"
  cat > "$WORK/once.sh" <<EOF
#!/usr/bin/env bash
BIN="$BIN"; INJ="$INJ"; CFG="$CFG"; RAW="$RAW"; DISP="\$DISPLAY"
TOGGLE_X=$TOGGLE_X; TOGGLE_Y=$TOGGLE_Y; HIST_X=$HIST_X; HIST_Y=$HIST_Y; ACTION="$action"
(cd "$ROOT" && ISOLITH_CONFIG_DIR="\$CFG" ISOLITH_OEP_PDM_LOCAL_PORT=29113 "\$BIN") &
APP=\$!
for i in \$(seq 1 160); do
  if xwininfo -root -tree 2>/dev/null | grep -qi 'Isolith'; then break; fi
  sleep 0.25
done
sleep 1.5
if [ "\$ACTION" = "vault" ]; then
  "\$INJ" "\$DISP" click \$TOGGLE_X \$TOGGLE_Y
  sleep 1
elif [ "\$ACTION" = "vaultopen" ]; then
  "\$INJ" "\$DISP" click \$TOGGLE_X \$TOGGLE_Y
  sleep 1
  "\$INJ" "\$DISP" click 585 250
  sleep 1
elif [ "\$ACTION" = "history" ]; then
  "\$INJ" "\$DISP" click \$HIST_X \$HIST_Y
  sleep 1
fi
"\$INJ" "\$DISP" move 1400 900
sleep 0.6
xwd -root -out "\$RAW"
kill \$APP 2>/dev/null; wait \$APP 2>/dev/null
exit 0
EOF
  chmod +x "$WORK/once.sh"
  xvfb-run -a -s "-screen 0 $SCREEN" bash "$WORK/once.sh"
  python3 - "$RAW" "$out" 1600 1000 <<'PY'
import struct, sys
import PIL.Image
def main(src, dst, w, h):
    data = open(src, "rb").read()
    le = int.from_bytes(data[0:4], "little"); be = int.from_bytes(data[0:4], "big")
    he = "<" if 100 <= le <= 1000 else (">" if 100 <= be <= 1000 else None)
    def u32(o): return struct.unpack_from(he + "I", data, o)[0]
    hs, pf, pd, W, H = u32(0), u32(8), u32(12), u32(16), u32(20)
    bpp, bpl, nc = u32(44), u32(48), u32(76)
    d0 = hs + nc * 12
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
}
run_once "$P/probe2-$MODE.png" "$MODE"
echo "probe2-$MODE ok"
