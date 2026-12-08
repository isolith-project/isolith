#!/usr/bin/env python3
"""CONTRIB-FAST-LANE: touched-crate resolution for the PR fast lane.

The PR job must run fmt, clippy and tests targeted at the crates a pull
request actually touches, not the whole workspace. `scripts/ci/touched-crates.sh`
is that resolver; this test pins its behaviour with a throwaway git repo so the
fast lane's scope logic cannot drift underneath the workflows that depend on it.

Cases pinned:
1. no base sha          -> prints ALL (non-PR runs do the full matrix)
2. docs-only change     -> prints nothing (fmt-only lane)
3. one crate changed    -> prints `-p <crate>` for exactly that crate
4. Cargo.lock changed   -> prints ALL (root build file invalidates scoping)
5. Cargo.toml changed   -> prints ALL
6. rust-toolchain.toml  -> prints ALL
"""

import os
import subprocess
import sys
import tempfile

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SCRIPT = os.path.join(REPO, "scripts", "ci", "touched-crates.sh")


def git(repo, *args, check=True, capture=True):
    r = subprocess.run(
        ["git", "-C", repo] + list(args), check=check, capture_output=capture, text=True
    )
    return r.stdout.strip() if capture else r


def make_repo():
    tmp = tempfile.mkdtemp(prefix="contrib-fastlane-")
    subprocess.run(["git", "init", "-q", "-b", "main", tmp], check=True)
    subprocess.run(
        ["git", "-C", tmp, "config", "user.email", "t@t"], check=True
    )
    subprocess.run(["git", "-C", tmp, "config", "user.name", "t"], check=True)

    def w(path, content):
        full = os.path.join(tmp, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "w") as f:
            f.write(content)

    w("Cargo.toml", "[workspace]\nmembers = [\"crates/oep-a\", \"crates/oep-b\"]\n")
    w("Cargo.lock", "version = 3\n")
    w("rust-toolchain.toml", "[toolchain]\nchannel = \"1.98.1\"\n")
    w("crates/oep-a/Cargo.toml", "[package]\nname = \"oep-a\"\nversion = \"0.1.0\"\n")
    w("crates/oep-a/src/lib.rs", "pub fn a() {}\n")
    w("crates/oep-b/Cargo.toml", "[package]\nname = \"oep-b\"\nversion = \"0.1.0\"\n")
    w("crates/oep-b/src/lib.rs", "pub fn b() {}\n")
    git(tmp, "add", "-A")
    git(tmp, "commit", "-qm", "base")
    return tmp, git(tmp, "rev-parse", "HEAD")


def run_script(repo, base):
    # script reads from the repo's HEAD (cwd); diff base..HEAD
    r = subprocess.run(
        ["bash", SCRIPT, base], capture_output=True, text=True, cwd=repo
    )
    assert r.returncode == 0, r.stderr
    return r.stdout.strip()


def test_no_base_prints_all():
    tmp, base = make_repo()
    git(tmp, "checkout", "-q", "main")
    out = run_script(tmp, "")
    assert out == "ALL", out


def test_docs_only_prints_nothing():
    tmp, base = make_repo()
    with open(os.path.join(tmp, "README.md"), "a") as f:
        f.write("\nnote\n")
    git(tmp, "add", "-A")
    git(tmp, "commit", "-qm", "docs")
    head = git(tmp, "rev-parse", "HEAD")
    out = run_script(tmp, base)
    assert out == "", repr(out)


def test_single_crate():
    tmp, base = make_repo()
    with open(os.path.join(tmp, "crates/oep-b/src/lib.rs"), "a") as f:
        f.write("\npub fn b2() {}\n")
    git(tmp, "add", "-A")
    git(tmp, "commit", "-qm", "b change")
    head = git(tmp, "rev-parse", "HEAD")
    out = run_script(tmp, base)
    assert out == "-p oep-b", out


def test_cargo_lock_is_all():
    tmp, base = make_repo()
    with open(os.path.join(tmp, "Cargo.lock"), "a") as f:
        f.write("# dep\n")
    git(tmp, "add", "-A")
    git(tmp, "commit", "-qm", "lock change")
    head = git(tmp, "rev-parse", "HEAD")
    out = run_script(tmp, base)
    assert out == "ALL", out


def test_cargo_toml_is_all():
    tmp, base = make_repo()
    with open(os.path.join(tmp, "Cargo.toml"), "a") as f:
        f.write("# members note\n")
    git(tmp, "add", "-A")
    git(tmp, "commit", "-qm", "manifest change")
    head = git(tmp, "rev-parse", "HEAD")
    out = run_script(tmp, base)
    assert out == "ALL", out


def test_toolchain_is_all():
    tmp, base = make_repo()
    with open(os.path.join(tmp, "rust-toolchain.toml"), "a") as f:
        f.write("# note\n")
    git(tmp, "add", "-A")
    git(tmp, "commit", "-qm", "toolchain change")
    head = git(tmp, "rev-parse", "HEAD")
    out = run_script(tmp, base)
    assert out == "ALL", out


def test_scripts_change_is_all():
    # A PR that edits contributor tooling (scripts/) must see the FULL matrix
    # itself, because it can change what CI runs anywhere in the repo.
    tmp, base = make_repo()
    w = os.path.join(tmp, "scripts", "ci", "tool.sh")
    os.makedirs(os.path.dirname(w), exist_ok=True)
    with open(w, "w") as f:
        f.write("#!/bin/sh\necho hi\n")
    git(tmp, "add", "-A")
    git(tmp, "commit", "-qm", "tooling change")
    head = git(tmp, "rev-parse", "HEAD")
    out = run_script(tmp, base)
    assert out == "ALL", out


def test_github_workflow_change_is_all():
    # A PR that edits .github/ workflows must see the FULL matrix itself.
    tmp, base = make_repo()
    w = os.path.join(tmp, ".github", "workflows", "x.yaml")
    os.makedirs(os.path.dirname(w), exist_ok=True)
    with open(w, "w") as f:
        f.write("name: x\non: push\n")
    git(tmp, "add", "-A")
    git(tmp, "commit", "-qm", "workflow change")
    head = git(tmp, "rev-parse", "HEAD")
    out = run_script(tmp, base)
    assert out == "ALL", out


if __name__ == "__main__":
    g = globals()
    tests = [g[k] for k in sorted(g) if k.startswith("test_")]
    for t in tests:
        t()
        print("ok", t.__name__)
    print("%d touched-crates tests passed" % len(tests))
