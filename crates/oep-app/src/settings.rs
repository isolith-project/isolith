//! Editor UI settings surface (editor parity program, wave E, card UI-E6
//! UI-NAV-CUBE).
//!
//! The editor settings surface: the `Settings` struct (nav-cube interaction
//! flag) is context-store resident (the same egui store the panels use), so
//! it is readable and writable from anywhere the panel machinery runs and
//! flips live the next frame. The persisted key-value settings (keymap preset,
//! toolbar arrangement, prefs, vault target, onboarding) are key=value text
//! files in the app config dir, the SAME mechanism this module owns.
//!
//! KEYMAP-PARITY adds the persisted `keymap.conf` preset choice on top: which
//! keymap the shell is in (shipped default vs the SolidWorks-style preset)
//! survives a restart, and the live value the router and keymap overlay
//! consult is cached in the context store (see `crates/oep-app/src/input.rs`).
//! No second settings mechanism is introduced.

use eframe::egui;

/// The editor's settings surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Settings {
    /// Whether the orientation cube's click/drag-to-align interaction is
    /// enabled.
    ///
    /// OFF (the default): the cube is a live orientation indicator. It tracks
    /// the camera, labels its faces with the shared view-name table, highlights
    /// the face the camera is currently looking at, and passes pointer input
    /// straight through to the viewport (it never swallows orbit or pick).
    ///
    /// ON: the full click/drag/snap behaviour is available and tested - click
    /// a face for the perpendicular view, an edge for the 45 degree view, a
    /// corner for an isometric view, or drag the cube to orbit with snap.
    ///
    /// Conservative by design: the derived default is `false` (the interaction
    /// stays off while US7782319B2 is in force; see the module docs and the
    /// vault decision record). The flag must never silently flip to a derived
    /// `true`: the field type is `bool`, whose default is off.
    pub nav_cube_click_to_align: bool,
}

/// One-line help for the `nav_cube_click_to_align` toggle (the card's
/// mandated help text; shown in the panel's oracle and available to any
/// future settings UI). Consumed by the acceptance harness, so allowed dead
/// code in the binary build alone (the same pattern as nav's committed
/// literals).
#[allow(dead_code)]
pub const NAV_CUBE_CLICK_TO_ALIGN_HELP: &str =
    "Make the orientation cube clickable: faces/edges/corners jump the camera, drag orbits with snap. \
     Default off: the cube is a live indicator only, kept conservative while a navigation-cube patent term is in force.";

/// Context-data key under which the live setting value lives (the panel reads
/// it every frame, so a flip applies the next frame; the acceptance harness
/// writes the same key to test both flag states). The stored VALUE is a plain
/// `bool` (the shared std type), not the [`Settings`] struct, so the value
/// TypeId matches across the app and test compilations (the same cross-include
/// discipline the scalar panel snapshots use).
pub const SETTINGS_KEY: &str = "isolith.ui.settings";

/// The context-data id under which the live flag lives.
fn settings_id() -> egui::Id {
    egui::Id::unique(SETTINGS_KEY)
}

/// Read the live `nav_cube_click_to_align` flag (falling back to the
/// conservative [`Settings::default`] when nothing has been written yet).
pub fn read(ctx: &egui::Context) -> Settings {
    let flag = ctx
        .data(|d| d.get_temp::<bool>(settings_id()))
        .unwrap_or(false);
    Settings {
        nav_cube_click_to_align: flag,
    }
}

/// Write the live settings (takes effect the next frame the panels run).
/// Consumed by the acceptance harness (and any future settings UI) to flip
/// the flag; the binary build ships the conservative default and never calls
/// it, so allowed dead code there.
#[allow(dead_code)]
pub fn write(ctx: &egui::Context, settings: &Settings) {
    ctx.data_mut(|d| d.insert_temp(settings_id(), settings.nav_cube_click_to_align));
}

// ---------------------------------------------------------------------------
// UI-G1 UI-VAULT settings surface (vault target persistence).
//
// The vault panel (panels/vault.rs) needs one persisted setting: which vault
// the app points at. This is the SAME setting surface the app already uses
// (this module, read/write through the panel seam), but unlike the
// nav-cube flag the target must survive a restart ("the next launch reopens
// the same vault"), so it is persisted as a tiny hand-rolled text file
// (`vault.conf` next to `layout.conf` and `recent.conf` in the config
// directory `crate::config` resolves). The vault panel owns when to load and
// save; this module owns how the target is represented and stored. No serde
// and no config crate is introduced - the same "key=value lines, unknown
// lines ignored" discipline as `crate::config::ShellLayout`.
// ---------------------------------------------------------------------------

/// The vault the app is pointed at.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum VaultTarget {
    /// Never configured: first run with no vault. The vault panel's one
    /// obvious action is "Create a local vault".
    #[default]
    None,
    /// A single-user local vault: this app spawns `oep-pdm` on loopback and
    /// persists it under `path` (a plain directory path is accepted ONLY as a
    /// single-user local vault; a shared folder is refused, see vault.rs).
    Local {
        /// Persist directory for the spawned local `oep-pdm` service.
        path: std::path::PathBuf,
    },
    /// A shared vault reached over HTTP (`http://host:port`): one `oep-pdm`
    /// on the file server, everyone points at it, locks and revisions serve
    /// the whole team.
    Remote {
        /// The HTTP(S-of-parse) service address, host root or `/api/v1`.
        address: String,
    },
}

/// The persisted vault-target setting record.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VaultConfig {
    /// Which vault the app points at.
    pub target: VaultTarget,
}

/// File name of the persisted vault target (`vault.conf` in the config dir).
pub const VAULT_CONFIG_FILE: &str = "vault.conf";

/// Path of the persisted vault-target file inside `config_dir`.
pub fn vault_config_path(config_dir: &std::path::Path) -> std::path::PathBuf {
    config_dir.join(VAULT_CONFIG_FILE)
}

/// Serialise a vault config to the persisted key=value text form.
pub fn vault_config_as_text(cfg: &VaultConfig) -> String {
    match &cfg.target {
        VaultTarget::None => "mode=none\n".to_string(),
        VaultTarget::Local { path } => {
            format!("mode=local\npath={}\n", path.display())
        }
        VaultTarget::Remote { address } => format!("mode=remote\naddress={address}\n"),
    }
}

