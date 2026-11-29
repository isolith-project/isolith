# UI-H1 six-leg gate on the committed head

Committed heads: `6daadf4` (`fix`), `c7bc683` (`proof`), `31f5da1`
(`clean`, drops a dead placeholder in the audit test). Final feature head:
`31f5da1`.

| Leg | Result | Transcript |
|---|---|---|
| `cargo fmt --all -- --check` | PASS (0) - re-run on final head 31f5da1 | `01-fmt.txt` |
| `cargo clippy --workspace --all-targets --keep-going -- -D warnings` | PASS (0) - re-run on final head 31f5da1 | `02-clippy.txt` |
| `cargo test --workspace` | PASS (0) - re-run on final head 31f5da1, 8449 passed / 0 failed | `03-test-workspace.txt` |
| `python3 scripts/licensing-check.py` | PASS (0) - 535 deps, boundary doc 34 rows in sync (Cargo.toml untouched by this card; identical on 6daadf4) | `04-licensing.txt` |
| `bash scripts/gate/precommit-gate.sh` | PASS (0) - pytest 559 passed / 28 skipped, cargo test green | `05-precommit.txt` |
| `bash scripts/ui/shot.sh` | PASS (0) - golden `2c51ab37...` byte-identical, no drift | `06-shot.txt` |

`cargo test -p oep-app` (all test targets): PASS (0) - includes the new
`a11y_audit` binary (4 audit tests) and the UI-A6 palette suite (185) green
with the focus/naming changes. The `clean` commit only removes two dead
placeholder lines from the audit test after the gate ran on 6daadf4; fmt,
clippy and the workspace test were re-run on the final head and stay green.

No gate script changed. `egui_kittest` was already a dev-dependency (UI-A2);
this card adds no new run-time dependency, only the new audit test target, so
the licensing boundary is untouched (leg 4 quoted above).
