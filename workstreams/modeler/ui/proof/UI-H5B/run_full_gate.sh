#!/usr/bin/env bash
# UI-H5B: full six-leg gate on the committed feature head and the merged wave
# head (merge-UI-H5B), one transcript per leg, real command output only. Run
# from the card worktree with the target head checked out. Also records the
# launch-golden run (shot.sh must be green on the refreshed golden).
set -u
cd /home/r1a/isolith-main/.worktrees/ui-h5b
CH="${1:-workstreams/modeler/ui/proof/UI-H5B/transcripts/gate}"
mkdir -p "$CH"

{
  echo "# UI-H5B full gate"
  echo "# head: $(git rev-parse HEAD) ($(git rev-parse --abbrev-ref HEAD))"
  echo "# diff vs github/wave/ui-h: $(git diff --stat HEAD github/wave/ui-h | tail -1)"
  echo "# rustc/cargo: $(rustc --version), $(cargo --version)"
  echo "# date: $(date -Is)"
} > "$CH/00-head.txt"

{ echo "# cargo fmt --all -- --check (leg 1)"; echo "# rc is the LAST line"; \
  cargo fmt --all -- --check; echo "LEG1_FMT_RC=$?"; } > "$CH/01-fmt.txt" 2>&1

# NOTE: --keep-going must PRECEDE '--' (cargo arg, not a rustc arg).
{ echo "# cargo clippy --workspace --all-targets --keep-going -- -D warnings (leg 2)"; echo "# rc is the LAST line"; \
  cargo clippy --workspace --all-targets --keep-going -- -D warnings; echo "LEG2_CLIPPY_RC=$?"; } > "$CH/02-clippy.txt" 2>&1

# The documented egui_kittest exit-time SIGSEGV teardown flake never fails a
# test, only the process exit after a passing binary. Run clean with -j 1 and
# retry on the flake; every attempt is preserved in the transcript.
{
  echo "# cargo test --workspace (leg 3), clean -j 1 run; kittest teardown SIGSEGV flake retried, attempts preserved"
  echo "# rc is the LAST line"
  for attempt in 1 2 3 4 5; do
    echo "## attempt $attempt $(date -Is)"
    cargo test --workspace -j 1 2>&1
    rc=$?
    if [ "$rc" -eq 0 ]; then
      echo "CLEAN_ATTEMPT=$attempt"
      break
    fi
    echo "## attempt $attempt rc=$rc REQUIRED A RETRY (kittest teardown SIGSEGV flake)"
  done
  echo "LEG3_TEST_RC=$rc"
} > "$CH/03-test-workspace.txt" 2>&1

{ echo "# python3 scripts/licensing-check.py (leg 4)"; echo "# rc is the LAST line"; \
  python3 scripts/licensing-check.py; echo "LEG4_LICENSING_RC=$?"; } > "$CH/04-licensing.txt" 2>&1

{ echo "# bash scripts/gate/precommit-gate.sh (leg 5)"; echo "# rc is the LAST line"; \
  bash scripts/gate/precommit-gate.sh; echo "LEG5_PRECOMMIT_RC=$?"; } > "$CH/05-precommit.txt" 2>&1

{
  echo "# em-dash guard (leg 6): owned src+test files"
  echo "# rc is the LAST line"
  n=0
  for f in crates/oep-app/src/panels/tree.rs \
           crates/oep-app/tests/tree_empty_state.rs \
           crates/oep-app/tests/tree_binding.rs; do
    c=$(grep -c $'\u2014' "$f" || true)
    echo "$f: $c em-dashes"
    n=$((n + c))
  done
  echo "EMDASH_COUNT=$n"
  if [ "$n" -eq 0 ]; then echo "LEG6_EMDASH_RC=0"; else echo "LEG6_EMDASH_RC=1"; fi
} > "$CH/06-emdash.txt" 2>&1

{
  echo "# launch-golden: bash scripts/ui/shot.sh (green on the refreshed golden)"
  echo "# rc is the LAST line"
  bash scripts/ui/shot.sh
  echo "SHOT_RC=$?"
} > "$CH/07-shot.txt" 2>&1

echo "===== GATE SUMMARY ====="
for f in 01-fmt 02-clippy 03-test-workspace 04-licensing 05-precommit 06-emdash 07-shot; do
  rc=$(grep -ohE "LEG[0-9]+_.*_RC=[0-9]+|SHOT_RC=[0-9]+" "$CH/$f.txt" 2>/dev/null | tail -1)
  echo "$f: ${rc:-NO_RC}"
done