/// Parse the persisted text form back. Unknown or malformed lines are
/// ignored; [`VaultTarget::None`] when no recognisable `mode=` line parses.
pub fn vault_config_from_text(text: &str) -> VaultConfig {
    let mut mode = String::new();
    let mut path = String::new();
    let mut address = String::new();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "mode" => mode = value.trim().to_string(),
            "path" => path = value.trim().to_string(),
            "address" => address = value.trim().to_string(),
            _ => {}
        }
    }
    match mode.as_str() {
        "local" if !path.is_empty() => VaultConfig {
            target: VaultTarget::Local {
                path: std::path::PathBuf::from(path),
            },
        },
        "remote" if !address.is_empty() => VaultConfig {
            target: VaultTarget::Remote { address },
        },
        _ => VaultConfig::default(),
    }
}

/// Load the persisted vault target from `config_dir` (`None`/`None` target
/// when the file is missing, unreadable, or does not parse - a first run).
pub fn load_vault_config(config_dir: &std::path::Path) -> VaultConfig {
    std::fs::read_to_string(vault_config_path(config_dir))
        .map(|text| vault_config_from_text(&text))
        .unwrap_or_default()
}

/// Persist the vault target into `config_dir`. `I/O` error propagates so the
/// vault panel can report an honest refusal when the app data dir is not
/// writable; the parent directory must exist (the app bootstraps it).
pub fn save_vault_config(config_dir: &std::path::Path, cfg: &VaultConfig) -> std::io::Result<()> {
    std::fs::write(vault_config_path(config_dir), vault_config_as_text(cfg))
}

// ---------------------------------------------------------------------------
// UI-H4 UI-PREFS: user preferences (theme / units / autosave cadence) and the
// decision #20 update-check toggle.
//
// These are the preferences the wave-H surface edits and persists through the
// SAME settings surface this module already owns (key=value text files in the
// app config dir, beside `layout.conf`, `vault.conf`, `toolbar.conf`). There
// is no second settings mechanism: [`PrefsConfig`] is a `prefs.conf` text
// record in the identical house style, and a fresh profile (no file) resolves
// to [`PrefsConfig::default`] exactly like the toolbar's fresh-profile rule.
//
// THEME: light is the standing default (the product's rule); `theme=dark`
// flips to the dark palette. [`autosave_interval_ms`] is the autosave cadence
// the autosave layer reads (its `MIN_INTERVAL_MS` floor stays a hard clamp),
// and `unit` is the unit-system symbol the app models (`oep_geo::units`),
// defaulting to the canonical millimetre.
//
// UPDATE CHECK (decision #20): the widget toggle persists through the SAME
// persisted settings file `oep_update::config` already reads and writes at
// its tier-3 settings path (`update-check.json`, `OEP_UPDATE_SETTINGS` env
// wins, else the app config dir) -- so flipping the toggle here changes
// exactly the file the existing checker resolves, and the resolution ORDER
// (config file -> OEP_UPDATE_* env -> this persisted file -> build default ->
// Off) stays entirely in `oep_update` and is not forked. This module only
// reads/writes the persisted tier; it never reimplements precedence. The
// one-off disable offer (a failed check offers once to turn checking off;
// the answer persists) rides the same `update-offers.json` ledger
// `oep_update::offer` uses, so the answer is shared across surfaces.
// ---------------------------------------------------------------------------

use oep_geo::units::LengthUnit;

/// The shell's autosave cadence default: THE autosave layer's own shipped
/// default ([`crate::app::autosave::AUTOSAVE_INTERVAL_MS`]), re-exported here
/// as the single source of truth for the prefs surface. The autosave interval
/// never drifts between the two halves because there is only one constant.
pub const PREFS_AUTOSAVE_DEFAULT_MS: u64 = crate::app::autosave::AUTOSAVE_INTERVAL_MS;
/// Hard floor for the autosave cadence preference (the autosave layer's own
/// minimum; its clamp is the enforcement backstop).
pub const PREFS_AUTOSAVE_MIN_MS: u64 = crate::app::autosave::MIN_INTERVAL_MS;
/// Hard ceiling for the autosave cadence preference (one hour).
pub const PREFS_AUTOSAVE_MAX_MS: u64 = 3_600_000;

/// The persisted user preferences record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefsConfig {
    /// The theme mode (`light` default). `Mode::Dark` persists as `theme=dark`.
    pub theme: oep_ui_theme::Mode,
    /// The unit-system symbol the app models (a [`LengthUnit`] symbol, `mm`
    /// default -- the canonical base). Unknown symbols fall back to mm.
    pub unit: String,
    /// The autosave cadence in milliseconds, bounded to
    /// [`PREFS_AUTOSAVE_MIN_MS`..=`PREFS_AUTOSAVE_MAX_MS`].
    pub autosave_interval_ms: u64,
}

impl Default for PrefsConfig {
    fn default() -> Self {
        Self {
            theme: oep_ui_theme::Mode::Light,
            unit: "mm".to_string(),
            autosave_interval_ms: PREFS_AUTOSAVE_DEFAULT_MS,
        }
    }
}

impl PrefsConfig {
    /// The theme [`LengthUnit`] parsed from `unit` (falls back to the
    /// canonical millimetre on any unknown symbol). Harness-facing: the
    /// surface reads the string symbol directly, so this accessor is
    /// exercised by the settings tests instead of the binary build.
    #[allow(dead_code)]
    pub fn length_unit(&self) -> LengthUnit {
        LengthUnit::parse(&self.unit).unwrap_or(LengthUnit::CANONICAL)
    }
}

/// File name of the persisted preferences (`prefs.conf` in the config dir,
/// beside `vault.conf` / `toolbar.conf`).
pub const PREFS_CONFIG_FILE: &str = "prefs.conf";

/// Path of the persisted preferences file inside `config_dir`.
pub fn prefs_config_path(config_dir: &std::path::Path) -> std::path::PathBuf {
    config_dir.join(PREFS_CONFIG_FILE)
}

/// Serialise preferences to the persisted key=value text form.
pub fn prefs_config_as_text(cfg: &PrefsConfig) -> String {
    let theme = match cfg.theme {
        oep_ui_theme::Mode::Light => "light",
        oep_ui_theme::Mode::Dark => "dark",
    };
    format!(
        "theme={theme}\nunit={}\nautosave_interval_ms={}\n",
        cfg.unit, cfg.autosave_interval_ms
    )
}

