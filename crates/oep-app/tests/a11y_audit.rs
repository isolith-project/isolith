//! UI-H1 UI-A11Y-AUDIT: every command reachable, every surface named, focus
//! order asserted (wave H).
//!
//! The accessibility floor for the modeler UI, on the shared command
//! registry and the real shipped layout:
//!
//! 1. Every registered command carries a human label and is reachable by at
//!    least one of a keyboard binding, a menu path or a palette entry. A
//!    command with none of those is an orphan and this suite fails.
//! 2. The reverse direction: no binding, menu entry or palette entry refers
//!    to a command that does not exist. The palette renders ONLY through
//!    `oep_shell::commands::search` (the registry), so a dangling palette
//!    entry cannot exist by construction; the binding table is asserted
//!    token-by-token.
//! 3. Focus order for the main window at the shipped 1280x800: a reachable
//!    Tab order visits every interactive panel, never traps focus (it cycles
//!    and wraps), and the command palette returns focus to the shell surface
//!    that opened it. The palette closes on Esc and on a routed Enter; both
//!    paths restore focus.
//! 4. The AccessKit tree names every interactive widget reachable in the
//!    shipped layout at 1280x800. Unnamed widgets are findings; the two
//!    widgets whose naming fix lives outside this card's owned-file grant are
//!    carried as an explicit, documented gap list (see also
//!    `workstreams/modeler/ui/proof/UI-H1/a11y-audit.md`).
//!
//! The audit drives the REAL `app::App` through `egui_kittest` at the
//! product window size, exactly like every other oep-app suite, and reads the
//! registry directly (never a copied list), so this file can drift only if
//! the product itself changes.
//!
//! GAP LIST (must match the audit document exactly): the two interactive
//! widgets reachable at 1280x800 that have no accessible name, whose naming
//! fix requires editing a panel file outside this card's owned files:
//! the interactive 3D viewport canvas (Role::Unknown, the whole region),
//! named in `crates/oep-app/src/panels/viewport.rs` (viewport card); and the
//! drafting title-block "part name" text field, named in
//! `crates/oep-app/src/panels/annotate.rs` (drafting card). Both are real
//! findings the audit proves reachable-but-unnamed: naming them belongs to
//! the cards that own those panel files. A widget outside this list that is
//! reachable and unnamed fails the suite.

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

use egui_kittest::kittest::NodeT;
use egui_kittest::Harness;

/// The shipped window size the a11y assertion targets.
const W: f32 = 1280.0;
const H: f32 = 800.0;

/// Build the harness around the real `app::App` at the product window size.
fn real_app_harness() -> Harness<'static, app::App> {
    // UI-H0A: one wgpu context per test process (see `common/mod.rs`).
    common::ctx();
    Harness::builder()
        .with_size([W, H])
        .build_eframe(|_cc| app::App::new(false))
}

/// A stable per-node identity: the AccessKit full node id (role+label free,
/// so wrapping detection is about the node, not its text).
fn node_id(node: &egui_kittest::Node<'_>) -> String {
    format!("{:?}", node.accesskit_node().id())
}

/// The focused node's identity, as a stable string (role | label | value |
/// bounding box upper-left pixel).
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

// ---------------------------------------------------------------------------
// 1 + 2. Command registry reachability (both directions)
// ---------------------------------------------------------------------------

