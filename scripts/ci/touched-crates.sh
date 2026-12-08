#!/usr/bin/env bash
# CONTRIB-FAST-LANE: resolve which workspace crates a pull request actually
# touches, so the PR lane can run fmt/clippy/tests targeted at them instead of
# the whole workspace. The full matrix still runs on merge (push to main) and
# on the nightly schedule; this script only decides the PR job's scope.
#
# Prints one of:
#   ALL        - run the full workspace. Used when no base sha is supplied
#                (non-PR runs) or when a root build file (Cargo.toml,
#                Cargo.lock, rust-toolchain.toml) changed, because those can
#                affect every crate.
#   -p a -p b  - the distinct crates touched by the PR, as `cargo -p` args.
#   (empty)    - no crate under crates/ changed; fmt-only.
#
# Usage: touched-crates.sh <base_sha>
#   <base_sha>  the PR's base commit; diffed against HEAD of the current repo.
#   Omit or pass empty for a non-PR run -> prints ALL.
set -euo pipefail

BASE="${1:-}"
if [ -z "$BASE" ]; then
  echo "ALL"
  exit 0
fi

# A change to any root build file invalidates crate-scoped reasoning, and a
# change to CI/workflow or contributor tooling files (scripts/, .github/) is
# exactly the kind of PR that must see the FULL matrix on the PR itself, not
# just after merge.
if [ -n "$(git diff --name-only "${BASE}..HEAD" -- Cargo.toml Cargo.lock rust-toolchain.toml scripts/ .github/ 2>/dev/null)" ]; then
  echo "ALL"
  exit 0
fi

# Distinct crate names from changed paths under crates/<name>/... .
# Crate directory names are the package names across the workspace (verified
# by tests/test_ci_fast_lane.py), so the sed mapping is exact.
crates="$(git diff --name-only "${BASE}..HEAD" -- crates/ 2>/dev/null | sed -nE 's#^crates/([^/]+)/.*#\1#p' | sort -u)"
if [ -z "$crates" ]; then
  exit 0
fi

for c in $crates; do
  printf -- '-p %s ' "$c"
done
echo
