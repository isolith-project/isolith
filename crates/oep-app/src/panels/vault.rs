//! UI-G1 UI-VAULT: browse, open, check out, check in, and the connection model.
//!
//! A PDM vault panel over the existing `oep-pdm` service. The CONNECTION MODEL
//! is the one the orchestrator fixed: the app is ALWAYS an HTTP client of a PDM
//! service, never a second backend. "Local" means a service on loopback - the
//! panel ensures `oep-pdm` on `127.0.0.1:<port>` with a persist directory
//! under the app data folder. SOLO-BOOTSTRAP (the shipped binary): a first run
//! auto-creates the default local vault with zero prompts, and an
//! already-running healthy server on the port is ADOPTED (never started twice,
//! never killed on exit); otherwise a fresh server is spawned, owned, and
//! stopped on exit. Collaboration is the same address field with a remote value
//! (`http://192.168.0.101:8787`): one `oep-pdm` on the file server, everyone
//! points at it, and locks and revisions serve the whole team.
//!
//! ONE CODE PATH: every vault action goes through `oep_pdm::adapter::PdmAdapter`
//! or `oep_pdm::client::PdmClient` over a real HTTP/1.1 socket (the P8 REST API
//! v1 contract). There is no in-process store, no second client contract, and
//! the acceptance never mocks the socket.
//!
//! The vault model (check out and lock, immutable revisions) follows the
//! established PDM user model (SOLIDWORKS PDM / Teamcenter behaviour is the
//! reference for the USER model only). The API and format are our own clean-room
//! contract: `PdmAdapter` / `PdmClient` / the P8 REST API v1 wire, unchanged.
//!
//! USABILITY RULES THAT ARE ACCEPTANCE:
//! - A connection failure never loses work: the opened/edited document lives in
//!   the panel state (this module's context-store resident `VaultState`), not on
//!   the remote, so an unreachable vault cannot destroy an edit.
//! - A document already checked out stays editable while the vault is
//!   unreachable: editing mutates the local working document; the lock is the
//!   publication gate, not the edit gate.
//! - A refusal names the holder: a second check out surfaces the server's
//!   `lock_conflict` message, which names the current holder.
//! - Every failure state offers one obvious next action: a disconnected panel
//!   shows a reconnect affordance; a refusal shows a Dismiss plus the fix.
//!
//! SHARED-FOLDER RULE: a raw SMB/NFS path entered in the ADDRESS field is
//! refused with a plain explanation (a folder cannot arbitrate a lock, so two
//! people writing the same blob store corrupt it) and names the fix (run
//! `oep-pdm` on the file server and point everyone at its address). A plain
//! directory path is accepted ONLY as a single-user local vault (loopback
//! spawn), never as a multi-user target.
//!
//! COMPOSITION MODEL: every action is a pure-ish `fn <verb> _on(state, ..) ->
//! VaultState` that mutates a caller-owned copy. The public wrappers
//! ([`open_item`], [`refresh`], [`connect`], ...) start from a `read_state`.
//! The panel's frame (`show`/`overlay`) collects button clicks and folds them
//! into its OWN copy through the same `_on` functions ([`compose`]), so
//! same-frame state (like the open toggle) is never clobbered by a stale
//! re-read of the context store - the single frame-path where that matters.
//!
//! State and the oracle: all per-app state lives in the egui context data store
//! (one `VaultState` per `egui::Context`, Clone, so every test/harness is
//! isolated) and the card's oracle is a plain `String` report under
//! [`VAULT_REPORT_KEY`], readable from the acceptance tests exactly like the
//! other panels' reports. The one thing that cannot live in the context store is
//! the spawned child process handle (`std::process::Child` is not Clone), so it
//! lives in a module-level [`LOCAL_SERVICE`] slot with [`stop_local_service`]
//! as its teardown, called from the app's `on_exit`, `Drop` and the tests.
//!
//! Authorization posture: the shipped `oep-pdm` binary defaults to the P11-T03
//! RBAC boundary, and `PdmClient` carries no identity headers yet, so the local
//! vault is spawned with `--no-auth` (loopback only, exactly the controlled
//! air-gap posture that flag documents) and a remote vault is reached the same
//! open way. Adding identity headers to the client is future auth-gate work,
//! not this card's connection model.

use eframe::egui;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use crate::app::App;
use crate::config;
use crate::theme;

use oep_pdm::adapter::PdmAdapter;
use oep_pdm::api::{LockAcquireRequest, LockReleaseRequest};
use oep_pdm::client::PdmClient;

use super::doc;
use super::settings::{self, VaultConfig, VaultTarget};

/// Context-data key under which the panel's `VaultState` lives.
pub const VAULT_STATE_KEY: &str = "ui_g1_vault_state";
/// Context-data key under which the panel writes its plain `String` report
/// (the UI-G1 oracle the acceptance tests read back through the same context).
pub const VAULT_REPORT_KEY: &str = "ui_g1_vault_report";
/// Stable id of the address text field (so tests can find it by role+rect).
pub const ADDRESS_ID: &str = "ui_g1_vault_address";
/// Stable id of the part-name editor inside the working-document section.
pub const EDIT_ID: &str = "ui_g1_vault_edit";
/// Context-data key for an optional holder override read once at init (the
/// tests set it in `with_context_setup`; a second harness with a different
/// holder is the "second client").
pub const VAULT_HOLDER_KEY: &str = "ui_g1_vault_holder";
/// Fixed width (points) of the vault overlay.
const OVERLAY_WIDTH: f32 = 640.0;
/// Max height (points) of the item-list scroll area.
const ITEMS_HEIGHT: f32 = 240.0;

/// One catalogue row the panel shows (name, kind, revision, revision count).
#[derive(Debug, Clone, PartialEq, Eq)]
struct VaultRow {
    /// Server opaque item id (used for lock verbs).
    id: String,
    /// Human item name.
    name: String,
    /// Item kind (`part` / `assembly` / `document`).
    kind: String,
    /// Latest revision number, or `None` before the first save.
    latest_revision: Option<String>,
    /// Number of revisions saved so far.
    revision_count: u64,
}

/// A lock this app holds on an item (the client-side working set).
#[derive(Debug, Clone, PartialEq, Eq)]
struct HeldLock {
    /// Server item id the lock is on.
    item_id: String,
    /// Human item name (for display).
    item_name: String,
    /// Holder name this lock was acquired as.
    holder: String,
    /// Server-minted one-time token proving ownership.
    token: String,
}

/// The document the panel has open from the vault (its "editor" state).
///
/// Lives entirely in the panel's context-store state, so a connection failure
/// can never lose it: the canonical model and the provenance line are local,
/// and check-in publishes the CURRENT bytes as the next revision.
#[derive(Debug, Clone)]
struct WorkingDoc {
    /// Vault item this document was opened from.
    item: String,
    /// Vault address it came from (provenance line).
    source: String,
    /// Revision number the document was served from.
    rev: String,
    /// Original file name stored in the vault.
    filename: String,
    /// The live canonical model (editable locally whatever the link state).
    doc: oep_import::Document,
    /// FNV-1a-64 over the canonical serialization (the edit fingerprint).
    hash: u64,
}

/// The panel's per-app state (context-data resident, one per `egui::Context`).
#[derive(Debug, Clone, Default)]
struct VaultState {
    /// The persisted vault target (loaded from `vault.conf` on first frame).
    target: VaultTarget,
    /// Resolved service address we point at (`http://host:port` or empty).
    address: String,
    /// Whether the last health probe / verb reached the service.
    connected: bool,
    /// Identity under which this client acquires locks.
    holder: String,
    /// Catalogue snapshot (newest first), refreshed on demand.
    items: Vec<VaultRow>,
    /// Locks this app currently holds (visible on the item rows + status bar).
    locks: Vec<HeldLock>,
    /// Holders learned from refusals (item name -> holder), so an item another
    /// user has checked out stays labelled on the list without a status verb.
    known_holders: Vec<(String, String)>,
    /// The opened/edited working document, if any (`None` before an open).
    working: Option<WorkingDoc>,
    /// The panel overlay is currently open.
    open: bool,
    /// Whether the panel has not yet had its first-frame init run.
    initialized: bool,
    /// Ownership of the current local-vault service (`None` = not a local
    /// vault; `Some` records owned vs adopted so clean shutdown only ever
    /// stops what this app started).
    local_ownership: Option<LocalServiceOwnership>,
    /// Text in the address field.
    address_input: String,
    /// Text in the working-document part-name editor.
    edit_pending: String,
    /// Last failure / refusal message (`None` when the last action succeeded).
    error: Option<String>,
    /// Last successful check-in record (item, assigned revision).
    checked_in: Option<(String, String)>,
}

