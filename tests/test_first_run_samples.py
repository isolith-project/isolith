#!/usr/bin/env python3
"""FIRST-RUN SAMPLES acceptance (independent, stdlib + engine commands).

The three bundled sample documents under `examples/` must exist, parse as
their canonical formats, be under 2 MB total, contain only OUR geometry and
not embed any third-party licensed font file, and - the key reproducibility
bar - the committed files must be EXACTLY what `examples/regen.sh` produces
(byte-identical regeneration from engine commands), with the assembly mates
solving through the workbench as a documented numeric check built into the
generator (residual < 1e-6 printed by `gen_first_run_assembly`).

Legs:

1. **structural** (stdlib): bracket part document (sketch, variable set,
   extrude, fillet, hole features + a drawing sheet with a title block), the
   two-part assembly document with its mates set, and the drawing exports
   (SVG + PDF), plus the total size budget (< 2 MB) and the no-embedded-font
   rule (the SVG names a generic sans-serif family and the PDF names PDF
   base-14 Helvetica; neither file carries an embedded font stream).
2. **reproducible byte-identity** (engine commands): `examples/regen.sh`
   regenerates all three from the same commands and its `--check` mode exits 0
   only when the fresh output is byte-identical to the committed files. The
   assembly generator solves the mates as part of that run and fails on any
   residual >= 1e-6.
"""

import json
import os
import subprocess
import sys
import xml.etree.ElementTree as ET

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
EXAMPLES = os.path.join(REPO, "examples")
BRACKET_DOC = os.path.join(EXAMPLES, "bracket", "bracket.oepdoc")
BRACKET_SVG = os.path.join(EXAMPLES, "bracket", "bracket-drawing.svg")
BRACKET_PDF = os.path.join(EXAMPLES, "bracket", "bracket-drawing.pdf")
ASSEMBLY_DOC = os.path.join(EXAMPLES, "assembly", "assembly.oepdoc")
ASSEMBLY_CONSTRAINTS = os.path.join(EXAMPLES, "assembly", "assembly.constraints.json")

SIZE_BUDGET_BYTES = 2 * 1024 * 1024

SAMPLE_FILES = [
    BRACKET_DOC,
    BRACKET_SVG,
    BRACKET_PDF,
    ASSEMBLY_DOC,
    ASSEMBLY_CONSTRAINTS,
]


def _load_json(path):
    with open(path, encoding="utf-8") as fh:
        return json.load(fh)


def test_all_three_sample_files_exist():
    for p in SAMPLE_FILES:
        assert os.path.isfile(p), "missing sample file: %s" % p


def test_total_size_under_2mb():
    total = sum(os.path.getsize(p) for p in SAMPLE_FILES)
    assert total < SIZE_BUDGET_BYTES, "samples total %d bytes >= 2 MB" % total


def test_bracket_part_has_sketch_extrude_fillet_and_holes():
    doc = _load_json(BRACKET_DOC)
    assert doc["format"] == "oep-geo", doc.get("format")
    assert doc["version"] == 2, doc.get("version")
    assert doc["units"] == "mm"
    assert len(doc["parts"]) == 1
    part = doc["parts"][0]
    assert part["id"] == "oep-part-bracket"
    assert part["name"] == "bracket"
    assert part["part_number"] == "ISO-BKT-001"
    kinds = {f["kind"] for f in doc["features"]}
    assert {"Sketch", "VariableSet", "Extrude", "Fillet", "Hole"} <= kinds, kinds


def test_bracket_drawing_sheet_has_title_block():
    doc = _load_json(BRACKET_DOC)
    assert len(doc["drawings"]) == 1, "the bracket sample carries one drawing"
    drawing = doc["drawings"][0]
    assert len(drawing["sheets"]) == 1
    sheet = drawing["sheets"][0]
    assert sheet["size"] == {"width_mm": 297, "height_mm": 210}  # A4 landscape
    assert sheet["projection"] == "third_angle"
    tb = sheet["title_block"]
    assert tb["title"] == "Bracket"
    assert tb["part_number"] == "ISO-BKT-001"
    assert len(sheet["views"]) == 3
    assert len(sheet["dimensions"]) == 3


def test_assembly_has_two_parts_and_four_mates():
    doc = _load_json(ASSEMBLY_DOC)
    assert doc["format"] == "oep-geo", doc.get("format")
    assert doc["version"] == 2, doc.get("version")
    assert len(doc["parts"]) == 2, doc["parts"]
    assert len(doc["assemblies"]) == 1
    asm = doc["assemblies"][0]
    assert asm["id"] == "oep-assembly-fixture"
    assert len(asm["instances"]) == 2

    cset = _load_json(ASSEMBLY_CONSTRAINTS)
    assert cset["format"] == "oep-assem-constraints", cset.get("format")
    assert cset["version"] == 1, cset.get("version")
    assert cset["assembly"] == "oep-assembly-fixture"
    assert len(cset["mates"]) == 4, cset["mates"]


def test_drawing_exports_have_no_embedded_font():
    svg = open(BRACKET_SVG, encoding="utf-8").read()
    root = ET.fromstring(svg)
    # The SVG names a generic sans-serif font family via the `font-family`
    # attribute or style; it must never embed font data (no <style> with a
    # @font-face data payload).
    assert "@font-face" not in svg, "SVG must not embed a font"
    for node in root.iter():
        fam = node.attrib.get("font-family")
        if fam is None:
            continue
        assert "sans-serif" in fam or "Helvetica" in fam, fam

    pdf = open(BRACKET_PDF, "rb").read()
    assert pdf.startswith(b"%PDF-1.4\n")
    assert b"/BaseFont /Helvetica" in pdf, "PDF uses base-14 Helvetica by name"
    # A base-14 font is referenced by name, not embedded: no FontFile stream.
    assert b"FontFile" not in pdf, "PDF must not embed a font file"


def _run_regen_check():
    script = os.path.join(EXAMPLES, "regen.sh")
    assert os.path.isfile(script), "examples/regen.sh must exist"
    r = subprocess.run(
        ["bash", script, "--check"],
        cwd=REPO,
        capture_output=True,
        text=True,
        timeout=1800,
    )
    return r.returncode, r.stdout, r.stderr


def test_regen_reproduces_files_byte_identically():
    rc, out, err = _run_regen_check()
    assert rc == 0, "regen --check failed:\n%s\n%s" % (out, err)
    assert "byte-identical" in out, out
    assert "solve ok" in out, "assembly generator must solve as a self-check:\n%s" % out


if __name__ == "__main__":  # allow `python3 tests/test_first_run_samples.py`
    failures = 0
    for name, fn in sorted(globals().items()):
        if name.startswith("test_") and callable(fn):
            try:
                fn()
                print("PASS %s" % name)
            except Exception as e:  # noqa: BLE001 - acceptance runner
                failures += 1
                print("FAIL %s: %s" % (name, e))
    sys.exit(1 if failures else 0)