/// Parse the persisted text form back. Unknown or malformed lines are ignored;
/// `theme`/`unit`/`autosave_interval_ms` fall back to their defaults, and the
/// cadence is clamped into the documented bound (a hand-edited file can never
/// drive the autosave interval out of range).
pub fn prefs_config_from_text(text: &str) -> PrefsConfig {
    let mut cfg = PrefsConfig::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "theme" => {
                if value.trim() == "dark" {
                    cfg.theme = oep_ui_theme::Mode::Dark;
                }
            }
            "unit" => {
                let unit = value.trim().to_string();
                if LengthUnit::parse(&unit).is_some() {
                    cfg.unit = unit;
                }
            }
            "autosave_interval_ms" => {
                if let Ok(ms) = value.trim().parse::<u64>() {
                    cfg.autosave_interval_ms =
                        ms.clamp(PREFS_AUTOSAVE_MIN_MS, PREFS_AUTOSAVE_MAX_MS);
                }
            }
            _ => {}
        }
    }
    cfg
}

/// Load the persisted preferences from `config_dir` (defaults when the file
/// is missing, unreadable, or does not parse -- a fresh profile).
pub fn load_prefs_config(config_dir: &std::path::Path) -> PrefsConfig {
    std::fs::read_to_string(prefs_config_path(config_dir))
        .map(|text| prefs_config_from_text(&text))
        .unwrap_or_default()
}

/// Persist the preferences into `config_dir`. `I/O` error propagates so the
/// surface can report an honest refusal when the config dir is not writable;
/// the parent directory must exist (the app bootstraps it).
pub fn save_prefs_config(config_dir: &std::path::Path, cfg: &PrefsConfig) -> std::io::Result<()> {
    std::fs::write(prefs_config_path(config_dir), prefs_config_as_text(cfg))
}

// ---------------------------------------------------------------------------
// Decision #20 update-check seam (read/write only, never a resolution fork).
// ---------------------------------------------------------------------------

/// File name of the persisted update-check settings (`update-check.json`,
/// the tier-3 persisted file `oep_update::config::resolve()` reads).
pub const UPDATE_CHECK_CONFIG_FILE: &str = "update-check.json";

/// Resolve the persisted update-check settings path: `OEP_UPDATE_SETTINGS`
/// wins (the same override `oep_update::config::settings_path_from` honours),
/// else `<config_dir>/update-check.json`. In production the app config dir IS
/// `~/.config/isolith`, the same default `oep_update` resolves, so the toggle
/// and the checker always agree on the file.
pub fn update_check_config_path(config_dir: &std::path::Path) -> std::path::PathBuf {
    if let Some(p) = std::env::var_os("OEP_UPDATE_SETTINGS") {
        let p = std::path::PathBuf::from(p);
        if !p.as_os_str().is_empty() {
            return p;
        }
    }
    config_dir.join(UPDATE_CHECK_CONFIG_FILE)
}

/// The persisted update-check toggle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UpdateCheckPref {
    /// Whether the user has update checking enabled in the persisted file.
    pub enabled: bool,
}

/// Read the persisted update-check toggle. Missing/empty/corrupt resolves to
/// the `enabled:false` never-configured state; the persisted file's `enabled`
/// field is a JSON boolean (the shape `oep_update::config` writes/reads).
pub fn load_update_check_pref(config_dir: &std::path::Path) -> UpdateCheckPref {
    let text = match std::fs::read_to_string(update_check_config_path(config_dir)) {
        Ok(t) => t,
        Err(_) => return UpdateCheckPref::default(),
    };
    UpdateCheckPref {
        enabled: parse_enabled_json(&text),
    }
}

/// Write the persisted update-check toggle (`{"enabled": <bool>}`), preserving
/// any other fields already in the file (`source`, `public_key`, ...) so the
/// checker's tier-3 settings keep whatever the admin/user layered on them.
/// Writes are best-effort; an unwritable config dir is an honest `Err`.
pub fn save_update_check_pref(config_dir: &std::path::Path, enabled: bool) -> std::io::Result<()> {
    let path = update_check_config_path(config_dir);
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let updated = if text.trim().is_empty() {
        // Fresh write: the canonical persisted shape the checker parses.
        format!("{{\n  \"enabled\": {},\n  \"source\": null\n}}\n", enabled)
    } else {
        // Flip just the flag, keep every other field and byte.
        flip_enabled_field(&text, enabled)
    };
    std::fs::write(&path, updated)
}

/// Minimal JSON `"enabled": <bool>` reader (the one field the toggle owns);
/// anything unparsable -> `false` (never panic, never guess).
fn parse_enabled_json(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i + b"\"enabled\"".len() <= bytes.len() {
        if &bytes[i..i + b"\"enabled\"".len()] == b"\"enabled\"" {
            let mut j = i + b"\"enabled\"".len();
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if bytes.get(j) == Some(&b':') {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                return bytes.get(j) == Some(&b't') && bytes.get(j + 1) == Some(&b'r');
            }
        }
        i += 1;
    }
    false
}

/// Flip the `"enabled": true|false` token in existing JSON text, preserving
/// every other byte (so `source`, keys, pretty-formatting all survive). When
/// the token is absent or unparsable the whole text is replaced with the
/// canonical fresh shape for `to`.
fn flip_enabled_field(text: &str, to: bool) -> String {
    let bytes = text.as_bytes();
    let needle = b"\"enabled\"";
    let mut i = 0;
    while i + needle.len() <= bytes.len() {
        if &bytes[i..i + needle.len()] == needle {
            let mut j = i + needle.len();
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if bytes.get(j) == Some(&b':') {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                let tok_len = if bytes.get(j) == Some(&b't') {
                    4
                } else if bytes.get(j) == Some(&b'f') {
                    5
                } else {
                    break;
                };
                let new_tok = if to { "true" } else { "false" };
                let mut out = String::with_capacity(text.len());
                out.push_str(&text[..j]);
                out.push_str(new_tok);
                out.push_str(&text[j + tok_len..]);
                return out;
            }
        }
        i += 1;
    }
    format!("{{\n  \"enabled\": {},\n  \"source\": null\n}}\n", to)
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

// ---------------------------------------------------------------------------
// Decision #20 one-off disable offer ledger (mirrors `oep_update::offer`).
// ---------------------------------------------------------------------------

/// File name of the one-off disable-offer ledger (`update-offers.json`, the
/// exact file `oep_update::offer::OfferLedger` persists to beside the settings
/// file, schema `isolith.update-offers.v1`).
pub const UPDATE_OFFERS_FILE: &str = "update-offers.json";

/// The two failed-check conditions that trigger a one-off disable offer
/// (keys match `oep_update::offer::OfferCondition`).
///
/// `#[allow(dead_code)]`: the shipped binary surfaces these (report oracle,
/// offer rendering) but never RUNS an update check -- the checker lives in
/// `oep-update` -- so the variants are only constructed by the settings tests
/// and the acceptance harness seam, the same pattern as every panel oracle.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfferCondition {
    /// The update source could not be reached.
    Unreachable,
    /// The update source could not be trusted.
    Untrusted,
}

