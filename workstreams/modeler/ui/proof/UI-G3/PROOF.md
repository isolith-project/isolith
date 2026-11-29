# UI-G3 UI-AUTOSAVE proof

Card: bounded autosave, crash recovery, dirty-close guard.
Branch: `ui/g3-autosave`. Wave head: `github/wave/ui-g` (`a4a379c`, UI-G1 + UI-G2
landed).

Commits on this branch:

| Commit | Content |
|---|---|
| `a6b16a9` | STEP 0 record (merge wave/ui-g a68505d..a4a379c, fast-forward; nothing else to merge) |
| `a7a6e5d` | feat(UI-G3): autosave.rs + the granted vault.rs seam + app wiring + tests/autosave.rs (185/0 in the autosave target) |
| `ab99e36` | proof(UI-G3): real-binary captures + the kill -9 crash evidence |
| `40b60cd` | proof(UI-G3): PROOF.md, README row, and the full six-leg gate transcripts |
| `b9b6e45` | refactor(UI-G3): poison-tolerant exit disposition, drop a no-op binding (no behaviour change) |
| `d5df6fd` | docs(UI-G3): final-head gate summary in PROOF (b9b6e45, 238 suites / 8265 passed / 0 failed) |

## STEP 0

`git fetch github` brought no new commits; `git merge github/wave/ui-g` was a
fast-forward `a68505d..a4a379c` (the full wave head, UI-G1 + UI-G2). Nothing
else to merge. Transcript: `transcripts/step0/00-step0.txt`.

## Scope decisions (in the card / orchestrator rulings)

- PRIOR ART adopted: a SEPARATE recovery file, never an overwrite of the
  document, offered ONCE at startup, with an explicit discard path.
- `oep-state` was inspected per the card and deliberately NOT adopted (no
  filesystem/document store; its durable backends are not needed for a local
  recovery file; Cargo.toml edit forbidden). The recovery file is written
  inside `autosave.rs`: a versioned small JSON envelope
  (`isolith-recovery` v1) holding the document name, the base revision, the
  timestamp and the canonical document JSON, plus the sha256 of that JSON.
- No new dependency anywhere. SHA-256 comes from `oep_shell::sha256` (already
  a direct dependency); the envelope JSON is hand-rolled because the crate
  adds no serde.

## The granted vault.rs content seam (orchestrator-ruled, additive)

`crates/oep-app/src/panels/vault.rs` gained exactly two public functions and
nothing else, so the autosave bytes are byte-comparable with check-in:

- `working_doc_canonical_json(ctx) -> Option<String>`: the working document's
  canonical JSON exactly as `checkin_on` serialises it
  (`working.doc.to_json_pretty()`), `None` when no document is open.
- `restore_working_doc(ctx, name, source, base_rev, filename, json)`:
  parses with the SAME parse path `open_item_on` uses (`parse_vault_file`,
  oepdoc branch), replaces the working document body, recomputes the
  fingerprint the same way `vault_doc_hash` does, and leaves
  `item`/`source`/`rev`/`filename` untouched (when a working document is
  already present) or builds them from the supplied identity (a fresh launch
  after a crash). The vault revision does not move until check in.

Nothing else in vault.rs changed: no existing public signature, no
`VaultState`/`WorkingDoc` field, no panel UI, no lock/connection code.
app.rs needed one visibility change to prove the seam publicly
(`mod panels` -> `pub mod panels`, wiring only): the UI-G3 acceptance harness
drives the reader + restorer directly as `app::panels::vault::...`.

What the seam deliberately does not do: it does not push content into the
viewport/doc panel. Recovered content lands in the WORKING DOCUMENT, so the
next check-in publishes it and the recovered hash is honest; the viewport does
not display it. This viewport-synchronisation gap is named in the Limits
section below.

THE SEAM, proven (see `tests/autosave.rs`, quoted in the Acceptance section
below): read the working document's canonical JSON, install different
canonical JSON as unsaved changes, check in, and the published revision's
bytes equal the restored bytes byte-for-byte. The UI-G1 suite stays green
unchanged (185 passed in `--test vault`).

## Acceptance (kittest, real app over a real oep-pdm socket)

The acceptance harness `crates/oep-app/tests/autosave.rs` drives the REAL
`app::App` (pulled in verbatim) through `egui_kittest` and a REAL `oep-pdm`
service. It passes 185 passed / 0 failed in the autosave test target. The
quoted lines below are the harness's own `--nocapture` output (transcripts
`transcripts/kittest-{crash,offline,seam}-quotes.txt`):

