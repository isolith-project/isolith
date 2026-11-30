//! UI-H3 UI-TOOLBAR: the main toolbar persists, resets to the exact shipped
//! default, and removing a command never removes the command itself (wave H).
//!
//! The four measured acceptance legs:
//!
//! 1. **persistence** - the arrangement survives a "restart". The persisted
//!    settings content (the `toolbar.conf` text the app writes) is quoted
//!    before and after a fresh `App` build on the SAME config dir, and the two
//!    quotes are identical. The current in-app report oracle is also quoted so
//!    the arrangement a restart *shows* matches the bytes a restart *loads*.
//! 2. **reset** - customise to a known-non-default arrangement, reset, then
//!    serialise both the reset result and the freshly generated default and
//!    diff the two texts byte for byte. The persisted file after reset must
//!    equal the freshly generated default text too, so a drifted copy cannot
//!    hide in the file. `is_default=1` on the report oracle.
//! 3. **undo safety** - removing a command from the toolbar leaves it fully
//!    reachable: the command palette still finds it (`oep_shell::commands`
//!    registry search), the removal note names the command and the surface it
//!    stays reachable from, and the report shows it gone from the toolbar
//!    only.
//! 4. **interactive** - the real app at the shipped window: the toolbar row
//!    renders in the top strip, Customise opens the overlay, adding a command
//!    grows the arrangement, the note appears, and Reset returns the report to
//!    the default state.
//!
//! The anti-drift half (asserted here, falsified separately): the shipped
//! default is ONE definition (`panels::toolbar::DEFAULT_TOOLBAR`); a fresh
//! profile and Reset both derive from it, so the test compares bytes, never an
//! eyeballed screenshot.
//!
//! UI-H0A: every harness build calls `common::ctx()` for the single-wgpu-
//! context-per-process rule (see tests/common/mod.rs).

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

/// The shipped window size.
const W: f32 = 1280.0;
const H: f32 = 800.0;

/// Key under which the toolbar publishes its report oracle (must match
/// `app::panels::toolbar::REPORT_KEY`).
const TOOLBAR_REPORT_KEY: &str = "ui_h3_toolbar_report";

/// The accesskit tree lags one frame behind the overlay's first draw (the
/// frame that toggles `customizing` publishes the report oracle; the Area's
/// nodes appear on the NEXT frame). Every interaction in this suite spins
/// enough steps for the tree to catch up. This matches how the keymap overlay
/// tests settle after opening the overlay.
fn settle(harness: &mut Harness<'_, app::App>, steps: usize) {
    for _ in 0..steps {
        harness.step();
    }
}

/// A throwaway config dir is REQUIRED here: UI-H3 persists toolbar.conf into
/// the config directory, and no test may touch a real home. Each harness build
/// points `ISOLITH_CONFIG_DIR` at a per-test dir (so a "restart" is a second
/// app on the same dir).
fn scratch_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "isolith-toolbar-test-{}-{tag}-{}",
        std::process::id(),
        std::thread::current().name().unwrap_or("test")
    ));
    std::fs::create_dir_all(&dir).expect("create scratch config dir");
    dir
}

/// Build a real-app harness at the shipped size with ISOLITH_CONFIG_DIR set to
/// `config_dir` (the same way the layout restart test sets it). The returned
/// guard must stay alive as long as the harness: `strip` resolves the config
/// dir at FRAME time (like `config::layout_path`), so restoring the env right
/// after the build would make the running app resolve a different config dir
/// (or none, with the env unset). The layout test does the same with its
/// `EnvGuard` held across the whole test body.
fn app_harness(config_dir: &std::path::Path) -> (Harness<'static, app::App>, EnvGuard) {
    // UI-H0A: one wgpu context per test process.
    common::ctx();
    let guard = EnvGuard::set("ISOLITH_CONFIG_DIR", config_dir);
    let harness = Harness::builder()
        .with_size([W, H])
        .build_eframe(|_cc| app::App::new(false));
    (harness, guard)
}

