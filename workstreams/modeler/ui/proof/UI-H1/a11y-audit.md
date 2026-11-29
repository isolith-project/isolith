# UI-H1 UI-A11Y-AUDIT: command reachability, AccessKit names, focus order

Wave H. The accessibility floor for a product sold on "features first and
usability first": a CAD editor that a keyboard-only or screen-reader user
cannot drive is not shippable to a defense or government buyer, and the same
audit is what keeps the palette, the menus and the toolbar trustworthy for
everyone else.

Enforcement: `crates/oep-app/tests/a11y_audit.rs` (new, this card). Ledger:
this document. The test drives the REAL `app::App` at 1280x800 through
`egui_kittest` 0.37 (the AccessKit-based harness: it queries the same tree a
screen reader reads) and reads the command registry directly from
`oep_shell`, never a copied list.

## Measured counts (from the audit test run)

```
commands: 39, labelled: 39, reachable: 39, orphans: 0
unnamed interactive widgets reachable at 1280x800: 2
  gap: Unknown at 240,32
  gap: TextInput at 964,1234
```

Quoted directly from `--test a11y_audit` output (transcript in
`transcripts/01-audit.txt`). The audit document and the test must agree; the
test fails if they drift.

## 1. Command registry: every command labelled and reachable

The registry is `oep_shell::commands::COMMANDS` (39 commands), the single
source of truth the CLI, the palette and the input table all route through.
The audit asserts, per command:

- a human label: non-empty canonical `name` and non-empty `summary`;
- reachable by at least one of a keyboard binding, a menu path or a palette
  entry.

Menu: the shipped shell draws no menu bar (no `menu.rs` surface exists),
so no menu limb is credited; reachability is proven via keyboard binding or
palette path. Palette: the palette renders the whole registry on an empty
filter (`search("")` returns the index), so every command with a usage line
has a palette path; one without one would render the explicit
GAP_NOTE marker instead of being silently hidden.

Result: **39 / 39 labelled, 39 / 39 reachable, 0 orphans.** No command had
to be wired or deleted; every one already carries a label and a palette path.

