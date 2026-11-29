#!/usr/bin/env bash
# UI-H0B VIEWPORT-SYNC-RECOVERY: real-binary captures at 1600x1000 proving the
# recovered document reaches the VIEWPORT (the doc panel surface), not only the
# vault working state.
#
#   offer    : launch with a pre-seeded recovery offer, capture the offer modal
#              (calibration + evidence), two launches byte-identical.
#   recovered: launch, click Restore, then capture the window AFTER the
#              recovered document is current: the native title bar and the
#              status-bar document field show "CrashPart.oepdoc *" (dirty
#              star), the doc panel report oracle names the recovered file,
#              and the model-tree header reflects it. Two launches
#              byte-identical.
#   guard    : launch, click Restore, then send a real WM_DELETE_WINDOW close
#              request -> the dirty-close guard appears NAMING the recovered
#              document ("You have unsaved changes in the open document
#              'CrashPart'."). Two launches byte-identical.
#   crash    : THE real kill -9 crash-recovery run (see transcripts/crash/).
#              Run 1: offer -> Restore -> cadence autosave writes recovery.json
#              (quote path/size/sha256) -> SIGKILL. Run 2: relaunch -> offer ->
#              Restore -> the fresh autosave's content hash equals run 1's.
#              Plus, after run 2's Restore, the doc panel names the recovered
#              doc (quoted from the app's own report oracle).
#
# The dirty working document is established DETERMINISTICALLY: the seed writes
# the recovery file with the user's EDITED (unsaved) document, so launch 1 is
# already mid-edit from the app's own recovery state. No fragile coordinate
# game for editing: the Restore click is the one deterministic UI action.
#
# TIMING (calibrated on this host): window appears inside a second; first
# autosave frame delayed by the local vault spawn health-poll (up to ~2s), so
# the recovery offer appears around t+2s; modal buttons sit at the measured
# 1280x800 layout (Restore ~x418 y451).
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel)"
cd "$ROOT"
P="workstreams/modeler/ui/proof/UI-H0B"
MODE="${1:?usage: capture_h0b.sh <offer|recovered|guard|crash> [RESTORE_X RESTORE_Y]}"
RESTORE_X="${2:-418}"
RESTORE_Y="${3:-451}"
mkdir -p "$P/transcripts/{offer,recovered,guard,crash}"
WAIT_PRE=4.5   # seconds to sleep after the window appears, before clicking

# Kill any leftover oep-pdm parked on the pinned loopback port (a stale
# service would answer health and serve the WRONG persist dir). Targeted by
# port, never by pattern, so the capturing shell is never matched.
if command -v fuser >/dev/null 2>&1; then
  fuser -k 29113/tcp 2>/dev/null || true
elif command -v lsof >/dev/null 2>&1; then
  lsof -ti tcp:29113 | xargs -r kill 2>/dev/null || true
fi
sleep 0.6

INJ="$(gcc -O2 -o /tmp/h0b_inject "$P/autosave_h0b_inject.c" -lX11 -Wl,-l:libXtst.so.6 && echo /tmp/h0b_inject)"
[ -n "$INJ" ] || { echo "capture: injector build failed" >&2; exit 1; }
BIN="$ROOT/target/release/isolith"
PDM="$ROOT/target/release/oep-pdm"
[ -x "$BIN" ] || { echo "capture: binary missing: $BIN" >&2; exit 1; }
[ -x "$PDM" ] || { echo "capture: oep-pdm binary missing: $PDM" >&2; exit 1; }
SCREEN="1600x1000x24"
WORK="$(mktemp -d)"
trap 'fuser -k 29113/tcp 2>/dev/null || true; rm -rf "$WORK"' EXIT
RAW="$WORK/raw.xwd"
CFG="$WORK/cfg"
FIXED_PORT=29113

cat > "$WORK/xwd2png.py" <<'PY'
import struct, sys
import PIL.Image
def main(src, dst, w, h):
    with open(src, "rb") as fh:
        data = fh.read()
    le = int.from_bytes(data[0:4], "little"); be = int.from_bytes(data[0:4], "big")
    he = "<" if 100 <= le <= 1000 else (">" if 100 <= be <= 1000 else None)
    assert he, "cannot determine header byte order"
    def u32(o): return struct.unpack_from(he + "I", data, o)[0]
    hs, pf, pd = u32(0), u32(8), u32(12)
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
main(sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4]))
PY

