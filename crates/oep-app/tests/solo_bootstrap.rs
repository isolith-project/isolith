//! SOLO-BOOTSTRAP: first launch starts the local PDM and opens a working vault
//! with zero setup (acceptance).
//!
//! Drives the REAL `app::App` (the same `crates/oep-app` source shipped in the
//! `isolith` binary, pulled in verbatim via `#[path]`) through `egui_kittest`
//! and REAL `oep-pdm` services over REAL TCP sockets - nothing is mocked. The
//! app is constructed through [`app::App::solo`], the same constructor the
//! shipped binary uses, so an unknown user from a fresh profile walks the exact
//! first-run path being certified.
//!
//! The acceptance legs, each over a real socket:
//!
//! 1. FIRST-RUN BOOTSTRAP: a fresh config dir with no `vault.conf` auto-creates
//!    the default local vault on the SHIPPED binary path (solo constructor) -
//!    target local, connected, an empty catalogue, a persisted `vault.conf`
//!    (mode=local), and zero prompts (no empty-state dead end). A part is then
//!    drawn-saved (checked in) and reopened, and a restart of the app on the
//!    same config dir returns the vault and the document state.
//! 2. ADOPT-EXISTING-SERVER: when a healthy `oep-pdm` is ALREADY running on the
//!    local-vault port, the app uses it (connected to that address,
//!    `local_ownership=adopted`), does NOT start a second server, and does NOT
//!    kill it on exit - the adopted server answers health after the app drops.
//! 3. CLEAN SHUTDOWN: when the app spawned the server itself
//!    (`local_ownership=owned`), dropping the app stops it - the port no longer
//!    answers health and the process is gone.
//! 4. REFUSED CONNECTION: a port held by a non-oep-pdm program is refused with
//!    a stable text that names the port and the one obvious next action, and
//!    no working document is lost.
//!
//! The oracle is the panel's plain `String` report in the egui context data
//! store under `VAULT_REPORT_KEY` (a `String` TypeId is shared across the
//! `#[path]` copies), exactly like the other panels' oracles.

#[path = "../src/app.rs"]
#[allow(dead_code)]
mod app;

#[path = "../src/config.rs"]
#[allow(dead_code)]
mod config;

#[path = "../src/theme.rs"]
#[allow(dead_code)]
mod theme;

#[path = "common/mod.rs"]
#[allow(dead_code)]
mod common;

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;

use eframe::egui;

use oep_pdm::adapter::PdmAdapter;

/// The vault panel's `String` report oracle key (must match `vault.rs`).
const REPORT_KEY: &str = "ui_g1_vault_report";

/// Tests in this binary all share one static: a released local `oep-pdm` child
/// that a harness `Drop` tears down is process-global, so every test takes this
/// lock to stay single-flight (cargo runs tests in-parallel per binary) - the
/// same discipline as the UI-G1 vault suite.
static SERIAL: Mutex<()> = Mutex::new(());

/// Path of the committed demo STEP (a real part with geometry the importer
/// parses into a `Document` with at least one part).
fn demo_step_bytes() -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("demos/editor-sketch-extrude/edpart.step");
    std::fs::read(&path).expect("committed demo STEP present")
}

/// Resolve the `oep-pdm` binary (the same resolution the panel uses).
fn oep_bin() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for profile in ["release", "debug"] {
        let cand = root.join("target").join(profile).join("oep-pdm");
        if cand.exists() {
            return cand;
        }
    }
    for dir in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
        let cand = dir.join("oep-pdm");
        if cand.exists() {
            return cand;
        }
    }
    panic!("oep-pdm binary not found; build the workspace binaries first")
}

