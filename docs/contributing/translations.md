---
title: "Isolith: Add a language (translation contributor guide)"
version: 1.0.0
date: 2026-12-07
status: Ratified
owner: Isolith program (Open Engineering Platform), I18N-PILOT
applies_to: the translator-facing catalog workflow of the isolith repo
supersedes: nothing (new contribution on-ramp; complements CONTRIBUTING.md and docs/contributing/first-pr.md)
---

# Add a language to Isolith

The Isolith editor shell is multilingual and adding a language needs no Rust.
Every shell string is extracted into TSV catalogs in the repo's `i18n/`
directory, keyed by the English reference. A translator edits data files; the
same CI that gates every other PR proves the catalog covers 100% of the
extracted shell strings, so a half-finished translation can never be merged
with silent fallback holes.

This page is the canonical written workflow. The published web rendering
(`docs-site/translations-guide.html`) carries the same content, and the
catalog file headers state the same contract inline.

## The catalogs

- `i18n/en.tsv` — the English reference. One row per shell string. GENERATED
  by `scripts/extract-i18n.py`; never hand-edited. The extractor scans the
  shell source for the `crate::panels::i18n::t(...)` seam, so a new string
  added to the code is picked up the moment the extractor runs, and
  `tests/test_i18n.py` fails if the committed reference drifted (a new string
  cannot slip in silently untranslated).
- `i18n/<code>.tsv` — one file per language, with the same keys and one
  translation per row:

      Save every<TAB>Speichern alle
      Status Bar<TAB>Statusleiste

  The first column is always the exact English reference. The second column
  is the translation. A row that is missing, empty, or duplicated makes CI
  fail.

The pilot language is German (`i18n/de.tsv`) and covers 100% of the extracted
shell strings (`tests/test_i18n.py` enforces no gaps on the pilot surface).

## Add a new language (no Rust)

1. Fork the repository and clone it (a translation PR touches only data
   files - no Rust).
2. Copy `i18n/en.tsv` to `i18n/xx.tsv` where `xx` is your language code
   (e.g. `fr`, `es`, `pl`).
3. Translate every row. Keep the first column byte-identical to the English
   reference. Use fixed proper nouns and technical tokens unchanged (STEP,
   SVG, PDF, oepdoc); use one consistent term for the same concept
   everywhere.
4. Run `python3 scripts/extract-i18n.py --check` locally to confirm the
   reference is fresh.
5. Open the pull request. CI runs `tests/test_i18n.py` (every English key has
   a row in your catalog - 100% coverage) and the shell language-switch
   acceptance. A maintainer then adds the two-line language registration to
   the `Lang` list so the preferences picker offers the new language; that is
   the only Rust touch, and it is beside the existing entries.

## What a green PR needs

- DCO sign-off on the commit and a sign-off line in the PR body (the same
  rule as every other contribution; see CONTRIBUTING.md and first-pr.md).
- A completed catalog: every key translated. The coverage test is the
  machine proof.
- A note in the PR body naming the language and that you reviewed term
  consistency. A native-speaker review is preferred and is routed through the
  review lane before a language is marked officially reviewed; it is not a
  block on opening the PR.

## Where English stays English

The shell chrome - menus, toolbar, panel titles, buttons, preferences,
status text - is fully translated on the pilot surface. Engine messages
(geometry/kernel diagnostics, solver output, file-format importer notes) are
produced inside the geometry crates, not the shell, and are deliberately left
in English. A non-English shell may therefore still show English model data or
diagnostics; that is a stated choice, never a hidden gap.
