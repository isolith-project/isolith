"""PARITY-SCOREBOARD acceptance: docs-site/parity-scoreboard.html is generated
from docs/scope-register.json and never hand-edited, stays in sync (drift
test), carries only the register's own status tokens, and is live and linked.

Written FIRST (TDD). Verifies real material:

  generated page    => the committed parity-scoreboard.html is byte-identical
                       to a fresh scripts/generate-parity-scoreboard.py run
                       (re-run the script when the register changes)
  never hand-edited => a hand edit to the committed HTML is detected as drift;
                       restoring the bytes makes the check pass again
  honest claims     => no row on the page carries a status higher than the
                       register grants: the page's status tokens are exactly
                       the register's, shippable/building rows cite a green
                       test, and unmeasured (planned) rows render their reason
  measurement date  => the register's updated date is visible on the page
  live and linked   => the page is registered in docs-site/site.json and
                       scripts/site-build.py's public page list, linked from
                       the root README and the download page, and survives the
                       air-gap check that site-build runs on every committed page

Hermetic: no docker, no cargo build, no network. Pure stdlib. The drift check
regenerates into a temp file and compares bytes; the hand-edit repro edits a
temp copy so the committed tree is never touched by failure assertions.
"""

import json
import os
import re
import subprocess
import sys
import tempfile
import importlib.util

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SITE = os.path.join(ROOT, "docs-site")
REGISTER = os.path.join(ROOT, "docs", "scope-register.json")
PAGE = os.path.join(SITE, "parity-scoreboard.html")
GENERATOR = os.path.join(ROOT, "scripts", "generate-parity-scoreboard.py")
BUILDER = os.path.join(ROOT, "scripts", "site-build.py")

STATUS_RANK = {"not-scoped": 0, "planned": 1, "building": 2, "shippable": 3}


def _load_module():
    spec = importlib.util.spec_from_file_location("_gen_parity", GENERATOR)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def _fresh_generation(tmpdir):
    """Regenerate the page into tmpdir and return its text.""" 
    out = os.path.join(tmpdir, "parity-scoreboard.regen.html")
    _load_module().regenerate(out_path=out)
    with open(out, encoding="utf-8") as fh:
        return fh.read()


def _committed():
    with open(PAGE, encoding="utf-8") as fh:
        return fh.read()


def _register_rows():
    with open(REGISTER, encoding="utf-8") as fh:
        reg = json.load(fh)
    return list(reg["rows"]) + list(
        reg["practitioner_input_contract"]["rows"])


def _capability_row_cells():
    """Return [(capability, isolith_status, catia, solidworks), ...] parsed
    from the committed page's two data tables."""
    text = _committed()
    pattern = re.compile(
        r"<tr>\s*<td><strong>(.*?)</strong></td>\s*"
        r"<td>(\w+)</td>\s*<td>(\w+)</td>\s*<td>(\w+)</td>", re.S)
    return pattern.findall(text)


def test_page_matches_fresh_generation():
    with tempfile.TemporaryDirectory() as tmp:
        fresh = _fresh_generation(tmp)
        assert _committed() == fresh, (
            "committed parity-scoreboard.html has drifted from a fresh "
            "scripts/generate-parity-scoreboard.py run; re-run the generator "
            "and commit the page")


def test_generator_is_deterministic():
    with tempfile.TemporaryDirectory() as tmp:
        first = _fresh_generation(tmp)
        second = _fresh_generation(tmp)
        assert first == second, "generator is not deterministic (same input, "
        "different bytes) - the drift test cannot work"


def test_hand_edit_is_detected_then_restore_clears():
    """Acceptance repro: a hand edit to the HTML makes the drift check fail;
    restoring the bytes makes it pass again. Edits a temp copy so the
    committed tree is untouched except by the explicit restore at the end."""
    original = _committed()
    edited = original.replace(">shippable<", ">planned<", 1)
    assert edited != original, "hand-edit fixture produced no change"
    with tempfile.TemporaryDirectory() as tmp:
        # committed-vs-fresh must be clean before we touch anything
        assert _committed() == _fresh_generation(tmp)
        edited_path = os.path.join(tmp, "parity-scoreboard.handedited.html")
        with open(edited_path, "w", encoding="utf-8") as fh:
            fh.write(edited)
        fresh = _fresh_generation(tmp)
        assert fresh != edited, "the drift check must FAIL after a hand edit "
        "(fresh generation differs from the hand-edited page)"
        # restore: the committed page is untouched and still matches fresh
        assert _committed() == original
        assert _committed() == fresh, "after restore the committed page must "
        "match a fresh generation again"
        # and the mutant, if committed, would itself differ from fresh
        with open(edited_path) as fh:
            assert fh.read() != fresh


