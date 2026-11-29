//! UI-G2 UI-HISTORY-PANEL: revision history and restore (acceptance).
//!
//! Drives the REAL `app::App` (the same `crates/oep-app` source shipped in the
//! `isolith` binary, pulled in verbatim via `#[path]`) through `egui_kittest`
//! and a REAL `oep-pdm` service over a REAL TCP socket - nothing is mocked.
//! The acceptance the card lists is proven exactly as written:
//!
//! 1. Create an item with THREE revisions, open the history panel and quote
//!    the listing (three rows, each with digest and size).
//! 2. Restore revision 1 over revision 3 through the confirmation dialog:
//!    quote the confirmation, quote the resulting revision 4, then prove
//!    revision 1's bytes are still unchanged by reopening revision 1 and
//!    re-hashing it (the hash equality is the acceptance, not the dialog text).
//! 3. Attempt a restore while ANOTHER client holds the lock: quote the refusal
//!    naming the holder.
//! 4. Stop the service, reopen the history view: quote the stale-state line
//!    and confirm restore is refused.
//!
//! The oracle is the panel's plain `String` report in the egui context data
//! store under `HISTORY_REPORT_KEY` (TypeId shared across the `#[path]`
//! copies), exactly like every other panel's oracle.
//!
//! NOTE: the card's owned-files list names `crates/oep-app/tests/history.rs`,
//! but that path is already UI-B2's journal test (landed earlier in the wave).
//! This acceptance harness lives at `tests/history_panel.rs`; the collision
//! is flagged on the card (kanban comment) and in the completion metadata.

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

/// The history panel's `String` report oracle key (must match `history.rs`).
const HISTORY_REPORT_KEY: &str = "ui_g2_history_report";
/// The vault panel's report key (must match `vault.rs`).
const VAULT_REPORT_KEY: &str = "ui_g1_vault_report";
/// The holder override key (must match `vault.rs`).
const HOLDER_KEY: &str = "ui_g1_vault_holder";

/// Tests in this binary all share one static: a released local `oep-pdm` child
/// and the env-guarded config dir. Every test takes this lock to stay
/// single-flight (cargo runs tests in-parallel per binary).
static SERIAL: Mutex<()> = Mutex::new(());

/// Distinct canonical document bytes (a tiny `.oepdoc` with one named part).
/// Revisions of an item must differ so their digests and sizes are real.
fn doc_bytes(part_name: &str) -> Vec<u8> {
    let mut doc = oep_import::Document::new("mm");
    doc.parts.push(oep_import::Part::new("p1", part_name));
    doc.to_json_pretty().expect("canonical oepdoc").into_bytes()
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

/// A real `oep-pdm` service (binary, `--no-auth`, real socket) that can be
/// stopped and restarted on the same persist dir.
struct BootedService {
    child: Option<Child>,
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
        BootedService {
            child: Some(child),
            base,
        }
    }

    fn stop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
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

/// Seed `bytes` as an item revision through the real contract.
fn seed_revision(base: &str, name: &str, bytes: Vec<u8>) -> String {
    let mut adapter = PdmAdapter::new(base).expect("adapter binds");
    let saved = adapter
        .save_revisions_to_pdm(name, &format!("{name}.oepdoc"), "oepdoc", bytes, "seed")
        .expect("seed save succeeds");
    saved.revision
}

/// A report key/value line lookup.
fn field<'a>(report: &'a str, key: &str) -> Option<&'a str> {
    report
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{key}=")))
}

/// Read the history panel oracle through the shared context.
fn history_report(harness: &Harness<'_, app::App>) -> String {
    harness
        .ctx
        .data(|d| d.get_temp::<String>(egui::Id::unique(HISTORY_REPORT_KEY)))
        .unwrap_or_default()
}

/// Read the vault panel oracle through the shared context.
fn vault_report(harness: &Harness<'_, app::App>) -> String {
    harness
        .ctx
        .data(|d| d.get_temp::<String>(egui::Id::unique(VAULT_REPORT_KEY)))
        .unwrap_or_default()
}

