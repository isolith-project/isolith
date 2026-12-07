#!/usr/bin/env bash
# DIST-MACOS (owner decision, 2026-12-07: Option B + preview label) macOS
# preview builder for the `isolith` editor (crate oep-app) plus the workbench
# CLI, produced on an Apple-silicon apple-darwin host.
#
# Usage: bash packaging/macos/build-macos.sh [--out DIR]
#
# Runs ON macOS only (guards below). It builds the kernel-OFF editor and the
# interchange CLI, runs a bounded headless `--smoke`, assembles a canonical
# macOS Isolith.app bundle (Info.plist, MacOS/isolith + MacOS/oep-workbench,
# Resources with the brand icns, the bundled samples, and the license text),
# ad-hoc codesigns the bundle, then packages a .tar.gz named
#     isolith-<version>-arm64-macos-preview.tar.gz
# with INSTALL-MACOS.txt (the Gatekeeper override) and SHA256SUMS inside, and
# prints the real sha256 + size of the archive.
#
# The artifact name carries the PREVIEW qualifier on purpose (owner decision):
# this is a preview build, created on Apple-silicon CI, that has NOT yet been
# verified on a real Mac desktop. The download page and downloads.json must
# carry the same qualifier, and scripts/check-platform-claims.py FAILS if a
# macOS row loses it. Earning the qualifier off requires the first-run
# evidence in tracking issue #75 (macOS preview: confirm first run) - a code
# change alone is not enough.
#
# Signing reality (scoped by the card): NO Apple Developer Program, NO
# notarization. The bundle is ad-hoc codesigned (`codesign -s -`), which is
# enough for macOS to mark it as locally signed; the first-launch Gatekeeper
# override is documented in INSTALL-MACOS.txt (right-click Open, or
# `xattr -dr com.apple.quarantine`), in the same honest voice the Windows
# installer uses for SmartScreen. Checksums are published with the artifact.
#
# Reproducibility: the .tar.gz is NOT byte-identical across builds (embedded
# timestamps, ad-hoc signature); the script records the real sha256 of every
# build in the proof, following the AppImage precedent. Build-time network is
# used ONLY for the normal cargo dependency fetch; the shipped bundle never
# touches the network (the editor opens the bracket sample offline).

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"

OUT_DIR=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --out) OUT_DIR="${2:?--out needs a path}"; shift 2 ;;
    --help|-h) sed -n '1,30p' "$0" | sed -n 's/^# \{0,1\}//p'; exit 0 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done
OUT_DIR="${OUT_DIR:-$ROOT/dist/macos}"
OUT_DIR="$(cd "$OUT_DIR" 2>/dev/null && pwd || { mkdir -p "$OUT_DIR" && cd "$OUT_DIR" && pwd; })"

# --- macOS host guard -------------------------------------------------------
[ "$(uname -s)" = "Darwin" ] || { echo "FATAL: build-macos.sh must run on macOS (host is $(uname -s))" >&2; exit 2; }
MACH="$(uname -m)"
case "$MACH" in
  arm64) ART_ARCH="arm64" ;;
  x86_64) ART_ARCH="x86_64" ;;
  *) echo "unhandled macOS arch $MACH" >&2; exit 2 ;;
esac
# The preview lane targets Apple silicon first (arm64). An x86_64/universal
# build is out of scope for this card (owner decision).
[ "$ART_ARCH" = "arm64" ] || { echo "FATAL: preview lane builds arm64 only (host is $MACH)" >&2; exit 2; }

BIN=isolith
SRC_BIN="$ROOT/target/release/$BIN"
CLI_BIN=oep-workbench
SRC_CLI="$ROOT/target/release/$CLI_BIN"
PKG_VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml")"
[ -n "$PKG_VERSION" ] || { echo "cannot read workspace version" >&2; exit 1; }
VERSION="${OEP_VERSION:-$PKG_VERSION}"
export OEP_RELEASE_VERSION="${OEP_RELEASE_VERSION:-$VERSION}"

# --- release binaries (kernel-OFF editor + workbench CLI) -------------------
if [[ ! -x "$SRC_BIN" ]]; then
  echo "building $BIN (release, offline) ..." >&2
  (cd "$ROOT" && cargo build --release --offline -p oep-app) >&2
