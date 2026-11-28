# DOC-F1 FIX-WAVE-F-RECORD: fill landing tokens, record the UI-D11 renderer change

Documentation-only correction on main (no product code, no tests, no golden,
no tag). Fixes two defects in the permanent wave-F record
`docs/status/waves/wave-ui-f.md` (on main at 1edbf63):

1. The landing paragraph still carried template tokens (`<PR>`, `<MAIN>`,
   `<TAG>`, `<CHECKPOINT>`); a record a future reader cannot trust for the
   landing shas is not a record.
2. The record never said wave F changed the renderer contract (UI-D11),
   so a reader of the wave record alone would read the moved goldens as
   unexplained drift.

## What was verified before writing (transcripts/01-landing-verify.txt)

Every landing fact was produced by a command run on 2026-11-28 and quoted in
the transcript. All four matched the card and the UI-F5 landing transcripts:

| Fact | Command | Result |
|---|---|---|
| PR number and merge commit | `git log -1 --format='%h %p %s' github/main` | PR #43, merge `1edbf63` |
| Checkpoint parents | `git log -1 --format='%h %p %s' af13b2b` | `a68505d` + `92601fd` (main + wave/ui-f head) |
| Annotated tag wave-ui-f | `git ls-remote github refs/tags/wave-ui-f^{}` | dereferences to `af13b2b` (tag object `63a8314` is an annotated `tag`) |
| Gitea mirror | `git ls-remote gitea refs/heads/main refs/tags/wave-ui-f` | main `1edbf639...` == github main; tag object `63a83145...` identical |
| wave/ui-g | `git ls-remote github refs/heads/wave/ui-g` | `1edbf639...` == github main |

## What was verified before writing (transcripts/02-superseded-verify.txt)

The record's regolden claims cross-check the UI-D11 proof, not my prose:
the eleven sha256 sidecars under `proof/UI-D11/superseded/` verify their
PNGs byte-for-byte (11/11 OK), and each superseded hash was independently
re-derived by sha256'ing the 8d263a5 blob at the file's original proof path
(UI-D2/, UI-D7/, ui-a2/frame.png), matching 11 of 11 against the pre-change
wave base 8d263a5. The per-frame pixel-diff table, the byte-identical
re-renders (UI-D2 edges, UI-D7 Back, all-culled) and the stage-1 numbers are
cited, not restated loosely; they live in proof/UI-D11/PROOF.md and
proof/UI-D11/stage1/numbers.txt.

## Files touched (exactly)

- docs/status/waves/wave-ui-f.md (fill four tokens; add the UI-D11 section)
- workstreams/modeler/ui/proof/DOC-F1/ (this proof + transcripts/01, /02)

No other path changed (`git diff --stat` below). The gate table, screenshot
table, scope-register paragraph, deferred list and every other wave record
are untouched. No em dashes in the text added.