impl VaultState {
    /// The config directory the app persists vault settings into (the same one
    /// `crate::config::layout_path` names, via its parent).
    fn config_dir() -> PathBuf {
        config::layout_path()
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_default()
    }

    /// The default single-user local vault persist directory: `<app-data>/vault`.
    fn default_vault_dir() -> PathBuf {
        Self::config_dir().join("vault")
    }

    /// A row lookup by item name.
    fn row(&self, name: &str) -> Option<&VaultRow> {
        self.items.iter().find(|r| r.name == name)
    }

    /// A held-lock lookup by item name.
    fn lock_named(&self, name: &str) -> Option<&HeldLock> {
        self.locks.iter().find(|l| l.item_name == name)
    }

    /// The lock-state display for a row: `you` (we hold it), `held-by-<n>`
    /// (learned from a refusal), or `free` (no known holder).
    fn row_lock_state(&self, name: &str) -> String {
        if self.lock_named(name).is_some() {
            "you".to_string()
        } else if let Some((_, h)) = self.known_holders.iter().find(|(n, _)| n == name) {
            format!("held-by-{h}")
        } else {
            "free".to_string()
        }
    }

    /// The one-line connection label shown at the top of the panel.
    fn connection_label(&self) -> String {
        if self.address.is_empty() {
            "not connected to a vault".to_string()
        } else if self.connected {
            match &self.target {
                VaultTarget::Local { .. } => {
                    format!("connected to {} (local vault)", self.address)
                }
                VaultTarget::Remote { .. } => {
                    format!("connected to {} (remote vault)", self.address)
                }
                VaultTarget::None => format!("connected to {}", self.address),
            }
        } else {
            format!("disconnected ({})", self.address)
        }
    }

    /// One compact, machine-readable report line every frame (the UI-G1
    /// oracle). Consumed by the acceptance tests, so every field the card
    /// asserts is spelled out here.
    fn report(&self) -> String {
        let target = match &self.target {
            VaultTarget::None => "none",
            VaultTarget::Local { .. } => "local",
            VaultTarget::Remote { .. } => "remote",
        };
        let ownership = match self.local_ownership {
            None => "none",
            Some(LocalServiceOwnership::Owned) => "owned",
            Some(LocalServiceOwnership::Adopted) => "adopted",
        };
        let mut out = format!(
            "panel_open={}\ntarget={}\naddress={}\nconnected={}\nholder={}\nitems={}\nlocal_ownership={}\n",
            self.open,
            target,
            self.address,
            self.connected,
            self.holder,
            self.items.len(),
            ownership,
        );
        for row in &self.items {
            out.push_str(&format!(
                "item={};kind={};rev={};revs={};lock={}\n",
                row.name,
                row.kind,
                row.latest_revision.as_deref().unwrap_or("-"),
                row.revision_count,
                self.row_lock_state(&row.name),
            ));
        }
        if let Some(w) = &self.working {
            out.push_str(&format!(
                "working_item={}\nworking_rev={}\nworking_source={}\nworking_filename={}\n\
                 working_hash={}\nworking_editable=1\n",
                w.item, w.rev, w.source, w.filename, w.hash,
            ));
        } else {
            out.push_str("working_editable=0\n");
        }
        if let Some((item, rev)) = &self.checked_in {
            out.push_str(&format!("checked_in={item}@{rev}\n"));
        }
        if let Some(err) = &self.error {
            out.push_str(&format!("error={err}\n"));
        }
        out
    }
}

// ---------------------------------------------------------------------------
// Local service management (the child `oep-pdm` behind a local vault).
// ---------------------------------------------------------------------------

/// The documented default loopback port for a single-user local vault
/// (SOLO-BOOTSTRAP). Fixed so that "adopt an already-running server on the
/// port" is a real, discoverable address: a second app instance (or a manually
/// started `oep-pdm`, or a leftover from a crashed session) on
/// `127.0.0.1:8788` is ADOPTED instead of started twice, and is never killed
/// on exit. Distinct from the documented team-server port (8787) so a solo
/// vault never collides with a compose-stack PDM on the same host.
/// [`ISOLITH_OEP_PDM_LOCAL_PORT`] overrides for tests, capture and conflicts.
pub const LOCAL_VAULT_DEFAULT_PORT: u16 = 8788;

/// The ownership of the local vault service this app points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalServiceOwnership {
    /// This app spawned the server: it owns the child and stops it on exit.
    Owned,
    /// A healthy `oep-pdm` was already running on the port when we started:
    /// used as-is, never started twice, never killed on exit.
    Adopted,
}

/// The spawned local `oep-pdm` child, one at a time per process. Held here (not
/// in the context store) because `std::process::Child` is not `Clone`. An
/// ADOPTED server is deliberately never registered here, so exit teardown only
/// ever stops servers this app started.
static LOCAL_SERVICE: Mutex<Option<Child>> = Mutex::new(None);

/// Process-wide lock serializing mutations of the vault env seams
/// (`ISOLITH_OEP_PDM_LOCAL_PORT`). The module `port_tests` and the
/// integration harnesses that pin a local port all mutate the same
/// process-global env var from parallel test threads; sharing one lock keeps
/// them race-free (the same idiom as `autosave::AUTOSAVE_ENV_LOCK`).
#[allow(dead_code)]
pub static VAULT_ENV_LOCK: Mutex<()> = Mutex::new(());

/// Whether a local `oep-pdm` child is currently registered. Exposed for the
/// tests to assert the spawn/stop lifecycle.
#[allow(dead_code)]
pub fn local_service_running() -> bool {
    LOCAL_SERVICE.lock().unwrap().is_some()
}