| Command | Label (summary) | Keyboard binding | Menu | Palette path |
| --- | --- | --- | --- | --- |
| load:cgr | Load a CGR file (classic .cgr or modern V5_CFV2) into the workbench | Open Model | none | load:cgr:PATH |
| load:3dxml | Load a 3DXML file (ZIP or standalone XML) into the workbench | Open Model | none | load:3dxml:PATH |
| load:step | Load an ISO 10303-21 STEP file into the workbench | Open Model | none | load:step:PATH |
| save | Request an interchange save lane (honest pending where no writer exists yet) | Save Copy | none | save:cgr\|3dxml\|step |
| open-pdm | Open a revision from the PDM vault and make it the current document | - | none | open-pdm:ITEM_ID:REVISION |
| assem:open | Open the committed 3-part assembly fixture into the interactive surface | Mates | none | assem:open |
| assem:instances | List the assembly instances and their current placements | Mates | none | assem:instances |
| assem:mates | List the current mate set (indexed) | Mates | none | assem:mates |
| assem:mate-add | Create a mate and re-solve live; instances follow or a typed error reports | Mates | none | assem:mate-add:KIND:ARGS... |
| assem:mate-edit | Replace a mate by index and re-solve live | Mates | none | assem:mate-edit:INDEX:KIND:ARGS... |
| assem:mate-del | Delete a mate by index and re-solve live | Mates | none | assem:mate-del:INDEX |
| assem:solve | Solve the current mate set and write placements back | Mates | none | assem:solve |
| assem:render | Render the current assembly pose to a PPM image (the viewport) | Mates | none | assem:render:PATH |
| assem:animate | Play mechanism motion (crank-slider) and record a deterministic trace | Mates | none | assem:animate:FRAMES:OUT_DIR |
| save-pdm | Publish the current document as a new PDM vault revision | - | none | save-pdm:ITEM_ID:REVISION[:SUMMARY] |
| editor:open | Open a fresh interactive editor session (blank sketch document) | New Session | none | editor:open |
| sk:point | Add a point at (X, Y) in the sketch plane; returns its id (p0, p1, ...) | Solve Sketch | none | sk:point:X:Y |
| sk:line | Add a line segment between two existing points; returns its id (l0, l1, ...) | Solve Sketch | none | sk:line:START:END |
| sk:constrain | Add a sketch constraint (fixed, horizontal, vertical, coincident, length, distance) | Solve Sketch | none | sk:constrain:KIND:ARGS... |
| sk:solve | Solve the sketch against the variable set and write solved coordinates back | Solve Sketch | none | sk:solve |
| sk:render | Render the current viewport to PPM or PNG; WIDTH:HEIGHT selects a real resolution, present adds grid/axes/label overlays | Solve Sketch | none | sk:render:PATH[:WIDTH:HEIGHT][:present] |
| sk:props | Print the sketch summary (points, lines, constraints, solved dof) | Solve Sketch | none | sk:props |
| vars:list | List the variable-set entries (sorted by name) | Variables | none | vars:list |
| vars:set | Set (or add) a variable; a solid feature recomputes live | Variables | none | vars:set:NAME:VALUE |
| feat:extrude | Create an extrude from the solved sketch profile by DEPTH (number or variable name) | Feature | none | feat:extrude:DEPTH |
| feat:revolve | Create a revolve from the solved sketch profile by ANGLE radians about Z | Feature | none | feat:revolve:ANGLE |
| feat:recompute | Re-solve the sketch and re-derive the solid feature from the current model | Feature | none | feat:recompute |
| view:frame | Frame the camera to the model bounds | Frame Model, Orbit / Pick, Pan | none | view:frame |
| view:orbit | Orbit the camera by YAW / PITCH (radians) | Frame Model, Orbit / Pick, Pan | none | view:orbit:YAW:PITCH |
| view:zoom | Zoom the camera by a multiplicative FACTOR (< 1 moves closer) | Frame Model, Orbit / Pick, Pan | none | view:zoom:FACTOR |
| view:pan | Pan the camera target by DX / DY world units | Frame Model, Orbit / Pick, Pan | none | view:pan:DX:DY |
| view:pick | Pick the scene primitive under screen pixel (X, Y) and select it | Frame Model, Orbit / Pick, Pan | none | view:pick:X:Y |
| export:step | Export the derived solid as an AP214 STEP file | Export | none | export:step:PATH |
| props | Print current model measures (volume, bbox, features, sketch stats, variables) | Properties | none | props |
| undo | Undo the last edit (restores the prior canonical document state) | Undo | none | undo |
| redo | Redo the last undone edit | Redo | none | redo |
| journal | Print the ordered operation journal | Journal | none | journal |
| search | Search the command index for a behaviour (type-ahead command search) | Find Command | none | search:QUERY |
| help | Print this command index, or the full help for one command | Help | none | help [COMMAND] |

## 2. Reverse direction: no dangling references

- Every keyboard binding in `crates/oep-app/src/input.rs` speaks a token
  `oep_shell::commands::validate_token` accepts (`unknown_tokens()` empty,
  asserted token-by-token). A binding cannot name a command that does not
  exist.
- The palette renders only through `oep_shell::commands::search`, so its rows
  are always registry members; the audit re-asserts that an empty-filter
  index equals the whole registry and every listed command resolves by name
  and token.
- No menu surface exists, so there is no menu entry that could dangle.

## 3. Focus order at 1280x800

The audit walks the real Tab order through the real app and asserts:

1. **A reachable order visits every interactive panel**: the walk reaches
   focusable widgets inside the model tree, viewport, properties, assembly
   tree and drafting regions (each attributed by ancestor-region, not label).
   The status bar and command palette host are pure read-out strips with no
   interactive widgets, so they carry no Tab stop by design.
2. **It never traps**: after a bounded number of Tab presses the walk wraps
   and revisits the first focused widget, and every single step leaves a
   focused node (no step drops focus to nothing).
