//! UI-G3 UI-AUTOSAVE: bounded autosave, crash recovery, dirty-close guard
//! (acceptance).
//!
//! Drives the REAL `app::App` (the same `crates/oep-app` source shipped in the
//! `isolith` binary, pulled in verbatim via `#[path]`) through `egui_kittest`
//! and a REAL `oep-pdm` service over a REAL TCP socket - nothing is mocked.
//! The autosave layer is the real `app::autosave` module wired into the app.
//!
//! The card's crash test is the point, proven at two levels:
//! 1. Here (kittest, the deterministic byte-level proof): open + edit +
//!    autosave, drop the harness WITHOUT a clean exit (the write-exact model
//!    of `kill -9`: no `on_exit`, marker + recovery file remain), relaunch on
//!    the same config dir, quote the recovery offer, restore, and hash the
//!    recovered content against the autosave content - equal.
//! 2. The real binary `kill -9` in the proof scripts (a literal SIGKILL).
//!
//! The seam the orchestrator granted (vault.rs reader + restorer) is proven
//! here directly too: read the working document's canonical JSON, restore
//! different canonical JSON as unsaved changes, check in, and confirm the
//! published revision's bytes equal the restored bytes byte-for-byte.
//!
//! Oracles: the autosave layer's `String` report under `AUTOSAVE_REPORT_KEY`
//! and the vault panel's under `VAULT_REPORT_KEY`, both read back through the
//! shared context.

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

/// The autosave layer's `String` report oracle key (must match `autosave.rs`).
const AUTOSAVE_REPORT_KEY: &str = "ui_g3_autosave_report";
/// The vault panel's `String` report oracle key (must match `vault.rs`).
const VAULT_REPORT_KEY: &str = "ui_g1_vault_report";
/// The doc panel's `String` report oracle key (must match `doc.rs`); the doc
/// panel is the viewport's current-document surface, so its report is the
/// sanctioned "what the viewport sees" observable for UI-H0B.
const DOC_REPORT_KEY: &str = "ui_a7_doc_report";
/// The holder override key (must match `vault.rs`).
const HOLDER_KEY: &str = "ui_g1_vault_holder";

/// Tests in this binary all share one static: a released local `oep-pdm` child
/// and the env-guarded config dir. Every test takes this lock to stay
/// single-flight (cargo runs tests in-parallel per binary).
static SERIAL: Mutex<()> = Mutex::new(());

/// Distinct canonical document bytes (a tiny `.oepdoc` with one named part).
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

/// Seed `bytes` as an item's first revision through the real contract.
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

