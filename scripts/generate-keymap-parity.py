#!/usr/bin/env python3
"""Generate docs/keymap-parity.md and docs-site/keymap-guide.html from
docs/keymap-parity.json (KEYMAP-PARITY).

The SolidWorks-to-Isolith keymap parity deliverables are BOTH machine
renderings of the one mapping file (docs/keymap-parity.json), never hand
re-written in two places:

  - docs/keymap-parity.md          the mapping doc: the sixty most-used
                                   SolidWorks commands and gestures, each
                                   resolved to an Isolith command or named as
                                   a gap (gaps are stated, never hidden), with
                                   a per-affordance prior-art and trade-dress
                                   note.
  - docs-site/keymap-guide.html    the published "SolidWorks user in ten
                                   minutes" guide, the same rows rendered for
                                   a migration reader.

Honesty rules, matching the parity-scoreboard discipline:

  - a row may NOT claim a mapped Isolith command that is not registered: every
    mapped row's dispatch token must resolve through the Isolith command
    registry (crates/oep-shell/src/commands.rs). The generator validates each
    mapped token against the committed generated help index
    (docs/re-notes/oep-workbench-help-index.md) and fails the build on an
    unknown token, so a mapping cannot drift from the registry.
  - gaps are named: a row with no Isolith command carries a gap_note that says
    what is missing and where it lands; it is rendered, not dropped.
  - every encumbered interaction is listed in the encumbered section with a
    default-off flag and a one-line rationale (the UI-E6 orientation-cube
    pattern: anything that reads on protected subject matter ships behind a
    default-off setting).

If the mapping changes, re-run this script and commit both artifacts
(tests/test_keymap_parity.py fails when either committed artifact drifts from
a fresh generation).

Usage:
    python3 scripts/generate-keymap-parity.py            # write both in place
    python3 scripts/generate-keymap-parity.py --dry-run  # print markdown to stdout
    python3 scripts/generate-keymap-parity.py --out DIR  # write both under DIR

Stdlib only, deterministic output: same input, same bytes. No em dashes
(U+2014) are emitted and every mapping-sourced string is escaped.
"""
from __future__ import annotations

import argparse
import html
import json
import os
import re
import sys

REPO_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MAPPING = os.path.join(REPO_ROOT, "docs", "keymap-parity.json")
HELP_INDEX = os.path.join(REPO_ROOT, "docs", "re-notes", "oep-workbench-help-index.md")
SITE_JSON = os.path.join(REPO_ROOT, "docs-site", "site.json")
MD_OUT = os.path.join(REPO_ROOT, "docs", "keymap-parity.md")
HTML_OUT = os.path.join(REPO_ROOT, "docs-site", "keymap-guide.html")

# Tokens the app speaks that are NOT shell-registry dispatch tokens but name
# real, tested app surfaces (measure surface, drafting sheet surface, model
# tree). These are intentionally allowed for mapped rows; everything else must
# resolve through the one command registry.
SURFACE_TOKENS = {
    "measure",  # UI-C5 viewport measure surface (plain M)
    "drafting", # UI-F1 sheet/drawing surface
    "tree",     # model tree panel
}

# Nav shared by every docs-site page (kept byte-identical to the committed
# pages so the site stays visually uniform).
_NAV = """
<nav class="site">
      <a href="index.html">Home</a>
      <a href="getting-started.html">Getting started</a>
      <a href="admin-guide.html">Admin guide</a>
      <a href="format-matrix.html">Format matrix</a>
      <a href="editor.html">Editor</a>
      <a href="download.html">Download</a>
      <a href="releases.html">Releases</a>
      <a href="license.html">License</a>
      <a href="security.html">Security</a>
      <a href="contact.html">Contact</a>
      <a href="what-it-does-not-do.html">What it does not do</a>
    </nav>"""

