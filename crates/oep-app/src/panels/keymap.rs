//! UI-H2 UI-KEYMAP: the context-true keyboard reference (wave H).
//!
//! The `?` overlay and the footer hint line are both GENERATED from the
//! command registry (the one input table `crate::app::input` plus the
//! `oep_shell::commands` metadata it speaks), filtered to the context the
//! user is actually in. Nothing here hand-writes a key list: every row exists
//! because a `Binding` row exists in `input::all_bindings()` and a registered
//! command validates the token, so the overlay cannot drift from truth the
//! way a hand-maintained help sheet can. `crates/oep-app/tests/keymap.rs`
//! asserts that property both directions for every context.
//!
//! Context model:
//! - [`Context::Viewport`] - plain interactive viewport, no sketch plane.
//! - [`Context::Sketch`]   - a sketch datum plane is active (draw tool keys
//!   are live; the sketch-command bindings `sk` / `feat` are active here and
//!   nowhere else).
//! - [`Context::Drafting`] - the drawing-sheet surface is the active surface.
//!   The one input table currently binds no drafting-specific command keys,
//!   so this context's key set is the same global set as the viewport's; a
//!   drafting card that adds bound commands slots them into the same
//!   [`surface_of`] machinery and they start appearing here automatically.
//!
//! Surfaces (the grouping headers): each binding token belongs to exactly one
//! surface ([`surface_of`]), and only the Sketch surface is context-gated -
//! the sketch commands are inert without a plane, so listing "Solve Sketch" /
//! "Feature" in a plain viewport would break the "never a key that is not
//! active here" rule. The footer hints are chosen by the registry's
//! [`commands::HINT_PRIORITY`](oep_shell::commands::HINT_PRIORITY) table
//! (`three to five keys`, lower number = more prominent), filtered to the
//! current context.
//!
//! Interaction: `?` toggles the overlay (text `?` or Shift+Slash), and so
//! does the "Keys (?)" control in the command-palette host strip (wired in
//! `app.rs`). Escape closes it; both paths restore keyboard focus to the
//! surface that opened it. State lives in the egui context store exactly like
//! the palette, so every harness is isolated and the panel stays addressable
//! without editing `app.rs` data structures.

use eframe::egui;

use crate::app::input::{Binding, EventShape, Mods};

// The keymap's per-app state in the egui data store (one instance per
// `egui::Context`, matching the palette's pattern).
const STATE_KEY: &str = "ui_h2_keymap_state";
/// Key under which the overlay/footer strings are published for the harness
/// (same cross-`#[path]`-safe `String` oracle pattern as the palette).
pub const REPORT_KEY: &str = "ui_h2_keymap_report";

/// The contexts the keymap can be asked about, in display order. Every
/// context is exercised by `crates/oep-app/tests/keymap.rs`; the runtime
/// current one comes from [`current_context`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Context {
    /// Plain interactive viewport (no sketch plane, drafting surface not the
    /// pointer's home). The default; sketch-gated keys are absent here.
    Viewport,
    /// A sketch datum plane is active - sketch-command bindings are live.
    Sketch,
    /// The drawing-sheet surface is the active surface.
    Drafting,
}

impl Context {
    /// Every context, for the anti-drift test and any whole-model iteration.
    pub const ALL: [Context; 3] = [Context::Viewport, Context::Sketch, Context::Drafting];

    /// Short stable label for each context (report oracle / tests).
    pub fn label(self) -> &'static str {
        match self {
            Context::Viewport => "viewport",
            Context::Sketch => "sketch",
            Context::Drafting => "drafting",
        }
    }
}

/// One row shown in the overlay or footer: the rendered key, the binding's
/// human label and the registered command token it resolves to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyRow {
    /// Rendered key, e.g. "Ctrl+Shift+Z" or "Left".
    pub key: String,
    /// Binding label from the one input table, e.g. "Undo".
    pub label: &'static str,
    /// The dispatch token this binding speaks (validated by oep-shell).
    pub token: &'static str,
}

/// One group of the overlay: a surface header plus its rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceGroup {
    /// Grouping header, e.g. "Edit".
    pub surface: &'static str,
    /// The rows in this surface (binding-table order).
    pub rows: Vec<KeyRow>,
}

