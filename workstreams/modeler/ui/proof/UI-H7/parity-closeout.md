# UI-H7 UI-PARITY-CLOSEOUT

Card t_22882e34. Branch `ui/h7-parity-closeout`, based on
`github/wave/ui-h` (`27fc9a4`, the UI-H6A head). STEP 0 done first:
`git fetch github` + `git merge github/wave/ui-h` (fast-forward; local HEAD ==
remote `wave/ui-h` == `27fc9a4`, tree clean, no rebase, no reset). Everything
below is REAL command output captured on the merged head tree.

## The audit: every register row against the tree

Register: `docs/scope-register.json` (schema 2), 14 capability rows + 9
practitioner-input rows = 23 rows. Audit method per row: resolve the evidence
ref (test file / decision / ADR) on the merged head, and for every
`building`/`shippable` row run the named test suite and confirm it passes.
Rows still `planned` must carry a customer-readable reason (they all do, and
none claims a test it does not have).

### Rows with test evidence: re-run and quoted result (command = `cargo test -p oep-app --test <name>` unless noted)

| Row | Status | Evidence ref on merged head | Suite result (this card re-ran) | Verified |
|---|---|---|---|---|
| 2d-drafting | shippable | crates/oep-app/tests/drawing_export.rs (EXISTS) | `drawing_export` 197 passed / 0 failed | yes |
| interference-clash | building | crates/oep-app/tests/assy_diagnostics.rs (EXISTS) | `assy_diagnostics` 197 passed / 0 failed | yes |
| exploded-views | building | crates/oep-app/tests/assy_explode.rs (EXISTS) | `assy_explode` 196 passed / 0 failed | yes |
| input-right-click-wheel | building | crates/oep-app/tests/constraints.rs (EXISTS) | `constraints` 241 passed / 0 failed | yes |
| input-snap-inference | building | crates/oep-app/tests/snap_inference.rs (EXISTS) | `snap_inference` 257 passed / 0 failed | yes |
| input-escape-semantics | building | crates/oep-app/tests/sketch_draw.rs (EXISTS) | `sketch_draw` 243 passed / 0 failed | yes |
| input-datum-plane-legibility | building | crates/oep-app/tests/sketch_enter.rs (EXISTS) | `sketch_enter` 240 passed / 0 failed | yes |
| input-toolbar-customisation | planned -> building (UPGRADED) | crates/oep-app/tests/toolbar.rs (EXISTS) | `toolbar` 197 passed / 0 failed | yes |
| input-command-search | building | crates/oep-shell/tests/practitioner_input_contract.rs (EXISTS) | `cargo test -p oep-shell --test practitioner_input_contract` 4 passed / 0 failed | yes |
| input-undo-redo-parity | building | crates/oep-shell/tests/practitioner_input_contract.rs (EXISTS) | `cargo test -p oep-shell --test practitioner_input_contract` 4 passed / 0 failed | yes |

All eight distinct cited test files exist on the merged head
(`git ls-tree`-clean, listed above), and every named suite passes. Transcripts:
`transcripts/audit/{drawing_export,assy_diagnostics,assy_explode,constraints,snap_inference,sketch_draw,sketch_enter,toolbar,practitioner_input_contract}.txt`.

### Rows with decision evidence (stayed planned; reason stated, no test claimed)

| Row | Status | Evidence ref | Customer-readable reason (in the row) |
|---|---|---|---|
| mass-properties | planned | decision #13/#19; card EDITOR-MASS-PROP | near-term pull-forward #2; no green test yet |
| configurations-design-tables | planned | decision #13/#19; master plan 2027.2 | model-extend workstream not opened |
| sheet-metal | planned | decision #13/#19; P6-M3-T01 ADR v1.3.0 (bumped from stale v1.1.0) | kernel-gated on the B-Rep seam |
| weldments | planned | decision #13/#19; P6-M3-T01 ADR v1.3.0 (bumped) | kernel-gated on the B-Rep seam |
| mold-tooling | planned | decision #13/#19; P6-M3-T01 ADR v1.3.0 (bumped) | kernel-gated on the B-Rep seam |
| routing | planned | decision #13/#19; master plan 2027.2 | kernel-gated after P6-M3-T04 |
| electrical-harness | planned | decision #13/#19; master plan 2027.2 | 2027.2+ workstream not opened |
| composites | planned | decision #13; master plan Bucket C | weakest commitment; 2027.2 evaluation gate |
| cam | planned | decision #13/#19; master plan 2027.2 | 2027.2+ vertical not opened |
| fea | planned | decision #13/#19; master plan 2027.2 | 2027.2+ vertical not opened |
| class-a-surfacing | planned | decision #19; card SURFACING-CLASS-A | long-horizon kernel-moat program; strategy ADR next gate |
| input-spacebar-accept | planned | Don directive 2026-10-27 | needs active-tool state + confirm affordance, neither exists |
| input-cut-region | planned | Don directive 2026-10-27 | needs loop/region detection above the profile, not in tree |

