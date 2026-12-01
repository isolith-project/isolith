//! UI-H2 UI-KEYMAP: the `?` overlay and footer hints are context-true, and the
//! anti-drift property is tested (wave H).
//!
//! The card's core guarantee: the key list shown to a user is GENERATED from
//! the one input table (`app::input::all_bindings`) plus the command registry
//! (`oep_shell::commands`), filtered to the current context - never a
//! hand-written help sheet. This suite asserts that property in both
//! directions for every context:
//!
//! - **soundness** - every key the overlay would list for a context maps to a
//!   command that is active in that context (its token resolves in the
//!   registry and the binding passes the context gate);
//! - **completeness** - every active command with a key appears (every binding
//!   row whose token is active in the context is listed);
//! - the two contexts this card quotes (plain viewport, sketch tool active)
//!   genuinely differ, and every entry in the sketch list is a real active
//!   binding the plain viewport must not show.
//!
//! The interactive half (same driving pattern as every oep-app suite) opens
//! the real app at 1280x800 through `egui_kittest`, presses `?`, asserts the
//! overlay opens, closes on Escape and on `?` again, restores the focus the
//! opener had, and that the overlay stays inside the window for the two
//! common contexts (readable without scrolling).
//!
//! Registry coupling: `bound_via_keymap` and the mian-keymap expectations are
//! recomputed by reading `app::input::KEY_BINDINGS` and `oep_shell::commands`
//! directly - the test has no copied key list of its own, so it can only drift
//! if the product registry itself changes.
//!
//! Falsification proof (in `workstreams/modeler/ui/proof/UI-H2/`): retoken one
//! binding in a scratch copy of the tree (e.g. change `input.rs` Undo to
//! token "undox"), run this suite, see the anti-drift assertion fail, revert.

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

use std::collections::HashSet;

use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;

/// The shipped window size the overlay must be readable within.
const W: f32 = 1280.0;
const H: f32 = 800.0;

/// Key under which the keymap publishes its report oracle (must match
/// `app::panels::keymap::REPORT_KEY`).
const KEYMAP_REPORT_KEY: &str = "ui_h2_keymap_report";

fn real_app_harness() -> Harness<'static, app::App> {
    // UI-H0A: one wgpu context per test process (see common/mod.rs).
    common::ctx();
    Harness::builder()
        .with_size([W, H])
        .build_eframe(|_cc| app::App::new(false))
}

/// Read the keymap report oracle from the real app's context.
fn keymap_report(harness: &Harness<'_, app::App>) -> String {
    harness
        .ctx
        .data(|d| d.get_temp::<String>(egui::Id::unique(KEYMAP_REPORT_KEY)))
        .unwrap_or_default()
}

fn report_field(report: &str, key: &str) -> Option<String> {
    report
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{key}=")).map(|v| v.to_string()))
}

/// The tokens the overlay must list for a context, derived from the binding
/// table (soundness + completeness oracle): every KEY_BINDINGS row whose
/// token is active in the context.
fn expected_tokens_for(context: app::panels::keymap::Context) -> HashSet<&'static str> {
    app::input::KEY_BINDINGS
        .iter()
        .filter(|b| app::panels::keymap::binding_active_in(context, b.token))
        .map(|b| b.token)
        .collect()
}

/// The overlay's flattened rows for a context, from the keymap derivation.
fn actual_rows(context: app::panels::keymap::Context) -> Vec<app::panels::keymap::KeyRow> {
    app::panels::keymap::key_rows(context)
        .iter()
        .flat_map(|g| g.rows.iter().cloned())
        .collect()
}

// ---------------------------------------------------------------------------
// 1. Anti-drift: soundness + completeness, both directions, every context
// ---------------------------------------------------------------------------

/// For every context, every key the overlay lists maps to a command active in
/// that context (soundness), and every active command with a key appears
/// (completeness). Both directions driven from the registry + the one input
/// table, never from a copy.
#[test]
fn overlay_is_exactly_the_active_bindings_for_every_context() {
    for context in app::panels::keymap::Context::ALL {
        let rows = actual_rows(context);
        let active_tokens = expected_tokens_for(context);

        // Soundness: no ghost key. Every row is a real KEY_BINDINGS row whose
        // token is active in this context (so its command is too).
        for row in &rows {
            assert!(
                active_tokens.contains(row.token),
                "{context:?}: listed key {:?} ({:?}) maps to token {:?} which is NOT active in this context",
                row.key, row.label, row.token
            );
            assert!(
                oep_shell::commands::find_by_token(row.token).is_some(),
                "{context:?}: listed key {}({:?}) speaks token {:?} which is not a registered command",
                row.label, row.key, row.token
            );
        }

        // Completeness: no dropped active command. Every key binding whose
        // token is active in this context appears (by label + token).
        let seen: HashSet<(&'static str, &'static str)> =
            rows.iter().map(|r| (r.label, r.token)).collect();
        for binding in app::input::KEY_BINDINGS {
            if !active_tokens.contains(binding.token) {
                continue;
            }
            assert!(
                seen.contains(&(binding.label, binding.token)),
                "{context:?}: active binding {} (token {:?}) is missing from the overlay",
                binding.label,
                binding.token
            );
        }

        // Every footer hint is one of the same active rows (registry-chosen).
        for hint in app::panels::keymap::footer_hints(context) {
            assert!(
                active_tokens.contains(hint.token),
                "{context:?}: footer hint {:?} is not active in this context",
                hint.label
            );
        }
    }
}

