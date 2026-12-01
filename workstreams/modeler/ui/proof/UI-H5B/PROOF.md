# UI-H5B UI-TREE-BINDING: model tree follows the open document; drop the wave-C placeholder

Found by reading the first-run screenshot rather than the proof prose: after
opening the bundled sample part, the tree header read `sample part / 1 body, 1
feature` while the rows beneath were still the demo import's `edpart (Part)`,
`step-shell-1 (Body)`, `step-import (ImportStep)`. The tree seeded ONCE from
the committed demo STEP (or TREE_SEED_KEY in tests) and never re-read when the
editor's current document changed. The frozen `tree_empty_state` contract also
locked the note `Feature tree arrives in wave C (UI-C1)` into the shipped UI
six waves after wave C shipped.

## What UI-H5B changes

`crates/oep-app/src/panels/tree.rs` (owned) now BINDS to the live document on
every frame. It reads the doc panel's `DOC_REPORT_KEY` oracle - the same
plain-String report the header already parsed - and compares the LIVE
document's content hash. When the hash changes (a vault open, the bundled
sample part, an import, a recent open, a new document), the tree re-reads that
document from the SAME editorial sources the editor uses (`onboarding::
SAMPLE_PART_EMBEDDED_JSON`, each `recent=` path, the committed demo STEP, the
vault working-doc JSON) and adopts exactly the one whose `document_hash` equals
the report hash - a byte-exact gate, so the tree can NEVER show one document's
rows under another document's name.

- `TREE_SEED_KEY` stays a test-only seam (first live-report sight keeps the
  seeded model; a later identity CHANGE replaces the stale seed with the live
  document) - the card requires the seam to survive.
- The wave-C note is REMOVED from the shipped UI. Where an open document
  genuinely has no rows, the tree renders the honest product-voice empty state
  `this part has no features yet` (weak, italics), never a date-stamped
  promise.
- `crates/oep-app/tests/tree_empty_state.rs` (owned) is updated deliberately:
  its assertions now check the NEW behaviour and the reason for the change is
  in its comments; the test is NOT deleted and no assertion depends on the old
  string.
- NEW `crates/oep-app/tests/tree_binding.rs` (owned) proves the whole story in
  one measured acceptance.

## Acceptance, measured

### 1. Open the bundled sample part -> the tree names the sample part's own rows

Real `app::App` (kittest + the shipped tree.rs via `#[path]`), bundling the
same `sample-part.oepdoc` asset (crates/oep-app/assets/sample-part.oepdoc,
part ISO-SPART-001, body `base`, feature `base extrusion`). The production
one-click entry `onboarding::open_sample_part` is called on a real app whose
doc panel independently auto-opened the committed demo STEP, so the test
proves the tree RE-BOUND from the demo to the sample:

```
tree_rebinds_from_demo_to_sample_part_and_back ... ok
```
quotes, after `open_sample_part`:
- rows seen (AccessKit labels): `Sample Part (Part)`, `base (Body)`,
  `base extrusion (Extrude)` - the sample part's own body and feature
- NOT seen: `edpart (Part)`, `step-shell-1 (Body)`, `step-import (ImportStep)`
- tree report: `open=1 parts=1 bodies=1 features=1`
- the wave-C string is absent from the tree text
- doc oracle: `file=sample part bodies=1 features=1`

### 2. Open a different document -> the tree re-binds (not seeds once)

The same test then presses Ctrl+O, which the doc panel maps to re-importing
the committed demo STEP into a fresh unsaved document - a DIFFERENT document
from the sample part:
- rows seen after Ctrl+O: `edpart (Part)`, `step-shell-1 (Body)`,
  `step-import (ImportStep)`
- NOT seen: `Sample Part (Part)`, `base (Body)`, `base extrusion (Extrude)`

Proving the tree re-reads the live document rather than seeding once.

### 3. The wave-C string is gone from the shipped path and the built binary

```
grep -rn "Feature tree arrives in wave C" crates/oep-app/src/   -> 0 matches
strings target/debug/isolith | grep -c "Feature tree arrives in wave C" -> 0
```
(Both verified; the string now appears ONLY inside the tests that assert its
ABSENCE, plus the historical UI-A11 proof and UI-H5B PROOF prose.)

### 4. The updated tree_empty_state test, quoted green

