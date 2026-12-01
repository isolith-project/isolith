# UI-H5 landing record

Card: UI-H5 UI-ONBOARDING: first-run guidance, empty states, bundled sample
part. Feature branch `ui/h5-onboarding` landed onto `github/wave/ui-h` with a
no-ff merge. Main untouched.

- Feature branch tip: `b7217ef` (proof + feature gate), pushed to github;
  remote read-back verified (`ui/h5-onboarding` on github == b7217ef).
- Wave head before merge: `a202851` (UI-H4 UI-PREFS landing tail).
- No-ff merge onto the wave: `9a365ab` (merge-UI-H5); second parent is
  exactly the feature tip b7217ef, so every feature commit rides the wave.
- `wave/ui-h` pushed to github after the merged-head gate; the remote
  read-back after the push equals the local wave head (merge 9a365ab plus
  this landing tail), verified via `git ls-remote` and recorded in the
  completion metadata.
- `main` untouched: local `main` and `github/main` were never a push target
  in this card (see `git log --oneline -1 main` and the github read-back in
  the landing transcript).

## What landed

The first five minutes of the product:

1. `crates/oep-app/src/panels/onboarding.rs` (new): the first-run guidance
   overlay that names the three things that matter (open or create a local
   vault, open the sample part, find the command palette), each its real
   action, never blocks the editor, and disappears permanently once dismissed
   or completed. The panel is painted (click-through) in the upper viewport
   band; the four actions are egui Button Areas at `Order::Foreground` whose
   visuals are painted on top of the frame, so the guidance coexists with
   every edit surface (the whole suite races it: measure, toolbar, viewport
   all stay green).
2. `crates/oep-app/src/settings.rs`: the persisted first-run completion
   (`onboarding.conf` key=value), the ONE existing settings mechanism.
3. `crates/oep-app/assets/sample-part.oepdoc` (new): the bundled sample part -
   committed source, `include_str!`'d into the binary, opened offline in one
   click through `doc::hand_document_to_viewport` (no network, no vault, no
   file on disk). This is the document the wave-H installer acceptance
   ("opens the sample part") expects to open; delivery is inside the binary,
   so the installer needs no extra asset. No Cargo.toml change.
4. Empty states (additive text + one action each, no restructure) in
   `doc.rs`, `tree.rs`, `vault.rs`, `history.rs`, `assy_mates.rs`,
   `sheet.rs`: no document open, no vault configured, no revision history, no
   mates, no drawing sheet.
5. `crates/oep-app/src/app.rs` + `panels/mod.rs` (wiring only): the `show`
   and `pre_escape` slots for the guidance.
6. `crates/oep-app/tests/onboarding.rs` (new): the acceptance suite (201
   tests in its binary).
7. `workstreams/modeler/ui/proof/UI-H5/`: PROOF.md, capture script + XTEST
   injector, gate runner, four byte-identical 1600x1000 screenshots with
   sha256 sidecars, gate transcripts.
8. `workstreams/modeler/ui/README.md`: the UI-H5 row.

## Verification

- Six-leg gate green on the feature head `be195a0` AND on the merged wave
  head `9a365ab`: fmt 0, clippy `-D warnings` 0, `cargo test --workspace`
  243 suites / 9687 passed / 0 failed (clean attempt 1), licensing 6/6
  (34 crates / 535 deps unchanged), precommit PASS (pytest 559 passed / 28
  skipped + cargo test), em-dash 0 on the 10 owned files. Transcripts under
  `proof/UI-H5/transcripts/gate-feature/` and `proof/UI-H5/transcripts/gate-merged/`.
- DCO: every commit on the feature tip carries
  `Signed-off-by: Don Allen <don@redonealpha.com>`; the merge commit carries
  it too.
- `target/` deleted before completion.