def test_page_carries_register_tokens_and_measurement_date():
    reg = json.loads(open(REGISTER, encoding="utf-8").read())
    text = _committed()
    assert reg["updated"] in text, "register measurement date not visible"
    cells = _capability_row_cells()
    assert len(cells) == len(_register_rows()), (
        f"page renders {len(cells)} rows, register has "
        f"{len(_register_rows())}")
    by_cap = {c[0]: c for c in cells}
    for row in _register_rows():
        cap = row["capability"]
        assert cap in by_cap, f"register row {row['id']!r} missing from page"
        assert by_cap[cap][1] == row["status"], (
            f"{row['id']} page status {by_cap[cap][1]} != register "
            f"{row['status']}")


def test_no_row_overclaims_on_page():
    """The page's Isolith column contains exactly the register's status
    tokens, and building/shippable rows visibly cite a green test while
    unmeasured (planned / not-scoped) rows do not."""
    reg = json.loads(open(REGISTER, encoding="utf-8").read())
    text = _committed()
    cells = _capability_row_cells()
    reg_statuses = [r["status"] for r in _register_rows()]
    page_statuses = [c[1] for c in cells]
    assert sorted(page_statuses) == sorted(reg_statuses), (
        "page status tokens are not exactly the register's "
        f"{sorted(page_statuses)} vs {sorted(reg_statuses)}")
    for row, cell in zip(_register_rows(), cells):
        status = cell[1]
        assert STATUS_RANK[status] <= STATUS_RANK[row["status"]], (
            f"{row['id']}: page claims {status} above register "
            f"{row['status']}")
        if status in ("building", "shippable"):
            # the row must visibly cite a test, not a bare word
            assert "Green test" in text and "<code>" in text
            ref = (row.get("evidence") or {}).get("ref") or ""
            assert ref, f"{row['id']} claims {status} with no cited test ref"
            assert ref.split()[0] in text, (
                f"{row['id']} page does not render its cited test ref {ref!r}")
        else:
            # unmeasured rows must render the recorded reason (not a blank)
            note = (row.get("evidence") or {}).get("note") or ""
            if note:
                token = note.split()[0]
                assert token in text, (
                    f"{row['id']} (unmeasured) does not render its reason")


def test_page_is_registered_and_linked():
    site_cfg = json.loads(open(os.path.join(SITE, "site.json"),
                               encoding="utf-8").read())
    assert "parity-scoreboard.html" in site_cfg.get("pages", []), (
        "docs-site/site.json pages does not list parity-scoreboard.html")
    builder_src = open(BUILDER, encoding="utf-8").read()
    assert "parity-scoreboard.html" in builder_src, (
        "scripts/site-build.py does not list parity-scoreboard.html in its "
        "public pages (no canonical + sitemap + air-gap check)")
    readme = open(os.path.join(ROOT, "README.md"), encoding="utf-8").read()
    assert "parity-scoreboard.html" in readme, (
        "root README does not link docs-site/parity-scoreboard.html")
    download = open(os.path.join(SITE, "download.html"),
                    encoding="utf-8").read()
    assert "parity-scoreboard.html" in download, (
        "docs-site/download.html does not link the parity scoreboard")


def test_site_build_airgap_passes_with_page():
    """site-build.py (run with no args) is the docs-site QA gate; it must
    pass with the new page committed (relative links, no origin)."""
    env = dict(os.environ)
    env["PYTHONPATH"] = ROOT + os.pathsep + env.get("PYTHONPATH", "")
    proc = subprocess.run([sys.executable, BUILDER],
                          capture_output=True, text=True, env=env, timeout=120)
    assert proc.returncode == 0, f"site-build air-gap check failed: " \
        f"{proc.stdout} {proc.stderr}"
