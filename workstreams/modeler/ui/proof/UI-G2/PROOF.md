# UI-G2 UI-HISTORY-PANEL: revision history and restore (proof)

Card: `t_a56841e2`. Branch: `ui/g2-history`. This proof is written by the
run-372 resume worker against evidence regenerated in that run (live output
quoted, never a summary); the run-370 snapshot commit `e83e552` was the
starting point and every claim below was re-verified in run 372.

## Owned files (exactly the card's list, plus the flagged test-name deviation)

- `crates/oep-app/src/panels/history.rs` (new, 1113 lines): the panel.
- `crates/oep-app/src/panels/mod.rs` (one `pub mod history;`).
- `crates/oep-app/src/app.rs` (wiring only: one `panels::history::show` call
  after the vault panel; nothing else touched).
- `crates/oep-app/tests/history_panel.rs` (new, 670 lines): the acceptance
  harness. NOTE (hotspot, on the card): the card names
  `crates/oep-app/tests/history.rs`, but that path is already UI-B2's journal
  undo/redo test (landed earlier in the wave); this card's harness lives at
  `tests/history_panel.rs` instead. Flagged on the card and in completion
  metadata.
- `workstreams/modeler/ui/proof/UI-G2/` (this dir).
- `workstreams/modeler/ui/README.md` (the UI-G2 row).

`crates/oep-app/src/panels/vault.rs` was NOT edited: history reads the vault
panel's own `report()` oracle every frame (address, connected, holder, item
list, lock labels) and builds a fresh `PdmAdapter`/`PdmClient` per action, the
same connection UI-G1 owns. `vault.rs` is not so much as registered here
because history.rs only *calls* the vault module's public report.

## STEP 0 (always first)

From this worktree: `git fetch github` brought nothing new;
`github/wave/ui-g` (e8d3522) is already an ancestor of HEAD, so the merge
brings nothing. Recorded in `transcripts/step0/00-step0.txt`.

## Collision note (run 371 stray worker)

The board marked run 371 blocked at 19:05, but its managed_worker process
(pid 1499423) was not reaped and kept writing into this worktree until ~20:12
(the artifacts are archived under `transcripts/run371-stray/`, with a README).
The stray was SIGTERM'd at 20:13 and verified gone. All gate/acceptance/
screenshot evidence below is run 372's own, regenerated and verified by run
372; nothing from the stray is presented as this card's proof.

## Acceptance 1 + 2: three-revision listing, then restore rev 1 over rev 3

Live over a real `oep-pdm` service (binary, real TCP socket, no mocks).
`cargo test -p oep-app --test history_panel -- --nocapture`, run-372 output:

```
UUG2LISTING
rev=1;at=2026-11-29T04:00:59Z;by=oep-adapter;size=254;sha256=f3ce1763658d7ed19e835153e4e9d641d4440ebf5be026a25ac50150c7f6634a;state=working
rev=2;at=2026-11-29T04:00:59Z;by=oep-adapter;size=254;sha256=c561b81d43a18bf9b9af1b7ec26c4e114396b74be6d6d28c3282d05054704606;state=working
rev=3;at=2026-11-29T04:00:59Z;by=oep-adapter;size=254;sha256=e45778e2f72d258c0baabf0ed1e7ff485f48348129d0e74e2a9a299734e902c3;state=working
UUG2HASHEQ rev1-digest-before=f3ce1763658d7ed19e835153e4e9d641d4440ebf5be026a25ac50150c7f6634a rev1-digest-after=f3ce1763658d7ed19e835153e4e9d641d4440ebf5be026a25ac50150c7f6634a rev4-digest=f3ce1763658d7ed19e835153e4e9d641d4440ebf5be026a25ac50150c7f6634a
test result: ok. 172 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 22.37s
```

- The listing has three rows, each with `at` (RFC 3339), `by` (author), `size`
  and a 64-hex `sha256` digest; `revisions=3` in the oracle.
- Restoring revision 1 over revision 3: the confirmation block is quoted by
  the harness (`Restore confirmation` + `publishes the bytes of revision 1 as
  a NEW revision` + `History is never rewritten`), Confirm produces
  `HistPart:1->4`, the panel names `published as NEW revision 4`, and THE
  ACCEPTANCE (hash equality, not dialog text):
  `rev1-digest-after == rev1-digest-before == f3ce1763...` and revision 4
  carries the identical digest. Revision 1's bytes were reopened and re-hashed
  after the restore: unchanged. History was never rewritten.

## Acceptance 3: restore refused while another client holds the lock

```
UUG2LOCKREFUSAL restore of LockedPart refused: lock conflict: already held by alice
```

The refusal names the holder (`alice`), and no revision is published
(`revisions=2` kept). The harness drives client B (`bob`) through the real UI
against the same service where client A (`alice`) checked the item out.

