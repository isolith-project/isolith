# Wave ui-g status record

Wave G of the editor parity program (`~/.hermes/plans/2026-11-09_210930-isolith-rust-ui-parity.md`,
section 5): the PDM and document lifecycle lane - a real PDM vault panel
(UI-G1), revision history and restore (UI-G2), and bounded autosave with crash
recovery and a dirty-close guard (UI-G3). Branch `wave/ui-g` carries all of
UI-G1..UI-G3 on top of `main` (`50802f2`, the post-wave-F main tip).

Written by card UI-G4 (wave integration) at wave close.

## Cards

| Card | Title | Status |
|---|---|---|
| UI-G1 | UI-VAULT: browse, open, check out, check in, and the connection model | done |
| UI-G2 | UI-HISTORY-PANEL: revision history and restore | done |
| UI-G3 | UI-AUTOSAVE: bounded autosave, crash recovery, dirty-close guard | done |
| UI-G4 | UI-WAVE-G-INTEGRATE: merge, gate, screenshots, checkpoint, tag, mirror, advance wave H | done |

Every wave-G card branch IS an ancestor of the wave head (audit
`workstreams/modeler/ui/proof/UI-G4/transcripts/step0/08-ancestors.txt`, 3/3):
`ui/g1-vault` (tip `b642988`), `ui/g2-history` (tip `1228e02`, merge `9fd42f5`)
and `ui/g3-autosave` (tip `d5df6fd`, merge `5b1ed25`). No G-card evidence is
stranded on a branch.

## Head sha

- Wave head: `b5e255b` (`docs(UI-G3): PROOF commit table ...`, parent `dabc47a`).
- STEP 0 of the close card re-fetched and merged `github/wave/ui-g` into the
  card worktree (`ui/g4-integrate`): the branch already sat at the remote wave
  head (`b5e255b == github/wave/ui-g`, verified by read-back), so this run's
  merge reports "Already up to date" and brings nothing new; the prior crashed
  run's fast-forward had already landed the whole wave (transcript
  `proof/UI-G4/transcripts/step0/00-step0-merge.txt`).
- `main` (`50802f2`) is NOT an ancestor of the wave head (main carries the two
  DOC-F1 wave-f-record commits that never rode the wave; merge-base
  `1edbf63`). The checkpoint merge therefore brings main's two docs commits
  into the tree; none of the gate legs touches them.
- Landing: PR #45 merged as `a5bcf4a` (`github/main`), annotated tag
  `wave-ui-g` (`7bd440c`) -> checkpoint `a987bb8`, Gitea mirror
  fast-forwarded to `a5bcf4a` with the tag, and `github/wave/ui-h` created at
  `a5bcf4a`. Transcripts `proof/UI-G4/transcripts/landing/`.
- Read back on 2026-11-29 06:41 by the doc fix that filled these values:
  `github/main == gitea/main == a5bcf4a`; `git rev-list -n1 wave-ui-g` peels
  `7bd440c` to `a987bb8`; `github/wave/ui-h == a5bcf4a`; PR #45 merge commit
  `a5bcf4a`, merged 2026-11-29T14:38:02Z.
- The UI-G4 record (this file, the README row, `proof/UI-G4/`) is folded into
  the single checkpoint commit and re-committed onto the wave branch, per the
  wave-close convention.

## What the wave delivers

Wave G closes the PDM and document lifecycle lane: a PDM vault panel, revision
history with restore, and autosave with crash recovery, all over the real
`oep-pdm` service on a real socket.

### The connection model Don chose (2026-11-27), one code path

The app is ALWAYS an HTTP client of a PDM service. There is no local backend
and no dual mode - "local" is a spawned `oep-pdm` on loopback at a free port,
persisted under app data, stopped on exit and reopened on the next launch.
Collaboration is the same address field pointed at a server address: one
`oep-pdm` on the file server, everyone points at it, locks and revisions serve
the whole team. A raw shared folder (SMB/NFS) is refused as a multi-user vault
with the plain reason: a folder cannot arbitrate a lock, so two people writing
the same blob store corrupt it; the named fix is to run `oep-pdm` on the file
server and point everyone at its address. The local mode is presented as a
spawned local service on the one connect path, never as a separate backend.

## Acceptance numbers (quoted from the cards' own proofs)