/// The surface a binding token belongs to (grouping, and the context gate).
/// Returns `None` only for a token that is not a binding token at all; every
/// token spoken by the input table classifies, asserted by the keymap test
/// (a new binding with no surface would otherwise be silently dropped).
pub fn surface_of(token: &str) -> Option<&'static str> {
    match token {
        "undo" | "redo" => Some("Edit"),
        "view" => Some("View"),
        "sk" | "feat" => Some("Sketch"),
        "assem" => Some("Assembly"),
        "load" | "save" | "export" => Some("File"),
        "props" | "journal" | "vars" => Some("Inspect"),
        "editor" => Some("Session"),
        "search" | "help" => Some("Help"),
        _ => None,
    }
}

/// Whether a binding is live in a context. Only the sketch surface is
/// context-gated: `sk` / `feat` (Solve Sketch, Feature) do nothing without a
/// plane, so they appear in [`Context::Sketch`] only. Every other surface is
/// a global command binding and stays active everywhere, including a drawing
/// sheet (drafting binds no own command keys today - see the module doc).
pub fn binding_active_in(context: Context, token: &str) -> bool {
    match surface_of(token) {
        Some("Sketch") => context == Context::Sketch,
        Some(_) => true,
        None => false,
    }
}

/// Render one binding's event as a human key string.
pub fn key_text(binding: &Binding) -> String {
    match binding.event {
        EventShape::Key { key, mods } => format!("{}{}", modifier_prefix(mods), key_name(key)),
        EventShape::Pointer { button, mods } => {
            format!("{}{}", modifier_prefix(mods), pointer_name(button))
        }
    }
}

fn modifier_prefix(mods: Mods) -> &'static str {
    match (mods.command, mods.shift, mods.alt) {
        (true, true, false) => "Ctrl+Shift+",
        (true, false, false) => "Ctrl+",
        (false, true, false) => "Shift+",
        (false, false, false) => "",
        (true, true, true) => "Ctrl+Shift+Alt+",
        (true, false, true) => "Ctrl+Alt+",
        (false, true, true) => "Shift+Alt+",
        (false, false, true) => "Alt+",
    }
}

fn key_name(key: egui::Key) -> &'static str {
    match key {
        egui::Key::A => "A",
        egui::Key::B => "B",
        egui::Key::C => "C",
        egui::Key::D => "D",
        egui::Key::E => "E",
        egui::Key::F => "F",
        egui::Key::G => "G",
        egui::Key::H => "H",
        egui::Key::I => "I",
        egui::Key::J => "J",
        egui::Key::K => "K",
        egui::Key::L => "L",
        egui::Key::M => "M",
        egui::Key::N => "N",
        egui::Key::O => "O",
        egui::Key::P => "P",
        egui::Key::Q => "Q",
        egui::Key::R => "R",
        egui::Key::S => "S",
        egui::Key::T => "T",
        egui::Key::U => "U",
        egui::Key::V => "V",
        egui::Key::W => "W",
        egui::Key::X => "X",
        egui::Key::Y => "Y",
        egui::Key::Z => "Z",
        egui::Key::Enter => "Enter",
        egui::Key::Space => "Space",
        egui::Key::Tab => "Tab",
        egui::Key::Backspace => "Backspace",
        egui::Key::Escape => "Esc",
        egui::Key::Slash => "/",
        egui::Key::F1 => "F1",
        egui::Key::F2 => "F2",
        egui::Key::F3 => "F3",
        egui::Key::F4 => "F4",
        egui::Key::F5 => "F5",
        egui::Key::F6 => "F6",
        egui::Key::F7 => "F7",
        egui::Key::F8 => "F8",
        egui::Key::F9 => "F9",
        egui::Key::F10 => "F10",
        egui::Key::F11 => "F11",
        egui::Key::F12 => "F12",
        egui::Key::ArrowUp => "Up",
        egui::Key::ArrowDown => "Down",
        egui::Key::ArrowLeft => "Left",
        egui::Key::ArrowRight => "Right",
        egui::Key::Home => "Home",
        egui::Key::End => "End",
        egui::Key::PageUp => "PgUp",
        egui::Key::PageDown => "PgDn",
        egui::Key::Insert => "Ins",
        egui::Key::Delete => "Del",
        egui::Key::Minus => "-",
        egui::Key::Plus => "+",
        egui::Key::Equals => "=",
        _ => "Key",
    }
}

