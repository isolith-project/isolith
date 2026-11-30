# UI-H2 six-leg gate

## Committed feature head

The six-leg gate was run once on the committed feature head of the UI-H2
branch (`ui/h2-keymap`), source identical to what lands.

| Leg | Result | Transcript |
|---|---|---|
| `cargo fmt --all -- --check` | PASS (0) | `transcripts/gate/01-fmt.txt` |
| `cargo clippy --workspace --all-targets --keep-going -- -D warnings` | PASS (0) | `transcripts/gate/02-clippy.txt` |
| `cargo test --workspace` | PASS (0) - 8635 passed / 0 failed | `transcripts/gate/03-test-workspace.txt` |
| `python3 scripts/licensing-check.py` | PASS (0) - 535 deps, boundary doc 34 rows in sync | `transcripts/gate/04-licensing.txt` |
| `bash scripts/gate/precommit-gate.sh` | PASS (0) - pytest 559 passed / 28 skipped, cargo test green | `transcripts/gate/05-precommit.txt` |
| `bash scripts/ui/shot.sh` | PASS (0) - golden `9dc53d10...` byte-identical (deliberate refresh; superseded frame preserved) | `transcripts/gate/06-shot.txt` |

## Merged wave head (after picking up UI-H1B)

The wave advanced while this card ran (UI-H1B A11Y-NAMES landed). The feature
branch merged STEP-0 `github/wave/ui-h` and the six-leg gate was re-run once
on that merged head (commit `917c44c`) and once on the landed no-ff merge
`290db14`, same legs, all green. Transcripts on the landed merge head under
`transcripts/gate-merged/`:

| Leg | Result | Transcript |
|---|---|---|
| `cargo fmt --all -- --check` | PASS (0) | `transcripts/gate-merged/01-fmt.txt` |
| `cargo clippy --workspace --all-targets --keep-going -- -D warnings` | PASS (0) | `transcripts/gate-merged/02-clippy.txt` |
| `cargo test --workspace` | PASS (0) - 8635 passed / 0 failed (keymap 186, a11y_audit 184) | `transcripts/gate-merged/03-test-workspace.txt` |
| `python3 scripts/licensing-check.py` | PASS (0) - 535 deps, 34 rows in sync | `transcripts/gate-merged/04-licensing.txt` |
| `bash scripts/gate/precommit-gate.sh` | PASS (0) - pytest 559/28 + cargo green | `transcripts/gate-merged/05-precommit.txt` |
| `bash scripts/ui/shot.sh` | PASS (0) - golden `9dc53d10...` byte-identical | `transcripts/gate-merged/06-shot.txt` |

UI-H1B changed only AccessKit names, no pixel, so the UI-H2 captures and the
regolden hold on the merged head unchanged.

## Notes

- No gate script changed. No new run-time dependency: `egui_kittest` was
  already a dev-dependency (UI-A2); the keymap suite is one more test binary,
  so the licensing boundary is untouched (535 deps, 34 boundary rows in sync).
- The shot golden drifted because this card changes the DEFAULT launch frame
  (footer hint line in the status bar, "Keys (?)" affordance in the palette
  host). That is a legitimate visual change, captured by shot.sh twice and
  byte-identical; the superseded golden is preserved as
  `workstreams/modeler/ui/proof/ui-a2/ui-a2-golden-before-ui-h2.png` (+
  `.sha256`), mirroring the B9/B10 regolden precedent. Old golden sha
  `2c51ab37...`, new `9dc53d10...`.
- The keymap anti-drift suite is `crates/oep-app/tests/keymap.rs`: 6 tests,
  all green on the feature head (186 total incl. embedded app unit tests).
