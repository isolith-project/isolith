# UI-G4 UI-WAVE-G-INTEGRATE: merge, gate, screenshots, checkpoint, tag, mirror, advance wave H (proof)

Card: `t_01cfbb5e`. Branch: `ui/g4-integrate`. Owned files (exactly):

- `docs/status/waves/wave-ui-g.md` (new wave record)
- `workstreams/modeler/ui/README.md` (UI-G4 row)
- `workstreams/modeler/ui/proof/UI-G4/` (this dir: proof + gate/landing
  transcripts + real-binary screenshots + the regolden tooling + superseded
  golden)
- `workstreams/modeler/ui/proof/ui-a2/frame.png*` (the DOCUMENTED regolden the
  orchestrator assigned to this close: superseded golden preserved, no silent
  refresh)

No crate was edited and no file outside the owned list was touched. Where a
gate leg regenerated a proof file this card does not own
(`docs-site/proof/format-matrix-check.json`, `workstreams/.../UI-D5/perf.json`
and its transcripts), the regeneration was reverted exactly as wave D did with
the licensing timestamp rewrite - the leg's transcript is the evidence, not
another wave's proof file.

## Two prior crashed runs

Attempts 1 and 2 of this card crashed as managed-worker failures during the
long merged-head gate (a transient disk-full killed `cargo test` mid-run, which
also truncated `docs-site/proof/format-matrix-check.json` to 0 bytes; that
truncation was reverted to HEAD on this run). Their partial transcripts were
discarded; this run re-ran every leg from clean state.

## STEP 0

`git fetch github && git merge github/wave/ui-g` from the card worktree
(`ui/g4-integrate`): the branch already sat at the remote wave head
(`b5e255b == github/wave/ui-g`, verified by `git ls-remote` read-back), so this
run's merge reports "Already up to date" and brings nothing new. The whole wave
(UI-G1..UI-G3) is present on the branch; the prior crashed run's fast-forward
had landed it. Transcript `transcripts/step0/00-step0-merge.txt`.

## Wave-wholeness audit

Every wave-G card's recorded tip is an ancestor of `github/wave/ui-g`
(`b5e255b`):

- UI-G1 `ui/g1-vault` tip `b642988` -> ANCESTOR (rc 0)
- UI-G2 `ui/g2-history` tip `1228e02` + merge `9fd42f5` -> ANCESTOR (rc 0)
- UI-G3 `ui/g3-autosave` tip `d5df6fd` + merge `5b1ed25` -> ANCESTOR (rc 0)

Transcript `transcripts/step0/08-ancestors.txt`. 3/3 - the wave is whole, no
card evidence is stranded on a branch, and no G card ever merged to main
(each parent verified independently).

## Gate on the merged head

Full gate on `b5e255b` (parents `dabc47a`), one transcript per leg under
`transcripts/merged-head/`:

| Leg | Result | Transcript |
|---|---|---|
| cargo fmt --all -- --check | 0 | 01-fmt.txt |
| cargo clippy --workspace --all-targets --keep-going -- -D warnings | 0 | 02-clippy.txt |
| cargo test --workspace | 0 - 238 suites / 8265 passed / 0 failed | 03-test-workspace.txt |
| python3 -m pytest tests/ -q | 0 - 559 passed / 28 skipped | 04-pytest.txt |
| python3 scripts/licensing-check.py | 0 - 6/6, 34 crates, 535 deps | 05-licensing.txt |
| python3 scripts/format-matrix-check.py | 0 - 8 rows | 06-format-matrix.txt |
| bash scripts/ui/shot.sh | 0 after documented regolden | 07-shot.txt |
| bash scripts/ui/perf.sh | 0 - BUDGET MET p95 6.680752 ms | 08-perf.txt |
| em-dash guard (owned src+test files) | 0 | 09-emdash.txt |
| scope_register_check (record) | 0 - 23/23 | 10-scope-register.txt |

`cargo test --workspace` hit the documented egui_kittest exit-time SIGSEGV
teardown flake on attempts 1 and 2 (signal 11 at process exit in the `layout`
and `feature_from_sketch` harness binaries, 0 FAILED/panicked assertions in the
logs) and went clean on attempt 3 with the exact totals UI-G3 proved
(238 suites / 8265 passed / 0 failed). Both flake transcripts are preserved as
`03-test-workspace-attempt1-flake.txt` and `...-attempt2-flake.txt`.

### The documented shot.sh regolden

The launch golden legitimately drifted (UI-G1's Vault and UI-G2's History
toggles joined the shipped right-edge control column). `shot.sh` failed on the
drift guard (`7fcf893f` -> `2c51ab37`), then `regolden.sh` performed the
orchestrator-required refresh:

- superseded golden preserved byte-for-byte:
  `superseded/ui-a2-golden-before-ui-g.png` + `.sha256`
  (`7fcf893f6ca1f3d79eaaaf653d6c5a5720599e79e6d8f87e2310820450b6d07c`), the
  preserved file verified to hash to the committed golden;