fn pointer_name(button: egui::PointerButton) -> &'static str {
    match button {
        egui::PointerButton::Primary => "Left",
        egui::PointerButton::Secondary => "Right",
        egui::PointerButton::Middle => "Middle",
        egui::PointerButton::Extra1 => "X1",
        egui::PointerButton::Extra2 => "X2",
    }
}

/// The overlay/footer rows for a context, generated from the one input table
/// filtered to commands active here, grouped by surface in a stable order.
/// This is the single derivation: the overlay renderer, the footer line and
/// the anti-drift test all call it, so they can never disagree.
///
/// (KEYMAP-PARITY) This is the DEFAULT-preset derivation - the shipped keymap.
/// The runtime overlay/footer call [`key_rows_for_preset`] with the live
/// preset, and the default (no preset on) is exactly these rows, so the
/// shipped keymap is untouched and a reset restores it byte for byte.
/// `dead_code` in the binary build: the runtime uses the preset-aware form;
/// the anti-drift suite exercises this default form directly (the same
/// pattern as every panel oracle).
#[allow(dead_code)]
pub fn key_rows(context: Context) -> Vec<SurfaceGroup> {
    key_rows_for_preset(context, crate::app::panels::settings::KeymapPreset::Default)
}

/// The overlay/footer rows for a context under the ACTIVE keymap preset: the
/// default preset renders [`key_rows`] exactly; the SolidWorks preset renders
/// the parallel table through the same surface grouping and context gating,
/// so a SolidWorks-trained user sees their familiar keys resolving to the
/// same registered commands (and never a key that is not active here).
pub fn key_rows_for_preset(
    context: Context,
    preset: crate::app::panels::settings::KeymapPreset,
) -> Vec<SurfaceGroup> {
    let order = [
        "Edit", "View", "Sketch", "Assembly", "File", "Inspect", "Session", "Help",
    ];
    let mut grouped: Vec<SurfaceGroup> = order
        .iter()
        .map(|surface| SurfaceGroup {
            surface,
            rows: Vec::new(),
        })
        .collect();

    for binding in crate::app::input::all_bindings_for_preset(preset) {
        if !binding_active_in(context, binding.token) {
            continue;
        }
        let Some(surface) = surface_of(binding.token) else {
            continue;
        };
        if let Some(group) = grouped.iter_mut().find(|g| g.surface == surface) {
            group.rows.push(KeyRow {
                key: key_text(binding),
                label: binding.label,
                token: binding.token,
            });
        }
    }

    grouped.retain(|g| !g.rows.is_empty());
    grouped
}

/// The footer hint line for a context: `three to five` keys, chosen by the
/// registry's [`commands::HINT_PRIORITY`](oep_shell::commands::HINT_PRIORITY)
/// (a stable priority table living in the command registry itself), filtered
/// to bindings active in this context. Never more than five, never a key not
/// active here; padded to at least three from the remaining active bindings
/// in table order when the registry's hint list yields fewer (a context must
/// still get a real footer).
///
/// The hint table keys on canonical command *names* (e.g. `sk:solve`), so the
/// lookup goes name -> registered command -> its dispatch token -> the
/// active binding rows for that token; a token alone is never enough because
/// one token (e.g. `sk`) is spoken by several commands. Rows are deduped by
/// token, so a key bound twice (keyboard row + pointer row) shows once.
///
/// (KEYMAP-PARITY) The default here is the shipped preset; the runtime footer
/// calls [`footer_hints_for_preset`] with the live preset so a SolidWorks
/// user's footer shows their keys. `dead_code` in the binary build: the
/// runtime uses the preset-aware form; the anti-drift suite exercises this
/// default form directly.
#[allow(dead_code)]
pub fn footer_hints(context: Context) -> Vec<KeyRow> {
    footer_hints_for_preset(context, crate::app::panels::settings::KeymapPreset::Default)
}

