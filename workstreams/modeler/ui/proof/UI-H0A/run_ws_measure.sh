#!/usr/bin/env bash
# UI-H0A DONE-measure runner: 10 consecutive `cargo test --workspace` runs, of
# which at least 3 use `-j 1` (the setting that flaked most in G3/G4: the
# egui_kittest teardown SIGSEGV), plus explicit -j4 and -j1 runs. Each run gets
# its own transcript; attempt (1) is the run id. Aborts early on the first
# non-clean run so a regression is not buried.
set -u
cd /home/r1a/isolith-main/.worktrees/ui-h0a
T=workstreams/modeler/ui/proof/UI-H0A/transcripts/ws-runs
mkdir -p "$T"

run() { # run <label> <jflag-or->
  local label="$1" jflag="$2"
  local log="$T/${label}.txt"
  echo "=== UI-H0A run $label: cargo test --workspace $jflag (attempt 1) $(date -u +%Y-%m-%dT%H:%M:%SZ) ===" > "$log"
  cargo test --workspace $jflag >> "$log" 2>&1
  local rc=$?
  local segv=$(grep -ac "SIGSEGV\|signal: 11\|Segmentation fault" "$log")
  local passed=$(grep -a "test result:" "$log" | sed -E 's/.*result: (ok|FAILED)\. ([0-9]+) passed; ([0-9]+) failed.*/\2/' | awk '{s+=$1} END{print s}')
  local failed=$(grep -a "test result:" "$log" | sed -E 's/.*result: (ok|FAILED)\. ([0-9]+) passed; ([0-9]+) failed.*/\3/' | awk '{s+=$1} END{print s}')
  echo "$label rc=$rc segv=$segv passed=$passed failed=$failed"
  if [ "$rc" -ne 0 ] || [ "$segv" -ne 0 ] || [ "$failed" -ne 0 ]; then
    echo "!!! RUN $label NOT CLEAN - stopping (rc=$rc segv=$segv failed=$failed)"
    return 1
  fi
  return 0
}

# Ten consecutive at default parallelism; three of them (-j 1) at the setting
# that crashed most in G3 (3 flakes) and G4 (4 flakes + a -j 1 gate retry).
for i in $(seq 1 7); do
  run "run-$i-default" "" || exit 9
done
for i in 8 9 10; do
  run "run-$i-j1" "-j 1" || exit 9
done
# Explicit -j4 and -j1 runs per the card.
run "run-j4" "-j 4" || exit 9
run "run-final-j1" "-j 1" || exit 9
echo "ALL_12_RUNS_CLEAN"