- UI-G1 `--test vault` on the merged head: **185 passed / 0 failed** over a
  real `oep-pdm` socket (browse / open / check out / second-client refusal
  naming the holder / check in quoting the assigned revision / reopen hash
  equality / local-vault reopen / offline checked-in-then-published / SMB
  refusal / plain-path single-user local).
- UI-G2 `--test history_panel` on the merged head: **184 passed / 0 failed**
  (three seeded revisions listed with digest+size+author; restore rev 1 over
  rev 3 publishes NEW revision with the pre-restore digest re-hashed
  byte-identical; second-client lock refusal naming the holder; stale-cache
  honesty on an unreachable vault; read-only preview).
- UI-G3 `--test autosave` on the merged head: **185 passed / 0 failed**
  (crash-recovery hash equality `2fbe61b3... == 2fbe61b3...`, clean-exit
  marker/offer state, dirty-close guard naming the document, offline
  autosave+recovery+check-in publish `35f82b90... == recovered`, seam
  round-trip `rev=2 published==restored 7f84c90f...`). The real binary was
  killed with SIGKILL: the recovered content sha `dd2db476...` equals the
  autosave on relaunch (HASHEQ TRUE).
- Workspace gate on the merged head: `cargo test --workspace` **238 suites /
  8265 passed / 0 failed** (clean attempt; attempts 1-2 hit the documented
  egui_kittest exit-time SIGSEGV teardown flake, preserved).

## The gate on the merged head (`b5e255b`)

Transcripts in `workstreams/modeler/ui/proof/UI-G4/transcripts/merged-head/`:

| Leg | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS (0) - `01-fmt.txt` |
| `cargo clippy --workspace --all-targets --keep-going -- -D warnings` | PASS (0) - `02-clippy.txt` |
| `cargo test --workspace` | PASS (0) - 238 suites / 8265 passed / 0 failed - `03-test-workspace.txt` |
| `python3 -m pytest tests/ -q` | PASS (0) - 559 passed / 28 skipped - `04-pytest.txt` |
| `python3 scripts/licensing-check.py` | PASS (0) - 6/6, 34 crates, 535 deps - `05-licensing.txt` |
| `python3 scripts/format-matrix-check.py` | PASS (0) - 8 rows exit 0 - `06-format-matrix.txt` |
| `bash scripts/ui/shot.sh` | PASS after documented regolden - `07-shot.txt` (see below) |
| `bash scripts/ui/perf.sh` | PASS (0) - BUDGET MET: p95 6.680752 ms at 1,002,528 triangles / 1600x1000 (bar 16.6 ms) - `08-perf.txt` |
| em-dash guard on owned src+test files | PASS (0) - `09-emdash.txt` |
| `scope_register_check` (record) | PASS - 23/23 - `10-scope-register.txt` |

### The `shot.sh` regolden (documented, orchestrator-owned)

The launch-frame golden legitimately drifted and the refresh belongs to this
close card, exactly as the orchestrator note required. `shot.sh`'s drift guard
failed on the first merged-head run (golden `7fcf893f` vs current `2c51ab37`),
then the regolden (`proof/UI-G4/regolden.sh`) followed the wave convention:

- the SUPERSEDED golden was preserved byte-for-byte as
  `proof/UI-G4/superseded/ui-a2-golden-before-ui-g.png` with a `.sha256`
  sidecar `7fcf893f6ca1...b6d07c`, verified identical to the committed golden
  before accepting the new one;
- the refresh went through `scripts/ui/shot.sh` alone -> new golden
  `2c51ab3722c2...8a273`, byte-identical across two captures;
- `shot.sh` re-run against the new golden PASSES;
- pixel diff old vs new launch frame: **2370 pixels**, bbox `(933,5)-(1272,796)`,
  x range `933..1271` = the right-edge toggle column where UI-G1's Vault and
  UI-G2's History toggles sit. No drafting/drawing frame moved, so there is no
  unexplained finding.

The diff is limited to the toggle column the wave added; no golden was
refreshed silently and the superseded bytes are preserved in-repo.

## Scope register rows

Wave G upgrades NO scope-register row: the register's 14 capability rows and 9
practitioner-input rows cover modelling / drafting / input behaviour, and no
wave-G green test maps to any of them (the vault-history-autosave lane is the
document lifecycle, which the register does not track). Like wave D, the
register is left byte-identical and `scope_register_check` stays green (23/23,
transcript `10-scope-register.txt`). No row was raised above what a test
proves, because no register row has wave-G evidence behind it.

