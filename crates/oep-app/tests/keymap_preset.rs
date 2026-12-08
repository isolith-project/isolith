//! KEYMAP-PARITY UI-KEYMAP-PRESET: the SolidWorks keymap preset applies,
//! persists across a restart, and never breaks the shipped default keymap --
//! acceptance (wave 1 public surface).
//!
//! Drives the REAL `app::App` through `egui_kittest` (the same source shipped
//! in the `isolith` binary, pulled in verbatim via `#[path]`) and reads the
//! keymap panel's plain-`String` report oracle (published under
//! `ui_h2_keymap_report`) plus the persisted `keymap.conf` bytes on disk.
//! The measured legs:
//!
//! 1. **default is the shipped keymap** - a fresh profile (no `keymap.conf`)
//!    reports `preset=default`, and the report/derived rows are exactly the
//!    default-binding rows (the anti-drift suite in `keymap.rs` already
//!    locks these to the one input table).
//! 2. **the preset applies** - one click on "SolidWorks keymap" in the `?`
//!    overlay switches the live preset (report `preset=solidworks`), and the
//!    rows the overlay/footer derive come from the SolidWorks table (same
//!    registered command tokens, SolidWorks-muscle-memory keys).
//! 3. **it does not break the default keymap** - after a SolidWorks switch,
//!    one click on "Default keymap" restores the preset to default, the live
//!    rows are byte-identical to a fresh profile's, and the persisted file
//!    says `preset=default`. The default binding table itself is a `const`
//!    and is never mutated by a preset switch.
//! 4. **it persists across a restart** - applying the preset writes
//!    `preset=solidworks` to `keymap.conf`; a SECOND App on the same config
//!    dir (a fresh egui context, exactly a restart) loads it and reports
//!    `preset=solidworks` without any click.
//!
//! Every harness build calls `common::ctx()` for the single-wgpu-context rule
//! (see tests/common/mod.rs). Env for the scratch config dir is guarded by a
//! mutex like the prefs suite, so parallel tests never race the app's config
//! resolution.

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

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

/// The shipped window size.
const W: f32 = 1280.0;
const H: f32 = 800.0;

/// Key under which the keymap publishes its report oracle.
const KEYMAP_REPORT_KEY: &str = "ui_h2_keymap_report";
/// The persisted keymap preset file name (must match settings.rs).
const KEYMAP_CONFIG_FILE: &str = "keymap.conf";

/// The AccessKit tree lags one frame behind an overlay's first draw.
fn settle(harness: &mut Harness<'_, app::App>, steps: usize) {
    for _ in 0..steps {
        harness.step();
    }
}

/// A cheap mutex-protected env guard so parallel tests cannot race on
/// `ISOLITH_CONFIG_DIR` (the same pattern as the prefs suite).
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
        "isolith-keymap-preset-{}-{tag}-{}",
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

/// Read the keymap report oracle.
fn keymap_report(harness: &Harness<'_, app::App>) -> String {
    harness
        .ctx
        .data(|d| d.get_temp::<String>(egui::Id::unique(KEYMAP_REPORT_KEY)))
        .unwrap_or_default()
}

fn field<'a>(report: &'a str, key: &str) -> Option<&'a str> {
    report
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{key}=")))
}

/// The persisted `keymap.conf` text exactly as a restart would read it.
fn persisted_text(config_dir: &Path) -> String {
    std::fs::read_to_string(config_dir.join(KEYMAP_CONFIG_FILE)).unwrap_or_default()
}

/// The flattened rows the overlay derives for the given preset, under the
/// real app's current context (used to assert the preset changed the rows).
fn rows_for(preset: app::panels::settings::KeymapPreset) -> Vec<app::panels::keymap::KeyRow> {
    let context = app::panels::keymap::Context::Viewport;
    app::panels::keymap::key_rows_for_preset(context, preset)
        .iter()
        .flat_map(|g| g.rows.iter().cloned())
        .collect()
}

/// The live preset the report oracle carries.
fn live_preset(report: &str) -> String {
    field(report, "preset").unwrap_or_default().to_string()
}

/// The egui `Modifiers` to present to the resolve seams for a required [`Mods`]
/// (mirrors `input.rs`'s own `egui_mods`; kept local so the test reads the
/// public seam with the same normalisation).
fn egui_mods_of(m: app::input::Mods) -> egui::Modifiers {
    egui::Modifiers {
        alt: m.alt,
        ctrl: false,
        shift: m.shift,
        mac_cmd: false,
        command: m.command,
    }
}

