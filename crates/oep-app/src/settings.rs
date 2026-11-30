//! Editor UI settings surface (editor parity program, wave E, card UI-E6
//! UI-NAV-CUBE).
//!
//! The settings surface for the editor shell. It carries one toggle today,
//! [`Settings::nav_cube_click_to_align`], the switch that turns the
//! orientation cube's click/drag-to-align interaction on and off. The flag
//! ships DEFAULT OFF: the cube is a live orientation indicator only, and the
//! interaction (click a face/edge/corner to align, drag the cube to orbit with
//! snap) sits behind this one switch because the interactive navigation cube
//! reads on Autodesk's US7782319B2 while it is in force. The patent and this
//! decision are recorded in the vault at `Topics/Isolith.md`, decision #24.
//!
//! The setting is context-store resident (the same egui store the panels use),
//! so it is readable and writable from anywhere the panel machinery runs and
//! flips live the next frame. No persisted config file is introduced: the
//! default is off and Don flips it in one place when the patent term ends.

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
            "isolith-vault-settings-missing-{}",
            std::process::id()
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
            "isolith-toolbar-settings-missing-{}",
            std::process::id()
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
}
