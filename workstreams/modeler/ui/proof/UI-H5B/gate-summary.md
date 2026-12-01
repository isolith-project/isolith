# UI-H5B seven-leg gate summary

Run with `run_full_gate.sh` from the card worktree; one transcript per leg under
`transcripts/`. Every leg quoted from the transcript's LAST line. See also
`PROOF.md` and `superseded/diff-old-vs-new.json` for the launch-golden diff.

## Feature head (a221f39, ui/h5b-tree-binding)

- leg 1 fmt: `LEG1_FMT_RC=0`
- leg 2 clippy: `LEG2_CLIPPY_RC=0` (workspace `--all-targets --keep-going -D warnings`; one
  `needless_option_as_deref` in tree_binding fixed in 5a5dd30 before the clean run)
- leg 3 workspace tests: `LEG3_TEST_RC=0` `CLEAN_ATTEMPT=1` (244 suites, 9883
  passed, 0 failed; the 7 tree tests all ok, tree_binding 195/0,
  tree_empty_state 197/0)
- leg 4 licensing: `LEG4_LICENSING_RC=0` (6/6 - 535 deps unchanged)
- leg 5 precommit: `LEG5_PRECOMMIT_RC=0` (pytest 559 passed / 28 skipped,
  cargo test green)
- leg 6 em-dash: `LEG6_EMDASH_RC=0` (0 em-dashes across tree.rs,
  tree_empty_state.rs, tree_binding.rs)
- leg 7 shot: `SHOT_RC=0` (green on the refreshed launch golden 0700f5ce)

## Merged wave head (8a96bda, merge-UI-H5B)

- leg 1 fmt: `LEG1_FMT_RC=0`
- leg 2 clippy: `LEG2_CLIPPY_RC=0`
- leg 3 workspace tests: `LEG3_TEST_RC=0` `CLEAN_ATTEMPT=1` (244 suites,
  9883 passed, 0 failed - identical to the feature head; tree tests 7/7 ok)
- leg 4 licensing: `LEG4_LICENSING_RC=0` (6/6, 535 deps unchanged)
- leg 5 precommit: `LEG5_PRECOMMIT_RC=0` (pytest 559 passed / 28 skipped,
  cargo test green)
- leg 6 em-dash: `LEG6_EMDASH_RC=0` (0)
- leg 7 shot: `SHOT_RC=0` (0700f5ce, byte-stable)

## Note on the shot flake

The first feature-head gate's leg 7 hit a nondeterminism guard failure
(two captures differed) once while the precommit pytest was still running on
the box: the guidance overlay's rendered frame raced under CPU load. The clean
runs (feature and merged) are green, and the launch golden stays byte-stable at
0700f5ce across repeated shot.sh invocations. The failure was environmental,
not a code change.
