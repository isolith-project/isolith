#!/usr/bin/env bash
# UI-H6a AppImage builder (Linux desktop package for the `isolith` editor).
#
# Usage: bash packaging/appimage/build-appimage.sh [--out DIR]
#
# Builds a single-file Linux AppImage from the `isolith` release binary
# (crate oep-app) with a valid freedesktop .desktop entry and a hicolor icon
# set sourced from the brand mark (assets/brand/logo). The host architecture
# decides the appimagetool variant AND the artifact name: this host is
# aarch64 (NVIDIA Grace), so it produces isolith-<version>-aarch64.AppImage
# (an x86_64 AppImage needs an x86_64 builder: appimagetool-x86_64 plus an
# x86_64 linux release binary, neither present here).
#
# Reproducibility: AppImage output is NOT byte-identical across builds
# (embedded timestamps, see workstreams/release-engineering/proof/desktop-
# 2027.1.0/2027.1.0-desktop-installers.md section 7); this script records the
# real sha256 of each build in the proof. Build-time network is used ONLY to
# fetch appimagetool (cached under ~/.cache/isolith-appimagetool); the
# shipped AppImage itself never touches the network at install time (the
# binary opens the sample part offline, no post-install download step).
#
# The AppDir layout is the AppImageKit contract: an AppRun launcher, a
# <name>.desktop entry at the AppDir root (appimagetool discovers it from
# there), a hicolor icon tree under usr/share/icons, and the release binary
# under usr/bin. Uses --appimage-extract-and-run because this host is
# FUSE-less (same convention as the P12-T04 build-appimage.sh lane).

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
OUT_DIR="${OUT_DIR:-$ROOT/workstreams/modeler/ui/proof/UI-H6a/dist}"
OUT_DIR="$(cd "$OUT_DIR" 2>/dev/null && pwd || { mkdir -p "$OUT_DIR" && cd "$OUT_DIR" && pwd; })"

BIN=isolith
SRC_BIN="$ROOT/target/release/$BIN"
# PKG-EDITOR-DESKTOP (issue #64): the interchange CLI ships alongside the
# editor in the same AppDir (usr/bin/oep-workbench), so the AppImage's
# installer manifest carries both binaries. AppRun and the .desktop entry
# exec the editor; the CLI stays callable from the mounted AppDir.
CLI_BIN=oep-workbench
SRC_CLI="$ROOT/target/release/$CLI_BIN"
PKG_VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml")"
[ -n "$PKG_VERSION" ] || { echo "cannot read workspace version" >&2; exit 1; }
# OEP_VERSION is the calendar release-train string (e.g. 2027.1.1) that a
# release names its files with. It defaults to the crate version for developer
# builds, and IS the value baked into the AppImage file name + the editor/CLI
# --version banners at release time (PKG-PUBLISH reconciliation).
VERSION="${OEP_VERSION:-$PKG_VERSION}"
export OEP_RELEASE_VERSION="${OEP_RELEASE_VERSION:-$VERSION}"

# --- resolve the release binary -------------------------------------------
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

HOST_ARCH="$(uname -m)"
case "$HOST_ARCH" in
  aarch64|arm64) AIT_ARCH=aarch64 ;;
  x86_64|amd64)  AIT_ARCH=x86_64 ;;
  *) echo "unhandled host arch $HOST_ARCH" >&2; exit 2 ;;
esac

# --- appimagetool (build-time fetch only; cached) --------------------------
AIT="$HOME/.cache/isolith-appimagetool/appimagetool-$AIT_ARCH.AppImage"
if [[ ! -x "$AIT" ]]; then
  mkdir -p "$(dirname "$AIT")"
  echo "fetching appimagetool ($AIT_ARCH) ..." >&2
  curl -fL -o "$AIT" \
    "https://github.com/AppImage/AppImageKit/releases/download/continuous/appimagetool-$AIT_ARCH.AppImage"
  chmod +x "$AIT"
fi

APP="$(mktemp -d)/Isolith.AppDir"
rm -rf "$APP"
mkdir -p "$APP/usr/bin" \
         "$APP/usr/share/applications" \
         "$APP/usr/share/licenses/isolith" \
         "$APP/usr/share/icons/hicolor"

# --- payload ----------------------------------------------------------------
cp "$SRC_BIN" "$APP/usr/bin/$BIN"
cp "$SRC_CLI" "$APP/usr/bin/$CLI_BIN"
cp "$ROOT/packaging/appimage/AppRun" "$APP/AppRun"
chmod +x "$APP/AppRun"
cp "$ROOT/packaging/appimage/isolith.desktop" "$APP/$BIN.desktop"
cp "$ROOT/packaging/appimage/isolith.desktop" "$APP/usr/share/applications/isolith.desktop"
# The three bundled sample documents (see examples/README.md) ship with the
# AppImage so a fresh install shows them on disk: the bracket part, the
# two-part assembly with mates, and the drawing exports.
mkdir -p "$APP/usr/share/isolith/examples"
cp -r "$ROOT/examples/." "$APP/usr/share/isolith/examples/"
# Substitute the calendar release string into the shipped .desktop so its WM
# class carries the same version as the tag/manifest (PKG-PUBLISH).
sed -i "s/@VERSION@/$VERSION/g" "$APP/$BIN.desktop" "$APP/usr/share/applications/isolith.desktop"
for LIC in LICENSE LICENSE-APACHE LICENSE-AGPL NOTICE; do
  cp "$ROOT/$LIC" "$APP/usr/share/licenses/isolith/$LIC"
done
for SIZE in 64 128 256 512; do
  ICON_SRC="$ROOT/packaging/appimage/icons/hicolor/${SIZE}x${SIZE}/apps/isolith.png"
  mkdir -p "$APP/usr/share/icons/hicolor/${SIZE}x${SIZE}/apps"
  cp "$ICON_SRC" "$APP/usr/share/icons/hicolor/${SIZE}x${SIZE}/apps/isolith.png"
done
# Root icon for appimagetool discovery and for .DirIcon
cp "$ROOT/packaging/appimage/icons/hicolor/256x256/apps/isolith.png" "$APP/isolith.png"
cp "$APP/isolith.png" "$APP/.DirIcon"

# --- package ----------------------------------------------------------------
mkdir -p "$OUT_DIR"
ARTIFACT="isolith-$VERSION-$HOST_ARCH.AppImage"
rm -f "$OUT_DIR/$ARTIFACT"
echo "building $ARTIFACT ..." >&2
"$AIT" --appimage-extract-and-run "$APP" "$OUT_DIR/$ARTIFACT" >&2
rm -rf "$APP"

echo "built: $OUT_DIR/$ARTIFACT"
sha256sum "$OUT_DIR/$ARTIFACT"
stat -c 'size_bytes=%s' "$OUT_DIR/$ARTIFACT"