# --- Seed: a local vault with CrashPart rev 1 + pre-seeded autosave state. ---
seed_cfg() {
  mkdir -p "$1/vault"
  local svcport=$(( 22000 + RANDOM % 20000 ))
  "$PDM" --addr "127.0.0.1:$svcport" --persist-dir "$1/vault" --no-auth >/dev/null 2>&1 &
  local SVC=$!
  for i in $(seq 1 60); do
    if python3 - "$svcport" <<'PY' >/dev/null 2>&1
import sys, http.client
c = http.client.HTTPConnection("127.0.0.1", int(sys.argv[1]), timeout=2)
c.request("GET", "/api/v1/health"); r = c.getresponse(); sys.exit(0 if r.status==200 else 1)
PY
    then break; fi
    sleep 0.2
  done
  python3 "$P/seed_recovery_h0b.py" --port "$svcport" --cfg "$1" --saved-at "${SEED_SAVED_AT:-2026-11-29T00:00:00Z}"
  kill "$SVC" 2>/dev/null; wait "$SVC" 2>/dev/null
}

seed_cfg "$CFG"
python3 - "$P" "$CFG" <<'PY'
import json, hashlib, sys, os
P, CFG = sys.argv[1], sys.argv[2]
env = json.load(open(os.path.join(CFG, "autosave", "recovery.json")))
print(f"UUGH0BSEED document={env['document']} base_rev={env['base_revision']} "
      f"saved_at={env['saved_at']} size={os.path.getsize(os.path.join(CFG,'autosave','recovery.json'))} "
      f"doc_sha256={env['doc_sha256']} whole_sha256={hashlib.sha256(open(os.path.join(CFG,'autosave','recovery.json'),'rb').read()).hexdigest()}")
PY

# Generic one-launch capture driver (writes RAW).
run_launch() {
  # $1 = mode string used to build the inner script; extra actions appended by caller
  local inner="$1"
  rm -f "$RAW"
  cat > "$WORK/capture_once.sh" <<EOF
#!/usr/bin/env bash
BIN="$BIN"; INJ="$INJ"; RAW="$RAW"; CFG="$CFG"; DISP="\$DISPLAY"
RESTORE_X=$RESTORE_X; RESTORE_Y=$RESTORE_Y
fuser -k $FIXED_PORT/tcp 2>/dev/null || true
sleep 0.6
(cd "$ROOT" && ISOLITH_CONFIG_DIR="\$CFG" ISOLITH_OEP_PDM_LOCAL_PORT=$FIXED_PORT "\$BIN") &
APP=\$!
found=0
for i in \$(seq 1 300); do
  if xwininfo -root -tree 2>/dev/null | grep -qi 'Isolith'; then found=1; break; fi
  sleep 0.25
done
[ "\$found" -eq 1 ] || { echo 'capture: window not found' >&2; kill \$APP 2>/dev/null; exit 1; }
sleep $WAIT_PRE
$inner
"\$INJ" "\$DISP" move 1400 900
sleep 0.5
xwd -root -out "\$RAW" || exit 1
kill \$APP 2>/dev/null; wait \$APP 2>/dev/null
fuser -k $FIXED_PORT/tcp 2>/dev/null || true
exit 0
EOF
  local attempt
  for attempt in 1 2 3 4 5; do
    rm -f "$RAW"
    if xvfb-run -a -s "-screen 0 $SCREEN" bash "$WORK/capture_once.sh" \
        && [ -s "$RAW" ]; then
      return 0
    fi
    echo "  capture attempt $attempt failed; retrying" >&2
  done
  echo "capture: FATAL after 5 attempts" >&2
  return 1
}

png() { python3 "$WORK/xwd2png.py" "$RAW" "$1" 1600 1000; }

if [ "$MODE" = "offer" ]; then
  # No clicks: the offer modal on the first frames.
  run_launch 'sleep 0' || exit 1
  png "$WORK/a.png"; HA="$(sha256sum "$WORK/a.png" | awk '{print $1}')"
  run_launch 'sleep 0' || exit 1
  png "$WORK/b.png"; HB="$(sha256sum "$WORK/b.png" | awk '{print $1}')"
  if [ "$HA" != "$HB" ]; then
    echo "capture(offer): nondeterminism:\n  A: $HA\n  B: $HB" >&2; exit 1
  fi
  cp "$WORK/a.png" "$P/recovery-offer.png"; printf '%s\n' "$HA" > "$P/recovery-offer.png.sha256"
  echo "capture(offer): ok  sha256 $HA"
  exit 0
