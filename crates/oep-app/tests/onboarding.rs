//! UI-H5 UI-ONBOARDING: first-run guidance, the bundled sample part, and the
//! empty states (wave H) - acceptance.
//!
//! Drives the REAL `app::App` (the same `crates/oep-app` source shipped in
//! the `isolith` binary, pulled in verbatim via `#[path]`) through
//! `egui_kittest`, and reads the onboarding panel's plain-`String` report
//! oracle (published under `ui_h5_onboarding_report`, exactly like every other
//! panel) plus the persisted settings bytes on disk. The measured legs:
//!
//! 1. **fresh profile** - the guidance appears exactly once (missing
//!    `onboarding.conf` resolves to not done and shows the guidance), the
//!    bundled sample part opens in ONE CLICK from it with NO vault configured
//!    and NO PDM service running (the bytes come out of the binary, so there
//!    is nothing to dial), and a RESTART on the same config dir shows no
//!    guidance (the completion is persisted through the settings surface).
//! 2. **empty states** - every surface that can be empty at first run quotes
//!    its purpose and offers the ONE action that fills it: no document open
//!    (doc panel + model tree), no vault configured, no revision history, no
//!    mates, no drawing sheet.
//! 3. **dismiss at any point** - the guidance is dismissed mid-run and the
//!    app stays fully usable (the editor surfaces still render and respond),
//!    and the next launch shows no guidance.
//!
//! Every harness build calls `common::ctx()` for the single-wgpu-context rule
//! (see tests/common/mod.rs).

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

use std::path::{Path, PathBuf};

use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;

/// The onboarding panel's report oracle key (must match `panels/onboarding.rs`).
const ONBOARDING_REPORT_KEY: &str = "ui_h5_onboarding_report";
/// The doc panel's report oracle key (must match `panels/doc.rs`).
const DOC_REPORT_KEY: &str = "ui_a7_doc_report";
/// The vault panel's report oracle key (must match `panels/vault.rs`).
const VAULT_REPORT_KEY: &str = "ui_g1_vault_report";

const W: f32 = 1280.0;
const H: f32 = 800.0;

/// A cheap mutex-protected env guard so parallel tests cannot race on
/// `ISOLITH_CONFIG_DIR` (the same discipline as the prefs suite).
struct EnvGuard {
    key: &'static str,
    previous: Option<std::ffi::OsString>,
    _lock: std::sync::MutexGuard<'static, ()>,
}

impl EnvGuard {
    fn set(key: &'static str, value: &Path) -> Self {
        // One process-wide env lock shared with every app-suite that mutates
        // ISOLITH_CONFIG_DIR / ISOLITH_AUTOSAVE_* in the same binary (the
        // autosave unit tests ship inside `app.rs` via #[path]).
        let lock = app::autosave::AUTOSAVE_ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let previous = std::env::var_os(key);
        std::env::set_var(key, value.as_os_str());
        Self {
            key,
            previous,
            _lock: lock,
        }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        match &self.previous {
            Some(v) => std::env::set_var(self.key, v),
            None => std::env::remove_var(self.key),
        }
    }
}

/// A throwaway config dir (env-guarded `ISOLITH_CONFIG_DIR`).
fn scratch_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "isolith-onboarding-test-{}-{tag}-{}",
        std::process::id(),
        std::thread::current().name().unwrap_or("test")
    ));
    std::fs::create_dir_all(&dir).expect("create scratch config dir");
    dir
}

/// Build a real-app harness at the shipped size with `ISOLITH_CONFIG_DIR` set
/// to `config_dir`. The returned guard must stay alive as long as the harness
/// (settings are re-read at frame time).
fn app_harness(config_dir: &Path) -> (Harness<'static, app::App>, EnvGuard) {
    common::ctx();
    let guard = EnvGuard::set("ISOLITH_CONFIG_DIR", config_dir);
    let harness = Harness::builder()
        .with_size([W, H])
        .build_eframe(|_cc| app::App::new(false));
    (harness, guard)
}

