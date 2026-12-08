#!/usr/bin/env python3
"""DIST-PLATFORM-TRUTH acceptance: the docs site may only name download
platforms and architectures that the current release actually carries an asset
for.

Written as the enforcement counterpart to scripts/check-platform-claims.py.
Verifies real material:

  claims vs assets  => every {platform, arch, artifact} claimed in
                       docs-site/site.json.distribution_claims.platforms has a
                       matching row in docs-site/downloads.json
  false claim fails => injecting a claim with no asset (e.g. an Apple desktop
                       artifact) makes the checker FAIL and name the missing
                       artifact
  page token gate   => no served page or data file names a platform family
                       with no asset (today: the string "macOS" appears
                       nowhere, because no macOS artifact exists); the gate
                       lifts itself when an asset for that family lands
  release identity  => site.json current_release == downloads.json release

Run:  python3 tests/test_platform_claims.py
      python3 -m pytest tests/test_platform_claims.py
Exit 0 = pass; nonzero = fail. Stdlib only, hermetic (no network).
"""

import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SITE = os.path.join(ROOT, "docs-site")
SITE_JSON = os.path.join(SITE, "site.json")
DOWNLOADS = os.path.join(SITE, "downloads.json")
CHECKER = os.path.join(ROOT, "scripts", "check-platform-claims.py")

PUBLIC_FILES = [
    "index.html", "getting-started.html", "admin-guide.html",
    "format-matrix.html", "editor.html", "what-it-does-not-do.html",
    "download.html", "downloads.html", "install-on-nas.html",
    "releases.html", "license.html", "security.html", "contact.html",
    "downloads.json",
]

failures = []


def check(cond, msg):
    if not cond:
        failures.append(msg)


def run_checker(site_dir, args=()):
    proc = subprocess.run(
        [sys.executable, CHECKER, "--site", site_dir] + list(args),
        capture_output=True, text=True, timeout=120)
    return proc


def read(path):
    with open(path, encoding="utf-8") as fh:
        return fh.read()


def write(path, text):
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(text)


def test_claims_all_have_assets():
    cfg = json.loads(read(SITE_JSON))
    manifest = json.loads(read(DOWNLOADS))
    assert cfg.get("current_release") == manifest.get("release"), \
        "site.json current_release must equal downloads.json release"
    artifacts = {r.get("artifact") for r in manifest["downloads"]
                 if r.get("kind") != "update-feed"}
    platforms = {r.get("platform") for r in manifest["downloads"]
                 if r.get("kind") != "update-feed"}
    claims = (cfg.get("distribution_claims") or {}).get("platforms") or []
    assert claims, "site.json must carry distribution_claims.platforms"
    for c in claims:
        key = f"{c['platform']}-{c['arch']}"
        assert c["artifact"] in artifacts or key in platforms, \
            f"claim {key} ({c['artifact']}) has no release asset"


def test_checker_passes_on_committed_tree():
    proc = run_checker(SITE)
    assert proc.returncode == 0, f"checker failed on committed tree: {proc.stderr}"


def test_checker_fails_on_false_claim():
    """Inject an Apple desktop (macOS-family) claim into a scratch site.json;
    the checker must FAIL and name the missing artifact."""
    with tempfile.TemporaryDirectory() as tmp:
        site_copy = os.path.join(tmp, "site")
        shutil.copytree(SITE, site_copy)
        cfg = json.loads(read(os.path.join(site_copy, "site.json")))
        cfg["distribution_claims"]["platforms"].append({
            "platform": "macos",
            "arch": "aarch64",
            "artifact": "isolith-oep-2027.1.0-arm64.dmg",
        })
        write(os.path.join(site_copy, "site.json"),
              json.dumps(cfg, indent=2, sort_keys=False))
        proc = run_checker(site_copy)
        assert proc.returncode != 0, "checker must fail on a false claim"
        out = proc.stderr + proc.stdout
        assert "isolith-oep-2027.1.0-arm64.dmg" in out, \
            f"checker must name the missing artifact; got: {out}"
        assert "no asset" in out or "has no asset" in out, \
            f"checker must explain the missing asset; got: {out}"


