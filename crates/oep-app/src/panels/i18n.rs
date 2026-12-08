//! UI-I18N: runtime shell-language switching with persisted choice and
//! per-language TSV catalogs keyed by the English reference string.
//!
//! Wave 1 public surface (I18N-PILOT). The shell strings of `oep-app` are
//! routed through [`tr`] (and the [`crate::i18n::Lang`]-scoped catalogs), so a
//! language switch changes what the shell paints and the choice survives a
//! restart. The catalog files in the repo root `i18n/` directory are the
//! contribution surface: `en.tsv` is the English reference (the extraction
//! target `scripts/extract-i18n.py` regenerates and CI checks), and each
//! additional language is one `i18n/<code>.tsv` file whose rows translate the
//! English reference. A translation needs no Rust: a contributor edits a TSV
//! and runs one script (see `docs/contributing/translations.md` and the
//! good-first issue linked from CONTRIB-FAST-LANE).
//!
//! Engine messages (kernel diagnostics, solver reports, STEP/QIF importer
//! text) are NOT routed through this seam: they stay English by design and
//! the shell falls back to English for any key a catalog does not carry. That
//! fallback is stated in the catalogue header and the contributor guide; the
//! pilot language covers 100% of the extracted shell strings (`test_i18n.py`
//! fails on any gap on the pilot surface).
//!
//! Design rules (mirror the repo's own settings discipline):
//!
//! - The live choice lives in the egui context store under [`LANG_KEY`]
//!   (the same context-store-resident pattern as `panels::Settings`), so a
//!   switch applies the next frame. [`active_lang`] reads it and falls back
//!   to the persisted `lang.conf` file, then to the default.
//! - The choice persists as `lang.conf` in the app config dir (the same
//!   key=value text discipline as `prefs.conf` / `keymap.conf`), written by
//!   [`set_lang`]. A restart loads it back via [`load_lang_config`].
//! - Catalogs are embedded at build time from the committed TSVs (no runtime
//!   file I/O, no serde, no new dependency). English is the default and the
//!   fallback, so on a fresh profile (and in every existing test that does
//!   not flip the language) the rendered strings are byte-identical to the
//!   pre-I18N build.
//!
//! The harness-facing report oracle mirrors every other panel: a plain
//! `String` under [`REPORT_KEY`] with `lang=<code>`, so the acceptance test
//! reads real per-context state, never a stub.

use std::collections::HashMap;
use std::sync::OnceLock;

/// The one context-store key the live language value lives under.
pub const LANG_KEY: &str = "isolith.ui.lang";

/// Key under which this module publishes its plain-`String` report oracle.
pub const REPORT_KEY: &str = "ui_i18n_report";

/// The persisted language-choice file name (`lang.conf` beside the other
/// key=value settings files).
pub const LANG_CONFIG_FILE: &str = "lang.conf";

/// The shipped languages. English is the reference and the default; `De` is
/// the pilot added by this wave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    /// English (reference, default, and final fallback).
    #[default]
    En,
    /// German (the pilot catalogue shipped at 100% of extracted shell
    /// strings; engine messages stay English).
    De,
}

impl Lang {
    /// The catalogue code used as the TSV file name (`i18n/<code>.tsv`).
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::De => "de",
        }
    }

    /// The language's own name (shown in the prefs picker).
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::De => "Deutsch",
        }
    }

    /// Parse a persisted code; anything unknown resolves to the default.
    /// A hand-edited `lang.conf` can never put the shell in a state the
    /// catalogue set does not define (the same discipline as `KeymapPreset`).
    pub fn parse(text: &str) -> Lang {
        match text.trim() {
            "de" => Lang::De,
            _ => Lang::En,
        }
    }

    /// Every shipped language, in display order (English first).
    pub const ALL: &'static [Lang] = &[Lang::En, Lang::De];
}

/// The persisted language-choice record (`lang.conf`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LangConfig {
    /// The active shell language.
    pub lang: Lang,
}

/// Path of the persisted language file inside `config_dir`.
pub fn lang_config_path(config_dir: &std::path::Path) -> std::path::PathBuf {
    config_dir.join(LANG_CONFIG_FILE)
}

