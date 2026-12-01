//! UI-A11 UI-TREE-EMPTY-STATE, extended by UI-H5B UI-TREE-BINDING: the model
//! tree tells the truth about the OPEN document instead of a hardcoded stub.
//!
//! Drives the REAL `app::App` (the same `crates/oep-app` source shipped in the
//! `isolith` binary, pulled in verbatim via `#[path]` like every other test
//! target here) through `egui_kittest` and asserts what the left panel
//! actually renders:
//!
//! 1. No-document case: when the doc panel's oracle reports an empty session
//!    (its own no-document format, `file=Untitled` with no contents), the tree
//!    shows the honest "No model open" line. UI-A7 auto-opens the committed
//!    demo STEP on the first frame, so this oracle is what the app would
//!    publish for a genuinely empty session; seeding it is the only way to
//!    observe the empty branch deterministically.
//! 2. Document-open case: once a document is open the same panel names it (its
//!    live file name) and reports what that document actually contains (the
//!    body/feature counts taken from the document itself). The rows beneath
//!    are the OPEN document's own part/body/feature rows, because UI-H5B binds
//!    the tree to the live document (a vault open, the bundled sample part, an
//!    import or a recent open replaces the tree's model by the hash-verified
//!    live document). There is no wave-C placeholder any more: an open
//!    document with genuinely nothing to show gets the honest empty-state line
//!    "this part has no features yet" instead of a promise from an old wave.
//! 3. Update-on-open case: the transition from "No model open" to the named
//!    document happens in the same running app, no restart, purely because the
//!    tree re-reads the doc panel's per-frame oracle every frame.
//!
//! Only `app.rs` (and `config.rs`) are included: `app.rs` pulls in the panels
//! (tree, doc, ...) through `panels/mod.rs`, so this test drives the exact
//! production tree panel. The tree renders ordinary egui labels inside the
//! "model tree" region, read back here through the AccessKit tree.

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

use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;

/// Build the harness around the real `app::App` at the product's window size.
fn real_app_harness() -> Harness<'static, app::App> {
    // UI-H0A: one wgpu context per test process (see common/mod.rs).
    common::ctx();
    Harness::builder()
        .with_size([config::WINDOW_SIZE[0], config::WINDOW_SIZE[1]])
        .build_eframe(|_cc| app::App::new(false))
}

/// Build the harness with `json` placed under the tree seed key BEFORE the
/// first frame, so the tree's very first seed uses it as its live document
/// (exactly as if that canonical `.oepdoc` had been opened). The UI-H5B
/// binding then keeps that seeded model while the live report identity stays
/// the same.
fn seeded_tree_harness(json: &str) -> Harness<'static, app::App> {
    let json = json.to_string();
    // UI-H0A: one wgpu context per test process (see common/mod.rs).
    common::ctx();
    Harness::builder()
        .with_size([config::WINDOW_SIZE[0], config::WINDOW_SIZE[1]])
        .with_context_setup(move |ctx| {
            ctx.data_mut(|d| {
                d.insert_temp::<String>(egui::Id::unique(TREE_SEED_KEY), json.clone());
            });
        })
        .build_eframe(|_cc| app::App::new(false))
}

/// The tree panel's own seed key (a test injection point, kept as a test-only
/// seam by UI-H5B; a real run never sets it, so the default path binds the
/// tree to the live open document instead).
const TREE_SEED_KEY: &str = "ui_c1_tree_seed";

/// All rendered text inside the "model tree" region (the shell's left panel),
/// exactly as the real app painted it into the AccessKit tree. egui renders a
/// `ui.label` as a Label node whose text lives in its (and its TextRun
/// child's) accessible `value`, so both are collected.
fn tree_labels(harness: &Harness<'_, app::App>) -> Vec<String> {
    let region = &harness.get_all_by_label("model tree").collect::<Vec<_>>()[0];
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

/// The doc panel's plain-`String` oracle key under `DOC_REPORT_KEY` in `doc.rs`
/// (a std type, so its identity is shared across `#[path]` copies; a private
/// struct would not be). The tree panel reads it through the same handle.
const REPORT_KEY: &str = "ui_a7_doc_report";

/// The exact report the doc panel's own `DocState::report()` emits for an
/// empty session (no document): `file=Untitled`, no contents. Feeding this to
/// the shared oracle is how a genuinely-empty session reaches the tree panel.
fn empty_session_oracle() -> String {
    "file=Untitled\ndirty=false\nhash=0\nsaved=\nbodies=0\nfeatures=0\n".to_string()
}

/// Seed the doc-panel oracle with `report` and step one frame so the tree
/// renders against it (the doc panel republishes the real report at the end of
/// every frame, so the seeded value is only visible on the frame it is set).
fn seed_oracle_and_step(harness: &mut Harness<'static, app::App>, report: String) {
    harness
        .ctx
        .data_mut(|d| d.insert_temp::<String>(egui::Id::unique(REPORT_KEY), report));
    harness.step();
}

/// The committed demo STEP imports to exactly one body and one feature
/// (verified independently of the app via the import hub), which is the truth
/// the doc panel publishes while that document is open.
#[test]
fn committed_demo_step_imports_to_one_body_and_one_feature() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("demos/editor-sketch-extrude/edpart.step");
    let bytes = std::fs::read(&path).expect("demo STEP present");
    let outcome =
        oep_import::import_bytes(oep_import::SourceKind::Step, &bytes).expect("demo STEP imports");
    let document = match outcome {
        oep_import::ImportOutcome::Imported { document, .. } => document,
        other => panic!("demo STEP must import, got {other:?}"),
    };
    assert_eq!(document.bodies.len(), 1, "demo doc has one body");
    assert_eq!(document.features.len(), 1, "demo doc has one feature");
}

