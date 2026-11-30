# UI-H3 UI-TOOLBAR: customisation that persists, reset that matches the shipped default

Wave H. The main command toolbar, flat and single-row in the shell's existing
top strip, is user-customisable (add, remove, reorder), persists per user
through the SAME settings surface the rest of the shell uses, and has a Reset
whose result equals the freshly generated shipped default byte for byte. The
reset path is where these features usually rot (a copy-pasted default that
drifts from the real one), so this card makes both directions provable.

## What changed (owned files only)

- `crates/oep-app/src/panels/toolbar.rs` (new): the flat single-row toolbar
  (rendered as flow content inside the existing command-palette-host strip -
  no new region, no new AccessKit pane), the transient Customise overlay
  (add / remove / move / Reset to shipped default), and the single shipped
  default definition `DEFAULT_TOOLBAR`. Buttons route through the same
  registry-routing dispatch seam the command palette uses, so a toolbar
  button and the same command typed in the palette speak one language, and
  removing a toolbar button never unregisters the command.
- `crates/oep-app/src/settings.rs`: the toolbar-arrangement settings surface
  (`toolbar.conf` in the shell config dir, beside `layout.conf` / `vault.conf`
  / `recent.conf` - the one settings mechanism the shell already has; no
  second store is started).
- `crates/oep-app/src/panels/mod.rs`: register `pub mod toolbar`.
- `crates/oep-app/src/app.rs` (wiring only): host `toolbar::strip` in the
  palette-host region's horizontal and draw `toolbar::overlay` at top level
  (the same slot as the keymap overlay).
- `crates/oep-app/tests/toolbar.rs` (new): the acceptance suite.
- `workstreams/modeler/ui/proof/UI-H3/`: this proof (capture script,
  injector, screenshots, falsification).

## Acceptance 1 (measured): the arrangement survives a restart, quoted

A customised arrangement (written through the app's own settings surface) is
read back: a first launch shows it and leaves it untouched, and a SECOND
launch on the SAME config dir (the "restart") shows and persists the exact
same bytes:

    BEFORE launch        : commands=undo,redo,ca:sketch,view:frame,search
    AFTER  launch 1      : commands=undo,redo,ca:sketch,view:frame,search
    AFTER  launch 2 (restart) : commands=undo,redo,ca:sketch,view:frame,search
    sha256 (launch 1)    = 083ae7057e8d41c3165f0f1e7a838940e9d5e9569308ffe6e34b90c89d3e7e9b
    sha256 (restart)     = 083ae7057e8d41c3165f0f1e7a838940e9d5e9569308ffe6e34b90c89d3e7e9b

The suite test `arrangement_survives_restart_and_is_quoted` drives this
through `egui_kittest` on the real `App`: it customises (removes the first
default command via the real UI), quotes the persisted `toolbar.conf` before
and after `App::new` on the same config dir, asserts the two quotes are
byte-identical, and asserts the restarted app's report oracle `commands=`
equals the persisted bytes.

## Acceptance 2 (measured): reset restores the shipped default byte for byte

Customise to a known-non-default arrangement (remove the LAST default
command), click Reset to shipped default, then serialise BOTH the reset result
and the freshly generated default and diff them. They are byte-identical, and
the persisted file after reset equals the freshly generated default text too
(so a drifted copy cannot hide in the file). `is_default=1` on the report
oracle.

    reset  : commands=undo,redo,sk:solve,view:frame,search,save
    default: commands=undo,redo,sk:solve,view:frame,search,save
    persisted toolbar.conf after reset == freshly generated default  (byte for byte)

This is a byte diff of serialised text, never an eyeballed screenshot. The
single definition `DEFAULT_TOOLBAR` is used by both a fresh profile and Reset;
there is no second copy anywhere (grep for the six command names in the tree
finds exactly one arrangement list).

## Acceptance 3 (measured): removing a command leaves it reachable

Removing a command from the toolbar NEVER removes the command itself. The
removal note says so plainly, naming the surface it is still reachable from:

    removed 'undo' from the toolbar. The command is unchanged and is still
    reachable from the command palette (Ctrl+L) and any menu.

And the palette still finds it after removal - quoted from the command
registry the palette renders through (UI-A6: the palette renders ONLY through
`oep_shell::commands::search`, never a fork):

    entire palette index search("")  : lists 'undo'
    filtered palette search("undo")   : lists 'undo' (name, usage is non-empty)
    real Ctrl+K palette overlay      : a row naming 'undo' is present

The suite test `removing_a_command_leaves_it_reachable_from_the_palette`
removes the first default command through the real UI, then asserts the
registry still holds it, both registry searches list it, the removal note
names the command and the reachable surface, and the real Ctrl+K palette
overlay renders a row naming it.

## Acceptance 4 (measured): the interactive surface

At the shipped 1280x800 window the toolbar row renders in the top strip with
all default command buttons, Customise opens the overlay, adding a registered
command grows the arrangement with a note naming it, and Done closes the
overlay. Asserted interactively in `toolbar_renders_and_customise_adds_a_command`.

## Acceptance 5 (measured): screenshots at 1600x1000, captured twice, byte-identical

Two frames of the real `isolith` binary on a 1600x1000 Xvfb screen (app window
1280x800 at origin), each captured from TWO independent app launches and
verified byte-identical before the committed `.sha256` was written:

| Frame | Meaning | sha256 |
|---|---|---|
| `workstreams/modeler/ui/proof/UI-H3/customised.png` | customised arrangement - 'save' removed, five command buttons (undo, redo, sk:solve, view:frame, search) | `e9671d3536c54eb70300faf91021b6e90434fc6a85077e2d23e057aa998b18c8` |
| `workstreams/modeler/ui/proof/UI-H3/reset.png` | after Reset - six command buttons, 'save' ("Request an interchange") restored | `cae838df2b9b22e22b8e283fb6df331523e95dc9336d1cb1613a2fa035e1a354` |

The two frames DIFFER, and the difference is confined to the toolbar strip
(diff bounding box x 744-1006, y 0-19) - exactly the row that changed. The
capture script (`capture_ui_h3.sh`) drives the real binary through the XTEST
injector (`ui_h3_inject.c`) and refuses to write a `.sha256` if the two
captures differ (nondeterminism guard), the same discipline every wave
capture uses.

## Anti-drift: one default definition, falsified

`DEFAULT_TOOLBAR` is the ONLY arrangement list in the product. The settings
layer stores only what the user changed; an empty stored arrangement resolves
back to the shipped default WITHOUT writing it (a fresh profile never
persists the default as something else - asserted by
`default_is_one_definition_of_only_registered_commands`). The deliberate
falsification (in `falsification.md`) edits the default list in a scratch copy
to name an unregistered command; Reset then refuses and the reset/default
tests fail; reverted.

## Surface discipline (IP check)

This is a flat, single-row toolbar over the existing button panel - no tabs,
no grouped ribbon bands, no adaptive collapsing band. The customise controls
live in a transient overlay kept out of the row, exactly as the IP check
requires (Microsoft's ribbon UI patent family does not constrain this surface).

## Deliberate default-frame regolden

Adding the toolbar row changes the default launch frame, so the ui-a2 shot
golden legitimately drifted (9dc53d10 -> 40883ce4). Per the B9/B10/UI-H2
precedent, the superseded golden is preserved as
`workstreams/modeler/ui/proof/ui-a2/ui-a2-golden-before-ui-h3.png` (+.sha256)
and the new golden was captured twice byte-identical by `scripts/ui/shot.sh`.
