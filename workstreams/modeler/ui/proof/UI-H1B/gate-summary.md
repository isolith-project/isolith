# UI-H1B six-leg gate

## Final merged head (wave/ui-h)

The accepted "six-leg gate on the merged head" was run once on the final
merged head after landing: `2b0fab4` (wave/ui-h tip, merge-UI-H1B of
`ui/h1b-a11y-names` onto b2aa098). This is the exact tree that is the wave
head now.

| Leg | Result | Transcript |
|---|---|---|
| `cargo fmt --all -- --check` | PASS (0) | `gate/01-fmt.txt` |
| `cargo clippy --workspace --all-targets --keep-going -- -D warnings` | PASS (0) | `gate/02-clippy.txt` |
| `cargo test --workspace` | PASS (0) - 8449 passed / 0 failed (239 suites, incl. the 184-test a11y_audit binary green) | `gate/03-test-workspace.txt` |
| `python3 scripts/licensing-check.py` | PASS (0) - 535 deps, boundary doc 34 rows in sync | `gate/04-licensing.txt` |
| `bash scripts/gate/precommit-gate.sh` | PASS (0) - pytest 559 passed / 28 skipped, cargo test green | `gate/05-precommit.txt` |
| `bash scripts/ui/shot.sh` | PASS (0) - golden `2c51ab3722c2a72885d2ae7f97f72883fad24046adf39f31ff1fbb85a233a273` byte-identical, no drift | `gate/06-shot.txt` |

The `cargo test --workspace` leg ran the a11y_audit suite green
(`every_interactive_widget_in_the_shipped_layout_is_named ... ok` inside the
184-test binary), so the empty-gap-list assertion is enforced on the merged
head, not only on the feature head.

## Audit-acceptance recap (feature head c6e40b0 / merged head 2b0fab4)

- Audit before (merged head b2aa098): gaps 2, commands 39/39.
- Audit after: gaps 0, commands 39/39.
- Tree names read from the accesskit tree: `3D viewport: drag to orbit,
  scroll to zoom` (viewport canvas), `Part name` (drafting part-name field).
- Falsification quoted: removing either name fails the audit (rc 101); both
  scratch copies reverted byte-for-byte.
- No layout change, no behaviour change, no test weakened; the gap list and
  the code agree.
