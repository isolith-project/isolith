# Wave ui-h status record

Wave H of the editor parity program: desktop distribution and the last mile
of the interactive editor. Branch `wave/ui-h` carries all wave-H cards on top
of `main` (the `wave-ui-g` checkpoint).

Written initially by card UI-H6A (the first wave-H card to reach a record
convention); the wave-close integrate card updates it at close.

## Cards

| Card | Title | Status |
|---|---|---|
| UI-H0B | UI-VIEWPORT-SYNC-RECOVERY: recovered document reaches the viewport, not only the vault | done |
| UI-H3 | UI-TOOLBAR: customisable, persisted, resettable command toolbar (merges before UI-H4; verified ancestor of the merged head) | done |
| UI-H4 | UI-PREFS: preferences surface: theme, units, autosave cadence, update toggle | done |
| UI-H5 | UI-ONBOARDING: first-run guidance, empty states, bundled sample part | done |
| UI-H5B | UI-TREE-BINDING: model tree follows the open document; drop the wave-C placeholder | done |
| UI-H6A | UI-INSTALLERS-BUILD: AppImage and MSI artifacts, icons, desktop entry | done |
| UI-H7 | UI-PARITY-CLOSEOUT: audited register, generated roadmap, honest public page | done |

## Wave head

- Wave head at this record: `github/wave/ui-h` == `f3e065f` (the UI-H5B head)
  before UI-H6A lands; UI-H6A merges on top with `--no-ff` and the remote
  read-back is recorded in `proof/UI-H6A/transcripts/`.

## What UI-H6A delivered

- Installable artifacts (`scripts/build-installers.sh`):
  - `isolith-0.1.0-aarch64.AppImage` (aarch64 because the build host is
    aarch64; no x86_64 builder here), built by `packaging/appimage/`
    (script, AppRun, committed freedesktop .desktop entry, deterministic
    hicolor icon set sourced from the brand mark).
  - `isolith-0.1.0-x86_64.msi`, built for real on the Garage VM
    (192.168.0.43) over SSH with WiX 3.14.1 candle + light from the committed
    `packaging/windows/isolith.wxs`.
- Proven: `desktop-file-validate` clean on the shipped entry, `Icon=isolith`
  resolves via hicolor, the AppImage prints `Isolith 0.1.0` for `--version`
  and opens its window under the Xvfb harness, and a full smoke run makes zero
  AF_INET/AF_INET6 syscalls (strace), so nothing touches the network at
  install time. Hashes and sizes in `proof/UI-H6A/artifacts.txt`; the full
  quoted record in `proof/UI-H6A/PROOF.md`.

## Honest gaps / deferred

- Windows first-launch acceptance (install the MSI, open the sample part) is
  card UI-H6b and needs a human at a keyboard; it is outside this record.
- x86_64 AppImage not produced (no x86_64 linux builder on the build host).
- The .desktop `StartupWMClass` names the real measured (versioned) window
  class `Isolith 0.1.0`; a future version bump must refresh it or a future
  card should pin a stable window class in the binary.
- `isolith.exe` has no embedded icon resource yet (MSI Start Menu shortcut
  shows the default program icon); documented follow-up.
- The optional `release-artifacts.yaml` CI workflow was declined: the repo's
  running CI is Gitea Actions on the NAS mirror and a green run could not be
  verified from the build host; the same assertions run locally as
  `scripts/build-installers.sh --selfcheck`.

## Gate

The six gate legs on the UI-H6A final head are recorded in
`proof/UI-H6A/transcripts/gate/` and summarised in `proof/UI-H6A/PROOF.md`.

## UI-H7 close (UI-PARITY-CLOSEOUT)

Card UI-H7 closed the wave with the public-facing truth pass. Summary (full
record in `workstreams/modeler/ui/proof/UI-H7/parity-closeout.md`):

- Whole-ledger audit of `docs/scope-register.json` on the merged head:
  23 rows (14 capability + 9 practitioner), every `building`/`shippable` row's
  cited test suite re-run and green. 0 downgrades, 1 justified upgrade:
  `input-toolbar-customisation` planned -> building, evidenced by the merged
  head's green `crates/oep-app/tests/toolbar.rs` (197/0, re-run this card);
  the row now says the toolbar-arrangement slice is proven and tabs / move-to-
  workspace stay planned. Kernel-gated decision refs corrected to the
  committed `P6-M3-T01 ADR v1.3.0`. `scope_register_check` green 23/23.
- `docs/ROADMAP.md` was stale (still showed wave-E/F rows as planned, old
  2026-10-22 date). Regenerated with the existing
  `scripts/generate-roadmap.py` from the register; now agrees row for row.
- Editor page added for the docs site: `docs-site/editor.html` (what the
  editor is, the eight waves, the honest parity table with the register's own
  words), registered in `docs-site/site.json` + `scripts/site-build.py`
  PUBLIC_PAGES, linked from every site nav. Site QA green (air-gap check
  PASS over 13 pages, site-domain-origin 6/6, p13t03 4 passed).
- Landing: feature branch `ui/h7-parity-closeout` -> no-ff merge commit
  `2aab639` onto `github/wave/ui-h` (landing record in
  `proof/UI-H7/transcripts/landing.txt`); merged tree == gated feature tree
  (git diff --stat empty), remote read-back matches (`github/wave/ui-h` ==
  `2aab639`), `github/main` untouched at `42bc2610`.
  `target/` deleted before completion.
