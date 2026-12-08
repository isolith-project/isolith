# I18N-PILOT: string extraction + pilot language catalog + contribution guide

Dist: `dist/i18n-pilot` — Isolith shell-language pilot.

## What shipped

1. **Extraction to TSV catalogs, English as the reference.**
   `scripts/extract-i18n.py` scans the shell source for the translation seam
   (`crate::panels::i18n::t(<ctx>, "<English reference>")` across
   `crates/oep-app/src`) and regenerates `i18n/en.tsv` deterministically
   (sorted, byte-deterministic). `tests/test_i18n.py` runs on every PR via
   the full-pytest precommit gate:
   - the committed `en.tsv` is **byte-identical to a fresh extraction**; a
     hand edit OR a new seam string that was not extracted and translated
     fails CI (falsification covered by an explicit drift test),
   - every English key has a German row (`i18n/de.tsv`) — the pilot covers
     100% of extracted shell strings with **no fallback gaps** on the pilot
     surface,
   - every German row corresponds to a real English key (no stale orphans)
     and no German row is a verbatim English echo (except named fixed tokens
     such as STEP/SVG/oepdoc/Ctrl+O/Vault).
2. **Runtime language switch that persists.**
   The prefs overlay gains a **Language** group (English | Deutsch); the
   live value lives in the egui context store (takes effect the next frame)
   and persists as `lang.conf` in the app config dir (the same key=value
   discipline as `keymap.conf` / `prefs.conf`), so a restart keeps the
   choice. `crates/oep-app/tests/i18n.rs` (real `App` through egui_kittest)
   proves: English is the default, clicking Deutsch changes the seam string
   AND the report oracle `lang=de`, the choice persists across a second
   App/restart, and switching back to English restores the exact English
   shell string.
3. **Pilot language: German at 100% of extracted shell strings.**
   `i18n/de.tsv` covers all 138 extracted keys. Engine messages (kernel
   diagnostics, solver output, importer text) are NOT routed through the
   seam and stay English by design — the catalog headers and the contributor
   guide state that fallback explicitly, and the runtime falls back to the
   exact English reference for any out-of-catalog string.
4. **Contributor guide.**
   `docs/contributing/translations.md` (also published as
   `docs-site/translations-guide.html`, registered in `site.json` +
   `PUBLIC_PAGES` + the docs-site README, air-gap check PASS) walks a
   non-Rust contributor from fork to green PR: copy `en.tsv`, translate the
   second column, run the one extractor, let CI prove 100% coverage; the only
   Rust touch is the maintainer's two-line language registration. Linked from
   the good-first translation issue in CONTRIB-FAST-LANE.

## Acceptance evidence

| Acceptance | Proof |
| --- | --- |
| Switch changes shell strings | `crates/oep-app/tests/i18n.rs::switching_to_deutsch_changes_the_shell_string_and_persists`: `t(ctx,"Status Bar")` == English before, != after clicking Deutsch, report `lang=de`. |
| Switch survives restart | same test: second App on the same config dir reports `lang=de` and resolves the same German string with no click; `lang.conf` persisted. |
| Pilot covers 100% of extracted strings | `tests/test_i18n.py::test_pilot_catalog_covers_every_extracted_key` (138/138) — no fallback gaps on the pilot surface. |
| English fallback stated where engine messages remain | catalog headers + `docs/contributing/translations.md` + `docs-site/translations-guide.html`; runtime `tr(De, <engine msg>)` returns exact English (unit tested). |
| New strings can't slip in untranslated | `tests/test_i18n.py::test_en_reference_detects_a_new_untranslated_string` (drift falsification) + byte-identical-freshness test; runs in PR CI via the precommit gate's full pytest. |
| Contributor guide published + linked | `docs-site/translations-guide.html` registered and air-gap PASS; linked from the good-first translation issue created in CONTRIB-FAST-LANE (issue #89). |

## Commands run

- `python3 scripts/extract-i18n.py --check` → `OK: i18n/en.tsv fresh (138 shell keys)`
- `python3 -m pytest -q tests/test_i18n.py` → 6 passed
- `python3 -m pytest -q tests/test_p13t03_docs_site.py tests/test_site_domain_origin.py tests/test_i18n.py` → 16 passed
- `python3 scripts/site-build.py` → air-gap check PASS (16 pages)
- `cargo test -p oep-app --test i18n` → 202 passed, 0 failed
- `cargo test -p oep-app --test prefs` → 206 passed, 0 failed
- `cargo clippy --workspace --all-targets -- -D warnings` → clean
- `cargo fmt --all -- --check` → clean
- full `pytest -q` → 591 passed / 1 failed (`test_p12release_train` canary push; pre-existing env-specific failure, reproduces on clean main)