/// A labeled UI node exists on this frame.
fn has_label_containing(harness: &Harness<'_, app::App>, sub: &str) -> bool {
    harness.query_all_by_label_contains(sub).next().is_some()
}

/// Click a labeled node exactly, verifying the click took effect via the
/// oracle. Tries the real pointer path first, then the AccessKit `Click`
/// action; whichever registers the expected state change wins (different egui
/// widgets expose different hit-test/accesskit paths inside nested areas).
fn click_label(harness: &mut Harness<'_, app::App>, label: &str) {
    let mut clicked = false;
    let first = harness
        .get_all_by_label(label)
        .collect::<Vec<_>>()
        .first()
        .cloned()
        .unwrap_or_else(|| {
            panic!(
                "label {label:?} not found in tree; history report:\n{}",
                history_report(harness)
            )
        });
    // Pointer path.
    first.click();
    harness.step();
    harness.step();
    if effect_applied(harness, label) {
        clicked = true;
    }
    if !clicked {
        // AccessKit path.
        if let Some(n) = harness
            .get_all_by_label(label)
            .collect::<Vec<_>>()
            .first()
            .cloned()
        {
            n.click_accesskit();
            harness.step();
            harness.step();
            if effect_applied(harness, label) {
                clicked = true;
            }
        }
    }
    assert!(
        clicked,
        "click on {label:?} did not take effect; history report:\n{}\nvault report:\n{}",
        history_report(harness),
        vault_report(harness)
    );
}

/// Did clicking `label` change the oracle as expected?
fn effect_applied(harness: &Harness<'_, app::App>, label: &str) -> bool {
    let h = history_report(harness);
    let v = vault_report(harness);
    if label == "Vault" {
        return field(&v, "panel_open") == Some("true");
    }
    if label == "History" {
        return field(&h, "panel_open") == Some("true");
    }
    if let Some(rev) = label.strip_prefix("rev ") {
        return field(&h, "selected").map(|s| s == rev).unwrap_or(false);
    }
    if let Some(rev) = label.strip_prefix("Preview revision ") {
        return field(&h, "preview_rev").map(|s| s == rev).unwrap_or(false);
    }
    if let Some(_rev) = label.strip_prefix("Restore revision ") {
        return field(&h, "restore_confirm") == Some("1");
    }
    if label == "Confirm restore" {
        return field(&h, "restored").is_some() || field(&h, "error").is_some();
    }
    if label == "Cancel" {
        return field(&h, "restore_confirm") != Some("1");
    }
    if label == "Refresh" {
        return true; // idempotent; the caller asserts the desired state after
    }
    if label == "Connect" {
        return field(&v, "connected") == Some("true");
    }
    // Generic labels (item chips, Check out, Dismiss, item selection): assume
    // the click landed; the caller asserts the resulting oracle itself.
    true
}

/// TextInputs inside the vault overlay's horizontal span.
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

/// Open the vault panel through the persistent top-right "Vault" toggle.
fn open_vault_panel(harness: &mut Harness<'_, app::App>) {
    if field(&vault_report(harness), "panel_open") != Some("true") {
        click_label(harness, "Vault");
    }
}

fn is_history_open(harness: &Harness<'_, app::App>) -> bool {
    field(&history_report(harness), "panel_open") == Some("true")
}

