#!/usr/bin/env bash
# UI-G4 six-leg gate re-run ON THE CHECKPOINT MERGED HEAD (1f521ca),
# one transcript per leg, fresh real output only. The wave-close convention
# (wave D amended the checkpoint docs-only to fold these in).
set -u
cd /home/r1a/isolith-main/.worktrees/ui-g4
H=workstreams/modeler/ui/proof/UI-G4/transcripts/checkpoint-merged-head
mkdir -p "$H"

{
  echo "# UI-G4 gate on the checkpoint merged head"
  echo "# checkpoint head: $(git rev-parse HEAD)"
  echo "# parents: $(git log -1 --format='%P')"
  echo "# github/main + github/wave/ui-g"
  echo "# rustc: $(rustc --version) | cargo: $(cargo --version)"
  echo "# date: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "# host: $(hostname)"
} > "$H/00-head.txt" 2>&1

{ echo "# cargo fmt --all -- --check (leg 1)"; cargo fmt --all -- --check; echo "LEG1_FMT_RC=$?"; } > "$H/01-fmt.txt" 2>&1

{ echo "# cargo clippy --workspace --all-targets --keep-going -- -D warnings (leg 2)"; cargo clippy --workspace --all-targets --keep-going -- -D warnings; echo "LEG2_CLIPPY_RC=$?"; } > "$H/02-clippy.txt" 2>&1

{ echo "# cargo test --workspace (leg 3) at -j 4"; cargo test --workspace -j 4; echo "LEG3_TEST_RC=$?"; } > "$H/03-test-workspace.txt" 2>&1

{ echo "# python3 -m pytest tests/ -q (leg 4)"; python3 -m pytest tests/ -q; echo "LEG4_PYTEST_RC=$?"; } > "$H/04-pytest.txt" 2>&1

{ echo "# python3 scripts/licensing-check.py (leg 5)"; python3 scripts/licensing-check.py; echo "LEG5_LICENSING_RC=$?"; } > "$H/05-licensing.txt" 2>&1

{ echo "# python3 scripts/format-matrix-check.py (leg 6)"; python3 scripts/format-matrix-check.py; echo "LEG6_FORMAT_MATRIX_RC=$?"; } > "$H/06-format-matrix.txt" 2>&1

{ echo "# bash scripts/ui/shot.sh (leg 7)"; bash scripts/ui/shot.sh; echo "LEG7_SHOT_RC=$?"; } > "$H/07-shot.txt" 2>&1

{ echo "# bash scripts/ui/perf.sh (leg 8)"; bash scripts/ui/perf.sh; echo "LEG8_PERF_RC=$?"; } > "$H/08-perf.txt" 2>&1

{
  echo "# em-dash guard (leg 9): wave-G owned src+test files"
  n=0
  for f in crates/oep-app/src/app.rs crates/oep-app/src/autosave.rs crates/oep-app/src/panels/history.rs crates/oep-app/src/panels/mod.rs crates/oep-app/src/panels/vault.rs crates/oep-app/src/settings.rs crates/oep-app/tests/autosave.rs crates/oep-app/tests/history_panel.rs crates/oep-app/tests/vault.rs; do
    c=$(grep -cP $'\u2014' "$f" || true); n=$((n + c))
  done
  echo "OWNED_EMDASH_COUNT=$n"
  if [ "$n" -eq 0 ]; then echo "LEG9_EMDASH_RC=0"; else echo "LEG9_EMDASH_RC=1"; fi
} > "$H/09-emdash.txt" 2>&1

{ echo "# python3 python/oep_tooling/scope_register_check.py (record leg)";
  python3 python/oep_tooling/scope_register_check.py --register docs/scope-register.json --markdown docs/scope-register.md --out -;
  echo "LEG10_SCOPE_RC=$?"; } > "$H/10-scope-register.txt" 2>&1

echo "===== CHECKPOINT GATE SUMMARY ($(date -u +%Y-%m-%dT%H:%M:%SZ)) ====="
for f in 01-fmt 02-clippy 03-test-workspace 04-pytest 05-licensing 06-format-matrix 07-shot 08-perf 09-emdash 10-scope-register; do
  rc=$(grep -ohE "LEG[0-9]+_[A-Z_]*_RC=[0-9]+" "$H/$f.txt" 2>/dev/null | tail -1)
  echo "$f: $rc"
done
