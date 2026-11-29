#!/usr/bin/env bash
# UI-G4 documented regolden of the shot.sh launch-frame golden (the
# orchestrator-required refresh, not a silent one):
#
#   1. Preserve the SUPERSEDED golden byte-for-byte under proof/UI-G4/superseded/
#      with a .sha256 sidecar, and verify the preserved file hashes to the
#      PREVIOUS committed golden (7fcf893f...) before accepting the new one.
#   2. Refresh solely through scripts/ui/shot.sh (remove the drift guard by
#      moving the old .sha256 aside; shot.sh captures A/B byte-identical and
#      writes the new golden).
#   3. Re-run shot.sh against the NEW golden: must PASS (A/B identical AND
#      golden match).
#   4. Pixel-diff the old vs new launch frame for the wave record (PIL).
set -u
cd /home/r1a/isolith-main/.worktrees/ui-g4
P=workstreams/modeler/ui/proof/UI-G4
UA=workstreams/modeler/ui/proof/ui-a2
SP=$P/superseded
mkdir -p "$SP"

OLD_HASH="7fcf893f6ca1f3d79eaaaf653d6c5a5720599e79e6d8f87e2310820450b6d07c"

echo "== 1. preserve superseded golden =="
cp "$UA/frame.png" "$SP/ui-a2-golden-before-ui-g.png"
printf '%s\n' "$OLD_HASH" > "$SP/ui-a2-golden-before-ui-g.png.sha256"
# verify the preserved file actually hashes to the committed golden
ACT="$(sha256sum "$SP/ui-a2-golden-before-ui-g.png" | awk '{print $1}')"
echo "preserved sha256: $ACT"
echo "committed golden : $OLD_HASH"
if [ "$ACT" != "$OLD_HASH" ]; then
  echo "FATAL: preserved golden does NOT match the committed hash; aborting regolden" >&2
  exit 1
fi
echo "preserved golden verified"

echo "== 2. refresh via shot.sh (drift guard moved aside) =="
mv "$UA/frame.png.sha256" "$SP/ui-a2-golden-before-ui-g.png.sha256.live-backup"
bash scripts/ui/shot.sh
rc=$?
if [ $rc -ne 0 ]; then
  echo "FATAL: shot.sh refresh failed rc=$rc" >&2
  # restore the golden so the tree is not left mid-regolden
  mv "$SP/ui-a2-golden-before-ui-g.png.sha256.live-backup" "$UA/frame.png.sha256"
  exit 1
fi
NEW_HASH="$(cat "$UA/frame.png.sha256")"
echo "new golden sha256: $NEW_HASH"

echo "== 3. shot.sh against the NEW golden (must PASS) =="
bash scripts/ui/shot.sh
rc=$?
echo "regolden-confirm rc=$rc"
if [ $rc -ne 0 ]; then
  echo "FATAL: shot.sh does not pass on its own freshly recorded golden" >&2
  exit 1
fi

echo "== 4. pixel diff old vs new launch frame =="
python3 - "$SP/ui-a2-golden-before-ui-g.png" "$UA/frame.png" <<'PY'
import sys
from PIL import Image, ImageChops
a = Image.open(sys.argv[1]).convert("RGB")
b = Image.open(sys.argv[2]).convert("RGB")
assert a.size == b.size, (a.size, b.size)
d = ImageChops.difference(a, b)
bbox = d.getbbox()
diff_pixels = sum(1 for p in d.getdata() if p != (0, 0, 0))
print(f"size            : {a.size}")
print(f"diff pixels     : {diff_pixels}")
print(f"diff bbox       : {bbox}")
# where did they move? bounding columns/rows
import collections
xs = collections.Counter(); ys = collections.Counter()
pa, pb = a.load(), b.load()
for y in range(a.size[1]):
    for x in range(a.size[0]):
        if pa[x, y] != pb[x, y]:
            xs[x] += 1; ys[y] += 1
if xs:
    print(f"diff x range    : {min(xs)}..{max(xs)}")
if ys:
    print(f"diff y range    : {min(ys)}..{max(ys)}")
PY

echo "== DONE =="
rm -f "$P/superseded/ui-a2-golden-before-ui-g.png.sha256.live-backup"
