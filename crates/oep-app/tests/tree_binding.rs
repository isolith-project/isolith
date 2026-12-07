//! UI-H5B UI-TREE-BINDING: the model tree follows the OPEN document (wave H).
//!
//! The defect this card closes was visible in the first-run screenshot: the
//! tree header correctly read `sample part / 1 body, 1 feature` while the rows
//! beneath it were still the demo import's `edpart (Part)`,
//! `step-shell-1 (Body)`, `step-import (ImportStep)` - the tree was seeded
//! once from the demo STEP and never re-read when a different document became
//! current. This suite proves the tree BINDS to the live document:
//!
//! 1. On a fresh real launch the doc panel auto-opens the committed demo STEP,
//!    so the tree first shows the demo rows (the honest starting state).
//! 2. Opening the BUNDLED SAMPLE PART through the production one-click entry
//!    (`onboarding::open_sample_part`, the same seam the first-run guidance
//!    button and the empty-state button drive) re-binds the tree: the rows now
//!    name the sample part's OWN part, body and features (the bracket:
//!    part `bracket`, body `bracket solid`, features sketch / variable set /
//!    extrude / fillet / hole) - never edpart or step-shell-1.
//! 3. Opening a DIFFERENT document (Ctrl+O re-imports the committed demo STEP
//!    through the doc panel) re-binds AGAIN: the rows change back to the demo
//!    document's contents, proving the tree re-reads each change instead of
//!    seeding once.
//! 4. The old wave-C promise note ("Feature tree arrives in wave C (UI-C1)")
//!    is GONE from the tree - it asserted the feature tree would arrive in a
//!    wave that shipped six waves ago, and UI-H5B removed it so the shipped UI
//!    stops promising the feature tree. A document genuinely empty of rows
//!    gets the honest "this part has no features yet" line instead
//!    (tree_empty_state covers it; the binding suite asserts the note is
//!    absent on both documents).
//!
//! Driven exactly like every other suite here: the REAL `app::App` (same
//! `crates/oep-app` source shipped in the `isolith` binary), pulled in via
//! `#[path]`, run through `egui_kittest`. A scratch `ISOLITH_CONFIG_DIR`
//! isolates the onboarding completion persistence (the sample-part open marks
//! the first run done) from the real profile.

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

use egui::PointerButton;

/// The doc panel's plain-`String` oracle key under `DOC_REPORT_KEY` in `doc.rs`
/// (a std type shared across `#[path]` copies).
const DOC_REPORT_KEY: &str = "ui_a7_doc_report";
/// The tree panel's report oracle key (must match `tree.rs`).
const TREE_REPORT_KEY: &str = "ui_c1_tree_report";
/// The shared selection id key (must match `tree.rs`).
const TREE_SELECTION_KEY: &str = "isolith.ui.tree.selection";
/// The tree panel's seed key (must match `tree.rs`).
const TREE_SEED_KEY: &str = "ui_c1_tree_seed";

const W: f32 = 1280.0;
const H: f32 = 800.0;

/// A cheap mutex-protected env guard so parallel tests cannot race on
/// `ISOLITH_CONFIG_DIR` (the same discipline as the onboarding/prefs suites).
struct EnvGuard {
    key: &'static str,
    previous: Option<std::ffi::OsString>,
    _lock: std::sync::MutexGuard<'static, ()>,
}

impl EnvGuard {
    fn set(key: &'static str, value: &Path) -> Self {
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
        "isolith-tree-binding-test-{}-{tag}-{}",
        std::process::id(),
        std::thread::current().name().unwrap_or("test")
    ));
    std::fs::create_dir_all(&dir).expect("create scratch config dir");
    dir
}

