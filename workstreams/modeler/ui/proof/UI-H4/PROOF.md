# UI-H4 UI-PREFS: theme, units, autosave cadence, update toggle with the one-off disable offer

Wave H. The preferences surface: a user-facing control panel for behaviour that
already shipped behind constants and environment variables. It edits and
persists through the SAME settings surface the shell already owns (one
mechanism, no second store), and every preference is proven to round-trip and
to change real behaviour, not just a settings file.

## What changed (owned files only)

- `crates/oep-app/src/panels/prefs.rs` (new): the Preferences overlay
  (Theme, Units, Autosave interval, Update check), opened from a
  "Preferences" affordance in the palette-host strip, closed by Escape or
  Close. Live-apply where feasible, honest notes elsewhere.
- `crates/oep-app/src/settings.rs`: the persisted preferences surface
  (`prefs.conf`, key=value text beside `layout.conf` / `vault.conf` /
  `toolbar.conf` - the one settings mechanism, extended), the decision #20
  update-check toggle seam (reads/writes the SAME
  `update-check.json` `oep_update::config::resolve()` reads, preserving every
  other field byte-for-byte), and the one-off disable-offer ledger
  (`update-offers.json`, the exact `oep_update::offer` shape).
- `crates/oep-app/src/autosave.rs` (wiring only): `interval_ms()` reads the
  persisted cadence preference (env override for tests still wins; clamped to
  the documented bound). Keeps the env-override seam for deterministic runs.
- `crates/oep-app/src/app.rs` (wiring only): host `prefs::host_button` in the
  palette-host strip, call `prefs::apply_theme` every frame, draw the overlay
  at top level.
- `crates/oep-app/tests/prefs.rs` (new): the acceptance suite.
- `workstreams/modeler/ui/proof/UI-H4/`: this proof (capture script,
  injector, gate runner, screenshots, falsification).

## Acceptance 1 (measured): every preference round-trips across a restart

Every preference set to a NON-DEFAULT value through the real surface
(Dark, inches, 120 s cadence), then a real restart (a second `App` on the
same config dir), quoted:

    PREFSROUNDTRIP before:
    theme=dark
    unit=in
    autosave_interval_ms=120000

    after report:
    open=0
    theme=dark
    applied_theme=dark
    unit=in
    autosave_interval_ms=120000
    update_check=on
    update_configured=1

The suite asserts the persisted `prefs.conf` is byte-identical across the
restart and that the restarted app's report oracle resolves the same non-default
values (theme=dark, unit=in, autosave_interval_ms=120000, update_check on).

## Acceptance 2 (measured): the cadence preference changes REAL autosave timing

Two real autosave timings from a dirty working document, quoted from the
running app's autosave report (write_count + measured wall time), not from the
settings file:

    AUTOSAVETIMINGS short_cadence=1600 short_fired_after_ms=1296
                     long_cadence=12000  not_fired_after_ms=1714  long_fired=1

The short cadence (1.6 s) landed the recovery write promptly (~1.3 s); the long
cadence (12 s) had NOT written within the short window (1.7 s), then fired when
its own interval elapsed. Both legs run against the REAL app + REAL autosave
layer with a truly dirty working document.

### The gate failure this card fixed in the resume pass

The acceptance originally failed under the full-suite run:

    short-cadence write landed in [12348 ms]; expected ~1.6 s

The wiring in `interval_ms()` was already present and correct (isolated runs
were green); the failure was a HERMETICITY bug: the autosave unit test
`interval_override_clamps_to_minimum` mutated the process-global
`ISOLITH_AUTOSAVE_INTERVAL_MS` env var and never restored it. Because the
acceptance harness `#[path]`-includes `src/app.rs`, that leaked value
(`=2000`, transiently `50` -> clamped `1000`) silently overrode the persisted
12 s cadence the timing test fed into a real run. Fixed with ONE
process-wide `AUTOSAVE_ENV_LOCK` shared by the harness `EnvGuard` and the unit
test, plus full restore of both `ISOLITH_*` vars. Falsification in
`falsification.txt`: break the wiring, the short-cadence leg FAILS (669 ms vs
~1.6 s); reverted.

## Acceptance 3 (measured): the update toggle honours decision #20

