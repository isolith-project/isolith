# Wave 0 (adoption) status record

Wave 0 is the adoption gate of the Isolith distribution program: nothing
public is pushed until the first-run path and the download claims are true.
It is not a feature wave (waves ui-a..ui-h carry the editor parity lane); it
is the release-truth and first-run lane that makes a stranger's download open
a window. Closed by card ADOPT-WAVE-0-SEAL, which verified every claim from
live commands and the merged tree, then wrote this record.

## This close's verdict

Every wave-0 acceptance item was verified in this close by a live command or a
captured artifact read from the merged tree (not by any worker's summary):

| Item | Verdict |
|---|---|
| 11 wave-0 PRs merged and green on `main` | PASS (all merged, all required checks green; 2 release-conditional jobs skipped by design) |
| local == remote (`main` vs `github` vs `gitea`) | PASS after re-sync: all three at `309e83b` |
| `v2027.1.0` plus new artifacts consistent | PASS (v2027.1.0 intact and untouched; v2027.1.1 cut from `main`, both tags ancestors of `main`) |
| platform-claims checker from the merged tree | PASS (6 claimed platform/arch, 6 assets) |
| site-build air-gap from the merged tree | PASS (15 pages, no absolute origin) |
| fresh-clone `cargo test --workspace -j 4`, no env vars | PASS (10,420 passed / 0 failed / 2 ignored, exit 0) |
| download-truth from the published HTTPS bytes | PASS (every asset sha256 + gpg detached sig) |
| sample documents in the installers | PASS (AppImage `usr/share/isolith/examples`, MSI sample components; `regen.sh --check` byte-identical) |
| macOS decision / build | PASS (ADR 1.0.1 Ratified, published arm64 preview artifact present + checksum-verified) |
| clean-machine first run (Garage Windows) | PASS (checkbox install on the box from the published URL; launch proof from UI-H8C published-byte drive) |
| clean-machine first run (x86_64 Linux VM) | PASS (fresh .deb on the Garage VM: install rc=0, window, sample-load, clean close) |

## Cards and merges

Every wave-0 card landed to `main` via its pull request; each merge commit
was confirmed an ancestor of `github/main`, and each PR's required checks were
confirmed green via the GitHub API in this close:

| Card | Title | PR | Merge | Checks |
|---|---|---|---|---|
| DIST-PLATFORM-TRUTH | name only platforms that have a release | #61 | `ca9a99e` | green |
| (x86_64 Linux) | x86_64 Linux AppImage + amd64 .deb | #62 | `286bc220` | green |
| clean-machine GA smoke (issue #59) | UI-H8B evidence pack | #63 | `eb8da7e0` | green |
| SOLO-BOOTSTRAP | decision #25, local PDM on loopback 8788 | #66 | `7b03ab53` | green |
| PKG-EDITOR-DESKTOP | every installer ships editor + CLI | #68 | `281e527` | green |
| DIST-FIRST-RUN-SAMPLES | bundled sample documents, one click | #69 | `7f0afd78` | green |
| DEV-FIRST-TEST | kittest GPU-context fix + ADR | #70 | `62edf4b` | green |
| PKG-PUBLISH | publish editor-bearing installers as v2027.1.1 | #72 | `6eebadb` | green |
| PKG-PUBLISH proof | published-byte verification record | #74 | `1e12f72` | green |
| DIST-MACOS | macOS preview build decision (Option B) | #76 | `f3e7b4d` | green |
| DIST-MACOS sha sync | checksum synced to published bytes | #79 | `010d3f8` | green |

All 11 PRs: `state=closed merged_at` set; every check-run `success`; the only
non-successes are the two release-conditional jobs (`reproducible-build`,
`export-control-release-required`), skipped by design on ordinary PRs.

## Local equals remote

At close start local bare `main`, the `gitea` mirror and `github/main` were
NOT equal: local and gitea sat 54 commits behind github (`1077ff1a`), behind
every wave-0 merge. Confirmed `main` is a clean ancestor of `github/main`
(`git merge-base --is-ancestor`), fast-forwarded local `main` to `70f391c`,
then to the head that landed while this close ran (`309e83b`), and re-synced
the gitea mirror with the tag. Read-back at close: `main`,
`refs/remotes/gitea/main` and `github/main` all `309e83b`.

## Releases

- `v2027.1.0` (2026-11-20, GA): unchanged and reproducible; its three
  workbench-only assets keep serving under the same name so anyone who
  verified the pinned hashes is unaffected. Tag `a9d1c0c5` is an ancestor of
  `main`.
- `v2027.1.1` (2026-12-07): cut from `main` at `62edf4b` + reconciliation;
  tag `6eebadb` is an ancestor of `main`. 20 release assets: the 6 installable
  binaries (x86_64 MSI, x86_64 + aarch64 AppImage, amd64 + arm64 .deb,
  arm64 macOS preview tar.gz) + the update-feed JSON, each with its detached
  GPG sig where applicable, plus `SHA256SUMS` + `SHA256SUMS.sig` +
  `RELEASE-MANIFEST.json` + `release-signatures.json` + classification files
  + `update.bundle.json`.
- The download pages and `docs-site/site.json` claim exactly six platform/arch
  triples (windows/x86_64, linux/aarch64, linux/arm64, linux/x86_64,
  linux/amd64, macos/arm64-preview); the claims checker enforces that the
  served files name only those.

## Measured numbers (this close, from the merged tree)

- `python3 scripts/check-platform-claims.py` -> `PASS (release v2027.1.1, 6
  claimed platform/arch, 6 assets)`, exit 0.
- `python3 scripts/site-build.py` -> `air-gap check PASS (15 pages, no
  absolute origin; DIST-PLATFORM-TRUTH: 6 claimed platform/arch, 6 assets)`,
  exit 0.
- Fresh clone of `main` at `309e83b` into a clean directory, then
  `ISOLITH_GPU` unset, `VK_ICD_FILENAMES` unset,
  `cargo test --workspace -j 4`: **exit 0; 248 test-result blocks (214
  unit/integration test binaries + 34 doc suites); 10,420 passed / 0 failed /
  2 ignored** in one clean run, no retry. (Fresh compile + full suite, wall
  ~1,610 s on the GB-10 aarch64 host.)
- `scripts/release/download-and-verify.sh --url
  https://github.com/isolith-project/isolith/releases/download/v2027.1.1`:
  all 7 manifest assets downloaded over HTTPS, `sha256sum -c SHA256SUMS` all
  OK, gpg detached signatures OK (key `9898A66D42D6FFD3EC5EA78278110F3ADAC1EE92`)
  for every `.msi`/`.AppImage`. macOS preview tar.gz independently downloaded:
  sha256 `684ad6cd...47564c` == published.
- AppImage/MSI content from the downloaded bytes (7-Zip listing): x86_64 and
  aarch64 AppImage carry `usr/bin/isolith` + `usr/bin/oep-workbench` +
  `isolith.desktop` + hicolor icon set; MSI carries `IsolithExeFile`
  (61,531,467 B) + `WorkbenchCliFile` (39,379,893 B) + the five sample
  document files; both AppImages carry `usr/share/isolith/examples/`
  (bracket.oepdoc + bracket-drawing.svg/pdf + assembly.oepdoc +
  assembly.constraints.json + README + regen.sh).
- `examples/regen.sh --check` (from the merged tree):
  `OK: 5 regenerated sample files byte-identical to fresh generation`, exit 0
  (`solve ok: status=RedundantOkay dof=1 max_dist_err=0.000e0
  max_angle_err=0.000e0`).

## Clean-machine first run (re-verified this close)

Task: solo first run on a clean machine, Garage Windows and the x86_64 Linux
VM.

- **Windows (Garage box `192.168.0.43`, Win11, interactive console session):**
  downloaded the published MSI on the box itself; sha256
  `49294bd1...` == published; `msiexec /i /qn` exit 0; Program Files
  `Isolith\isolith.exe`, `bin\oep-workbench.exe`, Start-menu
  `Programs\Isolith\Isolith.lnk` and ARP entry present; installed editor
  `--version` -> `Isolith 2027.1.1`; launching from the Start-menu shortcut
  opens a real window on the interactive desktop (title `Isolith - Untitled *`
  with the Welcome panel; screen capture in this close). The sample-load and
  clean-close on this same published byte are proven in the committed UI-H8C
  drive transcript (`title_after_click=Isolith - sample part` /
  `Isolith - bracket`, `close_clean=True`) and the PKG-PUBLISH published-byte
  drive (`window_found=True`, click, `title_after_click=Isolith - bracket`,
  `isolith_running_after_close=False`).
- **Linux x86_64 VM (`op@192.168.0.43:2222`, Ubuntu, clean box):** fresh
  `dpkg -i isolith-oep-2027.1.1-amd64.deb` exit 0 (no prior Isolith
  installed); `isolith --smoke` under Xvfb -> `renderer=wgpu
  viewport-backend=gpu / frames=8 smoke ok / smoke_rc=0`; interactive first
  run under Xvfb: window found, Welcome panel shown, one click on "Open the
  sample part", title -> `Isolith - bracket`, clean close; uninstall
  `dpkg -r isolith-oep` exit 0 and removed. Box returned to baseline.

## Evidence present where the cards said

- Issue #59 pack: `workstreams/modeler/ui/proof/UI-H8B/` (clean-machine GA
  smoke, machine spec, download-verify, install state, MSI database, binary
  identity, shots) and `workstreams/modeler/ui/proof/UI-H8C/` (editor-bearing
  installers: PROOF.md, Windows first-run transcript, linux before/after
  screenshots) in `main`.
- Sample documents: `examples/` + `examples/regen.sh` in the tree, and the
  samples inside the published AppImages/MSI (verified from downloaded bytes,
  above).
- macOS: `workstreams/release-engineering/packaging/macos-build-decision.md`
  (v1.0.1 Ratified, Option B + preview label) + measurement doc, and the
  published `isolith-2027.1.1-arm64-macos-preview.tar.gz` (sha
  `684ad6cd...` verified; contains `Isolith.app`, Info.plist reports
  2027.1.1). Tracking issue #75 open for removing the preview qualifier after
  a real-Mac first run.
- Dev-first-test evidence: `workstreams/modeler/ui/proof/DEV-FIRST-TEST/`
  (PROOF.md + before/after transcripts), ADR
  `workstreams/modeler/ui/decisions/test-suite-gpu-context-adr.md`.
- Signed-release proof dir `workstreams/release-engineering/proof/
  signed-release-2027.1.1/` holds the 20-file release set.

## Still open (deliberately not papered over)

- **issue #59** stays open: the launch step (window opens, sample loads) now
  passes on both Windows and Linux, but the remainder of the original
  mouse-only acceptance list (orbit, shading, theme, palette, dimension on a
  sheet) has not yet been driven end to end. This close re-verified the
  launch step live and records the rest as the outstanding item it is.
- **issue #75** stays open: macOS preview first run on a real Mac.
- v2027.1.0 remains the CLI-only GA by design (reproducibility); the download
  page's primary action points at v2027.1.1, which ships the editor.

## Release state

Public surface is live and true: GitHub release v2027.1.1 (all 20 assets
download + hash-verify), download pages name only the six backed triples, the
platform-claims checker and the site-build air-gap both PASS on the merged
tree, a clean-clone full test suite is green with no env vars, and a solo
first run opens a window on a clean Windows box and a clean x86_64 Linux VM.

## Landing

This record landed to main as docs-only PRs (no code, no gate rerun needed):
- PR #96 (squash `ac9feaa`): the wave-0 close record itself.
- PR #97 (squash `15edf7e`): corrected the release-asset breakdown wording in
  the record after a review pass caught it.
- PR #98 (squash `81813ef`): recorded the landing PRs and replaced the stale
  mid-close head with the one that held after the first two merges.

`main` and the `gitea` mirror are re-synced to `github/main` at every one of
these merges; the head sha is not repeated here because it moves again the
moment this sentence is merged, and it is the equality, not any one sha, that
stays true.
