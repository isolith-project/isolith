#!/usr/bin/env python3
"""Paper-trail relocation contract (2026-12-02).

The internal paper trail lives in the NAS archive. The repository keeps
product source, product documentation and the product verification that
acceptance tests assert. This test guards the boundary without needing the
archive mounted: archive-content verification runs only when
OEP_PAPER_ARCHIVE is set.
"""
import importlib.util
import os
from pathlib import Path

import pytest

REPO = Path(__file__).resolve().parents[1]
ARCHIVE = os.environ.get("OEP_PAPER_ARCHIVE")


def test_paper_trail_index_exists():
    text = (REPO / "PAPER-TRAIL.md").read_text(encoding="utf-8")
    assert "01 Archive/Dad/Business/Isolith/99 Archive/paper-trail/" in text
    assert "OEP_PAPER_ARCHIVE" in text
    assert "Retained product verification" in text


def test_wave_policy_names_the_archive():
    text = (REPO / "workstreams/release-engineering/"
            "wave-integration-and-checkpoint-policy.md").read_text(encoding="utf-8")
    assert "## 10. Paper trail records" in text
    assert "OEP_PAPER_ARCHIVE" in text


def test_no_record_lanes_in_tree():
    assert not (REPO / "docs/status/waves").exists()
    assert not (REPO / "integration/port-log.json").exists()
    leftovers = sorted(p.name for p in (REPO / "docs/re-notes").glob("*.md"))
    assert leftovers == ["oep-workbench-help-index.md"], leftovers


def test_wave_checkpoint_refuses_to_default_into_the_repo():
    spec = importlib.util.spec_from_file_location(
        "wave_checkpoint", REPO / "python/oep_tooling/wave_checkpoint.py")
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    assert mod.DEFAULT_DIR is None
    assert mod.selfcheck(str(REPO)) == []


def test_archive_verifies_when_mounted():
    if not ARCHIVE:
        pytest.skip("set OEP_PAPER_ARCHIVE to verify the archive")
    import subprocess
    r = subprocess.run(
        ["python3", str(REPO / "scripts/paper-harness.py"), "verify",
         "--root", ARCHIVE], capture_output=True, text=True)
    assert r.returncode == 0, r.stdout + r.stderr
    assert "missing=0 tampered=0" in r.stdout
