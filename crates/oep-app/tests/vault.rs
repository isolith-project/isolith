//! UI-G1 UI-VAULT: browse, open, check out, check in, and the connection model.
//!
//! Drives the REAL `app::App` (the same `crates/oep-app` source shipped in the
//! `isolith` binary, pulled in verbatim via `#[path]`) through `egui_kittest`
//! and a REAL `oep-pdm` service over a REAL TCP socket - nothing is mocked.
//! The acceptance the card lists is proven exactly as written:
//!
//! 1. Browse the catalogue, open an item, check it out, then attempt a second
//!    check out from a SECOND CLIENT (a second harness with a different
//!    holder) and quote the refusal with the holder's name in it.
//! 2. Check the item in, quote the assigned revision number, reopen and
//!    confirm the bytes match what was written.
//! 3. Local vault path: create a vault from the UI, restart the app, confirm
//!    the same vault reopens with its items (the listing is quoted).
//! 4. Offline: stop the service with a document checked out, confirm the
//!    document stays editable and saving reports the disconnected state
//!    without losing the edit; restart and confirm check in works.
//! 5. Shared-folder refusal: enter an SMB-style path, quote the refusal and
//!    confirm no vault is created.
//!
//! The oracle is the panel's plain `String` report in the egui context data
//! store under `VAULT_REPORT_KEY` (a `String` TypeId is shared across the
//! `#[path]` copies), exactly like the other panels' oracles.

#[path = "../src/app.rs"]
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

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

use eframe::egui;

use oep_pdm::adapter::PdmAdapter;

/// The vault panel's `String` report oracle key (must match `vault.rs`).
const REPORT_KEY: &str = "ui_g1_vault_report";
/// The holder override key (must match `vault.rs`).
const HOLDER_KEY: &str = "ui_g1_vault_holder";

/// Tests in this binary all share one static: a released local `oep-pdm` child
/// that a harness `Drop` tears down is process-global, so every test takes this
/// lock to stay single-flight (cargo runs tests in-parallel per binary).
static SERIAL: Mutex<()> = Mutex::new(());

/// Path of the committed demo STEP (a real part with geometry the importer
/// parses into a `Document` with at least one part).
fn demo_step_bytes() -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("demos/editor-sketch-extrude/edpart.step");
    std::fs::read(&path).expect("committed demo STEP present")
}

/// A free loopback port (the same trick the panel uses).
fn free_port() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral");
    let port = l.local_addr().unwrap().port();
    drop(l);
    port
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

/// A rebooted real `oep-pdm` service (binary, `--no-auth`, real socket). The
/// persist dir is reused across a restart, so items survive a stop/start.
struct BootedService {
    child: Child,
    base: String,
}

impl BootedService {
    fn start(persist_dir: &Path) -> BootedService {
        let port = free_port();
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
        BootedService { child, base }
    }

    fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for BootedService {
    fn drop(&mut self) {
        self.stop();
    }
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

/// Seed an item with `bytes` as its first revision through the real contract.
fn seed_item(base: &str, name: &str, bytes: Vec<u8>, format: &str) -> String {
    let mut adapter = PdmAdapter::new(base).expect("adapter binds");
    let saved = adapter
        .save_revisions_to_pdm(name, &format!("{name}.{format}"), format, bytes, "seed")
        .expect("seed save succeeds");
    saved.revision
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

/// A labeled UI node exists on this frame.
fn has_label_containing(harness: &Harness<'_, app::App>, sub: &str) -> bool {
    harness.query_all_by_label_contains(sub).next().is_some()
}

/// Click a labeled node (row or button) exactly. Tries the real pointer path
/// first; falls back to the AccessKit `Click` action (which triggers the widget
/// regardless of its hit-test geometry) for Areas like the top-right toggle.
fn click_label(harness: &mut Harness<'_, app::App>, label: &str) {
    let node = harness
        .get_all_by_label(label)
        .collect::<Vec<_>>()
        .first()
        .cloned()
        .unwrap_or_else(|| {
            panic!(
                "label {label:?} not found in tree; report:\n{}",
                vault_report(harness)
            )
        });
    node.click();
    harness.step();
    harness.step();
    // If the panel still did not take the action, nudge via the AccessKit
    // click action (no-op when the pointer click already worked).
    if label == "Vault" && !is_panel_open(harness) {
        let node = harness
            .get_all_by_label(label)
            .collect::<Vec<_>>()
            .first()
            .cloned();
        if let Some(n) = node {
            n.click_accesskit();
            harness.step();
            harness.step();
        }
    }
}

/// TextInputs rendered inside the vault overlay's horizontal span (centered
/// panel; the right-column property/sheet editors live right of it).
fn vault_text_inputs<'t>(harness: &'t Harness<'_, app::App>) -> Vec<egui_kittest::Node<'t>> {
    harness
        .query_all_by_role(egui::accesskit::Role::TextInput)
        .filter(|n| {
            let cx = n.rect().center().x;
            cx > 240.0 && cx < 1040.0 && n.rect().min.y < 1400.0
        })
        .collect()
}

/// Set the text of the top-most vault `TextInput` (the address field) through
/// AccessKit.
fn set_first_text_input(harness: &mut Harness<'_, app::App>, text: &str) {
    let inputs = vault_text_inputs(harness);
    assert!(
        !inputs.is_empty(),
        "a vault TextInput exists (address field)"
    );
    let input = inputs
        .into_iter()
        .min_by_key(|n| n.rect().min.y as i32)
        .unwrap();
    input.set_text_value_accesskit(text);
    harness.step();
    harness.step();
}

/// Set the text of the bottom-most vault `TextInput` (the part-name editor in
/// the working-document section, rendered below the address row) through
/// AccessKit.
fn set_edit_text_input(harness: &mut Harness<'_, app::App>, text: &str) {
    let inputs = vault_text_inputs(harness);
    assert!(
        inputs.len() >= 2,
        "a working-document editor TextInput exists"
    );
    let input = inputs
        .into_iter()
        .max_by_key(|n| n.rect().min.y as i32)
        .unwrap();
    input.set_text_value_accesskit(text);
    harness.step();
    harness.step();
}

/// Open the vault panel through the persistent top-right "Vault" toggle button
/// (the discoverable affordance; the keyboard binding is covered by the real
/// binary through the screenshot injector).
fn open_panel(harness: &mut Harness<'_, app::App>) {
    if !is_panel_open(harness) {
        click_label(harness, "Vault");
    }
}

/// Whether the panel oracle reports it open.
fn is_panel_open(harness: &Harness<'_, app::App>) -> bool {
    field(&vault_report(harness), "panel_open") == Some("true")
}

/// Build a harness with a holder override (the config dir is applied via the
/// env guard already held by the caller).
fn harness_with(holder: &str) -> Harness<'static, app::App> {
    let holder = holder.to_string();
    // UI-H0A: one wgpu context per test process (see common/mod.rs).
    common::ctx();
    Harness::builder()
        .with_size([1280.0, 1500.0])
        .with_context_setup(move |ctx| {
            ctx.data_mut(|d| {
                d.insert_temp::<String>(egui::Id::unique(HOLDER_KEY), holder.clone());
            });
        })
        .build_eframe(|_cc| app::App::new(false))
}

/// A scratch config dir (env-guarded ISOLITH_CONFIG_DIR).
///
/// Also holds the module `AUTOSAVE_ENV_LOCK` and `VAULT_ENV_LOCK`: the
/// `#[path]`-included autosave module tests mutate `ISOLITH_CONFIG_DIR` and
/// the vault `port_tests` mutate `ISOLITH_OEP_PDM_LOCAL_PORT` in this process.
/// A sibling test restoring/removing either var while a local-vault app under
/// test resolves its persist dir or port would make it spawn into the REAL
/// `~/.config/isolith/vault` or a wrong port on the fixed default 8788, which
/// a later local-vault test then ADOPTS (foreign items break "fresh vault is
/// empty"). Holding all three locks keeps every env-mutating sibling module
/// test excluded for the whole test.
struct CfgDir {
    key: &'static str,
    previous: Option<std::ffi::OsString>,
    dir: PathBuf,
    _serial: std::sync::MutexGuard<'static, ()>,
    _autosave: std::sync::MutexGuard<'static, ()>,
    _vault: std::sync::MutexGuard<'static, ()>,
}

impl CfgDir {
    fn fresh(tag: &str) -> CfgDir {
        let serial = SERIAL.lock().unwrap();
        let autosave = app::autosave::AUTOSAVE_ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let vault = app::panels::vault::VAULT_ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!(
            "isolith-vault-{}-{tag}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("test")
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch config dir");
        let previous = std::env::var_os("ISOLITH_CONFIG_DIR");
        std::env::set_var("ISOLITH_CONFIG_DIR", &dir);
        CfgDir {
            key: "ISOLITH_CONFIG_DIR",
            previous,
            dir,
            _serial: serial,
            _autosave: autosave,
            _vault: vault,
        }
    }
}

impl Drop for CfgDir {
    fn drop(&mut self) {
        match &self.previous {
            Some(v) => std::env::set_var(self.key, v),
            None => std::env::remove_var(self.key),
        }
    }
}

/// Connect a harness to `base` through the real UI: open the panel, set the
/// address field, click Connect, and wait for the catalogue to load.
fn connect_via_ui(harness: &mut Harness<'_, app::App>, base: &str) {
    open_panel(harness);
    set_first_text_input(harness, base);
    click_label(harness, "Connect");
    // A few settle frames so the catalogue fills.
    for _ in 0..6 {
        harness.step();
    }
}

// ---------------------------------------------------------------------------
// Acceptance 1 + 2: browse / open / check out / second-client refusal /
// check in / reopen, all over a real socket.
// ---------------------------------------------------------------------------

#[test]
fn browse_open_checkout_second_client_refusal_checkin_reopen() {
    let _cfg = CfgDir::fresh("accept");
    let persist = _cfg.dir.join("vault");
    std::fs::create_dir_all(&persist).unwrap();
    let srv = BootedService::start(&persist);

    // Seed two distinct items through the real contract (a real part each).
    let step = demo_step_bytes();
    let rev1 = seed_item(&srv.base, "OpenAdapterPart", step.clone(), "step");
    let rev2 = seed_item(&srv.base, "SecondPart", step.clone(), "step");
    assert_eq!(rev1, "1");
    assert_eq!(rev2, "1");

    // Client A (alice): browse, open, check out.
    let mut alice = harness_with("alice");
    alice.run();
    connect_via_ui(&mut alice, &srv.base);

    let r = vault_report(&alice);
    assert_eq!(field(&r, "connected"), Some("true"), "{r}");
    assert_eq!(field(&r, "holder"), Some("alice"), "{r}");
    assert_eq!(field(&r, "items"), Some("2"), "{r}");
    assert!(
        r.contains("item=OpenAdapterPart;kind=part;rev=1;revs=1;lock=free"),
        "{r}"
    );
    assert!(
        r.contains("item=SecondPart;kind=part;rev=1;revs=1;lock=free"),
        "{r}"
    );

    // Open the item: the working document loads with provenance.
    click_label(&mut alice, "Open OpenAdapterPart");
    let r = vault_report(&alice);
    assert_eq!(field(&r, "working_item"), Some("OpenAdapterPart"), "{r}");
    assert_eq!(field(&r, "working_rev"), Some("1"), "{r}");
    assert_eq!(field(&r, "working_source"), Some(&srv.base as &str), "{r}");
    assert!(
        field(&r, "working_hash").unwrap().parse::<u64>().unwrap() != 0,
        "{r}"
    );
    assert_eq!(field(&r, "working_editable"), Some("1"), "{r}");
    assert!(
        field(&r, "error").is_none() || field(&r, "error").unwrap() == "-",
        "{r}"
    );

    // Check out: the lock is acquired and visible on the row + status bar.
    click_label(&mut alice, "Check out OpenAdapterPart");
    let r = vault_report(&alice);
    assert!(
        r.contains("item=OpenAdapterPart;kind=part;rev=1;revs=1;lock=you"),
        "{r}"
    );
    assert!(
        has_label_containing(&alice, "OpenAdapterPart locked by alice"),
        "status readout"
    );

    // Client B (bob): a SECOND client on the SAME service attempts a second
    // check out of the same item. It is refused; the refusal names the holder.
    let mut bob = harness_with("bob");
    bob.run();
    connect_via_ui(&mut bob, &srv.base);
    let rb = vault_report(&bob);
    assert_eq!(field(&rb, "items"), Some("2"), "{rb}");
    click_label(&mut bob, "Check out OpenAdapterPart");
    let rb = vault_report(&bob);
    let err = field(&rb, "error").unwrap_or("-").to_string();
    assert!(
        err.contains("already held by alice"),
        "the second check out is refused and NAMES the holder, got: {err}"
    );
    assert!(
        rb.contains("item=OpenAdapterPart;kind=part;rev=1;revs=1;lock=held-by-alice"),
        "{rb}"
    );

    // Back on A: edit the working document (a real canonical mutation), so the
    // bytes checked in differ from the seeded STEP.
    let hash_before = field(&vault_report(&alice), "working_hash")
        .unwrap()
        .to_string();
    set_edit_text_input(&mut alice, "bracket-mk3");
    click_label(&mut alice, "Apply edit");
    let r = vault_report(&alice);
    let hash_edited = field(&r, "working_hash").unwrap().to_string();
    assert_ne!(
        hash_before, hash_edited,
        "the edit changed the document bytes"
    );
    assert!(
        field(&r, "error").is_none() || field(&r, "error").unwrap() == "-",
        "{r}"
    );

    // Check in: the next revision is assigned by the server and reported.
    click_label(&mut alice, "Check in");
    let r = vault_report(&alice);
    let checked_in = field(&r, "checked_in").unwrap_or("-").to_string();
    assert!(checked_in.starts_with("OpenAdapterPart@"), "{r}");
    let assigned_rev = checked_in.rsplit('@').next().unwrap_or("").to_string();
    assert_eq!(assigned_rev, "2", "the assigned revision is quoted: {r}");

    // The lock is released on check in: the item is no longer held by us.
    let r = vault_report(&alice);
    assert!(
        r.contains("item=OpenAdapterPart;kind=part;rev=2;revs=2;lock=free"),
        "{r}"
    );

    // Reopen: the latest revision's bytes match exactly what was written (the
    // canonical serialization of the edited document).
    let hash_after_checkin = field(&r, "working_hash").unwrap_or("").to_string();
    click_label(&mut alice, "Open OpenAdapterPart");
    let r = vault_report(&alice);
    assert_eq!(field(&r, "working_rev"), Some("2"), "{r}");
    assert_eq!(
        field(&r, "working_hash"),
        Some(hash_after_checkin.as_str()),
        "reopened bytes match what was checked in"
    );

    // Independent raw-bytes check through a second client: `open_latest_file`
    // returns exactly the canonical .oepdoc bytes Alice wrote.
    let mut raw = PdmAdapter::new(&srv.base).expect("adapter");
    let opened = raw.open_from_pdm("OpenAdapterPart").expect("open latest");
    assert_eq!(opened.rev, "2");
    let canonical: Vec<u8> = {
        // Serialize the edited document independently from the panel: the panel
        // state is alice's ctx; derive the canonical bytes from a fresh parse.
        let text = String::from_utf8(opened.bytes.clone()).expect("oepdoc utf8");
        let doc = oep_import::Document::from_json_pretty(&text).expect("parse oepdoc");
        assert_eq!(
            doc.parts.first().map(|p| p.name.as_str()),
            Some("bracket-mk3")
        );
        doc.to_json_pretty().expect("canonical").into_bytes()
    };
    // Re-serialization of the fetched bytes is canonical and equals the vault
    // bytes (byte-exact round trip through the service).
    let retext = String::from_utf8(opened.bytes.clone()).unwrap();
    let reparsed = oep_import::Document::from_json_pretty(&retext).unwrap();
    assert_eq!(
        reparsed.to_json_pretty().unwrap().as_bytes(),
        opened.bytes.as_slice(),
        "the stored bytes are the canonical document bytes"
    );
    let _ = canonical;
}

// ---------------------------------------------------------------------------
// Acceptance 4: offline keeps the edit, restart then check in works.
// ---------------------------------------------------------------------------

#[test]
fn offline_keeps_edit_then_restart_and_checkin_works() {
    let _cfg = CfgDir::fresh("offline");
    let persist = _cfg.dir.join("vault");
    std::fs::create_dir_all(&persist).unwrap();
    let mut srv = BootedService::start(&persist);

    let step = demo_step_bytes();
    seed_item(&srv.base, "OfflinePart", step.clone(), "step");

    let mut app_h = harness_with("alice");
    app_h.run();
    connect_via_ui(&mut app_h, &srv.base);
    let r = vault_report(&app_h);
    assert_eq!(field(&r, "items"), Some("1"), "{r}");

    // Open + check out the document.
    click_label(&mut app_h, "Open OfflinePart");
    click_label(&mut app_h, "Check out OfflinePart");
    let r = vault_report(&app_h);
    assert!(
        r.contains("item=OfflinePart;kind=part;rev=1;revs=1;lock=you"),
        "{r}"
    );

    // Edit while connected (a real document mutation).
    set_edit_text_input(&mut app_h, "offline-edited");
    click_label(&mut app_h, "Apply edit");
    let r = vault_report(&app_h);
    let hash_edited = field(&r, "working_hash").unwrap().to_string();

    // STOP the service: the vault becomes unreachable. The document stays
    // editable and a check-in attempt reports the disconnected state WITHOUT
    // losing the edit.
    srv.stop();
    // A refresh now honestly reports disconnected.
    click_label(&mut app_h, "Refresh");
    for _ in 0..3 {
        app_h.step();
    }
    click_label(&mut app_h, "Check in");
    let r = vault_report(&app_h);
    let err = field(&r, "error").unwrap_or("-").to_string();
    assert!(
        err.contains("disconnected") && err.contains("kept"),
        "saving reports the disconnected state and names the edit is kept: {err}"
    );
    assert_eq!(
        field(&r, "working_hash"),
        Some(hash_edited.as_str()),
        "the edit is NOT lost while the vault is unreachable"
    );
    assert_eq!(field(&r, "working_editable"), Some("1"), "still editable");

    // RESTART the service on the SAME persist dir.
    let srv2 = BootedService::start(&persist);
    // The catalogue survived the restart.
    let mut adapter = PdmAdapter::new(&srv2.base).unwrap();
    assert_eq!(adapter.catalogue(None).unwrap().len(), 1);

    // Reconnect the app to the new address (the working document is untouched).
    set_first_text_input(&mut app_h, &srv2.base);
    click_label(&mut app_h, "Connect");
    for _ in 0..6 {
        app_h.step();
    }
    let r = vault_report(&app_h);
    assert_eq!(field(&r, "connected"), Some("true"), "{r}");
    assert_eq!(
        field(&r, "working_hash"),
        Some(hash_edited.as_str()),
        "reconnecting keeps the local edit"
    );

    // Check in works now and the assigned revision is quoted.
    click_label(&mut app_h, "Check in");
    let r = vault_report(&app_h);
    let checked_in = field(&r, "checked_in").unwrap_or("-").to_string();
    assert!(checked_in.starts_with("OfflinePart@"), "{r}");
    let assigned = checked_in.rsplit('@').next().unwrap_or("");
    assert_eq!(assigned, "2", "{r}");
    let err_after = field(&r, "error").unwrap_or("-");
    assert!(err_after == "-" || err_after.is_empty(), "{r}");

    // The checked-in bytes round-trip.
    let mut raw = PdmAdapter::new(&srv2.base).unwrap();
    let opened = raw.open_from_pdm("OfflinePart").unwrap();
    assert_eq!(opened.rev, "2");
    assert!(
        String::from_utf8_lossy(&opened.bytes).contains("offline-edited"),
        "the restarted check in published the edited document"
    );
}

// ---------------------------------------------------------------------------
// Acceptance 3: local vault from the UI, restart, same vault reopens.
// ---------------------------------------------------------------------------

#[test]
fn local_vault_created_from_ui_reopens_after_restart_with_items() {
    let _cfg = CfgDir::fresh("local");
    let cfg_dir = _cfg.dir.clone();

    // Session 1: create the local vault from the UI.
    {
        let mut app_h = harness_with("alice");
        app_h.run();
        let r = vault_report(&app_h);
        assert_eq!(field(&r, "target"), Some("none"), "first run: no vault yet");
        assert_eq!(field(&r, "items"), Some("0"), "{r}");

        open_panel(&mut app_h);
        click_label(&mut app_h, "Create a local vault");
        for _ in 0..8 {
            app_h.step();
        }
        let r = vault_report(&app_h);
        assert_eq!(field(&r, "target"), Some("local"), "{r}");
        assert_eq!(field(&r, "connected"), Some("true"), "{r}");
        let address = field(&r, "address").unwrap_or("").to_string();
        assert!(
            address.starts_with("http://127.0.0.1:"),
            "loopback only: {address}"
        );
        assert_eq!(field(&r, "items"), Some("0"), "fresh vault is empty");

        // Publish two items into the local vault through the real contract.
        let step = demo_step_bytes();
        let mut adapter = PdmAdapter::new(&address).unwrap();
        adapter
            .save_revisions_to_pdm("LocalA", "LocalA.oepdoc", "oepdoc", step.clone(), "seed a")
            .unwrap();
        adapter
            .save_revisions_to_pdm("LocalB", "LocalB.oepdoc", "oepdoc", step.clone(), "seed b")
            .unwrap();
        // Refresh from the UI so the listing shows them.
        click_label(&mut app_h, "Refresh");
        for _ in 0..4 {
            app_h.step();
        }
        let r = vault_report(&app_h);
        assert_eq!(field(&r, "items"), Some("2"), "{r}");
        assert!(
            r.contains("item=LocalA;kind=part;rev=1;revs=1;lock=free"),
            "{r}"
        );
        assert!(
            r.contains("item=LocalB;kind=part;rev=1;revs=1;lock=free"),
            "{r}"
        );
        // The vault.conf is persisted for the restart.
        let conf = cfg_dir.join("vault.conf");
        assert!(conf.exists(), "vault.conf persisted");
        let text = std::fs::read_to_string(&conf).unwrap();
        assert!(text.contains("mode=local"), "{text}");
    }
    // (harness dropped here -> the local service is stopped via App::drop)

    // Session 2: restart the app. The same vault must reopen with its items.
    {
        let mut app_h = harness_with("alice");
        app_h.run();
        for _ in 0..8 {
            app_h.step();
        }
        let r = vault_report(&app_h);
        assert_eq!(
            field(&r, "target"),
            Some("local"),
            "reopens as a local vault: {r}"
        );
        assert_eq!(field(&r, "connected"), Some("true"), "{r}");
        let address = field(&r, "address").unwrap_or("").to_string();
        assert!(
            address.starts_with("http://127.0.0.1:"),
            "loopback only: {address}"
        );
        // The items survived the restart (quoted listing).
        assert_eq!(field(&r, "items"), Some("2"), "{r}");
        assert!(
            r.contains("item=LocalA;kind=part;rev=1;revs=1;lock=free"),
            "{r}"
        );
        assert!(
            r.contains("item=LocalB;kind=part;rev=1;revs=1;lock=free"),
            "{r}"
        );
    }
}

// ---------------------------------------------------------------------------
// Acceptance 5: an SMB-style path is refused; no vault is created.
// ---------------------------------------------------------------------------

#[test]
fn shared_folder_path_is_refused_and_no_vault_is_created() {
    let _cfg = CfgDir::fresh("smb");
    let cfg_dir = _cfg.dir.clone();

    let mut app_h = harness_with("alice");
    app_h.run();
    open_panel(&mut app_h);

    // Enter an SMB/UNC path into the address field and try to connect.
    let smb_path = r"\\nas\design\shared\vault";
    set_first_text_input(&mut app_h, smb_path);
    click_label(&mut app_h, "Connect");
    let r = vault_report(&app_h);
    let err = field(&r, "error").unwrap_or("-").to_string();
    assert!(
        err.contains("A shared folder (SMB or NFS) is not a multi-user vault"),
        "the refusal is the plain shared-folder explanation: {err}"
    );
    assert!(
        err.contains("folder cannot arbitrate a lock"),
        "the refusal explains the lock problem: {err}"
    );
    assert!(
        err.contains("Run oep-pdm on the file server and point everyone at its address"),
        "the refusal NAMES the fix: {err}"
    );

    // No vault was created: still first-run None, no vault.conf, no child.
    assert_eq!(field(&r, "target"), Some("none"), "{r}");
    assert_eq!(field(&r, "connected"), Some("false"), "{r}");
    assert!(
        !cfg_dir.join("vault.conf").exists(),
        "no vault setting persisted"
    );
    assert!(
        !cfg_dir.join("vault").exists(),
        "no local vault directory created"
    );
}

// ---------------------------------------------------------------------------
// Sanity: a plain directory path in the address field is a single-user local
// vault (the card's "a directory path is accepted only as a single-user local
// vault"), and the status readout appears on a configured vault.
// ---------------------------------------------------------------------------

#[test]
fn plain_directory_path_connects_as_single_user_local_vault() {
    let _cfg = CfgDir::fresh("localpath");
    let cfg_dir = _cfg.dir.clone();
    let local_path = cfg_dir.join("myvault");

    let mut app_h = harness_with("alice");
    app_h.run();
    open_panel(&mut app_h);
    set_first_text_input(&mut app_h, &local_path.display().to_string());
    click_label(&mut app_h, "Connect");
    for _ in 0..8 {
        app_h.step();
    }
    let r = vault_report(&app_h);
    assert_eq!(field(&r, "target"), Some("local"), "{r}");
    assert_eq!(field(&r, "connected"), Some("true"), "{r}");
    let address = field(&r, "address").unwrap_or("").to_string();
    assert!(
        address.starts_with("http://127.0.0.1:"),
        "loopback only: {address}"
    );
    assert!(
        has_label_containing(&app_h, "local vault"),
        "status readout names the local vault"
    );
}
