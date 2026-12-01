# Wave ui-h status record

Wave H of the editor parity program: interactive-editor last mile plus
desktop distribution. Branch `wave/ui-h` carries eleven cards on top of
`main` (the `wave-ui-g` checkpoint `a5bcf4a`), closed by this card UI-H8.

Written at wave close by the UI-H8 integrate card; replaces the stale
UI-H6A-era stub (whose card table omitted UI-H0A, UI-H1, UI-H1B and UI-H2,
and whose wave-head line named `f3e065f`). Every number here was produced
in this close run and quoted from its transcript.

## Head sha

- Wave head before close: `github/wave/ui-h == fbad8c9` (UI-H7 landing
  record on the merged H6A/H7 tree). The wave split from `main` at
  `a5bcf4a` (the wave-ui-g checkpoint); `main` is NOT an ancestor of the
  wave head because `main` carries the wave-G record commits (42bc261 and
  4a19c04) that never rode the wave.
- Checkpoint merged head (the tree the gate ran on and the PR brings to
  main): `b26ab55a`, parents `42bc261` (`github/main`) + the wave head with
  this close card's audit and gate commits. Merge-base `a5bcf4a`.

## Cards

Every wave-H card branch IS an ancestor of the wave head (audit
`proof/UI-H8/transcripts/step0/01-ancestors.txt`, 11/11, each `merge-base
--is-ancestor` exit 0, each no-ff merge's second parent verified equal to the
recorded feature tip). No H card evidence is stranded on a branch.

| Card | Title | What it delivered |
|---|---|---|
| UI-H0A | UI-GATE-FIX-KITTEST-TEARDOWN | Made the workspace test leg deterministic: one wgpu context per kittest app suite (`tests/common/mod.rs`), killing the egui_kittest exit-time SIGSEGV teardown flake (12 consecutive clean `cargo test --workspace` runs, 0 SIGSEGV). |
| UI-H0B | UI-VIEWPORT-SYNC-RECOVERY | Closed UI-G3's named limit: the recovered document now reaches the viewport through one hand-off function (`doc::hand_document_to_viewport`), accepted in both open-from-vault and crash-recovery paths, with a real-binary kill-9 HASHEQ proof. |
| UI-H1 | UI-A11Y-AUDIT | Accessibility floor: drives the real app through egui_kittest and asserts every interactive widget in the shipped layout is named and reachable; pinned gaps 2, commands 39/39. |
| UI-H1B | UI-A11Y-NAMES | Named the two reachable-but-unnamed widgets UI-H1 pinned (viewport canvas, drafting part-name field) via egui 0.37 `accessible_name`, and moved the audit gap list to empty so the fix and the ledger travel together. |
| UI-H2 | UI-KEYMAP | Context-true `?` keyboard overlay plus status-bar footer hints, both GENERATED from the one input table and the command registry (no hand-maintained key list); anti-drift asserted both directions for every context. |
| UI-H3 | UI-TOOLBAR | Flat single-row main command toolbar with per-user customisation persisted through settings and a Reset that restores the shipped default exactly. |
| UI-H4 | UI-PREFS | Preferences surface: theme (light by default), units, autosave cadence, and the decision #20 update-check toggle with the one-off disable offer; persisted through the one settings mechanism. Deliberate launch-frame regolden (see Golden moves). |
| UI-H5 | UI-ONBOARDING | First-run guidance naming the three things that matter, five honest empty states, and the bundled sample part shipped IN the binary (ISO-SPART-001) opened offline in one click. |
| UI-H5B | UI-TREE-BINDING | Model tree now binds to the live open document every frame (byte-exact hash gate, re-read on any document change) and drops the wave-C placeholder note from the shipped UI. Deliberate launch-frame regolden (see Golden moves). |
| UI-H6A | UI-INSTALLERS-BUILD | Installable artifacts built and PROVEN on the real host (see Installers). |
| UI-H7 | UI-PARITY-CLOSEOUT | Whole-ledger scope-register audit (23 rows), one justified upgrade, generated ROADMAP, honest public editor page (see Scope register). |
| UI-H8 | UI-WAVE-H-INTEGRATE (this card) | Ancestry audit, full seven-leg gate on the checkpoint merged head, checkpoint PR into main, annotated tag `wave-ui-h`, Gitea mirror sync, and this wave record. |

## The gate on the checkpoint merged head (`b26ab55a`)

Transcripts in `proof/UI-H8/transcripts/gate/`, quoted last line each:

