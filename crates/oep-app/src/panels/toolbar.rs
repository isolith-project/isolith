//! UI-H3 UI-TOOLBAR: the main command toolbar - flat, single-row, customisable
//! (wave H).
//!
//! The toolbar is the surface a daily user tunes once and then relies on for
//! years, so everything here is organised around two provable directions:
//!
//! - **customisation persists**: the arrangement (an ordered list of
//!   registered command names, scoped per user, never per document) lives in
//!   the SAME settings surface the rest of the shell uses - `settings.rs`, a
//!   key=value text file in the config directory every other persisted setting
//!   already writes to. There is exactly one default arrangement definition in
//!   the whole tree: [`DEFAULT_TOOLBAR`]. A fresh profile starts with it, and
//!   Reset restores it, so "reset" can never silently produce a slightly
//!   different toolbar from the one a fresh launch shows.
//! - **reset matches the default byte for byte**: resetting rebuilds the
//!   arrangement from [`default_arrangement`], validates every entry against
//!   the command registry, and refuses to persist a broken default. The test
//!   serialises both the reset result and the freshly generated default and
//!   diffs them - never an eyeballed screenshot.
//!
//! Undo safety: removing a command from the toolbar NEVER unregisters it. The
//! command stays in the registry, so it remains reachable from the command
//! palette and any menu (UI-H1 proved that for the whole registry). Each
//! removal drops a plain note naming the command and the surface it is still
//! reachable from, so a user is never left guessing whether they deleted the
//! command itself.
//!
//! Surface discipline (the card's IP constraint): this is a FLAT SINGLE ROW.
//! There are no tabs, no grouped ribbon bands, no adaptive collapsing band.
//! When customising, the edit controls open in a transient overlay (the same
//! pattern as the command palette and the keymap overlay), so the toolbar
//! itself never becomes a ribbon.
//!
//! The toolbar is rendered as flow content of the existing top strip (the
//! "command palette host" region - the shell's one persistent button panel):
//! one flat row inside the strip's existing horizontal, so it adds no new
//! region, no new AccessKit pane, and no geometry change to the locked
//! five-region layout (the toolbar row shares the strip's height with the
//! heading row already there).
//!
//! `crates/oep-app/tests/toolbar.rs` drives the real `App` through
//! `egui_kittest` and reads a plain-`String` report oracle published under
//! [`REPORT_KEY`], exactly like the palette and keymap panels - so the test
//! observes the app's real per-context state, never a stub.

use eframe::egui;

use super::settings::{self, ToolbarConfig};

#[path = "../commands.rs"]
#[allow(dead_code)]
#[allow(unused_imports)]
#[allow(clippy::duplicate_mod)]
mod commands;

/// Key under which the live toolbar arrangement + report live in the egui
/// context store (one instance per `egui::Context`, matching the palette).
const STATE_KEY: &str = "ui_h3_toolbar_state";

/// Key under which the plain-`String` report oracle is published for the
/// harness (same cross-`#[path]`-safe pattern as the palette's REPORT_KEY).
pub const REPORT_KEY: &str = "ui_h3_toolbar_report";

/// The config directory the toolbar persists into (the same one the layout
/// settings use - `crate::config::layout_path`'s parent).
fn config_dir() -> std::path::PathBuf {
    crate::config::layout_path()
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_default()
}

/// The SINGLE default toolbar arrangement in the tree: canonical command names
/// in shipped order. A fresh profile (no toolbar.conf) starts with exactly
/// this, and Reset restores exactly this. There is no second copy anywhere:
/// the settings layer stores only what the user changed, and an empty stored
/// arrangement resolves back to this definition.
pub const DEFAULT_TOOLBAR: &[&str] = &["undo", "redo", "sk:solve", "view:frame", "search", "save"];

/// The shipped default arrangement, as owned strings. This is THE definition a
/// fresh profile starts with; resetting calls this, so both always agree.
pub fn default_arrangement() -> Vec<String> {
    DEFAULT_TOOLBAR.iter().map(|s| s.to_string()).collect()
}

/// Serialise an arrangement the same way the settings layer does (one
/// `commands=` line). This single serializer is what makes "reset restores the
/// default byte for byte" testable: both the reset result and the freshly
/// generated default flow through it, so equality of these strings is byte
/// equality, never eyeballing.
#[allow(dead_code)]
pub fn arrangement_serialized(commands: &[String]) -> String {
    settings::toolbar_config_as_text(&ToolbarConfig {
        commands: commands.to_vec(),
    })
}

