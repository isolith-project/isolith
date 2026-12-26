# AGENTS.md

Instructions for coding agents working in this repository. This is the single
agent-facing entry file. If a tool-specific file (`CLAUDE.md`, `.cursorrules`) is
ever added, it should point here rather than duplicate this text.

## Build and test

Rust is pinned by `rust-toolchain.toml` (1.98.1). Python tooling runs through `uv`.

- Whole local gate, one command: `cargo xtask ci` (fmt, clippy, unit and integration
  tests, `pytest tests/`)
- Python acceptance tests: `uv run pytest tests/ -q` (stdlib, no network)
- Rust crates: `cargo test --workspace`
- Precommit quality gate: `bash scripts/gate/precommit-gate.sh`
- Open CASCADE tier: `cargo xtask ci --kernel`; `cargo xtask --help` lists the rest

## Where things live

- `crates/` one crate per subsystem (`oep-app`, `oep-geo`, `oep-pdm`, ...)
- `tests/` acceptance tests; `python/` and `xtask/` tooling
- `docs/layout.md` layout map; `docs/scope-register.json` the scope register;
  `docs/licensing-boundary.md` the per-directory licence split
- `workstreams/` design records and proof transcripts
- `docs-site/` the documentation site the delivery stack serves

## Rules no linter can check

- Write the acceptance test before the implementation. A task is done when a test
  passed on real material, not when a log line says so.
- One change at a time. Large rewrites are rejected in review.
- Program prose contains no em dash (U+2014). Several acceptance tests fail commits
  that introduce one.
- Never commit credentials, environment files or generated build output.
- Every commit carries a `Signed-off-by` line (`git commit -s`); CI fails the DCO
  check without it.
- `main` is PR-protected. Do not merge your own pull request unless the task says
  so.