```
UUG3AUTOSAVE path=/home/r1a/.hermes/cache/scratch/isolith-autosave-3612213-crash-crash_kill9_recover_restores_content_with_equal_hash/autosave/recovery.json size=548 sha256=2fbe61b3b0686b6590ca8120c3076c5e43aca6ab695a3bfbf744d6ffd196c247
UUG3OFFER document=CrashPart saved_at=2026-11-29T10:29:38Z base_rev=1 sha256=2fbe61b3b0686b6590ca8120c3076c5e43aca6ab695a3bfbf744d6ffd196c247
UUG3HASHEQ autosave=2fbe61b3b0686b6590ca8120c3076c5e43aca6ab695a3bfbf744d6ffd196c247 recovered=2fbe61b3b0686b6590ca8120c3076c5e43aca6ab695a3bfbf744d6ffd196c247
UUG3CLEAN marker_cleared=1 offer=0
UUG3GUARD document=GuardPart save=1 discard=1 cancel=1
UUG3GUARDSAVEDISCARD save_keeps_marker=1 discard_removed_recovery=1
UUG3OFFLINE connecting while service down: true
UUG3OFFLINE autosave1=4446a534cd6dc8dfaf5a1809f7ed95b4d6ebf7c6adba602e4249777efd7ead45 autosave2=35f82b90a948e483d9ce228e2ed9b56faacd8ed381d407f13ce45e0c9c129f2e
UUG3OFFLINERECOVER recovered_sha=35f82b90a948e483d9ce228e2ed9b56faacd8ed381d407f13ce45e0c9c129f2e (== offline autosave)
UUG3CHECKIN published_sha256=35f82b90a948e483d9ce228e2ed9b56faacd8ed381d407f13ce45e0c9c129f2e == recovered_sha256=35f82b90a948e483d9ce228e2ed9b56faacd8ed381d407f13ce45e0c9c129f2e
UUG3SEAM reader_bytes=251 restored_sha256=7f84c90f691a1a9afe3fde5fb6e3b8fdb90675a8312f3be3ded39a1c6d459c6b
UUG3SEAMCHECKIN rev=2 published==restored sha256=7f84c90f691a1a9afe3fde5fb6e3b8fdb90675a8312f3be3ded39a1c6d459c6b
```

### 1. THE CRASH TEST

`crash_kill9_recover_restores_content_with_equal_hash`:

- Open CrashPart, apply a real edit, force an autosave. Quoted: the autosave
  file path `<cfg>/autosave/recovery.json`, its size and its sha256.
- Drop the harness WITHOUT `on_exit` (the exact model of `kill -9` for a
  process whose exit hook never runs): marker + recovery file remain.
- Relaunch on the same config dir: `unclean_exit=1`, the recovery offer is
  shown ONCE, quoting `offer_document=CrashPart`, `offer_saved_at=<ts>`,
  `offer_base_rev=1`, `offer_sha256=<sha1>` and the dialog text
  "Recover unsaved work" + the document name + "autosave from <ts>".
- Restore: `dirty=1` (recovered content is UNSAVED changes), `working_rev=1`
  (the vault revision is untouched).
- A fresh autosave of the recovered content hashed `sha2 == sha1`: the
  recovered content hash equals the autosave hash (`UUG3HASHEQ ... TRUE`).
  A file-level read of the recovery envelope's `doc_sha256` equals the quoted
  autosave hash.

### Real binary `kill -9` (the acceptance's literal SIGKILL)

`capture_g3.sh crash` runs the actual shipped binary under xvfb at 1600x1000.
Run 1: offer -> Restore -> the 2s cadence autosave writes the recovery file,
then `kill -9`. Run 2: relaunch -> offer -> Restore -> a fresh autosave whose
content hash equals run 1's. Transcript removes are in
`transcripts/crash/`; the deciding lines from `03-hashes.txt`:

