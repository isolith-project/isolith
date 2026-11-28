#!/bin/bash
# UI-G1: full gate on the finished card tree (branch ui/g1-vault), one
# transcript per leg, real command output only. Run from the card worktree.
set -u
cd /home/r1a/isolith-main/.worktrees/ui-g1
CH="workstreams/modeler/ui/proof/UI-G1/transcripts/checkpoint-merged-head"
mkdir -p "$CH"

{
  echo "# UI-G1 full gate on the card tree (ui/g1-vault)"
  echo "# head: $(git rev-parse HEAD)"
  echo "# diff vs github/wave/ui-g: $(git diff --stat HEAD github/wave/ui-g | tail -1)"
  echo "# rustc/cargo: $(rustc --version), $(cargo --version)"
  echo "# date: $(date -Is)"
} > "$CH/00-head.txt"

{ echo "# cargo fmt --all -- --check (leg 1)"; echo "# rc is the LAST line"; \
  cargo fmt --all -- --check; echo "LEG1_FMT_RC=$?"; } > "$CH/01-fmt.txt" 2>&1

{ echo "# cargo clippy --workspace --all-targets -- -D warnings --keep-going (leg 2)"; echo "# rc is the LAST line"; \
  cargo clippy --workspace --all-targets -- -D warnings --keep-going; echo "LEG2_CLIPPY_RC=$?"; } > "$CH/02-clippy.txt" 2>&1

{ echo "# cargo test --workspace (leg 3), clean -j 1 run documented"; echo "# rc is the LAST line"; \
  cargo test --workspace -j 1; echo "LEG3_TEST_RC=$?"; } > "$CH/03-test-workspace.txt" 2>&1

{ echo "# python3 scripts/licensing-check.py (leg 4)"; echo "# rc is the LAST line"; \
  python3 scripts/licensing-check.py; echo "LEG4_LICENSING_RC=$?"; } > "$CH/04-licensing.txt" 2>&1

{ echo "# bash scripts/gate/precommit-gate.sh (leg 5)"; echo "# rc is the LAST line"; \
  bash scripts/gate/precommit-gate.sh; echo "LEG5_PRECOMMIT_RC=$?"; } > "$CH/05-precommit.txt" 2>&1

echo "===== GATE SUMMARY ====="
for f in 01-fmt 02-clippy 03-test-workspace 04-licensing 05-precommit; do
  rc=$(grep -oE "LEG[0-9]+_.*_RC=[0-9]+" "$CH/$f.txt" | tail -1)
  echo "$f: $rc"
done
