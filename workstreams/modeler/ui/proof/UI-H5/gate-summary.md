# UI-H5 six-leg gate summary

Run with `run_full_gate.sh` from the card worktree; one transcript per leg under
`transcripts/`. Every leg quoted from the transcript's LAST line. See also
`PROOF.md`.

## Feature head (be195a0, ui/h5-onboarding)

- leg 1 fmt: `LEG1_FMT_RC=0`
- leg 2 clippy: `LEG2_CLIPPY_RC=0`
- leg 3 workspace tests: `LEG3_TEST_RC=0` `CLEAN_ATTEMPT=1` (243 suites,
  9687 passed, 0 failed; onboarding 201/0, measure 205/0, toolbar 197/0,
  viewport 195/0)
- leg 4 licensing: `LEG4_LICENSING_RC=0` (6/6 - 34 crates match the boundary
  map; no new dependency, 535 deps unchanged)
- leg 5 precommit: `LEG5_PRECOMMIT_RC=0` (pytest 559 passed / 28 skipped,
  cargo test green)
- leg 6 em-dash: `LEG6_EMDASH_RC=0` (0 em-dashes across the 10 owned
  src+test files)

## Merged wave head (9a365ab, merge-UI-H5)

- leg 1 fmt: `LEG1_FMT_RC=0`
- leg 2 clippy: `LEG2_CLIPPY_RC=0`
- leg 3 workspace tests: `LEG3_TEST_RC=0` `CLEAN_ATTEMPT=1` (243 suites,
  9687 passed, 0 failed - identical to the feature head; onboarding 201/0)
- leg 4 licensing: `LEG4_LICENSING_RC=0` (6/6 - 34 crates, 535 deps
  unchanged)
- leg 5 precommit: `LEG5_PRECOMMIT_RC=0` (pytest 559 passed / 28 skipped,
  cargo test green)
- leg 6 em-dash: `LEG6_EMDASH_RC=0` (0 em-dashes)
