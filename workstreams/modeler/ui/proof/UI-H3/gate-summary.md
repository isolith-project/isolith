# UI-H3 six-leg gate

## Committed feature head

The six-leg gate was run once on the committed feature head of the UI-H3
branch (`ui/h3-toolbar`), source identical to what lands (head `b085866`).

| Leg | Result | Transcript |
|---|---|---|
| `cargo fmt --all -- --check` | PASS (0) | `transcripts/gate/01-fmt.txt` |
| `cargo clippy --workspace --all-targets --keep-going -- -D warnings` | PASS (0) | `transcripts/gate/02-clippy.txt` |
| `cargo test --workspace` | PASS (0) - 8898 passed / 0 failed (toolbar suite `tests/toolbar.rs` included) | `transcripts/gate/03-test-workspace.txt` |
| `python3 scripts/licensing-check.py` | PASS (0) - 535 deps, boundary doc 34 rows in sync | `transcripts/gate/04-licensing.txt` |
| `bash scripts/gate/precommit-gate.sh` | PASS (0) - pytest 559 passed / 28 skipped, cargo test green | `transcripts/gate/05-precommit.txt` |
| `bash scripts/ui/shot.sh` | PASS (0) - golden `40883ce4...` byte-identical (deliberate refresh; superseded frame preserved) | `transcripts/gate/06-shot.txt` |

## Notes

- No gate script changed. No new run-time dependency: the toolbar tests are
  one more oep-app test binary on the existing `egui_kittest` dev-dependency,
  so the licensing boundary is untouched (535 deps, 34 boundary rows in sync).
- The shot golden drifted because this card changes the DEFAULT launch frame
  (the toolbar row now renders in the palette-host strip). Per the B9/B10/
  UI-H2 precedent the golden was refreshed twice byte-identical; the
  superseded frame is preserved as
  `workstreams/modeler/ui/proof/ui-a2/ui-a2-golden-before-ui-h3.png`
  (+`.sha256`). Old golden sha `9dc53d10...`, new `40883ce4...`.
- Merged-head re-run: documented in `transcripts/gate-merged/` after the
  no-ff merge onto `github/wave/ui-h`.
