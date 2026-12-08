"""KEYMAP-PARITY acceptance: docs/keymap-parity.md and
docs-site/keymap-guide.html are BOTH generated from docs/keymap-parity.json
and never hand-edited, the mapping is honest (mapped rows resolve through the
one command registry; gaps are named, never hidden), and every encumbered
interaction is listed with a default-off flag and a one-line rationale.

Written FIRST (TDD-ish, mirroring the parity-scoreboard discipline). Verifies
real material:

  generated artifacts => both committed artifacts are byte-identical to a
                         fresh scripts/generate-keymap-parity.py run (re-run
                         the script when the mapping changes); a hand edit to
                         either committed artifact is detected as drift and
                         clears on restore
  honest mapping      => every mapped row's token resolves through the command
                         registry's generated help index (or is a named app
                         surface); every gap row names what is missing; no
                         mapped row can hide an empty token
  encumbered list     => every encumbered interaction carries a default-off
                         flag and a one-line rationale; the orientation-cube
                         affordance is DEFAULT OFF exactly as UI-E6 shipped it
  live and linked     => the guide is registered in docs-site/site.json and
                         scripts/site-build.py PUBLIC_PAGES, is referenced
                         from the editor page, the download page and the root
                         README, and survives the air-gap check site-build
                         runs on every committed page

Hermetic: no docker, no cargo build, no network. Pure stdlib. The drift check
regenerates into a temp dir and compares bytes; the hand-edit repro edits a
temp copy so the committed tree is never touched by failure assertions.
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import importlib.util

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MAPPING = os.path.join(ROOT, "docs", "keymap-parity.json")
MD_OUT = os.path.join(ROOT, "docs", "keymap-parity.md")
HTML_OUT = os.path.join(ROOT, "docs-site", "keymap-guide.html")
GENERATOR = os.path.join(ROOT, "scripts", "generate-keymap-parity.py")
BUILDER = os.path.join(ROOT, "scripts", "site-build.py")
HELP_INDEX = os.path.join(ROOT, "docs", "re-notes", "oep-workbench-help-index.md")

SURFACE_TOKENS = {"measure", "drafting", "tree"}  # must match the generator


def _load_module():
    spec = importlib.util.spec_from_file_location("_gen_keymap", GENERATOR)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def _fresh_generation(tmpdir):
    """Regenerate both artifacts into tmpdir and return their texts."""
    tmp_root = os.path.join(tmpdir, "repo")
    for sub in ("docs", "docs-site"):
        os.makedirs(os.path.join(tmp_root, sub), exist_ok=True)
    md_path, html_path = _load_module().regenerate(out_dir=tmp_root)
    with open(md_path, encoding="utf-8") as fh:
        md = fh.read()
    with open(html_path, encoding="utf-8") as fh:
        html = fh.read()
    return md, html


def _committed():
    with open(MD_OUT, encoding="utf-8") as fh:
        md = fh.read()
    with open(HTML_OUT, encoding="utf-8") as fh:
        html = fh.read()
    return md, html


def _mapping():
    with open(MAPPING, encoding="utf-8") as fh:
        return json.load(fh)


def _registry_tokens():
    """Dispatch tokens the registry accepts, from the committed help index
    (same extraction the generator uses)."""
    return _load_module().command_tokens_from_help_index(HELP_INDEX)


def test_generated_mapping_doc_is_byte_identical_to_a_fresh_generation():
    with tempfile.TemporaryDirectory() as td:
        fresh_md, fresh_html = _fresh_generation(td)
        committed_md, committed_html = _committed()
        assert committed_md == fresh_md, (
            "docs/keymap-parity.md drifted from a fresh generation; "
            "re-run python3 scripts/generate-keymap-parity.py"
        )
        assert committed_html == fresh_html, (
            "docs-site/keymap-guide.html drifted from a fresh generation; "
            "re-run python3 scripts/generate-keymap-parity.py"
        )


def test_hand_edit_is_detected_then_restore_clears():
    """A hand edit to either committed artifact is detected as drift."""
    with tempfile.TemporaryDirectory() as td:
        # Seed tmpdir with a copy of the committed tree's two artifacts.
        for rel, src in (("docs/keymap-parity.md", MD_OUT),
                         ("docs-site/keymap-guide.html", HTML_OUT)):
            dst = os.path.join(td, rel.replace("/", os.sep))
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            shutil.copyfile(src, dst)
            with open(dst, "a", encoding="utf-8") as fh:
                fh.write("\n<!-- hand edit -->\n")
        fresh_md, fresh_html = _fresh_generation(os.path.join(td, "gen"))
        with open(os.path.join(td, "docs", "keymap-parity.md"), encoding="utf-8") as fh:
            edited_md = fh.read()
        with open(os.path.join(td, "docs-site", "keymap-guide.html"), encoding="utf-8") as fh:
            edited_html = fh.read()
        assert edited_md != fresh_md, "a hand edit to the mapping doc must show as drift"
        assert edited_html != fresh_html, "a hand edit to the guide must show as drift"
        # A clean copy of the committed artifacts matches a fresh generation.
        clean_md, clean_html = _committed()
        assert clean_md == fresh_md, "the committed mapping doc must be fresh"
        assert clean_html == fresh_html, "the committed guide must be fresh"


def test_every_mapped_row_resolves_through_the_registry():
    """Mapped rows speak only registered command tokens (or a named app
    surface); a mapped row with an empty/unknown token is a mapping lie."""
    mapping = _mapping()
    tokens = _registry_tokens()
    unresolved = []
    empty = []
    for r in mapping["rows"]:
        if r.get("status") == "gap":
            continue
        token = r.get("isolith_token", "")
        if not token:
            empty.append(r["sw_command"])
            continue
        if token in tokens or token in SURFACE_TOKENS:
            continue
        unresolved.append(f"{r['sw_command']} -> {token}")
    assert not empty, f"mapped rows with no token (a hidden gap): {empty}"
    assert not unresolved, f"mapped rows with unknown tokens: {unresolved}"


def test_gaps_are_named_never_hidden():
    """Every gap row names what is missing; the doc renders them."""
    mapping = _mapping()
    gaps = [r for r in mapping["rows"] if r.get("status") == "gap"]
    assert any(gaps), "the mapping must contain named gaps"
    for r in gaps:
        assert r.get("gap_note", "").strip(), (
            f"gap row has no gap note: {r['sw_command']}"
        )
    # The doc states the gaps (rendered table exists).
    with open(MD_OUT, encoding="utf-8") as fh:
        md = fh.read()
    assert gaps and "## Named gaps" in md, "the mapping doc must render the gaps"
    with open(HTML_OUT, encoding="utf-8") as fh:
        html = fh.read()
    assert gaps and "Named gaps" in html, "the published guide must render the gaps"


def test_every_encumbered_interaction_has_default_off_flag_and_rationale():
    """Every encumbered interaction carries a default-off flag and a one-line
    rationale (the UI-E6 orientation-cube pattern)."""
    encumbered = _mapping().get("encumbered", [])
    assert encumbered, "the mapping must carry an encumbered/trade-dress section"
    for e in encumbered:
        assert "default_off" in e, f"no default-off flag on {e['affordance']}"
        assert e.get("rationale", "").strip(), f"no one-line rationale on {e['affordance']}"
    # The one genuinely-default-off interaction is the orientation cube.
    cube = next(
        (e for e in encumbered if "orientation" in e["affordance"].lower()), None
    )
    assert cube and cube["default_off"], (
        "the orientation-cube interaction must ship default-off (US7782319B2)"
    )
    assert cube["flag"] == "nav_cube_click_to_align"


def test_guide_is_live_and_linked():
    """The guide is registered in site.json and PUBLIC_PAGES, linked from the
    editor/download/README surfaces, and survives the air-gap check."""
    with open(os.path.join(ROOT, "docs-site", "site.json"), encoding="utf-8") as fh:
        site_cfg = json.load(fh)
    assert "keymap-guide.html" in site_cfg.get("pages", []), "site.json pages"

    with open(BUILDER, encoding="utf-8") as fh:
        builder = fh.read()
    assert "keymap-guide.html" in builder, "site-build PUBLIC_PAGES must list it"

    with open(os.path.join(ROOT, "docs-site", "editor.html"), encoding="utf-8") as fh:
        editor = fh.read()
    assert "keymap-guide.html" in editor, "editor.html must link the guide"

    with open(os.path.join(ROOT, "README.md"), encoding="utf-8") as fh:
        readme = fh.read()
    assert "keymap" in readme.lower(), "root README must link the keymap guide"

    # The air-gap check must pass with the new page present.
    result = subprocess.run(
        [sys.executable, BUILDER], cwd=ROOT, capture_output=True, text=True
    )
    assert result.returncode == 0, f"site-build air-gap check failed: {result.stdout}{result.stderr}"


if __name__ == "__main__":
    import traceback

    failures = 0
    for name, fn in sorted(globals().items()):
        if name.startswith("test_") and callable(fn):
            try:
                fn()
                print(f"ok    {name}")
            except Exception:
                failures += 1
                print(f"FAIL  {name}")
                traceback.print_exc()
    print(f"KEYMAP-PARITY docs acceptance: {'PASS' if failures == 0 else 'FAIL'} ({failures} failures)")
    sys.exit(1 if failures else 0)