/// Serialise the language choice to the persisted key=value text form.
pub fn lang_config_as_text(cfg: &LangConfig) -> String {
    format!("lang={}\n", cfg.lang.code())
}

/// Parse the persisted text form back. Unknown/malformed lines are ignored
/// and `lang` falls back to the default on any missing or unparsable value.
pub fn lang_config_from_text(text: &str) -> LangConfig {
    let mut lang = Lang::En;
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() == "lang" {
            lang = Lang::parse(value);
        }
    }
    LangConfig { lang }
}

/// Load the persisted language from `config_dir` (the default when the file
/// is missing, unreadable, or does not parse - a fresh profile).
pub fn load_lang_config(config_dir: &std::path::Path) -> LangConfig {
    std::fs::read_to_string(lang_config_path(config_dir))
        .map(|text| lang_config_from_text(&text))
        .unwrap_or_default()
}

/// Persist the language choice into `config_dir` (best-effort, the same
/// discipline as `save_keymap_config`: a read-only config dir must not break
/// the surface).
pub fn save_lang_config(config_dir: &std::path::Path, cfg: &LangConfig) -> std::io::Result<()> {
    std::fs::write(lang_config_path(config_dir), lang_config_as_text(cfg))
}

// ---------------------------------------------------------------------------
// Catalog loading (build-time embedded TSV, parsed once).
// ---------------------------------------------------------------------------

/// Build the key -> translation map for one embedded catalogue TSV.
/// Format per line: `English reference<TAB>translation`, `#` lines and blank
/// lines ignored. English's own catalogue is the identity on the reference
/// column, so lookup of an English key with no row still returns English.
fn parse_catalog(tsv: &str) -> HashMap<&str, &str> {
    let mut map = HashMap::new();
    for line in tsv.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('\t') {
            let key = key.trim();
            if !key.is_empty() {
                map.insert(key, value.trim());
            }
        }
    }
    map
}

/// The embedded English reference catalogue (the identity: every extracted
/// key maps to itself, so an English lookup is exact by construction).
const EN_TSV: &str = include_str!("../../../../i18n/en.tsv");

/// The embedded German pilot catalogue.
const DE_TSV: &str = include_str!("../../../../i18n/de.tsv");

/// Type-erased catalogue maps, loaded once.
struct Catalogs {
    en: HashMap<&'static str, &'static str>,
    de: HashMap<&'static str, &'static str>,
}

impl Catalogs {
    fn get(&self, lang: Lang, key: &str) -> Option<&'static str> {
        match lang {
            Lang::En => self.en.get(key).copied(),
            Lang::De => self.de.get(key).copied(),
        }
    }
}

/// Parse the embedded catalogues once (the whole set is small; the cost is a
/// one-time map build on first use, never per frame).
fn catalogs() -> &'static Catalogs {
    static CATS: OnceLock<Catalogs> = OnceLock::new();
    CATS.get_or_init(|| Catalogs {
        en: parse_catalog(EN_TSV),
        de: parse_catalog(DE_TSV),
    })
}

/// Resolve `key` (the English reference string) in `lang`, falling back to
/// English. On the pilot surface every extracted shell key has a German row;
/// anything not carried by the catalog (engine messages, future keys) falls
/// back to the exact English reference - stated, never hidden.
pub fn tr(lang: Lang, key: &str) -> String {
    match catalogs().get(lang, key) {
        Some(text) => text.to_string(),
        None => key.to_string(),
    }
}

// ---------------------------------------------------------------------------
// Live value + persistence (the same seam pattern as the panels' settings).
// ---------------------------------------------------------------------------

/// The live language currently in effect on `ctx`: the context-store value if
/// one has been set this session, else the persisted `lang.conf` choice, else
/// the English default. Read per frame by the shell's string resolution, so a
/// switch applies the next frame.
pub fn active_lang(ctx: &egui::Context) -> Lang {
    let live = ctx.data(|d| d.get_temp::<Lang>(egui::Id::unique(LANG_KEY)));
    match live {
        Some(lang) => lang,
        None => {
            let dir = crate::config::layout_path()
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_default();
            load_lang_config(&dir).lang
        }
    }
}

