# Wave 1 (public surface) status record

Wave 1 is the public surface of the adoption program: the in-browser viewer
demo, the editor-parity scoreboard, the SolidWorks keymap path, the community
home, the contribution fast lane, and the language lane. Where wave 0 proved
the distribution is true (downloads open a window), wave 1 opens the surfaces
a stranger meets before they ever install: drop a model in a page, read where
the editor honestly stands, drive it with a keymap you already know, ask and
show in a live community, find a first task, and switch the shell language.
Closed by card ADOPT-WAVE-1-SEAL, which verified every claim with a live
request or a test run from the merged tree, then wrote this record.

## This close's verdict

Every wave-1 acceptance item was verified in this close by a live command, a
live HTTPS request, or a captured screenshot/test run from the merged tree
(not by any worker's summary):

| Item | Verdict |
|---|---|
| 6 wave-1 PRs merged and green on `main` | PASS (all `closed/merged`, every merge commit an ancestor of `main`, all 11 required checks green; the 2 release-conditional jobs skipped by design) |
| local == remote (`main` vs `github` vs `gitea`) | PASS (all three at `699e6b8`) |
| viewer page renders a dropped STL with no network calls | PASS (fresh CDP session: exactly 1 request total, 0 after page load; 10 MB / 200,200-tri mesh rendered, screenshot captured) |
| parity board live and generated | PASS (regen byte-identical to committed page; live `isolith.dev/parity-scoreboard.html` HTTP 200; register statuses rendered, no overclaim) |
| keymap preset applies and persists | PASS (`keymap_preset` 206/206 from the merged tree: preset applies, persists across a second app, switching back restores the default byte-for-byte) |
| Discussions on, pinned post, every link resolves | PASS (live: pinned welcome #80 in Pinned Discussions, renamed categories; all 14 content links in the post HTTP 200) |
| five good-first issues exist | PASS (#87-#91 all open, labelled `good first issue` + `help wanted`, acceptance criteria in each body) |
| pilot language switches the shell | PASS (`i18n` 202/202 from the merged tree: Deutsch flips the seam string, persists across restart, switching back restores exact English) |
| fast-lane numbers measured, not asserted | PASS (before/after medians recorded with per-PR values + metric definition in the card thread; independently re-derived from the Actions run log) |
| required checks on `main` unchanged | PASS (branch protection still strict, identical 11-context list) |
| new surfaces linked from repo and site | PASS (README + docs-site nav, README docs table, editor/download/footers; live public site confirms substitution) |

## Cards and merges

Every wave-1 card landed to `main` via its pull request; each merge commit was
confirmed an ancestor of `github/main`, and each PR's required checks were
confirmed green via the GitHub API in this close:

| Card | Title | PR | Merge | Checks |
|---|---|---|---|---|
| WEB-VIEWER-SPIKE | local browser viewer (STL proven, STEP/CGR priced) | #73 | `75027b2` | green (23/23) |
| PARITY-SCOREBOARD | generated CATIA / SolidWorks parity board | #77 | `477de4c` | green |
| KEYMAP-PARITY | SolidWorks-style keymap preset, mapping doc, ten-minute guide | #78 | `2db844b` | green |
| COMMUNITY-HOME | wire GitHub Discussions into repo + site | #82 | `918302c` | green |
| CONTRIB-FAST-LANE | fast PR lane, full matrix on merge + nightly | #86 | `bc242d3` | green |
| I18N-PILOT | shell string extraction, German pilot, no-Rust translation guide | #95 | `309e83b` | green |

On `main` at close: 15 check runs, 13 success + 2 skipped
(`reproducible-build`, `export-control-release-required` skipped by design
on ordinary commits); all 11 required contexts green.

## Local equals remote

At close, the local bare `main`, the `gitea` mirror and `github/main` all sat
at `699e6b8`, read back from `git rev-parse` on all three refs after a fetch.
Every wave-1 merge commit (`75027b2`, `477de4c`, `2db844b`, `918302c`,
`bc242d3`, `309e83b`) was confirmed an ancestor of `main` with
`git merge-base --is-ancestor`.

## The surfaces, verified from the outside

**Viewer demo** (`docs-site/viewer.html`, WEB-VIEWER-SPIKE). Fresh headless
Chrome CDP session against the merged page served over 127.0.0.1 (same bytes
as `file://`): the whole Network session recorded exactly 1 request, the
initial document, and **0 requests after page load**; no CDN, no analytics,
no asset host. A 10 MB / 200,200-triangle STL fixture was dropped through a
real `DataTransfer` drop event: parse 20.4 ms, first frame 100.5 ms, js heap
37.1 MB, screenshot shows the shaded mesh with the HUD overlay and no error
text. Bundle sizes from the shipped page: wasm 134,721 B raw / 58,296 B
gzip; viewer.html 191,588 B raw / 81,365 B gzip. Linked from the README and
the docs-site home; live on `isolith.dev/viewer.html`.

**Parity scoreboard** (`docs-site/parity-scoreboard.html`, PARITY-SCOREBOARD).
Regenerating from the registry and diffing against the committed page is
byte-identical, so the page is generated, never hand-edited. Live
`isolith.dev/parity-scoreboard.html` returns HTTP 200 and renders the
register's own tokens with the measurement date 2026-11-30: 14 capabilities
(11 planned, 2 building, 1 shippable; 3/14 proven by a green accepted test)
and 9 input-and-behaviour rows (7 proven); unmeasured rows say `planned` and
carry the reason. No row overclaims. The drift test
(`tests/test_parity_scoreboard.py`) is part of this close's green suite.
Linked from the README docs table and the site nav.

**Keymap path** (KEYMAP-PARITY). From the merged tree,
`cargo test -p oep-app --test keymap_preset` = 206/206 green: one click in
the `?` overlay switches the live preset, the overlay/footer rows follow, the
SolidWorks tokens all validate; the preset persists into `keymap.conf` so a
second app on the same config dir reloads it without a click; switching back
restores the default keymap byte-for-byte. The mapping doc
(`docs/keymap-parity.md`) names 42 mapped and 21 named gaps, and the
"SolidWorks user in ten minutes" guide is live at
`isolith.dev/keymap-guide.html` (HTTP 200; regen byte-identical). Linked
from the README and site.

**Community home** (COMMUNITY-HOME). Live on
`github.com/isolith-project/isolith/discussions`: the welcome post
"Welcome to Isolith: what this project is, where it stands, and how to get
involved" (#80) sits in Pinned Discussions; categories are Docs and recipes,
Feature requests, Show your work, Announcements, Q&A (Polls kept empty, the
delete dialog was ambiguous in the DOM, so the empty category was left rather
than risk deleting Announcements). Every content link in the pinned post was
fetched in this close and returned HTTP 200: the three docs-site pages
(what-it-does-not-do, format-matrix, parity-scoreboard), README, releases,
CONTRIBUTING, GOVERNANCE, CODE_OF_CONDUCT, issues, scope-register, ROADMAP,
and the Q&A / Show your work / Announcements categories. Discussions is wired
into the README and into every docs-site footer via the `SITE-REPO-URL`
token; the live `isolith.dev/editor.html` footer confirms the substitution
(`https://github.com/isolith-project/isolith/discussions`).

**Contribution fast lane** (CONTRIB-FAST-LANE + good-first issues). The five
good-first issues #87-#91 all exist, are open, carry `good first issue` +
`help wanted`, and each body has a concrete task plus acceptance criteria
(docs fix #87, sample document #88, first translation entry #89,
required-check pin test #90, UI guard fix #91). CONTRIBUTING 1.4.0 describes
the clone-to-green path (worktree + DCO) and the fast lane. The five issues
are the "find your first task" grant surface of wave 1.

**Language lane** (I18N-PILOT). From the merged tree,
`cargo test -p oep-app --test i18n` = 202/202 green: clicking Deutsch flips
the seam string (Status Bar resolves non-English), the prefs report
`lang=de`, the language persists into `lang.conf` so a second app loads
German without a click, and switching back restores exact English. The
extraction + coverage drift test (`tests/test_i18n.py`, in this close's green
suite) blocks any shell string that is not extracted and translated; the
German pilot covers 138/138 extracted keys. The no-Rust contributor guide is
live at `isolith.dev/translations-guide.html` (HTTP 200). English stays the
reference; engine messages stay English and say so.

## Fast-lane numbers: measured, not asserted

The before/after medians were recorded in the card thread with the metric
definition stated up front and the per-PR values behind each median:

- **first REQUIRED check to conclude:** 37 s before (PR83=13 dco,
  PR84=37 selfcheck, PR85=47 gateway) -> **18 s** after (PR92=12 dco,
  PR93=18 dco, PR94=57 licensing-boundary);
- **first CODE-lane result:** 47 s before -> 33/96/158 s after;
- **time to ALL 11 required checks green:** **1519 s** before
  (PR83=1519, PR84=1596, PR85=1425, the full-workspace quality-gate ran
  1425-1596 s and integration 791-817 s on every PR) -> **139 s** after
  (PR92=138, PR93=139, PR94=212). That is **10.9x** on the identical trivial
  docs change.

Independently re-derived this close from the Actions run log on the six
measurement PRs: the three before-PR runs show quality-gate 1422-1593 s and
CI (lint+unit+integration) 788-814 s, matching the recorded slow path; the
three after-PR runs show the required lanes finishing in 55-160 s, matching
the recorded fast lane. The numbers are measurements, not claims.

Required checks on `main` unchanged: branch protection still
`strict=true` with the identical 11 contexts (`lint`, `unit`, `integration`,
`gateway`, `quality-gate`, `dco-sign-off`, `lockpin`, `licensing-boundary`,
`crypto-integrity`, `p11t02-sbom-cve`, `export-control-selfcheck`). read
back via the GitHub API this close and identical to the pre-and-post list the
CONTRIB-FAST-LANE card recorded. The full workspace matrix and full quality
gate still run on merge and nightly; the fast lane only shortens the per-PR
path. `main` is not gated more loosely than before.

## Measured numbers (this close)

- Fresh CDP viewer session: **1 request total, 0 after page load**; parse
  20.4 ms, first frame 100.5 ms, js heap 37.1 MB on the 10 MB / 200,200-tri
  fixture; screenshot captured without error.
- `python3 scripts/generate-parity-scoreboard.py` + diff: **byte-identical**
  to the committed page (generated, not hand-edited).
- `python3 scripts/generate-keymap-parity.py` + diff: **byte-identical** to
  the committed guide.
- `python3 scripts/site-build.py` -> `air-gap check PASS (16 pages, no
  absolute origin; 6 claimed platform/arch, 6 assets)`, exit 0.
- `python3 scripts/site-build.py --public --origin https://isolith.dev`:
  parity-scoreboard / keymap-guide / translations-guide carry their canonical
  URLs and appear in the sitemap.
- `cargo test -p oep-app --test keymap_preset` -> **206/206**.
- `cargo test -p oep-app --test i18n` -> **202/202**.
- `cargo test -p oep-app --test prefs` -> **206/206** (context suite).
- `pytest tests/test_parity_scoreboard.py tests/test_keymap_parity.py
  tests/test_i18n.py tests/test_p13t03_docs_site.py
  tests/test_scope_register.py` -> **36 passed**.
- Live HTTPS fetch loop -> HTTP 200 on `isolith.dev` for parity-scoreboard,
  keymap-guide, translations-guide, viewer, downloads, index; HTTP 200 on all
  14 content links in pinned discussion #80.
- Branch protection read-back -> strict, 11 contexts (list above).

## Landing

This record lands to `main` as docs-only PR(s), matching how the other wave
records land. `main`, the `gitea` mirror and `github/main` are re-synced at
each merge; the head sha is not repeated here because it moves the moment
this sentence is merged, and it is the equality, not any one sha, that stays
true.

- PR #100 (this close record): `docs/status/waves/wave-1.md`.
- PR #101: em-dash style alignment of the record to the other wave records
  (content unchanged).
- README and docs-site already link every wave-1 surface (verified live
  above); no further surface wiring was needed: any gap would have been
  blocked as a wave failure rather than papered over.
