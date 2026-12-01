# UI-H2 landing record

Card: UI-H2 UI-KEYMAP. Feature branch `ui/h2-keymap` landed onto
`github/wave/ui-h` with a no-ff merge. Main untouched.

- Feature branch tip: `20b8c4e` (merged-head gate re-run), pushed to github,
  remote read-back verified (`ui/h2-keymap` on github).
- Wave head before merge: `52ee900` (UI-H1B A11Y-NAMES).
- No-ff merge onto the wave: `290db14` (merge-UI-H2).
- `wave/ui-h` pushed to github: remote read-back equals local HEAD `290db14`
  (verified). The merge's second parent is exactly the feature tip `20b8c4e`,
  minus the STEP-0 merge commit the feature carried, so every feature commit
  rides the wave.

## What landed

The context-true `?` keyboard-map overlay and the status-bar footer hint
line, both GENERATED from the one input table
(`crates/oep-app/src/input.rs`) plus the command registry
(`crates/oep-shell/src/commands.rs`) - no hand-maintained key list anywhere.

1. `crates/oep-app/src/panels/keymap.rs` (new): `Context {Viewport, Sketch,
   Drafting}` gating by surface; `key_rows(context)` is the single derivation
   the overlay renderer, the footer line and the anti-drift test all share;
   `footer_hints(context)` from the registry's additive `HINT_PRIORITY` table
   (three to five keys, always active in the current context); `?` /
   Shift+Slash toggle, Escape close with focus restore to the opener, a
   pre-shell Escape seam so the overlay's Esc wins over the viewport's
   sketch-exit Esc in every context; the palette-host "Keys (?)" affordance;
   context legend.
2. `crates/oep-shell/src/commands.rs`: `HINT_PRIORITY` (additive, no
   `CommandSpec` edits) - `search, undo, sk:solve, view:frame, save,
   editor:open`; `sk:solve` is sketch-only so the footer visibly changes
   between contexts.
3. `crates/oep-app/tests/keymap.rs` (new): anti-drift both directions for
   every context (every key listed maps to a command active there; every
   active command with a key appears), the two quoted contexts differ and
   every entry is a real active binding, footer hints 3-5 all-active changing
   per context, every `HINT_PRIORITY` name resolves, and the interactive
   paths (Shift+Slash open, Escape close + focus return, `?` toggle, palette
   host button, overlay readable at 1280x800).
4. `app.rs` wiring only: pre_escape, poll, overlay-last, footer label, Keys
   (?) control.

## Acceptance evidence (workstreams/modeler/ui/proof/UI-H2/)

- PROOF.md quotes the overlay and footer hint line for the two contexts
  (plain viewport vs sketch tool active); the lists differ at the Sketch
  group and each entry is a real active binding.
- 1600x1000 screenshots of the overlay in both contexts, captured twice,
  byte-identical, sha256 recorded (viewport `c3bbfbee...`, sketch
  `30c1d541...`), re-verified byte-identical on the merged head.
- Deliberate falsification: one binding retokenized in a scratch copy proved
  the anti-drift test fails (2 tests), then reverted.
- Six-leg gate green on the merged head `290db14`: fmt 0, clippy `-D
  warnings` 0, workspace 8635 passed / 0 failed (keymap 186, a11y_audit 184),
  licensing 535 deps / 34 rows in sync, precommit pytest 559/28 + cargo
  green, shot golden `9dc53d10` byte-identical.

## Deliberate default-frame regolden

The footer hint line and the "Keys (?)" affordance change the default launch
frame, so the `scripts/ui/shot.sh` golden was refreshed (B9/B10 precedent):
superseded golden preserved as `ui-a2-golden-before-ui-h2.png` (+.sha256),
new golden `9dc53d1041...` captured twice byte-identical.

`target/` deleted before completion. `main` untouched.