/// The footer hint line under the ACTIVE keymap preset: default = the shipped
/// hints, SolidWorks = the parallel table's hints through the same
/// registry-priority + context-gate machinery.
pub fn footer_hints_for_preset(
    context: Context,
    preset: crate::app::panels::settings::KeymapPreset,
) -> Vec<KeyRow> {
    let active: Vec<&Binding> = crate::app::input::all_bindings_for_preset(preset)
        .into_iter()
        .filter(|b| binding_active_in(context, b.token))
        .collect();

    // Registry-chosen: every HINT_PRIORITY name resolves to a registered
    // command (test-asserted), its token maps to the input table, and only
    // active bindings are kept. Iterated in table order (ascending priority).
    let mut rows: Vec<KeyRow> = Vec::new();
    let mut seen_tokens: Vec<&'static str> = Vec::new();
    for (name, _priority) in oep_shell::commands::HINT_PRIORITY {
        let Some(spec) = oep_shell::commands::find(name) else {
            continue; // dangling name - the keymap test fails if one appears
        };
        let token = spec.token;
        if seen_tokens.contains(&token) {
            continue; // a token already hinted (key + pointer rows)
        }
        let Some(binding) = active.iter().find(|b| b.token == token) else {
            continue; // not active in this context (e.g. sk outside sketch)
        };
        seen_tokens.push(token);
        rows.push(KeyRow {
            key: key_text(binding),
            label: binding.label,
            token: binding.token,
        });
    }

    // Never more than five.
    rows.truncate(5);

    // Pad to at least three with the remaining active bindings in table
    // order (registry priority is the primary source; stability of the pad
    // comes from the binding table's own load-bearing order).
    if rows.len() < 3 {
        for binding in &active {
            if rows.len() >= 3 {
                break;
            }
            if !rows.iter().any(|r| r.token == binding.token) {
                rows.push(KeyRow {
                    key: key_text(binding),
                    label: binding.label,
                    token: binding.token,
                });
            }
        }
    }

    rows
}

/// The current context, read from real app state with no side effects (the
/// sketch state is read straight from the store the viewport panel writes,
/// never through the key-consuming `read_state` update path).
pub fn current_context(ctx: &egui::Context) -> Context {
    if sketch_plane_active(ctx) {
        return Context::Sketch;
    }
    if drafting_surface_active(ctx) {
        return Context::Drafting;
    }
    Context::Viewport
}

/// True while a sketch datum plane is active, read from the stored sketch
/// state without running the draw interaction (that would consume keys).
fn sketch_plane_active(ctx: &egui::Context) -> bool {
    use crate::app::panels::viewport::sketch::{SketchState, SKETCH_STATE_KEY};
    ctx.data(|d| d.get_temp::<SketchState>(egui::Id::unique(SKETCH_STATE_KEY)))
        .map(|s| s.in_sketch())
        .unwrap_or(false)
}

/// True when the drawing-sheet surface is the active surface: the pointer
/// is over the drafting region of the shipped shell layout. (The drafting
/// panel is always present below the properties column, so the drawing-sheet
/// context is determined by which surface the user is actually working in.)
/// The shell window rect is recomputed exactly as app.rs / sketch.rs derive
/// it (central-panel content rect minus the central panel's inner margin), so
/// the drafting region geometry matches the panel that draws it.
fn drafting_surface_active(ctx: &egui::Context) -> bool {
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return false;
    };
    let style = ctx.global_style();
    let margin = egui::Frame::central_panel(style.as_ref()).inner_margin;
    let content = ctx.content_rect();
    let window = egui::Rect::from_min_max(
        egui::pos2(
            content.min.x + margin.leftf(),
            content.min.y + margin.topf(),
        ),
        egui::pos2(
            content.max.x - margin.rightf(),
            content.max.y - margin.bottomf(),
        ),
    );
    let layout =
        crate::config::ShellLayout::load_from(&crate::config::layout_path()).unwrap_or_default();
    layout.regions(window).drafting.contains(pos)
}

#[derive(Clone, Default)]
struct KeymapState {
    open: bool,
    opened_from: Option<egui::Id>,
}

fn read_state(ctx: &egui::Context) -> KeymapState {
    ctx.data(|d| d.get_temp(egui::Id::unique(STATE_KEY)))
        .unwrap_or_default()
}