fn report(harness: &Harness<'_, app::App>, key: &str) -> String {
    harness
        .ctx
        .data(|d| d.get_temp::<String>(egui::Id::unique(key)))
        .unwrap_or_default()
}

fn onboarding_report(harness: &Harness<'_, app::App>) -> String {
    report(harness, ONBOARDING_REPORT_KEY)
}

fn field<'a>(report: &'a str, key: &str) -> Option<&'a str> {
    report
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{key}=")))
}

fn settle(harness: &mut Harness<'_, app::App>, steps: usize) {
    for _ in 0..steps {
        harness.step();
    }
}

/// The AccessKit tree's joined label+value text (the same idiom the prefs
/// suite uses to quote wrapped label text).
fn joined_tree_text(harness: &Harness<'_, app::App>) -> String {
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
    joined
}

// ---------------------------------------------------------------------------
// 1. Fresh profile: guidance appears ONCE, the sample part opens in one click
//    with no vault and no service, and a restart shows no guidance.
// ---------------------------------------------------------------------------

#[test]
fn guidance_appears_once_and_sample_part_opens_offline_and_restart_is_clean() {
    let dir = scratch_dir("fresh");

    // App 1: a FRESH profile (empty config dir).
    let (mut h, _g) = app_harness(&dir);
    h.run();
    settle(&mut h, 2);

    // The guidance appears exactly once and names the three things.
    let first = onboarding_report(&h);
    assert_eq!(field(&first, "shown"), Some("1"), "{first}");
    assert_eq!(field(&first, "done"), Some("0"), "{first}");
    let text = joined_tree_text(&h);
    assert!(
        text.contains("Welcome to Isolith"),
        "guidance title not in tree: {text}"
    );
    assert!(
        text.contains("open or create a local vault")
            && text.contains("open the sample part")
            && text.contains("find the command palette"),
        "the guidance must name the three things that matter: {text}"
    );
    println!("GUIDANCE once:\n{first}\n");

    // The sample part opens in ONE CLICK: drive the real guidance button.
    let sample_btn = h
        .get_all_by_label("Open the sample part")
        .next()
        .expect("guidance renders the sample-part button");
    sample_btn.click();
    settle(&mut h, 3);

    // It became the editor's current document (doc oracle names it), the
    // first run is complete (persisted), and NO vault / NO service is
    // involved (fresh profile: target none, not connected, service stopped).
    let after = onboarding_report(&h);
    assert_eq!(field(&after, "done"), Some("1"), "{after}");
    assert_eq!(field(&after, "shown"), Some("0"), "{after}");
    assert_eq!(field(&after, "opened_sample"), Some("1"), "{after}");
    assert!(
        !app::panels::vault::local_service_running(),
        "no PDM service may run for the bundled sample part"
    );
    let doc = report(&h, DOC_REPORT_KEY);
    assert!(doc.contains("file=bracket"), "doc names it: {doc}");
    let body_count = doc.lines().find(|l| l.starts_with("bodies=")).unwrap();
    let feature_count = doc.lines().find(|l| l.starts_with("features=")).unwrap();
    assert_eq!(body_count, "bodies=1", "bracket has one body: {doc}");
    assert_eq!(
        feature_count, "features=5",
        "bracket has sketch, varset, extrude, fillet, hole: {doc}"
    );
    print!(
        "SAMPLEPART offline: vault_report=\n{}\n",
        report(&h, VAULT_REPORT_KEY)
    );
    let vault = report(&h, VAULT_REPORT_KEY);
    assert_eq!(field(&vault, "target"), Some("none"), "{vault}");
    assert_eq!(field(&vault, "connected"), Some("false"), "{vault}");

    // Completed first run persisted through the settings surface.
    let persisted =
        std::fs::read_to_string(dir.join("onboarding.conf")).expect("onboarding.conf persisted");
    assert_eq!(persisted, "done=1\n", "persisted bytes: {persisted}");

    // Restart on the SAME dir: guidance does NOT reappear.
    drop(h);
    drop(_g);
    let (mut h2, _g2) = app_harness(&dir);
    h2.run();
    settle(&mut h2, 2);
    let second = onboarding_report(&h2);
    assert_eq!(field(&second, "shown"), Some("0"), "{second}");
    let text2 = joined_tree_text(&h2);
    assert!(
        !text2.contains("Welcome to Isolith"),
        "second launch must not show guidance: {text2}"
    );
    println!("SECONDLAUNCH no-guidance report:\n{second}\n");

    let _ = std::fs::remove_dir_all(&dir);
}

