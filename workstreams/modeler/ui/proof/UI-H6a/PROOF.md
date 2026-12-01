# UI-H6a UI-INSTALLERS-BUILD: AppImage and MSI artifacts, icons, desktop entry

Card t_924d9d27. Branch `ui/h6a-installers`, based on `github/wave/ui-h`
(`f3e065f`, the UI-H5B head). All quoted output below is REAL command output
captured on the committed tree; no number, hash or result is fabricated.

## 0. Prior art and IP check (block 0)

Reused patterns already in the repo:

- `workstreams/release-engineering/packaging/build-appimage.sh` (P12-T04):
  appimagetool selected by host arch, FUSE-less `--appimage-extract-and-run`,
  AppDir layout. This card ships a NEW `packaging/` tree with a brand-sourced
  hicolor icon and a validated .desktop entry on top of that pattern.
- `workstreams/release-engineering/packaging/build-msi.sh` (P12-T04) and the
  Casegraph WiX 3 MSI work (windows-release-smoke skill): WiX 3 candle + light
  from a zip with no .NET SDK, `-dPackagingDir` for payload resolution, hash
  on the box with Get-FileHash.
- `scripts/install-rehearsal.sh` (P12-T06): the install-rehearsal pattern is
  REUSED in spirit (build from clean, record health) but the installer lane is
  split into its own top-level script (see `scripts/build-installers.sh`
  header for why install-rehearsal.sh was not extended).

IP check, quoted from the repo's own check (commercial use unencumbered):

```
licensing check: total=6 pass=6 fail=0 skip=0 | exit=0
  [PASS] root-files: 4 licence files at root, index in sync
  [PASS] boundary-schema: schema_version 1
  [PASS] crate-boundary: 34 crates match the boundary map
  [PASS] boundary-doc-sync: 34 rows in sync
  [PASS] dependency-allowlist: 535 dependencies within the permissive allow-list
  [PASS] notice-sync: 535 dependency lines + 1 native entries
```

AppImage tooling is GPL-compatible with our distribution, the freedesktop
Desktop Entry and Icon Theme specs are open standards, and WiX Toolset is
MS-RL. Neither installer links anything from that tooling at runtime: the
AppImage bundling step and the MSI build are BUILD-time only, so no license
obligation flows into the shipped artifact (licensing-check leg
dependency-allowlist stays 535 deps, unchanged). Packaging formats are
standardized; no patent exposure.

## 1. Why aarch64, not x86_64

This host is aarch64 (`uname -m` = aarch64, NVIDIA Grace). appimagetool is
arch-specific and the AppDir payload must be an aarch64 release binary; there
is no x86_64 linux toolchain on this host. So this card builds
`isolith-0.1.0-aarch64.AppImage` and states it. An x86_64 AppImage needs an
x86_64 builder (an x86_64 host or cross toolchain + appimagetool-x86_64);
that is the honest reason it is not produced here. The MSI is x86_64 because
the target platform is the Windows PC (Garage, x86_64).

## 2. AppImage built and its version

Build run (drop-in reproducible so the proof can be re-run):

```
$ bash packaging/appimage/build-appimage.sh --out workstreams/modeler/ui/proof/UI-H6a/dist
  (appimagetool-aarch64 fetched once and cached; then)
  Embedding ELF... Marking the AppImage as executable... Embedding MD5 digest Success
  built: .../UI-H6a/dist/isolith-0.1.0-aarch64.AppImage
  e52da3c5ef894bb6c7a45e7f3b47505b6407a83e43e9a2e4c95acea4059b3e93  .../isolith-0.1.0-aarch64.AppImage
  size_bytes=12644736
```

`--version` quoted from the AppImage ITSELF (the AppRun forwards to the
bundled binary, which gained a `--version` / `-V` handler this card, see
section 8):

```
$ ./isolith-0.1.0-aarch64.AppImage --appimage-extract-and-run --version
Isolith 0.1.0
version_rc=0
```

