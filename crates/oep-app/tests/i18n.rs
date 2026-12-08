//! UI-I18N (I18N-PILOT): the runtime language switch changes the shell
//! strings and survives a restart -- acceptance (wave 1 public surface).
//!
//! Drives the REAL `app::App` through `egui_kittest` (the same source shipped
//! in the `isolith` binary, pulled in verbatim via `#[path]`) and reads the
//! prefs panel's report oracle (which now carries `lang=<code>`) plus the
//! persisted `lang.conf` bytes on disk. The measured legs:
//!
//! 1. **English is the default** - a fresh profile (no `lang.conf`) reports
//!    `lang=en` and the shell string "Status Bar" resolves to English - the
//!    same bytes a pre-I18N build painted (no regression, keep the light
//!    theme default).
//! 2. **the switch changes the shell strings** - one click on "Deutsch" in
//!    the prefs Language group flips the live value (report `lang=de`), and
//!    the seam `app::panels::i18n::t(ctx, "Status Bar")` now returns the
//!    German string: the ACTUAL shell string changed, proven through the same
//!    per-context state that draws the screen.
//! 3. **it persists across a restart** - applying the language writes
//!    `lang=de` to `lang.conf`; a SECOND App on the same config dir (a fresh
//!    egui context, exactly a restart) reports `lang=de` and resolves the
//!    same seam to German, without any click.
//! 4. **English is restorable** - clicking "English" back returns the seam to
//!    the English shell string and persists `lang=en`.
//!
//! Every harness build calls `common::ctx()` for the single-wgpu-context rule
//! (see tests/common/mod.rs). Env for the scratch config dir is guarded by a
//! mutex like the prefs/keymap suites, so parallel tests never race the app's
//! config resolution.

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

/// The prefs panel's report oracle key (must match `panels/prefs.rs`).
const PREFS_REPORT_KEY: &str = "ui_h4_prefs_report";
/// The persisted language file name (must match `panels/i18n.rs`).
const LANG_CONFIG_FILE: &str = "lang.conf";

/// The AccessKit tree lags one frame behind an overlay's first draw.
fn settle(harness: &mut Harness<'_, app::App>, steps: usize) {
    for _ in 0..steps {
        harness.step();
    }
}

/// A cheap mutex-protected env guard so parallel tests cannot race on
/// `ISOLITH_CONFIG_DIR` (the same pattern as the prefs/keymap suites).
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
        "isolith-i18n-switch-{}-{tag}-{}",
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

/// Read the prefs report oracle.
fn prefs_report(harness: &Harness<'_, app::App>) -> String {
    harness
        .ctx
        .data(|d| d.get_temp::<String>(egui::Id::unique(PREFS_REPORT_KEY)))
        .unwrap_or_default()
}

fn field<'a>(report: &'a str, key: &str) -> Option<&'a str> {
    report
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{key}=")))
}

/// The persisted `lang.conf` text exactly as a restart would read it.
fn persisted_text(config_dir: &Path) -> String {
    std::fs::read_to_string(config_dir.join(LANG_CONFIG_FILE)).unwrap_or_default()
}

/// The live language code from the report oracle.
fn live_lang(report: &str) -> String {
    field(report, "lang").unwrap_or_default().to_string()
}

/// Open the prefs overlay through the real harness seam (the same one the
/// strip's Preferences button drives).
fn open_prefs(harness: &mut Harness<'_, app::App>) {
    app::panels::prefs::open(&harness.ctx);
    settle(harness, 2);
}

/// Click the review the given `selectable_label` (a language row) by its
/// accessible name.
fn click_lang(harness: &mut Harness<'_, app::App>, name: &str) {
    let label = harness
        .get_all_by_label(name)
        .next()
        .unwrap_or_else(|| panic!("language row '{name}' must be rendered"));
    label.click();
    settle(harness, 2);
}

#[test]
fn english_is_the_default_and_paints_the_same_shell_string() {
    let dir = scratch_dir("en-default");
    let (mut h, _g) = app_harness(&dir);
    h.run();
    h.step();
    open_prefs(&mut h);

    let report = prefs_report(&h);
    assert_eq!(live_lang(&report), "en", "{report}");
    // The same English bytes a pre-I18N build painted (no regression).
    assert_eq!(
        app::panels::i18n::t(&h.ctx, "Status Bar"),
        "Status Bar",
        "English must resolve to the exact English shell string"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn switching_to_deutsch_changes_the_shell_string_and_persists() {
    let dir = scratch_dir("switch-de");
    let (mut h, _g) = app_harness(&dir);
    h.run();
    h.step();
    open_prefs(&mut h);

    // German: the seam the shell draws with must return a DIFFERENT string.
    assert_eq!(
        app::panels::i18n::t(&h.ctx, "Status Bar"),
        "Status Bar",
        "before the switch the seam is English"
    );
    click_lang(&mut h, "Deutsch");

    let report = prefs_report(&h);
    assert_eq!(live_lang(&report), "de", "{report}");
    let german = app::panels::i18n::t(&h.ctx, "Status Bar");
    assert_ne!(german, "Status Bar", "the German shell string must differ");
    assert!(
        german.contains("Status"),
        "the German status-bar label should still read as a status bar: {german}"
    );

    // Persisted for a restart.
    let text = persisted_text(&dir);
    assert!(text.contains("lang=de"), "{text}");

    // A fresh App (a restart) on the same config dir loads the choice.
    drop(h);
    drop(_g);
    let (mut h2, _g2) = app_harness(&dir);
    h2.run();
    h2.step();
    let report2 = prefs_report(&h2);
    assert_eq!(
        live_lang(&report2),
        "de",
        "restart must keep German: {report2}"
    );
    assert_eq!(
        app::panels::i18n::t(&h2.ctx, "Status Bar"),
        german,
        "a restarted app resolves the same German shell string"
    );

    // English is restorable and re-persisted.
    open_prefs(&mut h2);
    click_lang(&mut h2, "English");
    let report3 = prefs_report(&h2);
    assert_eq!(live_lang(&report3), "en", "{report3}");
    assert_eq!(
        app::panels::i18n::t(&h2.ctx, "Status Bar"),
        "Status Bar",
        "switching back restores the English shell string"
    );
    assert!(
        persisted_text(&dir).contains("lang=en"),
        "{}",
        persisted_text(&dir)
    );
    let _ = std::fs::remove_dir_all(&dir);
}
