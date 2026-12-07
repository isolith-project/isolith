#!/usr/bin/env bash
# UI-H6a Windows MSI builder (WiX 3 on the Garage VM over SSH).
#
# Usage: bash packaging/windows/build-msi.sh [--out DIR] [--host user@host]
#
# The card's rule: if the Windows builder (Garage VM, 192.168.0.43) is
# reachable over SSH, build the MSI there with the REAL engine and record
# real output; never fake it. This script:
#
#   1. Cross-compiles isolith.exe to x86_64-pc-windows-gnu on this host
#      (mingw link chain; the release binary is offline-capable, no vendored
#      or downloaded runtime, no post-install download step).
#   2. Stages the exe, LICENSE.txt and the committed isolith.wxs.
#   3. Pushes the stage to the Windows box and runs WiX 3 candle + light
#      there (C:\wix3, the same WiX 3 zip used for the Casegraph MSIs).
#   4. Computes Get-FileHash on the box (what a customer would receive),
#      copies the MSI back, and asserts the box hash equals the local hash.
#
# The .wxs is the committed recipe (cargo-wix-compatible WiX 3 source); the
# two defines candle needs are passed here:
#   candle -dProductVersion=<ver> -dPackagingDir=<stage dir>
#
# Build-time network only for the cross toolchain (already installed); the
# MSI payload itself has no network dependency at install time.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"

OUT_DIR=""
REMOTE="allen@192.168.0.43"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --out) OUT_DIR="${2:?--out needs a path}"; shift 2 ;;
    --host) REMOTE="${2:?--host needs user@host}"; shift 2 ;;
    --help|-h) sed -n '1,32p' "$0" | sed -n 's/^# \{0,1\}//p'; exit 0 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done
OUT_DIR="${OUT_DIR:-$ROOT/workstreams/modeler/ui/proof/UI-H6a/dist}"
mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"

TRIPLE=x86_64-pc-windows-gnu
CRATE_VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml")"
# OEP_VERSION is the calendar release-train string (e.g. 2027.1.1) that a
# release names its files with. It defaults to the crate version for developer
# builds, and IS the value baked into the MSI ProductVersion + the editor/CLI
# --version banners at release time (PKG-PUBLISH version reconciliation).
VERSION="${OEP_VERSION:-$CRATE_VERSION}"
[ -n "$VERSION" ] || { echo "cannot read workspace version" >&2; exit 1; }

# Windows Installer bounds ProductVersion major < 256 (candle CNDL0242), so a
# calendar major like 2027 cannot be the literal ProductVersion. We project the
# calendar string onto a valid numeric tuple for the MSI's upgrade-key field
# (major = 2-digit year, minor/patch unchanged) and override the ARP-displayed
# version to the literal calendar string via a registry value in isolith.wxs,
# so the MSI ProductVersion stays valid for Windows Installer while every
# user-visible surface reads the same release string (PKG-PUBLISH).
PROJECTED_VERSION="$(printf '%s' "$VERSION" | python3 -c 'import re,sys
v=sys.stdin.read().strip()
m=re.match(r"(\d+)\.(\d+)\.(\d+)", v)
if not m: print(v); sys.exit()
y,mn,p = int(m.group(1)), int(m.group(2)), int(m.group(3))
print(f"{y-2000}.{mn}.{p}")')"

MSI_NAME="isolith-$VERSION-x86_64.msi"
REMOTE_WORK='C:\isolith-h6a'
REMOTE_WORK_FWD="C:/isolith-h6a"

echo "== 1. cross-compile (if needed) =="
# Bake the release version into the editor + CLI --version / title banners
# (PKG-PUBLISH reconciliation: the shipped binary reports the calendar release
# string the tag and manifest carry, not the crate version).
export OEP_RELEASE_VERSION="${OEP_RELEASE_VERSION:-$VERSION}"
EXE="$ROOT/target/$TRIPLE/release/isolith.exe"
if [[ ! -x "$EXE" ]]; then
  (cd "$ROOT" && CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
    cargo build --release --target "$TRIPLE" -p oep-app) >&2
fi
test -x "$EXE" || { echo "no cross output: $EXE" >&2; exit 1; }

# PKG-EDITOR-DESKTOP (issue #64): the interchange CLI ships alongside the
# editor. oep-workbench is the `workbench` example of oep-shell, named
# oep-workbench in the install payload (same example->bin naming the Linux
# lane uses). Cross-compiled with the same mingw chain as the editor.
EXE_CLI="$ROOT/target/$TRIPLE/release/oep-workbench.exe"
if [[ ! -x "$EXE_CLI" ]]; then
  (cd "$ROOT" && CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
    cargo build --release --target "$TRIPLE" -p oep-shell --example workbench) >&2
  cp "$ROOT/target/$TRIPLE/release/examples/workbench.exe" "$EXE_CLI"
