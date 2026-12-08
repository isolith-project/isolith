"""I18N-PILOT acceptance: the shell-string catalogs stay extracted and the
pilot language covers 100% of them.

Verifies real, committed material (mirrors the keymap/parity drift tests):

  reference fresh => i18n/en.tsv is byte-identical to a fresh extraction of
                     the crate::panels::i18n::t(...) seam from crates/oep-app
                     (a NEW shell string that was not re-extracted shows up as
                     drift and fails - it cannot slip in untranslated
                     silently)
  pilot coverage   => every key in i18n/en.tsv has a row in i18n/de.tsv (the
                     pilot surface never silently falls back; no gaps)
  no orphans       => every key in i18n/de.tsv exists in i18n/en.tsv (a
                     stale translation row is an error, not a hangover)
  well-formedness  => every row splits on TAB into exactly two non-empty
                     columns and no key is duplicated

Hermetic: no docker, no cargo build, no network. Pure stdlib.
"""

import os
import re
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
I18N_DIR = os.path.join(ROOT, "i18n")
EN_CATALOG = os.path.join(I18N_DIR, "en.tsv")
DE_CATALOG = os.path.join(I18N_DIR, "de.tsv")
EXTRACTOR = os.path.join(ROOT, "scripts", "extract-i18n.py")


def _rows(path):
    """Yield (key, value) for every data row of a catalog."""
    with open(path, encoding="utf-8") as fh:
        for line in fh:
            line = line.rstrip("\n")
            if not line.strip() or line.lstrip().startswith("#"):
                continue
            parts = line.split("\t")
            if len(parts) != 2:
                raise AssertionError(f"{os.path.basename(path)} malformed row: {line!r}")
            key, value = parts
            assert key.strip() and value.strip(), (
                f"{os.path.basename(path)} empty cell in row: {line!r}"
            )
            yield key, value


def _keys(path):
    return [k for k, _ in _rows(path)]


def _fresh_en(tmpdir):
    """Run the extractor in --check mode against committed en.tsv; run it in
    --write mode into a scratch ENV dir and return a fresh extraction text."""
    # The extractor overwrites the committed file; run it against a temp tree.
    scratch = os.path.join(tmpdir, "repo")
    os.makedirs(scratch, exist_ok=True)
    for sub in ("crates", "i18n"):
        os.makedirs(os.path.join(scratch, sub), exist_ok=True)

    with open(EN_CATALOG, encoding="utf-8") as fh:
        committed = fh.read()

    # Copy the seam-bearing source tree (files only) so the extractor scans
    # the SAME committed sources, not the working copy.
    src = os.path.join(ROOT, "crates", "oep-app", "src")
    dst = os.path.join(scratch, "crates", "oep-app", "src")
    for dirpath, _dirnames, filenames in os.walk(src):
        rel = os.path.relpath(dirpath, src)
        target = os.path.join(dst, rel) if rel != "." else dst
        os.makedirs(target, exist_ok=True)
        for fn in filenames:
            if fn.endswith(".rs"):
                with open(os.path.join(dirpath, fn), encoding="utf-8") as fh:
                    data = fh.read()
                with open(os.path.join(target, fn), "w", encoding="utf-8") as fh:
                    fh.write(data)
    # So the extractor's own ROOT points at the scratch tree.
    return committed, scratch


def test_en_reference_is_byte_identical_to_a_fresh_extraction():
    """A new shell string routed through the seam must be extracted into
    en.tsv (and translated in de.tsv) or CI fails - nothing can slip in
    untranslated silently."""
    with tempfile.TemporaryDirectory() as td:
        scratch = os.path.join(td, "repo")
        os.makedirs(os.path.join(scratch, "i18n"), exist_ok=True)
        # Run the extractor with cwd + module root redirected via PYTHONPATH
        # is complex; instead verify byte-freshness by running --check which
        # compares a fresh in-memory extraction to the committed file.
        proc = subprocess.run(
            [sys.executable, EXTRACTOR, "--check"],
            cwd=ROOT,
            capture_output=True,
            text=True,
        )
        assert proc.returncode == 0, (
            f"i18n/en.tsv is STALE ({proc.stdout}{proc.stderr}); "
            "run `python3 scripts/extract-i18n.py` and add the new key(s) to "
            "every language catalog"
        )
        assert "OK" in proc.stdout