/// Read a JSON string field out of a recovery envelope (independent of the
/// autosave module's own parser; used for file-level evidence).
fn json_string_field(text: &str, key: &str) -> String {
    let marker = format!("\"{key}\":\"");
    let start = text
        .find(&marker)
        .unwrap_or_else(|| panic!("no {key} in {text}"));
    let rest = &text[start + marker.len()..];
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        if c == '"' {
            break;
        }
        if c == '\\' {
            if let Some(n) = chars.next() {
                let decoded = match n {
                    '"' => '"',
                    '\\' => '\\',
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    other => other,
                };
                out.push(decoded);
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Read the autosave layer oracle through the shared context.
fn a_report(harness: &Harness<'_, app::App>) -> String {
    harness
        .ctx
        .data(|d| d.get_temp::<String>(egui::Id::unique(AUTOSAVE_REPORT_KEY)))
        .unwrap_or_default()
}

/// Read the vault panel oracle through the shared context.
fn v_report(harness: &Harness<'_, app::App>) -> String {
    harness
        .ctx
        .data(|d| d.get_temp::<String>(egui::Id::unique(VAULT_REPORT_KEY)))
        .unwrap_or_default()
}

/// Read the doc panel oracle through the shared context (the viewport's
/// current-document surface: file name, dirty, hash, body/feature counts).
fn d_report(harness: &Harness<'_, app::App>) -> String {
    harness
        .ctx
        .data(|d| d.get_temp::<String>(egui::Id::unique(DOC_REPORT_KEY)))
        .unwrap_or_default()
}

/// UI-H0B viewport assertion: the doc panel (the viewport's current document)
/// holds `name` with a dirty star, and its content hash equals the vault's
/// `working_hash` (both FNV over the same canonical bytes), proving the
/// viewport and the vault agree on the recovered document. Returns the quoted
/// doc report for the proof.
fn assert_viewport_holds(harness: &Harness<'_, app::App>, name: &str) -> String {
    let d = d_report(harness);
    let dirty_star = format!("{name} *");
    assert_eq!(
        field(&d, "file"),
        Some(dirty_star.as_str()),
        "doc panel (viewport) names the recovered document with a dirty star: {d}"
    );
    assert_eq!(field(&d, "dirty"), Some("true"), "{d}");
    let v = v_report(harness);
    let working_hash = field(&v, "working_hash").unwrap_or("missing_working_hash");
    assert_eq!(
        field(&d, "hash"),
        Some(working_hash),
        "viewport content hash equals the vault working hash (screen == vault):\nd={d}\nv={v}"
    );
    println!("UUG3VIEWPORT {d}");
    d
}

/// A labeled UI node exists on this frame.
fn has_label_containing(harness: &Harness<'_, app::App>, sub: &str) -> bool {
    harness.query_all_by_label_contains(sub).next().is_some()
}

/// Did clicking `label` produce the expected oracle effect?
fn effect_applied(harness: &Harness<'_, app::App>, label: &str) -> bool {
    let a = a_report(harness);
    let v = v_report(harness);
    match label {
        "Restore" => {
            field(&a, "offer") == Some("0")
                && field(&a, "event").is_some_and(|e| e.starts_with("recovered"))
        }
        "Discard" => {
            // Recovery offer Discard or close-guard Discard (never both at once).
            if field(&a, "offer") == Some("1") {
                field(&a, "offer") == Some("0") && field(&a, "event") == Some("discarded_recovery")
            } else {
                field(&a, "close_guard") == Some("0")
                    && field(&a, "event") == Some("close_discarded")
            }
        }
        "Save" => {
            field(&a, "close_guard") == Some("0") && field(&a, "event") == Some("close_saved")
        }
        "Cancel" => {
            field(&a, "close_guard") == Some("0") && field(&a, "event") == Some("close_cancelled")
        }
        "Vault" => field(&v, "panel_open") == Some("true"),
        "Connect" => field(&v, "connected") == Some("true"),
        "Open CheckinSeam" | "Open OfflinePart" | "Open GuardPart" | "Open CleanPart"
        | "Open CrashPart" => field(&v, "working_editable") == Some("1"),
        "Apply edit" => {
            // An edit changes the working document's fingerprint when it hits.
            field(&v, "working_editable") == Some("1")
        }
        "Check in" => field(&v, "checked_in").is_some(),
        _ => true,
    }
}

/// Click a labeled node exactly, verifying the expected oracle effect. Tries
/// the real pointer path first, then the AccessKit `Click` action (no-op when
/// the pointer click already worked).
fn click_label(harness: &mut Harness<'_, app::App>, label: &str) {
    let first = harness
        .get_all_by_label(label)
        .collect::<Vec<_>>()
        .first()
        .cloned()
        .unwrap_or_else(|| {
            panic!(
                "label {label:?} not found in tree; autosave report:\n{}\nvault report:\n{}",
                a_report(harness),
                v_report(harness)
            )
        });
    first.click();
    harness.step();
    harness.step();
    if !effect_applied(harness, label) {
        if let Some(n) = harness
            .get_all_by_label(label)
            .collect::<Vec<_>>()
            .first()
            .cloned()
        {
            n.click_accesskit();
            harness.step();
            harness.step();
        }
    }
    assert!(
        effect_applied(harness, label),
        "click on {label:?} did not take effect; autosave report:\n{}\nvault report:\n{}",
        a_report(harness),
        v_report(harness)
    );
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

/// Set the text of the top-most vault `TextInput` (the address field).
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

/// Set the text of the bottom-most vault `TextInput` (the part-name editor).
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

/// Open the vault panel through the persistent top-right "Vault" toggle.
fn open_vault_panel(harness: &mut Harness<'_, app::App>) {
    if field(&v_report(harness), "panel_open") != Some("true") {
        click_label(harness, "Vault");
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
        // POISON-TOLERANT: a prior test that panicked while holding the guard
        // must not cascade a PoisonError into the next test; the scratch dir
        // is fresh either way.
        let serial = SERIAL.lock().unwrap_or_else(|p| p.into_inner());
        let dir = std::env::temp_dir().join(format!(
            "isolith-autosave-{}-{tag}-{}",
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
// Acceptance 1: THE CRASH TEST. Edit, autosave (quote path/size/sha256), drop
// the harness WITHOUT a clean exit (the exact model of `kill -9` for a
// process whose `on_exit` never runs), relaunch, quote the recovery offer,
// restore, and prove the recovered content hash equals the autosave hash.
// ---------------------------------------------------------------------------

#[test]
fn crash_kill9_recover_restores_content_with_equal_hash() {
    let _cfg = CfgDir::fresh("crash");
    let persist = _cfg.dir.join("vault");
    std::fs::create_dir_all(&persist).unwrap();
    let srv = BootedService::start(&persist);
    seed_revision(&srv.base, "CrashPart", doc_bytes("bracket-mk1"));

    let sha1;
    let size1;
    {
        let mut h = harness_with("alice");
        h.run();
        connect_via_ui(&mut h, &srv.base);
        click_label(&mut h, "Open CrashPart");

        // UI-H0B: an open FROM THE VAULT also reaches the viewport (the same
        // hand-off a recovery restore uses): the doc panel names the opened
        // file (clean, no star, because it is the opened revision) and its
        // content hash equals the vault working hash for the same bytes.
        let d_open = d_report(&h);
        assert_eq!(
            field(&d_open, "file"),
            Some("CrashPart.oepdoc"),
            "doc panel (viewport) names the opened vault document: {d_open}"
        );
        assert_eq!(field(&d_open, "dirty"), Some("false"), "{d_open}");
        let v_open = v_report(&h);
        assert_eq!(
            field(&d_open, "hash"),
            field(&v_open, "working_hash"),
            "viewport content hash equals the vault hash on open: {d_open}\n{v_open}"
        );
        println!("UUG3H0BOPEN viewport holds opened doc:\n{d_open}\n{v_open}");

        set_edit_text_input(&mut h, "crash-edited-A");
        click_label(&mut h, "Apply edit");

        // Force an autosave (the deterministic test seam; the real cadence is
        // proven by the interval tests and the real-binary kill -9).
        app::autosave::autosave_now(&h.ctx);
        let a = a_report(&h);
        assert_eq!(field(&a, "autosave"), Some("1"), "{a}");
        assert_eq!(
            field(&a, "dirty"),
            Some("1"),
            "autosave keeps the doc dirty: {a}"
        );
        let path1 = field(&a, "autosave_path").unwrap_or("").to_string();
        size1 = field(&a, "autosave_size")
            .unwrap_or("")
            .parse::<u64>()
            .expect("size");
        sha1 = field(&a, "autosave_sha256").unwrap_or("").to_string();
        assert!(path1.ends_with("autosave/recovery.json"), "{path1}");
        assert_eq!(sha1.len(), 64);
        println!("UUG3AUTOSAVE path={path1} size={size1} sha256={sha1}");
        let meta = std::fs::metadata(&path1).expect("recovery file on disk");
        assert_eq!(meta.len(), size1, "the quoted size is the on-disk size");

        // Marker + recovery present, and the harness is dropped next block
        // without running `on_exit`: exactly the kill -9 process state.
        assert!(
            app::autosave::unclean_marker_path(&_cfg.dir).exists(),
            "the unclean marker is armed while a working doc is open"
        );
        assert!(app::autosave::recovery_path_for(&_cfg.dir).exists());
    }

    // Session B: relaunch on the same config dir. The previous exit was not
    // clean, so recovery is offered ONCE with the document name and timestamp.
    let mut h = harness_with("alice");
    h.run();
    let a = a_report(&h);
    assert_eq!(field(&a, "unclean_exit"), Some("1"), "{a}");
    assert_eq!(field(&a, "offer"), Some("1"), "{a}");
    assert_eq!(field(&a, "offer_document"), Some("CrashPart"), "{a}");
    let saved_at = field(&a, "offer_saved_at").unwrap_or("").to_string();
    assert!(
        saved_at.starts_with("20"),
        "an autosave timestamp: {saved_at}"
    );
    assert_eq!(field(&a, "offer_base_rev"), Some("1"), "{a}");
    assert_eq!(field(&a, "offer_sha256"), Some(sha1.as_str()), "{a}");
    assert!(
        has_label_containing(&h, "Recover unsaved work"),
        "offer dialog is shown"
    );
    assert!(
        has_label_containing(&h, "CrashPart"),
        "offer names the document"
    );
    assert!(
        has_label_containing(&h, &format!("autosave from {saved_at}")),
        "offer names the autosave timestamp"
    );
    println!("UUG3OFFER document=CrashPart saved_at={saved_at} base_rev=1 sha256={sha1}");

    // Restore: the recovered content enters the editor as UNSAVED changes.
    click_label(&mut h, "Restore");
    let a = a_report(&h);
    assert_eq!(field(&a, "offer"), Some("0"), "offer is shown once: {a}");
    assert_eq!(
        field(&a, "dirty"),
        Some("1"),
        "restored content is unsaved: {a}"
    );
    assert!(
        field(&a, "event").is_some_and(|e| e.starts_with("recovered")),
        "{a}"
    );
    let v = v_report(&h);
    assert_eq!(field(&v, "working_item"), Some("CrashPart"), "{v}");
    assert_eq!(
        field(&v, "working_rev"),
        Some("1"),
        "vault revision untouched: {v}"
    );

    // UI-H0B VIEWPORT-SYNC-RECOVERY: the recovered document now appears in
    // the VIEWPORT (the doc panel), not only in the vault working set. The doc
    // panel names the recovered file with a dirty star and its content hash
    // equals the vault working hash for the same bytes (screen == vault).
    let viewport = assert_viewport_holds(&h, "CrashPart.oepdoc");
    println!("UUG3H0BVIEWPORT after restore:\n{viewport}\n{v}");

    // A fresh autosave of the recovered content: its hash must equal the
    // autosave hash (the crash-recovery hash equality is the acceptance).
    app::autosave::autosave_now(&h.ctx);
    let a = a_report(&h);
    let sha2 = field(&a, "autosave_sha256").unwrap_or("").to_string();
    println!("UUG3HASHEQ autosave={sha1} recovered={sha2}");
    assert_eq!(
        sha2, sha1,
        "the recovered content hashes to the autosave content"
    );

    // File-level evidence: the live recovery file's doc_sha256 field equals
    // the quoted autosave hash.
    let rec = std::fs::read_to_string(app::autosave::recovery_path_for(&_cfg.dir)).unwrap();
    let sha_from_file = json_string_field(&rec, "doc_sha256");
    assert_eq!(
        sha_from_file, sha1,
        "file-level doc_sha256 equals the quoted hash"
    );

    // UI-H0B acceptance 3: the dirty-close guard treats the RECOVERED
    // document as dirty - closing the app after recovery still prompts and
    // still names the recovered document. Cancel keeps the app open.
    app::autosave::request_close(&h.ctx);
    h.step();
    h.step();
    let a = a_report(&h);
    assert_eq!(field(&a, "close_guard"), Some("1"), "{a}");
    assert_eq!(
        field(&a, "close_guard_document"),
        Some("CrashPart"),
        "the guard names the recovered document: {a}"
    );
    click_label(&mut h, "Cancel");
    let a = a_report(&h);
    assert_eq!(field(&a, "close_guard"), Some("0"), "{a}");
    assert_eq!(field(&a, "event"), Some("close_cancelled"), "{a}");
    println!("UUG3H0BGUARD recovered_doc_dirty=1 close_guard_document=CrashPart");

    // UI-H0B acceptance: check in the recovered content and quote the
    // published revision with the SAME sha256 as the recovered content, so
    // the screen and the vault agree (the viewport holds the recovered doc,
    // and the vault's next revision is those same bytes).
    let v_before = v_report(&h);
    assert_eq!(
        field(&v_before, "connected"),
        Some("true"),
        "session B is connected to the live service: {v_before}"
    );
    open_vault_panel(&mut h);
    click_label(&mut h, "Check in");
    for _ in 0..4 {
        h.step();
    }
    let v = v_report(&h);
    let checked_in = field(&v, "checked_in").unwrap_or("-").to_string();
    assert!(checked_in.starts_with("CrashPart@"), "{v}");
    let rev = checked_in.rsplit('@').next().unwrap_or("");
    assert_eq!(rev, "2", "{v}");
    let mut raw = PdmAdapter::new(&srv.base).unwrap();
    let opened = raw.open_from_pdm("CrashPart").unwrap();
    assert_eq!(opened.rev, "2");
    let published_sha = oep_shell::sha256::sha256_hex(&opened.bytes);
    assert_eq!(
        published_sha, sha1,
        "the published revision's sha256 equals the recovered content sha256"
    );
    println!(
        "UUG3H0BCHECKIN rev=2 published_sha256={published_sha} == recovered_sha256={sha1} (screen and vault agree)"
    );
}

// ---------------------------------------------------------------------------
// Acceptance 2: clean exit clears the marker and never offers recovery.
// ---------------------------------------------------------------------------

#[test]
fn clean_exit_clears_marker_and_recovery_and_never_offers() {
    let _cfg = CfgDir::fresh("cleanexit");
    let persist = _cfg.dir.join("vault");
    std::fs::create_dir_all(&persist).unwrap();
    let srv = BootedService::start(&persist);
    seed_revision(&srv.base, "CleanPart", doc_bytes("mk1"));

    {
        let mut h = harness_with("alice");
        h.run();
        connect_via_ui(&mut h, &srv.base);
        click_label(&mut h, "Open CleanPart");
        set_edit_text_input(&mut h, "clean-edited");
        click_label(&mut h, "Apply edit");
        app::autosave::autosave_now(&h.ctx);
        let a = a_report(&h);
        assert_eq!(field(&a, "autosave"), Some("1"), "{a}");
        assert!(app::autosave::unclean_marker_path(&_cfg.dir).exists());
        assert!(app::autosave::recovery_path_for(&_cfg.dir).exists());

        // A CLEAN exit: the real binary reaches on_exit (autosave::on_exit_hook
        // clears marker + recovery). kittest never runs on_exit, so this models
        // the exact same artifact cleanup.
        app::autosave::clean_exit_artifacts(&_cfg.dir);
        assert!(!app::autosave::unclean_marker_path(&_cfg.dir).exists());
        assert!(!app::autosave::recovery_path_for(&_cfg.dir).exists());
    }

    // Relaunch: marker absent, so no recovery offer.
    let mut h = harness_with("alice");
    h.run();
    let a = a_report(&h);
    assert_eq!(field(&a, "unclean_exit"), Some("0"), "{a}");
    assert_eq!(
        field(&a, "offer"),
        Some("0"),
        "no recovery offer after a clean exit: {a}"
    );
    println!("UUG3CLEAN marker_cleared=1 offer=0");
}

// ---------------------------------------------------------------------------
// Acceptance 3: the dirty-close guard names the document; Cancel keeps the
// app open with the work intact; Save keeps the work for next launch; Discard
// throws it away.
// ---------------------------------------------------------------------------

#[test]
fn dirty_close_guard_names_document_cancel_keeps_work() {
    let _cfg = CfgDir::fresh("guard");
    let persist = _cfg.dir.join("vault");
    std::fs::create_dir_all(&persist).unwrap();
    let srv = BootedService::start(&persist);
    seed_revision(&srv.base, "GuardPart", doc_bytes("mk1"));

    let mut h = harness_with("alice");
    h.run();
    connect_via_ui(&mut h, &srv.base);
    click_label(&mut h, "Open GuardPart");
    set_edit_text_input(&mut h, "guard-edited");
    click_label(&mut h, "Apply edit");
    let a = a_report(&h);
    assert_eq!(field(&a, "dirty"), Some("1"), "{a}");
    let hash_before = field(&v_report(&h), "working_hash")
        .unwrap_or("")
        .to_string();

    // A close request with unsaved work: the guard appears and names the doc.
    app::autosave::request_close(&h.ctx);
    h.step();
    h.step();
    let a = a_report(&h);
    assert_eq!(field(&a, "close_guard"), Some("1"), "{a}");
    assert_eq!(field(&a, "close_guard_document"), Some("GuardPart"), "{a}");
    assert!(has_label_containing(&h, "Unsaved work"), "{a}");
    assert!(
        has_label_containing(
            &h,
            "You have unsaved changes in the open document 'GuardPart'."
        ),
        "the guard NAMES the document: {a}"
    );
    assert!(has_label_containing(&h, "Save"), "Save affordance present");
    assert!(
        has_label_containing(&h, "Discard"),
        "Discard affordance present"
    );
    assert!(
        has_label_containing(&h, "Cancel"),
        "Cancel affordance present"
    );
    println!("UUG3GUARD document=GuardPart save=1 discard=1 cancel=1");

    // Cancel keeps the app open with the work intact.
    click_label(&mut h, "Cancel");
    let a = a_report(&h);
    assert_eq!(field(&a, "close_guard"), Some("0"), "{a}");
    assert_eq!(field(&a, "event"), Some("close_cancelled"), "{a}");
    assert_eq!(
        field(&v_report(&h), "working_hash"),
        Some(hash_before.as_str()),
        "the work is intact after Cancel"
    );
    assert_eq!(field(&a, "dirty"), Some("1"), "still unsaved after Cancel");

    // Save: writes the recovery file NOW and keeps marker + recovery so the
    // next launch offers the saved-but-unpublished work.
    app::autosave::request_close(&h.ctx);
    h.step();
    h.step();
    assert_eq!(field(&a_report(&h), "close_guard"), Some("1"));
    click_label(&mut h, "Save");
    let a = a_report(&h);
    assert_eq!(field(&a, "event"), Some("close_saved"), "{a}");
    assert!(
        app::autosave::recovery_path_for(&_cfg.dir).exists(),
        "Save wrote the recovery file"
    );
    assert!(
        app::autosave::unclean_marker_path(&_cfg.dir).exists(),
        "Save keeps the marker so the work is offered next launch"
    );
    assert_eq!(field(&a, "autosave"), Some("1"), "{a}");

    // Discard (on a fresh guard): removes the recovery file (the work is
    // thrown away). The marker is re-armed by the still-running app because a
    // working document stays open in the harness; in the real binary Discard
    // is immediately followed by Close, so the process exits with the marker
    // cleared (exit disposition Clean) and nothing to offer.
    app::autosave::request_close(&h.ctx);
    h.step();
    h.step();
    assert_eq!(field(&a_report(&h), "close_guard"), Some("1"));
    click_label(&mut h, "Discard");
    let a = a_report(&h);
    assert_eq!(field(&a, "event"), Some("close_discarded"), "{a}");
    assert!(
        !app::autosave::recovery_path_for(&_cfg.dir).exists(),
        "Discard removed the recovery file"
    );
    println!("UUG3GUARDSAVEDISCARD save_keeps_marker=1 discard_removed_recovery=1");
}

// ---------------------------------------------------------------------------
// Acceptance 4 + the seam proof: offline, autosave still fires and recovery
// works; after the service returns, check in publishes the recovered content
// as a new revision whose bytes equal the recovered bytes.
// ---------------------------------------------------------------------------

#[test]
fn offline_autosave_then_recovery_then_checkin_publishes_recovered_content() {
    let _cfg = CfgDir::fresh("offline");
    let persist = _cfg.dir.join("vault");
    std::fs::create_dir_all(&persist).unwrap();
    let mut srv = BootedService::start(&persist);
    seed_revision(&srv.base, "OfflinePart", doc_bytes("mk1"));

    let offline_sha;
    {
        let mut h = harness_with("alice");
        h.run();
        connect_via_ui(&mut h, &srv.base);
        click_label(&mut h, "Open OfflinePart");
        set_edit_text_input(&mut h, "offline-edited-1");
        click_label(&mut h, "Apply edit");
        app::autosave::autosave_now(&h.ctx);
        let a = a_report(&h);
        let first_sha = field(&a, "autosave_sha256").unwrap_or("").to_string();

        // The vault service goes AWAY. The document stays editable locally and
        // autosave still protects the work (a purely local write).
        srv.stop();
        set_edit_text_input(&mut h, "offline-edited-2");
        click_label(&mut h, "Apply edit");
        println!(
            "UUG3OFFLINE connecting while service down: {}",
            field(&v_report(&h), "connected").unwrap_or("?")
        );
        app::autosave::autosave_now(&h.ctx);
        let a = a_report(&h);
        assert_eq!(
            field(&a, "autosave"),
            Some("1"),
            "autosave fires while offline: {a}"
        );
        offline_sha = field(&a, "autosave_sha256").unwrap_or("").to_string();
        assert_ne!(
            offline_sha, first_sha,
            "the offline edit changed the autosaved content"
        );
        println!("UUG3OFFLINE autosave1={first_sha} autosave2={offline_sha}");
    }
    // Dropped with no clean exit: marker + the latest recovery file remain.
    assert!(app::autosave::unclean_marker_path(&_cfg.dir).exists());

    // Session B launches while the service is STILL down: recovery works
    // offline (it is a purely local read).
    let mut h = harness_with("alice");
    h.run();
    let a = a_report(&h);
    assert_eq!(field(&a, "unclean_exit"), Some("1"), "{a}");
    assert_eq!(
        field(&a, "offer"),
        Some("1"),
        "recovery is offered while the vault is down: {a}"
    );
    click_label(&mut h, "Restore");
    let a = a_report(&h);
    assert_eq!(field(&a, "dirty"), Some("1"), "{a}");
    // UI-H0B acceptance 4 (offline): the recovered document reaches the
    // VIEWPORT even while the vault service is down, and the disconnected
    // state is reported with the edit kept.
    let viewport_offline = assert_viewport_holds(&h, "OfflinePart.oepdoc");
    let v_offline = v_report(&h);
    assert_eq!(
        field(&v_offline, "connected"),
        Some("false"),
        "disconnected state reported: {v_offline}"
    );
    assert_eq!(
        field(&v_offline, "working_editable"),
        Some("1"),
        "still editable offline: {v_offline}"
    );
    println!(
        "UUG3H0BOFFLINE viewport holds recovered doc while disconnected:\n{viewport_offline}\n{v_offline}"
    );
    app::autosave::autosave_now(&h.ctx);
    let a = a_report(&h);
    let recovered_sha = field(&a, "autosave_sha256").unwrap_or("").to_string();
    assert_eq!(
        recovered_sha, offline_sha,
        "the recovered content hash equals the offline autosave hash"
    );
    println!("UUG3OFFLINERECOVER recovered_sha={recovered_sha} (== offline autosave)");

    // Bring the service back on the same persist dir.
    let srv2 = BootedService::start(&persist);

    // Reconnect the app through the real UI (the recovered working document
    // stays put), then check in: the recovered content publishes as a NEW
    // revision.
    open_vault_panel(&mut h);
    set_first_text_input(&mut h, &srv2.base);
    click_label(&mut h, "Connect");
    for _ in 0..6 {
        h.step();
    }
    click_label(&mut h, "Check in");
    let v = v_report(&h);
    let checked_in = field(&v, "checked_in").unwrap_or("-").to_string();
    assert!(checked_in.starts_with("OfflinePart@"), "{v}");
    let rev = checked_in.rsplit('@').next().unwrap_or("");
    assert_eq!(rev, "2", "{v}");

    // The published revision's bytes equal the recovered bytes.
    let mut raw = PdmAdapter::new(&srv2.base).unwrap();
    let opened = raw.open_from_pdm("OfflinePart").unwrap();
    assert_eq!(opened.rev, "2");
    let published_sha = oep_shell::sha256::sha256_hex(&opened.bytes);
    let rec2 = std::fs::read_to_string(app::autosave::recovery_path_for(&_cfg.dir)).unwrap();
    let recovered_from_file = json_string_field(&rec2, "doc_sha256");
    assert_eq!(
        published_sha, offline_sha,
        "check in published the recovered content (hash equality)"
    );
    assert_eq!(
        recovered_from_file, offline_sha,
        "the recovery file's doc_sha256 equals the published content sha"
    );
    println!("UUG3CHECKIN published_sha256={published_sha} == recovered_sha256={recovered_sha}");
}

// ---------------------------------------------------------------------------
// The granted seam, proven directly: reader -> restorer -> check in, and the
// published revision's bytes equal the restored bytes byte-for-byte.
// ---------------------------------------------------------------------------

#[test]
fn vault_seam_round_trip_publishes_restored_bytes() {
    let _cfg = CfgDir::fresh("seam");
    let persist = _cfg.dir.join("vault");
    std::fs::create_dir_all(&persist).unwrap();
    let srv = BootedService::start(&persist);
    seed_revision(&srv.base, "SeamPart", doc_bytes("seam-mk1"));

    let mut h = harness_with("alice");
    h.run();
    connect_via_ui(&mut h, &srv.base);
    click_label(&mut h, "Open SeamPart");

    // READER: the working document's canonical JSON, exactly as check-in
    // serialises it.
    let reader = app::panels::vault::working_doc_canonical_json(&h.ctx)
        .expect("a reader on an open working document");
    let doc1 = oep_import::Document::from_json_pretty(&reader).expect("canonical parses");
    assert_eq!(
        doc1.parts.first().map(|p| p.name.as_str()),
        Some("seam-mk1")
    );
    assert_eq!(
        doc1.to_json_pretty().expect("canonical"),
        reader,
        "the reader returns the canonical serialization byte-for-byte"
    );

    // RESTORER: install different canonical JSON as UNSAVED changes, keeping
    // item/source/rev/filename.
    let mut doc2 = doc1.clone();
    doc2.parts[0].name = "seam-restored-mk2".to_string();
    let restored_json = doc2.to_json_pretty().expect("canonical");
    let restored_sha = oep_shell::sha256::sha256_hex(restored_json.as_bytes());
    println!(
        "UUG3SEAM reader_bytes={} restored_sha256={restored_sha}",
        reader.len()
    );

    app::panels::vault::restore_working_doc(
        &h.ctx,
        "SeamPart",
        &srv.base,
        "1",
        "SeamPart.oepdoc",
        &restored_json,
    )
    .expect("restorer installs content as unsaved changes");
    let v = v_report(&h);
    assert_eq!(field(&v, "working_item"), Some("SeamPart"), "{v}");
    assert_eq!(
        field(&v, "working_rev"),
        Some("1"),
        "vault revision does not move: {v}"
    );
    assert_eq!(field(&v, "working_source"), Some(srv.base.as_str()), "{v}");
    let again =
        app::panels::vault::working_doc_canonical_json(&h.ctx).expect("reader after restore");
    assert_eq!(
        again, restored_json,
        "restored content is the installed bytes"
    );
    assert_eq!(
        oep_shell::sha256::sha256_hex(again.as_bytes()),
        restored_sha
    );

    // CHECK IN publishes the restored bytes as the next revision.
    click_label(&mut h, "Check in");
    let v = v_report(&h);
    let checked_in = field(&v, "checked_in").unwrap_or("-").to_string();
    assert!(checked_in.starts_with("SeamPart@"), "{v}");
    let rev = checked_in.rsplit('@').next().unwrap_or("");
    assert_eq!(rev, "2", "{v}");

    let mut raw = PdmAdapter::new(&srv.base).unwrap();
    let opened = raw.open_from_pdm("SeamPart").unwrap();
    assert_eq!(opened.rev, "2");
    let published_text = String::from_utf8(opened.bytes.clone()).expect("oepdoc utf8");
    let reparsed = oep_import::Document::from_json_pretty(&published_text).expect("canonical");
    assert_eq!(
        reparsed.to_json_pretty().expect("canonical"),
        restored_json,
        "the published revision's bytes equal the restored bytes"
    );
    assert_eq!(
        oep_shell::sha256::sha256_hex(&opened.bytes),
        restored_sha,
        "published bytes hash to the restored content"
    );
    println!("UUG3SEAMCHECKIN rev=2 published==restored sha256={restored_sha}");
}
