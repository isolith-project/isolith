# UI-H1 landing record

Card: UI-H1 UI-A11Y-AUDIT. Feature branch `ui/h1-a11y-audit` landed onto
`github/wave/ui-h` with a no-ff merge. Main untouched.

- Feature branch tip: `9bebf9e` (proof refresh), pushed to github, remote
  read-back `9bebf9e1411a37f09b1520692efb34886180575e`.
- Wave head before merge: `9b39ac4` (H0B viewport-sync-recovery).
- No-ff merge onto the wave: `03fab19` (merge-UI-H1).
- `wave/ui-h` pushed to github: remote read-back
  `03fab193820711a10c244d3050cf90b1f7816446` equals local HEAD `03fab19`
  (verified). The merge's second parent is exactly the feature tip
  `9bebf9e`, so every feature commit rides the wave.

## What landed

The accessibility floor for the modeler UI. New `crates/oep-app/tests/
a11y_audit.rs` (the enforcement) drives the real app at 1280x800 through
egui_kittest and asserts:

1. Command registry reachability both directions: 39 commands, all labelled
   (name + summary), all reachable by palette path or keyboard binding, no
   orphans; every binding token and palette-listed command resolves in
   `oep_shell::commands`. Quoted count: `commands: 39, labelled: 39,
   reachable: 39, orphans: 0`.
2. Focus order: the Tab walk visits every interactive panel, wraps without
   trapping, and the command palette returns focus to the surface that
   opened it (Esc, routed Enter and Ctrl+K toggle). Names the palette filter
   field (`accessible_name("filter commands")`) in the owned `palette.rs`.
3. AccessKit naming: every interactive widget reachable at 1280x800 is
   named, with the two reachable-but-unnamed widgets (viewport canvas in
   viewport.rs, drafting part-name field in annotate.rs) pinned as a
   documented gap list that must be exactly those two - cards that own those
   panel files own the fix.

Ledger: `workstreams/modeler/ui/proof/UI-H1/a11y-audit.md` (also the
command table, focus order, and the explicit not-fixed gaps with reasons).

Six-leg gate green on the committed head: fmt 0, clippy `-D warnings` 0,
`cargo test --workspace` 8449 passed / 0 failed, licensing 535 deps in
sync, precommit pytest 559 passed / 28 skipped + cargo test green, shot
golden `2c51ab37...` byte-identical. `target/` deleted before completion.