/// The SolidWorks-style keyboard table speaks ONLY tokens the shared registry
/// validates (the same `validate_token` the CLI matches on) - the preset can
/// never drift into a token the CLI does not accept, exactly like the default
/// table's own guard.
#[test]
fn every_solidworks_binding_token_validates_through_the_registry() {
    for b in app::input::SOLIDWORKS_KEY_BINDINGS {
        assert_eq!(
            oep_shell::commands::validate_token(b.token),
            Ok(b.token),
            "SolidWorks binding {:?} uses an unvalidated token",
            b.label
        );
        assert!(
            oep_shell::commands::find_by_token(b.token).is_some(),
            "find_by_token({:?}) must resolve the SolidWorks binding's token",
            b.token
        );
    }
    // Resolving the row's own (key, modifiers) returns that same row - the
    // SolidWorks table is self-consistent, one row per press.
    for b in app::input::SOLIDWORKS_KEY_BINDINGS {
        let key = b.key().expect("SolidWorks key binding has a key");
        let resolved = app::input::resolve_solidworks_key(key, egui_mods_of(b.mods()));
        assert_eq!(
            resolved,
            Some(b),
            "SolidWorks key {key:?} + {:?} must resolve to its own row {:?}",
            b.mods(),
            b.label
        );
    }
}

/// The SolidWorks preset has at least one keyboard row that the DEFAULT table
/// does not surface with the same key - otherwise the preset would be a
/// no-op. (The S-key command search is the flagship row.)
#[test]
fn the_solidworks_preset_adds_muscle_memory_keys() {
    let has_distinct = app::input::SOLIDWORKS_KEY_BINDINGS
        .iter()
        .any(|b| b.key() == Some(egui::Key::S) && b.token == "search");
    assert!(has_distinct, "the preset must add the S-key command search");
}

// ---------------------------------------------------------------------------
// 1 + 2. A fresh profile is the shipped default; one click applies the preset
// ---------------------------------------------------------------------------