| Leg | Result | Transcript |
|---|---|---|
| `cargo fmt --all -- --check` | PASS (0) | `01-fmt.txt` |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS (0) | `02-clippy.txt` |
| `cargo test --workspace` | PASS (0) - 244 suites / 9883 passed / 0 failed / 2 ignored | `03-test-workspace.txt` |
| `python3 scripts/licensing-check.py` | PASS (0) - 6/6; 34 crates, 535 deps | `04-licensing.txt` |
| `bash scripts/gate/precommit-gate.sh` | PASS (0) | `05-precommit.txt` |
| em-dash guard on owned src+test files | PASS (0) - 0 in owned files, 0 added by the wave | `06-emdash.txt` |
| `bash scripts/ui/shot.sh` | PASS (0) - golden `0700f5ceaefdd380494df53360330f326d8b85c2fd722c010bad260b2ca913c4` byte-identical, NO drift | `07-shot.txt` |

The shot leg is the strong one for a close: the committed golden on the wave
head is `0700f5ce...` (set by UI-H5B), nothing between H5B and close was
meant to move the launch frame, and shot.sh reports byte-identical to it. No
regolden in this close; the golden is unmodified. The workspace leg is green
on the first clean attempt, exactly as UI-H0A intended: no retry wrapper, no
teardown crash.

The em-dash guard is scoped per the wave-close precedent (H7/G4): the 26
wave-H-owned src+test files all report 0 em-dashes, and the whole-wave
added-lines scan (`git diff a5bcf4a..wave/ui-h -- crates/`) reports 0 em
dashes and 0 curly quotes added by the wave. Two U+2014 characters exist in
`tests/viewport.rs` (UI-A5) and `tests/sketch_enter.rs` (UI-B3): both
introduced by earlier waves, present at the wave split, in files no H card
owns (H0A only added the one-line `common::ctx()` registration). Recorded
here as pre-existing debt, the same class H7 recorded for the 12 README
em-dashes; not introduced by this wave.

## Golden moves (two deliberate, both measured)

The launch frame is the `shot.sh` oracle. Two wave-H cards moved it on
purpose; both superseded frames are preserved in-repo with sidecars and both
old hashes verified against the committed bytes before the refresh:

1. UI-H4 moved the launch frame (Preferences button joined the palette-host
   strip): 498 pixels of 1,024,000 (0.049 percent), bounding box `1017,0`
   to `1103,19`. Superseded frame preserved as
   `proof/ui-a2/ui-a2-golden-before-ui-h4.png` (+ `.sha256`
   `40883ce4...`), new golden `08a6c297...`.
2. UI-H5B moved it (the wave-C placeholder note came off the first-run
   screen and the UI-H5 guidance/empty states joined the frame): 124,608
   pixels (12.17 percent), bounding box x `1..875`, y `88..311`. Superseded
   frame preserved as `proof/UI-H5B/superseded/ui-a2-golden-before-ui-h5b.png`
   (+ `.sha256` `08a6c297...`), refreshed to the current golden `0700f5ce...`,
   which this close verified byte-identical.

The 498-pixel and 124,608-pixel diffs were re-measured in this close run
from the two committed PNG pairs (Python pixel diff over the 1280x800 frame),
matching the recorded values exactly.

## Scope register (H7's audit, re-confirmed at close)

UI-H7 audited the whole register on the merged head and this close re-ran
the drift guard:

- 23 rows = 14 capability + 9 practitioner.
- 10 test-evidenced rows re-run and green (drawing_export 197/0,
  assy_diagnostics 197/0, assy_explode 196/0, constraints 241/0,
  snap_inference 257/0, sketch_draw 243/0, sketch_enter 240/0, toolbar
  197/0, practitioner_input_contract 4/0, and the register's own cited
  suites).
- Upgraded 1: `input-toolbar-customisation` planned -> building (evidenced
  by the merged head's green `crates/oep-app/tests/toolbar.rs`; the row now
  states the toolbar-arrangement slice is proven, tabs / move-to-workspace
  stay planned).
- Downgraded 0.
- Drift guard (this close): `exit=0 rows=14 practitioner=9 pass=23 fail=0`,
  `failures: []`.

`docs/ROADMAP.md` regenerated byte-identically from the register in this
close (the committed file already equals `generate-roadmap.py` output, so no
change; the gate revealed no drift).

## Command-surface scope judgement (recorded during the wave)

The command registry holds 39 commands (`crates/oep-shell/src/commands.rs`,
counted in this close: 39 named `CommandSpec` rows). The command palette,
the keymap overlay and the footer hints all speak for those 39 commands and
for nothing else. Sketch tools, drawing tools and vault actions are
panel-local actions, not registry commands; the keymap overlay is a
command-surface guide, intentionally NOT a complete keyboard manual for
every panel action.