Same binary, smoke mode (quoted from the AppImage):

```
$ ./isolith-0.1.0-aarch64.AppImage --appimage-extract-and-run --smoke
isolith smoke: renderer=wgpu viewport-backend=gpu (set ISOLITH_GPU=off to force cpu)
frames=8 smoke ok
smoke_rc=0
```

## 3. The window opens under the Xvfb harness (exit code recorded)

Launch the AppImage on a 1280x800 Xvfb, poll for the window, read its X
properties, kill it:

```
window_found=1
TREE_LINE=     0x200002 "Isolith 0.1.0": ("" "Isolith 0.1.0")  1280x800+0+0  +0+0
WM_CLASS(STRING) = "", "Isolith 0.1.0"
WM_NAME(STRING) = "Isolith 0.1.0"
app_exit=143
```

The `app_exit=143` is the harness's own kill (SIGTERM) once the window was
confirmed and captured; the clean-exit path (window close) exits 0, proven by
`--smoke ... frames=8 smoke ok` above. A real window frame was captured to
`appimage-window.png` (1280x800, sha256
`0700f5ceaefdd380494df53360330f326d8b85c2fd722c010bad260b2ca913c4`); the
image shows the full Isolith shell (3D viewport with the model, model tree,
assembly tree, properties, drafting, toolbar, status bar and the first-run
guidance overlay). The AppImage-embedded `usr/bin/isolith` is byte-identical
to the release binary (`cmp` identical, sha256
`2d57e9ead0fcb0d58ed266454effc9f235b42f19bedc2f8a7935fb5caad3a198`).

## 4. Desktop entry validates clean (desktop-file-validate)

The SHIPPED entry (the copy inside the AppImage) validates with exit 0:

```
$ desktop-file-validate squashfs-root/usr/share/applications/isolith.desktop
validate_rc=0
```

Shipped content (committed at `packaging/appimage/isolith.desktop`):

```
[Desktop Entry]
Type=Application
Name=Isolith
Comment=Parametric CAD modeler and 3D drawing editor
Exec=isolith
Icon=isolith
Categories=Graphics;Engineering;
StartupWMClass=Isolith 0.1.0
Terminal=false
```

`StartupWMClass` quotes the REAL window class measured above (X11 `WM_CLASS`
= `"", "Isolith 0.1.0"`), because eframe/winit derives the class from the
versioned window title. That is what the entry must name to group launcher
and running window. NOTE (honest): the class carries the version, so a
future version bump must update the committed `StartupWMClass` to match the
new binary (or a future card should pin a stable class at the source).

## 5. Icon resolves (hicolor)

The entry's `Icon=isolith` matches the hicolor tree installed into the
AppDir, sourced from the brand mark:

```
$ find squashfs-root -path "*hicolor*" -name "*.png" | sort
squashfs-root/usr/share/icons/hicolor/128x128/apps/isolith.png
squashfs-root/usr/share/icons/hicolor/256x256/apps/isolith.png
squashfs-root/usr/share/icons/hicolor/512x512/apps/isolith.png
squashfs-root/usr/share/icons/hicolor/64x64/apps/isolith.png
```

Each is a real PNG (64/128/256/512, RGBA). The committed source set lives at
`packaging/appimage/icons/hicolor/<size>/apps/isolith.png` and is generated
deterministically from `assets/brand/logo/png/isolith-mark-1024.png` by
`packaging/appimage/generate-icons.py`. `.DirIcon` and a root `isolith.png`
also sit in the AppDir for appimagetool discovery. The icon was validated
with the hicolor theme on `XDG_DATA_DIRS` during development; `Icon=isolith`
is resolved through the standard hicolor theme lookup at install time.

## 6. Nothing touches the network at install/run time

