---
title: Isolith macOS Desktop Build Decision (arm64-first)
decision: ship-macos-desktop-build-or-not
version: 1.0.1
date: 2026-12-07
status: Ratified
owner: Isolith release lane (P12 release train)
applies_to: every future Isolith desktop release matrix decision; the download page (docs-site) platform claims; packaging lanes (packaging/appimage, packaging/windows, and packaging/macos)
supersedes: the 2027.1.0 stance in workstreams/release-engineering/packaging/macos-cli.md, which documented a source build and shipped no Apple artifact (kept as the historical record)
---

# Isolith macOS Desktop Build Decision (arm64-first)

## 1. The question

Does Isolith ship a macOS desktop build, and at what cost? The 2027.1.0
release matrix is Windows x86_64 (MSI), Linux aarch64/x86_64 (AppImage), and
Linux arm64/amd64 (.deb). The download page made — and then retracted — a
macOS claim: DIST-PLATFORM-TRUTH removed the unbacked claim (PR #61) and the
checker now refuses the literal string "macOS" in any public page until a
macOS artifact exists. This record is the product decision that unblocks the
claim honestly, either toward a shipped Apple artifact or toward a deliberate
and documented "no macOS desktop build" position.

A large share of mechanical engineering students and a real share of small
shops run Apple silicon. That is the demand-side argument for shipping. This
record measures what shipping actually costs on the supply side.

## 2. The code-side port is cheap (measured 2026-12-07)

The desktop artifact Isolith ships is the `oep-app` editor. Three measured
facts bound the porting cost:

- **No platform-specific code in the editor.** `crates/oep-app/src` and
  `crates/oep-shell/src` contain zero `target_os`/`darwin`/`macos`/`apple`/
  `objc`/`appkit` references. No AppKit code exists to port or fix. The GUI
  is eframe/egui 0.37 (workspace pin), a cross-platform stack whose macOS
  targets (winit windowing, wgpu/Metal renderer) are maintained upstream.
- **The shipped editor is kernel-OFF by decision.** PKG-EDITOR-DESKTOP
  (2026-12-07) documented that the installers package `oep-app` with the OCC
  kernel feature OFF (no OCCT linkage), so the workspace builds with no C++
  /OCCT toolchain. The Open CASCADE binding (`oep-engine-occ`, OCCT 8.0.1 via
  `build-engine`/`kernel` feature) is acceptance-only and is not part of the
  shipped artifact. A macOS artifact would therefore carry the same kernel-OFF
  editor parity as the Windows and Linux installers — a macOS build does not
  require porting OCCT.
- **Cross-target `cargo check --target aarch64-apple-darwin` fails only at
  the native C dependency.** The compile stops in `aws-lc-sys` (pulled via
  `oep-app` → `oep-pdm` → `axum-server` → `rustls` → `aws-lc-rs`);
  `aws-lc-sys` compiles ARM assembly with Apple flags
  (`-arch arm64 -mmacosx-version-min=11.0`) that only Apple clang accepts.
  That is a toolchain gap, not a code gap: with an Apple clang/linker/SDK on
  the host the workspace is expected to build. Nothing in Isolith's own Rust
  code blocks the target.

Conclusion: the code is portable to macOS arm64 at near-zero source cost. The
entire question is the build-and-verify host.

## 3. No macOS build environment is reachable today (measured 2026-12-07)

- **No Mac on the LAN.** The reachable machine set is Linux/Windows only:
  U1/GB-10 (aarch64 Linux), Garage Windows VM and x86_64 Linux VM (the boxes
  the MSI, AppImage, and .deb were built and verified on), the NAS, and the
  laptop. No macOS host appears in ssh config, neighbor tables, or the
  machine inventory.
- **No macOS CI runner.** Every GitHub workflow in `.github/workflows/`
  runs on `ubuntu-latest`; there is no macOS job and no self-hosted Apple
  runner.
- **Cross-compiling from this host is not a ship path.** macOS-cli.md
  (2027.1.0 packaging card) already rejected osxcross/SDK tooling on the
  grounds that it "could not be run on a Mac to verify" and shipping that
  artifact "would imply support that was not exercised." That conclusion
  stands: an artifact that has never been executed on macOS cannot be the
  basis of a public download claim in this program's doctrine, which verifies
  every claim (a real window opening on the target — see the Windows/Linux
  smoke drives on the Garage boxes).

## 4. Options

### A. One Apple-silicon Mac as a build/verify host (recommended)

Stand up a low-end Apple silicon machine (Mac mini class is enough for the
kernel-OFF editor, which today builds in minutes) reachable over SSH, the way
the Garage Windows box and Linux VM are used for the other two platforms.

- Cost: one-time hardware (~USD 500–800 for a used M1/M2-class Mac mini);
  zero recurring cost; no Apple Developer Program needed for unsigned or
  ad-hoc builds. Builds are native, fast, and repeatable on the same class of
  machine users run.
- Verification: satisfies the program's proof standard — build the artifact
  on the Mac, open a real window on its interactive session (the same
  drive/log the Windows and Linux smokes used), capture a first-run
  screenshot, hash the artifact from the machine that produced it.
- Risk: hardware procurement lead time; a Mac must be bought or borrowed.
  Signing remains unsigned/ad-hoc with a documented Gatekeeper override (see
  section 5) until notarization is decided separately (out of scope).

### B. GitHub Actions hosted macOS runner

Add a `macos-latest` (arm64) job to the release workflow.

- Cost: **$0 recurring.** This repository is public (GitHub API `private:
  false`), and GitHub Actions is free on standard runners for public
  repositories, macOS included, with no minute multiplier. The 10x multiplier
  applies only to private repositories drawing down the 2,000-minute monthly
  quota. Hosted macOS is therefore not a subscription and does not conflict
  with the no-subscription posture.
- Verification: can build natively, run `--smoke`, and unit-test on Apple
  silicon with zero local hardware. A real interactive first-run window plus
  screenshot from a headless runner is weaker (no interactive display by
  default), which undermines the first-run proof standard the other two
  platforms meet with a live desktop session. That is the surviving objection
  to B: not money, but **proof quality on first run** - so the owner chose B
  with the **preview label** (section 6/7) instead of claiming full parity it
  cannot yet prove.
- Risk: no recurring cost; the first-run window proof is weaker, which the
  preview qualifier states until tracking issue #75 records a confirmed run on
  a real Mac.

### C. Cross-compile from Linux (osxcross + Apple SDK)

- Cost: one-time toolchain standing (~a day), plus Apple SDK licensing
  handling. No hardware.
- Verification: none — the artifact cannot be executed or screenshotted this
  host; the previous card already ruled this out as implying unexercised
  support. Highest latent risk: a shippable-looking artifact nobody has ever
  run. **Rejected.**

### D. No macOS desktop artifact (keep the honest source-build doc)

Keep the current 2027.1.0 posture: source build documented in macos-cli.md,
no macOS artifact, download page refuses the claim.

- Cost: zero; no risk to the claims checker.
- Cost of choosing it: Apple-silicon students and small shops cannot download
  a desktop build; Isolith's Windows/Linux-only story stands until a decision
  flips it. This is a real product-position cost, measured in the demand the
  card opens with.

## 5. Signing and Gatekeeper reality (for whichever build option ships)

- No paid notarization in scope (Apple Developer Program out of scope).
- An unsigned or ad-hoc-signed build ships with a documented Gatekeeper
  override in the install notes: first-launch right-click → Open (or the
  one-line `xattr -dr com.apple.quarantine`), in the same honest voice the
  Windows installer uses for SmartScreen ("check the checksum, then allow").
  Nothing about signing changes the decision in section 4; unsigned macOS
  artifacts are publishable when the override is documented, exactly as
  unsigned Windows artifacts already are.

## 6. Decision and recommendation

**Decided 2026-12-07 by the program owner: Option B with the preview label.**
Do not buy hardware (A), do not cross-compile (C, remains rejected), do not
defer (D). The repo is public, so hosted macOS runners cost nothing; the
surviving trade is proof quality, and the preview label states it rather than
hiding it.

- A `macos-latest` (arm64) build lane is added to the release workflow
  (`.github/workflows/macos-preview.yaml` + `packaging/macos/build-macos.sh`).
  The job builds, runs the unit tests, and runs `--smoke` on Apple silicon. It
  does NOT claim a window opened on a real Mac desktop.
- The artifact ships as a **preview**: the artifact name, the release notes,
  `downloads.json` and `download.html` all carry the same "preview" qualifier,
  and `scripts/check-platform-claims.py` FAILS if a macOS row loses it (so the
  qualifier cannot be removed by an unproven code change - only by the
  evidence in section 7). The macOS preview is one first-run confirmation away
  from the same verify-before-claim standard the Windows and Linux installers
  already meet.
- Option A (one Apple-silicon Mac as a permanent build/verify host) remains
  the recommended upgrade path if macOS ever becomes a first-class supported
  platform: it is the only option that meets the verified-first-run proof
  standard directly, at one-time hardware cost, and it mirrors how the other
  installers are built and proven. Today the hosted lane plus the preview
  label is the honest minimum that lets the download page tell the truth again.

## 7. What changes when this is decided

- **Ship (A/B) — this record, 1.0.1:** `packaging/macos/build-macos.sh`
  (arm64 kernel-OFF editor + workbench CLI, bundled samples, ad-hoc
  codesigned) and `.github/workflows/macos-preview.yaml` (macos-latest arm64
  job: build + unit tests + `--smoke`; attaches the preview bundle to the
  release on tag push / dispatch). The artifact name, release notes,
  `downloads.json` and `download.html` all carry the "preview" qualifier, and
  the checker now FAILS if a macOS row loses it.
- **Earned removal of the preview qualifier (how "macOS" fully graduates).**
  The preview label is removed ONLY when tracking issue #75
  (https://github.com/isolith-project/isolith/issues/75, "macOS preview:
  confirm first run") carries a confirmed run on a real Mac: a screenshot of
  the bracket sample open in the editor on Apple silicon, plus the macOS
  version, the chip, and a clean close. At that point the maintainer
  (evidence-backed): renames the artifact without "-preview", updates the
  release notes / `downloads.json` / `download.html`, updates this record, and
  drops `MACOS_PREVIEW_QUALIFIER` rules. A code change alone never removes the
  qualifier, because the checker enforces it.
- **Defer (D):** not taken 2026-12-07. Would have meant no new files and
  macos-cli.md remaining the documented source-build story.

## Version history

- 1.0.1 (2026-12-07): Ratified - Option B with the preview label. Corrects
  the Option B cost line (hosted macOS on standard runners is free for public
  repos; the 10x multiplier is private-repo only; the surviving objection is
  proof quality on first run, not money), records the decision in section 6,
  and adds the earned-removal path (real-Mac first run in issue #75) in
  section 7. The macOS artifact ships as a preview until then.
- 1.0.0 (2026-12-07): first record. Measures the code-side port (kernel-OFF,
  zero platform-specific code, cross-check stops at aws-lc-sys), the absence
  of any reachable macOS build/verify host, prices four options, recommends
  a one-time Apple-silicon host (A) over paid CI (B), cross-compile (C,
  rejected), or deferral (D).
