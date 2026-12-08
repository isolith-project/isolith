#!/usr/bin/env python3
"""DIST-PLATFORM-TRUTH: the docs site may only name download platforms and
architectures that the current release actually carries an asset for.

A project whose public pitch is verifiability cannot overstate what it ships.
The live download page overclaimed macOS and x86_64 Linux that v2027.1.0 does
not carry. This checker makes the claim list machine-checked instead:

  1. CLAIMS:   docs-site/site.json carries `distribution_claims.platforms`, a
               list of {platform, arch, artifact} triples the pages commit to.
  2. ASSETS:   docs-site/downloads.json carries the release manifest (schema
               isolith.downloads-manifest.v1); its downloadable rows are the
               ground truth of what the release carries.
  3. CHECK:    every claimed platform+arch must have a release asset (exact
               artifact name); the release the claims point at must be the
               release downloads.json lists. A claim with no asset FAILS and
               names the missing artifact.
  4. PAGES:    every committed public page must not name a platform family with
               no asset. Today that gate is literal and explicit: the string
               "macOS" must not appear in any public page because no macOS
               artifact exists in the current release. When Apple assets exist,
               the token list is simply removed.

Exit code contract: 0 = pass, 1 = fail. Deterministic, stdlib-only, hermetic
(reads committed JSON only; no network required). For an online cross-check of
the release manifest against the GitHub Releases API, pass --release-api.

Usage:
  scripts/check-platform-claims.py                      # committed tree
  scripts/check-platform-claims.py --site DIR           # a given site dir
  scripts/check-platform-claims.py --release-api        # also cross-check GitHub
"""

import argparse
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DEFAULT_SITE = os.path.join(ROOT, "docs-site")
SITE_JSON = "site.json"
DOWNLOADS_JSON = "downloads.json"

# Platform families that must appear in NO public page while they have no asset
# in the current release. A family with assets drops out of this set, so the
# moment a macOS artifact ships, "macOS" is legally mentionable again. That is
# the checker's own documented rule (see section 7 of macos-build-decision.md):
# the DIST-MACOS preview artifact is what removes the token, and the
# MACOS_PREVIEW_QUALIFIER rules below keep the macOS claim a *preview* claim
# until a real-Mac first-run is recorded in tracking issue #75.
FORBIDDEN_PAGE_TOKENS = ["macOS"]

# DIST-MACOS (owner decision 2026-12-07, Option B + preview label): every
# macOS desktop row in downloads.json, its artifact name, and the download
# pages must all carry the same "preview" qualifier - a preview build, built
# on Apple-silicon CI, not yet verified on a real Mac desktop. This is
# enforced MECHANICALLY: if a macOS row exists and loses the qualifier, the
# site gate FAILS. Removing the qualifier requires evidence from a real Mac
# (a confirmed first run in tracking issue #75), not a code change.
MACOS_PREVIEW_QUALIFIER = "preview"
MACOS_PREVIEW_EARNED_REMOVAL = (
    "the macOS row lost its {q!r} preview qualifier (DIST-MACOS): the macOS "
    "build is a preview until a real-Mac first run is recorded in tracking "
    "issue #75 (https://github.com/isolith-project/isolith/issues/75); "
    "removing the qualifier requires that evidence, not a code change.")

# kinds in downloads.json that are not installable desktop artifacts
NON_ASSET_KINDS = {"update-feed"}

PUBLIC_PAGES = [
    "index.html",
    "getting-started.html",
    "admin-guide.html",
    "format-matrix.html",
    "editor.html",
    "what-it-does-not-do.html",
    "download.html",
    "downloads.html",
    "install-on-nas.html",
    "releases.html",
    "license.html",
    "security.html",
    "contact.html",
]

# Data files served by the site, scanned for assetless platform tokens too so
# the acceptance ("the string 'macOS' appears nowhere unless an artifact
# exists") holds on every file the public build ships, not just HTML pages.
PUBLIC_DATA_FILES = [DOWNLOADS_JSON]


def _read_json(path):
    with open(path, encoding="utf-8") as fh:
        return json.load(fh)


def _read(path):
    with open(path, encoding="utf-8") as fh:
        return fh.read()