/// No-document case: with the doc panel's empty-session oracle the tree keeps
/// the honest "No model open" line and fabricates nothing.
#[test]
fn tree_says_no_model_open_with_empty_session_oracle() {
    let mut harness = real_app_harness(); // settles with the demo doc already open
    seed_oracle_and_step(&mut harness, empty_session_oracle());

    let labels = tree_labels(&harness);
    let joined = labels.join("\n");
    assert!(
        joined.contains("No model open"),
        "no-doc tree must keep the honest placeholder, got:\n{joined}"
    );
    assert!(
        !labels
            .iter()
            .any(|l| l.contains("edpart.step") || l.contains("body")),
        "no document open, tree must not invent contents, got:\n{joined}"
    );
    assert!(
        !labels
            .iter()
            .any(|l| l.contains("Feature tree arrives in wave C")),
        "placeholder note is for the open-document case, got:\n{joined}"
    );
}

/// Document-open case: once a document is open, the tree names it, reports
/// what it actually contains, and shows the OPEN document's own rows - a real
/// tree, not a placeholder. The wave-C promise note is gone (UI-H5B bound the
/// tree to the live document).
#[test]
fn tree_names_open_document_with_truthful_counts_and_real_rows() {
    let mut harness = real_app_harness(); // demo doc auto-opened by UI-A7
    harness.run();

    let labels = tree_labels(&harness);
    let joined = labels.join("\n");

    assert!(
        joined.contains("edpart.step"),
        "tree must name the open document, got:\n{joined}"
    );
    assert!(
        joined.contains("1 body, 1 feature"),
        "tree must report the doc's truthful body/feature count, got:\n{joined}"
    );
    // The demo document's own rows are the tree's content now.
    for row in [
        "edpart (Part)",
        "step-shell-1 (Body)",
        "step-import (ImportStep)",
    ] {
        assert!(
            joined.contains(row),
            "tree must render the open document's live rows ({row}), got:\n{joined}"
        );
    }
    assert!(
        !joined.contains("Feature tree arrives in wave C"),
        "the wave-C placeholder is gone, got:\n{joined}"
    );
    assert!(
        !joined.contains("this part has no features yet"),
        "a document WITH features must not claim it has none, got:\n{joined}"
    );
    assert!(
        !joined.contains("No model open"),
        "with a document open the tree must not claim otherwise, got:\n{joined}"
    );
}

/// Document-open, genuinely empty: an open document with no part/body/feature
/// to show gets the honest empty-state line in the product's voice - not the
/// old wave-C promise. UI-H5B removed the placeholder because the tree is
/// bound to the live open document, so "nothing to show" is that document's
/// real state, never a promise about a future wave.
#[test]
fn tree_shows_honest_empty_state_when_open_document_has_no_features() {
    // A canonical document that genuinely has nothing (no parts, bodies or
    // features), seeded under the tree's own key as an already-open document.
    let empty = oep_import::Document::new("mm");
    let json = empty.to_json_pretty().expect("canonical seed JSON");
    let mut harness = seeded_tree_harness(&json);
    // The doc panel reports an open, empty document (a non-Untitled file name
    // with zero counts), so the header says a real document is open while the
    // tree has nothing beneath it to list.
    seed_oracle_and_step(
        &mut harness,
        "file=empty part\ndirty=false\nhash=0\nsaved=\nbodies=0\nfeatures=0\n".to_string(),
    );

    let labels = tree_labels(&harness);
    let joined = labels.join("\n");
    assert!(
        joined.contains("this part has no features yet"),
        "a genuinely-empty open document shows the honest empty state, got:\n{joined}"
    );
    assert!(
        !joined.contains("Feature tree arrives in wave C"),
        "the wave-C placeholder is gone, got:\n{joined}"
    );
}

/// Update-on-open case: the panel flips from "No model open" to naming the
/// document in the same running app, no restart - purely because it re-reads
/// the doc panel's per-frame oracle every frame.
#[test]
fn tree_updates_to_named_document_on_open_without_restart() {
    let mut harness = real_app_harness();

    // Frame A: feed the empty-session oracle; the tree honestly says so.
    seed_oracle_and_step(&mut harness, empty_session_oracle());
    let before = tree_labels(&harness).join("\n");
    assert!(before.contains("No model open"), "no-doc before: {before}");

    // Frame B: the doc panel republished the real (demo) report next frame;
    // the same harness, same app, no restart now names the document.
    harness.step();
    let after = tree_labels(&harness).join("\n");
    assert!(
        after.contains("edpart.step") && after.contains("1 body, 1 feature"),
        "tree must reflect the open document next frame, got:\n{after}"
    );
    assert!(
        !after.contains("No model open"),
        "placeholder must go once the document is named, got:\n{after}"
    );
}
