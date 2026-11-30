#!/usr/bin/env bash
# UI-H1B: full six-leg gate on the merged head (merge-UI-H1B onto wave/ui-h),
# one transcript per leg, real command output only. The six legs match the
# card's ACCEPTANCE list. Run from the card worktree after landing.
set -u
cd /home/r1a/isolith-main/.worktrees/ui-h1b
CH="workstreams/modeler/ui/proof/UI-H1B/transcripts/gate"
mkdir -p "$CH"

{
  echo "# UI-H1B full gate on the merged head (merge-UI-H1B onto wave/ui-h)"
  echo "# head: $(git rev-parse HEAD)"
  echo "# github/wave/ui-h == $(git rev-parse github/wave/ui-h)"
  echo "# rustc/cargo: $(rustc --version), $(cargo --version)"
  echo "# date: $(date -Is)"
} > "$CH/00-head.txt"

{ echo "# cargo fmt --all -- --check (leg 1)"; echo "# rc is the LAST line"; \
  cargo fmt --all -- --check; echo "LEG1_FMT_RC=$?"; } > "$CH/01-fmt.txt" 2>&1

{ echo "# cargo clippy --workspace --all-targets --keep-going -- -D warnings (leg 2)"; echo "# rc is the LAST line"; \
  cargo clippy --workspace --all-targets --keep-going -- -D warnings; echo "LEG2_CLIPPY_RC=$?"; } > "$CH/02-clippy.txt" 2>&1

{
  echo "# cargo test --workspace (leg 3), clean -j 1 run"
  echo "# rc is the LAST line"
  cargo test --workspace -j 1 2>&1
  rc=$?
  echo "LEG3_TEST_RC=$rc"
} > "$CH/03-test-workspace.txt" 2>&1

{ echo "# python3 scripts/licensing-check.py (leg 4)"; echo "# rc is the LAST line"; \
  python3 scripts/licensing-check.py; echo "LEG4_LICENSING_RC=$?"; } > "$CH/04-licensing.txt" 2>&1

{ echo "# bash scripts/gate/precommit-gate.sh (leg 5)"; echo "# rc is the LAST line"; \
  bash scripts/gate/precommit-gate.sh; echo "LEG5_PRECOMMIT_RC=$?"; } > "$CH/05-precommit.txt" 2>&1

{
  echo "# bash scripts/ui/shot.sh (leg 6)"
  echo "# rc is the LAST line"
  bash scripts/ui/shot.sh 2>&1
  rc=$?
  echo "LEG6_SHOT_RC=$rc"
} > "$CH/06-shot.txt" 2>&1

echo "===== GATE SUMMARY ====="
for f in 01-fmt 02-clippy 03-test-workspace 04-licensing 05-precommit 06-shot; do
  rc=$(grep -ohE "LEG[0-9]+_.*_RC=[0-9]+" "$CH/$f.txt" 2>/dev/null | tail -1)
  echo "$f: ${rc:-NO_RC}"
done
