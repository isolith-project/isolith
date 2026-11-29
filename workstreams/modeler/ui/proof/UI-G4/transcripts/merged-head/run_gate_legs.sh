#!/usr/bin/env bash
# UI-G4 merged-head gate on b5e255b, one transcript per leg, real output only.
# Legs exactly as the card lists them, plus the em-dash guard and the scope
# register record leg.
set -u
cd /home/r1a/isolith-main/.worktrees/ui-g4
H=workstreams/modeler/ui/proof/UI-G4/transcripts/merged-head
mkdir -p "$H"

{
  echo "# UI-G4 gate on the merged head (b5e255b)"
  echo "# head: $(git rev-parse HEAD)"
  echo "# parents: $(git log -1 --format='%P')"
  echo "# git merge-base --is-ancestor github/main github/wave/ui-g -> $(git merge-base --is-ancestor github/main github/wave/ui-g; echo rc=$?)"
  echo "# rustc: $(rustc --version) | cargo: $(cargo --version)"
  echo "# date: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "# host: $(hostname)"
} > "$H/00-head.txt" 2>&1

# ---- leg 1: fmt ----
{ echo "# cargo fmt --all -- --check (leg 1)"; cargo fmt --all -- --check; echo "LEG1_FMT_RC=$?"; } > "$H/01-fmt.txt" 2>&1

# ---- leg 2: clippy (--keep-going so one failing target cannot hide the rest) ----
{ echo "# cargo clippy --workspace --all-targets --keep-going -- -D warnings (leg 2)"; cargo clippy --workspace --all-targets --keep-going -- -D warnings; echo "LEG2_CLIPPY_RC=$?"; } > "$H/02-clippy.txt" 2>&1

# ---- leg 3: cargo test --workspace (at -j 4, the proven-safe level) ----
{ echo "# cargo test --workspace (leg 3) at -j 4"; cargo test --workspace -j 4; echo "LEG3_TEST_RC=$?"; } > "$H/03-test-workspace.txt" 2>&1

# ---- leg 4: pytest (repo tests dir) ----
{ echo "# python3 -m pytest tests/ -q (leg 4)"; python3 -m pytest tests/ -q; echo "LEG4_PYTEST_RC=$?"; } > "$H/04-pytest.txt" 2>&1

# ---- leg 5: licensing-check ----
{ echo "# python3 scripts/licensing-check.py (leg 5)"; python3 scripts/licensing-check.py; echo "LEG5_LICENSING_RC=$?"; } > "$H/05-licensing.txt" 2>&1

# ---- leg 6: format-matrix-check ----
{ echo "# python3 scripts/format-matrix-check.py (leg 6)"; python3 scripts/format-matrix-check.py; echo "LEG6_FORMAT_MATRIX_RC=$?"; } > "$H/06-format-matrix.txt" 2>&1

# ---- leg 7: shot.sh (expected: launch-golden drift, the orchestrator-documented regolden) ----
{ echo "# bash scripts/ui/shot.sh (leg 7)"; bash scripts/ui/shot.sh; echo "LEG7_SHOT_RC=$?"; } > "$H/07-shot.txt" 2>&1

# ---- leg 8: perf.sh ----
{ echo "# bash scripts/ui/perf.sh (leg 8)"; bash scripts/ui/perf.sh; echo "LEG8_PERF_RC=$?"; } > "$H/08-perf.txt" 2>&1

# ---- leg 9: em-dash guard on src and tests ----
{
  echo "# em-dash guard (leg 9): U+2014 count in all src/ and tests/ trees"
  echo "# rc is the LAST line"
  n=$(grep -rIP $'\u2014' crates/*/src crates/*/tests 2>/dev/null | wc -l)
  echo "EMDASH_COUNT=$n"
  if [ "$n" -eq 0 ]; then echo "LEG9_EMDASH_RC=0"; else echo "LEG9_EMDASH_RC=1"; fi
} > "$H/09-emdash.txt" 2>&1

# ---- record leg: scope register ----
{ echo "# python3 python/oep_tooling/scope_register_check.py (record leg)"; 
  python3 python/oep_tooling/scope_register_check.py --register docs/scope-register.json --markdown docs/scope-register.md --out -; 
  echo "LEG10_SCOPE_RC=$?"; } > "$H/10-scope-register.txt" 2>&1

echo "===== GATE SUMMARY ($(date -u +%Y-%m-%dT%H:%M:%SZ)) ====="
for f in 01-fmt 02-clippy 03-test-workspace 04-pytest 05-licensing 06-format-matrix 07-shot 08-perf 09-emdash 10-scope-register; do
  rc=$(grep -ohE "LEG[0-9]+_[A-Z_]*_RC=[0-9]+" "$H/$f.txt" 2>/dev/null | tail -1)
  echo "$f: $rc"
done