## Screenshots (acceptance, real binary at 1600x1000)

Four real-binary frames from the merged-head `isolith` binary under `xvfb-run`
on a 1600x1000 screen (the shipped 1280x800 window mapped at the origin, the
wave-E/G precedent), driven through the XTEST injector. The G1/G2/G3 capture
scripts were ported to `proof/UI-G4/` (paths retargeted); every frame was
captured twice from independent launches and must be byte-identical or the
capture fails loudly. sha256 oracle in `proof/UI-G4/images.sha256`:

| Shot | sha256 | Shows |
|---|---|---|
| vault | `d528fbe5...503717` | the Vault panel open over the viewport, connected to a REAL service: header `connected to http://127.0.0.1:29113/api/v1 (local vault)`, address field + Connect/Refresh, `Use a local vault` / `Create a local vault`, and the item list `LocalB` / `LocalA` (part, rev 1, 1 rev, unlocked) each with Open / Check out |
| otherlocked | `10f2183c...5bbdf` | the same vault as a REAL SECOND CLIENT: LocalA pre-locked by `alice` on the live service, the app (holder r1a) clicked Check out and got the server's 409 - the danger error box quotes `check out of LocalA refused: lock conflict: already held by alice`, the LocalA row reads `locked by alice`, status `connected to http://127.0.0.1:29113/api/v1 (remote vault)` |
| restore | `7a109a37...8f8aef7` | the history panel open listing HistPart's THREE revisions (rev 3/2/1 with timestamp, author, size, digest) and the Restore confirmation quoting the model: `Restore revision 3 of 'HistPart'? This publishes the bytes of revision 3 as a NEW revision on top. History is never rewritten: revision 3 stays as it is...` with Confirm restore / Cancel |
| recovery-offer | `bdace1a8...607af3` | the `Recover unsaved work` modal at launch: `The last session ended before "CrashPart" was checked in. A local autosave from 2026-11-29T00:00:00Z was found (based on vault revision 1). Restore puts the recovered content in the editor as unsaved changes...` with Restore / Discard. This frame is sha256-IDENTICAL to UI-G3's independently-captured recovery-offer (`bdace1a8...`), which is the strongest determinism proof: the merged-head binary reproduces the G3 frame exactly |

The `otherlocked` frame's first two runs were discarded as probe artifacts
(one caught an unrelated transient port collision and rendered a connection
refusal, not the checkout refusal; the code path under test was then
restructured so the app is a remote client of the SAME live service holding
alice's lock - the committed capture is the genuine second-client refusal).
No frame was fabricated; each is a real merged-head binary under XTEST.

## What is deliberately not covered

- No server-side collaboration features are shipped: no subscriptions, no
  presence, no multi-user coordination beyond the vault's own lock/revision
  arbitration (which is oep-pdm's, not this wave's). The wave-G panels are the
  client side; the shared-folder refusal is the deliberate guard against
  pretending a dumb folder is a multi-user vault.
- No offline write queue beyond the autosave recovery path. Offline behaviour
  is: the edit stays local and editable, check-in reports `disconnected:` and
  keeps the work, and the bounded autosave/recovery path recovers a crashed
  session's unsaved edits. There is no general queued-publish facility.
- The recovered autosave content lands in the working document (the bytes
  check-in publishes), not in the viewport (would need `doc.rs`, out of the
  G-card file list).
- The wave-C variables / kernel-features hosting gaps are unchanged by wave G.
- The `wave/ui-g`, card branches and the checkpoint are left in place so the
  wave history and record are preserved.
- No UI test was weakened, skipped or deleted to reach green; the only gate-run
  disturbances were the documented egui_kittest exit-time SIGSEGV teardown
  flake (clean re-run green, both flake transcripts preserved) and the shot
  golden refresh handled as a documented regolden above.

## Files owned by the close card (UI-G4)

- `docs/status/waves/wave-ui-g.md` (this record)
- `docs/scope-register.{md,json}` (UNCHANGED, see Register section - no row the
  wave upgrades)
- `workstreams/modeler/ui/README.md` (the UI-G4 row)
- `workstreams/modeler/ui/proof/UI-G4/` (proof: gate + landing transcripts,
  the four real-binary screenshots + sha256 oracle, the regolden script and
  the superseded golden)
- `workstreams/modeler/ui/proof/ui-a2/frame.png*` (the documented regolden)