_PAGE_TEMPLATE = """<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>SolidWorks user in ten minutes - Isolith</title>
<meta name="description" content="The SolidWorks-to-Isolith keymap parity guide: the sixty most-used SolidWorks commands and gestures mapped to Isolith commands, with every gap and every prior-art / trade-dress note named. Generated from docs/keymap-parity.json, never hand-edited.">
<link rel="stylesheet" href="assets/style.css">
</head>
<body>
<header class="site">
  <div class="wrap">
    <div class="brand"><a href="index.html">Isolith</a><small>documentation</small></div>
    __NAV__
  </div>
</header>

<div class="wrap">
  <p class="kicker">SolidWorks user in ten minutes</p>
  <h1>The SolidWorks keymap, mapped to Isolith</h1>
  <p class="lead">
    If you know SolidWorks, you already know how to drive Isolith. Every
    command, toolbar button, shortcut and CLI call in Isolith resolves through
    one command registry, so a SolidWorks-style keymap is a mapping exercise,
    not a relearning exercise. This page maps the sixty most-used SolidWorks
    commands and gestures to Isolith commands. Where Isolith does not have the
    command yet, the gap is named in plain words - nothing here is silently
    hidden.
  </p>

  <h2>What maps right now</h2>
  <table>
    <thead>
      <tr>
        <th>SolidWorks command</th>
        <th>SolidWorks gesture</th>
        <th>Isolith command</th>
        <th>Note</th>
      </tr>
    </thead>
    <tbody>
      __MAPPED_ROWS__
    </tbody>
  </table>

  <h2>Named gaps</h2>
  <p>
    Isolith does not have a command for these yet. Each row names what is
    missing and where it lands. This is the honest map: a gap you can see is a
    gap you can plan around.
  </p>
  <table>
    <thead>
      <tr>
        <th>SolidWorks command</th>
        <th>SolidWorks gesture</th>
        <th>Why it is a gap</th>
      </tr>
    </thead>
    <tbody>
      __GAP_ROWS__
    </tbody>
  </table>

  <h2>Prior art and trade dress</h2>
  <p>
    Per decision #24, Isolith copies workflows and keymaps, never pixel
    layout. Every interaction is checked here. Anything that reads on
    protected subject matter ships behind a default-off setting - the same
    way UI-E6 handled the orientation cube.
  </p>
  <table>
    <thead>
      <tr>
        <th>Affordance</th>
        <th>Default</th>
        <th>Rationale</th>
      </tr>
    </thead>
    <tbody>
      __ENCUMBERED_ROWS__
    </tbody>
  </table>

  <p><a href="editor.html">Back to the editor</a> - the same honest parity
  words as the <a href="parity-scoreboard.html">CATIA and SolidWorks parity
  scoreboard</a>.</p>
</div>

<footer class="site">
  <div class="wrap">
    Isolith documentation - version __VERSION__. This page is generated from
    <code>docs/keymap-parity.json</code> by
    <code>scripts/generate-keymap-parity.py</code>; edit the mapping, not the
    page. Mapped command tokens are validated against the command registry's
    generated help index.
  </div>
</footer>
</body>
</html>
"""


def read_json(path):
    with open(path, encoding="utf-8") as fh:
        return json.load(fh)


def esc(text):
    return html.escape(str(text), quote=False)


def command_tokens_from_help_index(path):
    """The set of dispatch tokens the registry accepts, read from the
    committed generated help index (itself generated from commands.rs). Every
    command name's first token (text before ':') is a valid dispatch token;
    single-token commands are their own token."""
    text = open(path, encoding="utf-8").read()
    # Index table rows look like: | load:cgr | `load:cgr:PATH` | category | summary |
    # Command names never contain '|' (the usage cell may). Group 1 is the name.
    tokens = set()
    for m in re.finditer(r"^\| ([A-Za-z0-9][A-Za-z0-9:_\-]*) \| `[^`]*` \| [A-Za-z0-9_\-]+ \|", text, re.M):
        name = m.group(1)
        if name == "---":
            continue
        token = name.split(":", 1)[0]
        tokens.add(token)
    return tokens


