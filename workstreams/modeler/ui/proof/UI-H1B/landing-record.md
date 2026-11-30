# UI-H1B landing record

Card: UI-H1B A11Y-NAMES. Feature branch `ui/h1b-a11y-names` landed onto
`github/wave/ui-h` with a no-ff merge. Main untouched.

- Feature branch tip: `<FEATURE_TIP>` (fix commit, DCO-signed), pushed to github.
- Wave head before merge: `<WAVE_BEFORE>`.
- No-ff merge onto the wave: `<MERGE>` (merge-UI-H1B).
- `wave/ui-h` pushed to github: remote read-back equals local HEAD (verified).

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

Six-leg gate on the merged head: quoted in `gate-summary.md` + transcripts/gate/.
`target/` deleted before completion.