impl OfferCondition {
    pub fn key(self) -> &'static str {
        match self {
            OfferCondition::Unreachable => "unreachable",
            OfferCondition::Untrusted => "untrusted",
        }
    }
}

/// The stored answer for a condition (serialised exactly as `OfferAnswer`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfferAnswer {
    /// Turn update checking off (`Accepted`).
    Accepted,
    /// Keep checking, never ask again about this condition (`Declined`).
    Declined,
}

impl OfferAnswer {
    fn json(self) -> &'static str {
        match self {
            OfferAnswer::Accepted => "Accepted",
            OfferAnswer::Declined => "Declined",
        }
    }
}

/// Path of the offer ledger: `OEP_UPDATE_OFFERS` wins, else
/// `<config-dir>/update-offers.json` (the `oep_update::offer` default beside
/// the settings file).
pub fn update_offers_path(config_dir: &std::path::Path) -> std::path::PathBuf {
    if let Some(p) = std::env::var_os("OEP_UPDATE_OFFERS") {
        let p = std::path::PathBuf::from(p);
        if !p.as_os_str().is_empty() {
            return p;
        }
    }
    config_dir.join(UPDATE_OFFERS_FILE)
}

/// Load the offer ledger (missing/corrupt -> empty, never a failure: an offer
/// banner must not break the surface).
fn load_offers(config_dir: &std::path::Path) -> std::collections::BTreeMap<String, String> {
    let text = std::fs::read_to_string(update_offers_path(config_dir)).unwrap_or_default();
    parse_offers_json(&text)
}

/// Parse the offer-ledger JSON (`{"schema":..., "answers": {cond: answer}}`).
fn parse_offers_json(text: &str) -> std::collections::BTreeMap<String, String> {
    let bytes = text.as_bytes();
    let mut answers = std::collections::BTreeMap::new();
    // Locate `"answers"` then read `cond: "Accepted"|"Declined"` pairs in a
    // tiny tolerant token scan.
    let Some(start) = find_subslice(bytes, b"\"answers\"") else {
        return answers;
    };
    let mut i = start + b"\"answers\"".len();
    let b = bytes;
    // skip ws + ':'
    let skip_ws = |i: &mut usize| {
        while *i < b.len() && b[*i].is_ascii_whitespace() {
            *i += 1;
        }
    };
    skip_ws(&mut i);
    if i < b.len() && b[i] == b':' {
        i += 1;
    }
    skip_ws(&mut i);
    if i >= b.len() || b[i] != b'{' {
        return answers;
    }
    i += 1;
    loop {
        skip_ws(&mut i);
        if i >= b.len() {
            break;
        }
        if b[i] == b'}' {
            break;
        }
        if b[i] != b'"' {
            i += 1;
            continue;
        }
        let key = read_json_string(b, &mut i);
        skip_ws(&mut i);
        if i < b.len() && b[i] == b':' {
            i += 1;
        }
        skip_ws(&mut i);
        let value = if i < b.len() && b[i] == b'"' {
            read_json_string(b, &mut i)
        } else {
            // tolerate bare Accepted/Declined
            let s = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric()) {
                i += 1;
            }
            String::from_utf8_lossy(&b[s..i]).to_string()
        };
        answers.insert(key, value);
        skip_ws(&mut i);
        if i < b.len() && b[i] == b',' {
            i += 1;
        }
    }
    answers
}

/// Read a JSON string starting at the opening quote at `i`; advances `i`.
fn read_json_string(b: &[u8], i: &mut usize) -> String {
    if *i >= b.len() || b[*i] != b'"' {
        return String::new();
    }
    *i += 1;
    let mut out = String::new();
    while *i < b.len() {
        let c = b[*i];
        if c == b'"' {
            *i += 1;
            break;
        }
        if c == b'\\' && *i + 1 < b.len() {
            let n = b[*i + 1];
            out.push(match n {
                b'"' => '"',
                b'\\' => '\\',
                b'n' => '\n',
                b'r' => '\r',
                b't' => '\t',
                other => other as char,
            });
            *i += 2;
        } else {
            out.push(c as char);
            *i += 1;
        }
    }
    out
}

/// Whether an offer should be shown for `condition`: the condition is one of
/// the tracked failed-check conditions AND the user has not answered it yet.
pub fn offer_pending(config_dir: &std::path::Path, condition: OfferCondition) -> bool {
    !load_offers(config_dir).contains_key(condition.key())
}

/// Record the user's answer for `condition` and persist (best effort: a
/// read-only config dir must not break the surface). Accepting is paired with
/// [`save_update_check_pref`] (the caller disables checking), exactly like
/// `oep_update::offer`'s accept path.
pub fn record_offer_answer(
    config_dir: &std::path::Path,
    condition: OfferCondition,
    answer: OfferAnswer,
) -> std::io::Result<()> {
    let mut answers = load_offers(config_dir);
    answers.insert(condition.key().to_string(), answer.json().to_string());
    let mut text =
        String::from("{\n  \"schema\": \"isolith.update-offers.v1\",\n  \"answers\": {\n");
    for (i, (k, v)) in answers.iter().enumerate() {
        text.push_str(&format!("    {:?}: {:?}", k, v));
        if i + 1 < answers.len() {
            text.push(',');
        }
        text.push('\n');
    }
    text.push_str("  }\n}\n");
    std::fs::write(update_offers_path(config_dir), text)
}

// ---------------------------------------------------------------------------
// UI-H5 UI-ONBOARDING settings surface (first-run guidance completion).
//
// The first-run guidance must appear ONCE (on a fresh profile), name the three
// things that matter (open or create a local vault, open the sample part, find
// the palette), and then disappear permanently once dismissed or completed -
// tracked in this, the SAME settings mechanism as every other persisted value
// (key=value text files in the config directory beside `layout.conf`,
// `prefs.conf`, `toolbar.conf` and `vault.conf`). No second store; the
// onboarding panel owns when to load and save, this module owns how the
// completion flag is represented and stored. A fresh profile (no file)
// resolves to "not done" so the guidance shows once and only once.
// ---------------------------------------------------------------------------

/// The persisted first-run-guidance completion record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OnboardingConfig {
    /// Whether the first-run guidance has been dismissed or completed.
    /// `false` (the default) on a fresh profile: the guidance shows.
    pub done: bool,
}

/// File name of the persisted onboarding completion (`onboarding.conf` in the
/// config dir, beside `vault.conf` / `toolbar.conf` / `prefs.conf`).
pub const ONBOARDING_CONFIG_FILE: &str = "onboarding.conf";

