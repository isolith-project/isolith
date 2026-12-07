# DIST-LINUX-X86_64: x86_64 Linux AppImage + .deb in the 2027.1.0 release matrix

Card: t_80e78dbe. Branch: `dist/linux-x86-64`. Date: 2026-12-07.

## Why

The 2027.1.0 matrix shipped Linux only for ARM (aarch64 AppImage, arm64 .deb)
plus a Windows x86_64 MSI. Mechanical-engineering workstations are overwhelmingly
x86_64 Linux, and the largest Linux desktop population could not install Isolith.
This card adds the x86_64 Linux targets, built natively on the Garage x86_64 Linux VM.

## Artifacts added (this card)

| Artifact | kind | sha256 |
|---|---|---|
| `oep-workbench-isolith-oep-x86_64.AppImage` | desktop-editor | `451c873fadb329a9bddfd8dfbada666e0fc5020273b797f881bb049e9af97ac8` |
| `isolith-oep-2027.1.0-amd64.deb` | desktop-bundle | `97873d46f7a9d9786a16a620ff75f6f81bd29553c3c5a4e09ec2726e540aea08` |

Both are genuine x86_64 ELF (`file`: ELF 64-bit LSB pie executable, x86-64),
built natively on the Garage VM (no qemu, no cross-compile).

## Build host: Garage x86_64 Linux VM

Provisioned on the Garage Hyper-V host (`allen@192.168.0.43`, Windows 11 Pro)
because the card's acceptance names "the Garage x86_64 Linux VM (192.168.0.43)"
as the verification target and the release was built for aarch64 host U1.

- Hyper-V VM `isolith-x64` (Gen 1), Ubuntu 24.04 cloud image, 8 GB RAM / 8 vCPU,
  60 GB VHD (Default Switch NAT).
- Reachable over SSH as `op@192.168.0.43:2222` (Windows host portproxy
  0.0.0.0:2222 -> 172.18.167.98:22). User `op`, NOPASSWD sudo, key auth.
- Rust toolchain 1.98.1 (matches `rust-toolchain.toml`); native x86_64.

## Build

On the VM (`~/.cargo/bin` on PATH), from the `dist/linux-x86-64` source:

- workbench: `cargo build --release -p oep-shell --example workbench`, then
  the release-engineering example->bin naming (`cp examples/workbench -> release/oep-workbench`
  per the release-era Cargo.toml / windows-cross-build.log precedent).
- CLI tools: `oep-batch-convert`, `oep-cgr2gltf`, `oep-cgr2step`, `oep-update-check`.
- `bash workstreams/release-engineering/packaging/build-appimage.sh oep-workbench`
  -> `oep-workbench-isolith-oep-x86_64.AppImage`.
- `OEP_VERSION=2027.1.0 OUT_DIR=/tmp/oep-dist bash .../build-deb.sh oep-workbench oep-batch-convert oep-cgr2gltf oep-cgr2step oep-update-check`
  -> `isolith-oep-2027.1.0-amd64.deb` (Version: 2027.1.0 in control).

## Acceptance on the Garage VM

Run native (x86_64) on `op@192.168.0.43:2222`:

1. `sha256sum -c SHA256SUMS` over the downloaded set (the committed
   `workstreams/release-engineering/proof/signed-release-2027.1.0/SHA256SUMS`)
   passes for all 7 assets including the two x86_64 ones.
2. `sudo dpkg -i isolith-oep-2027.1.0-amd64.deb` installs; `/usr/bin/oep-workbench --version`
   reports `2027.1.0`; `dpkg-query -W` reports `isolith-oep 2027.1.0`.
3. AppImage (FUSE-less): `--appimage-extract-and-run --version` reports
   `2027.1.0`; the `--appimage-extract-and-run` path is documented in the
   install guide. (Ubuntu 24.04 has no libfuse2 by default; the extract-and-run
   path is the accepted no-FUSE route.)