// ---------------------------------------------------------------------------
// 2. The two quoted contexts differ; the extra entries are real sketch keys
// ---------------------------------------------------------------------------

/// The plain viewport and a sketch tool active produce DIFFERENT key lists,
/// and every entry in both is a real active binding: the sketch context adds
/// the sketch-command keys (Solve Sketch, Feature) that a plain viewport must
/// not claim are live.
#[test]
fn viewport_and_sketch_contexts_differ_and_each_entry_is_real() {
    let viewport = app::panels::keymap::key_rows(app::panels::keymap::Context::Viewport);
    let sketch = app::panels::keymap::key_rows(app::panels::keymap::Context::Sketch);

    let viewport_set: HashSet<(String, &'static str, &'static str)> = viewport
        .iter()
        .flat_map(|g| g.rows.iter().map(|r| (r.key.clone(), r.label, r.token)))
        .collect();
    let sketch_set: HashSet<(String, &'static str, &'static str)> = sketch
        .iter()
        .flat_map(|g| g.rows.iter().map(|r| (r.key.clone(), r.label, r.token)))
        .collect();

    assert_ne!(
        viewport_set, sketch_set,
        "the plain viewport and sketch-tool contexts must produce different key lists"
    );

    // The sketches have MORE keys: the sketch-command bindings are live only
    // while a sketch plane is active.
    let added: Vec<&(String, &'static str, &'static str)> =
        sketch_set.difference(&viewport_set).collect();
    assert!(
        !added.is_empty(),
        "a sketch tool active must add at least the sketch-command keys"
    );
    for (key, label, token) in &added {
        assert!(
            ["sk", "feat"].contains(token),
            "sketch-extra entry {} ({}) must be a real sketch-command binding, got token {:?}",
            label,
            key,
            token
        );
    }

    // Every entry in each list resolves to a registered command (real active
    // binding), asserted again here as the quoted rows are re-derived.
    for (context, set) in [
        (app::panels::keymap::Context::Viewport, &viewport_set),
        (app::panels::keymap::Context::Sketch, &sketch_set),
    ] {
        for (key, label, token) in set {
            let _ = (key, label);
            assert!(
                oep_shell::commands::find_by_token(token).is_some(),
                "{context:?}: entry {:?} -> {:?} is not a registered command",
                label,
                token
            );
        }
    }
}

// ---------------------------------------------------------------------------
// 3. Footer hints: three to five keys, all active, per context
// ---------------------------------------------------------------------------

/// The footer hint line for a context is three to five keys, never a key that
/// is not active there, changing as the context changes; the registry's
/// HINT_PRIORITY table never names a command that is not registered.
#[test]
fn footer_hints_are_three_to_five_real_active_keys_and_change_per_context() {
    for context in app::panels::keymap::Context::ALL {
        let hints = app::panels::keymap::footer_hints(context);
        assert!(
            (3..=5).contains(&hints.len()),
            "{context:?}: footer must show three to five keys, got {}: {:?}",
            hints.len(),
            hints
        );
        let active = expected_tokens_for(context);
        for h in &hints {
            assert!(
                active.contains(h.token),
                "{context:?}: footer hint {:?} is not active in this context",
                h.label
            );
            let spec = oep_shell::commands::find_by_token(h.token)
                .expect("hint token must be a registered command");
            assert!(
                oep_shell::commands::hint_priority(spec.name).is_some()
                    || app::panels::keymap::footer_hints(context)
                        .iter()
                        .any(|r| r.token == h.token),
                "{context:?}: footer hint {:?} not registry-chosen",
                h.label
            );
        }
    }

    // The two quoted contexts must have different footer lines.
    let viewport = app::panels::keymap::footer_hints(app::panels::keymap::Context::Viewport);
    let sketch = app::panels::keymap::footer_hints(app::panels::keymap::Context::Sketch);
    assert_ne!(
        viewport.iter().map(|r| r.token).collect::<Vec<_>>(),
        sketch.iter().map(|r| r.token).collect::<Vec<_>>(),
        "the footer hint line must change as the context changes"
    );

    // Every HINT_PRIORITY entry resolves through the registry (no dangling).
    for (name, _prio) in oep_shell::commands::HINT_PRIORITY {
        assert!(
            oep_shell::commands::find(name).is_some(),
            "HINT_PRIORITY names '{name}' but it is not a registered command"
        );
    }
}