/// Set the live language (takes effect the next frame) and persist it to
/// `lang.conf` so a restart keeps it. Publishing the report oracle here means
/// a test observes the same truth the shell draws with.
pub fn set_lang(ctx: &egui::Context, lang: Lang) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(LANG_KEY), lang));
    let dir = crate::config::layout_path()
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_default();
    let _ = save_lang_config(&dir, &LangConfig { lang });
    ctx.data_mut(|d| {
        d.insert_temp::<String>(
            egui::Id::unique(REPORT_KEY),
            format!("lang={}\n", lang.code()),
        )
    });
}

/// The shell's request for an on-screen string in the context's live
/// language. This is the single seam the panels route display strings
/// through; extraction (`scripts/extract-i18n.py`) finds these calls and
/// keeps `i18n/en.tsv` exactly in sync so a new string cannot slip in
/// untranslated silently.
pub fn t(ctx: &egui::Context, key: &str) -> String {
    tr(active_lang(ctx), key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "isolith-i18n-{}-{tag}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("test")
        ));
        std::fs::create_dir_all(&dir).expect("create scratch dir");
        dir
    }

    /// The config-dir override so tests never touch a real home (same env
    /// seam the app's `config::layout_path` honours).
    fn with_config_dir(dir: &std::path::Path) -> CommandGuard {
        CommandGuard::set(dir)
    }

    /// A tiny env guard so parallel tests never race `ISOLITH_CONFIG_DIR`
    /// (the SAME process-wide lock the app's autosave/prefs/keymap suites
    /// use, so a sibling test mutating the env var can never interleave with
    /// this module's read).
    struct CommandGuard {
        previous: Option<std::ffi::OsString>,
        _lock: std::sync::MutexGuard<'static, ()>,
    }

    impl CommandGuard {
        fn set(dir: &std::path::Path) -> Self {
            let lock = crate::app::autosave::AUTOSAVE_ENV_LOCK
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let previous = std::env::var_os("ISOLITH_CONFIG_DIR");
            std::env::set_var("ISOLITH_CONFIG_DIR", dir.as_os_str());
            Self {
                previous,
                _lock: lock,
            }
        }
    }

    impl Drop for CommandGuard {
        fn drop(&mut self) {
            match &self.previous {
                Some(v) => std::env::set_var("ISOLITH_CONFIG_DIR", v),
                None => std::env::remove_var("ISOLITH_CONFIG_DIR"),
            }
        }
    }

    #[test]
    fn english_is_the_identity_reference() {
        // Every extracted shell key resolves to itself in English.
        let ctx = egui::Context::default();
        let dir = scratch_dir("en-id");
        let _g = with_config_dir(&dir);
        set_lang(&ctx, Lang::En);
        assert_eq!(t(&ctx, "Status Bar"), "Status Bar");
        assert_eq!(
            tr(Lang::En, "Reset to shipped default"),
            "Reset to shipped default"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn german_resolves_a_pilot_shell_string() {
        // A German lookup is not English (so the pilot actually translates).
        assert_ne!(tr(Lang::De, "Status Bar"), "Status Bar");
        assert!(tr(Lang::De, "Status Bar").contains("Status"));
    }

    #[test]
    fn unknown_key_falls_back_to_exact_english() {
        // Engine/out-of-catalog strings fall back to the English reference,
        // and that fallback is byte-exact (never a placeholder).
        assert_eq!(
            tr(Lang::De, "some unextracted engine message"),
            "some unextracted engine message"
        );
    }

    #[test]
    fn persisted_choice_survives_restart() {
        let dir = scratch_dir("persist");
        let _g = with_config_dir(&dir);
        let ctx = egui::Context::default();
        set_lang(&ctx, Lang::De);
        let on_disk = std::fs::read_to_string(lang_config_path(&dir)).unwrap_or_default();
        assert!(on_disk.contains("lang=de"), "{on_disk}");
        // A fresh context (exactly a restart) reads the persisted choice back.
        let ctx2 = egui::Context::default();
        assert_eq!(active_lang(&ctx2), Lang::De);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn malformed_lang_conf_falls_back_to_default() {
        let dir = scratch_dir("malformed");
        let _g = with_config_dir(&dir);
        std::fs::write(lang_config_path(&dir), "lang=fr\nlang=\n").unwrap();
        assert_eq!(load_lang_config(&dir).lang, Lang::En);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