/// The freshly generated shipped-default arrangement, serialised. The reset
/// test diffs the reset result against this exact text.
#[allow(dead_code)]
pub fn default_serialized() -> String {
    arrangement_serialized(&default_arrangement())
}

/// Short human label for a toolbar button: the command's canonical name is too
/// long for a button, so use its summary's first few words as a compact label
/// (registry-derived, never a second hand-written list).
pub fn button_label(name: &str) -> String {
    let summary = oep_shell::commands::find(name)
        .map(|spec| spec.summary)
        .unwrap_or(name);
    let mut words = summary.split_whitespace();
    let mut label = words.next().unwrap_or(name).to_string();
    for word in words.take(2) {
        label.push(' ');
        label.push_str(word);
    }
    if label.len() > 26 {
        label.truncate(25);
        label.push('~');
    }
    label
}

/// Per-app toolbar state, kept in the egui context data store (the only place
/// this card may keep mutable state without editing `app.rs` data structures).
#[derive(Clone, Debug, PartialEq, Default)]
struct ToolbarState {
    /// The live arrangement, in display order. Empty before first load.
    commands: Vec<String>,
    /// Whether the transient customise overlay is open.
    customizing: bool,
    /// The last honest note (routed outcome, removal note, reset note).
    note: Option<String>,
}

fn read_state(ctx: &egui::Context) -> ToolbarState {
    ctx.data(|d| d.get_temp(egui::Id::unique(STATE_KEY)))
        .unwrap_or_default()
}

fn write_state(ctx: &egui::Context, state: &ToolbarState) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(STATE_KEY), state.clone()));
    let default_flags = if state.commands == default_arrangement() {
        1
    } else {
        0
    };
    let text = format!(
        "commands={}\nis_default={}\ncustomizing={}\nnote={}",
        state.commands.join(","),
        default_flags,
        u8::from(state.customizing),
        state.note.as_deref().unwrap_or_default()
    );
    ctx.data_mut(|d| d.insert_temp::<String>(egui::Id::unique(REPORT_KEY), text));
}

/// The panel's plain-`String` oracle, read by the harness exactly like the
/// palette's report: `commands=<csv>`, `is_default=0|1`, `customizing=0|1`,
/// `note=<last note>`.
#[allow(dead_code)]
pub fn report(ctx: &egui::Context) -> String {
    ctx.data(|d| d.get_temp::<String>(egui::Id::unique(REPORT_KEY)))
        .unwrap_or_default()
}

/// The serialised text currently persisted on disk (read back exactly as a
/// restart would see it). Quoted by the persistence acceptance. Harness-facing,
/// so dead in the binary build alone.
#[allow(dead_code)]
pub fn persisted_text() -> String {
    std::fs::read_to_string(settings::toolbar_config_path(&config_dir())).unwrap_or_default()
}

/// Load the arrangement from the settings surface. An absent or empty file
/// resolves to the shipped default (the fresh-profile rule) WITHOUT writing
/// anything - the default is never persisted as something else.
fn load_once(state: &mut ToolbarState) {
    if !state.commands.is_empty() {
        return;
    }
    let stored = settings::load_toolbar_config(&config_dir());
    let normalized: Vec<String> = stored
        .commands
        .iter()
        .filter(|name| oep_shell::commands::find(name).is_some())
        .cloned()
        .collect();
    state.commands = if normalized.is_empty() {
        default_arrangement()
    } else {
        normalized
    };
}

/// Persist the current arrangement to the settings surface (same config dir,
/// same key=value text discipline as the layout and vault settings).
fn persist(state: &ToolbarState) {
    let _ = settings::save_toolbar_config(
        &config_dir(),
        &ToolbarConfig {
            commands: state.commands.clone(),
        },
    );
}

/// Whether a command is currently on the toolbar (harness-facing, so dead in
/// the binary build alone - the same pattern as every panel oracle).
#[allow(dead_code)]
pub fn has_command(ctx: &egui::Context, name: &str) -> bool {
    let state = read_state(ctx);
    state.commands.iter().any(|c| c == name)
}

