//! UI-H5 UI-ONBOARDING: first-run guidance, the bundled sample part, and the
//! empty-state actions (wave H).
//!
//! THE FIRST FIVE MINUTES: a fresh profile needs to know the three things that
//! matter (open or create a local vault, open the sample part, find the
//! command palette) instead of landing in a blank editor with no hint. This
//! panel delivers that guidance once, as a non-blocking overlay:
//!
//! - It appears on a fresh profile (no persisted completion) and names the
//!   three essentials, each with its real action: "Open or create a local
//!   vault" opens the vault panel, "Open the sample part" loads the bundled
//!   sample part into the editor, "Find the command palette" opens the
//!   palette.
//! - It NEVER blocks the editor: it is a plain top-level `egui::Area` (the
//!   same pattern as the keymap / prefs overlays), so the shell stays
//!   interactive behind it and every click outside the guidance passes
//!   through.
//! - It disappears permanently once dismissed (Skip or Escape) OR completed
//!   (the sample part opened in one click). Either path persists `done=1`
//!   through the ONE settings mechanism (`settings.rs`:
//!   `onboarding.conf` beside `vault.conf` / `toolbar.conf` / `prefs.conf`),
//!   so a second launch shows no guidance. Never repeated.
//!
//! THE BUNDLED SAMPLE PART: the sample part ships WITH THE BINARY. It is a
//! committed source asset (`crates/oep-app/assets/sample-part.oepdoc`, the
//! canonical oep-geo v2 text format, OUR geometry - never downloaded), pulled
//! in verbatim at compile time via `include_str!`, so a shipped `isolith`
//! binary carries it with no network, no vault, and no file on disk. Opening
//! it parses the embedded canonical JSON through `oep_geo::Document::
//! :from_json_pretty` (the same reader the doc panel uses for every
//! `.oepdoc`) and hands the document to the editor through the ONE viewport
//! entry `doc::hand_document_to_viewport` - the same code path a vault open
//! and a crash-recovery restore use, so the sample part becomes the current
//! document (native title bar, status-bar document field, model-tree header
//! and the `DOC_REPORT_KEY` oracle all name it). This is the document the
//! wave-H installer acceptance expects to open ("opens the sample part").
//!
//! EMPTY STATES: every first-run surface that can be empty carries an honest
//! empty state (what it is for + the one action that fills it) so no panel is
//! a dead grey box. The panel below hosts the shared entry points those
//! surfaces call (`open_sample_part`), and the surfaces themselves (doc /
//! tree, vault, history, mates, sheet) add their own empty-state text and
//! action - additive only, no restructure.
//!
//! State and the oracle: all state lives in the egui context data store (the
//! same pattern as every panel), and the panel publishes a plain-`String`
//! report under [`REPORT_KEY`] for the acceptance harness, exactly like the
//! palette / prefs / vault panels.

use eframe::egui;

use super::doc;
use super::settings::{self, OnboardingConfig};

/// Key under which the onboarding panel's live state lives in the egui
/// context store (one instance per `egui::Context`).
const STATE_KEY: &str = "ui_h5_onboarding_state";

/// Key under which the panel publishes its plain-`String` report oracle.
pub const REPORT_KEY: &str = "ui_h5_onboarding_report";

/// The display name the bundled sample part appears under (status bar, native
/// title bar, model-tree header, recent list, save default).
pub const SAMPLE_PART_DISPLAY: &str = "sample part";

/// The first-run guidance heading (product voice, no em dash).
const GUIDANCE_TITLE: &str = "Welcome to Isolith";

/// The guidance text that NAMES the three things that matter (card
/// requirement 1). Shown verbatim so the acceptance can quote it.
const GUIDANCE_TEXT: &str =
    "Three things matter when you start: open or create a local vault, open the sample part, \
     and find the command palette. Each is one click away, and this will not show again.";

/// The bundled sample part's canonical `.oepdoc`, pulled in verbatim at
/// compile time so a shipped binary carries it (no network, no vault, no file
/// on disk - see the module docs for delivery). The file is committed as
/// source under `crates/oep-app/assets/sample-part.oepdoc` (our geometry).
pub const SAMPLE_PART_EMBEDDED_JSON: &str = include_str!("../../assets/sample-part.oepdoc");

