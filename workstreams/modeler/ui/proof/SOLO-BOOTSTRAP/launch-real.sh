#!/usr/bin/env bash
# SOLO-BOOTSTRAP: recorded manual run of the REAL `isolith` binary on a clean
# profile (acceptance: "on a clean machine: install, launch, a vault exists
# with no prompts, draw and save a part, reopen it").
#
# Drives the actual shipped binary headlessly (Xvfb), NOT the test harness,
# and records the deterministic on-socket / on-disk truth:
#   1. first-run bootstrap: fresh config dir, real binary first launch writes
#      vault.conf (mode=local) and spawns oep-pdm bound to 127.0.0.1:8788 that
#      answers /health - a vault exists with zero prompts.
#   2. adopt-existing-server: relaunch the binary on the same config dir while
#      the oep-pdm from leg 1 is STILL running: the app adopts it (no second
#      server process), and after the app exits the adopted server STILL
#      answers /health (never killed on exit).
#   3. clean shutdown of an owned server is covered by the kittest acceptance
#      (real sockets) - recorded in the same proof dir.
#
# Interaction legs (draw/save via the UI) are covered by the acceptance suite
# driving the SAME app::App::solo constructor the binary uses; the process- and
# socket-level truth of legs 1 and 2 is recorded here on the real binary.
set -uo pipefail
# .../proof/SOLO-BOOTSTRAP is 5 levels below the repo root.
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && cd ../../../../.. && pwd)"
OUT="${1:?usage: launch-real.sh <outdir>}"
mkdir -p "$OUT"
cd "$ROOT"

BIN="$ROOT/target/debug/isolith"
PORT=48787
# Trap: never leave an owned/adopted server or Xvfb behind on the FIXED default
# local-vault port (8788) - a squatter there breaks the automation's "fresh
# vault is empty" assumption if it carries a foreign persist dir.
cleanup() {
    for pid in $(ps -eo pid,args | grep "oep-pdm --addr 127.0.0.1:$PORT" | grep -v grep | awk '{print $1}'); do
        kill "$pid" 2>/dev/null
    done
    for d in 98 99; do
        for pid in $(ps -eo pid,args | grep "Xvfb :$d" | grep -v grep | awk '{print $1}'); do
            kill "$pid" 2>/dev/null
        done
    done
}
trap cleanup EXIT

CFG="$OUT/cfg"
rm -rf "$CFG"; mkdir -p "$CFG"
export ISOLITH_CONFIG_DIR="$CFG"
export ISOLITH_OEP_PDM_LOCAL_PORT=$PORT
# Headless software GL: wgpu falls back to the llvmpipe/EGL software path.
# (NOT ISOLITH_GPU=off: that forces the CPU glow backend whose EGL path
# returns BadAccess on a bare Xvfb screen - the software-GL route works.)
export LIBGL_ALWAYS_SOFTWARE=1
export WGPU_BACKEND=gl
export WGPU_POWER_PREF=low

say()  { echo "[real] $*" | tee -a "$OUT/real-run.log"; }
health() { timeout 2 curl -fsS "http://127.0.0.1:$PORT/api/v1/health" >/dev/null 2>&1 && echo yes || echo no; }
pdm_count() { pgrep -fc "target/debug/oep-pdm --addr 127.0.0.1:$PORT" 2>/dev/null || echo 0; }

if [ ! -x "$BIN" ]; then echo "FATAL: missing $BIN" >&2; exit 1; fi

# ---------------------------------------------------------------------------
say "LEG 1: first-run bootstrap on a fresh profile (real binary)"
: > "$OUT/real-run.log"
rm -f "$CFG/vault.conf"
xvfb-run -a -s "-screen 0 1280x800x24" "$BIN" >"$OUT/leg1-app.log" 2>&1 &
APP=$!
sleep 6   # let first-frame init + spawn + health settle under Xvfb
say "vault.conf present: $(test -f "$CFG/vault.conf" && echo yes || echo no)"
if [ -f "$CFG/vault.conf" ]; then
  say "vault.conf bytes: $(cat "$CFG/vault.conf" | tr '\n' '|')"
fi
say "oep-pdm processes on :$PORT = $(pdm_count)"
say "/health answers = $(health)"
# stop the app: SIGTERM is a clean-ish exit for the real binary; the owned
# child is reaped by the app's Drop path in the acceptance suite. Here we only
# need the first-run bootstrap truth, so leave teardown to the next leg.
kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null || true
sleep 2

# ---------------------------------------------------------------------------
say "LEG 2: adopt-existing-server across two app launches (real binary)"
# The oep-pdm from leg 1 may still be running (adopted posture). Relaunch the
# app on the same config dir; it must NOT spawn a second server.
BEFORE=$(pdm_count)
say "oep-pdm processes before relaunch = $BEFORE"
xvfb-run -a -s "-screen 0 1280x800x24" "$BIN" >"$OUT/leg2-app.log" 2>&1 &
APP2=$!
sleep 6
AFTER=$(pdm_count)
say "oep-pdm processes after relaunch = $AFTER (no second server if 1)"
say "/health still answers = $(health)"
kill "$APP2" 2>/dev/null; wait "$APP2" 2>/dev/null || true
sleep 2
say "oep-pdm processes after app exit = $(pdm_count)"
say "/health after app exit = $(health)  (adopted server NOT killed on exit if yes)"
# cleanup any adopted server left over from the recording
pkill -f "target/debug/oep-pdm --addr 127.0.0.1:$PORT" 2>/dev/null || true
sleep 1

# ---------------------------------------------------------------------------
say "LEG 3: clean shutdown stops the OWNED server (real binary, graceful close)"
# Build the WM_DELETE sender, then launch the app on a SECOND fresh profile.
# This time it spawns the owned server; a graceful window close must stop it.
XCLOSE="$OUT/xclose"
gcc -O2 -o "$XCLOSE" "$(dirname "${BASH_SOURCE[0]}")/xclose.c" -lX11 || {
    say "note  xclose build failed; owned-stop covered by kittest acceptance"; }
if [ -x "$XCLOSE" ]; then
  CFG2="$OUT/cfg2"
  rm -rf "$CFG2"; mkdir -p "$CFG2"
  rm -f "$CFG2/vault.conf"
  # Drive Xvfb directly on :98 with access control off so the app and the
  # xclose sender both reach it without an Xauthority dance.
  Xvfb :98 -screen 0 1280x800x24 -nolisten tcp -ac >"$OUT/xvfb3.log" 2>&1 &
  XVFB3=$!
  sleep 1
  DISPLAY=:98 ISOLITH_CONFIG_DIR="$CFG2" ISOLITH_OEP_PDM_LOCAL_PORT=$PORT \
    LIBGL_ALWAYS_SOFTWARE=1 WGPU_BACKEND=gl WGPU_POWER_PREF=low \
    "$BIN" >"$OUT/leg3-app.log" 2>&1 &
  APP3=$!
  sleep 6
  say "leg3 owned server spawned? oep-pdm=$(pdm_count) /health=$(health)"
  # Graceful window close (human closes the window): app Drop stops the child.
  "$XCLOSE" :98 isolith; sleep 4
  wait "$APP3" 2>/dev/null
  say "after graceful close: oep-pdm=$(pdm_count) /health=$(health)  (owned server stopped if 0/no)"
  kill "$XVFB3" 2>/dev/null
  export ISOLITH_CONFIG_DIR="$CFG"   # restore the leg-1 dir for the record
fi
say "END real-binary manual run"
