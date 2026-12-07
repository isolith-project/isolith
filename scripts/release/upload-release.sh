#!/usr/bin/env bash
# upload-release.sh - push a signed release asset set to a GitHub release
# (PKG-PUBLISH). Uses the dmltallen token from the git credential store (the
# same token the git credential helper serves); never prints the token.
#
# Usage:
#   upload-release.sh --assets DIR --tag v2027.1.1 [--body FILE] [--draft] [--prerelease]
#
# Creates the release if missing, uploads every file in DIR (including .sig
# sidecars and SHA256SUMS / RELEASE-MANIFEST.json / update.bundle.json) as
# release assets, then reads the release back from the API and fails loudly on
# any asset whose name/size do not match what was uploaded.
set -euo pipefail

ASSETS=""
TAG=""
BODY=""
DRAFT="false"
PRERELEASE="false"
REPO="isolith-project/isolith"

while [ $# -gt 0 ]; do
  case "$1" in
    --assets) ASSETS="${2:?--assets needs a dir}"; shift 2;;
    --tag) TAG="${2:?--tag needs a value}"; shift 2;;
    --body) BODY="${2:?--body needs a file}"; shift 2;;
    --draft) DRAFT=true; shift;;
    --prerelease) PRERELEASE=true; shift;;
    --repo) REPO="${2:?--repo needs a value}"; shift 2;;
    -h|--help) sed -n '1,24p' "$0"; exit 0;;
    *) echo "unknown arg: $1" >&2; exit 2;;
  esac
done

[ -d "$ASSETS" ] || { echo "FATAL: --assets dir not found: $ASSETS" >&2; exit 1; }
[ -n "$TAG" ] || { echo "FATAL: --tag is required" >&2; exit 1; }

# dmltallen token from the credential store (never on argv, never printed).
TOKEN="$(python3 -c 'import re,sys
for line in open("/home/r1a/.git-credentials"):
    m = re.match(r"https://([^:]+):([^@]+)@github\.com", line.strip())
    if m and m.group(1) == "dmltallen":
        print(m.group(2)); break')"
[ -n "$TOKEN" ] || { echo "FATAL: no dmltallen github token in credential store" >&2; exit 1; }
AUTH="Authorization: Bearer $TOKEN"
API="https://api.github.com/repos/$REPO"

# 1) Resolve or create the release.
release_json="$(curl -s -H "$AUTH" "$API/releases/tags/$TAG")"
release_id="$(printf '%s' "$release_json" | python3 -c 'import json,sys; d=json.load(sys.stdin); print(d.get("id") or "")' 2>/dev/null || true)"
if [ -z "$release_id" ]; then
  echo "creating release $TAG ..."
  BODY_ARG=""
  if [ -n "$BODY" ]; then
    python3 - "$BODY" > /tmp/upload-release-body.json <<'PY'
import json,sys
body=open(sys.argv[1]).read()
json.dump({"body": body}, open("/tmp/upload-release-body.json","w"))
PY
    BODY_ARG="--data @/tmp/upload-release-body.json"
  fi
  create_json="$(printf '{"tag_name":"%s","name":"%s","draft":%s,"prerelease":%s}' "$TAG" "$TAG" "$DRAFT" "$PRERELEASE")"
  # merge body into the create payload when given
  if [ -n "$BODY" ]; then
    python3 - "$TAG" "$DRAFT" "$PRERELEASE" "$BODY" <<'PY' > /tmp/upload-release-create.json
import json,sys
tag,draft,prerelease,body=sys.argv[1],sys.argv[2],sys.argv[3],sys.argv[4]
d={"tag_name":tag,"name":tag,"draft":draft=="true","prerelease":prerelease=="true","body":open(body).read()}
json.dump(d, open("/tmp/upload-release-create.json","w"))
PY
    create_json="$(cat /tmp/upload-release-create.json)"
  fi
  rel="$(curl -s -H "$AUTH" -X POST -H "Content-Type: application/json" -d "$create_json" "$API/releases")"
  release_id="$(printf '%s' "$rel" | python3 -c 'import json,sys; d=json.load(sys.stdin); print(d.get("id") or "")' 2>/dev/null || true)"
  [ -n "$release_id" ] || { echo "FATAL: release create failed: $(printf '%s' "$rel" | head -c 500)" >&2; exit 1; }
fi
echo "release_id=$release_id"

# 2) Upload every file in the assets dir.
UPLOAD_URL="https://uploads.github.com/repos/$REPO/releases/$release_id/assets"
FAILED=0
declare -A LOCAL
for f in "$ASSETS"/*; do
  [ -f "$f" ] || continue
  name="$(basename "$f")"
  LOCAL["$name"]="$(stat -c %s "$f")"
  if curl -s -o /dev/null -w "%{http_code}" -H "$AUTH" -X POST \
       -H "Content-Type: application/octet-stream" \
       --data-binary "@$f" \
       "$UPLOAD_URL?name=$name" | grep -q '201\|200'; then
    echo "uploaded $name"
  else
    echo "UPLOAD FAILED: $name" >&2
    FAILED=1
  fi
done
[ "$FAILED" = 0 ] || { echo "FATAL: one or more asset uploads failed" >&2; exit 1; }

# 3) Read the release back and verify every uploaded name+size is present.
echo "verifying readback ..."
final="$(curl -s -H "$AUTH" "$API/releases/tags/$TAG")"
# Compare the complete uploaded set against the release assets
for name in "${!LOCAL[@]}"; do
  printf '%s %s\n' "$name" "${LOCAL[$name]}"
done > /tmp/upload-expected.txt
python3 - "$final" <<'PY' || { echo "FATAL: readback mismatch" >&2; exit 1; }
import json, sys
d = json.loads(sys.argv[1])
assets = {a["name"]: a["size"] for a in d.get("assets", [])}
ok = True
for line in open("/tmp/upload-expected.txt"):
    name, size = line.split()
    got = assets.get(name)
    if got is None:
        print(f"MISSING in release: {name}"); ok = False
    elif int(got) != int(size):
        print(f"SIZE MISMATCH {name}: {got} != {size}"); ok = False
print(f"readback_assets={len(assets)} expected_uploaded={sum(1 for _ in open('/tmp/upload-expected.txt'))}")
sys.exit(0 if ok else 1)
PY
echo "DONE: $TAG at https://github.com/$REPO/releases/tag/$TAG"