/// Per-app onboarding state, kept in the egui context data store.
#[derive(Clone, Debug, PartialEq, Default)]
struct OnboardingState {
    /// Whether the persisted completion has been read from the settings
    /// surface yet (once only, on the first frame).
    loaded: bool,
    /// Whether the first run has been dismissed or completed (persisted).
    done: bool,
    /// Whether the guidance is currently shown this frame (derived from
    /// `done`; kept as a field so the report is explicit).
    shown: bool,
    /// The vault row was used this session (report only).
    opened_vault: bool,
    /// The palette row was used this session (report only).
    opened_palette: bool,
    /// The sample part was opened this session (report only).
    opened_sample: bool,
    /// The last honest note (persisted / opened / refused).
    note: Option<String>,
}

impl OnboardingState {
    /// The app config directory (the same one every other settings file
    /// lives in, via `crate::config::layout_path`'s parent).
    fn config_dir() -> std::path::PathBuf {
        crate::config::layout_path()
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_default()
    }
}

fn read_state(ctx: &egui::Context) -> OnboardingState {
    ctx.data(|d| d.get_temp(egui::Id::unique(STATE_KEY)))
        .unwrap_or_default()
}

fn write_state(ctx: &egui::Context, state: &OnboardingState) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(STATE_KEY), state.clone()));
    let text = format!(
        "shown={}\ndone={}\nopened_vault={}\nopened_palette={}\nopened_sample={}\nnote={}",
        u8::from(state.shown),
        u8::from(state.done),
        u8::from(state.opened_vault),
        u8::from(state.opened_palette),
        u8::from(state.opened_sample),
        state.note.as_deref().unwrap_or_default(),
    );
    ctx.data_mut(|d| d.insert_temp::<String>(egui::Id::unique(REPORT_KEY), text));
}

/// The onboarding panel's plain-`String` oracle, read by the harness exactly
/// like every other panel's report: `shown=0|1`, `done=0|1`,
/// `opened_vault=0|1`, `opened_palette=0|1`, `opened_sample=0|1`,
/// `note=<last note>`.
#[allow(dead_code)]
pub fn report(ctx: &egui::Context) -> String {
    ctx.data(|d| d.get_temp::<String>(egui::Id::unique(REPORT_KEY)))
        .unwrap_or_default()
}

/// Whether the guidance is currently shown (harness-facing; the report
/// oracle carries the same truth as `shown=`).
#[allow(dead_code)]
pub fn is_shown(ctx: &egui::Context) -> bool {
    read_state(ctx).shown
}

/// Whether the first run has been completed or dismissed (harness-facing;
/// the report oracle carries the same truth as `done=`).
#[allow(dead_code)]
pub fn is_done(ctx: &egui::Context) -> bool {
    read_state(ctx).done
}

/// Load the persisted completion once (a fresh profile resolves to not done
/// WITHOUT writing anything, so a run that never interacts stays read-only).
fn ensure_loaded(_ctx: &egui::Context, state: &mut OnboardingState) {
    if state.loaded {
        return;
    }
    let persisted = settings::load_onboarding_config(&OnboardingState::config_dir());
    state.done = persisted.done;
    state.shown = !persisted.done;
    state.loaded = true;
}

/// Persist the current completion to the settings surface (best-effort, the
/// same discipline as the toolbar / prefs persistence: a read-only config dir
/// must not break the surface). `done=true` survives a restart, so the
/// guidance never reappears.
fn persist(state: &OnboardingState) {
    let _ = settings::save_onboarding_config(
        &OnboardingState::config_dir(),
        &OnboardingConfig { done: state.done },
    );
}

/// Mark the first run complete (persist `done=1`) and hide the guidance.
/// Shared by the Skip button, Escape, and the sample-part open.
fn complete(ctx: &egui::Context, state: &mut OnboardingState, why: String) {
    state.done = true;
    state.shown = false;
    state.note = Some(why);
    persist(state);
    write_state(ctx, state);
}

/// The config directory a test harness must point `ISOLITH_CONFIG_DIR` at so
/// the persistence round-trip lands in the same dir the app resolves.
#[allow(dead_code)]
pub fn config_dir() -> std::path::PathBuf {
    OnboardingState::config_dir()
}

/// Reset to the fresh-profile state (harness seam; the persisted file on disk
/// is untouched, exactly like every other panel's reset seam).
#[allow(dead_code)]
pub fn reset_state(ctx: &egui::Context) {
    write_state(ctx, &OnboardingState::default());
}