```
UUG3 seed: size=498 whole_file_sha256=e197a12c51074a54c5436d1593b21ba28c73f9175d793b7e4451f3497e0a1cfb
UUG3 seed: document=CrashPart base_rev=1 saved_at=2026-11-29T00:00:00Z doc_sha256=f3e3081573... recomputed=... -> MATCH
UUG3 run1: size=549 whole_file_sha256=1ec2cadbc61f46d58dcc92d09f304e31e5556f547933d6ac55f1beea11c70791
UUG3 run1: document=CrashPart base_rev=1 saved_at=2026-11-29T09:58:54Z doc_sha256=dd2db4769d62623875c7429f478f7e7cff6e6daf8f025e537cb88397ac6f06af recomputed=dd2db476... -> MATCH
UUG3 run2: size=549 whole_file_sha256=e1eadf825f8b33d6958709051ed72a3f9c957d7200f91eb873c4d940a23f8036
UUG3 run2: document=CrashPart base_rev=1 saved_at=2026-11-29T09:59:05Z doc_sha256=dd2db4769d62623875c7429f478f7e7cff6e6daf8f025e537cb88397ac6f06af recomputed=dd2db476... -> MATCH
UUG3 HASHEQ recovered(run2).doc_sha256=dd2db4769d62623875c7429f478f7e7cff6e6daf8f025e537cb88397ac6f06af == autosave(run1).doc_sha256=dd2db4769d62623875c7429f478f7e7cff6e6daf8f025e537cb88397ac6f06af -> TRUE
```

The quoted autosave file is
`<cfg>/autosave/recovery.json`, 549 bytes, whole-file sha256
`1ec2cadb...`, content (`doc_sha256`) `dd2db476...`. The run1 and run2
whole-file hashes differ only because the envelope carries a fresh wall-clock
`saved_at`; the CONTENT hash (what the acceptance compares) is identical, and
each file's `doc_sha256` is independently recomputed from the stored JSON and
verified MATCH in the transcript.

### 2. Clean exit clears the marker and never offers

`clean_exit_clears_marker_and_recovery_and_never_offers` (kittest): edit,
autosave (marker + recovery present), then the clean-exit artifact cleanup
(the exact thing `on_exit` does, which kittest never reaches), then relaunch:
`unclean_exit=0` and `offer=0`.

Real binary (`clean_exit_g3.sh`): session 1 launches with the pre-seeded
offer but is closed WITHOUT answering it (nothing dirty). The transcript:
`S1_MARKER_BEFORE=present S1_RECOVERY_BEFORE=present S1_APP_EXITED=yes
S1_MARKER_AFTER=absent S1_RECOVERY_AFTER=absent`. Session 2 relaunches on the
same config dir and shows NO offer modal (`clean-exit-relaunch.png`, sha256
`964e51800a346726...`).

### 3. The dirty-close guard names the document; Cancel keeps the work

`dirty_close_guard_names_document_cancel_keeps_work` (kittest): a close
request with unsaved work shows the guard, which names the document: the
dialog quotes `You have unsaved changes in the open document 'GuardPart'.`
with Save / Discard / Cancel. Cancel returns `close_guard=0`,
`event=close_cancelled`, and the working-document hash is UNCHANGED (the work
is intact). Save writes the recovery file now and keeps marker + recovery for
the next launch. Discard removes the recovery file.

Real binary (`capture_g3.sh guard`): the same guard, drawn by the shipped
binary at 1600x1000, byte-identical across two launches
(`dirty-close-guard.png`, sha256 `3a3614e3...`).

### 4. Offline: autosave still fires, recovery works, check in publishes

`offline_autosave_then_recovery_then_checkin_publishes_recovered_content`
(kittest, real socket): with the vault service STOPPED the document stays
editable, an autosave still fires and writes the recovery file (the offline
edit changed the autosaved content, both hashes quoted), the crash-relaunch
still offers recovery while the service is down, restore works offline, the
recovered content hash equals the offline autosave hash, and once the service
returns a check in publishes the recovered content as revision 2 whose sha256
equals the recovered content hash. This is the card's offline acceptance.

### The seam round trip

`vault_seam_round_trip_publishes_restored_bytes`: the reader returns the
canonical JSON (equal to `Document::to_json_pretty()` byte-for-byte); the
restorer installs different canonical JSON as unsaved changes with
`working_rev=1` untouched; checking in publishes revision 2 whose bytes
re-serialize to exactly the restored JSON
(`published revision's bytes equal the restored bytes`), sha256 equal.

## Screenshots

Both captures at exactly 1600x1000, each proven byte-identical across two
independent app launches (the capture exits non-zero on any drift):