/// Add a registered command to the toolbar (no-op if it is not registered or
/// already present).
fn add_command(ctx: &egui::Context, state: &mut ToolbarState, name: &str) {
    if oep_shell::commands::find(name).is_none() {
        state.note = Some(format!("cannot add '{name}': not a registered command"));
        write_state(ctx, state);
        return;
    }
    if state.commands.iter().any(|c| c == name) {
        state.note = Some(format!("'{name}' is already on the toolbar"));
        write_state(ctx, state);
        return;
    }
    state.commands.push(name.to_string());
    state.note = Some(format!("added '{name}' to the toolbar"));
    persist(state);
    write_state(ctx, state);
}

/// Remove a command from the toolbar. The command itself is NEVER removed -
/// it stays in the registry and remains reachable from the command palette
/// and menus. The note says so plainly, naming the surface it is still
/// reachable from (the card's undo-safety leg).
fn remove_and_note(ctx: &egui::Context, state: &mut ToolbarState, name: &str) {
    let before = state.commands.len();
    state.commands.retain(|c| c != name);
    let removed = state.commands.len() != before;
    let note = if removed {
        format!(
            "removed '{name}' from the toolbar. The command is unchanged and is still \
             reachable from the command palette (Ctrl+L) and any menu."
        )
    } else {
        format!("'{name}' is not on the toolbar")
    };
    state.note = Some(note);
    persist(state);
    write_state(ctx, state);
}

/// Move a command one slot left (earlier in the row). No-op for the first
/// entry.
fn move_left(ctx: &egui::Context, state: &mut ToolbarState, index: usize) {
    if index == 0 || index >= state.commands.len() {
        return;
    }
    state.commands.swap(index, index - 1);
    state.note = Some(format!("moved '{}' left", state.commands[index]));
    persist(state);
    write_state(ctx, state);
}

/// Move a command one slot right (later in the row). No-op for the last entry.
fn move_right(ctx: &egui::Context, state: &mut ToolbarState, index: usize) {
    if index + 1 >= state.commands.len() {
        return;
    }
    state.commands.swap(index, index + 1);
    state.note = Some(format!("moved '{}' right", state.commands[index]));
    persist(state);
    write_state(ctx, state);
}

