# UI-H2 UI-KEYMAP: context-true `?` overlay and footer hints from the registry

Wave H. Progressive disclosure of the keyboard model: the `?` overlay and the
status-bar footer hints are GENERATED from the one input table
(`crates/oep-app/src/input.rs`) plus the command registry
(`crates/oep-shell/src/commands.rs`), filtered to the context the user is in.
There is no hand-maintained key list anywhere in the tree; the anti-drift
property is asserted both directions for every context.

## What changed (owned files only)

- `crates/oep-app/src/panels/keymap.rs` (new): `Context {Viewport, Sketch,
  Drafting}`; `surface_of` token classification; `key_rows(context)` - the
  single derivation the overlay renderer, the footer line and the test all
  share; `footer_hints(context)` from the registry's `HINT_PRIORITY` table
  (three to five keys); `current_context(ctx)` from real app state (sketch
  plane via the stored sketch state, drawing-sheet via the shell layout
  pointer region); `?` toggle (text `?` or Shift+Slash), Escape close with
  focus restore to the opener, a pre-shell Escape seam so the overlay's Esc
  wins over the viewport's sketch-exit Esc in every context, the palette-host
  "Keys (?)" affordance, and the context legend.
- `crates/oep-shell/src/commands.rs`: additive `HINT_PRIORITY` table
  (canonical command names + stable u8 priority), no `CommandSpec` edits:
  `("search",1), ("undo",2), ("sk:solve",3), ("view:frame",4), ("save",5),
  ("editor:open",6)`. `sk:solve` is sketch-only so the footer visibly changes
  between contexts.
- `crates/oep-app/src/panels/mod.rs`: register `pub mod keymap`.
- `crates/oep-app/src/app.rs` (wiring only): `pre_escape` before the central
  panel, `poll` after it, the overlay drawn last, the footer hint label in the
  status bar, the "Keys (?)" control in the palette host strip.
- `crates/oep-app/tests/keymap.rs` (new): the anti-drift suite.

## The two quoted contexts: overlay contents and footer hints

Derived from the live registry by `key_rows` / `footer_hints`; the proof
checksum is the byte-identical 1600x1000 capture of each (below). The two
lists DIFFER, and every entry in both is a real active binding (each token
resolves through `oep_shell::commands::find_by_token` and passes the context
gate; the semantic test asserts both directions for every context).

### Plain viewport (context: viewport)

Footer hint line (5 keys):

    ? keys: Ctrl+L Find Command  |  Ctrl+Z Undo  |  Ctrl+F Frame Model  |  Ctrl+Shift+S Save Copy  |  Ctrl+N New Session

Overlay groups:

    Edit     Ctrl+Shift+Z Redo | Ctrl+Z Undo | Ctrl+Y Redo | X1 Undo | X2 Redo
    View     Ctrl+F Frame Model | Left Orbit / Pick | Middle Pan | Ctrl+Shift+Left Pan
    Assembly Ctrl+M Mates
    File     Ctrl+E Export | Ctrl+Shift+S Save Copy | Ctrl+Shift+O Open Model
    Inspect  Ctrl+P Properties | Ctrl+G Journal | Ctrl+V Variables
    Session  Ctrl+N New Session
    Help     Ctrl+/ Help | F1 Help | Ctrl+L Find Command
    (no Sketch group - Solve Sketch / Feature are inert without a plane)

### Sketch tool active (context: sketch)

Footer hint line (5 keys) - changed: `sk:solve` (priority 3) replaces
`editor:open`, proving the footer tracks the context:

    ? keys: Ctrl+L Find Command  |  Ctrl+Z Undo  |  Ctrl+Enter Solve Sketch  |  Ctrl+F Frame Model  |  Ctrl+Shift+S Save Copy

Overlay groups: identical groups to the viewport PLUS the Sketch group:

    Sketch   Ctrl+Enter Solve Sketch | Ctrl+D Feature

Every added row is a real active binding only live while a sketch plane is
active (test `viewport_and_sketch_contexts_differ_and_each_entry_is_real`).

## Screenshots 1600x1000, captured twice, byte-identical

Each frame below was captured from the real `isolith` binary on a 1600x1000x24
Xvfb screen (app window 1280x800 at origin, no WM), driven by the XTEST
injector (`ui_h2_inject.c`), twice, and the two captures hashed equal before
the committed .sha256 was written.

| Frame | sha256 |
|---|---|
| `workstreams/modeler/ui/proof/UI-H2/viewport.png` | `c3bbfbeee35364259333d4132392edd45f96efdfdaa70827b30ffbce975a01b7` |
| `workstreams/modeler/ui/proof/UI-H2/sketch.png` | `30c1d541a63d90cdc2133eb0d7472b629ea5175de62e441bdf4d3e12dc244b3d` |

Both captures verified non-identical to each other (the Sketch group differs),
and each verified byte-identical across the two independent app launches by
the capture script's nondeterminism guard.

## Screenshot at 1280x800 readability

`question_opens_and_escape_closes_with_focus_return` drives the real app at
1280x800, opens the overlay, and asserts the overlay's AccessKit bounding box
stays inside the window (readable without scrolling for the common contexts).

## Anti-drift test (crates/oep-app/tests/keymap.rs)

For every `Context::ALL`: soundness (every key the overlay lists maps to a
command that is active in that context and its token resolves in the
registry) and completeness (every active command with a key appears - the
expected set is recomputed from `input::KEY_BINDINGS` + the context gate, so
the test cannot drift from the product). Footer hints asserted three to five,
all active, changing per context. `HINT_PRIORITY` every-name-resolves through
`find`. Interactive: `?` opens (Shift+Slash at the real 1280x800 app),
Escape closes with focus return, `?` again closes, palette-host "Keys (?)"
opens.

## Deliberate falsification

`falsification.md` in this directory: one binding retokenized in a scratch
copy (`undo` -> `undoxy`), two anti-drift tests fail, reverted. Proves the
guard enforces the property.

## Default-frame regolden (proof/ui-a2)

The footer hint line and the "Keys (?)" affordance change the default launch
frame, so `scripts/ui/shot.sh`'s committed golden legitimately drifted. The
golden was deliberately refreshed on the committed head (B10/B9 precedent):
the superseded frame is preserved as
`workstreams/modeler/ui/proof/ui-a2/ui-a2-golden-before-ui-h2.png` (+.sha256),
and the new golden was captured by shot.sh with the new hash
`9dc53d1041ad765ee87c6c557b7c74b1c852fe69658a1d0d5035c088ab623aa8`
(byte-identical across two captures).