/// Path of the persisted onboarding-completion file inside `config_dir`.
pub fn onboarding_config_path(config_dir: &std::path::Path) -> std::path::PathBuf {
    config_dir.join(ONBOARDING_CONFIG_FILE)
}

/// Serialise the onboarding completion to the persisted key=value text form.
pub fn onboarding_config_as_text(cfg: &OnboardingConfig) -> String {
    format!("done={}\n", u8::from(cfg.done))
}

/// Parse the persisted text form back. Unknown or malformed lines are ignored;
/// `done` falls back to `false` (not done) on any missing or unparsable value.
pub fn onboarding_config_from_text(text: &str) -> OnboardingConfig {
    let mut done = false;
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() == "done" {
            done = value.trim() == "1";
        }
    }
    OnboardingConfig { done }
}

/// Load the persisted onboarding completion from `config_dir` (not done when
/// the file is missing, unreadable, or does not parse - a fresh profile).
pub fn load_onboarding_config(config_dir: &std::path::Path) -> OnboardingConfig {
    std::fs::read_to_string(onboarding_config_path(config_dir))
        .map(|text| onboarding_config_from_text(&text))
        .unwrap_or_default()
}

/// Persist the onboarding completion into `config_dir`. `I/O` error propagates
/// so the onboarding panel can report an honest refusal when the app data dir
/// is not writable; the parent directory must exist (the app bootstraps it).
pub fn save_onboarding_config(
    config_dir: &std::path::Path,
    cfg: &OnboardingConfig,
) -> std::io::Result<()> {
    std::fs::write(
        onboarding_config_path(config_dir),
        onboarding_config_as_text(cfg),
    )
}

// ---------------------------------------------------------------------------
// UI-H3 UI-TOOLBAR settings surface (main-toolbar arrangement persistence).
//
// The toolbar arrangement (an ordered list of registered command names) is the
// same settings-surface as the vault target above: the app has ONE settings
// module, persisted as key=value text files in the config directory the shell
// already uses (`crate::config::layout_path`'s parent - the same directory as
// `layout.conf`, `recent.conf` and `vault.conf`). No second config mechanism
// is started; the toolbar row owns when to load and save, this module owns how
// the arrangement is represented and stored. A fresh profile (no file) means
// "use the shipped default", which lives as the single default definition in
// `panels/toolbar.rs`; resetting writes that same default, so the persisted
// arrangement can never disagree with what a fresh launch starts with.
// ---------------------------------------------------------------------------

/// The persisted toolbar-arrangement record: an ordered list of registered
/// command names (canonical `name`, e.g. "undo", "sk:solve"). Order matters -
/// it is the on-screen order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ToolbarConfig {
    /// The toolbar command names, in display order.
    pub commands: Vec<String>,
}

/// File name of the persisted toolbar arrangement (`toolbar.conf` in the
/// config dir, beside `vault.conf`).
pub const TOOLBAR_CONFIG_FILE: &str = "toolbar.conf";

/// Path of the persisted toolbar-arrangement file inside `config_dir`.
pub fn toolbar_config_path(config_dir: &std::path::Path) -> std::path::PathBuf {
    config_dir.join(TOOLBAR_CONFIG_FILE)
}

/// Serialise a toolbar arrangement to the persisted key=value text form: one
/// `commands=` line, comma-separated, in display order. Deterministic and
/// byte-stable: the same arrangement always serialises to the same text, which
/// is what makes the card's "reset restores the default byte for byte" test
/// meaningful (both the persisted file and the freshly generated default are
/// compared as text).
pub fn toolbar_config_as_text(cfg: &ToolbarConfig) -> String {
    format!("commands={}\n", cfg.commands.join(","))
}

/// Parse the persisted text form back. Unknown or malformed lines are ignored;
/// a missing/empty `commands=` yields an empty arrangement (the toolbar panel
/// resolves an empty arrangement to the shipped default, so a hand-emptied
/// file recovers to the real default rather than "guessing").
pub fn toolbar_config_from_text(text: &str) -> ToolbarConfig {
    let mut commands: Vec<String> = Vec::new();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() != "commands" {
            continue;
        }
        commands = value
            .trim()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
    }
    ToolbarConfig { commands }
}

/// Load the persisted toolbar arrangement from `config_dir` (an empty
/// arrangement when the file is missing, unreadable, or does not parse - a
/// fresh profile, which then means "use the shipped default").
pub fn load_toolbar_config(config_dir: &std::path::Path) -> ToolbarConfig {
    std::fs::read_to_string(toolbar_config_path(config_dir))
        .map(|text| toolbar_config_from_text(&text))
        .unwrap_or_default()
}

/// Persist the toolbar arrangement into `config_dir`. `I/O` error propagates
/// so the toolbar panel can report an honest refusal when the app data dir is
/// not writable; the parent directory must exist (the app bootstraps it).
pub fn save_toolbar_config(
    config_dir: &std::path::Path,
    cfg: &ToolbarConfig,
) -> std::io::Result<()> {
    std::fs::write(toolbar_config_path(config_dir), toolbar_config_as_text(cfg))
}

// ---------------------------------------------------------------------------
// KEYMAP-PARITY UI-KEYMAP-PRESET: which keyboard map the shell is in.
//
// The app has exactly TWO keymap presets: the shipped default (the one input
// table `app::input::KEY_BINDINGS` / `POINTER_BINDINGS` users have been
// trained on since wave B) and the SolidWorks-style preset (a parallel
// binding table so a SolidWorks-trained user's muscle memory resolves to the
// SAME command tokens -- decision #24's "copy workflows and keymaps, never
// pixel layout"). The choice persists as `keymap.conf` beside
// `prefs.conf` / `toolbar.conf` in the config dir, ready for the restart
// survival the etiquette acceptance demands. A fresh profile (no file) is
// the shipped default, exactly like the toolbar's fresh-profile rule.
// ---------------------------------------------------------------------------

/// The keymap preset the shell is in. DEFAULT is the shipped binding table;
/// SOLIDWORKS is the SolidWorks-muscle-memory table (see
/// `crates/oep-app/src/input.rs` for the tables themselves).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeymapPreset {
    /// The shipped default keymap (wave-B input table). The default.
    #[default]
    Default,
    /// The SolidWorks-style preset (parallel binding table, same tokens).
    SolidWorks,
}

impl KeymapPreset {
    /// Stable one-word id used in the persisted file and the report oracle.
    pub fn id(self) -> &'static str {
        match self {
            KeymapPreset::Default => "default",
            KeymapPreset::SolidWorks => "solidworks",
        }
    }

    /// Parse a persisted/id token back to a preset (unknown -> Default, never
    /// guess and never panic -- a hand-edited file cannot put the shell in a
    /// state the table does not define).
    pub fn parse(text: &str) -> KeymapPreset {
        match text.trim() {
            "solidworks" => KeymapPreset::SolidWorks,
            _ => KeymapPreset::Default,
        }
    }
}