The AppImage was run to completion under `strace -f -e trace=network` (the
full `--smoke` event loop under Xvfb). Every network syscall in the trace
targets an AF_UNIX LOCAL socket (the X display, the system/session D-Bus, and
the at-spi accessibility bus):

```
syscall totals: {'socket': 15, 'connect': 15, ... 'sendto': 12, 'sendmsg': 39, ...}
AF_INET/AF_INET6 connects: 0
```

Why it is structurally guaranteed: the default (non-public) build keeps the
update checker Off (no update-check network call, UI-H4 already proved that
with a loopback canary), the bundled sample part is embedded in the binary
(`include_str!` since UI-H5, opens offline), and neither installer has a
post-install download step. Build-time network is limited to fetching
appimagetool once (cached, hashed in `artifacts.txt`).

## 7. Windows MSI: real build on the Garage VM over SSH

The Windows builder WAS reachable (`ssh allen@192.168.0.43`), so the MSI was
built there with the real engine, per the card's rule. WiX 3.14.1 is present
at `C:\wix3`; the payload `isolith.exe` was cross-compiled on U1 to
`x86_64-pc-windows-gnu` (64-bit, PE32+, the same mingw chain the repo already
uses), pushed over scp, and candle + light ran on the box:

```
== 4. build MSI on the box (WiX 3 candle + light) ==
BUILD_BEGUN
BUILD_OK
```

candle.log (quoted): `Windows Installer XML Toolset Compiler version 3.14.1.8722
Isolith.wxs` (no errors).
light.log (quoted): `Windows Installer XML Toolset Linker version 3.14.1.8722`
(no errors, and 0 ICE validation messages; no `-sval`, no suppressions).

```
== 5. hash on the box and read the result ==
sha256=4aa7c7c3418af268d880a38cfb516e84ac8f3589cf25449e968a580ae51fdb23
size_bytes=19267584
box_sha256=4aa7c7c3418af268d880a38cfb516e84ac8f3589cf25449e968a580ae51fdb23
local_sha256=4aa7c7c3418af268d880a38cfb516e84ac8f3589cf25449e968a580ae51fdb23
sha256 agreed box == local
```

`Get-FileHash` was computed ON the box (what a customer would download), the
MSI was copied back, and the local hash matches the box hash exactly. The MSI
was verified as a real MSI database with the payload present:

```
$ 7z l isolith-0.1.0-x86_64.msi
Type = Compound  Physical Size = 19267584  Extension = msi
-- Path = isolith.cab  Type = Cab  Method = MSZip
  Date      Time    Attr         Size   Compressed  Name
  2026-11-30 22:11:46 ....A     61530610               IsolithExeFile
  2026-11-30 22:11:46 ....A         1985               LicenseTxt
```

IsolithExeFile size 61530610 == the cross-compiled release exe exactly. The
install/launch acceptance (install the MSI, open the sample part) is card
UI-H6b and stays with Don; this card's MSI acceptance (real build, quoted
output, sha256) is met.

The recipe is documented in `packaging/windows/` (committed `isolith.wxs`, a
WiX 3 source in the exact form cargo-wix drives: per-machine, ProgramFiles64,
install-location registry key, Start Menu shortcut, license file, MajorUpgrade).
The cargo-wix lane was exercised honestly: `cargo wix -p oep-app init`
(generated a WiX 3 template `crates/oep-app/wix/main.wxs`) but the template
is NOT what ships, for documented reasons: it installs no Start Menu shortcut,
adds the install dir to the system PATH (wrong for a GUI app), needs a
`License.rtf` sidecar, and drives a WixUI feature-tree dialog. The manual
`packaging/windows/isolith.wxs` keeps exactly those concerns out while
building with the same WiX 3 engine. `cargo-wix` itself was installed from
crates.io (`cargo-wix v0.3.9`).

## 8. Owned-files note: the two small source touches

