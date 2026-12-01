# UI-H5 UI-ONBOARDING: first-run guidance, empty states, bundled sample part

Wave H. The first five minutes of the product: a fresh profile now meets a
first-run guidance that names the three things that matter (a local vault, the
sample part, the command palette), every surface that can be empty at first run
says what it is for and offers the one action that fills it, and a sample part
is bundled with the binary and opens offline in one click.

## What changed (owned files only)

- `crates/oep-app/src/panels/onboarding.rs` (new): the first-run guidance
  overlay, `open_sample_part` (the one offline entry into the sample part),
  `dismiss`/`pre_escape` seams, and the on-call helper the empty states use.
- `crates/oep-app/src/settings.rs`: the persisted first-run completion
  (`OnboardingConfig` + `onboarding.conf`, key=value beside `vault.conf` /
  `toolbar.conf` / `prefs.conf` - the ONE existing settings mechanism).
- `crates/oep-app/src/panels/doc.rs`, `vault.rs`, `history.rs`, `assy_mates.rs`,
  `sheet.rs`, `tree.rs`: additive empty states (text + one action each), no
  restructure (see Acceptances 2-6).
- `crates/oep-app/src/app.rs` (wiring only): `onboarding::pre_escape` and
  `onboarding::show` at the same two slots the prefs/keymap overlays use.
- `crates/oep-app/src/panels/mod.rs`: `pub mod onboarding;`.
- `crates/oep-app/assets/sample-part.oepdoc` (new): OUR canonical oep-geo sample
  part, committed as source (never downloaded), pulled into the binary verbatim
  by `include_str!`.
- `crates/oep-app/tests/onboarding.rs` (new): the acceptance suite.
- `workstreams/modeler/ui/proof/UI-H5/`: this proof (capture script, XTEST
  injector, gate runner, screenshots and their sha256).
- `workstreams/modeler/ui/README.md`: the UI-H5 row.

`crates/oep-app/Cargo.toml` was NOT touched: the sample part needs no `include`
because it is `include_str!`'d from the committed asset at compile time.

## Acceptance 1 (measured): guidance once, sample part in one click offline, no repeat

Fresh profile (empty config dir, no `onboarding.conf`), the real app, quoted
from the onboarding report oracle:

    GUIDANCE once:
    shown=1
    done=0
    opened_vault=0
    opened_palette=0
    opened_sample=0
    note=

The guidance names the three things that matter (the AccessKit tree carries the
title and the full guidance text; the acceptance asserts all three phrases
verbatim: `open or create a local vault`, `open the sample part`, `find the
command palette`).

One click on the guidance's "Open the sample part" button (driven through the
real button) loads the bundled sample part offline, with no vault configured
and no service running:

    SAMPLEPART offline: vault_report=
    panel_open=false
    target=none
    address=
    connected=false
    holder=r1a
    items=0
    working_editable=0

The doc oracle names it (`file=sample part`, `bodies=1`, `features=1`), the
first run is complete and persisted byte-for-byte:

    persisted onboarding.conf:
    done=1

A restart on the SAME config dir shows no guidance (never repeats):

    SECONDLAUNCH no-guidance report:
    shown=0
    done=1

## Acceptance 2: the sample part is REALLY bundled and REALLY opens offline

The sample part lives in the BINARY: `crates/oep-app/assets/sample-part.oepdoc`
is a committed source asset (our geometry, part number ISO-SPART-001, one body,
one feature), pulled in at compile time by `include_str!` into
`SAMPLE_PART_EMBEDDED_JSON`, and opening it parses the embedded canonical JSON
through `oep_import::Document::from_json_pretty` (the SAME reader every
`.oepdoc` open uses) and hands it to the editor through
`doc::hand_document_to_viewport` - the single viewport entry a vault open and a
crash-recovery restore use. There is no file on disk to find, no network and no
vault. The acceptance proves the embedded bytes equal the committed asset and
form a validating canonical document (own test):

    SAMPLEBUNDLE path=.../crates/oep-app/assets/sample-part.oepdoc
                 parts=1 bodies=1 features=1 validate=0

The real-binary screenshot `sample-part.png` shows it open (model-tree header
and status-bar document field read `sample part`), captured with the network
down by construction (a fresh config dir, no vault configured, no oep-pdm
spawned - the same report the test asserts: `connected=false`, `items=0`).