### Audit summary

- Rows total: 23 (14 capability + 9 practitioner).
- Verified green this pass: 23 (10 test-evidenced rows re-run and quoted
  above; every decision-evidenced row's ref resolves and its reason is
  customer-readable).
- Upgraded: 1 (`input-toolbar-customisation` planned -> building, see below).
- Downgraded: 0. No row's evidence failed to resolve, so nothing was
  softened or downgraded. The register was already honest; the only lie was
  the reverse: it UNDER-claimed the toolbar.

Scope-register drift guard before and after this pass (command:
`python3 python/oep_tooling/scope_register_check.py --out -`):

```
exit=0 rows=14 practitioner=9 pass=23 fail=0
failures: []
```

## Why one row was upgraded (not softened, not downgraded)

`input-toolbar-customisation` was recorded `planned` with a decision note that
read "no toolbar/tab model - commands are a flat registry today" / "none exists
yet". On the merged head that note is FALSE: wave H (UI-H3) shipped a
customisable single-row command toolbar whose arrangement persists per user and
is proven by green tests. Under-claiming is a lie in the same way
over-claiming is, so this card re-ran the evidence instead of trusting the
prose: `cargo test -p oep-app --test toolbar` = 197 passed / 0 failed. The row
is now `building` with `evidence.kind = test`,
`evidence.ref = crates/oep-app/tests/toolbar.rs`, an updated workstream and
test-hook, and an honest note that the toolbar-arrangement slice is proven
(add, remove, persist across restart, reset to the exact shipped default,
removed command stays reachable from the palette) while tabs and
move-to-a-missing-workspace stay planned (no workbench layout registry). It
was NOT moved to `shippable`: the full capability (tabs / workbench layout)
is not proven.

## What this product does not do yet (plain words)

- Mass properties (volume, mass, centroid, moments of inertia) are not shipped:
  no green test measures them against a known solid.
- Sheet metal, weldments, mold tooling, routing and electrical harness are not
  shipped. They are all kernel-gated: every one of them rests on real B-Rep
  operations and waits on the kernel seam (P6-M3-T04, oep-engine-occ behind
  the oep-geo Evaluator seam).
- Composites, CAM toolpaths and FEA are not shipped; they are sequenced 2027.2+
  and no workstream is open.
- Class-A / ICEM-class surface design is not shipped; it is its own
  long-horizon kernel-moat program gated on a strategy ADR.
- Configurations / design tables (variant states over the feature tree) are
  not shipped; the model-extend schema bump is not opened.
- The editor accepts Spacebar to confirm the active tool? No. There is no
  active-tool confirm affordance, so input-spacebar-accept is planned.
- You cannot yet cut-region pick from a sketch (choose one enclosed region over
  another during a feature create); loop/region detection above the profile is
  not in the tree.
- The toolbar has no tabs and you cannot move a command to a missing workspace;
  only a persistent single-row arrangement is proven (building).
- Two input-contract rows are partial, stated plainly: the right-click surface
  is a context menu, not yet a radial/recent-dimension wheel (the
  input-right-click-wheel row stays building), and datum planes are
  identifiable but not yet painted with persistent in-viewport text labels
  (the input-datum-plane-legibility row stays building).

## What this product DOES do (brief, all green-test proven)