fi
test -x "$EXE_CLI" || { echo "no cross output: $EXE_CLI" >&2; exit 1; }

echo "== 2. stage payload =="
STAGE="$OUT_DIR/msi-stage"
rm -rf "$STAGE"
mkdir -p "$STAGE"
cp "$EXE" "$STAGE/isolith.exe"
cp "$EXE_CLI" "$STAGE/oep-workbench.exe"
cp "$ROOT/LICENSE" "$STAGE/LICENSE.txt"
cp "$ROOT/packaging/windows/isolith.wxs" "$STAGE/Isolith.wxs"
# The three bundled sample documents ship with the MSI (mirrors the repo's
# examples/ tree; the .wxs refer to these exact payload paths).
mkdir -p "$STAGE/examples/bracket" "$STAGE/examples/assembly"
cp "$ROOT/examples/bracket/bracket.oepdoc" "$STAGE/examples/bracket/"
cp "$ROOT/examples/bracket/bracket-drawing.svg" "$STAGE/examples/bracket/"
cp "$ROOT/examples/bracket/bracket-drawing.pdf" "$STAGE/examples/bracket/"
cp "$ROOT/examples/assembly/assembly.oepdoc" "$STAGE/examples/assembly/"
cp "$ROOT/examples/assembly/assembly.constraints.json" "$STAGE/examples/assembly/"
ls -la "$STAGE/examples/bracket" "$STAGE/examples/assembly"

cat > "$STAGE/build.cmd" <<CMD
@echo off
setlocal
cd /d ${REMOTE_WORK}
echo BUILD_BEGUN
"C:\\wix3\\candle.exe" -arch x64 -dProductVersion=$PROJECTED_VERSION -dDisplayVersion=$VERSION -dPackagingDir=${REMOTE_WORK} -o Isolith.wixobj Isolith.wxs > candle.log 2>&1
if errorlevel 1 ( echo CANDLE_FAIL && type candle.log && exit /b 1 )
"C:\\wix3\\light.exe" -o $MSI_NAME Isolith.wixobj > light.log 2>&1
if errorlevel 1 ( echo LIGHT_FAIL && type light.log && exit /b 1 )
echo BUILD_OK
exit /b 0
CMD

# Get-FileHash on the BOX (matches what a customer downloads), ASCII result file
cat > "$STAGE/sha.ps1" <<PS
\$msi = "${REMOTE_WORK}\\$MSI_NAME"
\$h = Get-FileHash -Algorithm SHA256 -Path \$msi
\$f = Get-Item \$msi
[System.IO.File]::WriteAllText(
    "${REMOTE_WORK}\\result.txt",
    "sha256=\$(\$h.Hash.ToLower())\`r\`nsize_bytes=\$(\$f.Length)\`r\`n")
PS

echo "== 3. push stage to $REMOTE =="
scp -q -r "$STAGE"/. "$REMOTE:${REMOTE_WORK_FWD}/"

echo "== 4. build MSI on the box (WiX 3 candle + light) =="
ssh "$REMOTE" "cmd /c ${REMOTE_WORK}\\build.cmd"

echo "== 5. hash on the box and read the result =="
ssh "$REMOTE" "powershell -NoProfile -ExecutionPolicy Bypass -File ${REMOTE_WORK}\\sha.ps1"
ssh "$REMOTE" "type ${REMOTE_WORK}\\result.txt"

echo "== 6. copy MSI + logs back and verify the hash =="
scp -q "$REMOTE:${REMOTE_WORK_FWD}/$MSI_NAME" "$OUT_DIR/$MSI_NAME"
scp -q "$REMOTE:${REMOTE_WORK_FWD}/"candle.log "$OUT_DIR/msi-candle.log"
scp -q "$REMOTE:${REMOTE_WORK_FWD}/"light.log "$OUT_DIR/msi-light.log"
scp -q "$REMOTE:${REMOTE_WORK_FWD}/result.txt" "$OUT_DIR/msi-result.txt"

BOX_SHA="$(grep '^sha256=' "$OUT_DIR/msi-result.txt" | cut -d= -f2 | tr -d '\r')"
LOCAL_SHA="$(sha256sum "$OUT_DIR/$MSI_NAME" | awk '{print $1}')"
echo "box_sha256=$BOX_SHA"
echo "local_sha256=$LOCAL_SHA"
[ "$BOX_SHA" = "$LOCAL_SHA" ] || { echo "SHA MISMATCH box vs local" >&2; exit 1; }
echo "sha256 agreed box == local"
stat -c 'size_bytes=%s' "$OUT_DIR/$MSI_NAME"