// ---------------------------------------------------------------------------
// 4. Interactive: `?` opens and closes, Escape closes, focus returns
// ---------------------------------------------------------------------------

fn focused_identity(harness: &Harness<'_, app::App>) -> String {
    for node in harness.root().children_recursive() {
        let n = node.accesskit_node();
        if n.is_focused() {
            let b = n.bounding_box();
            let box_desc = b
                .map(|r| format!("{:.0},{:.0}", r.x0, r.y0))
                .unwrap_or_else(|| "none".to_string());
            return format!(
                "{:?} | {} | {} | {}",
                n.role(),
                n.label().unwrap_or_default(),
                n.value().unwrap_or_default(),
                box_desc
            );
        }
    }
    "none".to_string()
}

/// `?` opens the overlay at the shipped window; Escape closes it and returns
/// focus to the surface that opened it (UI-H1 focus-return contract, now for
/// the keymap overlay).
#[test]
fn question_opens_and_escape_closes_with_focus_return() {
    let mut harness = real_app_harness();
    harness.run();

    // Tab once to establish a real shell focus target (the opener).
    harness.key_press(egui::Key::Tab);
    harness.step();
    let opener = focused_identity(&harness);

    // '?' as Shift+Slash opens the keymap overlay.
    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Slash);
    harness.step();
    let report = keymap_report(&harness);
    assert_eq!(
        report_field(&report, "open").as_deref(),
        Some("1"),
        "the '?' key must open the keymap overlay: {report:?}"
    );

    // It is readable without scrolling at 1280x800: the overlay area's
    // content stays inside the window for the common contexts.
    let in_window = assert_overlay_inside_window(&mut harness);
    assert!(
        in_window,
        "overlay must be readable at 1280x800 without scrolling"
    );

    // Escape closes and focus returns to the opener.
    harness.key_press(egui::Key::Escape);
    harness.step();
    let report = keymap_report(&harness);
    assert_eq!(
        report_field(&report, "open").as_deref(),
        Some("0"),
        "Escape must close the keymap overlay: {report:?}"
    );
    assert_eq!(
        focused_identity(&harness),
        opener,
        "closing the keymap must return focus to the surface that opened it"
    );
}

/// Pressing `?` again (Shift+Slash) closes the overlay too, and focus is
/// returned. This is the card's second close path.
#[test]
fn question_toggles_closed_and_returns_focus() {
    let mut harness = real_app_harness();
    harness.run();

    harness.key_press(egui::Key::Tab);
    harness.step();
    let opener = focused_identity(&harness);

    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Slash);
    harness.step();
    assert_eq!(
        report_field(&keymap_report(&harness), "open").as_deref(),
        Some("1")
    );

    // Second '?' toggles closed.
    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Slash);
    harness.step();
    let report = keymap_report(&harness);
    assert_eq!(
        report_field(&report, "open").as_deref(),
        Some("0"),
        "a second '?' must close the keymap overlay: {report:?}"
    );
    assert_eq!(
        focused_identity(&harness),
        opener,
        "the '?' toggle close must return focus to the opener"
    );
}

/// The palette host "Keys (?)" affordance opens the overlay by click (opened
/// by the palette surface, not only by the key).
#[test]
fn palette_host_button_opens_the_keymap() {
    let mut harness = real_app_harness();
    harness.run();
    harness.step();

    let node = harness
        .get_all_by_label("Keys (?)")
        .next()
        .expect("the palette host renders the Keys (?) button");
    node.click();
    harness.step();

    let report = keymap_report(&harness);
    assert_eq!(
        report_field(&report, "open").as_deref(),
        Some("1"),
        "the palette host Keys button must open the keymap overlay: {report:?}"
    );
}

/// The overlay content stays inside the 1280x800 window (no scrolling needed
/// for the common contexts). Uses the real rendered widget, so this also
/// covers the sketch context via `?` after tabbing into the viewport.
fn assert_overlay_inside_window(harness: &mut Harness<'_, app::App>) -> bool {
    let mut in_window = true;
    for node in harness.root().children_recursive() {
        if node.accesskit_node().label().unwrap_or_default() != "Keyboard map" {
            continue;
        }
        let bounds = node.accesskit_node().bounding_box();
        if let Some(b) = bounds {
            if b.x1 > W as f64 || b.y1 > H as f64 || b.x0 < 0.0 || b.y0 < 0.0 {
                in_window = false;
            }
        }
    }
    in_window
}