DELIVERY, for the wave-H installer card: the sample part ships INSIDE the
`isolith` binary (compile-time `include_str!`), so an installer needs no extra
asset and the cable is `open the sample part` -> the embedded bytes load with
no network and no vault. If the installer ever wants the SAME document as a
loose file it can copy `crates/oep-app/assets/sample-part.oepdoc` from this
commit, but the shipped path needs nothing external.

## Acceptance 3: no document open (doc panel + model tree)

The doc panel's central empty state says what the surface is for and offers the
one action; the model tree keeps its honest "No model open" line and adds its
own action, quoted from the real app harness:

    No document open
    This is where your part appears. Open the sample part to see a ready-made
    part and a drawing sheet in one click.  [Open the sample part]
    Ctrl+O opens a STEP or .oepdoc from disk
    No model open
    The model tree lists your parts, bodies and features. Open the sample part
    to see a ready one.  [Open the sample part]

Clicking the action opens the bundled sample part offline (doc oracle
`file=sample part`). Honest boundary: this state is what a shipped install
REACHES when no demo STEP directory is present (`demos/` is a dev-manifest
asset, not embedded; this binary's dev checkout auto-opens the committed demo
`edpart.step` instead - see PROOF's "fresh profile" note in the screenshot
section). The acceptance drives the genuinely-empty session through the
panel's own `set_no_document` seam.

## Acceptance 4: no vault configured

    No vault configured
    A vault stores every revision of your parts, so nothing you save is ever
    lost. The first step is a one-click local vault on this machine.
    [Create a local vault]

The vault panel also shows the default local-vault path it will create
(`default:<config>/vault`), the Connect/Refresh row, and the empty items
list ("No items in this vault yet. Publish a document as the first revision of
an item by checking it in."). Screenshot `empty-vault.png`.

## Acceptance 5: no revision history

    No revision history yet
    Every check-in creates a revision you can open and restore later. The
    first revision comes from the Vault panel's check-in.  [Open the Vault
    panel]

Screenshot `empty-history.png`.

## Acceptance 6: no mates, and no drawing sheet

    No mates yet
    A mate constrains two parts to move together. Pick an A part and a B part
    above, then Add.
    No drawing sheet yet
    A drawing sheet is where your part's views, dimensions and notes are laid
    out. Add a sheet to start the drawing.  Action: Add sheet below  [Add
    sheet]

Both quoted from the real app harness (AccessKit tree). The sheet empty state
renders when a loaded document has a drawing record with no sheets (the same
`ui_f1_sheet_seed` idiom the sheet suite uses).

## Acceptance 7: dismiss at any point, never blocks, persists for the next launch

    DISMISS usable-after report:
    shown=0  done=1  opened_sample=1  note=opened the sample part (sample part)

After dismissal the shell stays fully usable (the vault affordance still
renders, Ctrl+K still opens the palette WHILE the guidance is shown - asserted
by `guidance_does_not_block_the_palette_while_shown` with `palette open=true` -
and a document still opens). The next launch on the same config dir shows no
guidance:

    DISMISS next-launch report:
    shown=0  done=1

Guidance is dismissed by the Skip button, by Escape, or by completing the first
run (opening the sample part); all three persist the same `onboarding.conf`.

## Render fixes found while producing the screenshots

Four real defects surfaced the moment the fresh-profile frame was actually
looked at or the whole suite was raced (the acceptance suite cannot see pixels;
the six-leg gate races measure / toolbar / viewport against the guidance still
shown on a fresh profile):

1. INVISIBLE BUTTONS: the guidance buttons originally inherited egui's default
   and painted UNDER the opaque guidance frame - both on `Order::Foreground`
   with unrelated layer ids - so a fresh profile showed a clickable but
   INVISIBLE action set until the pointer happened to hover one. The fix has
   two halves. (a) The eligible button areas stay at `Order::Foreground`, the
   SAME order as every other overlay (prefs, keymap, customise, measure), so
   egui's same-order hit resolution lets the surface under a button keep its
   click: verified by racing the whole suite with the guidance up - measure
   rows, the customise "Remove"/"Reset" buttons and the viewport camera all
   still respond (moving the buttons to `Order::Tooltip` made them STEAL those
   clicks and the gate went red on measure and toolbar). (b) The button
   VISUALS are drawn by the layer painter ON TOP of the opaque frame (fill,
   border, centred label, accent hover), because same-order areas always paint
   under the base layer's shapes; the egui Button widgets beneath keep the hit
   targets and the AccessKit labels the acceptance clicks.
