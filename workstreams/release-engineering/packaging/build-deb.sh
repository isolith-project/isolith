#!/usr/bin/env bash
# Isolith OEP .deb builder (Linux desktop package, alternate path).
# Usage: bash workstreams/release-engineering/packaging/build-deb.sh <binary>...
#
# Builds a Debian .deb from release binaries in the workspace. Unlike the
# AppImage recipe (single-file, per-binary) this recipe packages the desktop
# download set as one installable package: the editor GUI (isolith) plus the
# CLI tools and the update checker, installed to /usr/bin.
#
# PKG-EDITOR-DESKTOP (issue #64): pass `isolith` among the binaries and this
# recipe installs the editor GUI, ships a real .desktop entry pointing at the
# EDITOR (Exec=isolith, not the CLI), and installs the hicolor icon set from
# packaging/appimage/icons so a window-launcher appears for the editor.
#
# Clean-room: only this repo's own release binaries + a generated
# control/desktop file/icon go in. No vendor assets.
#
# Determinism: the .deb archive embeds file mtimes, so two builds of the
# same commit are NOT byte-identical (reported honestly in the
# reproducible-build comparison). Content hashes of the payload binaries
# ARE stable.
#
# Requires: dpkg-deb (present on Ubuntu/Debian hosts).

set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
OUT="${OUT_DIR:-$PWD}"
VERSION="${OEP_VERSION:-0.1.0}"
PKG="isolith-oep"
ARCH="$(dpkg --print-architecture 2>/dev/null || uname -m)"