/// Stop the spawned local `oep-pdm` child, if any. Called from the app's
/// `on_exit`, the app's `Drop`, and the acceptance tests between sessions.
/// Killing is best-effort: a child that already exited is simply discarded.
pub fn stop_local_service() {
    if let Some(mut child) = LOCAL_SERVICE.lock().unwrap().take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// Resolve the `oep-pdm` binary this panel spawns. Precedence: the
/// `ISOLITH_OEP_PDM_BIN` env override (tests/ops), a binary sitting next to our
/// own executable (an installed bundle), the workspace target dir relative to
/// this crate's manifest (a dev checkout), then `PATH`.
fn resolve_oep_pdm_bin() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("ISOLITH_OEP_PDM_BIN") {
        let p = PathBuf::from(p);
        if p.exists() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sib = dir.join("oep-pdm");
            if sib.exists() {
                return Some(sib);
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    for profile in ["release", "debug"] {
        let cand = root.join("target").join(profile).join("oep-pdm");
        if cand.exists() {
            return Some(cand);
        }
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let cand = dir.join("oep-pdm");
            if cand.exists() {
                return Some(cand);
            }
        }
    }
    None
}

/// The loopback port the local vault binds. Precedence: a valid non-zero
/// `ISOLITH_OEP_PDM_LOCAL_PORT` pins it (tests, capture, conflicts); otherwise
/// the documented default [`LOCAL_VAULT_DEFAULT_PORT`]. The fixed default is
/// what makes solo-bootstrap adoption meaningful: a second app instance (or a
/// leftover server) on `127.0.0.1:8788` is adopted rather than started twice.
fn loopback_port_for_local_vault() -> Result<u16, String> {
    if let Ok(raw) = std::env::var("ISOLITH_OEP_PDM_LOCAL_PORT") {
        if let Ok(port) = raw.trim().parse::<u16>() {
            if port != 0 {
                return Ok(port);
            }
        }
    }
    Ok(LOCAL_VAULT_DEFAULT_PORT)
}

#[cfg(test)]
mod port_tests {
    use super::*;

    /// The deterministic-capture seam: a set `ISOLITH_OEP_PDM_LOCAL_PORT`
    /// pins the loopback port; unset or junk falls back to the documented
    /// default local-vault port (the fixed default everyone can adopt).
    #[test]
    fn local_port_override_pins_or_falls_back() {
        // Take the shared env lock: this test mutates the SAME process-global
        // port env var the integration harnesses pin, and every `#[path]`
        // binary compiles this module test in (so parallel threads must not
        // race it).
        let _env = VAULT_ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // Unset: the documented default port comes back.
        unsafe { std::env::remove_var("ISOLITH_OEP_PDM_LOCAL_PORT") };
        let default = loopback_port_for_local_vault().expect("default port");
        assert_eq!(default, LOCAL_VAULT_DEFAULT_PORT);

        // Set: the exact port is returned.
        unsafe { std::env::set_var("ISOLITH_OEP_PDM_LOCAL_PORT", "29113") };
        assert_eq!(
            loopback_port_for_local_vault().expect("pinned"),
            29113,
            "the pinned port is used verbatim"
        );

        // Junk / zero: falls back to the default, never crashes.
        unsafe { std::env::set_var("ISOLITH_OEP_PDM_LOCAL_PORT", "0") };
        let quiet = loopback_port_for_local_vault().expect("zero falls back");
        assert_eq!(quiet, LOCAL_VAULT_DEFAULT_PORT);
        unsafe { std::env::set_var("ISOLITH_OEP_PDM_LOCAL_PORT", "notaport") };
        let junk = loopback_port_for_local_vault().expect("junk falls back");
        assert_eq!(junk, LOCAL_VAULT_DEFAULT_PORT);
    }
}

/// Does a TCP listener answer on `addr` (any program, PDM or not)? A short
/// connect timeout bounds the probe so a silent foreign listener never blocks
/// startup for the caller's patience.
fn port_is_listening(addr: &str) -> bool {
    use std::net::ToSocketAddrs;
    let Ok(mut it) = addr.to_socket_addrs() else {
        return false;
    };
    let Some(sa) = it.next() else {
        return false;
    };
    std::net::TcpStream::connect_timeout(&sa, std::time::Duration::from_millis(300)).is_ok()
}

/// Ensure a local `oep-pdm` serves the local vault at the resolved loopback
/// address. ADOPT an already-running healthy `oep-pdm` on the port (a second
/// app instance or a leftover session: never started twice, never killed on
/// exit); otherwise SPAWN it as an owned child (killed on clean exit). Returns
/// the base URL plus the ownership.
///
/// A port held by something that is NOT an oep-pdm is a refusal with the port
/// named and one obvious next action (the "refused connection" failure rule).
fn ensure_local_service(persist_dir: &Path) -> Result<(String, LocalServiceOwnership), String> {
    let port = loopback_port_for_local_vault()?;
    let addr = format!("127.0.0.1:{port}");
    let base = format!("http://{addr}/api/v1");

    // ADOPT: a healthy oep-pdm already answering this address is used, never
    // started twice. If it is a child we own (re-ensure in one session), keep
    // ownership so clean shutdown still stops it.
    let already_owned = local_service_running();
    if let Ok(mut adapter) = PdmAdapter::new(&base) {
        if let Ok(h) = adapter.health() {
            if h.service == "oep-pdm" {
                return Ok((
                    base,
                    if already_owned {
                        LocalServiceOwnership::Owned
                    } else {
                        LocalServiceOwnership::Adopted
                    },
                ));
            }
        }
    }

    // A foreign process holds the port: refused, with the port and next action
    // named (stable text guard).
    if port_is_listening(&addr) {
        return Err(format!(
            "cannot start the local vault: {addr} is in use by another program that is not an \
             Isolith PDM service. Stop that program, or set ISOLITH_OEP_PDM_LOCAL_PORT to a free \
             port and try again."
        ));
    }

    // Nothing there: spawn and own the child (stopped on clean exit).
    stop_local_service();
    let bin = resolve_oep_pdm_bin().ok_or_else(|| {
        "oep-pdm binary not found (build the workspace binaries, e.g. cargo build -p oep-pdm)"
            .to_string()
    })?;
    std::fs::create_dir_all(persist_dir).map_err(|e| {
        format!(
            "cannot create local vault directory {}: {e}",
            persist_dir.display()
        )
    })?;
    let child = Command::new(&bin)
        .arg("--addr")
        .arg(&addr)
        .arg("--persist-dir")
        .arg(persist_dir)
        .arg("--no-auth")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            format!(
                "cannot start oep-pdm ({}) for the local vault: {e}",
                bin.display()
            )
        })?;
    if let Ok(mut guard) = LOCAL_SERVICE.lock() {
        *guard = Some(child);
    } else {
        return Err("local service slot poisoned".to_string());
    }

    // Wait for the service to answer health over the real socket (up to 2 s).
    let mut adapter =
        PdmAdapter::new(&base).map_err(|e| format!("cannot bind the PDM client to {base}: {e}"))?;
    for _ in 0..50 {
        if adapter.health().is_ok() {
            return Ok((base, LocalServiceOwnership::Owned));
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    stop_local_service();
    Err(format!(
        "local vault at {base} did not answer health in time"
    ))
}

// ---------------------------------------------------------------------------
// Vault actions (the single code path the buttons and tests both drive).
// ---------------------------------------------------------------------------

/// The shared-folder refusal the panel shows when a raw SMB/NFS path is entered
/// into the vault ADDRESS field. A folder cannot arbitrate a lock, so two people
/// writing the same blob store corrupt it; the fix is named right here.
const SHARED_FOLDER_REFUSAL: &str = "A shared folder (SMB or NFS) is not a multi-user vault. \
     A folder cannot arbitrate a lock, so two people writing the same blob store corrupt it. \
     Run oep-pdm on the file server and point everyone at its address.";

/// Does `input` look like a raw shared-folder path (SMB/UNC or NFS), as opposed
/// to a plain local directory or an HTTP address?
fn is_shared_folder_path(input: &str) -> bool {
    let t = input.trim();
    t.starts_with("\\\\") // SMB UNC: \\server\share
        || t.starts_with("smb://")
        || t.starts_with("nfs://")
        || t.starts_with("//") // //server/share mount-style UNC
        || (t.contains(":\\") && t.contains('\\') && !t.starts_with('/')) // X:\share\...
        || looks_like_nfs_host_path(t)
}

/// NFS-style `host:/path` (a host name, a colon, a slash, and no scheme).
fn looks_like_nfs_host_path(t: &str) -> bool {
    if t.contains("://") {
        return false;
    }
    if let Some((host, rest)) = t.split_once(':') {
        let rest = rest.trim_start_matches('/');
        return !host.is_empty()
            && !host.contains('/')
            && !rest.is_empty()
            && !rest.contains('/')
            && !host.contains(' ')
            && t.contains('/');
    }
    false
}

/// Refresh the catalogue into `st` over `adapter` (shared by all connect
/// paths). The lock display for rows is derived live from `locks` and
/// `known_holders`.
fn refresh_with(st: &mut VaultState, adapter: &mut PdmAdapter) -> Result<(), String> {
    match adapter.catalogue(None) {
        Ok(list) => {
            st.items = list
                .into_iter()
                .map(|i| VaultRow {
                    id: i.id,
                    name: i.name,
                    kind: i.kind,
                    latest_revision: i.latest_revision,
                    revision_count: i.revision_count,
                })
                .collect();
            Ok(())
        }
        Err(e) => Err(format!("cannot list the vault catalogue: {e}")),
    }
}

/// Probe a remote HTTP address and, on success, point the panel at it as a
/// Remote vault and refresh the catalogue. Returns the updated state or the
/// state plus the failure text (no state change on failure).
fn probe_and_set_remote(
    st: &VaultState,
    url: &str,
) -> Result<VaultState, Box<(VaultState, String)>> {
    let mut adapter = match PdmAdapter::new(url) {
        Ok(a) => a,
        Err(e) => return Err(Box::new((st.clone(), e.to_string()))),
    };
    let mut next = st.clone();
    match adapter.health() {
        Ok(_) => {
            next.address = url.to_string();
            next.connected = true;
            next.target = VaultTarget::Remote {
                address: url.to_string(),
            };
            let _ = settings::save_vault_config(
                &VaultState::config_dir(),
                &VaultConfig {
                    target: next.target.clone(),
                },
            );
            if let Err(e) = refresh_with(&mut next, &mut adapter) {
                next.error = Some(e);
            }
            Ok(next)
        }
        Err(e) => {
            next.connected = false;
            Err(Box::new((next, e.to_string())))
        }
    }
}

/// Ensure the local service on `persist_dir` (adopt an already-running
/// `oep-pdm`, or spawn and own a fresh one) and point the panel at it as a
/// Local vault, then refresh the catalogue. The ownership is recorded so the
/// clean-shutdown rule (stop only what we own) is observable and testable.
fn spawn_local_and_set_local(
    st: &VaultState,
    persist_dir: &Path,
) -> Result<VaultState, Box<(VaultState, String)>> {
    let (base, ownership) = match ensure_local_service(persist_dir) {
        Ok(pair) => pair,
        Err(e) => return Err(Box::new((st.clone(), e))),
    };
    let mut next = st.clone();
    next.address = base.clone();
    next.connected = true;
    next.local_ownership = Some(ownership);
    next.target = VaultTarget::Local {
        path: persist_dir.to_path_buf(),
    };
    let _ = settings::save_vault_config(
        &VaultState::config_dir(),
        &VaultConfig {
            target: next.target.clone(),
        },
    );
    if let Ok(mut adapter) = PdmAdapter::new(&base) {
        if let Err(e) = refresh_with(&mut next, &mut adapter) {
            next.error = Some(e);
        }
    }
    Ok(next)
}

/// Parse the address field and connect (the Connect button and tests share
/// this). `http://` URLs become a remote vault; a plain directory path becomes
/// a single-user local vault (loopback spawn, the "directory path is accepted
/// only as a single-user local vault" rule); a raw shared folder is refused
/// with [`SHARED_FOLDER_REFUSAL`] and creates nothing.
fn connect_on(st: &VaultState, input: &str) -> VaultState {
    let mut st = st.clone();
    let text = input.trim().to_string();
    if text.is_empty() {
        st.error = Some("enter a vault address (http://host:port) or a local path".to_string());
        return st;
    }
    if is_shared_folder_path(&text) {
        st.error = Some(SHARED_FOLDER_REFUSAL.to_string());
        return st;
    }
    if text.starts_with("https://") {
        st.error = Some(
            "this client speaks plain HTTP to the PDM service; use http:// (TLS termination is a \
             server-side concern)"
                .to_string(),
        );
        return st;
    }
    if text.starts_with("http://") {
        return match probe_and_set_remote(&st, &text) {
            Ok(new_st) => new_st,
            Err(boxed) => {
                let (mut new_st, msg) = *boxed;
                new_st.connected = false;
                new_st.error = Some(format!("cannot connect to {text}: {msg}"));
                new_st
            }
        };
    }
    // A plain directory path: a single-user local vault at that path.
    let path = PathBuf::from(&text);
    if path.components().count() > 0 && (text.contains('/') || text.contains('\\')) {
        return match spawn_local_and_set_local(&st, &path) {
            Ok(new_st) => new_st,
            Err(boxed) => {
                let (mut new_st, msg) = *boxed;
                new_st.error = Some(msg);
                new_st
            }
        };
    }
    st.error = Some(
        "not a vault address. Use http://host:port for a shared vault, or a directory path for a \
         single-user local vault."
            .to_string(),
    );
    st
}

/// The panel's refresh action: re-probe the service and reload the catalogue.
fn refresh_on(st: &VaultState) -> VaultState {
    let mut st = st.clone();
    if st.address.is_empty() {
        st.error = Some("no vault connected: enter an address or create a local vault".to_string());
        return st;
    }
    match PdmAdapter::new(&st.address) {
        Ok(mut adapter) => match adapter.health() {
            Ok(_) => {
                st.connected = true;
                match refresh_with(&mut st, &mut adapter) {
                    Ok(()) => st.error = None,
                    Err(e) => st.error = Some(e),
                }
            }
            Err(e) => {
                st.connected = false;
                st.error = Some(format!("vault unreachable: {e}"));
            }
        },
        Err(e) => {
            st.connected = false;
            st.error = Some(format!("cannot bind the PDM client: {e}"));
        }
    }
    st
}

/// Parse vault file bytes into the canonical model: STEP through the importer
/// hub (never a second parser), `.oepdoc` through the canonical JSON reader.
fn parse_vault_file(bytes: &[u8], format: &str) -> Result<oep_import::Document, String> {
    match format {
        "oepdoc" | "oep-geo" | "" => {
            let text = std::str::from_utf8(bytes)
                .map_err(|e| format!("oepdoc bytes are not UTF-8: {e}"))?;
            oep_import::Document::from_json_pretty(text)
                .map_err(|e| format!("oepdoc parse failed: {e}"))
        }
        _ => match oep_import::import_bytes(oep_import::SourceKind::Step, bytes) {
            Ok(oep_import::ImportOutcome::Imported { document, .. }) => Ok(document),
            Ok(oep_import::ImportOutcome::Skipped { source, reason })
            | Ok(oep_import::ImportOutcome::Reserved { source, reason }) => {
                Err(format!("{source:?} skipped: {reason}"))
            }
            Err(e) => Err(format!("import failed: {e}")),
        },
    }
}

/// Open-from-PDM: fetch the latest revision's bytes through the adapter, parse
/// them into the canonical model, and set the working document. The document is
/// local from here on - a later connection failure cannot lose it.
fn open_item_on(st: &VaultState, name: &str) -> VaultState {
    let mut st = st.clone();
    if st.address.is_empty() || !st.connected {
        st.error = Some(
            "not connected to a vault: open is unavailable until the vault is reachable"
                .to_string(),
        );
        return st;
    }
    let mut adapter = match PdmAdapter::new(&st.address) {
        Ok(a) => a,
        Err(e) => {
            st.error = Some(format!("cannot bind the PDM client: {e}"));
            return st;
        }
    };
    match adapter.open_from_pdm(name) {
        Ok(file) => {
            let opened_rev = file.rev.clone();
            match parse_vault_file(&file.bytes, &file.format) {
                Ok(doc) => {
                    let hash = vault_doc_hash(&doc);
                    let working = WorkingDoc {
                        item: name.to_string(),
                        source: st.address.clone(),
                        rev: opened_rev.clone(),
                        filename: file.filename.clone(),
                        doc,
                        hash,
                    };
                    st.edit_pending = working_part_name(&working.doc);
                    st.working = Some(working);
                    st.error = None;
                }
                Err(e) => {
                    st.error = Some(format!(
                        "opened {name} rev {opened_rev} but could not parse it into the editor: {e}"
                    ));
                }
            }
        }
        Err(e) => {
            st.error = Some(format!("cannot open {name}: {e}"));
        }
    }
    st
}

/// Check out an item: acquire the working-set lock through the client. A second
/// check out (any other holder) is refused by the server with a `lock_conflict`
/// that names the current holder; that refusal is surfaced verbatim.
fn checkout_on(st: &VaultState, name: &str) -> VaultState {
    let mut st = st.clone();
    if st.address.is_empty() || !st.connected {
        st.error = Some(if st.address.is_empty() {
            "no vault connected: select a vault before checking out".to_string()
        } else {
            "vault unreachable: reconnect before checking out".to_string()
        });
        return st;
    }
    let Some(row) = st.row(name).cloned() else {
        st.error = Some(format!("no such item in this vault: {name}"));
        return st;
    };
    if let Some(l) = st.lock_named(name) {
        st.error = Some(format!(
            "already checked out: {name} is locked by {0} (you)",
            l.holder
        ));
        return st;
    }
    let client = match PdmClient::new(&st.address) {
        Ok(c) => c,
        Err(e) => {
            st.error = Some(format!("cannot bind the PDM client: {e}"));
            return st;
        }
    };
    match client.acquire_lock(
        &row.id,
        &LockAcquireRequest {
            holder: st.holder.clone(),
        },
    ) {
        Ok(view) => {
            st.locks.push(HeldLock {
                item_id: row.id.clone(),
                item_name: row.name.clone(),
                holder: st.holder.clone(),
                token: view.token.clone(),
            });
            st.known_holders.retain(|(n, _)| n != &row.name);
            st.error = None;
        }
        Err(e) => {
            // The server's 409 names the holder; remember it for the row label.
            let msg = e.to_string();
            let holder =
                extract_holder_from_conflict(&msg).unwrap_or_else(|| "another user".to_string());
            st.known_holders.retain(|(n, _)| n != &row.name);
            st.known_holders.push((row.name.clone(), holder.clone()));
            st.error = Some(format!(
                "check out of {} refused: lock conflict: already held by {holder}",
                row.name
            ));
        }
    }
    st
}

/// Pull the holder name out of the server's `lock_conflict` message
/// (`lock already held by <holder> ...`), for display and refusal quoting.
fn extract_holder_from_conflict(msg: &str) -> Option<String> {
    let marker = "held by ";
    let idx = msg.find(marker)?;
    let rest = &msg[idx + marker.len()..];
    let end = rest.find(['.', '(', ',', ' ', '\n']).unwrap_or(rest.len());
    Some(rest[..end].to_string())
}

/// Release a held lock explicitly (the working-set teardown).
fn release_on(st: &VaultState, name: &str) -> VaultState {
    let mut st = st.clone();
    let Some(lock) = st.lock_named(name).cloned() else {
        st.error = Some(format!("{name} is not checked out by this client"));
        return st;
    };
    match PdmClient::new(&st.address) {
        Ok(client) => match client.release_lock(
            &lock.item_id,
            &LockReleaseRequest {
                token: lock.token.clone(),
            },
        ) {
            Ok(_) => {
                st.locks.retain(|l| l.item_name != name);
                st.known_holders.retain(|(n, _)| n != name);
                st.error = None;
            }
            Err(e) => st.error = Some(format!("cannot release {name}: {e}")),
        },
        Err(e) => st.error = Some(format!("cannot bind the PDM client: {e}")),
    }
    st
}

/// Apply a real edit to the working document: rename its first part through the
/// canonical model. This is a genuine document mutation (the canonical bytes
/// and the FNV hash change), it is LOCAL, and it stays while the vault is
/// unreachable - publication happens only at check in.
fn apply_edit_on(st: &VaultState, new_name: &str) -> VaultState {
    let mut st = st.clone();
    let Some(working) = st.working.as_mut() else {
        st.error = Some("no document open from the vault to edit".to_string());
        return st;
    };
    let name = new_name.trim().to_string();
    if name.is_empty() {
        st.error = Some("a part name cannot be empty".to_string());
        return st;
    }
    if let Some(part) = working.doc.parts.first_mut() {
        part.name = name.clone();
        working.hash = vault_doc_hash(&working.doc);
        st.edit_pending = name;
        st.error = None;
    } else {
        st.error = Some(
            "the opened document has no part to rename; edit a STEP or oepdoc part".to_string(),
        );
    }
    st
}

/// Check in: publish the current working document as the item's next revision
/// through `save_revisions_to_pdm`, then release the lock. Offline (service
/// unreachable) it reports the disconnected state and keeps the edit - the
/// working document is untouched. On reconnect the same call succeeds and the
/// assigned revision is reported.
fn checkin_on(st: &VaultState) -> VaultState {
    let mut st = st.clone();
    let Some(working) = st.working.clone() else {
        st.error = Some("no document open from the vault to check in".to_string());
        return st;
    };
    if st.address.is_empty() {
        st.error = Some(
            "disconnected: not connected to a vault. Your edit is kept; connect to check in."
                .to_string(),
        );
        return st;
    }
    let mut adapter = match PdmAdapter::new(&st.address) {
        Ok(a) => a,
        Err(e) => {
            st.error = Some(format!(
                "disconnected: cannot bind the PDM client ({e}). Your edit is kept; reconnect to \
                 check in."
            ));
            return st;
        }
    };
    // Health gate: an unreachable vault must never destroy the edit.
    match adapter.health() {
        Ok(_) => st.connected = true,
        Err(e) => {
            st.connected = false;
            st.error = Some(format!(
                "disconnected: the vault is unreachable ({e}). Your edit is kept unchanged; \
                 reconnect to check in."
            ));
            return st;
        }
    }

    // Ensure the lock: after a service restart the in-memory lease is gone, so
    // re-acquire before publishing. A lock held by someone else refuses and
    // names the holder - no publish.
    if st.lock_named(&working.item).is_none() {
        let row = st.row(&working.item).cloned();
        let Some(row) = row else {
            st.error = Some(format!("item {} is not in the vault anymore", working.item));
            return st;
        };
        let client = match PdmClient::new(&st.address) {
            Ok(c) => c,
            Err(e) => {
                st.error = Some(format!("cannot bind the PDM client: {e}"));
                return st;
            }
        };
        match client.acquire_lock(
            &row.id,
            &LockAcquireRequest {
                holder: st.holder.clone(),
            },
        ) {
            Ok(view) => {
                st.locks.push(HeldLock {
                    item_id: row.id.clone(),
                    item_name: row.name.clone(),
                    holder: st.holder.clone(),
                    token: view.token.clone(),
                });
            }
            Err(e) => {
                let holder = extract_holder_from_conflict(&e.to_string())
                    .unwrap_or_else(|| "another user".to_string());
                st.error = Some(format!(
                    "check in of {} refused: lock conflict: already held by {holder}",
                    working.item
                ));
                return st;
            }
        }
    }

    // Publish the current canonical bytes as the next revision.
    let bytes = match working.doc.to_json_pretty() {
        Ok(b) => b.into_bytes(),
        Err(e) => {
            st.error = Some(format!("cannot serialize the working document: {e}"));
            return st;
        }
    };
    let saved = match adapter.save_revisions_to_pdm(
        &working.item,
        &working_filename(&working.filename),
        "oepdoc",
        bytes,
        "check in from the Isolith UI",
    ) {
        Ok(saved) => saved,
        Err(e) => {
            st.error = Some(format!("check in of {} failed: {e}", working.item));
            return st;
        }
    };
    st.checked_in = Some((working.item.clone(), saved.revision.clone()));

    // Release on check in (the working-set teardown).
    if let Some(lock) = st.lock_named(&working.item).cloned() {
        if let Ok(client) = PdmClient::new(&st.address) {
            let _ = client.release_lock(
                &lock.item_id,
                &LockReleaseRequest {
                    token: lock.token.clone(),
                },
            );
        }
        st.locks.retain(|l| l.item_name != working.item);
        st.known_holders.retain(|(n, _)| n != &working.item);
    }
    // Refresh the item list so the row reflects the just-published revision.
    if let Ok(mut adapter) = PdmAdapter::new(&st.address) {
        let _ = refresh_with(&mut st, &mut adapter);
    }
    st.error = None;
    st
}

/// The file name to store on check in: keep the opened file's stem with the
/// canonical `.oepdoc` extension (the document is the source of truth).
fn working_filename(original: &str) -> String {
    let stem = Path::new(original)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "document".to_string());
    format!("{stem}.oepdoc")
}

