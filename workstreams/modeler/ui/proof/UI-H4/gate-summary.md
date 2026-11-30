# UI-H4 six-leg gate

## Committed feature head

The six-leg gate was run once on the committed feature head of the UI-H4
branch (`ui/h4-prefs`), source identical to what lands (head `b32d645`).

| Leg | Result | Transcript |
|---|---|---|
| `cargo fmt --all -- --check` | PASS (0) | `transcripts/gate/01-fmt.txt` |
| `cargo clippy --workspace --all-targets --keep-going -- -D warnings` | PASS (0) | `transcripts/gate/02-clippy.txt` |
| `cargo test --workspace` | PASS (0) - 242 suites, 9406 passed / 0 failed (prefs suite 196/0 including `autosave_cadence_preference_changes_actual_timing`), clean attempt 1 | `transcripts/gate/03-test-workspace.txt` |
| `python3 scripts/licensing-check.py` | PASS (0) - 535 deps, 34 crates / 34 boundary rows in sync | `transcripts/gate/04-licensing.txt` |
| `bash scripts/gate/precommit-gate.sh` | PASS (0) - pytest 559 passed / 28 skipped, cargo test green | `transcripts/gate/05-precommit.txt` |
| em-dash guard on owned src+test files | PASS (0) - 0 em-dashes | `transcripts/gate/06-emdash.txt` |

## Merged wave head

After landing onto `github/wave/ui-h` (no-ff merge `f36f74e`), the six-leg
gate was re-run once on that merged head, same legs, all green. Transcripts
under `transcripts/gate-merged/`:

| Leg | Result | Transcript |
|---|---|---|
| `cargo fmt --all -- --check` | PASS (0) | `transcripts/gate-merged/01-fmt.txt` |
| `cargo clippy --workspace --all-targets --keep-going -- -D warnings` | PASS (0) | `transcripts/gate-merged/02-clippy.txt` |
| `cargo test --workspace` | PASS (0) - 242 suites, 9406 passed / 0 failed, clean attempt 1 (prefs suite 196/0) | `transcripts/gate-merged/03-test-workspace.txt` |
| `python3 scripts/licensing-check.py` | PASS (0) - 535 deps, 34 crates / 34 boundary rows in sync | `transcripts/gate-merged/04-licensing.txt` |
| `bash scripts/gate/precommit-gate.sh` | PASS (0) - pytest 559 passed / 28 skipped, cargo test green | `transcripts/gate-merged/05-precommit.txt` |
| em-dash guard on owned src+test files | PASS (0) - 0 em-dashes | `transcripts/gate-merged/06-emdash.txt` |

Remote read-back verified: `github/wave/ui-h` == local merged head
`f36f74e05a31662fb7357a0479344ee93962cb72`; `main` untouched.

## Notes

- Leg 3 is the acceptance that matters most here: the prefs suite
  (196 tests in the same binary as the app's unit tests) is green inside the
  full workspace run on a clean `-j 1` run, including the real-timing cadence
  test the resume pass had red. The full-suite flake root cause was a test
  hermeticity defect, fixed (see PROOF.md Acceptance 2).
- No gate script changed. No new runtime dependency (the prefs tests are one
  more oep-app test binary on the existing `egui_kittest` dev-dependency, so
  the licensing boundary is unchanged).