## Acceptance 4: vault unreachable shows cached metadata stale, refuses restore

```
UUG2STALE history is stale: last successful fetch 2026-11-29T04:01:08Z; vault unreachable (PDM adapter error: PDM transport error: connect 127.0.0.1:39159: Connection refused (os error 111))
UUG2STALEREFUSAL restore refused: history is stale: last successful fetch 2026-11-29T04:01:08Z; vault unreachable
```

The cached rows stay on screen (`revisions=3`), honestly marked stale with the
timestamp of the last successful fetch, and restore is refused rather than
pretending.

## Read-only preview (scope item 1)

```
UUG2PREVIEW rev=1 sha256=65ccf0c5844a924c02cc7bc8bf954978d25acbd9382b0c87b4848e5c77328a1c -- working doc untouched
```

Preview opens the revision read-only (size + digest + format note) and never
marks the document dirty: the vault working document stays untouched
(`working_editable=0` asserted).

## Screenshots (1600x1000, byte-identical across two launches, sha256 recorded)

Regenerated by run 372 via `capture_history_g2.sh` (real binary under Xvfb,
1600x1000x24; the script captures twice and exits non-zero if the two frames
differ, so a successful run records byte-identity by construction). Verified
visually by run 372.

- `history.png`: history panel open, `HistPart` item, `Revisions (3)`:
  rev 3/2/1 rows each showing timestamp, `by seed`, `218 B`, sha256 digest.
- `restore.png`: same session, rev 3 selected, the Restore confirmation block
  (`Restore revision 3 of 'HistPart'?` + `This publishes the bytes of revision
  3 as a NEW revision on top. History is never rewritten...` + Confirm restore
  / Cancel).
- sha256: `history.png d0c20f800bf51a6f9f47ed47301504aeb3bce365a02a0761463bb690944360b6`,
  `restore.png 256588ee506a2315c8f8afd4a462752a9ef470b28727e3444e7f9eaca1cb1f70`.
  Aggregate `images.sha256` and per-file sidecars agree and match the frames.

Screenshot note: the restore capture selects the TOP row (rev 3) because a
selected BOTTOM row clips its buttons below the 300 px scroll fold (documented
on the card); the restore-1-over-3 acceptance is proven by the kittest
hash-equality test and transcript above, not asserted from the screenshot.

## Full gate (six legs, run-372 transcripts in `transcripts/checkpoint-merged-head/`)

| Leg | Command | Result |
|---|---|---|
| 1 | `cargo fmt --all -- --check` | `LEG1_FMT_RC=0` |
| 2 | `cargo clippy --workspace --all-targets --keep-going -- -D warnings` | `LEG2_CLIPPY_RC=0` |
| 3 | `cargo test --workspace -j 1` (clean retry loop) | `LEG3_TEST_RC=0` (`CLEAN_ATTEMPT=3`) |
| 4 | `python3 scripts/licensing-check.py` | `LEG4_LICENSING_RC=0` (6/6 PASS, 34 crates, 535 deps) |
| 5 | `bash scripts/gate/precommit-gate.sh` | `LEG5_PRECOMMIT_RC=0` (`gate PASS`, `CLEAN_ATTEMPT=2`) |
| 6 | em-dash guard on the owned src+test files | `LEG6_EMDASH_RC=0` (`EMDASH_COUNT=0`) |

Leg 2 gotcha (documented also by UI-G1): `--keep-going` must PRECEDE `--`
(cargo arg, not a rustc arg); the first attempt with it after `--` failed with
`error: Unrecognized option: 'keep-going'` (preserved in the transcript) and
the corrected ordering passes 0.

Leg 3/5 flakes: the documented egui_kittest exit-time SIGSEGV teardown flake
hit `pick_gpu` and `feature_tree` on attempts 1-2 of leg 3 and one precommit
attempt; it never fails a test (all tests print ok, crash at process exit),
every retry is preserved in the transcripts, isolated re-runs are clean, and
the final recorded run is green (`cargo test --workspace -j 1` exit 0,
attempt-3 aggregate **7,672 passed / 0 failed**; precommit `gate PASS`).

## Landing (see `transcripts/landing/`)

Push `ui/g2-history`, then `git switch -c merge-UI-G2 github/wave/ui-g`,
`git merge --no-ff ui/g2-history`, `git push github HEAD:wave/ui-g`, remote
read-back == local merge head, feature commit confirmed an ancestor, merge
head NOT on main.

## Recording rules

Every commit is DCO signed (`Signed-off-by: Don Allen <don@redonealpha.com>`).
No em dashes. No fabricated revision numbers, digests or screenshot hashes:
every number quoted above is run-372 live tool output or a sha256 over a frame
verified by this run.
