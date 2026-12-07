# PKG-PUBLISH: editor-bearing installers on the public release (v2027.1.1)

Card: t_19c95769. Branch: `dist/pkg-publish`. Date: 2026-12-07.
Release vehicle: NEW tag `v2027.1.1` cut from current main; `v2027.1.0`
untouched.

## Why (verified from the live release, 2026-12-07)

v2027.1.0 served CLI-only installers (workbench only): MSI 8,718,848 B,
x86_64 AppImage 2,659,520 B, amd64 deb 3,047,600 B. The editor (`oep-app`,
binary `isolith`) was packaged by PR #68 but never uploaded. A stranger who
downloads today got no window. This card closes that gap by publishing the
editor-bearing installers as v2027.1.1.

## Release vehicle decision

Cut `v2027.1.1` from current main; keep `v2027.1.0` intact. Rationale
recorded in the release notes and this proof: v2027.1.0 is a signed release
whose asset hashes are already published and downloadable; overwriting a
signed, already-served release would break reproducibility for anyone who
pinned those bytes. A patchpoint keeps the GA byte-for-byte reproducible and
still delivers the editor to every new downloader.

## Version reconciliation (one coherent string)

The tested packages were named `isolith-0.1.0-*` (Cargo version). This card
ships one coherent string, `2027.1.1`, across:

- release tag: `v2027.1.1`
- file names: `isolith-2027.1.1-*.msi/AppImage`, `isolith-oep-2027.1.1-*.deb`
- editor/CLI `--version`: `Isolith 2027.1.1` / `oep-workbench 2027.1.1`
- shipped `.desktop` `StartupWMClass=Isolith 2027.1.1`
- release manifest: `release: 2027.1.1`

The mechanism: packaging scripts accept `OEP_VERSION` (default: crate version)
and bake `OEP_RELEASE_VERSION` into the editor+CLI at build time (the
DIST-LINUX-X86_64 banner precedent, extended to the editor). Crate version
stays `0.1.0` internally; the calendar string is a packaging concern.

**Windows Installer constraint.** candle CNDL0242 bounds ProductVersion major
< 256, so `2027.1.1` cannot be the literal MSI numeric ProductVersion. The MSI
carries the projected tuple `27.1.1` in the numeric field (2-digit year) and an
ARP `DisplayVersion` registry value restores the literal `2027.1.1` string in
Add/Remove Programs, so every user-visible surface reads the same release
string. Projection documented in `packaging/windows/build-msi.sh` and
`isolith.wxs`.

## Build (all five on the real boxes, as the PKG card did)

| package | host | size (B) | sha256 |
|---|---|---|---|
| `isolith-2027.1.1-x86_64.msi` | Garage Windows box (WiX 3 candle+light), editor+CLI cross-compiled on U1 | 30,883,840 | `49294bd19a03a5e4bde28145126c85186f705cb17a199eaa99c5d6f41d100c75` |
| `isolith-2027.1.1-x86_64.AppImage` | Garage x86_64 Linux VM (native) | 15,217,856 | `0fa849cf3bbce092d885e2d644df473de1b178209bad562341a924de9d7d141a` |
| `isolith-2027.1.1-aarch64.AppImage` | U1 (native aarch64) | 14,762,368 | `cc634698a60ad9cc21234e9c8ca99555c757903803e74820aaa7367187010ed6` |
| `isolith-oep-2027.1.1-amd64.deb` | Garage x86_64 Linux VM (native) | 11,055,824 | `20313747d65b4a36f6df15a099dbe789b8bbb31e748f1e150edd02d886f7ab5a` |
| `isolith-oep-2027.1.1-arm64.deb` | U1 (native arm64) | 10,307,782 | `757c17f3746f52458446c6ae416bfbdbf51e1ea5af713007d59cab5b2aa99acb` |

MSI built by `packaging/windows/build-msi.sh` (`--host allen@192.168.0.43`):
machine hash == local hash. AppImage/deb recipes from
`packaging/appimage/` + `workstreams/release-engineering/packaging/`.

## Signing (existing process, unchanged)

`scripts/release/sign-release.sh --version 2027.1.1 --mirror-url
https://github.com/isolith-project/isolith/releases/download/v2027.1.1`
(secret from `/home/r1a/isolith-secrets/oep-update-signing/secret.hex`).
Staged set: `workstreams/release-engineering/proof/signed-release-2027.1.1/`
(7 assets + 8 gpg `.sig` + SHA256SUMS + SHA256SUMS.sig + RELEASE-MANIFEST +
release-signatures.json + Ed25519-signed update.bundle.json).
`verify-release.sh` PASS (exit 0).

## Site copy honesty (kernel position)

download.html now says the editor is included and states the kernel position
plainly: the packaged editor runs kernel-OFF (no OCCT linkage) - view/orbit/
annotate/save through the local PDM; no solid-modelling operations are claimed.
`check-platform-claims.py` PASS (5 claimed platform/arch, 5 assets);
`site-build.py` air-gap PASS; `tests/test_platform_claims.py` 5 passed.

## Verification from the published bytes (scope 5)

- Every asset downloaded over HTTPS and `sha256sum -c SHA256SUMS` PASS.
- x86_64 AppImage extracted: `usr/bin/isolith` + `usr/bin/oep-workbench` +
  `isolith.desktop` (StartupWMClass=Isolith 2027.1.1) + hicolor icons present;
  binaries report `Isolith 2027.1.1` / `oep-workbench 2027.1.1`.
- Windows MSI: WiX cabinet lists `IsolithExeFile` (isolith.exe) +
  `WorkbenchCliFile` (oep-workbench.exe) + sample docs; fresh install launches
  the editor from the Start-menu shortcut, window opens, sample loads, closes
  clean (screenshot + transcript, this proof dir).
- download.html matrix matches the published downloads.json exactly.

## Deferred / out of scope

- macOS packaging (DIST-MACOS); sample content (FIRST-RUN-SAMPLES, shipped
  separately); the full mouse-only drive list (#59 remains OPEN, launch step
  fixed here).
