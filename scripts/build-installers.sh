#!/usr/bin/env bash
# UI-H6a installer build driver (AppImage on this host, MSI on the Garage VM).
#
#   bash scripts/build-installers.sh             # AppImage + MSI (MSI needs Garage reachable)
#   bash scripts/build-installers.sh --appimage  # AppImage only
#   bash scripts/build-installers.sh --msi       # MSI only
#   bash scripts/build-installers.sh --selfcheck # CI-safe validation, NO build
#
# Decision (why a new script rather than extending install-rehearsal.sh):
# install-rehearsal.sh is the P10/P12 SERVICE install rehearsal contract
# (machine A/B over SSH, PDM/Viewer/P2P health checks); the installer lane
# here exists to PRODUCE and VALIDATE desktop artifacts. Two contracts, two
# scripts, one shared last-mile philosophy (build from clean, record health).
#
# The AppImage build fetches appimagetool at BUILD time only (cached under
# ~/.cache/isolith-appimagetool). Nothing the AppImage or the MSI ships
# touches the network at INSTALL time: the sample part is embedded in the
# binary (UI-H5), there is no post-install download step in either installer.
#
# Exit 0 iff every requested leg reports OK with no FAIL row.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

MODE="all"
SELFCHECK=false
while [[ $# -gt 0 ]]; do
  case "$1" in
    --appimage) MODE="appimage" ;;
    --msi) MODE="msi" ;;
    --selfcheck) SELFCHECK=true ;;
    --help|-h) sed -n '1,24p' "$0" | sed -n 's/^# \{0,1\}//p'; exit 0 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
  shift
done

PROOF="$ROOT/workstreams/modeler/ui/proof/UI-H6a"
mkdir -p "$PROOF/dist" "$PROOF/transcripts"

selfcheck() {
  local fail=0
  echo "== selfcheck: desktop entry =="
  desktop-file-validate packaging/appimage/isolith.desktop \
    && echo "  [ok] desktop-file-validate clean" \
    || { echo "  [FAIL] desktop-file-validate"; fail=1; }

  echo "== selfcheck: hicolor icons =="
  for SIZE in 64 128 256 512; do
    f="packaging/appimage/icons/hicolor/${SIZE}x${SIZE}/apps/isolith.png"
    if [ -s "$f" ] && file "$f" | grep -q "PNG image data"; then
      echo "  [ok] $f"
    else
      echo "  [FAIL] $f missing or not PNG"; fail=1
    fi
  done

  echo "== selfcheck: shell syntax =="
  for s in packaging/appimage/build-appimage.sh packaging/windows/build-msi.sh \
           packaging/appimage/generate-icons.py "$0"; do
    case "$s" in
      *.py) python3 -m py_compile "$s" && echo "  [ok] $s" || { echo "  [FAIL] $s"; fail=1; } ;;
      *) bash -n "$s" && echo "  [ok] $s" || { echo "  [FAIL] $s"; fail=1; } ;;
    esac
  done

  echo "== selfcheck: wix source well-formed =="
  python3 -c "import xml.dom.minidom,sys; xml.dom.minidom.parse('packaging/windows/isolith.wxs'); print('  [ok] isolith.wxs well-formed XML')" \
    || { echo "  [FAIL] isolith.wxs not well-formed"; fail=1; }

  echo "== selfcheck: license payloads exist =="
  for f in LICENSE LICENSE-APACHE LICENSE-AGPL NOTICE; do
    [ -s "$f" ] && echo "  [ok] $f" || { echo "  [FAIL] $f"; fail=1; }
  done

  if [ "$fail" -eq 0 ]; then echo "SELFCHECK_OK"; else echo "SELFCHECK_FAIL"; fi
  return "$fail"
}

if [ "$SELFCHECK" = true ]; then
  selfcheck
  exit $?
fi

if [ "$MODE" = "all" ] || [ "$MODE" = "appimage" ]; then
  echo "== building AppImage =="
  bash packaging/appimage/build-appimage.sh --out "$PROOF/dist"
fi

if [ "$MODE" = "all" ] || [ "$MODE" = "msi" ]; then
  echo "== building MSI on the Garage VM =="
  bash packaging/windows/build-msi.sh --out "$PROOF/dist"
fi

echo "BUILD_INSTALLERS_OK"