```
=== tree_empty_state ===
test tree_shows_honest_empty_state_when_open_document_has_no_features ... ok
test tree_names_open_document_with_truthful_counts_and_real_rows ... ok
test tree_says_no_model_open_with_empty_session_oracle ... ok
test tree_updates_to_named_document_on_open_without_restart ... ok
test result: ok. 197 passed; 0 failed
=== tree_binding ===
test selection_after_rebind_targets_the_live_documents_row ... ok
test seeded_model_is_replaced_when_the_live_document_changes ... ok
test tree_rebinds_from_demo_to_sample_part_and_back ... ok
test result: ok. 195 passed; 0 failed
```

### 5. Screenshots at 1600x1000, each captured twice byte-identical

Real binary through the XTEST injector (`ui_h5b_inject.c` adds the `ctrl-o`
action), two independent fresh-profile launches per frame, whole 1600x1000
root captured with xwd -> deterministic PNG decoder. Two frames, each asserting
the exact tree STATE:

| frame | sha256 | tree header | tree rows |
|---|---|---|---|
| `sample-part-tree.png` | `6ddd028ef5f9684a10bb8e147ef51436a2f8cf09796f9826732fb622428bf6e9` | `sample part` / `1 body, 1 feature` | `Sample Part (Part)`, `base (Body)`, `base extrusion (Extrude)` |
| `second-doc-tree.png` | `60d9ab34a745d801e5226f349660b2d4b079e5a1eadd7e28bbe4ff467c6c916e` | `edpart.step` / `1 body, 1 feature` | `edpart (Part)`, `step-shell-1 (Body)`, `step-import (ImportStep)` |

Both frames were byte-identical across their two captures (the committed
`.sha256` is the determinism oracle), verified by re-hashing the committed
PNGs against their sidecars (MATCH on both). Tree-column crops
(`*-tree-crop.png`) are DERIVED from the captured frames for legible quoting in
this document - they are crops, not independent captures.

### 6. The six-leg gate on the merged head

See `transcripts/` and `gate-summary.md`. Every leg quoted from its
transcript's LAST line.

## The launch golden drifted (honestly)

This card removes the wave-C note from the DEFAULT screen (the demo STEP
arrives auto-opened on a fresh profile, so the note was visible at launch), so
`scripts/ui/shot.sh` reports deterministic byte drift vs the committed golden:
`current 0700f5ce...` vs `golden 08a6c297...`. The old golden is preserved
byte-for-byte as
`proof/UI-H5B/superseded/ui-a2-golden-before-ui-h5b.png` (+ sha256 sidecar
`08a6c297...`), refreshed through shot.sh, and shot.sh is green on the
refreshed golden (twice, byte-stable at `0700f5ce...`).

Pixel diff (old -> new, computed from the two committed PNGs): 124,608 moved
pixels = 12.17% of the 1,024,000-pixel frame, bounding box x 1..875, y 88..311.
The change has two legitimate parts:
1. the LEFT tree column: the wave-C note line is gone and the rows sit where
   the note used to be (this card's change);
2. the CENTRE viewport band: the new frame also carries the UI-H5 first-run
   guidance overlay, which was NOT present in the UI-H4-era golden (the last
   regolden predates UI-H5; UI-H5 shipped the guidance but did not regolden
   the ui-a2 launch frame). The diff map is reproduced in
   `superseded/diff-old-vs-new.json` and as `diffmap.png` for inspection.
3. the tree rows under the guidance still read `edpart.step` with the demo's
   own rows (verified in the refreshed frame), so the binding holds at launch.

## Findings for other panels (not owned)

- `crates/oep-app/src/panels/properties.rs` keeps the same once-seeded pattern
  the tree had (seeds from TREE_SEED_KEY or the committed demo STEP and does
  not re-read when the document changes). It is NOT in this card's owned set
  (`doc.rs`, `onboarding.rs`, and `Cargo.toml` are also off-limits), so it is
  named here as a finding, not fixed. Recommendation for a follow-on card:
  bind the properties panel to the live document the same way the tree now
  does (read the doc report hash, re-read when it changes).

## Self-check

- no test deleted or weakened: `tree_empty_state` still 197/0 with the
  deliberate new assertions; `feature_tree`, `rollback`, `property_panel`,
  `variable_table`, `doc_io`, `onboarding` all re-run green on the merged head.
- the placeholder string is gone from product code (src grep 0) and from the
  binary's strings (0); it remains only in tests asserting its absence.
- the tree cannot show one document's rows under another document's name: the
  byte-exact `document_hash` gate plus the two-document acceptance prove it.
- `target/` deleted before completion (see the completion commit).
