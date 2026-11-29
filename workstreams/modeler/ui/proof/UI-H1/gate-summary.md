# UI-H1 six-leg gate

## Final merged head (wave/ui-h)

The accepted "six-leg gate on the merged head" was run once on the final
merged head after landing: `9dbc431` (`git checkout 9dbc431`, wave/ui-h
tip, merge-UI-H1 03fab19 + landing record). This is the exact tree that is
the wave head, including the H0B viewport-sync-recovery changes that landed
on the wave mid-run.

| Leg | Result | Transcript |
|---|---|---|
| `cargo fmt --all -- --check` | PASS (0) | `gate-merged/01-fmt.txt` |
| `cargo clippy --workspace --all-targets --keep-going -- -D warnings` | PASS (0) | `gate-merged/02-clippy.txt` |
| `cargo test --workspace` | PASS (0) - 8449 passed / 0 failed | `gate-merged/03-test-workspace.txt` |
| `python3 scripts/licensing-check.py` | PASS (0) - 535 deps, boundary doc 34 rows in sync | `gate-merged/04-licensing.txt` |
| `bash scripts/gate/precommit-gate.sh` | PASS (0) - pytest 559 passed / 28 skipped, cargo test green | `gate-merged/05-precommit.txt` |
| `bash scripts/ui/shot.sh` | PASS (0) - golden `2c51ab37...` byte-identical, no drift | `gate-merged/06-shot.txt` |

## Committed feature head

The same six-leg gate was also run on the committed feature head before
landing (identical source + new test, before the wave picked up H0B; the
`clean` commit after it removed two dead placeholder lines and fmt/clippy/
workspace were re-run on the final feature head `31f5da1`).

| Leg | Result | Transcript |
|---|---|---|
| `cargo fmt --all -- --check` | PASS (0) | `gate/01-fmt.txt` |
| `cargo clippy --workspace --all-targets --keep-going -- -D warnings` | PASS (0) | `gate/02-clippy.txt` |
| `cargo test --workspace` | PASS (0) - 8449 passed / 0 failed | `gate/03-test-workspace.txt` |
| `python3 scripts/licensing-check.py` | PASS (0) - 535 deps, boundary doc 34 rows in sync | `gate/04-licensing.txt` |
| `bash scripts/gate/precommit-gate.sh` | PASS (0) - pytest 559 passed / 28 skipped, cargo test green | `gate/05-precommit.txt` |
| `bash scripts/ui/shot.sh` | PASS (0) - golden `2c51ab37...` byte-identical, no drift | `gate/06-shot.txt` |

## Notes

- No gate script changed. `egui_kittest` was already a dev-dependency
  (UI-A2); this card adds no new run-time dependency, only the new audit test
  target, so the licensing boundary is untouched (both gates quoted above).
- `cargo test -p oep-app` (all test targets): PASS - includes the new
  `a11y_audit` binary (4 audit tests) and the UI-A6 palette suite (185) green
  with the focus/naming changes.