fn write_state(ctx: &egui::Context, state: &KeymapState) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(STATE_KEY), state.clone()));
    let context = current_context(ctx);
    let preset = crate::app::input::active_preset(ctx);
    let text = format!(
        "open={}\npreset={}\ncontext={}\ngroups={}\nhints={}",
        u8::from(state.open),
        preset.id(),
        context.label(),
        key_rows_for_preset(context, preset).len(),
        footer_hints_for_preset(context, preset).len()
    );
    ctx.data_mut(|d| d.insert_temp::<String>(egui::Id::unique(REPORT_KEY), text));
}

/// The panel's plain-`String` oracle (open state, current context, group and
/// hint counts), read by the harness exactly like the palette's.
#[allow(dead_code)]
pub fn report(ctx: &egui::Context) -> String {
    ctx.data(|d| d.get_temp::<String>(egui::Id::unique(REPORT_KEY)))
        .unwrap_or_default()
}

fn restore_focus(ctx: &egui::Context, state: &KeymapState) {
    if let Some(id) = state.opened_from {
        ctx.memory_mut(|m| m.request_focus(id));
    }
}

fn open(ctx: &egui::Context) {
    let mut state = read_state(ctx);
    state.open = true;
    state.opened_from = ctx.memory(|m| m.focused());
    write_state(ctx, &state);
}

fn close(ctx: &egui::Context) {
    let mut state = read_state(ctx);
    state.open = false;
    restore_focus(ctx, &state);
    state.opened_from = None;
    write_state(ctx, &state);
}

/// Early Escape handling: while the keymap overlay is open, Escape closes it
/// BEFORE any surface (viewport sketch-exit, doc, palette) runs this frame.
/// When the overlay is closed this call consumes nothing, so every surface
/// keeps its Escape exactly as before. `app.rs` calls this immediately before
/// the central panel; the `?` toggle then runs later so text fields (palette
/// filter, doc recent) win the literal `?` when they are focused.
pub fn pre_escape(ctx: &egui::Context) {
    let state = read_state(ctx);
    if state.open && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        close(ctx);
    }
}

/// Toggle open state on the `?` key (text `?` or Shift+Slash); closes on
/// Escape too, for frames where the early pre-shell Escape did not run (e.g.
/// a harness driving the app without the pre-shell wiring). Runs after the
/// central panel, so a focused text field (palette filter, doc recent)
/// consumes the literal `?` first and this only sees an unclaimed one.
pub fn poll(ctx: &egui::Context) {
    let state = read_state(ctx);

    // Publish the report oracle every frame (the same pattern as the toolbar's
    // strip): a test reads the current context/preset/hints after a quiet
    // frame too, not only after a mutation.
    write_state(ctx, &state);

    // Escape closes when the overlay is open (consumed here, so the palette /
    // doc panel never also see it).
    if state.open && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        close(ctx);
        return;
    }

    // The `?` key: a text '?' event (US layout) or Shift+Slash. This is the
    // literal key the card names.
    let text_q = ctx.input_mut(|i| {
        let mut pressed = false;
        i.events.retain(|event| {
            if matches!(event, egui::Event::Text(t) if t == "?") {
                pressed = true;
                false
            } else {
                true
            }
        });
        pressed
    });
    let shift_slash = ctx.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::Slash));

    if text_q || shift_slash {
        if state.open {
            close(ctx);
        } else {
            open(ctx);
        }
    }
}