3. **Overlays return to the surface that opened them**: opening the command
   palette (Ctrl+K) moves focus into the palette's filter field; closing it
   by Escape or by routing a command with Enter restores focus to the shell
   surface that opened it. This is implemented in `palette.rs` (owned by this
   card): the palette records which shell widget had focus on open
   (`opened_from`) and requests focus back on both close paths. The audit
   makes this an assertion, so a future overlay that does not restore focus
   fails the suite.

The palette's filter field is also named (`accessible_name("filter
commands")`) so a screen reader can address it, and the palette rows carry
label plus shortcut-or-path text already (UI-A6), so nothing in the palette
is silently hidden.

Result: focus order assertions green (transcript `transcripts/01-audit.txt`).

### Overlay focus-return gaps

Focus-return was FIXED for the palette (this card owns `palette.rs`). The
other overlays the card names return focus from the surfaces that open them on
their own cards, not here:

| Overlay | Measured behaviour | Who owns the fix |
| --- | --- | --- |
| Model-tree delete confirmation (Confirm / Cancel inline in the tree panel, `crates/oep-app/src/panels/tree.rs`) | Closing it (Cancel/Confirm) leaves no node focused rather than restoring the row that opened it | `tree.rs` is owned by the model-tree card wave, not this card. Give the confirm row an explicit focus-return (or accept that egui drops focus to the next focusable, then re-assert). |
| Autosave recovery offer and dirty-close guard (`egui::Modal` in `crates/oep-app/src/autosave.rs`) | Modal close path is owned by the UI-G3 autosave card | `autosave.rs` already has its own acceptance suite; focus-return belongs to that card. |

These are recorded as gaps, not silently exempted: the audit's palette
assertion keeps the class of "overlay does not restore focus" under test, and
the panel files above are outside this card's owned-file grant.

## 4. AccessKit names in the shipped layout

Every interactive widget reachable at 1280x800 must have a name a screen
reader can read. Measured: **all interactive widgets are named except the two
documented gaps below.** The audit test pins this: the set of reachable-and-
unnamed interactive widgets must equal the gap list EXACTLY. A new unnamed
widget (from any future wave) fails the suite, and a listed gap that gets
named also fails (forcing this document to be updated together with the fix,
so the ledger never claims victory silently).

### Gaps NOT fixed (with reasons)

| Widget | Why not fixed | Who owns the fix |
| --- | --- | --- |
| The interactive 3D viewport canvas (Role::Unknown, whole viewport region) | Naming it means editing `crates/oep-app/src/panels/viewport.rs`, which is owned by the viewport-card wave, not this card. The widget is reachable (Tab lands on it) but exposes no accessible name. | viewport-card (or a follow-up a11y pass): give the `allocate_rect(Sense::click_and_drag())` response an accessible name. |
| The drafting title-block "part name" text field (`TextInput` at the bottom of the drafting panel) | Naming it means editing `crates/oep-app/src/panels/annotate.rs`, which is owned by the drafting-card wave, not this card. The field is reachable (Tab lands on it) but its only label today is a placeholder (`hint_text`), which is not an accessible name in this egui version. | drafting-card: give the `TextEdit` response an accessible name (or label it with the adjacent "Part name:" text). |

Both are real findings the audit proves reachable-but-unnamed; the fix is
owned by the panels' own cards. They are deliberately held in the test's
documented gap list (module comment in `a11y_audit.rs`) so neither can be
silently added-to or resolved-without-ledger.

## Self-check

- No existing test weakened: this card only ADDS `tests/a11y_audit.rs` and
  edits `panels/palette.rs` (owned: name the filter field, restore focus on
  both close paths). The palette suite stays green; `input_router.rs`
  untouched; no gate tolerance added.
- The count printed is the real registry count (39), never fabricated.
- The two gaps above are real reachability findings in panel files outside
  this card's ownership, listed with reasons as the card requires, and appear
  verbatim in the test's gap list.
- `target/` deleted before completion.
- No em dashes; English only; DCO on every commit.