def validate_mapping(mapping, tokens):
    """Every mapped row's token must resolve through the registry (or be a
    known app surface). A mapped row with an unknown token fails the build."""
    messages = []
    for row in mapping["rows"]:
        token = row.get("isolith_token", "")
        status = row.get("status", "gap")
        if status == "gap":
            continue
        if not token:
            messages.append(f"mapped row has no token: {row['sw_command']}")
            continue
        if token in tokens or token in SURFACE_TOKENS:
            continue
        messages.append(
            f"mapped row '{row['sw_command']}' token '{token}' is not a registered "
            f"command token (registry: {sorted(tokens)})"
        )
    return messages


def mapped_rows(mapping):
    return [r for r in mapping["rows"] if r.get("status") != "gap"]


def gap_rows(mapping):
    return [r for r in mapping["rows"] if r.get("status") == "gap"]


def render_mapped_row(r):
    cmd = r.get("isolith_command") or ""
    token = r.get("isolith_token", "")
    note = r.get("gap_note") or ""
    # Show the canonical command name; add the dispatch token only when they
    # differ (e.g. token "sk" with command "sk:line").
    cell = f"<code>{esc(token)}</code> {esc(cmd)}".strip() if token and token != cmd else f"<code>{esc(cmd)}</code>"
    return (
        "      <tr>\n"
        f"        <td><strong>{esc(r['sw_command'])}</strong></td>\n"
        f"        <td>{esc(r.get('sw_gesture', ''))}</td>\n"
        f"        <td>{cell}</td>\n"
        f"        <td>{esc(note)}</td>\n"
        "      </tr>"
    )


def render_gap_row(r):
    return (
        "      <tr>\n"
        f"        <td><strong>{esc(r['sw_command'])}</strong></td>\n"
        f"        <td>{esc(r.get('sw_gesture', ''))}</td>\n"
        f"        <td>{esc(r.get('gap_note', ''))}</td>\n"
        "      </tr>"
    )


def render_encumbered_row(e):
    flag = e.get("flag") or "none"
    default = "DEFAULT OFF" if e.get("default_off") else "on"
    return (
        "      <tr>\n"
        f"        <td><strong>{esc(e['affordance'])}</strong></td>\n"
        f"        <td><code>{esc(default)}</code> <code>{esc(flag)}</code></td>\n"
        f"        <td>{esc(e.get('rationale', ''))}</td>\n"
        "      </tr>"
    )


def render_markdown(mapping, tokens):
    """The mapping doc (docs/keymap-parity.md), generated from the same JSON."""
    lines = []
    lines.append("# SolidWorks to Isolith keymap parity")
    lines.append("")
    lines.append(
        "**Generated from `docs/keymap-parity.json` by "
        "`scripts/generate-keymap-parity.py`. Do not hand-edit.**"
    )
    lines.append("")
    lines.append(
        "Isolith's command registry resolves every menu item, toolbar button, "
        "shortcut and CLI call to one token path. This is the map from the "
        "sixty most-used SolidWorks commands and gestures to that registry. "
        "It copies workflows and keymaps, never pixel layout (decision #24); "
        "every affordance carries a prior-art and trade-dress note, and "
        "anything encumbered ships behind a default-off setting."
    )
    lines.append("")

    mapped = mapped_rows(mapping)
    gaps = gap_rows(mapping)
    lines.append(f"## Mapped now ({len(mapped)})")
    lines.append("")
    lines.append("| SolidWorks command | SolidWorks gesture | Isolith command | Note |")
    lines.append("| --- | --- | --- | --- |")
    for r in mapped:
        cmd = r.get("isolith_command") or ""
        token = r.get("isolith_token", "")
        note = (r.get("gap_note") or "").replace("\n", " ")
        cell = f"{md(token)} {md(cmd)}".strip() if token and token != cmd else md(cmd)
        lines.append(
            f"| {md(r['sw_command'])} | {md(r.get('sw_gesture', ''))} | "
            f"{cell} | {md(note)} |"
        )
    lines.append("")
    lines.append(f"## Named gaps ({len(gaps)})")
    lines.append("")
    lines.append(
        "Isolith does not have a command for these yet. Every gap is stated, "
        "never hidden, so it can be planned around."
    )
    lines.append("")
    lines.append("| SolidWorks command | SolidWorks gesture | Why it is a gap |")
    lines.append("| --- | --- | --- |")
    for r in gaps:
        lines.append(
            f"| {md(r['sw_command'])} | {md(r.get('sw_gesture', ''))} | "
            f"{md(r.get('gap_note', ''))} |"
        )
    lines.append("")
    lines.append("## Prior art and trade dress")
    lines.append("")
    lines.append(
        "Per decision #24, workflows and keymaps are copied, pixel layout is "
        "never. The registry validation below resolves every mapped token "
        "through the command registry's generated help index."
    )
    lines.append("")
    lines.append("| Affordance | Default | Rationale |")
    lines.append("| --- | --- | --- |")
    for e in mapping.get("encumbered", []):
        flag = e.get("flag") or "none"
        default = "DEFAULT OFF" if e.get("default_off") else "on"
        lines.append(
            f"| {md(e['affordance'])} | `{md(default)}` `{md(flag)}` | "
            f"{md(e.get('rationale', ''))} |"
        )
    lines.append("")
    lines.append("## Registry validation")
    lines.append("")
    lines.append(f"- mapped rows: {len(mapped)}; gaps: {len(gaps)}")
    lines.append(f"- registry dispatch tokens consulted: {len(tokens)}")
    lines.append("- tokens marked as app surfaces: " + ", ".join(sorted(SURFACE_TOKENS)))
    lines.append("")
    return "\n".join(lines)