/// The first part's name of the working document (the editable field's value).
fn working_part_name(doc: &oep_import::Document) -> String {
    doc.parts
        .first()
        .map(|p| p.name.clone())
        .unwrap_or_default()
}

/// FNV-1a-64 over the canonical `.oepdoc` bytes - the engine's own frame-hash
/// scheme (same constants as `oep_viewer::backend::frame_hash`), applied to the
/// deterministic canonical serialization exactly like `doc_io::document_hash`.
/// The vault panel keeps this local helper so it can fingerprint its working
/// document without importing the doc panel's private module.
fn vault_doc_hash(doc: &oep_import::Document) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let text = doc
        .to_json_pretty()
        .expect("canonical oep-geo Document always serializes");
    let mut h = OFFSET;
    for &byte in text.as_bytes() {
        h ^= u64::from(byte);
        h = h.wrapping_mul(PRIME);
    }
    h
}

// ---------------------------------------------------------------------------
// Context store plumbing (the palette/doc pattern).
// ---------------------------------------------------------------------------

fn read_state(ctx: &egui::Context) -> VaultState {
    ctx.data(|d| d.get_temp(egui::Id::unique(VAULT_STATE_KEY)))
        .unwrap_or_default()
}

fn write_state(ctx: &egui::Context, state: &VaultState) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(VAULT_STATE_KEY), state.clone()));
    ctx.data_mut(|d| d.insert_temp::<String>(egui::Id::unique(VAULT_REPORT_KEY), state.report()));
}

