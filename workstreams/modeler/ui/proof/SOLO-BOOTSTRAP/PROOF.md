# SOLO-BOOTSTRAP — first launch starts the local PDM and opens a working vault with zero setup

Branch `dist/solo-bootstrap` (base `github/main` @ ca9a99e). Implements Decision
#25 as the shipped default experience: the editor is always an HTTP client of a
PDM, and "local" means the PDM runs at 127.0.0.1 with its persist dir under the
app-data path, started by the app on first run, adopted if already running, and
stopped on exit when owned.

## What changed

- `crates/oep-app/src/panels/vault.rs` (owned):
  - Connection model documented at the module header.
  - Fixed, documented default local-vault port `LOCAL_VAULT_DEFAULT_PORT = 8788`
    (distinct from the team compose PDM 8787) so the solo address is
    deterministic and restart-stable. `loopback_port_for_local_vault()` takes a
    valid non-zero `ISOLITH_OEP_PDM_LOCAL_PORT` when present, else the default.
  - `port_is_listening()` (300 ms connect probe) + `ensure_local_service()`:
    ADOPT an already-running healthy `oep-pdm` on the port (never started
    twice, never killed on exit, recorded `LocalServiceOwnership::Adopted`);
    otherwise SPAWN an owned child (`Owned`). A port held by a non-oep-pdm
    program is a REFUSAL whose message names the address, the program class
    ("in use by another program") and the one obvious next action
    (`ISOLITH_OEP_PDM_LOCAL_PORT`).
  - First-run auto-bootstrap: `VaultTarget::None` + solo first launch -> create
    the default local vault, persist `vault.conf` (mode=local), connect,
    refresh - zero prompts, no config file, no compose.
  - Report oracle adds `local_ownership=owned|adopted|none`.
  - `VAULT_ENV_LOCK`: shared env seam lock (same idiom as
    `autosave::AUTOSAVE_ENV_LOCK`) so the `#[path]`-included module test and the
    integration harnesses that pin a local port cannot race on
    `ISOLITH_OEP_PDM_LOCAL_PORT` under `--test-threads`.
- `crates/oep-app/src/app.rs`: `App.solo_bootstrap`; `App::new` keeps today's
  seam for the 31 unrelated test binaries (zero drift); new `App::solo` is the
  shipped constructor.
- `crates/oep-app/src/main.rs`: non-smoke binary builds through `App::solo`;
  `--smoke` stays `App::new` (inert bounded CI check, never spawns a local PDM).
- `crates/oep-app/tests/solo_bootstrap.rs` (new, 553 lines): four acceptance
  legs over REAL `oep-pdm` sockets (see below).
- Docs site: `download.html`, `downloads.html`, `getting-started.html` name
  BOTH doors - the solo zero-setup local vault and the unchanged Docker Compose
  team stack. `ui/README.md` rows. The compose stack is untouched.
- Proof assets in this directory: `launch-real.sh` + `xclose.c` + the recorded
  `realrun/` output.

## Acceptance legs (all pass)

| leg | proof | result |
|-----|-------|--------|
| first-run bootstrap | `cargo test -p oep-app --test solo_bootstrap -- first_run` + `launch-real.sh` LEG 1 | vault.conf written mode=local on a fresh profile; local server spawned and answering /health |
| adopt-existing-server | same suite + `launch-real.sh` LEG 2 | a healthy oep-pdm already on the port is adopted: no second server, not killed on exit |
| clean shutdown | same suite + `launch-real.sh` LEG 3 | the OWNED server is stopped on graceful close (window close); adopted server survives |
| refused connection | same suite `refused_connection_names_the_port_and_the_next_action` | refusal text names the port, "in use by another program", and `ISOLITH_OEP_PDM_LOCAL_PORT`; panel renders the next-action surface |

Serial and parallel (`--test-threads` default) runs both green; the parallel
env race that poisoning the lock caused is closed by `VAULT_ENV_LOCK`.

## Real-binary manual run

`bash launch-real.sh <outdir>` drives the actual shipped binary headlessly
(Xvfb + llvmpipe GL). Recorded transcript in `realrun/real-run.log`:

```
LEG 1: vault.conf present: yes  (mode=local)
       oep-pdm processes on :48787 = 1   /health answers = yes
LEG 2: processes before = 1, after relaunch = 1 (no second server), health yes;
       after app exit = 1, health yes  (adopted server NOT killed on exit)
LEG 3: owned server spawned, /health yes;
       after graceful close: oep-pdm=0 /health=no  (owned server stopped)
```

This is the manual acceptance run ["on a clean machine: install, launch, a
vault exists with no prompts..."] exercised on the real binary; the
draw-save-reopen interaction is covered by the acceptance suite driving the
SAME `app::App::solo` constructor the binary uses.

## Test / gate status

- `cargo build -p oep-pdm -p oep-app` green.
- `cargo test -p oep-app --test solo_bootstrap` (serial AND default parallel) green:
  196 tests, 0 failed, covering the four acceptance legs.
- FULL `cargo test -p oep-app` (44 binaries) green: **8,804 passed, 0 failed**,
  and the 8788 watcher logged ZERO squatters across the whole run.
- Existing `vault`, `autosave`, `history_panel`, `onboarding` suites green in
  parallel.
- `cargo fmt -p oep-app --check` clean; `cargo clippy -p oep-app --all-targets -- -D warnings` clean.
- Docs site: `tests/test_site_domain_origin.py`, `tests/test_platform_claims.py`,
  `tests/test_p13t03_docs_site.py` (15 checks) and `scripts/check-platform-claims.py`
  all pass with both doors named and no platform claim backed by a missing asset.