/// Build a real-app harness at the shipped size with `ISOLITH_CONFIG_DIR` set
/// to `config_dir`. The returned guard must stay alive as long as the harness.
fn app_harness(config_dir: &Path) -> (Harness<'static, app::App>, EnvGuard) {
    // UI-H0A: one wgpu context per test process (see common/mod.rs).
    common::ctx();
    let guard = EnvGuard::set("ISOLITH_CONFIG_DIR", config_dir);
    let harness = Harness::builder()
        .with_size([W, H])
        .build_eframe(|_cc| app::App::new(false));
    (harness, guard)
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

/// The doc panel's report, read back through the same context.
fn doc_report(harness: &Harness<'_, app::App>) -> String {
    harness
        .ctx
        .data(|d| d.get_temp::<String>(egui::Id::unique(DOC_REPORT_KEY)))
        .unwrap_or_default()
}

/// The tree panel's report, read back through the same context.
fn tree_report(harness: &Harness<'_, app::App>) -> String {
    harness
        .ctx
        .data(|d| d.get_temp::<String>(egui::Id::unique(TREE_REPORT_KEY)))
        .unwrap_or_default()
}

/// All rendered text in the model-tree region (rows + header + buttons).
fn tree_text(harness: &Harness<'_, app::App>) -> Vec<String> {
    let region = harness
        .get_all_by_label("model tree")
        .collect::<Vec<_>>()
        .first()
        .cloned()
        .expect("model-tree region present");
    region
        .children_recursive()
        .filter_map(|n| {
            let node = n.accesskit_node();
            if let Some(v) = node.value() {
                Some(v)
            } else {
                node.label()
            }
        })
        .collect()
}

/// A label node exactly matches `label` anywhere in the AccessKit tree.
fn has_label(harness: &Harness<'_, app::App>, label: &str) -> bool {
    harness.query_all_by_label(label).next().is_some()
}

/// The sample part's own live rows (asset `examples/bracket/bracket.oepdoc`,
/// part `bracket` (ISO-BKT-001), one body `bracket solid`, and features
/// sketch / variable set / extrude / fillet / hole).
const SAMPLE_PART: &str = "bracket (Part)";
const SAMPLE_BODY: &str = "bracket solid (Body)";
const SAMPLE_FEATURE: &str = "extrude-bracket (Extrude)";
/// The committed demo STEP's three live rows (as feature_tree.rs locks them).
const DEMO_PART: &str = "edpart (Part)";
const DEMO_BODY: &str = "step-shell-1 (Body)";
const DEMO_FEATURE: &str = "step-import (ImportStep)";
/// The old wave-C promise note, which UI-H5B removes from the shipped UI.
const WAVE_C_NOTE: &str = "Feature tree arrives in wave C (UI-C1)";

/// Acceptance 1 + 2 + 3 (measured): the tree follows the OPEN document.
///
/// Fresh real launch -> demo rows (the honest starting state). Open the
/// bundled sample part through the production one-click path -> the rows name
/// the sample part's own body and feature. Open a different document (the demo
/// import via Ctrl+O) -> the rows change back to the demo's contents. Each
/// transition is a RE-BIND, never a restart, and the wave-C note is absent
/// throughout.
#[test]
fn tree_rebinds_from_demo_to_sample_part_and_back() {
    let dir = scratch_dir("rebind");
    let (mut h, _guard) = app_harness(&dir);

    h.run();
    settle(&mut h, 2);
    let first_doc = doc_report(&h);
    assert!(
        first_doc.contains("file=edpart.step"),
        "fresh launch auto-opens the demo STEP, doc oracle got:\n{first_doc}"
    );
    for row in [DEMO_PART, DEMO_BODY, DEMO_FEATURE] {
        assert!(
            has_label(&h, row),
            "demo rows first (the honest starting state), missing {row}"
        );
    }
    let text0 = tree_text(&h).join("\n");
    assert!(
        !text0.contains(WAVE_C_NOTE),
        "the wave-C placeholder is gone even on the first document:\n{text0}"
    );

    // Open the BUNDLED SAMPLE PART through the production one-click entry
    // (the same seam the first-run guidance button drives).
    app::panels::onboarding::open_sample_part(&h.ctx);
    settle(&mut h, 4);
    let sample_doc = doc_report(&h);
    assert!(
        sample_doc.contains("file=bracket"),
        "doc oracle names the sample part, got:\n{sample_doc}"
    );

    // The tree must now name the SAMPLE PART's own rows, never the demo's.
    for row in [SAMPLE_PART, SAMPLE_BODY, SAMPLE_FEATURE] {
        assert!(
            has_label(&h, row),
            "tree re-bound to the sample part, missing its own row: {row}"
        );
    }
    for row in [DEMO_PART, DEMO_BODY, DEMO_FEATURE] {
        assert!(
            !has_label(&h, row),
            "tree must not keep the demo rows under the sample part's name, found {row}"
        );
    }
    let r = tree_report(&h);
    assert_eq!(field(&r, "open"), Some("1"), "{r}");
    assert_eq!(field(&r, "parts"), Some("1"), "{r}");
    assert_eq!(field(&r, "bodies"), Some("1"), "{r}");
    assert_eq!(field(&r, "features"), Some("5"), "{r}");
    let text1 = tree_text(&h).join("\n");
    assert!(
        !text1.contains(WAVE_C_NOTE),
        "the wave-C placeholder is gone on the sample part too:\n{text1}"
    );

    // Open a DIFFERENT document: Ctrl+O re-imports the committed demo STEP
    // through the doc panel (the same key doc_io.rs drives).
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::O);
    settle(&mut h, 4);
    let second_doc = doc_report(&h);
    assert!(
        second_doc.contains("file=edpart.step"),
        "Ctrl+O re-imports the demo STEP, doc oracle got:\n{second_doc}"
    );
    // The tree must re-bind to the demo's OWN contents (rows changed back).
    for row in [DEMO_PART, DEMO_BODY, DEMO_FEATURE] {
        assert!(
            has_label(&h, row),
            "tree re-bound to the demo import on the second document, missing {row}"
        );
    }
    for row in [SAMPLE_PART, SAMPLE_BODY, SAMPLE_FEATURE] {
        assert!(
            !has_label(&h, row),
            "tree must not keep the sample rows under the demo's name, found {row}"
        );
    }
    let text2 = tree_text(&h).join("\n");
    assert!(
        !text2.contains(WAVE_C_NOTE),
        "the wave-C placeholder is gone on the second document too:\n{text2}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// The TREE_SEED_KEY test seam is preserved (the card keeps it as a test-only
/// injection point) while still being REPLACED by a live-document change: a
/// seeded model is never left describing a different document under a new name.
#[test]
fn seeded_model_is_replaced_when_the_live_document_changes() {
    let dir = scratch_dir("seeded");
    // Seed a canonical document the tree should initially show (the seam).
    let mut seed_doc = oep_import::Document::new("mm");
    seed_doc.push_part(
        oep_import::Part::new("p1", "seeded-part")
            .with_body("b1")
            .with_feature("f1"),
    );
    seed_doc.push_body(oep_import::Body::new(
        "b1",
        "seeded-body",
        oep_import::BodyKind::Solid,
    ));
    seed_doc.push_feature(oep_import::Feature::new("f1", "seeded-feature", "Extrude"));
    let json = seed_doc.to_json_pretty().expect("canonical seed JSON");

    // UI-H0A: one wgpu context per test process (see common/mod.rs).
    common::ctx();
    let guard = EnvGuard::set("ISOLITH_CONFIG_DIR", &dir);
    let mut h = Harness::builder()
        .with_size([W, H])
        .with_context_setup(move |ctx| {
            ctx.data_mut(|d| {
                d.insert_temp::<String>(egui::Id::unique(TREE_SEED_KEY), json.clone());
            });
        })
        .build_eframe(|_cc| app::App::new(false));

    h.run();
    settle(&mut h, 2);
    // The seeded document is shown (the seam), even though the doc panel
    // independently auto-opened the demo STEP.
    for row in [
        "seeded-part (Part)",
        "seeded-body (Body)",
        "seeded-feature (Extrude)",
    ] {
        assert!(
            has_label(&h, row),
            "the TREE_SEED_KEY seam shows the seeded document, missing {row}"
        );
    }

    // A live document change (open the bundled sample part) replaces the stale
    // seeded model with the live document.
    app::panels::onboarding::open_sample_part(&h.ctx);
    settle(&mut h, 4);
    for row in [SAMPLE_PART, SAMPLE_BODY, SAMPLE_FEATURE] {
        assert!(
            has_label(&h, row),
            "a live document change replaces the stale seed with the live document, missing {row}"
        );
    }
    for row in [
        "seeded-part (Part)",
        "seeded-body (Body)",
        "seeded-feature (Extrude)",
    ] {
        assert!(
            !has_label(&h, row),
            "the stale seed must not survive the live-document change, found {row}"
        );
    }
    drop(guard);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Selecting a row after a re-bind publishes the shared selection id for the
/// CURRENT document's row (the selection id is not stale from a previous doc).
#[test]
fn selection_after_rebind_targets_the_live_documents_row() {
    let dir = scratch_dir("sel");
    let (mut h, _guard) = app_harness(&dir);
    h.run();
    settle(&mut h, 2);

    app::panels::onboarding::open_sample_part(&h.ctx);
    settle(&mut h, 4);

    // Click the sample part's FEATURE row (real pointer events).
    let node = h
        .query_by_label(SAMPLE_FEATURE)
        .expect("sample feature row");
    let pos = node.rect().center();
    h.event(egui::Event::PointerMoved(pos));
    h.step();
    h.event(egui::Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.step();
    h.event(egui::Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.step();
    h.run();

    let selection = h
        .ctx
        .data(|d| d.get_temp::<String>(egui::Id::unique(TREE_SELECTION_KEY)))
        .unwrap_or_default();
    assert_eq!(
        selection, "oep-feature-oep-part-bracket-extrude",
        "the shared selection after a re-bind is the sample part's extrude feature id"
    );
    let tr = tree_report(&h);
    assert_eq!(
        field(&tr, "sel"),
        Some("oep-feature-oep-part-bracket-extrude"),
        "the tree report reflects the live row's selection"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