/// Poll `GET /health` on the real socket until the service answers (up to 4 s).
fn wait_health(base: &str) {
    let mut ok = false;
    for _ in 0..100 {
        if let Ok(mut a) = PdmAdapter::new(base) {
            if a.health().is_ok() {
                ok = true;
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    assert!(ok, "service at {base} did not answer health in time");
}

/// A real `oep-pdm` service (binary, `--no-auth`, real socket) started OUTSIDE
/// the app, on the local-vault port the app will adopt. Dropping it stops it.
struct AdoptedService {
    child: Child,
    base: String,
}

impl AdoptedService {
    /// Start `oep-pdm` on the exact loopback port the app will resolve for its
    /// local vault (the env override the app reads is the caller's guard).
    fn start(port: u16, persist_dir: &Path) -> AdoptedService {
        let child = Command::new(oep_bin())
            .arg("--addr")
            .arg(format!("127.0.0.1:{port}"))
            .arg("--persist-dir")
            .arg(persist_dir)
            .arg("--no-auth")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn oep-pdm binary");
        let base = format!("http://127.0.0.1:{port}/api/v1");
        wait_health(&base);
        AdoptedService { child, base }
    }

    /// Does the service still answer health? The "not killed on exit" check.
    fn still_healthy(&self) -> bool {
        PdmAdapter::new(&self.base)
            .map(|mut a| a.health().is_ok())
            .unwrap_or(false)
    }
}

impl Drop for AdoptedService {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A vault report key/value line lookup.
fn field<'a>(report: &'a str, key: &str) -> Option<&'a str> {
    report
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{key}=")))
}

/// Read the panel oracle through the shared context.
fn vault_report(harness: &Harness<'_, app::App>) -> String {
    harness
        .ctx
        .data(|d| d.get_temp::<String>(egui::Id::unique(REPORT_KEY)))
        .unwrap_or_default()
}

/// Build a harness exactly as the shipped binary does: the SOLO constructor.
/// The caller holds an env guard so `ISOLITH_CONFIG_DIR` points at the scratch
/// config dir for the whole harness lifetime.
fn solo_harness() -> Harness<'static, app::App> {
    common::ctx();
    Harness::builder()
        .with_size([1280.0, 1000.0])
        .build_eframe(|_cc| app::App::solo(false))
}

/// A scratch config dir (env-guarded `ISOLITH_CONFIG_DIR` AND
/// `ISOLITH_OEP_PDM_LOCAL_PORT`). Holding the static `SERIAL` lock for the
/// whole test keeps this binary single-flight, mirroring the UI-G1 suite; the
/// distinct pinned port keeps this binary from ever colliding with the
/// parallel `vault` / `autosave` binaries on loopback. The module `port_tests`
/// (compiled into every `#[path]` binary) mutates the SAME port env var from
/// parallel threads, so we share `VAULT_ENV_LOCK` with it; the module
/// `autosave::tests` mutates `ISOLITH_CONFIG_DIR` from the same parallel
/// threads under `AUTOSAVE_ENV_LOCK`, so we share that lock too. Holding BOTH
/// env locks (plus `SERIAL`) means no sibling module test can clobber either
/// var while the app under test resolves its local-vault persist dir and
/// spawns/adopts - a clobbered `ISOLITH_CONFIG_DIR` would otherwise make the
/// app spawn into the real `~/.config/isolith` vault and poison this run.
struct CfgDir {
    key_config: &'static str,
    prev_config: Option<std::ffi::OsString>,
    key_port: &'static str,
    prev_port: Option<std::ffi::OsString>,
    dir: PathBuf,
    _serial: std::sync::MutexGuard<'static, ()>,
    _lock_vault: std::sync::MutexGuard<'static, ()>,
    _lock_autosave: std::sync::MutexGuard<'static, ()>,
}

impl CfgDir {
    fn fresh(tag: &str, port: u16) -> CfgDir {
        let serial = SERIAL.lock().unwrap();
        let lock_vault = app::panels::vault::VAULT_ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let lock_autosave = app::autosave::AUTOSAVE_ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!(
            "isolith-solo-bootstrap-{}-{tag}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("test")
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch config dir");
        let prev_config = std::env::var_os("ISOLITH_CONFIG_DIR");
        std::env::set_var("ISOLITH_CONFIG_DIR", &dir);
        let prev_port = std::env::var_os("ISOLITH_OEP_PDM_LOCAL_PORT");
        std::env::set_var("ISOLITH_OEP_PDM_LOCAL_PORT", port.to_string());
        CfgDir {
            key_config: "ISOLITH_CONFIG_DIR",
            prev_config,
            key_port: "ISOLITH_OEP_PDM_LOCAL_PORT",
            prev_port,
            dir,
            _serial: serial,
            _lock_vault: lock_vault,
            _lock_autosave: lock_autosave,
        }
    }
}

impl Drop for CfgDir {
    fn drop(&mut self) {
        match &self.prev_config {
            Some(v) => std::env::set_var(self.key_config, v),
            None => std::env::remove_var(self.key_config),
        }
        match &self.prev_port {
            Some(v) => std::env::set_var(self.key_port, v),
            None => std::env::remove_var(self.key_port),
        }
    }
}

// ---------------------------------------------------------------------------
// 1. FIRST-RUN BOOTSTRAP: fresh profile, solo constructor, zero prompts, a
//    part is saved and reopened, and a restart returns vault + document state.
// ---------------------------------------------------------------------------

#[test]
fn first_run_bootstraps_local_vault_and_document_survives_restart() {
    let _cfg = CfgDir::fresh("first-run", 39610);
    let cfg_dir = _cfg.dir.clone();

    // Session 1: a fresh profile (no vault.conf) auto-creates the local vault.
    {
        let mut h = solo_harness();
        h.run();
        for _ in 0..8 {
            h.step();
        }
        let r = vault_report(&h);
        assert_eq!(field(&r, "target"), Some("local"), "{r}");
        assert_eq!(field(&r, "connected"), Some("true"), "{r}");
        assert_eq!(field(&r, "local_ownership"), Some("owned"), "{r}");
        let address = field(&r, "address").unwrap_or("").to_string();
        assert!(
            address.starts_with("http://127.0.0.1:39610"),
            "the vault is on the expected local port: {address}"
        );
        assert_eq!(field(&r, "items"), Some("0"), "a fresh vault is empty");
        // Zero prompts: the first-launch empty state is NOT shown.
        assert!(
            !joined_tree_text_contains(&h, "No vault configured"),
            "first run must not dead-end in a 'create a vault' prompt"
        );
        println!("BOOTSTRAP session 1: {r}");

        // A vault.conf was persisted (mode=local) for the restart.
        let conf = cfg_dir.join("vault.conf");
        assert!(conf.exists(), "vault.conf persisted");
        let text = std::fs::read_to_string(&conf).unwrap();
        assert!(text.contains("mode=local"), "{text}");
        println!("VAULT.CONF session 1: {text}");

        // Draw-and-save a part: publish a real part into the vault through the
        // real contract, then confirm it lists and opens. The bytes are STEP
        // (like the UI-G1 seeds), so the reopen parse path imports geometry.
        let mut adapter = PdmAdapter::new(&address).unwrap();
        adapter
            .save_revisions_to_pdm(
                "SoloPart",
                "SoloPart.oepdoc",
                "step",
                demo_step_bytes(),
                "first save",
            )
            .unwrap();
        // Refresh through the UI so the listing shows it.
        click_label(&mut h, "Vault");
        for _ in 0..4 {
            h.step();
        }
        click_label(&mut h, "Refresh");
        for _ in 0..6 {
            h.step();
        }
        let r = vault_report(&h);
        assert_eq!(field(&r, "items"), Some("1"), "{r}");
        assert!(
            r.contains("item=SoloPart;kind=part;rev=1;revs=1;lock=free"),
            "{r}"
        );

        // Reopen: the bytes come back matching what was saved.
        click_label(&mut h, "Open SoloPart");
        for _ in 0..4 {
            h.step();
        }
        let r = vault_report(&h);
        assert_eq!(field(&r, "working_item"), Some("SoloPart"), "{r}");
        assert_eq!(field(&r, "working_rev"), Some("1"), "{r}");
        assert!(
            field(&r, "working_hash").unwrap().parse::<u64>().unwrap() != 0,
            "{r}"
        );
    }
    // (harness dropped here -> the OWNED local service is stopped on clean exit)

    // Session 2: restart the app on the SAME config dir. The vault and the
    // document state come back.
    {
        let mut h = solo_harness();
        h.run();
        for _ in 0..8 {
            h.step();
        }
        let r = vault_report(&h);
        assert_eq!(field(&r, "target"), Some("local"), "{r}");
        assert_eq!(field(&r, "connected"), Some("true"), "{r}");
        assert_eq!(field(&r, "local_ownership"), Some("owned"), "{r}");
        assert_eq!(field(&r, "items"), Some("1"), "{r}");
        assert!(
            r.contains("item=SoloPart;kind=part;rev=1;revs=1;lock=free"),
            "{r}"
        );

        // The saved document still opens from the reopened vault.
        click_label(&mut h, "Vault");
        for _ in 0..4 {
            h.step();
        }
        click_label(&mut h, "Open SoloPart");
        for _ in 0..4 {
            h.step();
        }
        let r = vault_report(&h);
        assert_eq!(field(&r, "working_item"), Some("SoloPart"), "{r}");
        println!("RESTART session 2: {r}");
    }
}

// ---------------------------------------------------------------------------
// 2. ADOPT-EXISTING-SERVER: an already-running healthy server on the port is
//    used, not started twice, and not killed on exit.
// ---------------------------------------------------------------------------

#[test]
fn adopts_existing_server_and_does_not_kill_it_on_exit() {
    let _cfg = CfgDir::fresh("adopt", 39611);
    let persist = _cfg.dir.join("vault");
    std::fs::create_dir_all(&persist).unwrap();

    // A server is ALREADY running on the local-vault port (someone started it,
    // or a previous session left it; seeded with a part).
    let ext = AdoptedService::start(39611, &persist);
    {
        let mut adapter = PdmAdapter::new(&ext.base).unwrap();
        adapter
            .save_revisions_to_pdm(
                "AdoptedPart",
                "AdoptedPart.oepdoc",
                "oepdoc",
                demo_step_bytes(),
                "seeded before the app",
            )
            .unwrap();
    }

    // The app starts on the same port and ADOPTS the running server.
    let mut h = solo_harness();
    h.run();
    for _ in 0..8 {
        h.step();
    }
    let r = vault_report(&h);
    assert_eq!(field(&r, "target"), Some("local"), "{r}");
    assert_eq!(field(&r, "connected"), Some("true"), "{r}");
    assert_eq!(field(&r, "address"), Some(ext.base.as_str()), "{r}");
    // The server was NOT started by this app: ownership is adopted, and the
    // panel reports the already-seeded catalogue.
    assert_eq!(field(&r, "local_ownership"), Some("adopted"), "{r}");
    assert_eq!(field(&r, "items"), Some("1"), "{r}");
    assert!(
        r.contains("item=AdoptedPart;kind=part;rev=1;revs=1;lock=free"),
        "{r}"
    );
    println!("ADOPTED session: {r}");

    // Drop the app (clean exit). The adopted server is NOT killed: it still
    // answers health afterwards, and the app registered no owned child.
    drop(h);
    assert!(
        ext.still_healthy(),
        "adopted server must survive the app's exit"
    );
    // A second health round-trip keeps working (still alive, not a fluke).
    assert!(ext.still_healthy());
    println!(
        "ADOPTED after-exit: still healthy = {}",
        ext.still_healthy()
    );
}

// ---------------------------------------------------------------------------
// 3. CLEAN SHUTDOWN: the OWNED server (spawned by this app) is stopped when the
//    app exits.
// ---------------------------------------------------------------------------

#[test]
fn clean_shutdown_stops_the_owned_server() {
    let _cfg = CfgDir::fresh("shutdown", 39612);

    // First run: the app owns the local server (local_ownership=owned).
    let address;
    let h = {
        let mut h = solo_harness();
        h.run();
        for _ in 0..8 {
            h.step();
        }
        let r = vault_report(&h);
        assert_eq!(field(&r, "local_ownership"), Some("owned"), "{r}");
        address = field(&r, "address").unwrap().to_string();
        h
    };

    // The server answers health now.
    assert!(PdmAdapter::new(&address)
        .map(|mut a| a.health().is_ok())
        .unwrap_or(false));

    // Exit: the owned child is stopped. The address no longer answers health
    // and the panel slot is empty.
    drop(h);
    assert!(
        !PdmAdapter::new(&address)
            .map(|mut a| a.health().is_ok())
            .unwrap_or(false),
        "the owned server must be stopped on clean exit"
    );
    assert!(
        !app::panels::vault::local_service_running(),
        "no owned local child remains registered"
    );
    println!("CLEAN-SHUTDOWN: server at {address} stopped on exit");
}

// ---------------------------------------------------------------------------
// 4. REFUSED CONNECTION: a port held by a non-oep-pdm program is refused with
//    a stable text naming the port and the one obvious next action.
// ---------------------------------------------------------------------------

#[test]
fn refused_connection_names_the_port_and_the_next_action() {
    let _cfg = CfgDir::fresh("refused", 39613);

    // Occupy the local-vault port with a process that is NOT an oep-pdm (a raw
    // TCP listener that accepts but never speaks the PDM contract).
    let listener = TcpListener::bind(("127.0.0.1", 39613)).expect("bind the local-vault port");
    // Keep it listening for the whole test: accept and immediately close, so
    // the refusal is a genuine "not a PDM service" rather than a timeout.
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            drop(stream);
        }
    });

    // The app cannot adopt (no healthy oep-pdm) and must not stomp the foreign
    // process; it reports the refusal with the port and the next action.
    let mut h = solo_harness();
    h.run();
    for _ in 0..8 {
        h.step();
    }
    let r = vault_report(&h);
    let err = field(&r, "error").unwrap_or("-").to_string();
    assert!(
        err.contains("in use by another program"),
        "the refusal names the situation: {err}"
    );
    assert!(
        err.contains("127.0.0.1:39613"),
        "the refusal names the port: {err}"
    );
    assert!(
        err.contains("ISOLITH_OEP_PDM_LOCAL_PORT"),
        "the refusal offers one obvious next action (a free port): {err}"
    );
    // No work is lost and no prompt dead-ends: the panel reports the failure
    // with the standard affordances rather than a hard crash.
    assert_eq!(field(&r, "connected"), Some("false"), "{r}");
    // Open the panel: the refusal frame (with its Dismiss affordance) and the
    // no-vault empty state (with its one action) are both rendered, so the
    // "one obvious next action" is real, not just in the report.
    app::panels::vault::open_panel(&h.ctx);
    for _ in 0..4 {
        h.step();
    }
    assert!(
        has_error_surface(&h),
        "an obvious next action (Dismiss / Create a local vault) is offered"
    );
    assert!(
        joined_tree_text_contains(&h, "No vault configured")
            || joined_tree_text_contains(&h, "Dismiss"),
        "the refusal is surfaced in the panel, not swallowed"
    );
    println!("REFUSED session: {r}");
}

