#!/usr/bin/env bash
# UI-G1 wave-G: deterministic real-binary screenshots of the PDM vault panel at
# 1600x1000, byte-identical across two independent app launches (the .sha256 is
# the determinism oracle), driven through the XTEST injector.
#
#   vault   : first run with a configured LOCAL vault (pre-seeded with LocalA /
#             LocalB) reopens it and lists the catalogue; the Vault panel is
#             opened by clicking the persistent top-right Vault toggle.
#   locked  : same session, "Check out LocalA" - the row shows LOCKED (you) and
#             the status readout names the held lock.
#   refusal : the address field is TYPED with an SMB/UNC path and Connect is
#             clicked; the panel shows the shared-folder refusal naming the fix.
#
# The app window is 1280x800 (config::WINDOW_SIZE) mapped at the origin of a
# 1600x1000x24 Xvfb screen (no WM, NorthWest gravity), so captured frames are
# 1600x1000 as the card requires (the UI-E6 precedent).
#
# Usage: bash capture_vault_g1.sh <vault|locked|refusal|probe>
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel)"
cd "$ROOT"
P="workstreams/modeler/ui/proof/UI-G4"
MODE="${1:?usage: capture_vault_g1.sh <vault|locked|refusal|probe>}"
INJ="$(gcc -O2 -o /tmp/vault_g4_inject "$P/vault_g4_inject.c" -lX11 -Wl,-l:libXtst.so.6 && echo /tmp/vault_g4_inject)"
[ -n "$INJ" ] || { echo "capture: injector build failed" >&2; exit 1; }
BIN="$ROOT/target/debug/isolith"
PDM="$ROOT/target/debug/oep-pdm"
[ -x "$BIN" ] || { echo "capture: binary missing: $BIN" >&2; exit 1; }
[ -x "$PDM" ] || { echo "capture: oep-pdm binary missing: $PDM" >&2; exit 1; }
STEP="$ROOT/demos/editor-sketch-extrude/edpart.step"
[ -f "$STEP" ] || { echo "capture: demo STEP missing" >&2; exit 1; }
SCREEN="1600x1000x24"
WORK="$(mktemp -d)"
CFG="$(mktemp -d)"
trap 'rm -rf "$WORK" "$CFG"; fuser -k 29113/tcp 2>/dev/null || true' EXIT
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

# A fresh config dir per run. For the vault/locked frames it holds a pre-seeded
# local vault; for the refusal frame it is EMPTY (no vault.conf) so the app
# starts disconnected with an empty address field and "no vault is created"
# is verifiable in the same frame. For OTHERLOCKED the app is a REMOTE second
# client: a live oep-pdm service on the fixed port already holds LocalA's lock
# as `alice`, so the app's checkout is refused by the server (409) naming alice.
FIXED_PORT=29113
CFG="$(mktemp -d)"
mkdir -p "$CFG"
if [ "$MODE" = "otherlocked" ]; then
  vaultdir="$CFG/vault"
  # A live service ON THE FIXED PORT; it is NOT killed after seeding so alice's
  # lock stays in effect for BOTH app launches (the lock is server-side state,
  # killed-with-the-service would lose it).
  fuser -k "$FIXED_PORT/tcp" 2>/dev/null || true
  "$PDM" --addr "127.0.0.1:$FIXED_PORT" --persist-dir "$vaultdir" --no-auth >/dev/null 2>&1 &
  SVC=$!
  for i in $(seq 1 60); do
    if python3 - "$FIXED_PORT" <<'PY' >/dev/null 2>&1
import sys, http.client
c = http.client.HTTPConnection("127.0.0.1", int(sys.argv[1]), timeout=2)
c.request("GET", "/api/v1/health"); r = c.getresponse(); sys.exit(0 if r.status==200 else 1)
PY
    then break; fi
    sleep 0.2
  done
  python3 "$P/seed_vault_g4.py" --port "$FIXED_PORT" --persist "$vaultdir" --step "$STEP" \
      --lock-item LocalA --lock-holder alice
  # The app is a REMOTE client at the same live service (NO local spawn): the
  # second-client path. The holder override default is $USER (r1a), different
  # from alice, so the checkout conflict is genuine.
  cat > "$CFG/vault.conf" <<EOF
mode=remote
address=http://127.0.0.1:$FIXED_PORT/api/v1
EOF
elif [ "$MODE" != "refusal" ]; then
  vaultdir="$CFG/vault"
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
  python3 "$P/seed_vault_g4.py" --port "$svcport" --persist "$vaultdir" --step "$STEP"
  kill "$SVC" 2>/dev/null; wait "$SVC" 2>/dev/null
  cat > "$CFG/vault.conf" <<EOF
mode=local
path=$vaultdir
EOF
fi