/// Read the toolbar report oracle from the real app's context.
fn toolbar_report(harness: &Harness<'_, app::App>) -> String {
    harness
        .ctx
        .data(|d| d.get_temp::<String>(egui::Id::unique(TOOLBAR_REPORT_KEY)))
        .unwrap_or_default()
}

fn report_field(report: &str, key: &str) -> Option<String> {
    report
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{key}=")).map(|v| v.to_string()))
}

/// Find the toolbar's Customise control (the real rendered widget).
fn customise_button<'a>(harness: &'a mut Harness<'_, app::App>) -> egui_kittest::Node<'a> {
    harness
        .get_all_by_label("Customise")
        .next()
        .expect("the toolbar row renders a Customise control")
}

/// Find a command's uniquely-labelled Remove control in the customise overlay.
fn remove_button<'a>(harness: &'a mut Harness<'_, app::App>, name: &str) -> egui_kittest::Node<'a> {
    let expected = format!("Remove {name}");
    harness
        .root()
        .children_recursive()
        .find(|n| n.accesskit_node().label().unwrap_or_default() == expected)
        .unwrap_or_else(|| panic!("customise overlay must render 'Remove {name}'"))
}

// ---------------------------------------------------------------------------
// 1. Persistence: the arrangement survives a restart, byte for byte
// ---------------------------------------------------------------------------