4. Editor workflow (the "workbench window opens and a file opens" check,
   headless): open sketch primitives, constrain (dof=0 solved), extrude,
   change a parameter (live recompute 32000 -> 48000 volume), render two
   frames, export STEP, re-import the STEP. Passed on the installed deb
   binary.
5. `oep --version` reports `2027.1.0` (operator CLI banner, same released
   binary family).

### Version banner (small source change, UI-H6A precedent)

Neither shipped binary previously implemented `--version`, so the acceptance
"`oep --version` reports the release" was unmet. Following the UI-H6A
precedent (which added `--version` to the isolith binary so packaged builds
can state their version), this card adds a `--version` / `-V` banner to
`crates/oep-shell/examples/workbench.rs` and `crates/oep-update/src/bin/oep.rs`.
The banner prints `oep-workbench {OEP_RELEASE_VERSION}` / `oep {OEP_RELEASE_VERSION}`
where `OEP_RELEASE_VERSION` is baked at build time by the packaging scripts
from `OEP_VERSION` (2027.1.0) and falls back to the crate version for
developer builds. The `build-appimage.sh` / `build-deb.sh` scripts set
`OEP_RELEASE_VERSION` when they build. No dependency added.

## Signing + manifests

Re-ran the release signing job on U1 (where the secrets live):

```
scripts/release/sign-release.sh --assets workstreams/release-engineering/proof/signed-release-2027.1.0 \
  --version 2027.1.0 \
  --mirror-url https://github.com/isolith-project/isolith/releases/download/v2027.1.0
```

Result: 7 artifacts in the manifest (3 prior desktop + 2 prior aux +
2 new x86_64), 8 signatures, freshly signed `SHA256SUMS` / `SHA256SUMS.sig` /
`RELEASE-MANIFEST.json` / `release-signatures.json` / `update.bundle.json`.

`scripts/release/verify-release.sh --assets <signed-out>` PASSes all signature
and checksum checks (exit 0), including the Ed25519 update.bundle verification.

## Repo changes (this card)

- `workstreams/release-engineering/proof/signed-release-2027.1.0/`: added the
  two x86_64 artifacts + `.sig`; regenerated `SHA256SUMS`, `SHA256SUMS.sig`,
  `RELEASE-MANIFEST.json` (7 artifacts), `release-signatures.json`,
  `update.bundle.json` (re-signed).
- `docs-site/downloads.json`: two new rows (linux-x86_64 AppImage,
  linux-amd64 .deb), updated update-feed sha (regenerated bundle).
- `docs-site/site.json`: linux x86_64 + amd64 in `distribution_claims`;
  `checksums` refreshed to the re-signed `RELEASE-MANIFEST.json` /
  `SHA256SUMS`.
- `docs-site/download.html`, `downloads.html`, `getting-started.html`:
  pages now list the x86_64 Linux packages and drop the "no x86_64 Linux"
  caveat.
- `workstreams/release-engineering/packaging/downloads-manifest.json`: two new
  rows with build+run proof notes.
- `workstreams/release-engineering/packaging.md`: Garage VM verification note.
- `workstreams/release-engineering/packaging/build-appimage.sh`,
  `build-deb.sh`: bake `OEP_RELEASE_VERSION` into the banner at build time.
- `crates/oep-shell/examples/workbench.rs`, `crates/oep-update/src/bin/oep.rs`:
  `--version`/`-V` banner.
- `tests/test_platform_claims.py`: assertion updates for the new x86_64 rows.

`tests/test_platform_claims.py`: DIST-PLATFORM-TRUTH acceptance PASS (5 suites).

## Verification targets covered

- Garage x86_64 Linux VM install+launch: PASS (all acceptance items 1-5 above).
- `sha256sum -c SHA256SUMS` on the downloaded set: PASS on the VM.
- Site lists x86_64 Linux with artifact names: PASS (download pages + site.json
  claims + data-driven DIST-PLATFORM-TRUTH gate).
- Signed set re-verification: PASS (`verify-release.sh` exit 0).

## Out of scope (unchanged)

macOS (separate card), ARM64 artifact rebuilds, Flatpak, and the browser
capture / PDM server.