def _release_assets(site_dir):
    """Return (release, [asset dicts]) from downloads.json."""
    p = os.path.join(site_dir, DOWNLOADS_JSON)
    if not os.path.isfile(p):
        raise FileNotFoundError(f"missing {DOWNLOADS_JSON}: {p}")
    manifest = _read_json(p)
    release = manifest.get("release")
    assets = []
    for row in manifest.get("downloads", []):
        if row.get("kind") in NON_ASSET_KINDS:
            continue
        assets.append({
            "platform": row.get("platform", ""),
            "artifact": row.get("artifact", ""),
            "kind": row.get("kind", ""),
            # DIST-MACOS preview qualifier (owner decision, Option B): the
            # macOS row must carry the same qualifier the pages carry. The row
            # marks it with `"preview": true`, the artifact name carries the
            # literal token, and the download pages carry the word.
            "preview": row.get("preview", False),
        })
    return release, assets


def _asset_families(assets):
    """Map a platform family name -> True when family has at least one asset."""
    families = {}
    for a in assets:
        fam = a["platform"].rsplit("-", 1)[0] if "-" in a["platform"] else a["platform"]
        families.setdefault(fam, True)
    return families


def check_platform_claims(site_dir=None):
    """Return (problems, info) lists.

    problems: human-readable FAIL lines. Empty means PASS.
    info:     structured facts (claims, assets, families) for callers.
    """
    site_dir = os.path.abspath(site_dir or DEFAULT_SITE)
    problems = []
    info = {"site_dir": site_dir, "claims": [], "assets": [], "families": {}}

    site_json = os.path.join(site_dir, SITE_JSON)
    if not os.path.isfile(site_json):
        return [f"missing {SITE_JSON}: {site_json} (DIST-PLATFORM-TRUTH)"], info
    cfg = _read_json(site_json)
    current_release = cfg.get("current_release", "")
    claims = (cfg.get("distribution_claims") or {}).get("platforms") or []
    for c in claims:
        info["claims"].append((c.get("platform", ""), c.get("arch", ""), c.get("artifact", "")))

    release, assets = _release_assets(site_dir)
    info["assets"] = assets
    info["families"] = _asset_families(assets)
    info["release_claimed"] = current_release
    info["release_in_manifest"] = release

    if current_release and release and current_release != release:
        problems.append(
            f"site.json current_release {current_release!r} != downloads.json "
            f"release {release!r} (DIST-PLATFORM-TRUTH)")

    artifact_names = {a["artifact"] for a in assets if a["artifact"]}
    platform_names = {a["platform"] for a in assets if a["platform"]}

    if not claims:
        problems.append("site.json has no distribution_claims.platforms "
                        "(DIST-PLATFORM-TRUTH): the site commits to zero platforms.")
    for c in claims:
        platform = c.get("platform", "")
        arch = c.get("arch", "")
        artifact = c.get("artifact", "")
        if not artifact:
            problems.append(f"claim {platform}/{arch} has no artifact name "
                            f"(DIST-PLATFORM-TRUTH)")
            continue
        claimed_key = f"{platform}-{arch}" if arch else platform
        if artifact in artifact_names:
            continue
        if platform and claimed_key in platform_names:
            continue
        problems.append(
            f"claimed platform {platform}/{arch} (artifact "
            f"{artifact!r}) has no asset in release v{release}: "
            f"missing artifact not in {DOWNLOADS_JSON} (DIST-PLATFORM-TRUTH)")

    # DIST-MACOS preview qualifier (owner decision, Option B + preview label):
    # the macOS preview row in downloads.json and the macOS artifact claim must
    # keep the "preview" qualifier, and the download pages must carry the word
    # too. A macOS row that exists WITHOUT the qualifier fails the site gate -
    # the earned-removal path requires real-Mac first-run evidence (issue #75),
    # not a code change. This block has no effect while no macOS row exists, so
    # the committed tree stays honest at every point before an Apple artifact
    # ships.
    macos_assets = [a for a in assets if a["platform"].startswith("macos-")
                    and a["platform"] != "update-feed"]
    macos_claims = [c for c in claims if c.get("platform", "").startswith("macos")]
    for a in macos_assets:
        if MACOS_PREVIEW_QUALIFIER not in a["artifact"] or not a["preview"]:
            problems.append(MACOS_PREVIEW_EARNED_REMOVAL.format(q=MACOS_PREVIEW_QUALIFIER))
            break
    for c in macos_claims:
        art = c.get("artifact", "")
        if art and MACOS_PREVIEW_QUALIFIER not in art:
            problems.append(MACOS_PREVIEW_EARNED_REMOVAL.format(q=MACOS_PREVIEW_QUALIFIER))
            break
    if macos_assets or macos_claims:
        for name in ("download.html", "downloads.html"):
            p = os.path.join(site_dir, name)
            if os.path.isfile(p) and MACOS_PREVIEW_QUALIFIER not in _read(p):
                problems.append(
                    f"{name} must carry the {MACOS_PREVIEW_QUALIFIER!r} qualifier "
                    "next to its macOS row (DIST-MACOS preview label)")

    # Page-level gate: no public page may name a platform family that has no
    # asset in the current release. Forbidden tokens apply only while the
    # family is asset-less, so this lifts automatically when assets land.
    assetless_forbidden = []
    for token in FORBIDDEN_PAGE_TOKENS:
        fam = token.lower()
        if fam not in info["families"]:
            assetless_forbidden.append(token)
    info["assetless_forbidden_tokens"] = assetless_forbidden
    for name in PUBLIC_PAGES + PUBLIC_DATA_FILES:
        p = os.path.join(site_dir, name)
        if not os.path.isfile(p):
            continue
        text = _read(p)
        for token in assetless_forbidden:
            if token in text:
                problems.append(
                    f"{name} names {token!r} but release v{release} has no "
                    f"{token} asset (DIST-PLATFORM-TRUTH)")

    return problems, info