| Frame | sha256 |
|---|---|
| `recovery-offer.png` | `bdace1a87cf7e5742f03461b13409ee6c003a054bc2a569714378914ea607af3` |
| `dirty-close-guard.png` | `3a3614e3de172c4d1453e22c2371b9691da86eb5b50a6e75bda9204e7277235f` |

Sidecar `.sha256` files committed next to each frame. The recovery-offer frame
is byte-identical to the probe frame `probe-offer.png`.

## Bound, cadence, and refuse paths (unit tests in autosave.rs)

- Cadence: `AUTOSAVE_INTERVAL_MS = 30_000` (30s), overridable with
  `ISOLITH_AUTOSAVE_INTERVAL_MS`, clamped to at least 1s; autosave fires only
  when the working document is DIRTY and the interval has elapsed (and only
  once per content change, so a persistent dirty state does not rewrite the
  same file).
- Bound: `MAX_RECOVERY_BYTES = 16 MiB`, enforced at write (an over-bound
  document is REFUSED, never truncated: `size_bound_is_enforced_at_write`)
  and at load (an over-bound file is refused).
- Refuse paths proven: unknown version refused
  (`version 2 is not understood`), unknown format refused, unparsable JSON
  refused, sha256 mismatch refused (`load_refuses_hash_mismatch`), trailing
  bytes refused.
- RFC 3339 UTC formatter locked to `date -u` vectors
  (`format_utc_matches_reference_vectors`); envelope round-trips including
  escapes; the FNV dirty fingerprint matches the engine scheme.

## Gate

Six-leg gate on the FINAL card-tree head (`b9b6e45`) via `run_full_gate.sh`;
transcripts under `transcripts/checkpoint-merged-head/`. Summary from the gate
run:

```
===== GATE SUMMARY =====
01-fmt:              LEG1_FMT_RC=0
02-clippy:           LEG2_CLIPPY_RC=0        (--workspace --all-targets --keep-going -- -D warnings)
03-test-workspace:   LEG3_TEST_RC=0          238 suites / 8265 passed / 0 failed (clean attempt 4)
04-licensing:        LEG4_LICENSING_RC=0     [PASS] dependency-allowlist 535 deps, notice-sync
05-precommit:        LEG5_PRECOMMIT_RC=0     gate PASS (pytest 559 passed, 28 skipped + cargo test)
06-emdash:           LEG6_EMDASH_RC=0        EMDASH_COUNT=0 on owned src+test files
```

As in earlier waves, the documented egui_kittest exit-time SIGSEGV teardown
flake forced retries on this run (attempts 1-3 partial, all preserved in
`03-test-workspace.txt`); the CLEAN attempt ran the complete 238 suites /
8265 passed / 0 failed. An earlier gate run on head `ab99e36` was clean on
attempt 1 with the identical totals. rustc 1.98.1, cargo 1.98.1.

## Landed files

- `crates/oep-app/src/autosave.rs` (new): envelope format, bounded write/load,
  marker lifecycle, cadence, recovery offer modal, dirty-close guard.
- `crates/oep-app/tests/autosave.rs` (new): acceptance harness.
- `crates/oep-app/src/panels/vault.rs`: the two additive seam functions only.
- `crates/oep-app/src/app.rs`: wiring (`pub mod autosave;`, one `show` call,
  `on_exit_hook`, `pub mod panels;`).
- `workstreams/modeler/ui/proof/UI-G3/`: this proof + scripts + captures +
  transcripts.
- `workstreams/modeler/ui/README.md`: UI-G3 row.

Untouched on purpose: `crates/oep-app/src/settings.rs` is owned by this card
but needed no change (the cadence is an env-overridable constant, the same
deterministic-capture seam G1/G2 established, not a persisted user setting);
`crates/oep-app/Cargo.toml` is untouched (no new dependency, per the
orchestrator decision).

## Limits (one honest gap, not papered over)

- Recovered content is installed into the VAULT WORKING DOCUMENT, which is the
  single source check-in publishes, so the recovered bytes are check-in-able
  and the hash equality in the acceptance is real. The recovered document is
  NOT pushed into the viewport/model tree (that would require editing
  `doc.rs`, which is not this card's file). Tracked follow-on: a later card
  owns syncing the vault working document into the viewport; until then the
  recovery offer's text states exactly what is restored (content into the
  editor as unsaved changes).