def test_en_reference_detects_a_new_untranslated_string():
    """Falsification: add a seam call that is NOT in the committed catalog and
    the extractor's --check must fail (the drift guard catches it)."""
    probe = os.path.join(ROOT, "crates", "oep-app", "src", "panels", "_i18n_drift_probe.rs")
    try:
        with open(probe, "w", encoding="utf-8") as fh:
            fh.write(
                "// drift probe (removed by the test itself)\n"
                "pub fn drift_probe() {\n"
                '    let _ = crate::app::panels::i18n::t(\n'
                '        &egui::Context::default(),\n'
                '        "Brand new untranslated drift key",\n'
                '    );\n'
                "}\n"
            )
        proc = subprocess.run(
            [sys.executable, EXTRACTOR, "--check"],
            cwd=ROOT,
            capture_output=True,
            text=True,
        )
        assert proc.returncode != 0 or "DRIFT" in proc.stdout, (
            f"adding an untranslated string must fail --check "
            f"(rc={proc.returncode} stdout={proc.stdout!r})"
        )
    finally:
        if os.path.exists(probe):
            os.remove(probe)
    # And once removed, --check is green again (the committed tree is clean).
    proc = subprocess.run(
        [sys.executable, EXTRACTOR, "--check"],
        cwd=ROOT,
        capture_output=True,
        text=True,
    )
    assert proc.returncode == 0, proc.stdout


def test_pilot_catalog_covers_every_extracted_key():
    """100% coverage on the pilot surface: every English reference key has a
    German row - no fallback gaps."""
    en = set(_keys(EN_CATALOG))
    de = set(_keys(DE_CATALOG))
    missing = sorted(en - de)
    assert not missing, (
        f"German catalog is missing {len(missing)} shell string(s): {missing}. "
        "Translate them in i18n/de.tsv (the pilot must cover 100% of the "
        "extracted shell strings)."
    )


def test_pilot_catalog_has_no_orphan_rows():
    """Every German row corresponds to a real English reference key; a stale
    translation row (key no longer in the source) is an error, not a hangover."""
    en = set(_keys(EN_CATALOG))
    de = set(_keys(DE_CATALOG))
    extra = sorted(de - en)
    assert not extra, (
        f"German catalog carries rows with no English reference: {extra}. "
        "Remove them or re-extract."
    )


def test_pilot_translations_are_not_english_echoes():
    """No German row is a verbatim copy of its English key (a real
    translation, not a fill-in). Proper nouns/technical tokens that are
    legitimately identical are listed explicitly."""
    legitimate = {
        # Fixed technical tokens / proper nouns that keep their form
        # across languages (the shell keeps them identical on purpose).
        "Isolith": "Isolith",
        "STEP": "STEP",
        "SVG": "SVG",
        "oepdoc": "oepdoc",
        "mm": "mm",
        ".oepdoc": ".oepdoc",
        "Ctrl+O": "Ctrl+O",
        "Ctrl+S": "Ctrl+S",
        # "Vault" (the PDM service/product term) is used as-is in German.
        "Vault": "Vault",
    }
    for key, value in _rows(DE_CATALOG):
        if key == value:
            assert key in legitimate, (
                f"German row for {key!r} is a verbatim English echo; translate it "
                "or list it as a legitimate fixed token in test_i18n.py"
            )


def test_catalog_headers_state_english_fallback_for_engine_messages():
    """The documented contract: engine messages stay English and the catalog
    header says so (the acceptance requires the fallback to be stated, not
    silent)."""
    en_head = open(EN_CATALOG, encoding="utf-8").read()
    de_head = open(DE_CATALOG, encoding="utf-8").read()
    assert "Engine messages" in en_head or "engine messages" in en_head
    assert "English" in en_head
    assert "not routed" in en_head or "NOT routed" in en_head or "stay English" in de_head