## Installers (as they really are)

From `proof/UI-H6a/` (authoritative hashes; the installers themselves are
gitignored build outputs in `dist/`):

- `isolith-0.1.0-aarch64.AppImage` - 12,644,736 bytes, sha256
  `e52da3c5ef894bb6c7a45e7f3b47505b6407a83e43e9a2e4c95acea4059b3e93`. Built
  and RUN on this host (U1, aarch64 Grace, FUSE-less): `--version` prints
  `Isolith 0.1.0`, the window opens under the Xvfb harness, and a full smoke
  under `strace -e trace=network` shows zero AF_INET/AF_INET6 connects (only
  AF_UNIX X11/DBus local sockets). Embedded `usr/bin/isolith` is
  byte-identical to the release binary (cmp).
- `isolith-0.1.0-x86_64.msi` - 19,267,584 bytes, sha256
  `4aa7c7c3418af268d880a38cfb516e84ac8f3589cf25449e968a580ae51fdb23`. Built
  for real on the Garage VM (192.168.0.43) over SSH with WiX 3.14.1
  candle+light from the committed `packaging/windows/isolith.wxs`; box
  Get-FileHash == local hash; embedded cab holds the 61 MB exe + LICENSE, no
  ICE suppressions.
- NO x86_64 AppImage: there is no x86_64 Linux builder on this host or in
  this program; the aarch64 AppImage is the only AppImage.
- NO clean-machine install has been performed. Installing the MSI (and
  opening the sample part) on a real Windows machine is the separate human
  gate card UI-H8B, and it is Don's, not this card's claim.

## What this wave does not do (plainly)

- No clean-machine install acceptance: UI-H8B, human at a keyboard.
- No x86_64 AppImage (no x86_64 Linux builder here).
- No collaboration/subscription/presence features: this wave is the
  interactive-editor and distribution lane; the collaborative vault model is
  unchanged from wave G (oep-pdm client, shared-folder refusal intact).
- No general offline write queue beyond wave G's autosave recovery.
- No change to the wave-C variables / kernel-features hosting gaps.
- No product code, tests or golden were changed by this close card; it lands
  a checkpoint plus this record and its proof.

## Pre-existing debt recorded (outside this card's owned files)

`docs/status/waves/wave-ui-e.md` still carries unfilled landing template
tokens in its Landing bullet (PR #<PR>, `<MAIN>`, `<TAG>`, `<CHECKPOINT>`)
on main. That is wave-E's close record, not a file this card owns; it was
already stale when wave H started and no wave since (F, G, H) filled it.
Named here per the close rules; the orchestrator may cut a small docs card
to fill wave-ui-e's landing values the way PR #50 filled wave-ui-h's.

## Landing

- Checkpoint no-ff merge into main via PR #49, merged as `208931d`
  (`github/main`); annotated tag `wave-ui-h` (`f7ebb33`) -> checkpoint
  `119caf3b` (verified: `git rev-parse wave-ui-h^{}` == 119caf3b and
  `git tag -l --format='%(objecttype)' wave-ui-h` == tag, not commit);
  Gitea mirror synced to `208931d` with the tag (main + tag both read back
  equal to github). Landing transcripts in
  `proof/UI-H8/transcripts/landing/`.
- Stage 5 landing-values fill: PR #50 (docs-only, no gate rerun) merged as
  `3633bfb` (`github/main`) filling the landing tokens above with the
  verified shas. After that merge the Gitea mirror was exactly one commit
  behind (`208931d`), the gap this close's convention predicts; the mirror
  was re-synced and verified equal (gitea main == github main, gitea tag
  `f7ebb33` == github tag). The re-sync and both read-backs are quoted in
  `proof/UI-H8/transcripts/landing/02-stage5-resync.txt`. The landing
  VALUES are the stable facts of this wave and never change: PR #49, main
  `208931d`, tag `f7ebb33` -> checkpoint `119caf3b`.

## Files owned by the close card

- `docs/status/waves/wave-ui-h.md` (this record)
- `workstreams/modeler/ui/README.md` (the UI-H8 join row)
- `workstreams/modeler/ui/proof/UI-H8/`
- `docs/scope-register.{md,json}` and `docs/ROADMAP.md` UNCHANGED (the gate
  revealed no drift; register 23/23, ROADMAP regen byte-identical)

`target/` deleted before completion.
