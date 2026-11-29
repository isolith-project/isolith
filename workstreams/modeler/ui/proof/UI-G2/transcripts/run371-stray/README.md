# run371-stray: artifacts written by the blocked run 371 worker

The board marked run 371 "blocked" at 2026-11-28 19:05 (orchestrator snapshot
pause), but its managed_worker process (pid 1499423) was not reaped and kept
writing into this worktree until ~20:12, racing the resumed run 372. Its
writes were moved here for the audit and are NOT part of run 372's proof; the
gate/acceptance/step0 evidence this card records is run 372's own, which is
independently verified. The stray was SIGTERM'd at 20:13 (verified gone); its
last observed action was a `cargo test --workspace --no-fail-fast -j 1`.
The legacy-gate clippy leg used the wrong flag order (`--keep-going` after
`--`) and the legacy step0 predates the run-372 STEP 0 record; both are
retained here only as the collision's paper trail.