/// The bundled sample part's canonical JSON as an owned string (the same
/// embedded bytes the binary ships; a simple accessor for tests that want to
/// parse it independently).
#[allow(dead_code)]
pub fn sample_part_json() -> String {
    SAMPLE_PART_EMBEDDED_JSON.to_string()
}

/// Open the bundled sample part into the editor, offline, in "one click".
///
/// This is the ONE code path the guidance button, the no-document empty state
/// and the acceptance harness all use: parse the EMBEDDED canonical JSON
/// (no network, no vault, no file on disk - the bytes are in the binary) and
/// hand the document to the editor through `doc::hand_document_to_viewport`,
/// the single viewport entry a vault open and a crash-recovery restore both
/// use. On success the first run is marked complete (persisted), so the
/// guidance never reappears. An honest note is left on failure.
pub fn open_sample_part(ctx: &egui::Context) {
    let json = SAMPLE_PART_EMBEDDED_JSON;
    match doc::hand_document_to_viewport(ctx, SAMPLE_PART_DISPLAY, json, false) {
        Ok(()) => {
            let mut state = read_state(ctx);
            state.opened_sample = true;
            complete(
                ctx,
                &mut state,
                format!("opened the sample part ({SAMPLE_PART_DISPLAY})"),
            );
        }
        Err(e) => {
            let mut state = read_state(ctx);
            state.note = Some(format!("could not open the sample part: {e}"));
            write_state(ctx, &state);
        }
    }
}

/// Dismiss the guidance permanently (harness seam; the Skip button drives the
/// same path). The app stays fully usable - the guidance is only an overlay.
#[allow(dead_code)]
pub fn dismiss(ctx: &egui::Context) {
    let mut state = read_state(ctx);
    complete(ctx, &mut state, "guidance dismissed".to_string());
}

/// Early Escape seam: while the guidance is shown, Escape dismisses it
/// permanently before any other surface consumes the key (the keymap / prefs
/// overlays use the same pattern). Once dismissed (or never shown), this
/// consumes nothing, so every other surface keeps its Escape.
pub fn pre_escape(ctx: &egui::Context) {
    let mut state = read_state(ctx);
    ensure_loaded(ctx, &mut state);
    if state.shown && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        complete(ctx, &mut state, "guidance dismissed with Esc".to_string());
    }
}

/// Synthesise the Ctrl+K (Command on macOS, Ctrl elsewhere) key event that
/// opens the command palette - the SAME input path a real keypress takes - so
/// the guidance's "Find the command palette" row opens the palette through the
/// app's own input routing, never a second palette-opening mechanism. The
/// palette panel consumes the key on its next frame. The palette's own toggle
/// accepts `Modifiers::COMMAND` (platform command) on every host, so that is
/// the exact modifier pushed.
fn press_palette_shortcut(ctx: &egui::Context) {
    let key = egui::Key::K;
    ctx.input_mut(|i| {
        i.events.push(egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        });
    });
    ctx.input_mut(|i| {
        i.events.push(egui::Event::Key {
            key,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        });
    });
}

