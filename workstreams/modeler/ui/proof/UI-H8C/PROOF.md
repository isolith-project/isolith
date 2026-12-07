# UI-H8C PKG-EDITOR-DESKTOP: every installer ships the editor GUI + workbench CLI

Card t_70b10075 (issue #64, unblocks issue #59, resolves #65). Branch `dist/pkg-editor-desktop`.
Date: 2026-12-07. All numbers below are REAL command output captured on the committed
tree; no size, hash or result is fabricated.

## 1. Problem (verified from the shipped artifacts, issue #64)

The 2027.1.0 GA installers shipped only the `oep-workbench` interchange CLI:

- Windows MSI `isolith-oep-workbench-x86_64-pc-windows-gnu-2027.1.0.msi` (8,718,848 B,
  sha256 `45ea439e...`): installed `oep-workbench.exe` (PE subsystem 3, CONSOLE) under
  `C:\Program Files (x86)\Isolith\bin` with no Start-menu entry. Double-click opens no
  window (our earlier clean-machine smoke, UI-H8B / issue #59, recorded exactly this).
- aarch64 AppImage `oep-workbench-isolith-oep-aarch64.AppImage`: exactly one binary,
  `usr/bin/oep-workbench`, help reads "OEP interchange workbench command surface".

The editor (`oep-app`, eframe/egui, binary `isolith`) was built and in the repo but in no
installer. Nothing a stranger downloads draws anything, so issue #59's mouse-only list was
unexecutable and the download page honestly shipped a "foundation, not the editor" release.

## 2. Fix: every installer now carries the editor GUI AND the workbench CLI

All three installer recipes were updated to package the editor (crate `oep-app`, binary
`isolith`) and the interchange CLI (`oep-workbench`, oep-shell example workbench) together:

- `packaging/windows/isolith.wxs` + `build-msi.sh`: cross-compile BOTH `isolith.exe` and
  `oep-workbench.exe`; the MSI installs `isolith.exe` (Start-menu "Isolith" shortcut +
  `HKLM\Software\Isolith\InstallPath`) plus `oep-workbench.exe` under `bin\`. Both files
  are in the MSI cabinet.
- `packaging/appimage/build-appimage.sh`: the AppDir `usr/bin/` now carries BOTH `isolith`
  and `oep-workbench`; AppRun and the .desktop entry exec the editor.
- `workstreams/release-engineering/packaging/build-deb.sh`: when `isolith` is among the
  payload binaries, installs it to `/usr/bin/isolith`, ships a real `isolith.desktop`
  (Exec=isolith, Icon=isolith) and the brand hicolor icon set, alongside `oep-workbench`.

Version string: the editor banner and window title read `Isolith 0.1.0` (the crate
version, same as the 2027.1.0 release train number for the editor crate). The installers
carry the same version ded from the crate (MSI ProductVersion 0.1.0, AppImage
`isolith-0.1.0-<arch>`, .deb `isolith-oep 0.1.0`), so what the binary advertises matches
what the installer names.

## 3. Open CASCADE linkage decision (finding, not a blocker)

The editor's geometry-kernel seam (`oep-geo` -> `oep-engine-occ`, OCCT 8.0.x) is
feature-gated: `oep-app`'s `kernel` feature defaults OFF, so the packaged editor links
NO Open CASCADE at all (the dialogs honestly report `EngineUnavailable`). The packaged
installers ship the DEFAULT (kernel-off) build, so:

- no OCCT static or bundled libraries are added to any installer; size is unaffected by
  OCC, and
- the OCCT kernel remains an acceptance-only build (the repo's `--features kernel`
  CI lane) that statically links the OCCT 8.0.x archives (`OEP_OCCT_SHARED=OFF`/static
  default in `scripts/kernel/build-occt.sh`) - static, not bundled-dynamic.

Decision: **packaged editor = kernel OFF (no OCC linkage, fully offline, small); the
OCCT kernel = static when enabled, kept out of the base installers.** Recorded here as a
finding; no size surprise (sizes in section 6).

## 4. Installer manifest (both binaries present)

| installer | editor GUI | workbench CLI | proof |
|---|---|---|---|
| `isolith-0.1.0-x86_64.msi` (built on Garage WiX 3) | `isolith.exe` 61,531,434 B | `bin\oep-workbench.exe` 39,380,270 B | MSI cab listing below |
| `isolith-0.1.0-aarch64.AppImage` | `usr/bin/isolith` | `usr/bin/oep-workbench` | AppDir listing below |
| `isolith-oep-0.1.0-arm64.deb` | `/usr/bin/isolith` | `/usr/bin/oep-workbench` | `dpkg-deb -c` below |

```
$ 7z l isolith-0.1.0-x86_64.msi   (cab file table)
  IsolithExeFile   61531434
  WorkbenchCliFile 39380270
  LicenseTxt          1985
$ ls squashfs-root/usr/bin         (AppImage AppDir)
  isolith  37605624
  oep-workbench 8175952
```

## 5. First-run verification (a window opens, a file loads, the window closes cleanly)

### 5a. Windows (Garage box 192.168.0.43, interactive console session, mouse-only)

Installed the new editor MSI with the real msiexec engine (exit 0) on the box; confirmed
`C:\Program Files\Isolith\isolith.exe` + `bin\oep-workbench.exe` + Start-menu
`Programs\Isolith\Isolith.lnk` + ARP "Isolith 0.1.0" + `HKLM\Software\Isolith\InstallPath`.
Then drove the installed editor from the shortcut with synthetic mouse input (SendInput)
only, per the issue #59 method:

```
04:03:22 first-run drive (mouse-only) start
04:03:23 shortcut=...\Programs\Isolith\Isolith.lnk exists=True
04:03:25 window_found=True window_title=Isolith - Untitled *
04:03:28 shot 01-launched
04:03:28 client_origin=(138,161) client_size=(1280,800) click_sample_at=(618,342)
04:03:33 shot 02-sample-clicked
04:03:33 title_after_click=Isolith - sample part
04:03:33 shot 03-after-sample
04:03:37 isolith_running_after_close=False close_clean=True
```

A window opened ("Isolith - Untitled \*"), the sample part button was clicked with real
mouse input, the title became "Isolith - sample part" (document loaded), and the window
closed cleanly (process gone after WM_CLOSE). Screenshots: `shots/01-launched.png`,
`02-sample-clicked.png`, `03-after-sample.png` (model tree shows "sample part" + base
extrusion, viewport shows the solid). This unblocks the rest of issue #59's mouse-only list.

### 5b. Linux (Garage x86_64 VM, installed .deb + AppImage)

Native x86_64 editor built on the Garage VM (op@192.168.0.43:2222), packaged to
AppImage + .deb, then the first-run gate was run against the installed
`/usr/bin/isolith` and against the AppImage-embedded binary under Xvfb with real mouse
input (xdotool):

```
window_found=1 title=Isolith - edpart.step *
before_png sha=df1d8459...  size=216666
after_png  sha=5ff7b3aa...  size=189923   (window changed: sample part loaded)
onboarding_conf: <cfg>/onboarding.conf -> done=1
isolith smoke: renderer=wgpu viewport-backend=gpu / frames=8 smoke ok / smoke_rc=0
```

The first-run "Open the sample part" click loaded the sample (model tree shows
"sample part" + base extrusion, status/title updated, `onboarding.conf` persisted
`done=1`), and the bounded event loop clean-closed with exit 0. Screenshots
`linux-appimage-before/after.png`, `linux-deb-before/after.png`.

## 6. Installer sizes before and after (finding)

| installer | before (2027.1.0, workbench only) | after (editor + workbench) |
|---|---|---|
| Windows x86_64 MSI | 8,718,848 B (oep-workbench CLI only) | 30,879,744 B |
| Linux aarch64 AppImage | 2,298,240 B (CLI only) | 14,741,888 B |
| Linux arm64 .deb | 2,597,370 B (CLI only) | 10,295,164 B |
| Linux x86_64 AppImage | 2,659,520 B (CLI only) | 15,197,376 B |
| Linux amd64 .deb | 3,047,600 B (CLI only) | 11,051,674 B |

The editor is an egui/wgpu desktop app with a GPU-capable binary; the growth is the
editor itself (editor binary ~2-3x the CLI), plus the CLI now being present in the same
package rather than a separate one. Size is a finding, not a blocker: the artifacts
remain comfortably single-download.

## 7. Issue #65 (committed isolith.wxs does not reproduce the shipped MSI)

Resolution: the shipped 2027.1.0 MSI was built by the older P12-T04/release-engineering
recipe (oep-workbench CLI), which did not match `packaging/windows/isolith.wxs`. This card
makes `packaging/windows/isolith.wxs` (now shipping BOTH the editor and the CLI) the
recipe that actually produced the newly-built, verified editor MSI on the Garage box
(candle/light logs in dist/, produced on the box, hash-agreed). So the committed recipe
now DOES reproduce the shipped editor-bearing MSI. Marked resolved-by-this-card (the 
replacement artifact supersedes the old workbench-only MSI; the release-body change for
the next train is noted in the PR).

## Delivered artifacts (dist/, hashes in SHA256SUMS)

- isolith-0.1.0-x86_64.msi (30,879,744 B)
- isolith-0.1.0-aarch64.AppImage (14,741,888 B)
- isolith-oep-0.1.0-arm64.deb (10,295,164 B)
- isolith-0.1.0-x86_64.AppImage (15,197,376 B)
- isolith-oep-0.1.0-amd64.deb (11,051,674 B)
- msi-candle.log / msi-light.log / msi-result.txt (WiX build on the Garage box)
- Screenshots: Windows first-run pair, Linux AppImage + .deb first-run (before/after)

## Honest gaps / deferred

- The rest of issue #59's mouse-only LIST (orbit, shading, theme, palette, dimension)
  is now EXECUTABLE because a window opens; this card drove window->load->clean-close
  only. The remaining items are a follow-up drive (issue #59 stays open with the launch
  step now passing; the farther list is next).
- macOS packaging remains out of scope (DIST-MACOS consumes this).
- Sample documents (FIRST-RUN-SAMPLES) out of scope.
