#!/usr/bin/env bash
# UI-H8 stage 2: full seven-leg gate ON THE CHECKPOINT MERGED HEAD.
# Run from the H8 worktree at the gate-h8-head checkpoint merge.
set -u
cd /home/r1a/isolith-main/.worktrees/ui-h8
H=workstreams/modeler/ui/proof/UI-H8/transcripts/gate
mkdir -p "$H"

{
  echo "# UI-H8 gate on the checkpoint merged head"
  echo "# checkpoint head: $(git rev-parse HEAD)"
  echo "# parents: $(git log -1 --format='%P')"
  echo "# github/main + github/wave/ui-h (+ stage-1 audit commit)"
  echo "# rustc: $(rustc --version) | cargo: $(cargo --version)"
  echo "# date: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "# host: $(hostname) | arch: $(uname -m)"
} > "$H/00-head.txt" 2>&1

{ echo "# cargo fmt --all -- --check (leg 1)"; cargo fmt --all -- --check; echo "LEG1_FMT_RC=$?"; } > "$H/01-fmt.txt" 2>&1
{ echo "# cargo clippy --workspace --all-targets -- -D warnings (leg 2)"; cargo clippy --workspace --all-targets -- -D warnings; echo "LEG2_CLIPPY_RC=$?"; } > "$H/02-clippy.txt" 2>&1
{ echo "# cargo test --workspace (leg 3)"; cargo test --workspace -j 4; echo "LEG3_TEST_RC=$?"; } > "$H/03-test-workspace.txt" 2>&1
{ echo "# python3 scripts/licensing-check.py (leg 4)"; python3 scripts/licensing-check.py; echo "LEG4_LICENSING_RC=$?"; } > "$H/04-licensing.txt" 2>&1
{ echo "# bash scripts/gate/precommit-gate.sh (leg 5)"; bash scripts/gate/precommit-gate.sh; echo "LEG5_PRECOMMIT_RC=$?"; } > "$H/05-precommit.txt" 2>&1

# Leg 6: em-dash guard on owned src + test files. Owned = every .rs under
# crates/oep-app and crates/oep-shell that the wave changed vs its merge-base.
{
  echo "# em-dash guard (leg 6): owned src+test files changed by wave H"
  n=0
  files=$(git diff --name-only a5bcf4a github/wave/ui-h -- '*.rs' | sort -u)
  count=$(echo "$files" | grep -c . )
  echo "OWNED_SRC_TEST_FILES=$count"
  for f in $files; do
    c=$(grep -cP $'\u2014' "$f" || true)
    if [ "$c" -gt 0 ]; then echo "EMDASH_FOUND $f $c"; n=$((n + c)); fi
  done
  echo "OWNED_EMDASH_COUNT=$n"
  if [ "$n" -eq 0 ]; then echo "LEG6_EMDASH_RC=0"; else echo "LEG6_EMDASH_RC=1"; fi
} > "$H/06-emdash.txt" 2>&1

{ echo "# bash scripts/ui/shot.sh (leg 7)"; bash scripts/ui/shot.sh; echo "LEG7_SHOT_RC=$?"; } > "$H/07-shot.txt" 2>&1

echo "===== UI-H8 CHECKPOINT GATE SUMMARY ($(date -u +%Y-%m-%dT%H:%M:%SZ)) ====="
for f in 01-fmt 02-clippy 03-test-workspace 04-licensing 05-precommit 06-emdash 07-shot; do
  rc=$(grep -ohE "LEG[0-9]+_[A-Z_]*_RC=[0-9]+" "$H/$f.txt" 2>/dev/null | tail -1)
  echo "$f: ${rc:-RC-MISSING}"
done
echo "GATE_RUN_END"