/// Draw the overlay when open. Rendered as the top overlay layer (wired after
/// the palette / doc / vault / history / autosave layers in `app.rs`), so it
/// never draws behind another panel and never adds an AccessKit pane. The
/// layout is a compact two-column group grid that fits the common contexts at
/// the shipped 1280x800 window without scrolling (asserted by the keymap and
/// screenshot tests).
pub fn overlay(ctx: &egui::Context) {
    let state = read_state(ctx);
    if !state.open {
        return;
    }
    let context = current_context(ctx);
    let preset = crate::app::input::active_preset(ctx);

    egui::Area::new(egui::Id::unique("ui_h2_keymap_overlay"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 48.0))
        .constrain(true)
        .fade_in(false)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_max_width(840.0);
                ui.set_max_height(ui.ctx().viewport_rect().height() * 0.78);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.label(
                        crate::theme::heading(crate::theme::mode_of(ui), crate::app::panels::i18n::t(ui.ctx(), "Keyboard map")).size(15.0),
                    );
                    ui.label(
                        egui::RichText::new(format!(
                            "context: {}  -  keymap preset: {}  -  press '?' or Esc to close",
                            context.label(),
                            preset.id()
                        ))
                        .weak(),
                    );
                    // The map is context-filtered; show which contexts it can
                    // tailor, so a user knows the list is not a universal wall.
                    let legend = Context::ALL
                        .iter()
                        .map(|c| c.label())
                        .collect::<Vec<_>>()
                        .join(" / ");
                    ui.label(egui::RichText::new(format!("covers: {legend}")).weak());
                    // KEYMAP-PARITY: the one-click SolidWorks keymap preset.
                    // Default renders the shipped keymap unchanged; the
                    // SolidWorks preset renders the parallel table. Encumbered
                    // interactions stay off by default (the mapping doc lists
                    // every default-off affordance with its rationale).
                    ui.horizontal(|ui| {
                        let active = preset;
                        let click_default = ui
                            .selectable_label(
                                !matches!(active, crate::app::panels::settings::KeymapPreset::SolidWorks),
                                "Default keymap",
                            )
                            .on_hover_text(
                                "The shipped Isolith keymap (wave-B input table)",
                            )
                            .clicked();
                        let click_sw = ui
                            .selectable_label(
                                matches!(active, crate::app::panels::settings::KeymapPreset::SolidWorks),
                                "SolidWorks keymap",
                            )
                            .on_hover_text(
                                "Map SolidWorks-muscle-memory keys onto the same Isolith commands (decision #24: workflows, never pixel layout)",
                            )
                            .clicked();
                        if click_default {
                            crate::app::input::apply_preset(
                                ctx,
                                crate::app::panels::settings::KeymapPreset::Default,
                            );
                            ui.ctx().request_repaint();
                        }
                        if click_sw {
                            crate::app::input::apply_preset(
                                ctx,
                                crate::app::panels::settings::KeymapPreset::SolidWorks,
                            );
                            ui.ctx().request_repaint();
                        }
                    });
                    ui.add_space(6.0);

                    let groups = key_rows_for_preset(context, preset);
                    // One group per row (surface header + its rows); the
                    // tested fit at 1280x800 needs no scrolling for the
                    // shipped contexts (asserted by the suite).
                    egui::Grid::new(egui::Id::unique("ui_h2_keymap_grid"))
                        .num_columns(2)
                        .spacing([28.0, 6.0])
                        .show(ui, |ui| {
                            for group in &groups {
                                ui.group(|ui| {
                                    ui.label(
                                        crate::theme::heading(
                                            crate::theme::mode_of(ui),
                                            group.surface,
                                        )
                                        .size(12.0),
                                    );
                                    for row in &group.rows {
                                        ui.monospace(format!("{:<14}  {}", row.key, row.label));
                                    }
                                });
                                ui.end_row();
                            }
                        });
                });
            });
        });
}

/// The `?` affordance rendered in the command-palette host strip (wired in
/// `app.rs`): clicking it opens the keymap, giving the palette surface the
/// same opener the key provides. A plain labelled button (its text is its
/// accessible name), so the UI-H1 naming audit stays green.
pub fn host_button(ui: &mut egui::Ui) {
    if ui
        .button(crate::app::panels::i18n::t(ui.ctx(), "Keys (?)"))
        .clicked()
    {
        open(ui.ctx());
    }
}

/// The footer hint line for the current context, rendered into the status bar
/// (wired from `app.rs`'s status region). Three to five keys, always active
/// in the current context, changing as the context changes - and following
/// the active keymap preset (KEYMAP-PARITY: a SolidWorks preset shows the
/// SolidWorks-muscle-memory keys resolving to the same commands).
pub fn footer_text(ctx: &egui::Context) -> String {
    let context = current_context(ctx);
    let preset = crate::app::input::active_preset(ctx);
    let hints = footer_hints_for_preset(context, preset);
    let line = hints
        .iter()
        .map(|r| format!("{} {}", r.key, r.label))
        .collect::<Vec<_>>()
        .join("  |  ");
    format!("? keys: {}", line)
}