def release_api_crosscheck(cfg, assets, problems):
    """Cross-check the claimed release against the GitHub Releases API.

    Uses gh (dmltallen token) or GITHUB_TOKEN. Fails loudly on network errors
    so it never fakes a pass: 0 on success, nonzero problems appended on error.
    """
    repo = (cfg.get("repo_url") or "").replace("https://github.com/", "")
    if not repo:
        problems.append("DIST-PLATFORM-TRUTH: --release-api needs repo_url in site.json")
        return
    release = cfg.get("current_release", "")
    tag = f"v{release}"
    token = os.environ.get("GITHUB_TOKEN", "")
    cmd = None
    if token:
        import subprocess
        cmd = ["curl", "-fsS",
               "-H", f"Authorization: Bearer {token}",
               f"https://api.github.com/repos/{repo}/releases/tags/{tag}"]
    else:
        import subprocess
        cmd = ["gh", "api", f"repos/{repo}/releases/tags/{tag}"]
    try:
        import subprocess
        proc = subprocess.run(cmd, capture_output=True, text=True, timeout=60)
    except FileNotFoundError:
        problems.append("DIST-PLATFORM-TRUTH: neither GITHUB_TOKEN curl nor gh "
                        "available for --release-api cross-check")
        return
    except Exception as e:  # noqa: BLE001
        problems.append(f"DIST-PLATFORM-TRUTH: --release-api error: {e!r}")
        return
    if proc.returncode != 0:
        problems.append(f"DIST-PLATFORM-TRUTH: --release-api fetch {tag} failed "
                        f"({proc.stderr.strip()[:200]})")
        return
    try:
        data = json.loads(proc.stdout)
    except Exception as e:  # noqa: BLE001
        problems.append(f"DIST-PLATFORM-TRUTH: --release-api parse failed: {e!r}")
        return
    remote_assets = {a.get("name") for a in data.get("assets", [])}
    for a in assets:
        if a["artifact"] and a["artifact"] not in remote_assets:
            problems.append(
                f"DIST-PLATFORM-TRUTH: manifest artifact {a['artifact']!r} not in "
                f"GitHub release {tag} asset list ({release} cross-check)" )
    # every manifest row that is an asset must be present remotely; the reverse
    # (extra remote assets) is allowed - the manifest is the site's own list.


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--site", default=DEFAULT_SITE, help="site dir (default docs-site)")
    ap.add_argument("--release-api", action="store_true",
                    help="cross-check assets against the GitHub Releases API")
    args = ap.parse_args()

    site_dir = os.path.abspath(args.site)
    problems, info = check_platform_claims(site_dir)

    if args.release_api:
        cfg = _read_json(os.path.join(site_dir, SITE_JSON))
        release_api_crosscheck(cfg, info["assets"], problems)

    if problems:
        print(f"DIST-PLATFORM-TRUTH: FAIL ({len(problems)} problem(s))", file=sys.stderr)
        for p in problems:
            print(f"  [FAIL] {p}", file=sys.stderr)
        return 1
    print(f"DIST-PLATFORM-TRUTH: PASS (release v{info['release_in_manifest']}, "
          f"{len(info['claims'])} claimed platform/arch, "
          f"{len(info['assets'])} assets)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