def render_html(mapping, site_cfg, tokens):
    version = site_cfg.get("version", "")
    mapped = mapped_rows(mapping)
    gaps = gap_rows(mapping)
    encumbered = mapping.get("encumbered", [])
    return (
        _PAGE_TEMPLATE
        .replace("__NAV__", _NAV)
        .replace("__VERSION__", esc(version))
        .replace("__MAPPED_ROWS__", "\n".join(render_mapped_row(r) for r in mapped))
        .replace("__GAP_ROWS__", "\n".join(render_gap_row(r) for r in gaps))
        .replace(
            "__ENCUMBERED_ROWS__",
            "\n".join(render_encumbered_row(e) for e in encumbered),
        )
    )


def md(text):
    """Escape a cell for markdown tables (pipes and newlines)."""
    return str(text).replace("|", "\\|").replace("\n", " ").replace("\r", " ")


def regenerate(out_dir=REPO_ROOT):
    """Write both committed artifacts under out_dir (default: the repo)."""
    mapping = read_json(MAPPING)
    site_cfg = read_json(SITE_JSON) if os.path.isfile(SITE_JSON) else {}
    tokens = command_tokens_from_help_index(HELP_INDEX)
    errors = validate_mapping(mapping, tokens)
    if errors:
        raise SystemExit("\n".join(errors))

    md_path = os.path.join(out_dir, "docs", "keymap-parity.md")
    html_path = os.path.join(out_dir, "docs-site", "keymap-guide.html")
    with open(md_path, "w", encoding="utf-8") as fh:
        fh.write(render_markdown(mapping, tokens))
    with open(html_path, "w", encoding="utf-8") as fh:
        fh.write(render_html(mapping, site_cfg, tokens))
    return md_path, html_path


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", default=REPO_ROOT, help="output repo root (default: this repo)")
    ap.add_argument(
        "--dry-run", action="store_true",
        help="print the generated markdown mapping doc to stdout instead of writing",
    )
    args = ap.parse_args()

    mapping = read_json(MAPPING)
    site_cfg = read_json(SITE_JSON) if os.path.isfile(SITE_JSON) else {}
    tokens = command_tokens_from_help_index(HELP_INDEX)
    errors = validate_mapping(mapping, tokens)
    if errors:
        for e in errors:
            print("MAPPING ERROR:", e, file=sys.stderr)
        return 1
    if args.dry_run:
        sys.stdout.write(render_markdown(mapping, tokens))
        return 0
    md_path, html_path = regenerate(args.out)
    print(f"keymap parity regenerated:\n  {os.path.abspath(md_path)}\n  {os.path.abspath(html_path)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