def test_no_page_claims_a_platform_without_an_asset():
    """The served tree must not name a platform family the release has no asset
    for. Today that is the literal string 'macOS' (no macOS artifact exists);
    it must appear in no served file. The gate is data-driven: if a macOS
    artifact ever ships, this token drops out and the test must be extended to
    name the next assetless family instead of hard-coding 'macOS' forever."""
    manifest = json.loads(read(DOWNLOADS))
    families = {r["platform"].rsplit("-", 1)[0] for r in manifest["downloads"]
                if r.get("kind") != "update-feed"}
    tokens = []
    if "macos" not in families:
        tokens.append("macOS")
    for name in PUBLIC_FILES:
        path = os.path.join(SITE, name)
        if not os.path.isfile(path):
            continue
        text = read(path)
        for tok in tokens:
            assert tok not in text, \
                f"{name} names {tok!r} but the release has no {tok} asset" \
                f" (DIST-PLATFORM-TRUTH)"


def test_download_pages_are_platform_specific():
    """The download and getting-started pages state exactly what exists, per
    platform and architecture, including the Linux x86_64/amd64 packages."""
    dl = read(os.path.join(SITE, "download.html"))
    gs = read(os.path.join(SITE, "getting-started.html"))
    # exact artifact names appear on the download page
    manifest = json.loads(read(DOWNLOADS))
    for r in manifest["downloads"]:
        if r.get("kind") == "update-feed":
            continue
        assert r["artifact"] in dl, f"download.html missing artifact {r['artifact']}"
    # Windows x86_64 and Linux ARM + x86_64-specific claims present
    assert "x86_64" in dl
    assert "aarch64" in dl and "arm64" in dl
    assert "amd64" in dl
    assert "Windows" in dl and "Linux" in dl


def test_macos_preview_row_must_keep_the_preview_qualifier():
    """The checker must FAIL if a macOS row loses its 'preview' qualifier.

    DIST-MACOS (owner decision, Option B + preview label): the macOS build is
    a preview until a real-Mac first run is recorded in tracking issue #75;
    removing the qualifier must require that evidence, not a code change. So a
    downloads.json row that lists a macOS asset WITHOUT the 'preview' qualifier
    (in the artifact name or the row flag) fails the checker, and so does a
    download page that stops carrying the word 'preview' next to its macOS row.
    """
    with tempfile.TemporaryDirectory() as tmp:
        site_copy = os.path.join(tmp, "site")
        shutil.copytree(SITE, site_copy)
        manifest_path = os.path.join(site_copy, "downloads.json")
        manifest = json.loads(read(manifest_path))
        for row in manifest["downloads"]:
            if row["platform"] == "macos-arm64":
                row["artifact"] = row["artifact"].replace("-preview", "")
                row.pop("preview", None)
        write(manifest_path,
              json.dumps(manifest, indent=2, sort_keys=False))
        proc = run_checker(site_copy)
        assert proc.returncode != 0, \
            "checker must fail when a macOS row loses its preview qualifier"
        out = proc.stderr + proc.stdout
        assert "preview" in out and "DIST-MACOS" in out, \
            f"failure must name the DIST-MACOS preview rule; got: {out}"


def test_macos_preview_qualifier_holds_on_committed_tree():
    """The committed tree (with the macOS preview row) must PASS the checker."""
    proc = run_checker(SITE)
    assert proc.returncode == 0, f"committed macos preview row failed: {proc.stderr}"
    out = proc.stderr + proc.stdout
    assert "6 claimed platform/arch" in out or "6 assets" in out, out


def main():
    tests = [
        test_claims_all_have_assets,
        test_checker_passes_on_committed_tree,
        test_checker_fails_on_false_claim,
        test_no_page_claims_a_platform_without_an_asset,
        test_download_pages_are_platform_specific,
        test_macos_preview_row_must_keep_the_preview_qualifier,
        test_macos_preview_qualifier_holds_on_committed_tree,
    ]
    for t in tests:
        try:
            t()
        except AssertionError as e:
            failures.append(f"{t.__name__}: {e}")
        except Exception as e:  # noqa: BLE001
            failures.append(f"{t.__name__} raised: {e!r}")
    if failures:
        print("DIST-PLATFORM-TRUTH acceptance: FAIL")
        for f in failures:
            print(f"  - {f}")
        return 1
    print(f"DIST-PLATFORM-TRUTH acceptance: PASS ({len(tests)} suites)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