[ $# -gt 0 ] || { echo "usage: build-deb.sh <binary>..." >&2; exit 1; }

STAGE="$PWD/.deb-stage"
rm -rf "$STAGE"
mkdir -p "$STAGE/DEBIAN" "$STAGE/usr/bin" \
         "$STAGE/usr/share/applications" \
         "$STAGE/usr/share/icons/hicolor/256x256/apps"

# --- control file -------------------------------------------------------
CONTROL_SIZE_ALL="$(du -sk "$STAGE/usr" 2>/dev/null | cut -f1)"
cat > "$STAGE/DEBIAN/control" <<EOF
Package: ${PKG}
Version: ${VERSION}
Section: engineering
Priority: optional
Architecture: ${ARCH}
Maintainer: Isolith contributors <isolith@localhost>
Description: Isolith Open Engineering Platform desktop tools
 The OEP editor GUI (isolith) plus interchange CLI tools and the advisory
 update checker. Geometry interchange for CGR/3DXML/STEP with a
 sketch-driven editor and a canonical oep-geo document model.
EOF

# --- payload binaries ---------------------------------------------------
# UPDATE-CHANNEL (decision #20): ISOLITH_PUBLIC_BUILD=1 bakes the default remote
# update source into the shipped binaries (public channel); private/air-gapped
# builds omit it and stay Off.
PUBLIC_FEATURES=""
if [ "${ISOLITH_PUBLIC_BUILD:-0}" = "1" ]; then
  PUBLIC_FEATURES="--features oep-update/public-default-source"
fi
# DIST-LINUX-X86_64: bake the release version banner so `oep-workbench --version`
# reports the same release the .deb names (OEP_VERSION).
RELEASE_ENV=""
if [ -n "${OEP_RELEASE_VERSION:-}" ]; then
  RELEASE_ENV="OEP_RELEASE_VERSION=$OEP_RELEASE_VERSION"
elif [ -n "${OEP_VERSION:-}" ]; then
  RELEASE_ENV="OEP_RELEASE_VERSION=$OEP_VERSION"
fi

HAS_EDITOR=0
for BIN in "$@"; do
  if [ "$BIN" = "isolith" ]; then HAS_EDITOR=1; fi
  SRC="$REPO/target/release/$BIN"
  if [ ! -x "$SRC" ]; then
    echo "building $BIN (release) ..." >&2
    if [ "$BIN" = "oep-workbench" ]; then
      (cd "$REPO" && env $RELEASE_ENV cargo build --release --offline -p oep-shell --example workbench) >&2
      mkdir -p "$REPO/target/release"
      cp "$REPO/target/release/examples/workbench" "$SRC"
    elif [ "$BIN" = "isolith" ]; then
      # PKG-PUBLISH: the packaged editor must report the same calendar
      # release string the .deb names, so bake OEP_RELEASE_VERSION here too
      # (mirrors the workbench/`oep` banner mechanism).
      (cd "$REPO" && env $RELEASE_ENV cargo build --release --offline --bin "isolith" $PUBLIC_FEATURES) >&2
    else
      (cd "$REPO" && env $RELEASE_ENV cargo build --release --offline --bin "$BIN" $PUBLIC_FEATURES) >&2
    fi
  fi
  test -x "$SRC" || { echo "no release binary: $SRC" >&2; exit 1; }
  cp "$SRC" "$STAGE/usr/bin/$BIN"
done

# keep a stable shell alias too (ensure oep-workbench is present even when the
# caller did not name it among the payload binaries)
if ! printf '%s\n' "$@" | grep -qx oep-workbench; then
  SRC_CLI="$REPO/target/release/oep-workbench"
  if [ ! -x "$SRC_CLI" ]; then
    (cd "$REPO" && cargo build --release --offline -p oep-shell --example workbench) >&2
    mkdir -p "$REPO/target/release"
    cp "$REPO/target/release/examples/workbench" "$SRC_CLI"
  fi
  cp "$SRC_CLI" "$STAGE/usr/bin/oep-workbench" 2>/dev/null || true
fi

# --- desktop entry ------------------------------------------------------
# PKG-EDITOR-DESKTOP: when the editor is present the entry points at the
# editor GUI. Otherwise fall back to the old oep-workbench shell label.
if [ "$HAS_EDITOR" = "1" ]; then
  # Reuse the committed editor .desktop (Name/Icon/Exec already correct).
  if [ -f "$REPO/packaging/appimage/isolith.desktop" ]; then
    cp "$REPO/packaging/appimage/isolith.desktop" "$STAGE/usr/share/applications/isolith.desktop"
    # PKG-PUBLISH: substitute the calendar release string so the shipped
    # .desktop WM class agrees with the tag/ProductVersion/--version.
    sed -i "s/@VERSION@/$VERSION/g" "$STAGE/usr/share/applications/isolith.desktop"
  else
cat > "$STAGE/usr/share/applications/isolith.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Isolith
Comment=Parametric CAD modeler and 3D drawing editor
Exec=isolith
Icon=isolith
Categories=Graphics;Engineering;
Terminal=false
EOF
  fi
else
cat > "$STAGE/usr/share/applications/isolith-oep.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Isolith OEP
Comment=Isolith Open Engineering Platform - editor shell
Exec=oep-workbench
Icon=isolith-oep
Terminal=false
Categories=Engineering;Graphics;Office;
StartupNotify=true
EOF
fi

# --- icon: self-contained generated PNG (same as the AppImage recipe) ----
if [ "$HAS_EDITOR" = "1" ]; then
  # Install the committed brand hicolor set (editor icon), so Icon=isolith resolves.
  for SIZE in 64 128 256 512; do
    ICON_SRC="$REPO/packaging/appimage/icons/hicolor/${SIZE}x${SIZE}/apps/isolith.png"
    if [ -f "$ICON_SRC" ]; then
      mkdir -p "$STAGE/usr/share/icons/hicolor/${SIZE}x${SIZE}/apps"
      cp "$ICON_SRC" "$STAGE/usr/share/icons/hicolor/${SIZE}x${SIZE}/apps/isolith.png"
    fi
  done
  if ! find "$STAGE/usr/share/icons/hicolor" -name 'isolith.png' | grep -q .; then
    python3 - "$STAGE/usr/share/icons/hicolor/256x256/apps/isolith.png" <<'PY'
import sys
from PIL import Image, ImageDraw
img = Image.new("RGBA", (256, 256), (0, 0, 0, 0))
d = ImageDraw.Draw(img)
d.rounded_rectangle([0, 0, 255, 255], radius=40, fill=(26, 43, 69, 255))
d.line([(56, 192), (128, 56), (200, 192)], fill=(127, 180, 255, 255), width=12, joint="curve")
d.line([(88, 156), (168, 156)], fill=(159, 227, 194, 255), width=12)
d.ellipse([121, 103, 135, 117], fill=(255, 224, 138, 255))
img.save(sys.argv[1])
PY
  fi
else
python3 - "$STAGE/usr/share/icons/hicolor/256x256/apps/isolith-oep.png" <<'PY'
import sys
from PIL import Image, ImageDraw
img = Image.new("RGBA", (256, 256), (0, 0, 0, 0))
d = ImageDraw.Draw(img)
d.rounded_rectangle([0, 0, 255, 255], radius=40, fill=(26, 43, 69, 255))
d.line([(56, 192), (128, 56), (200, 192)], fill=(127, 180, 255, 255), width=12, joint="curve")
d.line([(88, 156), (168, 156)], fill=(159, 227, 194, 255), width=12)
d.ellipse([121, 103, 135, 117], fill=(255, 224, 138, 255))
img.save(sys.argv[1])
PY
fi

# --- build the archive ---------------------------------------------------
REPLACING_SIZE="$(du -sk "$STAGE" | cut -f1)"
sed -i "s/^Installed-Size:.*/Installed-Size: ${REPLACING_SIZE}/" "$STAGE/DEBIAN/control"
mkdir -p "$OUT"
DEB="$OUT/isolith-oep-${VERSION}-${ARCH}.deb"
rm -f "$DEB"
chmod -R u+rw  "$STAGE"
dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null
rm -rf "$STAGE"

echo "$DEB"
sha256sum "$DEB"