fi
if [[ ! -x "$SRC_CLI" ]]; then
  echo "building $CLI_BIN (release, offline) ..." >&2
  (cd "$ROOT" && cargo build --release --offline -p oep-shell --example workbench) >&2
  cp "$ROOT/target/release/examples/workbench" "$SRC_CLI"
fi
test -x "$SRC_BIN" || { echo "no release binary: $SRC_BIN" >&2; exit 1; }
test -x "$SRC_CLI" || { echo "no release binary: $SRC_CLI" >&2; exit 1; }

# --- what this build is (CI proves exactly this, nothing more) --------------
echo "== identity =="
"$SRC_BIN" --version
"$SRC_CLI" --version

echo "== smoke (bounded headless run; NOT a real-desktop first-run proof) =="
# Owner decision: the preview job runs --smoke. It proves the binary runs; it
# does NOT prove a window opened on a real Mac desktop - that gap is what the
# preview label and tracking issue #75 exist to state.
ISOLITH_SMOKE_OUT="$(ISOLITH_GPU=off "$SRC_BIN" --smoke 2>&1)" || {
  echo "FATAL: --smoke failed:" >&2; echo "$ISOLITH_SMOKE_OUT" >&2; exit 1; }
echo "$ISOLITH_SMOKE_OUT"
echo "$ISOLITH_SMOKE_OUT" | grep -q "isolith smoke:" || {
  echo "FATAL: --smoke did not print its smoke line" >&2; exit 1; }

# --- assemble the bundle ----------------------------------------------------
APP_DIR="$(mktemp -d)/Isolith.app"
rm -rf "$APP_DIR"
mkdir -p "$APP_DIR/Contents/MacOS" \
         "$APP_DIR/Contents/Resources/examples" \
         "$APP_DIR/Contents/Resources/licenses"

cp "$SRC_BIN" "$APP_DIR/Contents/MacOS/$BIN"
cp "$SRC_CLI" "$APP_DIR/Contents/MacOS/$CLI_BIN"

# Info.plist - the bundle contract (CFBundleExecutable = isolith).
cat > "$APP_DIR/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>Isolith</string>
  <key>CFBundleDisplayName</key>
  <string>Isolith</string>
  <key>CFBundleIdentifier</key>
  <string>org.isolith.editor</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundleExecutable</key>
  <string>${BIN}</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>LSMinimumSystemVersion</key>
  <string>11.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSHumanReadableCopyright</key>
  <string>Apache-2.0 / AGPL-3.0 see LICENSE files</string>
</dict>
</plist>
PLIST

# icon.icns from the hicolor 512px brand mark (macos-native sips+iconutil; a
# failure here is non-fatal - the bundle still runs, Finder just shows the
# default icon for a preview build).
ICON_PNG="$ROOT/packaging/appimage/icons/hicolor/512x512/apps/isolith.png"
ICONSET="$(mktemp -d)/Isolith.iconset"
mkdir -p "$ICONSET"
if command -v sips >/dev/null 2>&1 && command -v iconutil >/dev/null 2>&1 \
   && [ -f "$ICON_PNG" ]; then
  for SIZE in 16 32 128 256 512; do
    sips -z "$SIZE" "$SIZE" "$ICON_PNG" --out "$ICONSET/icon_${SIZE}x${SIZE}.png" >/dev/null 2>&1 || true
    sips -z "$((SIZE*2))" "$((SIZE*2))" "$ICON_PNG" --out "$ICONSET/icon_${SIZE}x${SIZE}@2x.png" >/dev/null 2>&1 || true
  done
  iconutil -c icns "$ICONSET" -o "$APP_DIR/Contents/Resources/isolith.icns" >/dev/null 2>&1 \
    && sed -i '' 's#</dict>#  <key>CFBundleIconFile</key>\n  <string>isolith</string>\n</dict>#' "$APP_DIR/Contents/Info.plist" || true
fi
rm -rf "$ICONSET"

# bundled sample documents (bracket on first launch; assembly + drawing exports)
cp -r "$ROOT/examples/." "$APP_DIR/Contents/Resources/examples/"
for LIC in LICENSE LICENSE-APACHE LICENSE-AGPL NOTICE; do
  [ -f "$ROOT/$LIC" ] && cp "$ROOT/$LIC" "$APP_DIR/Contents/Resources/licenses/$LIC"
done

