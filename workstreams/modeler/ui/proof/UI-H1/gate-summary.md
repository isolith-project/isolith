# UI-H1 six-leg gate on the committed head

Committed head: `6daadf4` (`fix(UI-H1): a11y audit - name the palette filter
field, return focus on close`).

| Leg | Result | Transcript |
|---|---|---|
| `cargo fmt --all -- --check` | PASS (0) | `01-fmt.txt` |
| `cargo clippy --workspace --all-targets --keep-going -- -D warnings` | PASS (0) | `02-clippy.txt` |
| `cargo test --workspace` | PASS (0) - 8449 passed / 0 failed | `03-test-workspace.txt` |
| `python3 scripts/licensing-check.py` | PASS (0) - 535 deps, boundary doc 34 rows in sync | `04-licensing.txt` |
| `bash scripts/gate/precommit-gate.sh` | PASS (0) - pytest 559 passed / 28 skipped, cargo test green | `05-precommit.txt` |
| `bash scripts/ui/shot.sh` | PASS (0) - golden `2c51ab37...` byte-identical, no drift | `06-shot.txt` |

`cargo test -p oep-app` (all 33 test targets): PASS (0) - includes the new
`a11y_audit` binary (4 audit tests) and the UI-A6 palette suite (185) green
with the focus/naming changes.

No gate script changed. `egui_kittest` was already a dev-dependency (UI-A2);
this card adds no new run-time dependency, only the new audit test target, so
the licensing boundary is untouched (leg 4 quoted above).
