#!/usr/bin/env bash
# Regenerate the three first-run sample documents from engine commands.
#
# The samples are not hand-edited JSON: each one is REBUILT from the real
# engine so they stay valid when the schema changes:
#
#   1. bracket/bracket.oepdoc + bracket-drawing.{svg,pdf}
#      cargo run -p oep-drafting --example gen_first_run_samples
#   2. assembly/assembly.oepdoc + assembly.constraints.json
#      cargo run -p oep-assem --example gen_first_run_assembly
#
# Then this script VERIFIES the regenerated files are byte-identical to the
# committed ones (the acceptance: "the regeneration script reproduces the
# files byte-identically or within a documented numeric tolerance"):
#
#   * the bracket would drift if a regexp/schema change flowed in;
#   * the assembly generator SOLVES the mates as a self-check and asserts
#     every residual is below 1e-6 (the "assembly mates solve" acceptance),
#     and its .oepdoc/.constraints.json are written byte-stable.
#
# Usage:
#   examples/regen.sh            # regenerate in place, then byte-compare (exit 1 on drift)
#   examples/regen.sh --check    # regenerate into a tmp dir, byte-compare committed vs tmp (exit 1 on drift); leaves the tree untouched
#   examples/regen.sh --diff     # regenerate in place and show a unified diff (does not fail)

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

MODE="${1:-regen}"
OUT_DIR="$PWD/examples"

case "$MODE" in
  --check)
    TMP="$(mktemp -d)"
    trap 'rm -rf "$TMP"' EXIT
    # Only the four regenerated artifacts are on the compare manifest;
    # README.md and regen.sh are source files, not regenerated.
    cargo run -q -p oep-drafting --example gen_first_run_samples -- --out "$TMP"
    cargo run -q -p oep-assem --example gen_first_run_assembly -- --out "$TMP"
    for rel in bracket/bracket.oepdoc bracket/bracket-drawing.svg bracket/bracket-drawing.pdf \
               assembly/assembly.oepdoc assembly/assembly.constraints.json; do
      if ! cmp -s "$ROOT/examples/$rel" "$TMP/$rel"; then
        echo "DRIFT: examples/$rel differs from a fresh regeneration" >&2
        exit 1
      fi
    done
    echo "OK: 5 regenerated sample files byte-identical to fresh generation"
    exit 0
    ;;
  --diff)
    cargo run -q -p oep-drafting --example gen_first_run_samples -- --out "$OUT_DIR"
    cargo run -q -p oep-assem --example gen_first_run_assembly -- --out "$OUT_DIR"
    git -C "$ROOT" diff -- examples/
    ;;
  regen)
    cargo run -q -p oep-drafting --example gen_first_run_samples -- --out "$OUT_DIR"
    cargo run -q -p oep-assem --example gen_first_run_assembly -- --out "$OUT_DIR"
    if git diff --exit-code --quiet -- examples/ ; then
      echo "OK: examples/ byte-identical after in-place regeneration"
    else
      echo "DRIFT: regeneration changed examples/ (schema changed?)" >&2
      exit 1
    fi
    ;;
  *)
    echo "unknown mode: $MODE" >&2
    echo "usage: examples/regen.sh [--check|--diff]" >&2
    exit 2
    ;;
esac