# Toggle / button coordinates (probe-calibrated on this layout).
TOGGLE_X=1247; TOGGLE_Y=15
ADDR_X=450; ADDR_Y=128
CONNECT_X=700; CONNECT_Y=128
CHECKOUT_A_X=682; CHECKOUT_A_Y=240
NEUTRAL_X=1400; NEUTRAL_Y=900

cat > "$WORK/capture_once.sh" <<EOF
#!/usr/bin/env bash
BIN="$BIN"; INJ="$INJ"; RAW="$RAW"; CFG="$CFG"; DISP="\$DISPLAY"
TOGGLE_X=$TOGGLE_X; TOGGLE_Y=$TOGGLE_Y
ADDR_X=$ADDR_X; ADDR_Y=$ADDR_Y
CONNECT_X=$CONNECT_X; CONNECT_Y=$CONNECT_Y
CHECKOUT_A_X=$CHECKOUT_A_X; CHECKOUT_A_Y=$CHECKOUT_A_Y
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
EOF

if [ "$MODE" = "probe" ]; then
  { echo '"$INJ" "$DISP" click $TOGGLE_X $TOGGLE_Y || exit 1'
    echo 'sleep 1'
    echo '"$INJ" "$DISP" move $NEUTRAL_X $NEUTRAL_Y || exit 1'
    echo 'sleep 0.6'
    echo 'xwd -root -out "$RAW" || exit 1'
    echo 'kill $APP 2>/dev/null'
    echo 'wait $APP 2>/dev/null'
    echo 'exit 0'
  } >> "$WORK/capture_once.sh"
elif [ "$MODE" = "vault" ]; then
  { echo '"$INJ" "$DISP" click $TOGGLE_X $TOGGLE_Y || exit 1'
    echo 'sleep 1'
    echo '"$INJ" "$DISP" move $NEUTRAL_X $NEUTRAL_Y || exit 1'
    echo 'sleep 0.6'
    echo 'xwd -root -out "$RAW" || exit 1'
    echo 'kill $APP 2>/dev/null'
    echo 'wait $APP 2>/dev/null'
    echo 'exit 0'
  } >> "$WORK/capture_once.sh"
elif [ "$MODE" = "locked" ]; then
  { echo '"$INJ" "$DISP" click $TOGGLE_X $TOGGLE_Y || exit 1'
    echo 'sleep 1'
    echo '"$INJ" "$DISP" click $CHECKOUT_A_X $CHECKOUT_A_Y || exit 1'
    echo 'sleep 1'
    echo '"$INJ" "$DISP" move $NEUTRAL_X $NEUTRAL_Y || exit 1'
    echo 'sleep 0.6'
    echo 'xwd -root -out "$RAW" || exit 1'
    echo 'kill $APP 2>/dev/null'
    echo 'wait $APP 2>/dev/null'
    echo 'exit 0'
  } >> "$WORK/capture_once.sh"
elif [ "$MODE" = "refusal" ]; then
  { echo '"$INJ" "$DISP" click $TOGGLE_X $TOGGLE_Y || exit 1'
    echo 'sleep 1'
    echo '"$INJ" "$DISP" click $ADDR_X $ADDR_Y || exit 1'
    echo 'sleep 0.4'
    echo '"$INJ" "$DISP" type "\\\\nas\\\\design\\\\shared\\\\vault" || exit 1'
    echo 'sleep 0.5'
    echo '"$INJ" "$DISP" click $CONNECT_X $CONNECT_Y || exit 1'
    echo 'sleep 1'
    echo '"$INJ" "$DISP" move $NEUTRAL_X $NEUTRAL_Y || exit 1'
    echo 'sleep 0.6'
    echo 'xwd -root -out "$RAW" || exit 1'
    echo 'kill $APP 2>/dev/null'
    echo 'wait $APP 2>/dev/null'
    echo 'exit 0'
  } >> "$WORK/capture_once.sh"
elif [ "$MODE" = "otherlocked" ]; then
  { echo '"$INJ" "$DISP" click $TOGGLE_X $TOGGLE_Y || exit 1'
    echo 'sleep 1'
    echo '"$INJ" "$DISP" click $CHECKOUT_A_X $CHECKOUT_A_Y || exit 1'
    echo 'sleep 1'
    echo '"$INJ" "$DISP" move $NEUTRAL_X $NEUTRAL_Y || exit 1'
    echo 'sleep 0.6'
    echo 'xwd -root -out "$RAW" || exit 1'
    echo 'kill $APP 2>/dev/null'
    echo 'wait $APP 2>/dev/null'
    echo 'exit 0'
  } >> "$WORK/capture_once.sh"
else
  echo "usage: capture_vault_g4.sh <vault|locked|otherlocked|refusal|probe>" >&2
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
    capture_once "$P/probe-$MODE.png"
    echo "PROBE -> $P/probe-$MODE.png"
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