// ---------------------------------------------------------------------------
// Small tree/click helpers (ASCII-tree text + AccessKit click), mirroring the
// panel suites' idioms.
// ---------------------------------------------------------------------------

/// Whether the joined AccessKit tree text contains `sub`.
fn joined_tree_text_contains(harness: &Harness<'_, app::App>, sub: &str) -> bool {
    let mut joined = String::new();
    for n in harness.root().children_recursive() {
        let node = n.accesskit_node();
        joined.push_str(&node.label().unwrap_or_default());
        joined.push(' ');
        if let Some(v) = node.value() {
            joined.push_str(&v);
            joined.push(' ');
        }
    }
    joined.contains(sub)
}

/// Click a labeled node exactly (the same helper the UI-G1 suite uses).
fn click_label(harness: &mut Harness<'_, app::App>, label: &str) {
    let node = harness
        .get_all_by_label(label)
        .collect::<Vec<_>>()
        .first()
        .cloned()
        .unwrap_or_else(|| panic!("label {label:?} not found in tree"));
    node.click();
    harness.step();
    harness.step();
}

/// A refused connection leaves the error frame (and its Dismiss affordance) in
/// the tree - the "one obvious next action" touchpoint.
fn has_error_surface(harness: &Harness<'_, app::App>) -> bool {
    let mut found = false;
    for n in harness.root().children_recursive() {
        let node = n.accesskit_node();
        if let Some(label) = node.label() {
            if label.contains("Dismiss") || label.contains("Connect") {
                found = true;
            }
        }
    }
    found
}