/// The UI-G1 oracle report, read back through the same `egui::Context` the app
/// renders into (a plain `String`, so the `#[path]`-included copies share its
/// identity). Called by the acceptance tests, never by the shipped binary,
/// hence the dead-code allowance.
#[allow(dead_code)]
pub fn report(ctx: &egui::Context) -> String {
    ctx.data(|d| d.get_temp::<String>(egui::Id::unique(VAULT_REPORT_KEY)))
        .unwrap_or_default()
}

/// Is the vault panel currently open?
#[allow(dead_code)]
pub fn is_open(ctx: &egui::Context) -> bool {
    read_state(ctx).open
}

/// Connect the panel to an address (test seam; the same `connect_on` the
/// Connect button drives).
#[allow(dead_code)]
pub fn connect(ctx: &egui::Context, address: &str) {
    let st = read_state(ctx);
    write_state(ctx, &connect_on(&st, address));
}

/// Open-from-PDM through the panel (test seam; the same `open_item_on` the Open
/// buttons drive). Also hands the opened document to the viewport through the
/// UI-H0B hand-off (the single code path a crash-recovery restore reuses), so
/// an open and a recovery show the same document on screen.
#[allow(dead_code)]
pub fn open_item(ctx: &egui::Context, name: &str) {
    let st = read_state(ctx);
    write_state(ctx, &open_item_on(&st, name));
    hand_working_doc_to_viewport(ctx, false);
}

