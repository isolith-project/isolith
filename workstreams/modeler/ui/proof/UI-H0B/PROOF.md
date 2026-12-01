# UI-H0B VIEWPORT-SYNC-RECOVERY: the recovered document reaches the screen

Card: `t_ad8b3442`. Branch: `ui/h0b-viewport-sync-recovery`. Wave head:
`github/wave/ui-h` (`2da3b58`, UI-H0A landed).

This card closes the one honest gap UI-G3 recorded in its own Limits section:
recovered content landed in the VAULT WORKING DOCument only, so a user who
crashed, relaunched and accepted the recovery offer got their work back into
the vault without ever seeing it. This card makes the recovered document the
EDITOR's current document, visible in the viewport, through ONE code path that
open-from-vault already used: a vault open is now literally indistinguishable
from a recovery accept, and both hand the working document to the doc panel
(the viewport's current-document surface).

## STEP 0

From the card worktree:

```
git fetch github
git merge github/wave/ui-h
```

Brought the wave-H head (`2da3b58`, UI-H0A GATE-FIX-KITTEST-TEARDOWN) onto
`ui/h0b-viewport-sync-recovery` as a fast-forward. The branch was created from
`github/wave/ui-h` and was 6 commits behind; the merge advanced to the wave
head. No rebase, no reset.

## What was missing (named honestly)

The hand-off to the viewport did NOT exist as a function anywhere: an open
from the vault set `VaultState.working` (the vault panel's own state) and
stopped there, so the doc panel (which owns the native title bar, the
status-bar document field, the model-tree header and the DOC_REPORT_KEY oracle)
kept showing the demo STEP. G3's recovery restore used the same path, so
"recovered content reached the viewport" had no function to call. Per the card
("add exactly that one function and say so") this card adds exactly ONE:

- `doc::hand_document_to_viewport(ctx, file_name, canonical_json, unsaved)`
  in `crates/oep-app/src/panels/doc.rs`: the single doc panel entry that makes
  a canonical document the editor's current document, exactly as if the user
  had opened it from the vault. It installs the bytes into the doc panel's
  live model (file name, content hash, dirty state), pushes the native title,
  and republishes the `DOC_REPORT_KEY` oracle. `unsaved = true` is the G3
  recovery state (dirty star on); `false` is a clean vault open.

And the hand-off wiring in `crates/oep-app/src/panels/vault.rs` (a third
public seam beside the two G3 seam functions, both unchanged):

- `hand_working_doc_to_viewport(ctx, unsaved)`: reads the FRESH working
  document from the vault panel's own context store and hands its canonical
  bytes + file name to `doc::hand_document_to_viewport`. Called after
  `restore_working_doc` (the G3 recovery restore, `unsaved = true`) and after
  both open-from-vault paths (`open_item` seam and the overlay Open button,
  `unsaved = false`).

`crates/oep-app/src/panels/doc.rs` was NOT restructured: it gained the one
hand-off entry (plus its section comment) and nothing else moved. `vault.rs`
gained the hand-off wiring plus calls at the three "a working document just
became current" points. `tests/autosave.rs` gained four viewport assertions
(open, crash-recovery, guard-after-recovery, offline). No other product file
changed. `Cargo.toml` untouched, no new dependency.

## Why the doc panel is "the viewport" (and what I am NOT claiming)

The acceptance asks to prove the recoverable observable without a caption:
"the doc panel's report, the rendered triangle/vertex count, or the document
name plus its content hash as the viewport sees it". The doc panel is the
shell's current-document surface: its `DOC_REPORT_KEY` oracle publishes the
file name and the deterministic content hash (`doc_io::document_hash`, FNV-1a
over the canonical `.oepdoc` bytes), the native title bar and the status-bar
document field show the same visible label, and the model-tree header is
derived from that same oracle every frame. Those are the viewport-visible,
machine-checkable facts about "what document is on screen now". I claim the
recovered document is current on that surface (title bar, status-bar document
field, model-tree header, report oracle), with its content hash matching the
vault working hash and the published revision's sha256. I do NOT claim the
3D view region itself re-renders geometry from a recovered document in this
wave: the 3D viewport renders the committed demo scene (UI-A5/UI-D1), a
separate concern this card's owned files do not include. That is named as a
gap at the bottom of this proof, not hidden.

## The card's own acceptance, live (no mocks)

All kittest suites drive the REAL `app::App` (pulled in verbatim via
`#[path]`) through `egui_kittest` against a REAL `oep-pdm` service over a REAL
TCP socket. The real-binary proofs run the shipped `target/release/isolith`
under xvfb at exactly 1600x1000 with `target/release/oep-pdm`.

### 1. Open-from-vault reaches the viewport (the shared hand-off)

`crash_kill9_recover_restores_content_with_equal_hash`, session A, right
after `Open CrashPart` (quoted `UUG3H0BOPEN` in the transcript):

```
UUG3H0BOPEN viewport holds opened doc:
file=CrashPart.oepdoc
dirty=false
hash=12175569885747434540
  working_item=CrashPart working_hash=12175569885747434540 working_rev=1
```

The opened vault document is the editor's current document: clean (no star,
it is the opened revision), and the doc panel's content hash equals the vault
working hash for the same canonical bytes. This is the same code path a
recovery accept runs.

### 2. Crash recovery: the recovered document reaches the viewport

Same test, session B (relaunch on the same config dir, `unclean_exit=1`,
offer shown once). After Restore:

```
UUG3VIEWPORT file=CrashPart.oepdoc *
UUG3H0BVIEWPORT after restore:
file=CrashPart.oepdoc *
dirty=true
hash=7738174468852446519
  working_item=CrashPart working_hash=7738174468852446519 working_rev=1
```

The viewport now holds the recovered document, not only the vault working
document: the doc panel names the recovered file with the dirty star
(unsaved changes, the G3 state), and its content hash equals the vault working
hash for the same bytes. The full quote chain is in
`transcripts/kittest/viewport-crash.txt`.

### 3. The screen and the vault agree

After the recovery, the test checks in and quotes the published revision:

```
UUG3H0BCHECKIN rev=2 published_sha256=2fbe61b3b0686b6590ca8120c3076c5e43aca6ab695a3bfbf744d6ffd196c247 == recovered_sha256=2fbe61b3b0686b6590ca8120c3076c5e43aca6ab695a3bfbf744d6ffd196c247
```

Revision 2 published by `oep-pdm` hashes to the recovered content's sha256:
the document on screen (whose canonical bytes the doc panel holds) and the
vault's next revision are the same bytes.

### 4. The dirty-close guard treats the recovered document as dirty and names it

After the recovery, a close request is cancelled and probed:

```
UUG3H0BGUARD recovered_doc_dirty=1 close_guard_document=CrashPart
```

The guard appears (acceptance 3: closing after recovery still prompts), names
the recovered item, and Cancel keeps the session open. Real-binary
`dirty-close-guard.png` (sha256 `3ad98f81...`) shows the guard naming
`'CrashPart'` on a window whose model-tree header already reads
`CrashPart.oepdoc *`.

### 5. Offline recovery reaches the viewport with the disconnected state

`offline_autosave_then_recovery_then_checkin_publishes_recovered_content`,
session B launched while the vault service is DOWN:

```
UUG3H0BOFFLINE viewport holds recovered doc while disconnected:
file=OfflinePart.oepdoc *
dirty=true
  connected=false working_editable=1 working_rev=1
UUG3OFFLINERECOVER recovered_sha=35f82b90... == offline autosave (TRUE)
UUG3CHECKIN published_sha256=35f82b90... == recovered_sha256=35f82b90...
```

Recovery is purely local so it works offline; the recovered document is in the
viewport, still editable, the disconnected state is reported, and a later
check-in publishes revision 2 with the recovered sha256 (screen and vault
agree).

### Real-binary kill -9 (the literal SIGKILL)

`capture_h0b.sh crash` runs `target/release/isolith` under xvfb at 1600x1000:
run 1 offers recovery, clicks Restore, lets the 2s cadence autosave write
`recovery.json`, then `kill -9 $PID`. Run 2 relaunches on the same config
dir, is offered recovery, clicks Restore, autosaves again. `03-hashes.txt`
(transcripts/crash/):

```
UUGH0B HASHEQ recovered(run2).doc_sha256=dd2db476... == autosave(run1).doc_sha256=dd2db476... -> TRUE
```

Both matched recovery files independently recompute their stored sha256
(MATCH per file). The recovered bytes survive the literal SIGKILL and are
re-offered on the next launch.

## Screenshots at 1600x1000, each captured twice byte-identical

`capture_h0b.sh` performs each capture in TWO independent xvfb launches on
fresh seeds of the SAME state and fails loudly on any hash drift, then commits
the frame plus its sha256 sidecar:

| Frame | sha256 | What it shows (see the PNGs) |
|---|---|---|
| `recovery-offer.png` | `bdace1a87cf7e5742f03461b13409ee6c003a054bc2a569714378914ea607af3` | The offer modal, named document CrashPart and autosave time. The model-tree header still reads `edpart.step *` (the demo, the before state G3 described: the viewport does not yet hold the recovered doc). |
| `recovered-document-on-screen.png` | `7fc8cdfb958a9fef62e1a5a5abf2fd61264c3c1183013d8da84fd4423feef6f3` | After Restore: the offer is gone, the model-tree header and the status-bar document field read `CrashPart.oepdoc *` (dirty star). The recovered document is on the screen. |
| `dirty-close-guard.png` | `3ad98f81de14463f811e9f3eb5abf26bd3538b1251d3cdcdb7ba3a8865a6696b` | After Restore then a real WM_DELETE_WINDOW close: the guard names "'CrashPart'" with Save / Discard / Cancel, over a window whose model-tree header reads `CrashPart.oepdoc *`. |

How a reviewer tells the recovered frame is the recovered document: the
model-tree header and the status-bar document field both read
`CrashPart.oepdoc *` (the recovered file, with the dirty star that restart
marker + offer produced), which is impossible without the recovery having
installed the recovered bytes into the doc panel. The offer frame's header
reads `edpart.step *` for the same seed before the click, so the two frames
are honest before/after evidence of the same session.

## Six-leg gate on the merged head

Merged head `210d735` (merge-UI-H0B onto `github/wave/ui-h`, pushed; remote
read-back verified). Transcripts `transcripts/gate/`:

| Leg | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS (0) - `01-fmt.txt` |
| `cargo clippy --workspace --all-targets --keep-going -- -D warnings` | PASS (0) - `02-clippy.txt` |
| `cargo test --workspace` | PASS (0) - 238 suites / 8265 passed / 0 failed - `03-test-workspace.txt` |
| `python3 scripts/licensing-check.py` | PASS (0) - `04-licensing.txt` |
| `bash scripts/gate/precommit-gate.sh` | PASS (0) - pytest 559 passed / 28 skipped, cargo test green - `05-precommit.txt` |
| `bash scripts/ui/shot.sh` | PASS (0) - golden `2c51ab37...` byte-identical, no drift - `06-shot.txt` |

No gate script changed; `target/` deleted before completion.

## Landing

`git push github HEAD`, no-ff merge `210d735` onto `github/wave/ui-h` (DCO-exempt
merge commit), push `HEAD:wave/ui-h`, remote read-back verified (`ls-remote =
210d73573b...`), landing record committed. `main` untouched; no new branch
created beyond the card + merge branches the close record references.

## Files changed

- `crates/oep-app/src/panels/doc.rs`: the ONE hand-off entry
  `doc::hand_document_to_viewport` (+ its section comment). Not restructured.
- `crates/oep-app/src/panels/vault.rs`: the hand-off wiring
  `hand_working_doc_to_viewport` and calls at the recovery restore, the
  `open_item` seam, and the overlay Open branch. The two G3 seam functions
  (`working_doc_canonical_json`, `restore_working_doc`) are unchanged in
  signature and behaviour.
- `crates/oep-app/tests/autosave.rs`: viewport assertions in the four
  acceptance tests (open viewport, recovery viewport, guard-after-recovery,
  offline viewport). G3 seam tests pass unchanged; nothing weakened.
- `workstreams/modeler/ui/proof/UI-H0B/`: this proof, the capture harness
  (`capture_h0b.sh`), the seed (`seed_recovery_h0b.py`), the XTEST injector
  (`autosave_h0b_inject.c`), the three byte-identical PNGs + sha256 sidecars,
  and the transcripts (offer/recovered/guard/crash/kittest/gate).

## G3 seam tests, unchanged

`vault_seam_round_trip_publishes_restored_bytes` and the other G3 tests pass
verbatim: `cargo test -p oep-app --test autosave --test vault` reports
185 passed + 185 passed, 0 failed (the autosave target adds the four new
assertions inside existing tests, not new tests; the G3 seam round trip is
untouched). Transcript: `transcripts/kittest/autosave-vault.txt`.

## Self-check

- No fake frame: the recovered-document screenshot is byte-identical across
  two independent launches and shows the recovered doc name (how to tell, see
  above). The offer screenshot's `edpart.step *` header is the honest before
  state, not a pasted artifact.
- G3 seam tests pass unchanged (quote above); the autosave + vault targets
  aggregate still 185+185.
- No test weakened, skipped, ignored or deleted.
- No new dependency; `Cargo.toml`/`Cargo.lock` untouched.
- Em-dash guard: owned files contain zero U+2014 (the gate leg checks counts).
- `target/` deleted before completion.

## Named gap (not hidden)

The 3D viewport region (UI-A5/UI-D1) still renders the committed demo scene;
this wave's owned files (autosave.rs, vault.rs, doc.rs, tests/autosave.rs) do
not carry a document-to-geometry feed, and `viewport.rs` is not an owned file.
So the honest claim is scoped exactly as the acceptance's own observable reads:
the recovered document is the editor's current document on the document
surface (title bar, status-bar document field, model-tree header,
`DOC_REPORT_KEY` oracle, content hash) and check-in publishes the same bytes.
Driving the 3D viewport geometry from a document is a follow-up wave's card,
not this one.