- `crates/oep-app/src/main.rs`: gained a `--version` / `-V` handler. The card
  acceptance requires quoting `--version` from the AppImage; the binary only
  scanned for `--smoke` before, so a real version banner could not exist
  without this. No new dependency (plain `std::env` scan, same shape as
  `--smoke`).
- `crates/oep-app/Cargo.toml`: package metadata ONLY (no dependency change):
  a `[package.metadata.installer]` block naming the canonical icon and binary
  for the installer scripts.

No other source file was touched. If either of these is judged out of the
granted scope, it is flagged here rather than widened silently.

## 9. Optional release-artifacts CI workflow: NOT added, and why

The card allows `.github/workflows/release-artifacts.yaml` only if it can be
made honest and green. It is not added because: the repo's running CI is
Gitea Actions on the NAS mirror (this host cannot observe a green run there),
no installer/packaging card in this repo ships a CI workflow (the P12-T04 and
2027.1.0 desktop-installer proofs are script + proof only), and a workflow
whose green status could not be verified here would be an unverified claim.
The same assertions run locally and are recorded here via
`scripts/build-installers.sh --selfcheck` (below).

## 10. Selfcheck (the CI-safe assertion set, run locally)

```
$ bash scripts/build-installers.sh --selfcheck
== selfcheck: desktop entry ==
  [ok] desktop-file-validate clean
== selfcheck: hicolor icons ==
  [ok] ... 64x64 ... 128x128 ... 256x256 ... 512x512
== selfcheck: shell syntax ==
  [ok] build-appimage.sh build-msi.sh generate-icons.py build-installers.sh
== selfcheck: wix source well-formed ==
  [ok] isolith.wxs well-formed XML
== selfcheck: license payloads exist ==
  [ok] LICENSE LICENSE-APACHE LICENSE-AGPL NOTICE
SELFCHECK_OK
```

## 11. Six gate legs (run on the final head, transcripts saved)

Run once each on the committed feature head `30a51e3`; transcripts in
`transcripts/gate/` (FMT, CLIPPY, TEST, LICENSING, PRECOMMIT, EMDASH):

| Leg | Command | Result |
|---|---|---|
| fmt | `cargo fmt --all -- --check` | PASS (0) |
| clippy | `cargo clippy --workspace --all-targets --keep-going -- -D warnings` | PASS (0) |
| workspace tests | `cargo test --workspace` | PASS (0) - 238 suites, 9883 passed / 0 failed |
| licensing | `python3 scripts/licensing-check.py` | PASS (0) - 6/6 (34 crates, 535 deps) |
| precommit | `bash scripts/gate/precommit-gate.sh` | PASS - pytest 559 passed / 28 skipped + `cargo test` green |
| em-dash | guard pytest + scan of `crates/oep-app/src/main.rs` | PASS (0) - 2 guard tests passed, main.rs em-dashes 0 / curly quotes 0 |

## Delivered artifacts (also in artifacts.txt)

- `isolith-0.1.0-aarch64.AppImage` (sha256 `e52da3c5...3e93`, 12,644,736 B)
- `isolith-0.1.0-x86_64.msi` (sha256 `4aa7c7c3...db23`, 19,267,584 B)
- `appimage-window.png` (sha256 `0700f5ce...c913c4`)
- build logs `msi-candle.log`, `msi-light.log`, `msi-result.txt` in `dist/`

## Honest gaps / deferred

- x86_64 AppImage: not produced, no x86_64 builder on this host (section 1).
- Windows first-launch acceptance (install MSI, open sample part): card
  UI-H6b, human at a keyboard.
- `StartupWMClass` is versioned because the binary's X11 class is versioned
  (measured); a future version bump must refresh the committed .desktop (or a
  card should pin a stable window class at the source).
- No embedded icon resource in isolith.exe, so the MSI Start Menu shortcut
  renders the default program icon (the .wxs deliberately omits a shortcut
  Icon to keep ICE50 clean; an icon resource is a future card).
- Optional release-artifacts CI workflow not added (section 9).
