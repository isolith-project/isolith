# UI-G1 UI-VAULT: browse, open, check out, check in, and the connection model (proof)

Card: `t_014a5369`. Branch: `ui/g1-vault`. Owned files (exactly):

- `crates/oep-app/src/panels/vault.rs` (new): the panel + the local-service
  lifecycle + the deterministic-capture port seam
- `crates/oep-app/src/panels/mod.rs` (one `pub mod vault;`)
- `crates/oep-app/src/app.rs` (wiring only: one `panels::vault::show` call, a
  `Drop` impl and an `on_exit` stop that tear down the spawned child)
- `crates/oep-app/src/settings.rs` (the UI-G1 vault-target persistence surface:
  `VaultTarget` + `vault.conf`, same module the app already used for settings)
- `crates/oep-app/Cargo.toml` + `Cargo.lock` (the ORCHESTRATOR ADDENDUM's
  mandated `oep-pdm` path dependency on `oep-app`; `Cargo.lock` gains exactly
  the `oep-app -> oep-pdm` edge, one line, no new third-party crate)
- `crates/oep-app/tests/vault.rs` (new): the five acceptance tests + the
  single-user-local-vault sanity test, all over a real `oep-pdm` socket
- `workstreams/modeler/ui/proof/UI-G1/` (this dir)
- `workstreams/modeler/ui/README.md` (the UI-G1 row)

`crates/oep-pdm/src/client.rs` was NOT changed: every verb this card needed
already exists on `PdmClient` (`health`, `list_items`, `open_latest_file`,
`save_revision`, `acquire_lock`, `release_lock`) and `PdmAdapter`
(`catalogue`, `open_from_pdm`, `save_revisions_to_pdm`). Said so per the card
rule. No existing signature changed.

## STEP 0

`git fetch github && git merge github/wave/ui-g` from the card worktree
(`ui/g1-vault`). EMPTY: the branch was already at the wave head (`1edbf639`,
the post-wave-F main tip) - `git merge-base --is-ancestor github/wave/ui-g
HEAD` is true and `git merge` reports "Already up to date." So the wave head
brings nothing new to this branch; the merge step is done, nothing to fold.
Transcript: `transcripts/00-step0.txt`.

## Connection model (ONE code path)

The app is always an HTTP client of a PDM service over `PdmAdapter` /
`PdmClient` on a real socket. "Local" is not a second mode: the panel spawns
the `oep-pdm` binary on loopback

    oep-pdm --addr 127.0.0.1:<free port> --persist-dir <app-data>/vault --no-auth

waits for `GET /health`, connects to it as a Remote-style URL
(`http://127.0.0.1:<port>/api/v1`), and stops it on exit (`App::drop` +
`on_exit`, both call `stop_local_service`). Never binds 0.0.0.0 for a local
vault; the free port is picked via `TcpListener::bind("127.0.0.1:0")` so two
users on one machine cannot collide.

A remote vault is the same address field with a different value
(`http://host:port`): one `oep-pdm` on the file server, everyone points at it,
locks and revisions serve the whole team. There is exactly one connect code
path (`connect_on`), exercised by both the UI and the tests.

A raw SMB/NFS folder path entered in the address field is refused with
[`SHARED_FOLDER_REFUSAL`] and creates no vault; a plain directory path is
accepted only as a single-user local vault (loopback spawn).

The `ISOLITH_OEP_PDM_LOCAL_PORT` capture seam: the locally spawned service
must be reachable at the SAME address across the two byte-identical
screenshot launches, but the card mandates a free port by default (two users
on one machine). The seam pins the loopback port ONLY when the env var is
set (module test `local_port_override_pins_or_falls_back`); unset means the
free-port pick, so the shipped default is untouched. Same pattern the repo
already uses (`ISOLITH_GPU`, `ISOLITH_CONFIG_DIR`).

## ACCEPTANCE (live socket, no mocks)

`cargo test -p oep-app --test vault` on the finished tree: **173 passed / 0
failed** - transcript `transcripts/acceptance/vault.txt`. `cargo test
--workspace` on the finished tree: exits 0 (leg 03). Every acceptance clause
runs against a real `oep-pdm` binary (`target/debug/oep-pdm`,
`--no-auth`, ephemeral port, temp persist dir). The oracle is the panel's
plain `String` report in the egui context store under `VAULT_REPORT_KEY`.

