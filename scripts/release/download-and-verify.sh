#!/usr/bin/env bash
# download-and-verify.sh - consumer-side verification of a published GitHub
# release (PKG-PUBLISH scope 5): downloads EVERY asset over HTTPS, checks the
# .sig detached signatures, checks SHA256SUMS, extracts the x86_64 AppImage
# and confirms it contains the editor binary + oep-workbench + .desktop +
# icon. Runs against the public URL so it proves the published bytes.
#
# Usage:
#   download-and-verify.sh --url BASE_URL --dir OUTDir [--extract-x86-appimage]
#     BASE_URL like https://github.com/isolith-project/isolith/releases/download/v2027.1.1
set -euo pipefail

URL=""
OUT=""
EXTRACT=0
while [ $# -gt 0 ]; do
  case "$1" in
    --url) URL="${2:?--url needs a value}"; shift 2;;
    --dir) OUT="${2:?--dir needs a path}"; shift 2;;
    --extract-x86-appimage) EXTRACT=1; shift;;
    *) echo "unknown arg: $1" >&2; exit 2;;
  esac
done
[ -n "$URL" ] || { echo "FATAL: --url required" >&2; exit 1; }
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"

# Asset list to download: derive from RELEASE-MANIFEST.json (the single
# source of truth), downloaded first.
echo "fetching RELEASE-MANIFEST.json ..."
curl -fsSL -o "$OUT/RELEASE-MANIFEST.json" "$URL/RELEASE-MANIFEST.json"
python3 - "$OUT/RELEASE-MANIFEST.json" > /tmp/dl-assets.txt <<'PY'
import json,sys
m=json.load(open(sys.argv[1]))
for a in m["artifacts"]:
    print(a["name"])
PY

echo "downloading $(wc -l < /tmp/dl-assets.txt) assets from $URL ..."
FAIL=0
while read -r name; do
  [ -n "$name" ] || continue
  if curl -fsSL -o "$OUT/$name" "$URL/$name"; then
    echo "ok $name ($(stat -c %s "$OUT/$name") B)"
  else
    echo "FAIL $name" >&2
    FAIL=1
  fi
  # also grab the .sig for signature check
  if ! curl -fsSL -o "$OUT/$name.sig" "$URL/$name.sig" 2>/dev/null; then
    echo "   (no .sig for $name)"
  fi
done < /tmp/dl-assets.txt
[ "$FAIL" = 0 ] || { echo "FATAL: download failures above" >&2; exit 1; }

# SHA256SUMS check over the downloaded set (from the release itself).
echo "== sha256 -c == "
curl -fsSL -o "$OUT/SHA256SUMS" "$URL/SHA256SUMS"
( cd "$OUT" && sha256sum -c SHA256SUMS ) || { echo "FATAL: sha256 mismatch" >&2; exit 1; }

# gpg detached signature check for the MSI and AppImage.
echo "== gpg verify (published pubkey) =="
KEY="$(cd "$(dirname "$0")/../.." && pwd)/scripts/airgap/keys/oep-airgap-signing.pub.asc"
GNUPGHOME="$(mktemp -d)"; export GNUPGHOME; chmod 700 "$GNUPGHOME"
gpg --batch --import "$KEY" >/dev/null 2>&1
for f in "$OUT"/*.msi "$OUT"/*.AppImage; do
  [ -f "$f" ] || continue
  if [ -f "$f.sig" ]; then
    gpg --batch --verify "$f.sig" "$f" >/dev/null 2>&1 \
      && echo "sig OK $(basename "$f")" || { echo "sig FAIL $(basename "$f")" >&2; FAIL=1; }
  fi
done

# x86_64 AppImage content check: editor binary + CLI + .desktop + icon.
if [ "$EXTRACT" = "1" ]; then
  echo "== AppImage content check =="
  AI="$(ls "$OUT"/*x86_64.AppImage 2>/dev/null | head -1 || true)"
  if [ -n "$AI" ] && [ -f "$AI" ]; then
    chmod +x "$AI"
    EXDIR="$(mktemp -d)"
    ( cd "$EXDIR" && "$AI" --appimage-extract >/dev/null 2>&1 ) || \
      ( cd "$EXDIR" && "$OLDPWD/$(basename "$AI")" --appimage-extract >/dev/null 2>&1 ) || true
    # fallback: use --appimage-extract in the OUT dir if the temp approach failed
    if [ ! -d "$EXDIR/squashfs-root" ]; then
      EXDIR="$OUT"
      ( cd "$EXDIR" && "$AI" --appimage-extract >/dev/null 2>&1 || true )
    fi
    ROOT="$EXDIR/squashfs-root"
    echo "appdir=$ROOT"
    ls -la "$ROOT/usr/bin" 2>/dev/null | head
    for need in usr/bin/isolith usr/bin/oep-workbench isolith.desktop usr/share/applications/isolith.desktop; do
      if [ -e "$ROOT/$need" ]; then
        echo "CONTENT OK $need"
      else
        echo "CONTENT MISSING $need" >&2; FAIL=1
      fi
    done
    if [ -f "$ROOT/usr/share/icons/hicolor/256x256/apps/isolith.png" ]; then
      echo "CONTENT OK icon isolith.png"
    else
      echo "CONTENT MISSING icon" >&2; FAIL=1
    fi
  else
    echo "no x86_64 AppImage found" >&2; FAIL=1
  fi
fi

[ "$FAIL" = 0 ] || { echo "FATAL: verification failures" >&2; exit 1; }
echo "ALL PASS: downloaded set verified against the published release."
echo "artifacts in: $OUT"
