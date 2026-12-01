# UI-H3 landing record

Card: UI-H3 UI-TOOLBAR. Feature branch `ui/h3-toolbar` landed onto
`github/wave/ui-h` with a no-ff merge. Main untouched.

- Feature branch tip: `313aec9` (six-leg gate on the committed feature head),
  pushed to github; remote read-back verified (`ui/h3-toolbar` on github).
- Wave head before merge: `646074e` (UI-H2 UI-KEYMAP).
- No-ff merge onto the wave: `30c4b05` (merge-UI-H3).
- Landing/doc commits on top: `41e7d56` (landing record) and `e407ef1`
  (gate-summary dedupe) and `958929f` (this landing record; final head). `wave/ui-h` pushed to github: remote read-back
  equals local HEAD `958929f8a735a0873de6f8c382b0700aa2cb21dd` (verified
  via `git ls-remote`). The merge's second parent is exactly the feature tip,
  so every feature commit rides the wave.

## What landed

The flat single-row main command toolbar in the existing top strip, with
user customisation that persists per-user and a Reset that restores the
shipped default exactly.

1. `crates/oep-app/src/panels/toolbar.rs` (new): the toolbar row (rendered as
   flow content in the command-palette-host strip - no new region, no new
   AccessKit pane), the transient Customise overlay (add / remove / move /
   Reset to shipped default), and the single shipped default definition
   `DEFAULT_TOOLBAR`. Toolbar buttons route through the same
   registry-routing dispatch seam the command palette uses, so removing a
   toolbar button never removes the command itself.
2. `crates/oep-app/src/settings.rs`: the toolbar-arrangement settings surface
   (`toolbar.conf` in the shell config dir beside `layout.conf` /
   `vault.conf` / `recent.conf` - the one settings mechanism, no second
   store). A fresh profile (no file) derives the shipped default and never
   persists it as something else.
3. `crates/oep-app/src/panels/mod.rs`: register `pub mod toolbar`.
4. `crates/oep-app/src/app.rs` (wiring only): host `toolbar::strip` in the
   palette-host horizontal and draw `toolbar::overlay` at top level.
5. `crates/oep-app/tests/toolbar.rs` (new): the acceptance suite - five
   tests covering persistence quoted before/after restart, reset byte-diff,
   removal reachability (palette still finds it), the interactive surface,
   and the one-definition structural guard.

## Acceptance evidence (workstreams/modeler/ui/proof/UI-H3/)

- RESTART: persisted `toolbar.conf` quoted BEFORE and AFTER a restart on the
  same config dir, byte-identical (sha256 `083ae705...`); suite drives a
  real UI customisation through the restart and asserts byte-identity.
- RESET: customise, reset, serialise the reset result and the freshly
  generated default and diff them - byte-identical; the persisted file after
  reset equals the freshly generated default too.
- UNDO SAFETY: removing a command from the toolbar leaves it reachable - the
  removal note names the surface, the registry and the Ctrl+K palette still
  find it.
- SCREENSHOTS: `customised.png` and `reset.png` at 1600x1000, each captured
  twice and byte-identical (sha256 `e9671d35...` / `cae838df...`); the frame
  difference is confined to the toolbar strip (x 744-1006, y 0-19).
- FALSIFICATION: `falsification.md` - one default entry renamed to an
  unregistered command in a scratch worktree; the anti-drift and reset tests
  FAIL; reverted.
- SIX-LEG GATE: green on the committed feature head and on the merged wave
  head `30c4b05` (see `gate-summary.md`, transcripts under `transcripts/`).

## Deliberate default-frame regolden

Adding the toolbar row changes the default launch frame, so `scripts/ui/shot.sh`'s
golden was refreshed (B9/B10/UI-H2 precedent): superseded golden preserved as
`workstreams/modeler/ui/proof/ui-a2/ui-a2-golden-before-ui-h3.png`
(+`.sha256`), new golden `40883ce4...` captured twice byte-identical.

`target/` deleted before completion. `main` untouched. Feature branch
`ui/h3-toolbar` and merge branch `merge-UI-H3` both pushed to github.