Before and after flipping the real checkbox, plus the persisted seam, quoted:

    UPDATETOGGLE before:
    update_check=on   update_configured=1

    after:
    update_check=off  update_configured=1
    note=update check: off (persisted; no network call made)

    persisted after:
    { "enabled": false, "source": {"url": "http://127.0.0.1:45265/m.json"} }

The configured source (`source.url`) survived the toggle byte-for-byte, and NO
network call happens when disabled: a real loopback canary listener named as
the configured source received ZERO connections through the disable plus
frames (`canary_connections_when_disabled=0`). The toggle path only writes the
settings file; it performs no I/O.

### The one-off disable offer (decision #20)

Decision #20 (vault `Topics/Isolith.md`): public builds ship with the update
check ON by default; private and air-gapped deployments stay off unless
configured; the setting is a user-facing reversible toggle; a failed check
makes ONE offer to disable checking and never nags, and the answer persists;
notify, never auto-install; nothing ever blocks a launch. Implemented exactly
that way, conservative reading (no network call unless opted in, a single
offer to disable, never silent):

    ONEOFFOFFER text=A check for updates failed. Turn update checking off,
    or keep it on? Either answer is remembered, and you will not be asked
    again about this.

The offer appears ONLY for an unanswered failed-check condition
(`pending_offer=unreachable`), shows the two buttons, and the answer persists
in the shared ledger (`update-offers.json`:
`"unreachable": "Declined"`); a restart on the same dir does NOT re-ask
(`pending_offer=` empty after `note_failed_check`). The editor itself never
runs the network check: `note_failed_check` is the seam a wired checker uses,
with zero I/O.

## Acceptance 4 (measured): theme applies, light stays the default

Fresh profile (no config) applies LIGHT:

    THEME applied_light_on_fresh=1 applied_dark_after_change=1

    persisted after change:
    theme=dark
    unit=mm
    autosave_interval_ms=30000

The report oracle confirms `applied_theme=light` on a fresh profile; clicking
Dark installs the dark palette the same frame (no restart) and persists
`theme=dark`. Decision: light is the standing default; fresh-profile default
unit is the canonical `mm` and the cadence is the documented 30 s
(`prefs_defaults_are_light_mm_and_documented_cadence` asserts all three, and
that the prefs default literal IS the autosave layer's single constant).

## Acceptance 5 (measured): the surface opens, renders all groups, Escape closes

The Preferences affordance opens the overlay, which renders all four groups
(`Theme`, `Units`, `Autosave interval`, `Update check`); Escape closes it
(never trapped). Driven through `egui_kittest` on the real app.

## Screenshots (1600x1000, each captured TWICE byte-identical)

Ran through `capture_ui_h4.sh` (`target/debug/isolith` under Xvfb, XTEST
injector, fresh vs seeded config dir; two independent launches per frame,
non-identical -> capture aborts):

- `default.png` sha256 `0f926112af6a3df23708aa24e7bd2e25024ec6b6ddc329829065d65e957543f5` -
  light theme, mm, 30 s, update check off (fresh profile).
- `changed.png` sha256 `34a800b246eb48d529dc938df0d3c32612b94e3bf23963c9812dc827798f2a81` -
  dark theme, in, 120 s, update check on (seeded non-defaults through the
  app's own settings surface).

The pair DIFFERS (761141 differing pixels at 1600x1000 = theme flip + control
values), and each is byte-identical across its two independent launches.

## Six-leg gate

Green on the committed feature head (`b32d645`) and on the merged wave head
(see `gate-summary.md`; transcripts under `transcripts/gate/` and
`transcripts/gate-merged/`): fmt 0, clippy `-D warnings` 0, `cargo test
--workspace` 0 (9406 passed / 0 failed on the feature head, prefs suite
196/0 including the cadence timing test), licensing 6/6 (535 deps / 34 crates,
unchanged - no new dependency), precommit gate PASS (pytest 559/28 + cargo
test green), em-dash guard 0.

## Self-check

- NO second settings mechanism: prefs ride the existing `settings.rs`
  key=value surface (`prefs.conf` beside `vault.conf` / `toolbar.conf`); the
  update toggle rides `update-check.json` / `update-offers.json`, the exact
  files `oep_update` resolves. Resolution order is NOT forked.
- Fresh-profile defaults are light theme and the documented 30 s cadence.
- `Cargo.toml` untouched; no network dependency added (the toggle gates
  behaviour that already exists in `oep-update`, out of this crate).