/// Reset to the shipped default, byte for byte. Every default entry is first
/// validated against the registry; a broken default (hand-edited) is REFUSED
/// with a named error instead of silently persisting a wrong toolbar - this is
/// the guard the falsification exercises.
fn reset(ctx: &egui::Context, state: &mut ToolbarState) {
    let fresh = default_arrangement();
    let broken: Vec<&String> = fresh
        .iter()
        .filter(|name| oep_shell::commands::find(name).is_none())
        .collect();
    if !broken.is_empty() {
        state.note = Some(format!(
            "reset refused: default arrangement lists unregistered commands: {}",
            broken
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
        write_state(ctx, state);
        return;
    }
    state.commands = fresh;
    state.note = Some(format!(
        "toolbar reset to the shipped default ({} commands, in shipped order)",
        state.commands.len()
    ));
    persist(state);
    write_state(ctx, state);
}

/// The always-visible flat single-row toolbar, rendered as flow content of the
/// top strip (the shell's existing button panel). Wired from app.rs inside the
/// palette-host region, so no new region and no new pane enter the shell.
///
/// One horizontal row of command buttons, each routing through the SAME
/// registry-routing `dispatch` seam the command palette uses (a toolbar button
/// and the same command typed in the palette speak one language), plus a
/// Customise toggle and a Reset control.
pub fn strip(ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let mut state = read_state(&ctx);
    load_once(&mut state);

    ui.horizontal(|ui| {
        let mut clicked: Option<String> = None;
        for name in state.commands.clone() {
            let label = button_label(&name);
            let resp = ui.add(egui::Button::new(egui::RichText::new(&label).size(11.0)));
            if resp.clicked() {
                clicked = Some(name.clone());
            }
            resp.on_hover_text(name);
        }
        if let Some(name) = clicked {
            let routed = commands::dispatch(&name);
            state.note = Some(match routed {
                commands::Routed::Unknown { message, .. } => {
                    format!("no route for '{name}': {message}")
                }
                commands::Routed::Registered { lane, .. } => format!("'{name}' routed - {lane}"),
            });
            write_state(&ctx, &state);
        }

        ui.add_space(4.0);
        let customise_label = if state.customizing {
            "Done"
        } else {
            "Customise"
        };
        if ui
            .button(egui::RichText::new(customise_label).size(11.0))
            .clicked()
        {
            state.customizing = !state.customizing;
            write_state(&ctx, &state);
        }
        if !state.customizing
            && ui
                .button(
                    egui::RichText::new(crate::app::panels::i18n::t(ui.ctx(), "Reset")).size(11.0),
                )
                .on_hover_text(crate::app::panels::i18n::t(
                    ui.ctx(),
                    "Restore the shipped default arrangement",
                ))
                .clicked()
        {
            reset(&ctx, &mut state);
            ui.ctx().request_repaint();
        }
    });

    // Publish the report oracle every frame (the loaded arrangement + flags),
    // exactly how the palette publishes its report - a test reads it after a
    // quiet frame too, not only after a mutation. Runs AFTER the overlay so a
    // mutation inside it is what gets published.
    write_state(&ctx, &state);
}

/// Draw the customise overlay when the toolbar is in customising mode. Called
/// from app.rs at the top level (after the central panel), the same slot the
/// keymap/palette overlays use, so the Area is not clipped by a region rect.
pub fn overlay(ctx: &egui::Context) {
    let state = read_state(ctx);
    if !state.customizing {
        return;
    }
    let mut st = state;
    egui::Area::new(egui::Id::unique("ui_h3_toolbar_customize"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 36.0))
        .constrain(true)
        .fade_in(false)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(540.0);
                ui.set_max_height(ui.ctx().viewport_rect().height() * 0.6);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.label(
                        crate::theme::heading(
                            crate::theme::mode_of(ui),
                            crate::app::panels::i18n::t(ui.ctx(), "Customise toolbar"),
                        )
                        .size(13.0),
                    );
                    ui.label(
                        egui::RichText::new(
                            "Add a command, remove or reorder, or reset to the shipped default.",
                        )
                        .weak()
                        .size(11.0),
                    );
                    ui.add_space(4.0);

                    // Current arrangement rows: name + move / remove controls.
                    let commands = st.commands.clone();
                    for (index, name) in commands.iter().enumerate() {
                        let can_left = index > 0;
                        let can_right = index + 1 < commands.len();
                        ui.horizontal(|ui| {
                            ui.monospace(egui::RichText::new(name).size(11.0));
                            ui.add_space(4.0);
                            if ui
                                .add_enabled(
                                    can_left,
                                    egui::Button::new(
                                        egui::RichText::new(format!("Move {name} left")).size(10.0),
                                    ),
                                )
                                .clicked()
                            {
                                move_left(ctx, &mut st, index);
                            }
                            if ui
                                .add_enabled(
                                    can_right,
                                    egui::Button::new(
                                        egui::RichText::new(format!("Move {name} right"))
                                            .size(10.0),
                                    ),
                                )
                                .clicked()
                            {
                                move_right(ctx, &mut st, index);
                            }
                            if ui
                                .button(egui::RichText::new(format!("Remove {name}")).size(10.0))
                                .on_hover_text(format!(
                                    "Remove {name} from the toolbar (the command itself stays)"
                                ))
                                .clicked()
                            {
                                remove_and_note(ctx, &mut st, name);
                            }
                        });
                    }
                    ui.add_space(4.0);

                    // Add: every registered command not already on the toolbar.
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new(crate::app::panels::i18n::t(ui.ctx(), "Add:"))
                                .size(11.0),
                        );
                        for spec in oep_shell::commands::commands() {
                            if st.commands.iter().any(|c| c == spec.name) {
                                continue;
                            }
                            if ui
                                .button(egui::RichText::new(spec.name).size(10.0))
                                .on_hover_text(spec.summary)
                                .clicked()
                            {
                                add_command(ctx, &mut st, spec.name);
                            }
                        }
                    });
                    ui.add_space(4.0);

                    // Reset to shipped default.
                    if ui
                        .button(
                            egui::RichText::new(crate::app::panels::i18n::t(
                                ui.ctx(),
                                "Reset to shipped default",
                            ))
                            .size(11.0),
                        )
                        .clicked()
                    {
                        reset(ctx, &mut st);
                    }
                    ui.add_space(2.0);

                    // The honest note: routed outcome, removal reachability,
                    // or reset confirmation.
                    if let Some(note) = &st.note {
                        ui.separator();
                        ui.label(egui::RichText::new(note).weak().size(11.0));
                    }
                });
            });
        });
    write_state(ctx, &st);
}