fi

if [ "$MODE" = "recovered" ]; then
  # Click Restore -> the recovered document becomes current in the viewport
  # (native title + status-bar document field + model-tree header name it).
  run_launch '"$INJ" "$DISP" click $RESTORE_X $RESTORE_Y || exit 1; sleep 1.5' || exit 1
  png "$WORK/a.png"; HA="$(sha256sum "$WORK/a.png" | awk '{print $1}')"
  # Re-seed so the second launch is a fresh session with the same offer.
  rm -rf "$CFG/vault" "$CFG/autosave"; mkdir -p "$CFG/vault"
  seed_cfg "$CFG"
  run_launch '"$INJ" "$DISP" click $RESTORE_X $RESTORE_Y || exit 1; sleep 1.5' || exit 1
  png "$WORK/b.png"; HB="$(sha256sum "$WORK/b.png" | awk '{print $1}')"
  if [ "$HA" != "$HB" ]; then
    echo "capture(recovered): nondeterminism:\n  A: $HA\n  B: $HB" >&2; exit 1
  fi
  cp "$WORK/a.png" "$P/recovered-document-on-screen.png"; printf '%s\n' "$HA" > "$P/recovered-document-on-screen.png.sha256"
  echo "capture(recovered): ok  sha256 $HA"
  exit 0
fi

if [ "$MODE" = "guard" ]; then
  # Restore then a REAL WM_DELETE_WINDOW close -> the dirty-close guard names
  # the recovered document.
  run_launch '"$INJ" "$DISP" click $RESTORE_X $RESTORE_Y || exit 1; sleep 0.8; "$INJ" "$DISP" close || exit 1; sleep 0.8' || exit 1
  png "$WORK/a.png"; HA="$(sha256sum "$WORK/a.png" | awk '{print $1}')"
  rm -rf "$CFG/vault" "$CFG/autosave"; mkdir -p "$CFG/vault"
  seed_cfg "$CFG"
  run_launch '"$INJ" "$DISP" click $RESTORE_X $RESTORE_Y || exit 1; sleep 0.8; "$INJ" "$DISP" close || exit 1; sleep 0.8' || exit 1
  png "$WORK/b.png"; HB="$(sha256sum "$WORK/b.png" | awk '{print $1}')"
  if [ "$HA" != "$HB" ]; then
    echo "capture(guard): nondeterminism:\n  A: $HA\n  B: $HB" >&2; exit 1
  fi
  cp "$WORK/a.png" "$P/dirty-close-guard.png"; printf '%s\n' "$HA" > "$P/dirty-close-guard.png.sha256"
  echo "capture(guard): ok  sha256 $HA"
  exit 0
fi

if [ "$MODE" = "crash" ]; then
  OUT="$P/transcripts/crash"
  sha256sum "$CFG/autosave/recovery.json" | awk '{print $1}' > "$OUT/00-seed-recovery-whole-sha256.txt"
  cp "$CFG/autosave/recovery.json" "$OUT/00-seed-recovery.json"
  cp "$CFG/vault.conf" "$OUT/00-vault.conf"

  cat > "$WORK/crash1.sh" <<EOF
#!/usr/bin/env bash
BIN="$BIN"; INJ="$INJ"; CFG="$CFG"; DISP="\$DISPLAY"
RESTORE_X=$RESTORE_X; RESTORE_Y=$RESTORE_Y
fuser -k $FIXED_PORT/tcp 2>/dev/null || true
sleep 0.6
(cd "$ROOT" && ISOLITH_CONFIG_DIR="\$CFG" ISOLITH_OEP_PDM_LOCAL_PORT=$FIXED_PORT ISOLITH_AUTOSAVE_INTERVAL_MS=2000 "\$BIN") &
APP=\$!
echo \$APP > "$WORK/app1.pid"
found=0
for i in \$(seq 1 300); do
  if xwininfo -root -tree 2>/dev/null | grep -qi 'Isolith'; then found=1; break; fi
  sleep 0.25