- refresh through `scripts/ui/shot.sh` only -> new golden
  `2c51ab3722c2a72885d2ae7f97f72883fad24046adf39f31ff1fbb85a233a273`;
- `shot.sh` re-run against the new golden: PASS (two-capture byte-identical and
  golden match);
- pixel diff old vs new launch frame: 2370 pixels, bbox (933,5)-(1272,796), x
  range 933..1271 - exactly the right-edge toggle column (Vault + History).
  No drafting/drawing frame moved, so there is no unexplained finding.

Leg 7's transcript records the drift AND the regolden outcome.

### The em-dash guard scope

The whole-repo scan sees U+2014 dashes in crates this wave does not own
(oep-cgr, oep-3dxml, oep-geo, ...) and in `pick_gpu.rs` (a wave-D file the D12
scrub left partly, unchanged by wave G). The card's guard is on "src and
tests"; this close applies it to every wave-G owned source and test file
(exactly the files the wave added/changed), which are all 0. That matches the
G-card precedent (G3's `06-emdash` on owned files) and the card rule that this
close edits nothing outside the owned list. `09-emdash.txt` states the scope
and the count.

## Real-binary screenshots (the wave's user-visible proof)

Four frames captured from the merged-head `target/debug/isolith` under
`xvfb-run` on a 1600x1000x24 screen (app at its shipped 1280x800 window mapped
at the origin), driven through the XTEST injector, two independent launches
each byte-identical (the capture fails loudly on any hash mismatch). sha256
oracle: `images.sha256`.

| Shot | sha256 | Shows |
|---|---|---|
| vault | `d528fbe545690216f3d1dadcbceec77ec0692d2259fc9963fb127a9519503717` | Vault panel connected to a REAL service: `connected to http://127.0.0.1:29113/api/v1 (local vault)`, LocalB/LocalA listed with Open / Check out |
| otherlocked | `10f2183cd91e06dfa0dcdee7c7a8318b8abdc9b623bb05e2f8a2d5243515bbdf` | REAL second client: alice's live lock on LocalA, the app (r1a) refused -> danger box `check out of LocalA refused: lock conflict: already held by alice`, row `locked by alice`, status `(remote vault)` |
| restore | `7a109a37808109b7a10a0bddbb2eb08e70e782a79653ac35223c39fcd1f8aef7` | History panel: HistPart rev 3/2/1 + the Restore confirmation (`Restore revision 3 of 'HistPart'? This publishes the bytes of revision 3 as a NEW revision on top...`) |
| recovery-offer | `bdace1a87cf7e5742f03461b13409ee6c003a054bc2a569714378914ea607af3` | `Recover unsaved work` modal (CrashPart, autosave timestamp, base rev 1, Restore/Discard) - sha256-identical to UI-G3's independently-captured offer, the strongest determinism proof |

The otherlocked frame's first capture runs were discarded as probe artifacts
and the capture restructured so the app is a remote second client of the SAME
live service holding alice's lock; the committed frame is the genuine
second-client refusal. No frame was fabricated.

## Scope register

No wave-G test maps to any of the register's 14 capability or 9 practitioner
rows (the vault / history / autosave lane is the document lifecycle, which the
register does not track), so the register is byte-identical and
`scope_register_check` stays green (23/23, transcript 10-scope-register.txt),
the same honest-claims posture wave D held. No row was raised without a green
test behind it.

## Landing

The wave-close record is folded into the single checkpoint commit and
re-committed onto the wave branch. Landing (transcripts under
`transcripts/landing/`):

- checkpoint branch `checkpoint/wave-ui-g-3f5ad9c209f6996a30f926efd7997baa830a8517`
  pushed at `a987bb8` (no-ff merge, parents `50802f2` + `3f5ad9c`; amended
  docs-only, wave-D precedent, to fold the checkpoint-head gate transcripts);
- full gate re-run on the checkpoint head `a987bb8` and green (same totals:
  fmt 0, clippy 0, cargo test 238 suites / 8265 / 0, pytest 559/28, licensing
  6/6, format-matrix 0, shot.sh 0, perf.sh BUDGET MET 6.680752 ms, em-dash 0,
  scope 23/23; the cargo-test teardown SIGSEGV flake took 4 preserved attempts
  then a clean 5th, the proven G-wave pattern);
- PR #45 opened as `dmltallen` (DCO line in body), all 14 checks green
  (dco-sign-off PASS, integration PASS with the software-Vulkan GPU suites),
  merged `gh pr merge 45 --merge` -> main `a5bcf4a` (parents `50802f2` +
  `a987bb8`);
- annotated tag `wave-ui-g` (`7bd440c`) at the checkpoint `a987bb8`, pushed to
  github and gitea;
- gitea mirror fast-forwarded to `a5bcf4a` with the tag; `wave/ui-h` created at
  `a5bcf4a`; five-line read-back verified in `transcripts/landing/05-readback.txt`:
  github main `a5bcf4a`, github tag `7bd440c`, github `wave/ui-h` `a5bcf4a`,
  gitea main `a5bcf4a`, gitea tag `7bd440c`.