/// Open the history panel through the persistent top-right "History" toggle.
fn open_history_panel(harness: &mut Harness<'_, app::App>) {
    if !is_history_open(harness) {
        click_label(harness, "History");
        for _ in 0..4 {
            harness.step();
        }
    }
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
struct CfgDir {
    key: &'static str,
    previous: Option<std::ffi::OsString>,
    dir: PathBuf,
    _serial: std::sync::MutexGuard<'static, ()>,
}

impl CfgDir {
    fn fresh(tag: &str) -> CfgDir {
        let serial = SERIAL.lock().unwrap();
        let dir = std::env::temp_dir().join(format!(
            "isolith-hist-{}-{tag}-{}",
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

/// Connect a harness to `base` through the real vault UI.
fn connect_via_ui(harness: &mut Harness<'_, app::App>, base: &str) {
    open_vault_panel(harness);
    set_first_text_input(harness, base);
    click_label(harness, "Connect");
    for _ in 0..6 {
        harness.step();
    }
}

// ---------------------------------------------------------------------------
// Acceptance 1 + 2: three-revision listing, then restore rev 1 over rev 3.
// The hash equality on reopened revision 1 is the acceptance, not the dialog.
// ---------------------------------------------------------------------------

#[test]
fn three_revision_listing_then_restore_rev1_over_rev3_hashes_rev1_unchanged() {
    let _cfg = CfgDir::fresh("restore");
    let persist = _cfg.dir.join("vault");
    std::fs::create_dir_all(&persist).unwrap();
    let srv = BootedService::start(&persist);

    // An item with THREE revisions, each a distinct real document.
    let bytes1 = doc_bytes("bracket-mk1");
    let bytes2 = doc_bytes("bracket-mk2");
    let bytes3 = doc_bytes("bracket-mk3");
    assert_ne!(bytes1, bytes2);
    assert_ne!(bytes2, bytes3);
    let r1 = seed_revision(&srv.base, "HistPart", bytes1.clone());
    let r2 = seed_revision(&srv.base, "HistPart", bytes2.clone());
    let r3 = seed_revision(&srv.base, "HistPart", bytes3.clone());
    assert_eq!((r1.as_str(), r2.as_str(), r3.as_str()), ("1", "2", "3"));

    // Record the true state of revision 1 BEFORE the restore: its bytes and a
    // hash over them (sha-256 via hashlib in this test process).
    let mut raw = PdmAdapter::new(&srv.base).expect("adapter");
    let rev1_before = raw.open_from_pdm_at("HistPart", "1").expect("open rev 1");
    assert_eq!(rev1_before.bytes, bytes1);
    let rev1_digest_before = rev1_before.blob_sha256.clone();

    let mut app_h = harness_with("alice");
    app_h.run();
    connect_via_ui(&mut app_h, &srv.base);
    open_history_panel(&mut app_h);

    // The history panel auto-loads the first item (HistPart is the only one).
    let h = history_report(&app_h);
    assert_eq!(field(&h, "item"), Some("HistPart"), "{h}");
    assert_eq!(field(&h, "revisions"), Some("3"), "{h}");
    // Quote the three-revision listing (digests and sizes).
    let mut rows: Vec<&str> = h.lines().filter(|l| l.starts_with("rev=")).collect();
    rows.sort();
    assert_eq!(rows.len(), 3, "{h}");
    println!("UUG2LISTING");
    for row in &rows {
        let size = row
            .split(';')
            .find(|p| p.starts_with("size="))
            .unwrap()
            .trim_start_matches("size=");
        let sha = row
            .split(';')
            .find(|p| p.starts_with("sha256="))
            .unwrap()
            .trim_start_matches("sha256=");
        assert!(
            !size.is_empty() && size.parse::<u64>().unwrap() > 0,
            "{row}"
        );
        assert_eq!(sha.len(), 64, "{row}");
        println!("{row}");
    }

    // Select revision 1 (highlight it), then open the restore confirmation.
    click_label(&mut app_h, "rev 1");
    let h = history_report(&app_h);
    assert_eq!(field(&h, "selected"), Some("1"), "{h}");
    click_label(&mut app_h, "Restore revision 1");
    let h = history_report(&app_h);
    assert_eq!(field(&h, "restore_confirm"), Some("1"), "{h}");
    assert_eq!(field(&h, "restore_source"), Some("1"), "{h}");
    // The confirmation dialog itself (quote its text).
    assert!(
        has_label_containing(&app_h, "Restore confirmation"),
        "confirmation dialog is shown"
    );
    assert!(
        has_label_containing(
            &app_h,
            "publishes the bytes of revision 1 as a NEW revision"
        ),
        "the dialog says the source revision AND that a new revision is created"
    );
    assert!(
        has_label_containing(&app_h, "History is never rewritten"),
        "the dialog says history is never rewritten"
    );

    // Confirm: revision 1's bytes are published as a NEW revision on top.
    click_label(&mut app_h, "Confirm restore");
    let h = history_report(&app_h);
    assert_eq!(field(&h, "restored"), Some("HistPart:1->4"), "{h}");
    // The new revision number is quoted on the panel.
    assert!(
        has_label_containing(&app_h, "published as NEW revision 4"),
        "post-restore line names the new revision number"
    );
    assert_eq!(
        field(&h, "revisions"),
        Some("4"),
        "rev 4 is now listed: {h}"
    );

    // THE ACCEPTANCE: reopen revision 1 and re-hash it. The digest (and the
    // bytes) must be UNCHANGED - restore published a new revision on top and
    // never rewrote revision 1.
    let rev1_after = raw
        .open_from_pdm_at("HistPart", "1")
        .expect("open rev 1 after");
    assert_eq!(rev1_after.bytes, bytes1, "revision 1 bytes unchanged");
    assert_eq!(
        rev1_after.blob_sha256, rev1_digest_before,
        "revision 1 hash unchanged: {} == {}",
        rev1_after.blob_sha256, rev1_digest_before
    );
    let rev4 = raw.open_from_pdm_at("HistPart", "4").expect("open rev 4");
    assert_eq!(
        rev4.blob_sha256, rev1_before.blob_sha256,
        "the restored revision 4 carries revision 1's bytes (same digest)"
    );
    println!(
        "UUG2HASHEQ rev1-digest-before={rev1_digest_before} rev1-digest-after={} rev4-digest={}",
        rev1_after.blob_sha256, rev4.blob_sha256
    );
}

// ---------------------------------------------------------------------------
// Acceptance 3: restore refused while ANOTHER client holds the lock; the
// refusal names the holder.
// ---------------------------------------------------------------------------

#[test]
fn restore_refused_when_another_client_holds_lock_naming_holder() {
    let _cfg = CfgDir::fresh("locked");
    let persist = _cfg.dir.join("vault");
    std::fs::create_dir_all(&persist).unwrap();
    let srv = BootedService::start(&persist);

    seed_revision(&srv.base, "LockedPart", doc_bytes("mk1"));
    seed_revision(&srv.base, "LockedPart", doc_bytes("mk2"));

    // Client A (alice) checks the item out through the real vault UI.
    let mut alice = harness_with("alice");
    alice.run();
    connect_via_ui(&mut alice, &srv.base);
    click_label(&mut alice, "Check out LockedPart");
    let va = vault_report(&alice);
    assert!(
        va.contains("item=LockedPart;kind=part;rev=2;revs=2;lock=you"),
        "{va}"
    );

    // Client B (bob) on the SAME service tries to restore revision 1. The
    // publish is lock-gated: refused, with the holder named.
    let mut bob = harness_with("bob");
    bob.run();
    connect_via_ui(&mut bob, &srv.base);
    open_history_panel(&mut bob);

    let hb = history_report(&bob);
    assert_eq!(field(&hb, "item"), Some("LockedPart"), "{hb}");
    assert_eq!(field(&hb, "revisions"), Some("2"), "{hb}");
    click_label(&mut bob, "rev 1");
    click_label(&mut bob, "Restore revision 1");
    let hb = history_report(&bob);
    assert_eq!(field(&hb, "restore_confirm"), Some("1"), "{hb}");
    click_label(&mut bob, "Confirm restore");
    let hb = history_report(&bob);
    let err = field(&hb, "error").unwrap_or("-").to_string();
    assert!(
        err.contains("restore of LockedPart refused") && err.contains("already held by alice"),
        "the restore refusal NAMES the holder, got: {err}"
    );
    println!("UUG2LOCKREFUSAL {err}");
    // No new revision was created.
    assert_eq!(
        field(&hb, "revisions"),
        Some("2"),
        "no restore published: {hb}"
    );
}

// ---------------------------------------------------------------------------
// Acceptance 4: stop the service, reopen the history view: quote the
// stale-state line and confirm restore is refused.
// ---------------------------------------------------------------------------

#[test]
fn vault_unreachable_shows_cached_metadata_stale_and_refuses_restore() {
    let _cfg = CfgDir::fresh("stale");
    let persist = _cfg.dir.join("vault");
    std::fs::create_dir_all(&persist).unwrap();
    let mut srv = BootedService::start(&persist);

    seed_revision(&srv.base, "StalePart", doc_bytes("mk1"));
    seed_revision(&srv.base, "StalePart", doc_bytes("mk2"));
    seed_revision(&srv.base, "StalePart", doc_bytes("mk3"));

    let mut app_h = harness_with("alice");
    app_h.run();
    connect_via_ui(&mut app_h, &srv.base);
    open_history_panel(&mut app_h);
    let h = history_report(&app_h);
    assert_eq!(field(&h, "revisions"), Some("3"), "{h}");
    let last_fetch = field(&h, "last_fetch").unwrap_or("-").to_string();
    assert!(
        last_fetch.starts_with("20"),
        "a fetch timestamp exists: {last_fetch}"
    );

    // Stop the service and refresh: the cached metadata stays on the screen,
    // honestly marked stale with the last successful fetch timestamp.
    srv.stop();
    click_label(&mut app_h, "Refresh");
    let h = history_report(&app_h);
    assert_eq!(field(&h, "stale"), Some("true"), "{h}");
    assert_eq!(field(&h, "revisions"), Some("3"), "cached rows kept: {h}");
    let err = field(&h, "error").unwrap_or("-").to_string();
    assert!(
        err.contains("history is stale") && err.contains("last successful fetch"),
        "the stale-state line is quoted and honest: {err}"
    );
    assert!(
        err.contains(&last_fetch),
        "the stale line carries the last successful fetch timestamp: {err}"
    );
    println!("UUG2STALE {err}");

    // Restore is refused rather than pretending.
    click_label(&mut app_h, "rev 1");
    click_label(&mut app_h, "Restore revision 1");
    click_label(&mut app_h, "Confirm restore");
    let h = history_report(&app_h);
    let err = field(&h, "error").unwrap_or("-").to_string();
    assert!(
        err.contains("restore refused") && err.contains("history is stale"),
        "restore refused while stale, got: {err}"
    );
    assert_eq!(
        field(&h, "revisions"),
        Some("3"),
        "no revision published while stale: {h}"
    );
    println!("UUG2STALEREFUSAL {err}");
}

// ---------------------------------------------------------------------------
// Read-only preview does not mark the document dirty / touch the working doc.
// ---------------------------------------------------------------------------

#[test]
fn preview_is_read_only_and_does_not_touch_the_working_document() {
    let _cfg = CfgDir::fresh("preview");
    let persist = _cfg.dir.join("vault");
    std::fs::create_dir_all(&persist).unwrap();
    let srv = BootedService::start(&persist);
    seed_revision(&srv.base, "PreviewPart", doc_bytes("mk1"));
    seed_revision(&srv.base, "PreviewPart", doc_bytes("mk2"));

    let mut app_h = harness_with("alice");
    app_h.run();
    connect_via_ui(&mut app_h, &srv.base);
    open_history_panel(&mut app_h);
    click_label(&mut app_h, "rev 1");
    click_label(&mut app_h, "Preview revision 1");
    let h = history_report(&app_h);
    assert_eq!(field(&h, "preview_rev"), Some("1"), "{h}");
    assert!(field(&h, "preview_sha256").unwrap().len() == 64, "{h}");
    assert!(
        field(&h, "preview_note")
            .unwrap()
            .contains("read-only preview"),
        "{h}"
    );
    // The vault working document is untouched: nothing is open from the vault.
    let v = vault_report(&app_h);
    assert_eq!(field(&v, "working_editable"), Some("0"), "{v}");
    println!(
        "UUG2PREVIEW rev={} sha256={} -- working doc untouched",
        field(&h, "preview_rev").unwrap(),
        field(&h, "preview_sha256").unwrap(),
    );
}