- A real, installable editor (AppImage for aarch64 Linux, MSI for x86_64
  Windows, wave H): sketches, features, a tree bound to the live document,
  assemblies with a real solver, drafting with byte-golden PDF/SVG export, a
  PDM vault with immutable revision history, autosave and crash recovery, a
  command palette, undo/redo, and a customisable toolbar. Drafting is the one
  row at `shippable`; the rest of the shipped surface is `building` rows.

## Docs site editor page

`docs-site/editor.html` added: what the editor is, the eight waves that built
it, and a parity table naming what is covered and what is not, using the same
words and status tokens as the register. It is registered in
`docs-site/site.json` and `scripts/site-build.py` PUBLIC_PAGES, and linked from
the nav of every site page (including the generated what-it-does-not-do.html,
whose template gained the same link, and the page is regen-stable byte-for-byte:
`scripts/site-build.py --regen-what-not` + `diff` = empty). Site QA green:
`scripts/site-build.py --site docs-site` reports `air-gap check PASS (13
pages, no absolute origin)`, `python3 tests/test_site_domain_origin.py` =
PASS (6 suites), `python3 -m pytest tests/test_p13t03_docs_site.py` = 4 passed.

## ROADMAP regenerated from the register

`docs/ROADMAP.md` is stale relative to the register: it still rendered the
wave-E/F upgrades as `planned` and carried the old 2026-10-22 date. Regenerated
with the repo's own generator (command: `python3 scripts/generate-roadmap.py`).
No new generator was needed; `scripts/generate-roadmap.py` already exists and
reads `docs/scope-register.json`. Its output now agrees with the register row
for row (machine check: every `rows` id in the ROADMAP table carries the exact
register status; 0 mismatches) and the generated file is em-dash-free (the
generator refuses to emit an em dash by construction). Diff quoted in
`transcripts/roadmap-diff.txt`.

## Six-leg gate (merged head; all six quoted)

Run on the committed feature head; then the no-ff merge onto `github/wave/ui-h`
produces a tree identical to the gated head (checked with `git diff --stat`
after the merge, per the wave close convention). Transcripts in
`transcripts/gate/`. Summary:

| Leg | Command | Result |
|---|---|---|
| fmt | `cargo fmt --all -- --check` | PASS (0) |
| clippy | `cargo clippy --workspace --all-targets --keep-going -- -D warnings` | PASS (0) |
| workspace tests | `cargo test --workspace` | PASS (0) - 244 suites, 9883 passed / 0 failed / 2 ignored |
| licensing | `python3 scripts/licensing-check.py` | PASS (0) - 6/6, 34 crates / 535 deps |
| precommit | `bash scripts/gate/precommit-gate.sh` | PASS - pytest green + cargo test green |
| em-dash | owned docs + proof scan + git-diff added-lines scan (U+2014 em dash, U+2018/9 and U+201C/D curly quotes) | 0 in every owned file and 0 in every added line; 12 pre-existing em dashes in older README rows recorded as known debt, untouched |

## Files changed (this card's owned set)

- docs/scope-register.json (toolbar row upgrade, ADR version refs v1.1.0 ->
  v1.3.0 in sheet-metal/weldments/mold-tooling, updated date, schema unchanged)
- docs/scope-register.md (row sync, version 1.1.0 -> 1.2.0, change-log entry)
- docs/ROADMAP.md (regenerated; was stale)
- docs-site/editor.html (new), docs-site/site.json, scripts/site-build.py
  (PUBLIC_PAGES + what-not template), nav link on all 11 existing site pages,
  docs-site/README.md (page list)
- workstreams/modeler/ui/README.md (UI-H7 row)
- docs/status/waves/wave-ui-h.md (UI-H7 close row + landing tokens)
- workstreams/modeler/ui/proof/UI-H7/ (this report + transcripts)

## Self-check

- No row upgraded without a green, resolvable evidence ref: the one upgrade is
  backed by toolbar.rs on the merged head, re-run green 197/0 this card.
- No claim softened to avoid a downgrade: zero downgrades were needed; every
  finding is stated as what it is (including the under-claim).
- The docs page matches the register: editor.html carries the register's
  tokens and refs; site QA green.
- target/ deleted before completion (post-landing disk hygiene).
