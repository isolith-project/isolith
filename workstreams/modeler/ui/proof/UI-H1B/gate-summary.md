# UI-H1B six-leg gate

## Final merged head (wave/ui-h)

Runs after the no-ff merge of `ui/h1b-a11y-names` onto `github/wave/ui-h`.
Add the merged-head sha and per-leg results here from the transcripts in
`transcripts/gate/` once the landing merge is done.

| Leg | Result | Transcript |
|---|---|---|
| `cargo fmt --all -- --check` | TBD | `gate/01-fmt.txt` |
| `cargo clippy --workspace --all-targets --keep-going -- -D warnings` | TBD | `gate/02-clippy.txt` |
| `cargo test --workspace` | TBD | `gate/03-test-workspace.txt` |
| `python3 scripts/licensing-check.py` | TBD | `gate/04-licensing.txt` |
| `bash scripts/gate/precommit-gate.sh` | TBD | `gate/05-precommit.txt` |
| `bash scripts/ui/shot.sh` | TBD | `gate/06-shot.txt` |

## Audit-acceptance recap (feature head c6e40b0)

- Audit before: gaps 2, commands 39/39.
- Audit after: gaps 0, commands 39/39.
- Tree names: `3D viewport: drag to orbit, scroll to zoom` (viewport), `Part name` (field).
- Falsification: removing either name fails the audit; both scratch copies reverted.
- No layout change, no behaviour change, no test weakened.