2. PLACEMENT: at 1280x800 the button band sits in the UPPER viewport band (x
   330..630 / y 166..298, from the AccessKit rects), clear of the model-tree
   column, below the top strip (gpu slider), ABOVE the viewport camera centre
   (602,395 - where zoom/pan park the pointer), above the measure rows (y 520+)
   and the nav cube (y 557+), and left of the constraints sketch-entry click
   (662,408). Bottom-centre placement was what the model originally used and it
   put the buttons directly over the measure entity rows.
3. THEME: the guidance resolved its palette from `ctx.theme()`, which returns
   egui's `Options.theme` preference (process default = dark on this stack)
   instead of the LIGHT visuals `theme::install` applies through `set_visuals`.
   The panel switched to `ctx.global_style().visuals.dark_mode` (the same
   derivation `theme::mode_of(ui)` uses everywhere else), so a fresh profile
   renders the guidance in the light theme it belongs to.
4. GEOMETRY: `top` is fixed so the full panel (title, text, four rows, pad)
   fits inside the 1280x800 window instead of overflowing the bottom edge.

Each fix is a small local change in owned files (`onboarding.rs` only for 1-4;
the injector gained an `esc` action for the capture).

## Screenshots (1600x1000, each captured TWICE byte-identical)

Ran through `capture_ui_h5.sh` (`target/debug/isolith` under Xvfb at 1600x1000,
XTEST injector, a FRESH config dir per frame; the two launches of a pair share
one deterministic config-dir path because the vault panel displays the resolved
`default:<config>/vault` path verbatim). Non-identical -> capture aborts:

- `guidance.png`        sha256 `c81551bd7645f4f13125fc32f4469088c08d344649ec89cc8cda965d87f366f2` -
  the first-run guidance in the upper viewport band over the auto-opened demo;
  the four action rows are rendered.
- `sample-part.png`     sha256 `811466394b931227b5a66235187b36fd2fab1fd4da011d20a9e19db5a10d5da4` -
  after ONE click on "Open the sample part": model-tree header and status bar
  read `sample part`, guidance gone, no vault and no service (fresh config).
- `empty-vault.png`     sha256 `d3a585679c313c41fef59514b7f898cb64caf7b027e2f571c766c6241ab1bec9` -
  fresh launch, Esc dismisses the guidance, the top-right Vault toggle opens
  the panel: "No vault configured" + "Create a local vault".
- `empty-history.png`   sha256 `9ae9f9647993ed6dbeb1332f469c7a1869c4da7aa7efa45e078d2ceb933134e5` -
  fresh launch, Esc dismisses the guidance, the top-right History toggle opens
  the panel: "No revision history yet" + "Open the Vault panel".

`sample-part.png` and `empty-history.png` are byte-identical across independent
capture RUNS as well as across the pair (their frames carry no config-derived
text), and the guidance/sample frames share their hash across the whole
render-defect investigation: `sample-part.png` never changed.

Click coordinates are the AccessKit bounding-box centres of the real app at
1280x800 (sample button (480,180); Vault toggle (1242,16); History toggle
(1242,40)), verified in the guide frame's own pixel scan for the button band
(four 300px-wide rows at y 166..298).

## Six-leg gate

See `gate-summary.md`; transcripts under `transcripts/gate/` (feature head) and
`transcripts/gate-merged/` (merged wave head). Every leg quoted, run on
`target/debug`.

## Self-check

- The sample part is REALLY bundled: `include_str!` into the binary, and the
  acceptance asserts the embedded bytes equal the committed source asset. No
  path that only works on this machine.
- Guidance never reappears: `onboarding.conf` persists `done=1`; the restart
  leg shows `shown=0`.
- Fresh profile still opens light-themed: pixel scan of `guidance.png` shows the
  white guidance panel, white model-tree column and light status bar on a fresh
  profile (the CAD viewport is dark by design); the theme fix in this card makes
  the guidance render in the same light mode as the shell.
- `target/` deleted before completion.