/// Refresh the panel (test seam; the same `refresh_on` the Refresh button
/// drives).
#[allow(dead_code)]
pub fn refresh(ctx: &egui::Context) {
    let st = read_state(ctx);
    write_state(ctx, &refresh_on(&st));
}

/// Set the client identity the panel acquires locks as (test seam).
#[allow(dead_code)]
pub fn set_holder(ctx: &egui::Context, holder: &str) {
    let mut st = read_state(ctx);
    st.holder = holder.to_string();
    write_state(ctx, &st);
}

/// Reset the panel to a fresh first-run state (test seam; the config file on
/// disk is untouched).
#[allow(dead_code)]
pub fn reset_state(ctx: &egui::Context) {
    write_state(ctx, &VaultState::default());
}

/// Open the panel (test seam; the user uses the Vault button or Ctrl+Shift+V).
#[allow(dead_code)]
pub fn open_panel(ctx: &egui::Context) {
    let mut st = read_state(ctx);
    st.open = true;
    write_state(ctx, &st);
}

// ---------------------------------------------------------------------------
// UI-G3 UI-AUTOSAVE content seam (orchestrator-granted, ADDITIVE ONLY).
//
// Two public functions and nothing else: a reader of the working document's
// canonical JSON and a restorer that installs canonical JSON as UNSAVED
// changes. Granted so `crates/oep-app/src/autosave.rs` can snapshot and
// restore the working-document bytes that check-in publishes, without
// widening this file beyond the accepted seam. No existing signature or
// behaviour is touched, and no field of `WorkingDoc`/`VaultState` changes.
// ---------------------------------------------------------------------------

/// Read the working document's canonical JSON exactly as check-in serialises
/// it (`working.doc.to_json_pretty()`), or `None` when no document is open.
/// The value is byte-comparable with what [`checkin_on`] publishes through
/// `save_revisions_to_pdm`, so an autosave envelope holding it can be
/// compared honestly against a published revision.
pub fn working_doc_canonical_json(ctx: &egui::Context) -> Option<String> {
    let st = read_state(ctx);
    let w = st.working?;
    w.doc.to_json_pretty().ok()
}

// ---------------------------------------------------------------------------
// UI-H0B VIEWPORT-SYNC-RECOVERY: the hand-off (the card's "add exactly that
// one function and say so").
//
// The G3 seam put recovered content into the working document only; the
// viewport never saw it. This card closes that with ONE code path: whenever a
// working document reaches this panel (open-from-vault, or the crash-recovery
// restore), it is ALSO handed to the doc panel's single viewport entry
// [`doc::hand_document_to_viewport`], so the editor's current document - and
// with it the native title bar, the status-bar document field, the model-tree
// header and the DOC_REPORT_KEY oracle - shows exactly that document. There
// is no second "recovered document" model; recovery is the same hand-off a
// vault open uses, with the recovered content marked unsaved.
// ---------------------------------------------------------------------------

/// Hand the current working document to the viewport through the doc panel's
/// single entry. `unsaved` marks the content as unsaved changes (true after a
/// crash-recovery restore, the G3 state; false for a vault open, which is the
/// opened revision). Reads the FRESH working document from this panel's own
/// context store (the caller has written state before calling), so the bytes
/// handed to the viewport are exactly what check-in will publish. Best-effort
/// and additive: a failure is surfaced through the doc panel's own error
/// field, never a hard error.
fn hand_working_doc_to_viewport(ctx: &egui::Context, unsaved: bool) {
    let st = read_state(ctx);
    let Some(w) = st.working.as_ref() else {
        return;
    };
    let Ok(json) = w.doc.to_json_pretty() else {
        return;
    };
    let _ = doc::hand_document_to_viewport(ctx, &w.filename, &json, unsaved);
}

/// Install canonical `.oepdoc` JSON as UNSAVED changes to the working document.
///
/// Parses with the SAME parse path `open_item_on` uses ([`parse_vault_file`],
/// oepdoc branch) and recomputes the working fingerprint the same way
/// [`vault_doc_hash`] does. When a working document is already present
/// (same-session restore) its `item`/`source`/`rev`/`filename` are left
/// untouched and only the body + fingerprint are replaced. When none is
/// present (a fresh launch after a crash) it is built from the supplied
/// identity, so check-in still publishes on top of the item and the vault
/// revision does not move until that check-in.
pub fn restore_working_doc(
    ctx: &egui::Context,
    name: &str,
    source: &str,
    base_rev: &str,
    filename: &str,
    canonical_json: &str,
) -> Result<(), String> {
    let mut st = read_state(ctx);
    let doc = parse_vault_file(canonical_json.as_bytes(), "oepdoc")?;
    let hash = vault_doc_hash(&doc);
    match st.working.as_mut() {
        Some(w) => {
            w.doc = doc;
            w.hash = hash;
        }
        None => {
            st.working = Some(WorkingDoc {
                item: name.to_string(),
                source: source.to_string(),
                rev: base_rev.to_string(),
                filename: filename.to_string(),
                doc,
                hash,
            });
        }
    }
    if let Some(w) = st.working.as_ref() {
        st.edit_pending = working_part_name(&w.doc);
    }
    st.error = None;
    write_state(ctx, &st);
    // UI-H0B: the restored (recovered) document is handed to the viewport as
    // unsaved changes through the ONE hand-off a vault open uses, so the
    // recovered document appears on screen, not only in the working set.
    hand_working_doc_to_viewport(ctx, true);
    Ok(())
}

// ---------------------------------------------------------------------------
// First-frame init and per-frame show.
// ---------------------------------------------------------------------------