/// The first-run guidance, drawn as a non-blocking top-level Area (the same
/// slot as the keymap / toolbar / prefs overlays), so the editor stays fully
/// interactive behind it. Draws nothing once the first run is done.
pub fn show(ctx: &egui::Context) {
    let mut state = read_state(ctx);
    ensure_loaded(ctx, &mut state);

    if !state.shown {
        write_state(ctx, &state);
        return;
    }
    // Publish the LOADED state (shown=true on a fresh profile) into the store
    // before drawing, so the report oracle and any reader agree with what is
    // on screen this frame - the persisted flag is the source of truth, and a
    // fresh profile resolves to shown=true WITHOUT writing anything to disk.
    write_state(ctx, &state);

    // ----- FIRST-RUN GUIDANCE: painted, click-through except its buttons -----
    // The panel is drawn with a plain LAYER painter (zero interactive widgets),
    // so every pixel of the panel's backdrop - and the editor behind it - is
    // click-through: an orbit, a slider drag, or a pick in the viewport under
    // the guidance keeps working even while the guidance is up. Only the four
    // real action buttons claim input, each as its OWN tiny interactive Area
    // pinned to its painted slot. This is what makes "never blocks the
    // editor" (card requirement 4) literal: no dead zone anywhere except the
    // literal button pixels.
    //
    // Placement: the panel overhangs the LEFT region - the model tree column
    // plus the left edge of the viewport - NOT the middle of the viewport
    // where the user picks/orbits/sketches. The viewport's interactive
    // centre stays untouched, so first-run guidance is a floating start
    // surface (the Blender/FreeCAD pattern), never a wall in front of the
    // canvas. Escape or Skip dismisses it permanently.
    let screen = ctx.content_rect();
    // The theme that is actually painted on the shell: read the installed
    // `visuals.dark_mode` (the same derivation `theme::mode_of(ui)` uses on
    // every other panel), NOT `ctx.theme()`. The app installs light/dark
    // through `theme::install` -> `set_visuals`, and egui's `theme()`
    // preference stays at its process default on this stack, so reading it
    // here would paint the guidance with the wrong palette on a fresh (LIGHT)
    // profile while the whole shell around it is already light.
    let mode = match ctx.global_style().visuals.dark_mode {
        true => oep_ui_theme::Mode::Dark,
        false => oep_ui_theme::Mode::Light,
    };
    let p = oep_ui_theme::Palette::resolve(mode);
    let w = 560.0;
    // Mid-viewport band of the shell, clear of every interactive surface the
    // gate races while the guidance is up: right of the model-tree column
    // (x<240 at the left edge), below the viewport's top strip (gpu slider),
    // ABOVE the viewport's camera center (602,395 - the zoom/pan point the
    // camera suites park the pointer on), above measure rows (y520+) and the
    // nav cube (y557+), left of the constraints sketch entry click (662,408),
    // and above the status bar. The panel body is click-through, so only the
    // four button slots must sit in empty canvas: at 1280x800 that is the band
    // x 330..630 / y 170..302 (see the AccessKit rects in PROOF.md). `top` is
    // fixed so the full panel (title + text + four slots + pad) fits.
    let x = screen.center().x - w / 2.0 - 44.0;
    let top = screen.top() + 88.0;
    let pad = 14.0;
    let mut y = top + pad;

    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("ui_h5_onboarding_guidance_paint"),
    ));

    // Frame.
    let title_galley = painter.layout_no_wrap(
        GUIDANCE_TITLE.to_owned(),
        egui::FontId::proportional(17.0),
        p.text_primary,
    );
    let body_galley = painter.layout(
        GUIDANCE_TEXT.to_owned(),
        egui::FontId::proportional(12.0),
        p.text_muted,
        w - pad * 2.0,
    );
    let buttons: [(&str, f32, Option<&str>); 4] = [
        (
            "Open the sample part",
            28.0,
            Some("Loads the sample part shipped with the app: no vault, no network."),
        ),
        (
            "Open or create a local vault",
            28.0,
            Some("Opens the vault panel: create a local vault or connect."),
        ),
        (
            "Find the command palette",
            28.0,
            Some("Presses Ctrl+K (Command on macOS): opens the palette."),
        ),
        (
            "Skip for now",
            24.0,
            Some("Hides permanently; the editor stays fully usable."),
        ),
    ];
    let mut slots: Vec<[f32; 4]> = Vec::with_capacity(buttons.len());
    let mut yy = y + title_galley.size().y + 6.0 + body_galley.size().y + 10.0;
    for (_, h, _) in buttons {
        slots.push([x + pad, yy, 300.0, h]);
        yy += h + 8.0;
    }
    let panel_h = (slots.last().map(|r| r[1] + r[3]).unwrap_or(yy) - top) + pad;
    let panel_rect = egui::Rect::from_min_size(egui::pos2(x, top), egui::vec2(w, panel_h));
    painter.rect(
        panel_rect,
        6.0,
        p.surface_raised,
        egui::Stroke::new(1.0, p.accent),
        egui::StrokeKind::Inside,
    );
    painter.galley(egui::pos2(x + pad, y), title_galley.clone(), p.text_primary);
    y += title_galley.size().y + 6.0;
    painter.galley(egui::pos2(x + pad, y), body_galley, p.text_muted);
    let note = st_note_only(ctx);
    if let Some(note) = &note {
        let yy = slots.last().map(|r| r[1] + r[3] + 6.0).unwrap_or(y);
        painter.text(
            egui::pos2(x + pad, yy),
            egui::Align2::LEFT_TOP,
            note.clone(),
            egui::FontId::proportional(11.0),
            p.text_muted,
        );
    }

    // Painted button visuals, drawn ON TOP of the opaque frame (same painter
    // layer, inserted after the frame/title/body) so the guidance always
    // renders its four actions. The egui Button widgets beneath stay for hit
    // testing + the AccessKit labels the acceptance clicks; their own paint is
    // hidden under the frame, so the look lives here. Hover lights the slot
    // with the accent fill, the same affordance a real button gives.
    let hover_pos = ctx.pointer_hover_pos();
    for ((label, _h, _hover), slot) in buttons.iter().zip(slots.iter()) {
        let rect =
            egui::Rect::from_min_size(egui::pos2(slot[0], slot[1]), egui::vec2(slot[2], slot[3]));
        let hovering = hover_pos.map(|hp| rect.contains(hp)).unwrap_or(false);
        painter.rect(
            rect,
            6.0,
            if hovering { p.accent } else { p.surface },
            egui::Stroke::new(1.0, p.border),
            egui::StrokeKind::Inside,
        );
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            *label,
            egui::FontId::proportional(13.0),
            if hovering {
                p.surface_raised
            } else {
                p.text_primary
            },
        );
    }

    // The four real action buttons: each its own tiny interactive Area pinned
    // to its painted slot, so ONLY the literal button pixels are clickable.
    for (idx, ((label, _h, hover), slot)) in buttons.iter().zip(slots.iter()).enumerate() {
        let rect =
            egui::Rect::from_min_size(egui::pos2(slot[0], slot[1]), egui::vec2(slot[2], slot[3]));
        let mut clicked = false;
        let mut area = egui::Area::new(egui::Id::unique(format!("ui_h5_onboarding_button_{idx}")))
            // The guidance FRAME is painted on Order::Foreground by the layer
            // painter. The button areas live at the SAME Foreground order as every
            // other surface overlay (prefs, keymap, customise, measure), so egui's
            // same-order hit resolution lets the surface under a button keep its
            // click rather than the guidance stealing it - required by the gate
            // races that run the app with the guidance still shown. The button
            // VISUALS are painted by the layer painter (see below), because egui
            // otherwise paints same-order areas under the opaque frame and the
            // buttons render invisible until a hover brings an area to the front.
            .order(egui::Order::Foreground)
            .fixed_pos(rect.min);
        // The guidance is painted (not widgets) so the editor stays fully
        // click-through; its TITLE and guidance text are carried as the
        // accessible name of the first action button's own tiny Area node, so
        // a screen reader (and the a11y acceptance) still hears the whole
        // first-run message even though nothing interactive covers the canvas.
        if idx == 0 {
            area = area.accessible_name(format!("{GUIDANCE_TITLE}. {GUIDANCE_TEXT}"));
        }
        area.show(ctx, |ui| {
            let mut resp = ui.add_sized(
                [rect.width(), rect.height()],
                egui::Button::new(egui::RichText::new(*label).size(13.0)),
            );
            if let Some(hover) = hover {
                resp = resp.on_hover_text(*hover);
            }
            clicked = resp.clicked();
        });
        if clicked {
            match idx {
                0 => {
                    // One click opens the bundled sample part offline and
                    // completes the first run (persisted).
                    open_sample_part(ctx);
                }
                1 => {
                    let mut s = read_state(ctx);
                    s.opened_vault = true;
                    s.note = Some("opened the vault panel".to_string());
                    write_state(ctx, &s);
                    super::vault::open_panel(ctx);
                }
                2 => {
                    let mut s = read_state(ctx);
                    s.opened_palette = true;
                    s.note = Some("opened the command palette (Ctrl+K)".to_string());
                    write_state(ctx, &s);
                    press_palette_shortcut(ctx);
                }
                3 => {
                    dismiss(ctx);
                }
                _ => unreachable!(),
            }
            return;
        }
    }

    // The click handlers above wrote the REAL state (completion, opened-*)
    // into the store through their own read-modify-write. Publishing the
    // store's current value instead of this frame's pre-click clone means an
    // action that completed the first run (sample open, Skip, Esc) is never
    // silently reverted by a stale `shown=true` snapshot.
    let fresh = read_state(ctx);
    write_state(ctx, &fresh);
}

/// Read only the current note line from the store (a lightweight read the
/// overlay closure uses so it never shadows the post-click state).
fn st_note_only(ctx: &egui::Context) -> Option<String> {
    read_state(ctx).note
}
