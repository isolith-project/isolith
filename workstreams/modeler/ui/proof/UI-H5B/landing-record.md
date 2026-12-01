# UI-H5B landing record on wave/ui-h

- feature head: `a221f39` on `ui/h5b-tree-binding`, pushed to github
- no-ff merge onto wave/ui-h: `8a96bda merge(UI-H5B): model tree follows the
  open document; drop the wave-C placeholder`
- proof tail on the merged wave head: `327ece4` (gate-merged transcripts +
  `gate-summary.md`)
- remote `github wave/ui-h` read-back == local HEAD (`327ece4`), `main`
  untouched

## What ships

The model tree binds to the editor's live document on every frame: it reads
the doc panel's `DOC_REPORT_KEY` oracle and compares the LIVE document's
content hash; when that changes (a vault open, the bundled sample part, an
import, a recent open, a new document) it re-reads the document from the same
editorial sources and adopts exactly the one whose `document_hash` matches -
a byte-exact gate, so the tree can never show one document's rows under
another document's name. The wave-C placeholder note is removed from the
shipped UI; an open document with no rows gets the honest product-voice empty
state `this part has no features yet`. `TREE_SEED_KEY` remains a test-only
seam (a stale seeded model is replaced by a live-document change).
`tree_empty_state.rs` was updated deliberately to assert the new behaviour;
new `tree_binding.rs` proves demo -> sample part -> demo re-binds through the
production one-click path.

## Acceptance (from PROOF.md, measured)

- open the bundled sample part -> tree rows are the sample part's own:
  `Sample Part (Part)`, `base (Body)`, `base extrusion (Extrude)` under
  `sample part / 1 body, 1 feature`; never edpart or step-shell-1.
- open a different document (Ctrl+O demo import) -> tree rows change to
  `edpart (Part)`, `step-shell-1 (Body)`, `step-import (ImportStep)` under
  `edpart.step`, proving re-bind rather than seed-once.
- wave-C string absent: 0 matches in `crates/oep-app/src/` and in the built
  binary's `strings`; present only in the tests that assert its absence.
- `--test tree_empty_state` 197/0 and `--test tree_binding` 195/0 quoted in
  PROOF.md.
- two 1600x1000 screenshots each captured twice byte-identical (sha256
  committed): `sample-part-tree.png 6ddd028e...`, `second-doc-tree.png
  60d9ab34...`.

## Seven-leg gate on the merged head

fmt 0, clippy `-D warnings` 0, workspace tests 244 suites / 9883 passed /
0 failed (clean attempt 1; the 7 tree tests ok), licensing 6/6 (535 deps
unchanged), precommit PASS (pytest 559 passed / 28 skipped, cargo test
green), em-dash 0, shot.sh green on the refreshed launch golden. Merged head
gate is identical to the feature head gate.

## Launch golden (honest regolden)

shot.sh reported deterministic byte drift vs the committed golden
(`current 0700f5ce...` vs `golden 08a6c297...`), which is legitimate: this
card removes the wave-C note from the default screen. Old golden preserved
byte-for-byte as `superseded/ui-a2-golden-before-ui-h5b.png` (+ sha256
sidecar), refreshed through shot.sh, green and byte-stable at `0700f5ce...`.
Pixel diff (see `superseded/diff-old-vs-new.json` and `diffmap.png`):
124,608 moved px = 12.169% of the 1,024,000-px frame, bbox x1..875 y88..311.
Two components: (1) left tree column - the wave-C note line is gone and the
rows shifted up (this card); (2) centre viewport band - the landed frame also
carries the UI-H5 first-run guidance overlay, which was absent from the
UI-H4-era golden (the last regolden predates UI-H5). Not refreshed silently.

## Finding for a follow-on card (not owned)

`crates/oep-app/src/panels/properties.rs` keeps the same once-seeded pattern
the tree had (seeds from TREE_SEED_KEY or the committed demo STEP and does
not re-read when the document changes). Not in this card's owned set, so it is
named as a finding, not fixed. The tree now demonstrates the pattern a
properties-panel follow-on should apply: read the doc report hash, re-read
when it changes.