/// First-frame init: load the persisted vault target and reconnect to it. A
/// configured LOCAL vault is ensured again (adopt an already-running server on
/// the port, or spawn and own one; "the next launch reopens the same vault");
/// a configured REMOTE vault is probed and its catalogue listed. On a FIRST
/// run with `solo_bootstrap` set (the shipped binary), a vault with no
/// `vault.conf` is auto-created as the default local vault - zero prompts, no
/// config file, no compose.
fn first_frame_init(ctx: &egui::Context, st: &mut VaultState, solo_bootstrap: bool) {
    st.initialized = true;
    if st.holder.is_empty() {
        let override_holder =
            ctx.data(|d| d.get_temp::<String>(egui::Id::unique(VAULT_HOLDER_KEY)));
        st.holder = override_holder
            .unwrap_or_else(|| std::env::var("USER").unwrap_or_else(|_| "designer".to_string()));
    }
    let cfg = settings::load_vault_config(&VaultState::config_dir());
    match cfg.target.clone() {
        VaultTarget::None => {
            // SOLO-BOOTSTRAP: a first run (no vault.conf) auto-creates the
            // default local vault under the app-data path and connects. Zero
            // prompts; the failure text, when the local service cannot start,
            // names the next action (the "no vault configured" empty state).
            if solo_bootstrap {
                let path = VaultState::default_vault_dir();
                match spawn_local_and_set_local(st, &path) {
                    Ok(n) => *st = n,
                    Err(boxed) => {
                        let (n, msg) = *boxed;
                        *st = n;
                        st.error = Some(format!("cannot start the local vault: {msg}"));
                        st.connected = false;
                    }
                }
            } else {
                st.target = VaultTarget::None;
            }
        }
        VaultTarget::Local { path } => {
            let (base, ownership) = match ensure_local_service(&path) {
                Ok(pair) => pair,
                Err(e) => {
                    st.target = cfg.target.clone();
                    st.error = Some(format!("cannot open the local vault: {e}"));
                    return;
                }
            };
            st.target = VaultTarget::Local { path };
            st.address = base.clone();
            st.connected = true;
            st.local_ownership = Some(ownership);
            if let Ok(mut adapter) = PdmAdapter::new(&base) {
                if let Err(e) = refresh_with(st, &mut adapter) {
                    st.error = Some(e);
                }
            }
        }
        VaultTarget::Remote { address } => {
            st.target = VaultTarget::Remote {
                address: address.clone(),
            };
            st.address = address.clone();
            match PdmAdapter::new(&address) {
                Ok(mut adapter) => match adapter.health() {
                    Ok(_) => {
                        st.connected = true;
                        if let Err(e) = refresh_with(st, &mut adapter) {
                            st.error = Some(e);
                        }
                    }
                    Err(e) => {
                        st.connected = false;
                        st.error = Some(format!("vault unreachable: {e}"));
                    }
                },
                Err(e) => {
                    st.connected = false;
                    st.error = Some(format!("cannot bind the PDM client: {e}"));
                }
            }
        }
    }
    st.address_input = st.address.clone();
}

/// Draw the vault panel layer on the shell: the overlay when open, plus the
/// top-right toggle and the status-bar readout always.
pub fn show(ctx: &egui::Context, app: &mut App) {
    let solo_bootstrap = app.solo_bootstrap;
    let mut state = read_state(ctx);

    if !state.initialized {
        first_frame_init(ctx, &mut state, solo_bootstrap);
    }

    // Ctrl+Shift+V (or Ctrl/Cmd+Shift+V) toggles the panel.
    let ctrl_shift_v = ctx.input_mut(|i| {
        i.consume_key(
            egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT),
            egui::Key::V,
        ) || i.consume_key(
            egui::Modifiers::CTRL.plus(egui::Modifiers::SHIFT),
            egui::Key::V,
        )
    });
    if ctrl_shift_v {
        state.open = !state.open;
    }

    // A persistent "Vault" toggle button in the top-right (the discoverable
    // affordance; the keyboard binding above is the power-user path). Clicking
    // it toggles the panel; tests and the screenshot injector drive it through
    // this same button.
    if shell_toggle(ctx, &state) {
        state.open = !state.open;
    }

    if state.open {
        overlay(ctx, &mut state);
    }

    write_state(ctx, &state);
    status_bar_readout(ctx, &state);
}

/// The always-visible "Vault" toggle button (top-right, clear of the palette
/// hint). Returns whether it was clicked this frame.
fn shell_toggle(ctx: &egui::Context, state: &VaultState) -> bool {
    let mut clicked = false;
    egui::Area::new(egui::Id::unique("ui_g1_vault_toggle"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-10.0, 5.0))
        .fade_in(false)
        .show(ctx, |ui| {
            let label = if state.open { "Close vault" } else { "Vault" };
            if ui.button(label).clicked() {
                clicked = true;
            }
        });
    clicked
}

/// The always-on status-bar residence of the vault state: a compact readout
/// anchored in the bottom strip. The lock state of any item the app holds is
/// named here (the card's "lock state visible ... in the status bar").
fn status_bar_readout(ctx: &egui::Context, state: &VaultState) {
    let mut text = if state.target == VaultTarget::None {
        "vault: none - open the Vault panel to create or connect one".to_string()
    } else {
        format!("vault: {}", state.connection_label())
    };
    for lock in &state.locks {
        text.push_str(&format!(" | {} locked by {}", lock.item_name, lock.holder));
    }
    egui::Area::new(egui::Id::unique("ui_g1_vault_status"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-8.0, -3.0))
        .fade_in(false)
        .show(ctx, |ui| {
            ui.add(egui::Label::new(egui::RichText::new(text).weak()));
        });
}

/// The buttons/fields this frame's overlay wants to act on (collected inside
/// the paint closure, applied after it so the context can be re-borrowed).
#[derive(Default)]
struct OverlayClicks {
    connect: bool,
    refresh: bool,
    create_local: bool,
    use_local: bool,
    dismiss: bool,
    open: Option<String>,
    checkout: Option<String>,
    release: Option<String>,
    apply_edit: bool,
    checkin: bool,
}