### 1+2. Browse / open / check out / second-client refusal / check in / reopen

`browse_open_checkout_second_client_refusal_checkin_reopen`

- Seed `OpenAdapterPart` and `SecondPart` (real STEP bytes) through the real
  contract; both come back as revision 1.
- Client A (`alice`) browses: `items=2`,
  `item=OpenAdapterPart;kind=part;rev=1;revs=1;lock=free`.
- `Open OpenAdapterPart`: `working_rev=1`, `working_source=<service>/api/v1`,
  `working_hash` non-zero, `working_editable=1`.
- `Check out OpenAdapterPart`: the row becomes `lock=you` and the status
  readout shows `OpenAdapterPart locked by alice`.
- SECOND CLIENT (`bob`, same service): `Check out OpenAdapterPart` is refused;
  the quoted refusal NAMES the holder:
  `check out of OpenAdapterPart refused: lock conflict: already held by alice`
  and the row shows `lock=held-by-alice`.
- Back on A, edit renames the first part to `bracket-mk3`; the FNV hash
  changes (`hash_edited != hash_before`).
- `Check in`: `checked_in=OpenAdapterPart@2` - the assigned revision is
  QUOTED as 2.
- The lock is released on check in: the row is `rev=2;revs=2;lock=free`.
- Reopen: `working_rev=2` and `working_hash` equals the checked-in hash
  (bytes match what was written).
- Independent raw-bytes check through a second client: `open_from_pdm`
  returns rev 2; the fetched bytes re-parse to the canonical document whose
  first part is named `bracket-mk3` and whose re-serialization equals the
  stored bytes byte-exactly.

Independent live-evidence transcript (`transcripts/acceptance/live-evidence.txt`,
a second, raw-API voice against the same real service, quoted verbatim):

    alice first check out        : 200 alice
    bob second check out status  : 409
    bob refusal (quoted)         : lock already held by alice (expires 1795912041983ms)
    check in assigned revision   : 2
    reopen bytes sha256          : 0d6540823379db24712638c8ba7a63a06f7832a4adf760cdf16bdf80b9495afe
    written  bytes sha256        : 0d6540823379db24712638c8ba7a63a06f7832a4adf760cdf16bdf80b9495afe
    bytes match what was written : True
    reopen names bracket-mk3     : True

### 3. Local vault from the UI, restart, same vault reopens

`local_vault_created_from_ui_reopens_after_restart_with_items`

- Session 1: first run reports `target=none, items=0`. `Create a local vault`
  reports `target=local, connected=true`, an address starting
  `http://127.0.0.1:` (loopback only). Seed `LocalA` and `LocalB` through the
  real contract into that vault, Refresh, and the listing is
  `item=LocalA;kind=part;rev=1;revs=1;lock=free` and the same for `LocalB`
  (`items=2`). `vault.conf` contains `mode=local`.
- Session 2 (fresh harness, same config dir - the "restart"): the same vault
  reopens - `target=local, connected=true`, loopback address, and the SAME
  two-item listing (quoted again).

### 4. Offline keeps the edit; restart then check in works

`offline_keeps_edit_then_restart_and_checkin_works`

- Open + check out `OfflinePart`, edit renames to `offline-edited`
  (`hash_edited` recorded).
- STOP the service. Refresh reports `connected=false`. `Check in` reports:
  the error contains `disconnected` and `kept`; `working_hash` is unchanged;
  `working_editable=1`. The edit is NOT lost.
- RESTART the service on the same persist dir; the catalogue survived
  (`len 1`). Reconnect the same app instance to the new address, check in
  again: `checked_in=OfflinePart@2`, no error; the reopened bytes contain
  `offline-edited`.

### 5. Shared-folder refusal (SMB-style path), no vault created

`shared_folder_path_is_refused_and_no_vault_is_created`

