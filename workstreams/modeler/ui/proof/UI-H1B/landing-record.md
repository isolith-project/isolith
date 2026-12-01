# UI-H1B landing record

Card: UI-H1B A11Y-NAMES. Feature branch `ui/h1b-a11y-names` landed onto
`github/wave/ui-h` with a no-ff merge. Main untouched.

- Feature branch tip: `e38df7a` (proof) / `c6e40b0` (fix, DCO-signed), pushed
  to github, remote read-back `e38df7ae7daf3746db04bbb2d2cc7506f91e63e8`.
- Wave head before merge: `b2aa098` (UI-H1's merged-head gate commit).
- No-ff merge onto the wave: `2b0fab4` (merge-UI-H1B, parents b2aa098 +
  e38df7a).
- `wave/ui-h` pushed to github: remote read-back equals local HEAD
  `2b0fab4` (verified).

## What landed

Named the two reachable-but-unnamed widgets UI-H1's a11y audit pinned:

1. `crates/oep-app/src/panels/viewport.rs`: the interactive 3D viewport
   canvas response now carries `Response::accessible_name("3D viewport: drag
   to orbit, scroll to zoom")`, egui 0.37's mechanism for naming a widget
   response with no visible label.
2. `crates/oep-app/src/panels/annotate.rs`: the drafting title-block
   part-name text field now carries `Response::accessible_name("Part name")`.
   The adjacent text is the placeholder (`hint_text`), not a separate Label,
   so there is nothing to associate with `labelled_by`; the egui-documented
   fallback is `accessible_name`, which is used.
3. `crates/oep-app/tests/a11y_audit.rs`: the pinned gap list is EMPTY. The
   suite now fails on any reachable-and-unnamed widget and fails again if
   either name is removed (falsification quoted in PROOF.md).

Measured: audit gaps 2 to 0 while commands stay 39/39; the accesskit tree
exposes `3D viewport: drag to orbit, scroll to zoom` and `Part name` (read
from the tree, transcripts/treenames/03-tree-names.txt); both falsifications
fail on exactly the removed widget.

Ledger: `workstreams/modeler/ui/proof/UI-H1B/PROOF.md` (+ transcripts).

Six-leg gate on the merged head `2b0fab4`: all six legs PASS (fmt 0, clippy 0,
workspace 8449 passed / 0 failed, licensing 535 deps in sync, precommit pytest
559/28 + cargo test green, shot golden `2c51ab37...` byte-identical), quoted
in `gate-summary.md` + `transcripts/gate/`. `target/` deleted before
completion.