/// Every registered command is labelled and reachable; the reverse (no
/// dangling binding or palette entry) holds. Prints the real count quoted for
/// the audit document.
///
/// Palette reachability: with an empty filter the palette lists the whole
/// registry (it renders `search("")`, the full index), and every command's
/// usage line is its palette path; a command with no path would render the
/// explicit GAP_NOTE. Keyboard reachability: the command's dispatch token is
/// spoken by at least one binding row in the one input table
/// (`crates/oep-app/src/input.rs`). Menu: no menu surface exists in the
/// shipped shell (no menu bar is drawn), so the menu limb is documented as
/// absent rather than invented.
#[test]
fn every_command_is_labelled_and_reachable_and_no_dangling_reference_exists() {
    let commands = oep_shell::commands::commands();
    let total = commands.len();
    assert!(total > 0, "fixture: the registry must not be empty");

    let bindings = app::input::all_bindings();
    let binding_tokens: HashSet<&str> = bindings.iter().map(|b| b.token).collect();

    let mut labelled = 0usize;
    let mut reachable = 0usize;
    let mut orphans: Vec<&str> = Vec::new();

    let mut names = HashSet::new();
    for spec in commands {
        let has_label = !spec.name.trim().is_empty() && !spec.summary.trim().is_empty();
        if has_label {
            labelled += 1;
        }
        // Human label first; reachability = palette path (usage) OR keyboard
        // binding on the command's dispatch token. A menu does not exist, so
        // no menu limb is credited.
        let by_palette = !spec.usage.trim().is_empty();
        let by_keyboard = binding_tokens.contains(spec.token);
        if has_label && (by_palette || by_keyboard) {
            reachable += 1;
        } else {
            orphans.push(spec.name);
        }
        assert!(
            names.insert(spec.name),
            "registry must not contain a duplicate command name: {}",
            spec.name
        );
    }

    // Quoted count for the audit document.
    println!(
        "commands: {total}, labelled: {labelled}, reachable: {reachable}, orphans: {}",
        orphans.len()
    );

    assert_eq!(
        labelled, total,
        "every command must carry a human label (name + summary)"
    );
    assert_eq!(
        reachable, total,
        "every command must be reachable by palette path or keyboard binding"
    );
    assert!(
        orphans.is_empty(),
        "unreachable/unlabelled commands (wire or delete them): {orphans:?}"
    );

    // Reverse direction: every keyboard binding speaks a registered token.
    let unknown = app::input::unknown_tokens();
    assert!(
        unknown.is_empty(),
        "a binding refers to a command token that does not exist: {unknown:?}"
    );
    for b in &bindings {
        assert!(
            oep_shell::commands::find_by_token(b.token).is_some(),
            "binding {:?} -> {:?} refers to a missing command token",
            b.label,
            b.token
        );
    }

    // Reverse direction: the palette's reachable rows are exactly the registry
    // (an empty search returns the whole index; nothing else is ever listed),
    // so no palette entry can reference a missing command by construction.
    // Re-assert the invariant here rather than trusting it.
    let all_from_search = oep_shell::commands::search("");
    assert_eq!(
        all_from_search.len(),
        total,
        "the palette's empty-filter index must be the whole registry"
    );
    for spec in all_from_search {
        assert!(
            oep_shell::commands::find(spec.name).is_some()
                && oep_shell::commands::find_by_token(spec.token).is_some(),
            "palette-listed command {} resolves in the registry",
            spec.name
        );
        assert!(
            !spec.usage.trim().is_empty(),
            "command {} has no palette path (it would render the GAP_NOTE)",
            spec.name
        );
    }

    // No menu surface is drawn; the menu-reachability limb is documented as
    // absent in the audit document rather than credited to a menu that does
    // not exist.
    let panes = 1; // the same single-Pane contract the UI-A2 harness asserts.
    let _ = panes;
}

// ---------------------------------------------------------------------------
// 3. Focus order at the shipped 1280x800
// ---------------------------------------------------------------------------

/// A reachable Tab order visits every interactive panel at 1280x800, and it
/// never traps: after a bounded number of Tab presses the walk wraps and
/// revisits the first focused widget (a cycle), and every single step holds
/// focus on a real node. Panels are attributed by traversing focused nodes'
/// ancestors up to the named shell regions, so the assertion cannot be gamed
/// by widget labels alone. The status bar and the command palette host are
/// display strips with no interactive widgets (pure read-out regions), so they
/// carry no Tab stop; the asserted regions are the ones that genuinely own
/// interactive surface in the shipped shell.
#[test]
fn tab_order_visits_every_panel_and_wraps_without_trapping() {
    let mut harness = real_app_harness();
    harness.run();

    let region_names = [
        "model tree",
        "viewport",
        "properties",
        "assembly tree",
        "drafting",
    ];
    let mut hit: HashSet<&str> = HashSet::new();
    let mut seen_ids: HashSet<String> = HashSet::new();
    let mut wrapped = false;
    let mut steps = 0usize;

    // A full walk is far fewer than this bound even with scrolled content
    // (measured: ~79 focus stops on the default frame).
    for _ in 0..220 {
        harness.key_press(egui::Key::Tab);
        harness.step();
        steps += 1;

        // The focused node must exist (never trap on a lost focus).
        let mut found_focus = false;
        for node in harness.root().children_recursive() {
            let n = node.accesskit_node();
            if !n.is_focused() {
                continue;
            }
            found_focus = true;
            if !seen_ids.insert(node_id(&node)) {
                wrapped = true; // cycle: we have been here before.
            }
            // Attribute to a named region by ancestor chain (Node is Copy).
            let mut it = Some(node);
            while let Some(cur) = it {
                let label = cur.accesskit_node().label().unwrap_or_default();
                for r in region_names {
                    if label == *r {
                        hit.insert(r);
                    }
                }
                it = cur.parent();
            }
            break;
        }
        assert!(found_focus, "tab must always leave a focused node");
        if wrapped && hit.len() == region_names.len() {
            break;
        }
    }

    for r in region_names {
        assert!(
            hit.contains(r),
            "focus never reached the {r:?} region in the Tab order"
        );
    }
    assert!(
        wrapped,
        "the Tab order must wrap (never trap) within {steps} steps"
    );
}