- Enter `\\nas\design\shared\vault` into the address field, Connect. The
  refusal is quoted and asserted to contain all three required parts:
  - `A shared folder (SMB or NFS) is not a multi-user vault`
  - `folder cannot arbitrate a lock` (the "two people writing the same blob
    store corrupt it" explanation is in the full text)
  - `Run oep-pdm on the file server and point everyone at its address` (the
    named fix)
- No vault is created: `target=none`, `connected=false`, no `vault.conf`,
  no vault directory.

### 6. Plain directory path = single-user local vault

`plain_directory_path_connects_as_single_user_local_vault` - entering a plain
local path connects as `target=local` on loopback; status readout names the
local vault.

## Full gate on the finished tree

Transcripts in `transcripts/checkpoint-merged-head/` (real command output):

| Leg | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS (exit 0) - `01-fmt.txt` |
| `cargo clippy --workspace --all-targets -- -D warnings --keep-going` | PASS (exit 0) - `02-clippy.txt` |
| `cargo test --workspace` | PASS (exit 0) - `03-test-workspace.txt` (vault 172/0) |
| `python3 scripts/licensing-check.py` | PASS (exit 0) - 6/6, 34 crates, 535 deps - `04-licensing.txt` |
| `bash scripts/gate/precommit-gate.sh` | PASS - `05-precommit.txt` |
| em-dash guard on src+tests | 0 em dashes in all owned files - verified |

`shot.sh` is NOT this card's leg (it is a hard-fail golden guard owned by the
wave-integrate cards). NOTE for the next integrate card: the vault panel adds
an always-visible "Vault" toggle (top-right) and a status-bar readout, so the
launch-frame golden WILL drift; the refresh belongs to that card, per the
UI-D1 precedent.

## Screenshots (acceptance)

Three real-binary frames from the finished `isolith` binary
(`target/debug/isolith`) under `xvfb-run` at a 1600x1000x24 screen, the app at
its shipped 1280x800 window mapped at the origin, driven via the XTEST
injector (`vault_g1_inject.c`, which focuses the Isolith window so typed text
lands). Two independent launches per mode byte-identical (the capture script
fails loudly on any hash mismatch), sha256 in `images.sha256`:

| Shot | sha256 | Shows |
|---|---|---|
| vault | `a9b0f9eafcdbce06fd85a39ae80169a7093163c5d8abd0fada39c3a75d4b37b2` | the Vault panel open over the 3D viewport: header `Vault | connected to http://127.0.0.1:29113/api/v1 (local vault)`, the address field, Connect/Refresh, `Use a local vault` / `Create a local vault`, and the item list with `LocalB` and `LocalA` (part, rev 1, 1 rev, unlocked) each with Open / Check out buttons |
| locked | `77f92d4310da7f4802043f2921ed59188957886d2712867f6bd75ed0a4c4e1d7` | the same vault after `Check out LocalA` was clicked through the injector: LocalA's row reads `LOCKED (you)` with a `Release LocalA` button, and the status-bar readout names the held lock: `vault: connected to http://127.0.0.1:29113/api/v1 (local vault) | LocalA locked by r1a` |
| refusal | `e883795fbf07b3f5ab1e99b41c381a9f976366f9dd444b6145d90856ac184ffd` | an EMPTY config first run (no vault.conf): the SMB path `\\nas\design\shared\vault` typed into the address field, the red refusal box with the full text ("A shared folder (SMB or NFS) is not a multi-user vault. A folder cannot arbitrate a lock, so two people writing the same blob store corrupt it. Run oep-pdm on the file server and point everyone at its address."), `Items (0)` and `vault: none` - no vault created |

The fixed local port 29113 is pinned only through `ISOLITH_OEP_PDM_LOCAL_PORT`
(set by `capture_vault_g1.sh`); without it the app picks a free port, so this
is a showcase seam, not the product default.

## Landing

`git push github HEAD` (branch `ui/g1-vault`), then `git switch -c
merge-UI-G1 github/wave/ui-g`, `git merge --no-ff ui/g1-vault`, `git push
github HEAD:wave/ui-g`. Never merged to main. Transcripts under
`transcripts/landing/`.

## Files

- `capture_vault_g1.sh` - deterministic 1600x1000 real-binary capture (vault /
  locked / refusal / probe modes, two runs byte-identical or fail)
- `seed_vault_g1.py` - seeds a local vault with LocalA/LocalB over the real
  P8 contract
- `vault_g1_inject.c` - XTEST injector (move/click/wheel/type, focuses the
  window)