# install notes (the Gatekeeper override; generated fresh, goes INSIDE the
# archive only - never written into the repo tree). The static, committed
# version of these notes lives at packaging/macos/INSTALL-MACOS.md.
NOTES_TMP="$(mktemp)"
cat > "$NOTES_TMP" <<NOTES
Isolith macOS preview - install and first run
=============================================

This is a PREVIEW build. It was compiled on Apple-silicon (arm64) CI and
ad-hoc code-signed. It has NOT yet been verified on a real Mac desktop.
Tracked by https://github.com/isolith-project/isolith/issues/75
(macOS preview: confirm first run). Until that issue carries a confirmed
first-run screenshot, everything here is a preview, not a shipped claim.

What is inside
--------------
  Isolith.app          the editor GUI plus the oep-workbench interchange CLI
  INSTALL-MACOS.txt    this file
  SHA256SUMS           checksums for the files in this archive

Verify before you run
---------------------
  shasum -a 256 -c SHA256SUMS
All files must report OK. If any line says FAILED, the file is not the file
the release signed - stop and re-download from the Isolith release page.

Install
-------
1. Double-click the archive to expand it (Finder) or:
     tar xzf isolith-<VERSION>-arm64-macos-preview.tar.gz
2. Copy Isolith.app to /Applications:
     mv Isolith.app /Applications/

First launch - Gatekeeper will warn (expected)
----------------------------------------------
The app is unsigned by Apple (no Developer ID, no notarization - paid
Apple Developer Program signing is out of scope for this release). macOS
Gatekeeper will block the first launch. That warning is expected for an
ad-hoc-signed preview. Do not weaken Gatekeeper globally; allow this one
file instead:

  - Right-click Isolith.app in Finder, choose Open, then Open in the dialog;
    or, from the terminal:
      xattr -dr com.apple.quarantine /Applications/Isolith.app

3. Launch Isolith. On first launch it starts its own local PDM on
   127.0.0.1 and opens a local vault - no prompts, no config file.
4. Open the bundled bracket sample:
     File > Open  then  /Applications/Isolith.app/Contents/Resources/examples/bracket/bracket.oepdoc
   (or launch from the terminal:
     /Applications/Isolith.app/Contents/MacOS/isolith )

Close the window; Isolith exits cleanly.

Checksum your download from the page before installing, exactly as with the
Windows SmartScreen flow.
NOTES
# version subst inside the shipped notes
sed -i '' "s/<VERSION>/${VERSION}/g" "$NOTES_TMP"
cp "$NOTES_TMP" "$APP_DIR/Contents/Resources/INSTALL-MACOS.txt"

# also ship the static, committed markdown version of the notes
[ -f "$ROOT/packaging/macos/INSTALL-MACOS.md" ] \
  && cp "$ROOT/packaging/macos/INSTALL-MACOS.md" "$APP_DIR/Contents/Resources/INSTALL-MACOS.md" || true

# --- ad-hoc codesign (no Developer ID; documented Gatekeeper override) ------
codesign --force --deep --sign - "$APP_DIR" >/dev/null 2>&1 || true
codesign --verify --deep "$APP_DIR" >/dev/null 2>&1 && echo "codesign: ad-hoc signature verified" \
  || echo "codesign: warning - ad-hoc signature did not verify (preview, documented override)"

# --- package ----------------------------------------------------------------
mkdir -p "$OUT_DIR"
ARTIFACT="isolith-$VERSION-$ART_ARCH-macos-preview.tar.gz"
rm -f "$OUT_DIR/$ARTIFACT"
STAGE="$(mktemp -d)"
cp -R "$APP_DIR" "$STAGE/Isolith.app"
cp "$NOTES_TMP" "$STAGE/INSTALL-MACOS.txt"
( cd "$STAGE" && shasum -a 256 Isolith.app/Contents/MacOS/* Isolith.app/Contents/Info.plist \
    > SHA256SUMS && tar cf - Isolith.app INSTALL-MACOS.txt SHA256SUMS \
    | gzip -9 > "$OUT_DIR/$ARTIFACT" )
rm -rf "$APP_DIR" "$STAGE" "$NOTES_TMP"

SHA="$(shasum -a 256 "$OUT_DIR/$ARTIFACT" | awk '{print $1}')"
SIZE="$(stat -f '%z' "$OUT_DIR/$ARTIFACT")"
echo "built: $OUT_DIR/$ARTIFACT"
echo "sha256=$SHA"
echo "size_bytes=$SIZE"