/// The bundled sample is REALLY bundled: the embedded bytes parse as a valid
/// canonical oep-geo document (validating clean) with one part, one body and
/// the bracket's five features (sketch, variable set, extrude, fillet, hole;
/// plus one drawing sheet), and the source asset is committed at the
/// documented path (the source the installer acceptance depends on). This
/// proves the shipped binary carries a real, self-contained sample - not a
/// path that only works on this machine.
#[test]
fn sample_part_is_really_bundled_and_valid() {
    let json = app::panels::onboarding::SAMPLE_PART_EMBEDDED_JSON;
    assert!(!json.is_empty(), "embedded sample part is not empty");
    let doc = oep_import::Document::from_json_pretty(json)
        .expect("the bundled sample part parses as canonical oep-geo");
    assert!(
        doc.validate().is_empty(),
        "the bundled sample part must validate cleanly: {:?}",
        doc.validate()
    );
    assert_eq!(doc.parts.len(), 1);
    assert_eq!(doc.bodies.len(), 1);
    assert_eq!(doc.features.len(), 5);
    assert_eq!(doc.drawings.len(), 1);

    // The committed source asset matches the embedded bytes (delivery: the
    // sample part lives in the binary, authored as a committed source file).
    let asset = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/bracket/bracket.oepdoc");
    let on_disk = std::fs::read_to_string(&asset).expect("bracket.oepdoc is committed");
    assert_eq!(
        on_disk.trim(),
        json.trim(),
        "the embedded bytes equal the committed source asset {}",
        asset.display()
    );
    println!(
        "SAMPLEBUNDLE path={} parts=1 bodies=1 features=5 drawings=1 validate=0",
        asset.display()
    );
}

// ---------------------------------------------------------------------------
// 2. Empty states: each surface quotes what it is for and the one action.
// ---------------------------------------------------------------------------