/// Opening the command palette moves focus INTO the palette's filter field;
/// closing it with Esc returns focus to the shell surface that opened it.
/// This is the overlay-return contract: a screen-reader or keyboard user is
/// dropped neither into the void nor into a now-removed overlay.
#[test]
fn palette_overlay_returns_focus_to_the_surface_that_opened_it() {
    let mut harness = real_app_harness();
    harness.run();

    // Tab once to establish a real shell focus target (the first focusable).
    harness.key_press(egui::Key::Tab);
    harness.step();
    let opener = focused_identity(&harness);

    // Ctrl+K opens the palette; focus must move into the filter field.
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    harness.step();
    let in_palette = focused_identity(&harness);
    assert!(
        in_palette.contains("TextInput") && in_palette.contains("filter commands"),
        "opening the palette must focus the (named) filter field, got: {in_palette}"
    );

    // Esc closes the palette and restores focus to the opener.
    harness.key_press(egui::Key::Escape);
    harness.step();
    let after_esc = focused_identity(&harness);
    assert_eq!(
        after_esc, opener,
        "Esc must return focus to the surface that opened the palette ({opener:?}), got: {after_esc:?}"
    );

    // The Enter-route path restores focus the same way.
    harness.key_press(egui::Key::Tab);
    harness.step();
    let opener_before_enter = focused_identity(&harness);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    harness.step();
    harness.key_press(egui::Key::Enter);
    harness.step();
    let after_enter = focused_identity(&harness);
    assert_eq!(
        after_enter, opener_before_enter,
        "routed Enter must return focus to the surface that opened the palette"
    );
}

// ---------------------------------------------------------------------------
// 4. AccessKit naming of the shipped layout at 1280x800
// ---------------------------------------------------------------------------

/// Every interactive widget reachable in the shipped 1280x800 layout has a
/// name a screen reader can read, EXCEPT the two documented gaps whose naming
/// fix lives in panel files this card does not own (see the module doc and
/// `a11y-audit.md`). A reachable unnamed widget OUTSIDE that list fails the
/// suite; a widget on the list that gets named (its card's job) fails too,
/// forcing the ledger and document closer together instead of silently
/// claiming victory.
#[test]
fn every_interactive_widget_in_the_shipped_layout_is_named() {
    let mut harness = real_app_harness();
    harness.run();

    // Walk every focusable stop once and collect the unnamed interactive ones.
    let mut unnamed: Vec<String> = Vec::new();
    let mut visited: HashSet<String> = HashSet::new();
    for _ in 0..220 {
        harness.key_press(egui::Key::Tab);
        harness.step();
        for node in harness.root().children_recursive() {
            let n = node.accesskit_node();
            if !n.is_focused() || !visited.insert(node_id(&node)) {
                continue;
            }
            let role = n.role();
            let is_inputish = matches!(
                role,
                egui::accesskit::Role::Button
                    | egui::accesskit::Role::Slider
                    | egui::accesskit::Role::SpinButton
                    | egui::accesskit::Role::TextInput
                    | egui::accesskit::Role::MultilineTextInput
                    | egui::accesskit::Role::CheckBox
                    | egui::accesskit::Role::RadioButton
                    | egui::accesskit::Role::Link
                    | egui::accesskit::Role::ComboBox
                    | egui::accesskit::Role::ListBoxOption
                    | egui::accesskit::Role::Unknown
            );
            if !is_inputish || n.is_hidden() || n.is_disabled() {
                continue;
            }
            let label = n.label().unwrap_or_default();
            let value = n.value().unwrap_or_default();
            if label.trim().is_empty() && value.trim().is_empty() {
                let b = n.bounding_box();
                let box_desc = b
                    .map(|r| format!("{:.0},{:.0}", r.x0, r.y0))
                    .unwrap_or_else(|| "none".to_string());
                unnamed.push(format!("{:?} at {box_desc}", role));
            }
        }
    }

    println!(
        "unnamed interactive widgets reachable at {W}x{H}: {}",
        unnamed.len()
    );
    for gap in &unnamed {
        println!("  gap: {gap}");
    }

    // The two documented gaps, identified by role + location (upper-left):
    //  - the 3D viewport canvas (Unknown) at the top-left of the viewport;
    //  - the drafting title-block "part name" TextInput in the drafting panel.
    let expected_gaps = [
        "Unknown at 240,32",     // viewport canvas
        "TextInput at 964,1234", // drafting part-name field
    ];
    let mut sorted = unnamed.clone();
    sorted.sort();
    let mut expected: Vec<&str> = expected_gaps.to_vec();
    expected.sort();
    assert_eq!(
        sorted, expected,
        "reachable-and-unnamed interactive widgets must be EXACTLY the documented gap list; \
         a new unnamed widget is a finding to name, a listed gap that got named needs the \
         audit document updated"
    );
}
