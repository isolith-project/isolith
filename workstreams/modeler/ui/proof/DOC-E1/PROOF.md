# DOC-E1 FIX-WAVE-E-RECORD: fill wave-ui-e landing tokens, correct the phantom checkpoint sha

Documentation-only correction on main (no product code, no tests, no golden,
no tag change). Fixes the last wave record with unfilled landing tokens,
`docs/status/waves/wave-ui-e.md`:

1. The Landing bullet still carried template tokens (PR #<PR>, `<MAIN>`,
   `<TAG>`, `<CHECKPOINT>`); a record a future reader cannot trust for the
   landing shas is not a record.
2. The record pointed its checkpoint at `41fc9104b788b3af786042c210c91f35d1f96380`,
   the PRE-AMEND checkpoint commit that is not in main's history at all (the
   wave-H close named this debt on 2026-12-01).

## Why 5f8d9db is the checkpoint, and 41fc910 the pre-amend commit

Both commits carry the same message `checkpoint(wave-ui-e): assembly lane -
cards UI-E1..UI-E6` and the same parents `a4cd2db` (github/main) + `6b61b90`
(wave/ui-e head), so `5f8d9db` is the amended re-commit of `41fc910`. Only
`5f8d9db` is in main's history. The record now reads the amended, actually-
merged commit and names the old figure as the pre-amend commit so a reader of
an older copy knows why it changed.

## What was verified before writing (transcripts/01-landing-verify.txt)

Every landing fact below was produced by a command quoted in the transcript,
run on 2026-12-01 against the fetched remotes:

| Fact | Command | Result |
|---|---|---|
| PR #42 merge commit subject | `git log -1 --format='%H%n%s%n%P' a68505d` | `Merge pull request #42 from isolith-project/checkpoint/wave-ui-e-1a1c0f1`, parents `a4cd2db` + `5f8d9db` |
| checkpoint on main | `git merge-base --is-ancestor 5f8d9db github/main` | TRUE |
| old figure NOT on main | `git merge-base --is-ancestor 41fc910 github/main` | FALSE |
| tag wave-ui-e object + peel | `git rev-parse wave-ui-e^{}` / `wave-ui-e^{tag}` | peels to `5f8d9db`, annotated object `166e0b05` (`git cat-file -t wave-ui-e` == tag) |
| next wave branch fork | `git merge-base a68505d github/wave/ui-f` | `a68505d` (the branch's fork point == landing merge) |
| wave-ui-e.md tokens gone | `grep -c '<PR>\|<MAIN>\|<TAG>\|<CHECKPOINT>'` on the file | 0 |
| 41fc910 no longer the checkpoint | grep on the file | only remains as the pre-amend note, never as the checkpoint; `5f8d9db` carries the checkpoint |
| diff touches only owned paths | `git diff --stat` | 2 paths, below |
| Gitea mirror read-back | see transcripts/02-gitea-mirror.txt | main and tag quoted |

## Files touched (exactly)

- docs/status/waves/wave-ui-e.md (fill the four tokens; correct both checkpoint
  references 41fc910 -> 5f8d9db with the pre-amend clause)
- workstreams/modeler/ui/proof/DOC-E1/ (this proof + transcripts/01, /02, /03)

No other path changed (`git diff --stat` below). The gate table, screenshot
table, scope-register paragraph, deferred list and every other wave record are
untouched. No em dashes in the text added.

## Pre-existing token debt elsewhere on main (NOT fixed here)

Per the card rule "do not touch any other wave record", the following remain:

- `docs/status/waves/wave-ui-h.md` line 170 carries the literal strings
  `PR #<PR>`, `<MAIN>`, `<TAG>`, `<CHECKPOINT>` inside the wave-H close's
  prose debt note that NAMED this wave-ui-e debt. That is a historical
  narration (signed into main by the wave-H close card, `679dec9`), not an
  unfilled landing bullet, and editing it is outside this card's scope.
- `workstreams/modeler/ui/proof/DOC-F1/PROOF.md` quotes the same tokens when
  recounting what the earlier DOC-F1 fix removed from wave-ui-f. Historical
  narration, not a record.

Neither file is fixed here.

## Commit

One commit, DCO signed (head-signature), branch `doc/wave-e-record` -> PR
against main -> merge -> post-merge read-backs in transcripts/03. See PROOF.md
in the worktree root for the merge result (filled after landing).