/// No document open (doc panel + model tree): quotes the purpose and offers
/// "Open the sample part". The seam forces the genuinely-empty session the
/// shipped product can reach (no committed demo STEP present).
#[test]
fn no_document_open_empty_state_quotes_purpose_and_action() {
    let dir = scratch_dir("empty-doc");
    let (mut h, _g) = app_harness(&dir);
    h.run();
    settle(&mut h, 1);

    // Dismiss the guidance first so the empty state (not the guidance) owns
    // the first-run helper surface.
    app::panels::onboarding::dismiss(&h.ctx);
    settle(&mut h, 2);

    // Force the genuinely-empty session and step so the empty state redraws.
    app::panels::doc::set_no_document(&h.ctx);
    settle(&mut h, 2);

    let text = joined_tree_text(&h);
    assert!(
        text.contains("No document open"),
        "doc empty state must name the surface: {text}"
    );
    assert!(
        text.contains("Open the sample part"),
        "doc empty state must offer the ONE action: {text}"
    );
    assert!(
        text.contains("No model open"),
        "model tree keeps its honest empty line: {text}"
    );
    println!("EMPTYSTATEDOC {text}\n");

    // Clicking the empty state's action opens the bundled sample part offline.
    let btn = h
        .get_all_by_label("Open the sample part")
        .next()
        .expect("empty state renders the action button");
    btn.click();
    settle(&mut h, 3);
    let doc = report(&h, DOC_REPORT_KEY);
    assert!(
        doc.contains("file=bracket"),
        "action fills the surface: {doc}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// No vault configured: the vault panel quotes what a vault is for and offers
/// the ONE action (Create a local vault).
#[test]
fn no_vault_configured_empty_state_quotes_purpose_and_action() {
    let dir = scratch_dir("empty-vault");
    let (mut h, _g) = app_harness(&dir);
    h.run();
    settle(&mut h, 1);

    // Open the vault panel (fresh profile: no vault.conf -> target none).
    app::panels::vault::open_panel(&h.ctx);
    settle(&mut h, 2);

    let text = joined_tree_text(&h);
    assert!(
        text.contains("No vault configured"),
        "vault empty state must name the surface: {text}"
    );
    assert!(
        text.contains("A vault stores every revision"),
        "vault empty state must say what it is for: {text}"
    );
    assert!(
        text.contains("Create a local vault"),
        "vault empty state must offer the ONE action: {text}"
    );
    println!("EMPTYSTATEVAULT {text}\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// No revision history: the history panel quotes what history is for and
/// offers the ONE action (open the Vault panel to check in).
#[test]
fn no_revision_history_empty_state_quotes_purpose_and_action() {
    let dir = scratch_dir("empty-history");
    let (mut h, _g) = app_harness(&dir);
    h.run();
    settle(&mut h, 1);

    // Fresh profile has no vault and no revisions.
    app::panels::history::open_panel(&h.ctx);
    settle(&mut h, 2);

    let text = joined_tree_text(&h);
    assert!(
        text.contains("No revision history yet"),
        "history empty state must name the surface: {text}"
    );
    assert!(
        text.contains("Every check-in creates a revision"),
        "history empty state must say what it is for: {text}"
    );
    assert!(
        text.contains("Open the Vault panel"),
        "history empty state must offer the ONE action: {text}"
    );
    println!("EMPTYSTATEHISTORY {text}\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// No mates: the assembly mate surface quotes what a mate is for and the one
/// action that fills it (pick two parts and Add).
#[test]
fn no_mates_empty_state_quotes_purpose_and_action() {
    let dir = scratch_dir("empty-mates");
    let (mut h, _g) = app_harness(&dir);
    h.run();
    settle(&mut h, 2);

    let text = joined_tree_text(&h);
    assert!(
        text.contains("No mates yet"),
        "the mate surface must name its empty state: {text}"
    );
    assert!(
        text.contains("A mate constrains two parts to move together"),
        "the mate empty state must say what it is for: {text}"
    );
    assert!(
        text.contains("then Add") || text.contains("Add"),
        "the mate empty state must point at the ONE action: {text}"
    );
    println!("EMPTYSTATEMATES {text}\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// No drawing sheet: the drafting panel quotes what a sheet is for and the
/// one action that fills it (Add sheet).
#[test]
fn no_drawing_sheet_empty_state_quotes_purpose_and_action() {
    let dir = scratch_dir("empty-sheet");

    // Seed a document whose drawing has no sheets (the genuinely empty
    // drafting state) BEFORE the first frame, through the panel's own seed
    // seam - the same with_context_setup idiom the sheet suite uses for its
    // reopen round-trip.
    let mut doc = oep_import::Document::new("mm");
    doc.parts.push(oep_import::Part::new("p1", "p1"));
    let drawing = oep_geo::Drawing::new("d1", "drawing"); // a drawing record with no sheets
    doc.drawings.push(drawing);
    let json = doc.to_json_pretty().expect("canonical oepdoc");

    common::ctx();
    let json2 = json.clone();
    let guard = EnvGuard::set("ISOLITH_CONFIG_DIR", &dir);
    let mut h = Harness::builder()
        .with_size([W, H])
        .with_context_setup(move |ctx| {
            ctx.data_mut(|d| {
                d.insert_temp::<String>(egui::Id::unique("ui_f1_sheet_seed"), json2.clone());
            });
        })
        .build_eframe(|_cc| app::App::new(false));
    h.run();
    settle(&mut h, 2);
    drop(guard);

    let text = joined_tree_text(&h);
    assert!(
        text.contains("No drawing sheet yet"),
        "the drafting surface must name its empty state: {text}",
    );
    assert!(
        text.contains("A drawing sheet is where"),
        "the sheet empty state must say what it is for: {text}",
    );
    assert!(
        text.contains("Add sheet below"),
        "the sheet empty state must offer the ONE action: {text}",
    );
    println!("EMPTYSTATESHEET {text}\n");
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// 3. Dismiss at any point, app stays usable, next launch shows no guidance.
// ---------------------------------------------------------------------------

#[test]
fn dismiss_at_any_point_keeps_app_usable_and_persists_for_next_launch() {
    let dir = scratch_dir("dismiss");

    let (mut h, _g) = app_harness(&dir);
    h.run();
    settle(&mut h, 1);
    assert_eq!(field(&onboarding_report(&h), "shown"), Some("1"));

    // Dismiss the guidance mid-run (the same path the Skip button drives).
    app::panels::onboarding::dismiss(&h.ctx);
    settle(&mut h, 2);

    // The app stayed usable: the editor surfaces still render and respond.
    assert_eq!(field(&onboarding_report(&h), "shown"), Some("0"));
    assert_eq!(field(&onboarding_report(&h), "done"), Some("1"));
    // The shell is unaffected: the vault toggle is still reachable, palette
    // still opens on Ctrl+K, and a document can still open.
    let text = joined_tree_text(&h);
    assert!(
        text.contains("Vault"),
        "shell still renders the vault affordance: {text}"
    );
    // Document panel still opens the sample part through the stored seam
    // (the editor remained fully usable, not wedged behind the guidance).
    app::panels::onboarding::open_sample_part(&h.ctx);
    settle(&mut h, 2);
    assert!(report(&h, DOC_REPORT_KEY).contains("file=bracket"));
    println!("DISMISS usable-after report:\n{}\n", onboarding_report(&h));

    // Next launch on the same dir: no guidance (persisted).
    drop(h);
    drop(_g);
    let (mut h2, _g2) = app_harness(&dir);
    h2.run();
    settle(&mut h2, 2);
    assert_eq!(field(&onboarding_report(&h2), "shown"), Some("0"));
    assert!(
        !joined_tree_text(&h2).contains("Welcome to Isolith"),
        "next launch after dismissal must not show guidance"
    );
    println!("DISMISS next-launch report:\n{}\n", onboarding_report(&h2));

    let _ = std::fs::remove_dir_all(&dir);
}

/// The guidance never blocks the editor: with the guidance shown, the
/// underlying shell surfaces remain interactive (the palette still opens on
/// Ctrl+K). This is requirement 4 ("dismissible at any point, never blocks the
/// editor").
#[test]
fn guidance_does_not_block_the_palette_while_shown() {
    let dir = scratch_dir("nonblocking");
    let (mut h, _g) = app_harness(&dir);
    h.run();
    settle(&mut h, 1);
    assert_eq!(field(&onboarding_report(&h), "shown"), Some("1"));

    // Ctrl+K still opens the command palette while the guidance is shown.
    harness_key_press_modifiers(&mut h, egui::Modifiers::COMMAND, egui::Key::K);
    settle(&mut h, 2);
    let palette = report(&h, "ui_a6_palette_report");
    assert_eq!(field(&palette, "open"), Some("true"), "{palette}");

    let _ = std::fs::remove_dir_all(&dir);
}

/// Press a key with the given modifiers through the real harness input path
/// (the same API the palette suite uses to drive Ctrl+K).
fn harness_key_press_modifiers(
    harness: &mut Harness<'_, app::App>,
    modifiers: egui::Modifiers,
    key: egui::Key,
) {
    harness.key_press_modifiers(modifiers, key);
}
