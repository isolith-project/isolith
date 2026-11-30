# UI-H4 landing record

Card: UI-H4 UI-PREFS. Feature branch `ui/h4-prefs` landed onto
`github/wave/ui-h` with a no-ff merge. Main untouched.

- Feature branch tip: `d800d56` (PROOF, README row, regolden), pushed to
  github; remote read-back verified (`ui/h4-prefs` on github == d800d56).
- Wave head before merge: `fb8a923` (UI-H3 UI-TOOLBAR).
- No-ff merge onto the wave: `f36f74e` (merge-UI-H4); second parent is
  exactly the feature tip d800d56, so every feature commit rides the wave.
- `wave/ui-h` pushed to github: remote read-back equals local head
  `f36f74e05a31662fb7357a0479344ee93962cb72` (verified via `git ls-remote`).
- `main` untouched: local `main` stayed at `bed3d5040eef32a3140219da6f846a4e89433b5a`
  and `github/main` at `42bc26109e2f37b8b9467921d4e05268bda2523d`; this card
  never pushes to main (no push targeted main anywhere in the card).

## What landed

The preferences surface: theme, units, autosave cadence, and the decision
#20 update-check toggle with the one-off disable offer.

1. `crates/oep-app/src/panels/prefs.rs` (new): the Preferences overlay
   (Theme, Units, Autosave interval, Update check), opened from a
   "Preferences" affordance in the palette-host strip, closed by Escape or
   Close. Live-apply where feasible; honest notes elsewhere.
2. `crates/oep-app/src/settings.rs`: `prefs.conf` persistence (the one
   settings mechanism, key=value beside `vault.conf`/`toolbar.conf`), the
   decision #20 update-check toggle seam (`update-check.json`, the file
   `oep_update::config::resolve()` reads, fields preserved byte-for-byte),
   and the one-off disable-offer ledger (`update-offers.json`, the exact
   `oep_update::offer` shape).
3. `crates/oep-app/src/autosave.rs` (wiring only): `interval_ms()` reads the
   persisted cadence preference (env override still wins; clamped to the
   documented bound). Plus the hermeticity fix for the env-mutating unit
   test (shared `AUTOSAVE_ENV_LOCK` + full env restore).
4. `crates/oep-app/src/app.rs` (wiring only): host the strip affordance,
   apply the theme each frame, draw the overlay at top level.
5. `crates/oep-app/tests/prefs.rs` (new): the acceptance suite (196 tests in
   the prefs binary including the app's unit tests).
6. `workstreams/modeler/ui/proof/UI-H4/`: this proof (capture script,
   gate runner, screenshots, falsification, gate transcripts).

## Acceptance evidence (workstreams/modeler/ui/proof/UI-H4/PROOF.md)

- ROUND-TRIP: every preference set to a non-default value survives a restart
  byte-for-byte (`theme=dark unit=in autosave_interval_ms=120000`,
  update_check on); suite drives two real `App` launches on the same config
  dir and asserts the persisted bytes and the restarted report agree.
- CADENCE: two REAL autosave timings from a dirty working document
  (`short_cadence=1600 short_fired_after_ms=1296`, `long_cadence=12000
  not_fired_after_ms=1714 long_fired=1`) quoted from the app, not the file.
  The resume-pass gate failure (short cadence landed 12348 ms) was a test
  hermeticity defect (the env-mutating unit test leaked
  `ISOLITH_AUTOSAVE_INTERVAL_MS`), fixed and falsified.
- UPDATE TOGGLE: before(on)/after(off) quoted, the no-network proof (canary
  loopback listener received 0 connections when disabled), the exact one-off
  disable offer text, and the persisted answer surviving a restart.
- THEME: fresh profile applies LIGHT; clicking Dark installs the palette the
  same frame; `prefs_defaults_are_light_mm_and_documented_cadence` pins the
  fresh-profile defaults to light / mm / 30 s.
- SCREENSHOTS: `default.png` / `changed.png` at 1600x1000, each captured
  twice byte-identical (sha256 `0f926112...` / `34a800b2...`), differing by
  761141 pixels (the theme + control change).
- FALSIFICATION: `falsification.txt` - cadence wiring broken in a scratch
  worktree, the short-cadence leg FAILs (669 ms vs ~1.6 s); reverted.

## Deliberate launch-frame regolden

Adding the Preferences button to the palette-host strip changes the default
launch frame, so `scripts/ui/shot.sh`'s golden was refreshed (B9/B10/H2/H3
precedent): superseded golden preserved as
`workstreams/modeler/ui/proof/ui-a2/ui-a2-golden-before-ui-h4.png`
(+`.sha256`), new golden `08a6c2971a4718dc0f5b2ad6591d27bd7352f6e55abc5d4fc2f13b24e3cc46e8`
captured twice byte-identical via `shot.sh`.

## Six-leg gate

Green on the committed feature head (`b32d645`, plus the proof tail at
`d800d56`) and on the merged wave head `f36f74e` (see `gate-summary.md`;
transcripts under `transcripts/gate/` and `transcripts/gate-merged/`). Both
heads: fmt 0, clippy `-D warnings` 0, `cargo test --workspace` 0 (9406
passed / 0 failed, prefs suite 196/0), licensing 6/6, precommit pytest
559/28 + cargo green, em-dash 0. DCO check passed on the feature range and
the landing (see the completion metadata).

`target/` deleted before completion. `main` untouched. Feature branch
`ui/h4-prefs` and merge branch `merge-UI-H4` both pushed to github.