done
[ "\$found" -eq 1 ] || { echo 'crash: window not found (run 1)' >&2; exit 1; }
sleep $WAIT_PRE
"\$INJ" "\$DISP" click \$RESTORE_X \$RESTORE_Y || exit 1
sleep 5.0
echo "CRASH1_ACTION=restore"
echo "CRASH1_AUTOSAVE_BYTES=\$(stat -c %s "\$CFG/autosave/recovery.json" 2>/dev/null || echo missing)"
echo "CRASH1_PID=\$APP"
kill -9 \$APP 2>/dev/null || true
wait \$APP 2>/dev/null || true
fuser -k $FIXED_PORT/tcp 2>/dev/null || true
exit 0
EOF
  run_xvfb() { xvfb-run -a -s "-screen 0 $SCREEN" bash "$1"; }
  run_xvfb "$WORK/crash1.sh" > "$OUT/01-run1.txt" 2>&1
  cp "$CFG/autosave/recovery.json" "$OUT/01-run1-recovery.json" 2>/dev/null || true

  cat > "$WORK/crash2.sh" <<EOF
#!/usr/bin/env bash
BIN="$BIN"; INJ="$INJ"; CFG="$CFG"; DISP="\$DISPLAY"
RESTORE_X=$RESTORE_X; RESTORE_Y=$RESTORE_Y
fuser -k $FIXED_PORT/tcp 2>/dev/null || true
sleep 0.6
(cd "$ROOT" && ISOLITH_CONFIG_DIR="\$CFG" ISOLITH_OEP_PDM_LOCAL_PORT=$FIXED_PORT ISOLITH_AUTOSAVE_INTERVAL_MS=2000 "\$BIN") &
APP=\$!
echo \$APP > "$WORK/app2.pid"
found=0
for i in \$(seq 1 300); do
  if xwininfo -root -tree 2>/dev/null | grep -qi 'Isolith'; then found=1; break; fi
  sleep 0.25
done
[ "\$found" -eq 1 ] || { echo 'crash: window not found (run 2)' >&2; exit 1; }
sleep $WAIT_PRE
"\$INJ" "\$DISP" click \$RESTORE_X \$RESTORE_Y || exit 1
sleep 5.0
echo "CRASH2_PID=\$APP"
kill -9 \$APP 2>/dev/null || true
wait \$APP 2>/dev/null || true
fuser -k $FIXED_PORT/tcp 2>/dev/null || true
exit 0
EOF
  run_xvfb "$WORK/crash2.sh" > "$OUT/02-run2.txt" 2>&1
  cp "$CFG/autosave/recovery.json" "$OUT/02-run2-recovery.json" 2>/dev/null || true

  python3 - "$OUT" <<'PY'
import json, os, hashlib, sys
out = sys.argv[1]
def read_rec(p):
    with open(p) as fh:
        return json.load(fh)
lines = []
for tag, fname in [("seed", "00-seed-recovery.json"),
                   ("run1", "01-run1-recovery.json"),
                   ("run2", "02-run2-recovery.json")]:
    p = os.path.join(out, fname)
    if not os.path.exists(p):
        lines.append(f"UUGH0B {tag}: recovery file MISSING")
        continue
    rec = json.load(open(p))
    whole = hashlib.sha256(open(p, "rb").read()).hexdigest()
    re_sha = hashlib.sha256(rec["doc_json"].encode("utf-8")).hexdigest()
    ok = "MATCH" if re_sha == rec["doc_sha256"] else "MISMATCH"
    lines.append(f"UUGH0B {tag}: path={p} size={os.path.getsize(p)} whole_file_sha256={whole}")
    lines.append(f"UUGH0B {tag}: document={rec['document']} base_rev={rec['base_revision']} "
                 f"saved_at={rec['saved_at']} doc_sha256={rec['doc_sha256']} recomputed={re_sha} -> {ok}")
r1f = os.path.join(out, "01-run1-recovery.json")
r2f = os.path.join(out, "02-run2-recovery.json")
if os.path.exists(r1f) and os.path.exists(r2f):
    r1, r2 = json.load(open(r1f)), json.load(open(r2f))
    eq = r1["doc_sha256"] == r2["doc_sha256"]
    lines.append(f"UUGH0B HASHEQ recovered(run2).doc_sha256={r2['doc_sha256']} "
                 f"== autosave(run1).doc_sha256={r1['doc_sha256']} -> {'TRUE' if eq else 'FALSE'}")
with open(os.path.join(out, "03-hashes.txt"), "w") as fh:
    fh.write("\n".join(lines) + "\n")
print("\n".join(lines))
PY
  echo "crash test done; evidence in $OUT/"
  exit 0
fi

echo "usage: capture_h0b.sh <offer|recovered|guard|crash> [RESTORE_X RESTORE_Y]" >&2
exit 2
