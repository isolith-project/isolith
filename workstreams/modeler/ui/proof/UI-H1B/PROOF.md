# UI-H1B A11Y-NAMES: accessible names for the viewport canvas and the title-block field

Wave H follow-on to UI-H1's UI-A11Y-AUDIT. UI-H1 proved 39 of 39 commands
labelled and reachable and pinned EXACTLY two reachable-but-unnamed widgets,
both in panel files that card did not own:

| Widget | Role in tree | Where | Why UI-H1 did not fix it |
| --- | --- | --- | --- |
| The interactive 3D viewport canvas | `Unknown` across the whole viewport region | `crates/oep-app/src/panels/viewport.rs`, the `allocate_rect(Sense::click_and_drag())` response | Editing viewport.rs belongs to the viewport-card wave |
| The drafting title-block part-name text field | `TextInput` at the bottom of the drafting panel | `crates/oep-app/src/panels/annotate.rs` | Editing annotate.rs belongs to the drafting-card wave. The field was labelled only by `hint_text`, which is not an accessible name in egui 0.37 |

This card names both, using the mechanism egui 0.37 provides for naming a
widget response, and moves the pinned gap list in the audit test to empty so
the fix and the ledger travel together.

## What changed

Two one-line-plus-comment changes, naming only, no layout and no behaviour:

1. `crates/oep-app/src/panels/viewport.rs`: the viewport canvas response is
   now named with `Response::accessible_name("3D viewport: drag to orbit,
   scroll to zoom")`. That is the exact egui-0.37 mechanism for giving a
   widget response an accessible name when nothing visible names it; there is
   no parallel labelling system invented here.
2. `crates/oep-app/src/panels/annotate.rs`: the drafting part-name field is
   now named with `Response::accessible_name("Part name")`. The adjacent text
   is the field's placeholder (`hint_text`), not a separate `Label` widget, so
   there is no real label to associate with `labelled_by` in this layout;
   egui 0.37's documented fallback for a text field without a label next to it
   is `accessible_name`, which is what this does.

`crates/oep-app/tests/a11y_audit.rs`: the pinned gap list (module doc comment
AND the `expected_gaps` assertion in
`every_interactive_widget_in_the_shipped_layout_is_named`) is now EMPTY, so
any reachable-and-unnamed interactive widget fails the suite. Removing a name
from either panel now fails it too (falsification quoted below).

## Measured (all quoted from real runs, transcripts/ in this directory)

### Audit before (pristine merged head b2aa098)

```
commands: 39, labelled: 39, reachable: 39, orphans: 0
unnamed interactive widgets reachable at 1280x800: 2
  gap: Unknown at 240,32
  gap: TextInput at 964,1234
test result: ok. 184 passed; 0 failed
```

Transcript: `transcripts/before/01-audit-before.txt`.

### Audit after (naming applied)

```
commands: 39, labelled: 39, reachable: 39, orphans: 0
unnamed interactive widgets reachable at 1280x800: 0
test result: ok. 184 passed; 0 failed
```

Command counts unchanged at 39 of 39. Gaps 2 to 0.

Transcript: `transcripts/after/02-audit-after.txt`.

### AccessKit names, read OUT OF THE TREE

A throwaway probe (not committed) drove the real `app::App` at 1280x800
through the same kittest harness and printed the two nodes' accessible names
from the accesskit tree, not from source:

```
PROBE role=Unknown   label="3D viewport: drag to orbit, scroll to zoom" value="" at 240,32
PROBE role=TextInput label="Part name"                                    value="" at 964,1234
```

- the viewport canvas exposes the accessible name
  `3D viewport: drag to orbit, scroll to zoom`;
- the part-name field exposes the accessible name `Part name`.

Transcript: `transcripts/treenames/03-tree-names.txt`.

### Falsification (the audit fails if a name is removed again)

For each widget, the name was removed in a scratch copy and the audit test was
re-run. Both fail exactly on the widget whose name was removed, proving the
suite still enforces the empty gap list:

- viewport name removed: `gap: Unknown at 240,32`, assertion
  `left: ["Unknown at 240,32"] / right: []`, test FAILED, rc 101
  (`transcripts/falsify/04-falsify.txt`);
- part-name field name removed: `gap: TextInput at 964,1234`, assertion
  `left: ["TextInput at 964,1234"] / right: []`, test FAILED, rc 101
  (`transcripts/falsify/04b-falsify-field.txt`).

Each scratch copy was reverted byte-for-byte; the committed tree keeps both
names (verified by `grep accessible_name` before the landing commit).

## Six-leg gate on the merged head

Runs after landing, in `transcripts/gate/`, quoted in `gate-summary.md`.
Legs: cargo fmt check, clippy -D warnings, `cargo test --workspace`,
licensing-check, precommit-gate, shot.sh.

## Self-check

- No layout change: the two edits only chain `accessible_name` on responses;
  neither widget is resized, moved or restyled, and no other widget is touched.
- No behaviour change: `accessible_name` only writes the accesskit label; the
  viewport sense, drag/orbit/pan/zoom handling and the field's edit path are
  byte-identical except for the chained name call.
- No test weakened: no tolerance added, no test skipped; the audit assertion
  is STRICTER now (empty gap list pins every named widget, including the two
  formerly gapped).
- Gap list and code agree: the audit's module comment, the `expected_gaps`
  assertion and the ruling gap list all read EMPTY; the tree readout shows the
  two widgets named; falsification proves the suite cannot be regreened by
  deleting a name.
- `target/` deleted before completion.
- No em dashes. DCO on every commit. Never main.