/// The persisted keymap-preset record (`keymap.conf`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KeymapConfig {
    /// Which keymap preset is active.
    pub preset: KeymapPreset,
}

/// File name of the persisted keymap preset (`keymap.conf` beside
/// `toolbar.conf` / `prefs.conf` in the config dir).
pub const KEYMAP_CONFIG_FILE: &str = "keymap.conf";

/// Path of the persisted keymap-preset file inside `config_dir`.
pub fn keymap_config_path(config_dir: &std::path::Path) -> std::path::PathBuf {
    config_dir.join(KEYMAP_CONFIG_FILE)
}

/// Serialise the keymap preset to the persisted key=value text form.
pub fn keymap_config_as_text(cfg: &KeymapConfig) -> String {
    format!("preset={}\n", cfg.preset.id())
}

/// Parse the persisted text form back. Unknown or malformed lines are
/// ignored; `preset` falls back to the default on any missing or unparsable
/// value.
pub fn keymap_config_from_text(text: &str) -> KeymapConfig {
    let mut preset = KeymapPreset::Default;
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() == "preset" {
            preset = KeymapPreset::parse(value);
        }
    }
    KeymapConfig { preset }
}

/// Load the persisted keymap preset from `config_dir` (the shipped default
/// when the file is missing, unreadable, or does not parse - a fresh profile).
pub fn load_keymap_config(config_dir: &std::path::Path) -> KeymapConfig {
    std::fs::read_to_string(keymap_config_path(config_dir))
        .map(|text| keymap_config_from_text(&text))
        .unwrap_or_default()
}