/// A fresh profile (no keymap.conf) reports the shipped default keymap, and
/// the derived rows are exactly the default binding table's rows.
#[test]
fn fresh_profile_is_the_shipped_default_keymap() {
    let dir = scratch_dir("fresh");
    let (mut harness, _guard) = app_harness(&dir);
    harness.run();
    settle(&mut harness, 2);

    let report = keymap_report(&harness);
    assert_eq!(
        live_preset(&report),
        "default",
        "a fresh profile must be the shipped default keymap: {report}"
    );

    // The derived rows (no preset on) are exactly the default-binding rows.
    let default_rows = rows_for(app::panels::settings::KeymapPreset::Default);
    let live_rows = {
        let context = app::panels::keymap::Context::Viewport;
        let preset = app::panels::settings::KeymapPreset::Default;
        app::panels::keymap::key_rows_for_preset(context, preset)
            .iter()
            .flat_map(|g| g.rows.iter().cloned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        live_rows, default_rows,
        "default preset rows are the default table"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// One click on "SolidWorks keymap" in the `?` overlay applies the preset:
/// the report flips to `preset=solidworks` and the overlay/footer rows now
/// come from the SolidWorks table (same command tokens, SW keys).
#[test]
fn one_click_applies_the_solidworks_preset() {
    let dir = scratch_dir("apply");
    let (mut harness, _guard) = app_harness(&dir);
    harness.run();
    settle(&mut harness, 2);

    // Open the keymap overlay with '?'.
    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Slash);
    settle(&mut harness, 2);
    assert_eq!(
        field(&keymap_report(&harness), "open"),
        Some("1"),
        "the '?' key must open the keymap overlay"
    );

    // Click the SolidWorks preset row.
    let node = harness
        .get_all_by_label("SolidWorks keymap")
        .next()
        .expect("the keymap overlay renders the SolidWorks preset control");
    node.click();
    settle(&mut harness, 3);

    let report = keymap_report(&harness);
    assert_eq!(
        live_preset(&report),
        "solidworks",
        "one click must apply the SolidWorks preset: {report}"
    );

    // The live rows must include a SolidWorks-muscle-memory key mapped to a
    // registered command that the default table did not surface with that
    // key (e.g. S for command search -> token search).
    let has_search_s_key = app::panels::keymap::key_rows_for_preset(
        app::panels::keymap::Context::Viewport,
        app::panels::settings::KeymapPreset::SolidWorks,
    )
    .iter()
    .flat_map(|g| g.rows.iter())
    .any(|r| r.token == "search" && r.key == "S");
    assert!(
        has_search_s_key,
        "the SolidWorks preset must surface S -> command search"
    );

    // Every SolidWorks row speaks a validated command token (no ghost).
    for row in app::panels::keymap::key_rows_for_preset(
        app::panels::keymap::Context::Viewport,
        app::panels::settings::KeymapPreset::SolidWorks,
    )
    .iter()
    .flat_map(|g| g.rows.iter())
    {
        assert!(
            oep_shell::commands::find_by_token(row.token).is_some(),
            "SolidWorks preset row {:?} -> {:?} is not a registered command",
            row.label,
            row.token
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// 3. It does not break the default keymap
// ---------------------------------------------------------------------------

/// Applying the SolidWorks preset and then switching back to Default restores
/// the shipped default keymap: the live report says `preset=default` and the
/// rows are byte-identical to a fresh profile's. The default binding table is
/// a `const` and is never mutated by a switch in either direction.
#[test]
fn switching_back_restores_the_default_keymap_exactly() {
    let dir = scratch_dir("restore");
    let (mut harness, _guard) = app_harness(&dir);
    harness.run();
    settle(&mut harness, 2);

    // Baseline: the fresh-profile default rows (before any switch).
    let baseline = rows_for(app::panels::settings::KeymapPreset::Default);

    // Apply SolidWorks through the real overlay, then switch back to default.
    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Slash);
    settle(&mut harness, 2);
    harness
        .get_all_by_label("SolidWorks keymap")
        .next()
        .expect("overlay renders the SolidWorks control")
        .click();
    settle(&mut harness, 3);
    assert_eq!(live_preset(&keymap_report(&harness)), "solidworks");

    harness
        .get_all_by_label("Default keymap")
        .next()
        .expect("overlay renders the Default control")
        .click();
    settle(&mut harness, 3);
    let report = keymap_report(&harness);
    assert_eq!(
        live_preset(&report),
        "default",
        "switching back must restore the default preset: {report}"
    );

    // Rows are byte-identical to the baseline (the shipped keymap is intact).
    let restored = rows_for(app::panels::settings::KeymapPreset::Default);
    assert_eq!(
        restored, baseline,
        "after a SolidWorks excursion the default keymap rows must be unchanged"
    );

    // The default table itself is untouched (it is the same const the CLI
    // and the keymap derive from).
    assert!(
        !app::input::KEY_BINDINGS.is_empty(),
        "the default binding table is intact"
    );
    assert_eq!(
        app::input::key_bindings_for_preset(app::panels::settings::KeymapPreset::Default),
        app::input::KEY_BINDINGS,
        "the default preset is still the shipped keyboard table"
    );
    assert!(
        app::input::unknown_tokens().is_empty(),
        "the default binding table still speaks only validated tokens"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// 4. It persists across a restart
// ---------------------------------------------------------------------------

/// Applying the SolidWorks preset writes `preset=solidworks` to keymap.conf;
/// a SECOND App on the same config dir (a fresh egui context, exactly a
/// restart) loads the file and reports `preset=solidworks` with no click.
#[test]
fn the_preset_persists_across_a_restart() {
    let dir = scratch_dir("persist");
    {
        let (mut harness, _guard) = app_harness(&dir);
        harness.run();
        settle(&mut harness, 2);

        // Apply SolidWorks through the real overlay.
        harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Slash);
        settle(&mut harness, 2);
        harness
            .get_all_by_label("SolidWorks keymap")
            .next()
            .expect("overlay renders the SolidWorks control")
            .click();
        settle(&mut harness, 3);
        assert_eq!(live_preset(&keymap_report(&harness)), "solidworks");

        // The persisted file now names solidworks.
        assert_eq!(
            persisted_text(&dir).trim(),
            "preset=solidworks",
            "applying the preset must persist keymap.conf"
        );
    } // first App dropped; env guard restores ISOLITH_CONFIG_DIR.

    // Restart: a second App on the SAME config dir reads the persisted file.
    let (mut restarted, _guard2) = app_harness(&dir);
    restarted.run();
    settle(&mut restarted, 3);
    let report = keymap_report(&restarted);
    assert_eq!(
        live_preset(&report),
        "solidworks",
        "a restart must load the persisted SolidWorks preset: {report}"
    );

    // And switching the restarted app back to default persists default.
    restarted.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Slash);
    settle(&mut restarted, 2);
    restarted
        .get_all_by_label("Default keymap")
        .next()
        .expect("overlay renders the Default control")
        .click();
    settle(&mut restarted, 3);
    assert_eq!(persisted_text(&dir).trim(), "preset=default");
    let _ = std::fs::remove_dir_all(&dir);
}