/// The persisted settings content is quoted BEFORE and AFTER a restart (a
/// second `App` on the same config dir). Both quotes are byte-identical and
/// the report oracle the restarted app shows agrees with the persisted bytes.
/// This is the card's "quote the persisted settings content before and after a
/// restart proving the arrangement survived".
#[test]
fn arrangement_survives_restart_and_is_quoted() {
    let dir = scratch_dir("restart");

    // App 1: launch, customise (remove the first default command) so the
    // persisted bytes are NOT the default - the point is that a real
    // customisation rides the restart.
    let (mut h1, g1) = app_harness(&dir);
    h1.run();
    h1.step();

    // The freshly launched toolbar is the shipped default.
    let boot_report = toolbar_report(&h1);
    assert_eq!(
        report_field(&boot_report, "is_default").as_deref(),
        Some("1"),
        "a fresh profile must boot as the shipped default"
    );

    // Customise: remove the first command via the real UI.
    let remove_me = app::panels::toolbar::default_arrangement()
        .first()
        .expect("the shipped default is non-empty")
        .clone();
    {
        let node = customise_button(&mut h1);
        node.click();
        settle(&mut h1, 2);
    }
    {
        let rem = remove_button(&mut h1, &remove_me);
        rem.click();
        settle(&mut h1, 2);
    }

    let before_report = toolbar_report(&h1);
    assert_ne!(
        report_field(&before_report, "is_default").as_deref(),
        Some("1"),
        "fixture: the customised arrangement must not be the default"
    );

    // The bytes the app just wrote to disk (exactly what a restart reads).
    let before_bytes = std::fs::read_to_string(dir.join("toolbar.conf"))
        .expect("customisation must persist toolbar.conf");
    assert!(
        before_bytes.starts_with("commands=") && !before_bytes.trim().is_empty(),
        "persisted content must be a non-empty commands= record: {before_bytes:?}"
    );

    // Restart: a second app, same config dir (the "restart"). The first
    // guard must go before the second app builds, or the env lock deadlocks.
    drop(h1);
    drop(g1);
    let (mut h2, _g2) = app_harness(&dir);
    h2.run();
    h2.step();

    let after_bytes = std::fs::read_to_string(dir.join("toolbar.conf"))
        .expect("toolbar.conf must still exist after the restart");

    // Quoted for the proof: before == after, byte for byte.
    assert_eq!(
        before_bytes, after_bytes,
        "restart must not rewrite or lose the persisted toolbar arrangement"
    );

    let after_report = toolbar_report(&h2);
    assert_eq!(
        report_field(&after_report, "commands").as_deref(),
        Some(before_bytes.trim_start_matches("commands=").trim_end()),
        "the restarted app's live arrangement must equal the persisted bytes"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// 2. Reset: customise, reset, diff the reset against the fresh default bytes
// ---------------------------------------------------------------------------

/// Customise to a known-non-default arrangement, Reset, then serialise BOTH
/// the reset result and the freshly generated default and assert they are
/// byte-identical. The persisted file after reset must equal the freshly
/// generated default text too. This is the card's reset leg, done by
/// serialising and diffing, never by eyeballing a screenshot.
#[test]
fn reset_restores_the_shipped_default_byte_for_byte() {
    let dir = scratch_dir("reset");
    let (mut harness, _guard) = app_harness(&dir);
    harness.run();
    harness.step();

    // Open Customise, remove the LAST default command (so the arrangement is
    // known-non-default), then click Reset to shipped default.
    {
        let node = customise_button(&mut harness);
        node.click();
        settle(&mut harness, 2);
    }
    let report = toolbar_report(&harness);
    assert_eq!(
        report_field(&report, "customizing").as_deref(),
        Some("1"),
        "Customise must open the overlay"
    );

    // Remove one command so the arrangement is non-default.
    let default_commands = app::panels::toolbar::default_arrangement();
    let target = default_commands
        .last()
        .expect("the shipped default is non-empty")
        .clone();
    {
        let rem = remove_button(&mut harness, &target);
        rem.click();
        settle(&mut harness, 2);
    }

    let after_remove_report = toolbar_report(&harness);
    assert!(
        !report_field(&after_remove_report, "commands")
            .unwrap_or_default()
            .split(',')
            .any(|c| c == target),
        "removing the last default command must make the arrangement non-default"
    );
    assert!(
        report_field(&after_remove_report, "note")
            .unwrap_or_default()
            .contains("reachable from the command palette"),
        "the removal note must name the surface the command stays reachable from"
    );

    // Reset.
    {
        let node = harness
            .get_all_by_label("Reset to shipped default")
            .next()
            .expect("the customise overlay renders Reset to shipped default");
        node.click();
        settle(&mut harness, 2);
    }

    // Serialise the reset result (the live arrangement) and the freshly
    // generated default, and diff the bytes.
    let reset_report = toolbar_report(&harness);
    let reset_arrangement = report_field(&reset_report, "commands").unwrap_or_default();
    let reset_text = format!("commands={reset_arrangement}\n");
    let fresh_text = app::panels::toolbar::default_serialized();

    assert_eq!(
        reset_text, fresh_text,
        "reset result must equal the freshly generated default byte for byte\n\
         reset  : {reset_text:?}\n\
         default: {fresh_text:?}"
    );

    // And the persisted file itself must equal the freshly generated default.
    let persisted = std::fs::read_to_string(dir.join("toolbar.conf"))
        .expect("reset must persist the default to toolbar.conf");
    assert_eq!(
        persisted, fresh_text,
        "the persisted file after reset must be the freshly generated default, byte for byte"
    );

    assert_eq!(
        report_field(&reset_report, "is_default").as_deref(),
        Some("1"),
        "after reset the report must mark the arrangement as the default"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// 3. Undo safety: removing a command from the toolbar leaves it reachable
// ---------------------------------------------------------------------------

/// Removing a command from the toolbar NEVER removes the command itself: the
/// registry still lists it, the palette search still finds it, and the removal
/// note says so plainly (the command stays reachable from the command palette
/// and any menu). This is the card's undo-safety leg, quoting the palette
/// finding the command after removal.
#[test]
fn removing_a_command_leaves_it_reachable_from_the_palette() {
    let dir = scratch_dir("reachable");
    let (mut harness, _guard) = app_harness(&dir);
    harness.run();
    harness.step();

    let default_commands = app::panels::toolbar::default_arrangement();
    let target = default_commands
        .first()
        .expect("the shipped default is non-empty")
        .clone();

    // Remove the first command through the real UI.
    {
        let node = customise_button(&mut harness);
        node.click();
        settle(&mut harness, 2);
    }
    {
        let rem = remove_button(&mut harness, &target);
        rem.click();
        settle(&mut harness, 2);
    }

    let report = toolbar_report(&harness);
    assert!(
        !report_field(&report, "commands")
            .unwrap_or_default()
            .split(',')
            .any(|c| c == target),
        "the command must be gone from the toolbar"
    );

    // The note says the command itself is unchanged and where it stays
    // reachable from.
    let note = report_field(&report, "note").unwrap_or_default();
    assert!(
        note.contains(&target) && note.contains("reachable from the command palette"),
        "removal note must name the command and the surface it stays reachable from: {note}"
    );

    // The command is STILL a registered command.
    assert!(
        oep_shell::commands::find(&target).is_some(),
        "removing from the toolbar must not remove the command from the registry"
    );

    // THE PALETTE still finds it - quote the search that a palette user would
    // type and that the palette renders (UI-A6: the palette renders ONLY
    // through `oep_shell::commands::search`, never a fork). Both the whole
    // index and a filtered query list the removed command.
    let whole_index = oep_shell::commands::search("");
    assert!(
        whole_index.iter().any(|spec| spec.name == target),
        "the palette's full index must still list the removed command {target:?}"
    );
    assert!(
        whole_index
            .iter()
            .find(|spec| spec.name == target)
            .is_some_and(|spec| !spec.usage.trim().is_empty()),
        "the removed command must still carry a palette path (usage line)"
    );
    let filtered = oep_shell::commands::search(&target);
    assert!(
        filtered.iter().any(|spec| spec.name == target),
        "palette filter '{target}' must still find the removed command"
    );

    // And the REAL app's palette lists it too: open the palette (Ctrl+K),
    // type the command's token into the focused filter, and assert a row
    // naming the command is present in the rendered palette overlay.
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    settle(&mut harness, 2);
    let token = oep_shell::commands::find(&target)
        .expect("registered command")
        .token
        .to_string();
    // The palette filter field is focused on open; egui delivers typed text
    // through Event::Text, which the kittest harness reaches via the event
    // channel. The first four token chars are enough - the palette filters
    // name/token/usage/summary.
    for ch in token.chars().take(4) {
        if ch.is_ascii_alphanumeric() {
            harness.event(egui::Event::Text(format!("{ch}")));
            settle(&mut harness, 1);
        }
    }
    settle(&mut harness, 1);
    // The palette overlay now lists rows whose label contains the target
    // command name (rows render "name | usage").
    let palette_rows: Vec<String> = harness
        .root()
        .children_recursive()
        .filter_map(|n| {
            let node = n.accesskit_node();
            let label = node.label().unwrap_or_default();
            let value = node.value().unwrap_or_default();
            let text = format!("{label} {value}");
            if text.contains(&target) {
                Some(text)
            } else {
                None
            }
        })
        .collect();
    assert!(
        !palette_rows.is_empty(),
        "the real palette overlay must render a row naming the removed command {target:?}"
    );

    harness.key_press(egui::Key::Escape);
    settle(&mut harness, 1);

    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// 4. Interactive: the toolbar row renders, Customise opens, Add grows it
// ---------------------------------------------------------------------------

/// The real app renders the toolbar in the top strip: the default command
/// buttons are present (their report oracle lists the live arrangement), the
/// Customise control opens the edit overlay, and adding a registered command
/// grows the arrangement with a note naming it.
#[test]
fn toolbar_renders_and_customise_adds_a_command() {
    let dir = scratch_dir("interactive");
    let (mut harness, _guard) = app_harness(&dir);
    harness.run();
    harness.step();

    // The default toolbar row is visible: every default command is in the live
    // arrangement (the report oracle is the ground truth for what is on the
    // toolbar).
    let default_commands = app::panels::toolbar::default_arrangement();
    for name in &default_commands {
        let report = toolbar_report(&harness);
        assert!(
            report_field(&report, "commands")
                .unwrap_or_default()
                .split(',')
                .any(|c| c == name),
            "default command {name:?} must be on the freshly launched toolbar"
        );
    }

    // Open Customise.
    {
        let node = customise_button(&mut harness);
        node.click();
        settle(&mut harness, 2);
    }
    assert_eq!(
        report_field(&toolbar_report(&harness), "customizing").as_deref(),
        Some("1")
    );

    // Add a registered command that is not already present: pick the first
    // registry command absent from the arrangement and click its add button.
    let live = report_field(&toolbar_report(&harness), "commands").unwrap_or_default();
    let live_names: Vec<&str> = live.split(',').filter(|s| !s.is_empty()).collect();
    let to_add = oep_shell::commands::commands()
        .iter()
        .find(|spec| !live_names.contains(&spec.name))
        .expect("the registry has more commands than the default toolbar");
    let to_add = to_add.name.to_string();
    let add_nodes = harness.get_all_by_label(&to_add).collect::<Vec<_>>();
    assert!(
        !add_nodes.is_empty(),
        "the customise overlay must offer every not-present command to add ({to_add})"
    );
    add_nodes[0].click();
    settle(&mut harness, 2);

    let report = toolbar_report(&harness);
    assert!(
        report_field(&report, "commands")
            .unwrap_or_default()
            .split(',')
            .any(|c| c == to_add),
        "adding {to_add} must grow the toolbar arrangement"
    );
    assert!(
        report_field(&report, "note")
            .unwrap_or_default()
            .contains(&to_add),
        "the add must produce a note naming the added command"
    );

    // Done closes the overlay and the toolbar keeps the added command.
    {
        let node = harness
            .get_all_by_label("Done")
            .next()
            .expect("the customise overlay's toggle reads Done while open");
        node.click();
        settle(&mut harness, 2);
    }
    assert_eq!(
        report_field(&toolbar_report(&harness), "customizing").as_deref(),
        Some("0")
    );

    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// 5. Structural anti-drift: one default definition, only registered commands
// ---------------------------------------------------------------------------

/// The shipped default is one single definition and every entry is a
/// registered command. `DEFAULT_TOOLBAR` is the ONLY arrangement list in the
/// product: the settings layer stores only what the user changed and an empty
/// stored arrangement resolves back to this definition, so there can never be
/// a second, drifting copy.
#[test]
fn default_is_one_definition_of_only_registered_commands() {
    // Every default entry is a registered command (a hand-edited default that
    // names a non-registered command would fail here - see the falsification).
    let fresh = app::panels::toolbar::default_arrangement();
    assert!(
        !fresh.is_empty(),
        "the shipped default toolbar is non-empty"
    );
    for name in &fresh {
        assert!(
            oep_shell::commands::find(name).is_some(),
            "default toolbar entry {name:?} must be a registered command"
        );
    }

    // A fresh profile (no file) resolves to the shipped default and serialises
    // to exactly `default_serialized`.
    let dir = scratch_dir("default_definition");
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let (mut harness, _guard) = app_harness(&dir);
    harness.run();
    harness.step();
    let report = toolbar_report(&harness);
    let live = report_field(&report, "commands").unwrap_or_default();
    let fresh_text = app::panels::toolbar::default_serialized();
    assert_eq!(
        format!("commands={live}\n"),
        fresh_text,
        "a fresh profile must start with exactly the shipped default bytes"
    );
    assert!(
        !std::path::Path::new(&dir.join("toolbar.conf")).exists(),
        "a fresh profile must NOT write toolbar.conf (the default is derived, never persisted)"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// Env guard
// ---------------------------------------------------------------------------

/// A cheap mutex-protected env var set/restore so parallel tests in this
/// binary cannot race on `ISOLITH_CONFIG_DIR` (the same pattern the layout
/// test uses, UI-H0B-style). The lock IS held for the whole guard lifetime:
/// App::new reads the config dir synchronously, so a momentary set_var would
/// let another test's set_var slip in between and make this app resolve the
/// wrong dir.
struct EnvGuard {
    key: &'static str,
    previous: Option<std::ffi::OsString>,
    _lock: std::sync::MutexGuard<'static, ()>,
}

impl EnvGuard {
    fn set(key: &'static str, value: &std::path::Path) -> Self {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let lock = LOCK.lock().unwrap();
        let previous = std::env::var_os(key);
        std::env::set_var(key, value);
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