/// Persist the keymap preset into `config_dir`. `I/O` error propagates so the
/// surface can report an honest refusal when the config dir is not writable;
/// the parent directory must exist (the app bootstraps it).
pub fn save_keymap_config(config_dir: &std::path::Path, cfg: &KeymapConfig) -> std::io::Result<()> {
    std::fs::write(keymap_config_path(config_dir), keymap_config_as_text(cfg))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The click-to-align flag defaults OFF (the patent-conservative default
    /// the orchestrator decision fixed; do not flip this without re-reading
    /// the vault decision record).
    #[test]
    fn nav_cube_click_to_align_defaults_off() {
        let settings = Settings::default();
        assert!(
            !settings.nav_cube_click_to_align,
            "the interaction flag must default off while US7782319B2 is in force"
        );
    }

    /// The help text exists, is one line, names the flag and why the default
    /// is conservative.
    #[test]
    fn help_text_explains_flag_and_conservative_default() {
        assert!(!NAV_CUBE_CLICK_TO_ALIGN_HELP.is_empty());
        assert!(
            NAV_CUBE_CLICK_TO_ALIGN_HELP
                .contains("nav_cube_click_to_align".trim_start_matches("Make "))
                || NAV_CUBE_CLICK_TO_ALIGN_HELP.contains("orientation cube")
        );
        // One line: no newlines in the published help text.
        assert!(!NAV_CUBE_CLICK_TO_ALIGN_HELP.contains('\n'));
    }

    /// Read/write round-trips through the egui context store with a real
    /// context.
    #[test]
    fn settings_round_trip_through_context_store() {
        let ctx = egui::Context::default();
        assert_eq!(read(&ctx), Settings::default());
        let flipped = Settings {
            nav_cube_click_to_align: true,
        };
        write(&ctx, &flipped);
        assert_eq!(read(&ctx), flipped);
    }

    /// The UI-G1 vault-target setting round-trips through its text form and
    /// through a file in a throwaway config dir (the "restart reopens the
    /// same vault" persistence contract the panel relies on).
    #[test]
    fn vault_config_round_trips_through_text_and_file() {
        let local = VaultConfig {
            target: VaultTarget::Local {
                path: std::path::PathBuf::from("/tmp/scratch/vault"),
            },
        };
        let remote = VaultConfig {
            target: VaultTarget::Remote {
                address: "http://192.168.0.101:8787".to_string(),
            },
        };
        let none = VaultConfig::default();

        for cfg in [&local, &remote, &none] {
            let parsed = vault_config_from_text(&vault_config_as_text(cfg));
            assert_eq!(&parsed, cfg, "text round trip");
        }

        let dir = std::env::temp_dir().join(format!(
            "isolith-vault-settings-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("test")
        ));
        std::fs::create_dir_all(&dir).expect("scratch config dir");
        save_vault_config(&dir, &local).expect("save local target");
        assert_eq!(
            load_vault_config(&dir),
            local,
            "persisted local target reloads"
        );
        save_vault_config(&dir, &remote).expect("save remote target");
        assert_eq!(
            load_vault_config(&dir),
            remote,
            "persisted remote target reloads"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A missing/unreadable vault.conf resolves to the None first-run target,
    /// and a malformed file falls back to None instead of guessing.
    #[test]
    fn vault_config_missing_or_malformed_falls_back_to_none() {
        let dir = std::env::temp_dir().join(format!(
            "isolith-vault-settings-missing-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("test")
        ));
        std::fs::create_dir_all(&dir).expect("scratch config dir");
        assert_eq!(load_vault_config(&dir), VaultConfig::default());
        std::fs::write(vault_config_path(&dir), "mode=warp\npath=/x\n").expect("write junk");
        assert_eq!(load_vault_config(&dir), VaultConfig::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---------------------------------------------------------------------
    // UI-H3 UI-TOOLBAR: the toolbar arrangement persists losslessly and an
    // arrangement survives a "restart" (save to disk, new load gets the same
    // bytes). Order is preserved - the acceptance's "arrangement survived a
    // restart" is the order coming back unchanged.
    // ---------------------------------------------------------------------

    /// The toolbar arrangement round-trips through its text form and through a
    /// file in a throwaway config dir, ORDER PRESERVED (the "restart reopens
    /// the same toolbar" persistence contract the toolbar panel relies on).
    #[test]
    fn toolbar_config_round_trips_through_text_and_file_preserving_order() {
        let custom = ToolbarConfig {
            commands: vec![
                "undo".to_string(),
                "redo".to_string(),
                "sk:solve".to_string(),
                "view:frame".to_string(),
            ],
        };
        let parsed = toolbar_config_from_text(&toolbar_config_as_text(&custom));
        assert_eq!(parsed, custom, "text round trip keeps order and names");

        let dir = std::env::temp_dir().join(format!(
            "isolith-toolbar-settings-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("test")
        ));
        std::fs::create_dir_all(&dir).expect("scratch config dir");
        save_toolbar_config(&dir, &custom).expect("save toolbar arrangement");
        assert_eq!(
            load_toolbar_config(&dir),
            custom,
            "persisted toolbar arrangement reloads (a restart sees the same order)"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A missing or hand-emptied toolbar.conf yields an empty arrangement (the
    /// toolbar panel resolves that to the shipped default), and a malformed
    /// `commands=` line falls back to empty instead of guessing.
    #[test]
    fn toolbar_config_missing_or_malformed_falls_back_to_empty() {
        let dir = std::env::temp_dir().join(format!(
            "isolith-toolbar-settings-missing-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("test")
        ));
        std::fs::create_dir_all(&dir).expect("scratch config dir");
        assert_eq!(load_toolbar_config(&dir), ToolbarConfig::default());
        std::fs::write(toolbar_config_path(&dir), "bogus=nonsense\n").expect("write junk");
        assert_eq!(load_toolbar_config(&dir), ToolbarConfig::default());
        std::fs::write(
            toolbar_config_path(&dir),
            "commands=undo,,redo,,sk:solve,\n",
        )
        .expect("write partially empty arrangement");
        assert_eq!(
            load_toolbar_config(&dir),
            ToolbarConfig {
                commands: vec![
                    "undo".to_string(),
                    "redo".to_string(),
                    "sk:solve".to_string()
                ]
            },
            "empty segments are dropped, valid order kept"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---------------------------------------------------------------------
    // UI-H4 UI-PREFS: the preferences record round-trips through text and a
    // "restart" (save then fresh load), fresh-profile defaults are light theme
    // and the documented cadence, and the cadence is bounded on load.
    // ---------------------------------------------------------------------

    fn prefs_scratch(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "isolith-prefs-{}-{tag}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("test")
        ));
        std::fs::create_dir_all(&dir).expect("scratch config dir");
        dir
    }

    #[test]
    fn prefs_defaults_are_light_mm_and_documented_cadence() {
        let cfg = PrefsConfig::default();
        assert_eq!(cfg.theme, oep_ui_theme::Mode::Light, "light is the default");
        assert_eq!(cfg.unit, "mm", "canonical millimetre is the default");
        assert_eq!(
            cfg.autosave_interval_ms, PREFS_AUTOSAVE_DEFAULT_MS,
            "the documented default cadence is 30s"
        );
        // The two surfaces ARE one: the prefs default literal IS the autosave
        // layer's shipped default (a single constant, re-exported -- they can
        // never drift by construction).
        assert_eq!(
            PREFS_AUTOSAVE_DEFAULT_MS,
            crate::app::autosave::AUTOSAVE_INTERVAL_MS
        );
        assert_eq!(PREFS_AUTOSAVE_MIN_MS, crate::app::autosave::MIN_INTERVAL_MS);
    }

    #[test]
    fn prefs_round_trip_through_text_and_file() {
        let custom = PrefsConfig {
            theme: oep_ui_theme::Mode::Dark,
            unit: "in".to_string(),
            autosave_interval_ms: 120_000,
        };
        let parsed = prefs_config_from_text(&prefs_config_as_text(&custom));
        assert_eq!(parsed, custom, "text round trip");
        assert_eq!(parsed.length_unit(), oep_geo::units::LengthUnit::Inch);

        let dir = prefs_scratch("roundtrip");
        save_prefs_config(&dir, &custom).expect("save prefs");
        assert_eq!(
            load_prefs_config(&dir),
            custom,
            "persisted prefs reload (a restart sees the same values)"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prefs_missing_or_malformed_falls_back_to_defaults_and_clamps() {
        let dir = prefs_scratch("fallback");
        assert_eq!(load_prefs_config(&dir), PrefsConfig::default());
        // Malformed lines (unknown theme/unit) are ignored; a valid numeric
        // cadence clamps into the documented bound (never below the floor).
        let parsed = prefs_config_from_text("theme=warp\nunit=parsec\nautosave_interval_ms=2\n");
        assert_eq!(parsed.theme, oep_ui_theme::Mode::Light);
        assert_eq!(parsed.unit, "mm");
        assert_eq!(
            parsed.autosave_interval_ms, PREFS_AUTOSAVE_MIN_MS,
            "a 2 ms cadence clamps to the 1 s floor"
        );
        let big = prefs_config_from_text("autosave_interval_ms=99999999\n");
        assert_eq!(big.autosave_interval_ms, PREFS_AUTOSAVE_MAX_MS);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---------------------------------------------------------------------
    // UI-H4 update-check seam: the toggle writes/reads the SAME persisted
    // settings file the checker resolves (decision #20), preserving any
    // existing fields byte-for-byte when flipping the flag.
    // ---------------------------------------------------------------------

    // The env override (`OEP_UPDATE_SETTINGS`) is owned by oep-update, which
    // resolves the same tier-3 file; its suite already proves the precedence
    // (tests/update_channel.rs: env_clear + env("OEP_UPDATE_SETTINGS")
    // against the checker's own resolution order). Do NOT mutate the
    // process-global env here: this test binary compiles `settings` twice
    // (intentional `duplicate_mod` in tests/nav_cube.rs), so a set_var in one
    // copy races a sibling's resolve in the other. Pin the default path only;
    // the oep-app seam is written to honour the checker's order by
    // construction (it reads the same env first).
    #[test]
    fn update_check_path_resolves_to_config_dir_by_default() {
        assert_eq!(
            update_check_config_path(std::path::Path::new("/tmp")),
            std::path::PathBuf::from("/tmp/update-check.json"),
            "default (no OEP_UPDATE_SETTINGS): config-dir/update-check.json, \
             the checker's tier-3 file, by the same resolution order oep-update owns"
        );
    }

    #[test]
    fn update_check_toggle_round_trips_and_preserves_other_fields() {
        let dir = prefs_scratch("toggle");
        // Fresh: never-configured is off.
        assert_eq!(
            load_update_check_pref(&dir),
            UpdateCheckPref { enabled: false }
        );
        // Enable: canonical persisted shape.
        save_update_check_pref(&dir, true).expect("enable");
        assert_eq!(
            load_update_check_pref(&dir),
            UpdateCheckPref { enabled: true }
        );
        let text = std::fs::read_to_string(update_check_config_path(&dir)).unwrap();
        assert!(text.contains("\"enabled\": true"), "file content: {text}");

        // Flip off through the same seam: the flag flips, other fields stay.
        save_update_check_pref(&dir, false).expect("disable");
        let text = std::fs::read_to_string(update_check_config_path(&dir)).unwrap();
        assert!(text.contains("\"enabled\": false"), "file content: {text}");
        assert!(
            text.contains("\"source\": null"),
            "source preserved: {text}"
        );
        assert_eq!(
            load_update_check_pref(&dir),
            UpdateCheckPref { enabled: false }
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn update_check_flip_canaries_fields() {
        // A file with extra fields must keep them byte-for-byte when the flag
        // is flipped (the checker reads source/public_key from the same file).
        let dir = prefs_scratch("preserve");
        let seeded = "{\n  \"enabled\": true,\n  \"source\": {\"url\": \"https://x/b.json\"},\n  \"public_key\": \"aa\"\n}\n";
        std::fs::write(update_check_config_path(&dir), seeded).unwrap();
        save_update_check_pref(&dir, false).expect("disable");
        let text = std::fs::read_to_string(update_check_config_path(&dir)).unwrap();
        assert!(text.contains("\"enabled\": false"), "flag flipped: {text}");
        assert!(
            text.contains("\"source\": {\"url\": \"https://x/b.json\"}"),
            "source preserved: {text}"
        );
        assert!(
            text.contains("\"public_key\": \"aa\""),
            "pubkey preserved: {text}"
        );
        assert_eq!(
            load_update_check_pref(&dir),
            UpdateCheckPref { enabled: false }
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---------------------------------------------------------------------
    // UI-H4 one-off disable-offer ledger (decision #20: offer once, answer
    // persists, never re-asks a condition that has been answered).
    // ---------------------------------------------------------------------

    #[test]
    fn offer_ledger_answers_persist_and_pending_respects_them() {
        let dir = prefs_scratch("offer");
        assert!(offer_pending(&dir, OfferCondition::Unreachable));
        assert!(offer_pending(&dir, OfferCondition::Untrusted));

        record_offer_answer(&dir, OfferCondition::Unreachable, OfferAnswer::Declined).unwrap();
        assert!(
            !offer_pending(&dir, OfferCondition::Unreachable),
            "declined unreachable never re-asks"
        );
        assert!(
            offer_pending(&dir, OfferCondition::Untrusted),
            "an unrelated condition still offers"
        );

        // A brand-new ledger over the same file sees the persisted answer.
        record_offer_answer(&dir, OfferCondition::Untrusted, OfferAnswer::Accepted).unwrap();
        assert!(!offer_pending(&dir, OfferCondition::Untrusted));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn offer_ledger_file_is_shareable_with_oep_update() {
        // The ledger file shape (schema + per-condition key) is exactly what
        // oep_update::offer persists; assert the written bytes carry the
        // schema and the condition keys the checker surfaces use.
        let dir = prefs_scratch("offershare");
        record_offer_answer(&dir, OfferCondition::Unreachable, OfferAnswer::Accepted).unwrap();
        let text = std::fs::read_to_string(update_offers_path(&dir)).unwrap();
        assert!(text.contains("isolith.update-offers.v1"), "schema: {text}");
        assert!(
            text.contains("\"unreachable\": \"Accepted\""),
            "answer: {text}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---------------------------------------------------------------------
    // UI-H5 UI-ONBOARDING: the first-run completion flag round-trips through
    // text and a "restart" (save then fresh load), and a fresh profile (no
    // file) resolves to NOT done so the guidance shows exactly once.
    // ---------------------------------------------------------------------

    #[test]
    fn onboarding_done_round_trips_through_text_and_file() {
        let done = OnboardingConfig { done: true };
        let parsed = onboarding_config_from_text(&onboarding_config_as_text(&done));
        assert_eq!(parsed, done, "text round trip");

        let dir = prefs_scratch("onboarding");
        save_onboarding_config(&dir, &done).expect("save onboarding completion");
        assert_eq!(
            load_onboarding_config(&dir),
            done,
            "persisted completion reloads (a restart sees done)"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn onboarding_fresh_profile_is_not_done_and_corrupt_file_stays_not_done() {
        let dir = prefs_scratch("onboarding-fresh");
        // A missing file is a fresh profile: not done (guidance shows once).
        assert_eq!(load_onboarding_config(&dir), OnboardingConfig::default());
        // A malformed file falls back to not done instead of guessing.
        std::fs::write(onboarding_config_path(&dir), "done=banana\n").expect("write junk");
        assert_eq!(load_onboarding_config(&dir), OnboardingConfig::default());
        // Unknown lines do not flip the flag.
        std::fs::write(onboarding_config_path(&dir), "guide=yes\nstep=2\n").expect("write junk");
        assert_eq!(load_onboarding_config(&dir), OnboardingConfig::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---------------------------------------------------------------------
    // KEYMAP-PARITY UI-KEYMAP-PRESET: the keymap-preset record round-trips
    // through text and a "restart" (save then fresh load), a fresh profile
    // (no file) is the shipped default keymap, and an unknown/blank preset
    // token falls back to default instead of guessing.
    // ---------------------------------------------------------------------

    #[test]
    fn keymap_config_fresh_profile_is_shipped_default() {
        let dir = prefs_scratch("keymap-fresh");
        assert_eq!(load_keymap_config(&dir), KeymapConfig::default());
        assert_eq!(KeymapConfig::default().preset, KeymapPreset::Default);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keymap_config_round_trips_through_text_and_file() {
        let solidworks = KeymapConfig {
            preset: KeymapPreset::SolidWorks,
        };
        assert_eq!(keymap_config_as_text(&solidworks), "preset=solidworks\n");
        assert_eq!(
            keymap_config_from_text(&keymap_config_as_text(&solidworks)),
            solidworks,
            "text round trip"
        );

        let dir = prefs_scratch("keymap-roundtrip");
        save_keymap_config(&dir, &solidworks).expect("save keymap preset");
        assert_eq!(
            load_keymap_config(&dir),
            solidworks,
            "persisted keymap preset reloads (a restart sees the SolidWorks preset)"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keymap_config_unknown_or_malformed_falls_back_to_default() {
        // Unknown preset id -> default (never guess, never panic).
        assert_eq!(
            keymap_config_from_text("preset=banana\n").preset,
            KeymapPreset::Default
        );
        // Unknown lines are ignored; no preset line stays default.
        assert_eq!(
            keymap_config_from_text("bogus=nonsense\n").preset,
            KeymapPreset::Default
        );
        // The default record serialises stably and reparses identically.
        assert_eq!(
            keymap_config_from_text(&keymap_config_as_text(&KeymapConfig::default())),
            KeymapConfig::default()
        );
    }
}