/// Draw the open vault panel (a self-contained `egui::Area`, never a native
/// panel, so the one-Pane AccessKit contract is untouched).
fn overlay(ctx: &egui::Context, state: &mut VaultState) {
    let mut clicks = OverlayClicks::default();

    egui::Area::new(egui::Id::unique("ui_g1_vault_panel"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 80.0))
        .constrain(true)
        .fade_in(false)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(OVERLAY_WIDTH);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(theme::heading(
                            theme::mode_of(ui),
                            crate::app::panels::i18n::t(ui.ctx(), "Vault"),
                        ));
                        ui.separator();
                        ui.label(egui::RichText::new(state.connection_label()).monospace());
                    });
                    ui.add_space(6.0);

                    // ---- UI-H5 UI-ONBOARDING: the "no vault configured"
                    // empty state. On a fresh profile (or any profile with no
                    // vault.conf) the panel says what a vault is FOR and
                    // offers the ONE action that fills it: create a local
                    // vault. No dead grey panel - every first-run surface
                    // names its purpose and its first step.
                    if state.target == VaultTarget::None {
                        let p = oep_ui_theme::Palette::resolve(theme::mode_of(ui));
                        egui::Frame::new()
                            .fill(p.surface_raised)
                            .stroke(egui::Stroke::new(1.0, p.accent))
                            .corner_radius(egui::CornerRadius::same(4))
                            .inner_margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                ui.set_width(OVERLAY_WIDTH - 24.0);
                                ui.label(
                                    theme::heading(
                                        theme::mode_of(ui),
                                        crate::app::panels::i18n::t(
                                            ui.ctx(),
                                            "No vault configured",
                                        ),
                                    )
                                    .size(13.0),
                                );
                                ui.label(
                                    egui::RichText::new(
                                        "A vault stores every revision of your parts, so nothing \
                                         you save is ever lost. The first step is a one-click \
                                         local vault on this machine.",
                                    )
                                    .weak()
                                    .size(11.0),
                                );
                                ui.add_space(6.0);
                                if ui
                                    .add_sized(
                                        [260.0, 26.0],
                                        egui::Button::new(
                                            egui::RichText::new(crate::app::panels::i18n::t(
                                                ui.ctx(),
                                                "Create a local vault",
                                            ))
                                            .size(12.0),
                                        ),
                                    )
                                    .on_hover_text(
                                        "Starts oep-pdm on loopback at the default persist dir",
                                    )
                                    .clicked()
                                {
                                    clicks.create_local = true;
                                }
                            });
                        ui.add_space(6.0);
                    }

                    // ---- Address + connect row (the collaboration seam) ----
                    ui.horizontal(|ui| {
                        let edit = egui::TextEdit::singleline(&mut state.address_input)
                            .id(egui::Id::unique(ADDRESS_ID))
                            .hint_text(crate::app::panels::i18n::t(
                                ui.ctx(),
                                "http://host:port (shared) or a local path (single user)",
                            ))
                            .desired_width(340.0)
                            .margin(egui::vec2(6.0, 4.0));
                        let _ = ui.add(edit);
                        if ui
                            .button(crate::app::panels::i18n::t(ui.ctx(), "Connect"))
                            .clicked()
                        {
                            clicks.connect = true;
                        }
                        if ui
                            .button(crate::app::panels::i18n::t(ui.ctx(), "Refresh"))
                            .clicked()
                        {
                            clicks.refresh = true;
                        }
                    });
                    ui.add_space(4.0);

                    // ---- The local-vault actions ----
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(crate::app::panels::i18n::t(
                                ui.ctx(),
                                "Local vault:",
                            ))
                            .weak(),
                        );
                        if ui
                            .button(crate::app::panels::i18n::t(ui.ctx(), "Use a local vault"))
                            .clicked()
                        {
                            clicks.use_local = true;
                        }
                        if ui
                            .button(crate::app::panels::i18n::t(
                                ui.ctx(),
                                "Create a local vault",
                            ))
                            .clicked()
                        {
                            clicks.create_local = true;
                        }
                        ui.label(
                            egui::RichText::new(format!(
                                "default: {}",
                                VaultState::default_vault_dir().display()
                            ))
                            .weak()
                            .small(),
                        );
                    });

                    // ---- Refusal / error surface ----
                    if let Some(err) = state.error.clone() {
                        let p = oep_ui_theme::Palette::resolve(theme::mode_of(ui));
                        ui.add_space(6.0);
                        egui::Frame::new()
                            .fill(p.surface_raised)
                            .stroke(egui::Stroke::new(1.0, p.danger))
                            .corner_radius(egui::CornerRadius::same(4))
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(&err).monospace().color(p.danger));
                                ui.add_space(4.0);
                                if ui
                                    .button(crate::app::panels::i18n::t(ui.ctx(), "Dismiss"))
                                    .clicked()
                                {
                                    clicks.dismiss = true;
                                }
                            });
                    }

                    // ---- Item list ----
                    ui.add_space(6.0);
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(theme::heading(
                            theme::mode_of(ui),
                            format!("Items ({}):", state.items.len()),
                        ));
                    });
                    egui::ScrollArea::vertical()
                        .max_height(ITEMS_HEIGHT)
                        .show(ui, |ui| {
                            if state.items.is_empty() {
                                ui.label(
                                    egui::RichText::new(
                                        "No items in this vault yet. Publish a document as the \
                                         first revision of an item by checking it in.",
                                    )
                                    .weak(),
                                );
                            }
                            for row in state.items.clone() {
                                let lock = state.row_lock_state(&row.name);
                                let lock_note = match lock.as_str() {
                                    "you" => "LOCKED (you)".to_string(),
                                    _ if lock.starts_with("held-by-") => {
                                        format!("locked by {}", &lock["held-by-".len()..])
                                    }
                                    _ => "unlocked".to_string(),
                                };
                                let p = oep_ui_theme::Palette::resolve(theme::mode_of(ui));
                                ui.horizontal(|ui| {
                                    ui.label(
                                        theme::heading(theme::mode_of(ui), &row.name).monospace(),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{} - rev {} - {} rev{}",
                                            row.kind,
                                            row.latest_revision.as_deref().unwrap_or("-"),
                                            row.revision_count,
                                            if row.revision_count == 1 { "" } else { "s" }
                                        ))
                                        .weak(),
                                    );
                                    ui.label(
                                        egui::RichText::new(&lock_note)
                                            .color(if lock == "you" {
                                                p.accent
                                            } else if lock.starts_with("held-by-") {
                                                p.danger
                                            } else {
                                                p.text_muted
                                            })
                                            .small(),
                                    );
                                    if ui.button(format!("Open {0}", row.name)).clicked() {
                                        clicks.open = Some(row.name.clone());
                                    }
                                    if lock == "you" {
                                        if ui.button(format!("Release {0}", row.name)).clicked() {
                                            clicks.release = Some(row.name.clone());
                                        }
                                    } else if ui
                                        .button(format!("Check out {0}", row.name))
                                        .clicked()
                                    {
                                        clicks.checkout = Some(row.name.clone());
                                    }
                                });
                            }
                        });

                    // ---- Working document section ----
                    if let Some(w) = state.working.clone() {
                        ui.add_space(6.0);
                        ui.separator();
                        ui.label(theme::heading(
                            theme::mode_of(ui),
                            crate::app::panels::i18n::t(ui.ctx(), "Open document"),
                        ));
                        ui.label(
                            egui::RichText::new(format!(
                                "{} rev {} - from {}\nfile {} - hash {}",
                                w.item, w.rev, w.source, w.filename, w.hash
                            ))
                            .monospace()
                            .small(),
                        );
                        ui.horizontal(|ui| {
                            ui.label(crate::app::panels::i18n::t(ui.ctx(), "part name:"));
                            let edit = egui::TextEdit::singleline(&mut state.edit_pending)
                                .id(egui::Id::unique(EDIT_ID))
                                .desired_width(220.0)
                                .margin(egui::vec2(6.0, 4.0));
                            let _ = ui.add(edit);
                            if ui
                                .button(crate::app::panels::i18n::t(ui.ctx(), "Apply edit"))
                                .clicked()
                            {
                                clicks.apply_edit = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(if state.connected {
                                    "checked out: editable; check in publishes the next revision"
                                } else {
                                    "disconnected: still editable locally; reconnect to check in"
                                })
                                .weak(),
                            );
                            if ui
                                .button(crate::app::panels::i18n::t(ui.ctx(), "Check in"))
                                .clicked()
                            {
                                clicks.checkin = true;
                            }
                        });
                        if let Some((item, rev)) = &state.checked_in {
                            ui.label(
                                egui::RichText::new(format!(
                                    "checked in: {item} is now revision {rev}"
                                ))
                                .monospace()
                                .small(),
                            );
                        }
                    }
                });
            });
        });

    // Escape closes the panel.
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        state.open = false;
    }

    // Capture the field text before running actions.
    let address_text = state.address_input.clone();
    let edit_text = state.edit_pending.clone();

    // Fold this frame's interactions into the caller-owned copy (never a stale
    // re-read of the store: `state` already carries this frame's open toggle).
    *state = compose(ctx, state.clone(), clicks, &address_text, &edit_text);
}

/// Fold one frame's overlay interactions into a caller-owned copy of the state,
/// writing the result to the context store so the oracle is fresh immediately.
fn compose(
    ctx: &egui::Context,
    mut w: VaultState,
    clicks: OverlayClicks,
    address_text: &str,
    edit_text: &str,
) -> VaultState {
    if clicks.dismiss {
        w.error = None;
    }
    if clicks.create_local {
        let path = VaultState::default_vault_dir();
        w = match spawn_local_and_set_local(&w, &path) {
            Ok(n) => n,
            Err(boxed) => {
                let (mut n, msg) = *boxed;
                n.error = Some(msg);
                n
            }
        };
    } else if clicks.use_local {
        let input = if address_text.trim().is_empty() {
            VaultState::default_vault_dir().display().to_string()
        } else {
            address_text.trim().to_string()
        };
        if is_shared_folder_path(&input) {
            w.error = Some(SHARED_FOLDER_REFUSAL.to_string());
        } else {
            let path = PathBuf::from(&input);
            w = match spawn_local_and_set_local(&w, &path) {
                Ok(n) => n,
                Err(boxed) => {
                    let (mut n, msg) = *boxed;
                    n.error = Some(msg);
                    n
                }
            };
        }
    } else if clicks.connect {
        w = connect_on(&w, address_text);
    }
    if clicks.refresh {
        w = refresh_on(&w);
    }
    if let Some(name) = clicks.open {
        w = open_item_on(&w, &name);
        // UI-H0B: an open from the vault hands the document to the viewport
        // (the same hand-off a recovery restore uses), so the opened document
        // reaches the screen, not just the working set.
        write_state(ctx, &w);
        hand_working_doc_to_viewport(ctx, false);
    }
    if let Some(name) = clicks.checkout {
        w = checkout_on(&w, &name);
    }
    if let Some(name) = clicks.release {
        w = release_on(&w, &name);
    }
    if clicks.apply_edit {
        w = apply_edit_on(&w, edit_text);
    }
    if clicks.checkin {
        w = checkin_on(&w);
    }
    write_state(ctx, &w);
    w
}
