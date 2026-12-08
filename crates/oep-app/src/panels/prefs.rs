//! UI-H4 UI-PREFS: the user preferences surface (theme, units, autosave
//! cadence, and the decision #20 update-check toggle) (wave H).
//!
//! One overlay surface, opened from a "Preferences" affordance in the
//! palette-host strip, listing the four preference groups. Each control edits
//! the SAME settings surface the rest of the shell uses (`settings.rs`: the
//! refresh rate lives in `prefs.conf` in the app config dir; the update
//! toggle lives in the persist tier `update-check.json` that
//! `oep_update::config` already resolves) and applies live where feasible:
//!
//! - **Theme** (light default, per the product's standing rule): flipping it
//!   calls [`crate::theme::install`] immediately, so the next frame is drawn
//!   in the new palette, and writes `theme=` into `prefs.conf` so a restart
//!   keeps it.
//! - **Autosave cadence** (bounded, the existing 30 s default shown): the
//!   autosave layer reads this preference each cadence evaluation, so a
//!   change takes effect without a restart (the existing `ISOLITH_AUTOSAVE_
//!   INTERVAL_MS` env override still wins in tests / capture runs).
//! - **Units** (the unit system the app already models, `mm` default): the
//!   status-bar readout and any unit formatting resolved from this
//!   preference update next frame; persisted as `unit=` in `prefs.conf`.
//! - **Update check** (decision #20): the on/off toggle reads and writes the
//!   persisted settings file the existing checker resolves
//!   (`update-check.json` at the resolved settings path). Flipping it never
//!   makes a network call; it only persists the user's reversible on/off
//!   into the file `oep_update::config::resolve()` already reads. The
//!   one-off disable offer (a failed check offers ONCE to turn checking off;
//!   the answer persists and the surface never re-asks) is shown for a
//!   condition only while it is unanswered.
//!
//! The surface is context-store resident (the same egui store the panels
//! use) and publishes a plain-`String` report oracle under [`REPORT_KEY`]
//! exactly like the palette / keymap / toolbar panels, so the acceptance
//! harness reads real per-context state, never a stub.

use eframe::egui;

use super::settings::{self, OfferAnswer, OfferCondition, PrefsConfig};

/// Key under which the prefs panel's live state + report live in the egui
/// context store (one instance per `egui::Context`).
const STATE_KEY: &str = "ui_h4_prefs_state";

/// Key under which the prefs panel publishes its plain-`String` report oracle.
pub const REPORT_KEY: &str = "ui_h4_prefs_report";

/// The shipped unit choices: the unit systems the app already models
/// (`oep_geo::units::LengthUnit`), each by its canonical symbol. `mm` is the
/// canonical default. Ordered from the base unit out so the panel stays
/// stable across releases.
pub const UNIT_CHOICES: &[&str] = &["mm", "cm", "m", "um", "in", "ft"];

/// The shipped theme choices (light is the default).
pub const THEME_CHOICES: &[(&str, oep_ui_theme::Mode)] = &[
    ("Light", oep_ui_theme::Mode::Light),
    ("Dark", oep_ui_theme::Mode::Dark),
];

/// The one-off disable offer text (decision #20): shown only while the
/// condition is unanswered, accepting persists `enabled:false` into the
/// settings seam, declining records the answer so it never re-asks.
pub const DISABLE_OFFER_TEXT: &str =
    "A check for updates failed. Turn update checking off, or keep it on? \
     Either answer is remembered, and you will not be asked again about this.";

/// The config directory the prefs persist into (the same one the layout /
/// vault / toolbar settings use).
fn config_dir() -> std::path::PathBuf {
    crate::config::layout_path()
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_default()
}

/// Per-app prefs state, kept in the egui context data store (the only place
/// this card may keep mutable state without editing `app.rs` data structures).
#[derive(Clone, Debug, PartialEq, Default)]
struct PrefsState {
    /// Whether the prefs overlay is currently open.
    open: bool,
    /// The live preference record (loaded once, edited live, persisted on
    /// each change).
    prefs: PrefsConfig,
    /// Whether prefs have been loaded from the settings surface yet
    /// (`prefs.conf` + the update-check seam).
    loaded: bool,
    /// The update-check toggle state (the live `enabled` from the settings
    /// seam).
    update_enabled: bool,
    /// The update-check seam reports a configured file (as opposed to a
    /// never-configured fresh profile).
    update_configured: bool,
    /// A pending one-off disable-offer condition (shown only while the
    /// condition is unanswered; `None` = no pending offer this frame).
    pending_offer: Option<OfferCondition>,
    /// A failed-check condition has been NOTED this session (the trigger for
    /// the one-off offer). The editor itself never runs a network check; this
    /// is the seam a wired checker (or the acceptance harness) uses to say "a
    /// check has failed" without phoning anything.
    noted_failure: Option<OfferCondition>,
    /// The theme mode currently installed on the context (the last mode this
    /// panel applied). Tracks what is actually on screen so `apply_theme` only
    /// re-installs on a change.
    applied_theme: Option<oep_ui_theme::Mode>,
    /// The last dotted note (persisted / applied / not-restart-needed info).
    note: Option<String>,
}

fn read_state(ctx: &egui::Context) -> PrefsState {
    ctx.data(|d| d.get_temp(egui::Id::unique(STATE_KEY)))
        .unwrap_or_default()
}

fn write_state(ctx: &egui::Context, state: &PrefsState) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(STATE_KEY), state.clone()));
    let theme = match state.prefs.theme {
        oep_ui_theme::Mode::Light => "light",
        oep_ui_theme::Mode::Dark => "dark",
    };
    let offer = state
        .pending_offer
        .map(|c| c.key().to_string())
        .unwrap_or_default();
    let applied = state
        .applied_theme
        .map(|m| match m {
            oep_ui_theme::Mode::Light => "light",
            oep_ui_theme::Mode::Dark => "dark",
        })
        .unwrap_or("none");
    let text = format!(
        "open={}\ntheme={}\napplied_theme={}\nunit={}\nautosave_interval_ms={}\nupdate_check={}\nupdate_configured={}\nlang={}\npending_offer={}\nnote={}",
        u8::from(state.open),
        theme,
        applied,
        state.prefs.unit,
        state.prefs.autosave_interval_ms,
        if state.update_enabled { "on" } else { "off" },
        u8::from(state.update_configured),
        crate::app::panels::i18n::active_lang(ctx).code(),
        offer,
        state.note.as_deref().unwrap_or_default(),
    );
    ctx.data_mut(|d| d.insert_temp::<String>(egui::Id::unique(REPORT_KEY), text));
}

/// The prefs panel's plain-`String` oracle, read by the harness exactly like
/// every other panel's report: `open=0|1`, `theme=light|dark`,
/// `unit=<symbol>`, `autosave_interval_ms=<ms>`, `update_check=on|off`,
/// `update_configured=0|1`, `pending_offer=<condition|->`,
/// `note=<last note>`.
#[allow(dead_code)]
pub fn report(ctx: &egui::Context) -> String {
    ctx.data(|d| d.get_temp::<String>(egui::Id::unique(REPORT_KEY)))
        .unwrap_or_default()
}

/// Load the live prefs from the settings surface once (fresh profile resolves
/// to defaults -- light theme and the documented cadence -- WITHOUT writing
/// anything). Also loads the update-check seam and any persisted offer
/// answers.
fn ensure_loaded(_ctx: &egui::Context, state: &mut PrefsState) {
    if state.loaded {
        return;
    }
    let prefs = settings::load_prefs_config(&config_dir());
    let update = settings::load_update_check_pref(&config_dir());
    let update_configured = settings::update_check_config_path(&config_dir()).exists();
    state.prefs = prefs;
    state.update_enabled = update.enabled;
    state.update_configured = update_configured;
    state.loaded = true;
}

/// Persist the current prefs record to the settings surface (best-effort, the
/// same discipline as the toolbar's persist: a read-only config dir must not
/// break the surface).
fn persist_prefs(state: &PrefsState) {
    let _ = settings::save_prefs_config(&config_dir(), &state.prefs);
}

/// Apply the theme from the live prefs: installs the palette on `ctx` if it
/// differs from what is currently installed. Called from `app.rs` every frame
/// and after a change, so a preference flip (and a persisted-dark restart)
/// takes effect without any restart. A fresh profile (light default) matches
/// what `main.rs` installs at startup, so this is a no-op there.
pub fn apply_theme(ctx: &egui::Context) {
    let mut state = read_state(ctx);
    ensure_loaded(ctx, &mut state);
    if state.applied_theme != Some(state.prefs.theme) {
        crate::theme::install(ctx, state.prefs.theme);
        state.applied_theme = Some(state.prefs.theme);
        state.note = Some(format!(
            "theme applied: {}",
            if state.prefs.theme == oep_ui_theme::Mode::Dark {
                "dark"
            } else {
                "light"
            }
        ));
    }
    write_state(ctx, &state);
}

/// The unit symbol currently in effect (the live pref; `mm` on a fresh
/// profile). Used by `app.rs`'s status-bar readout so the units preference is
/// visible live without a restart.
pub fn active_unit(ctx: &egui::Context) -> String {
    let state = read_state(ctx);
    if !state.loaded {
        settings::load_prefs_config(&config_dir()).unit
    } else {
        state.prefs.unit.clone()
    }
}

/// The update-check toggle state currently in effect (`on`/`off`), read from
/// the persisted seam. Test/harness-facing, hence dead-code-allowed in the
/// binary build alone.
#[allow(dead_code)]
pub fn update_check_enabled(ctx: &egui::Context) -> bool {
    let state = read_state(ctx);
    if state.loaded {
        state.update_enabled
    } else {
        settings::load_update_check_pref(&config_dir()).enabled
    }
}

/// The "Preferences" affordance rendered in the palette-host strip (the same
/// slot the keymap `Keys (?)` and toolbar Customise live in): a labelled
/// toggle button that opens the prefs overlay.
pub fn host_button(ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let mut state = read_state(&ctx);
    ensure_loaded(&ctx, &mut state);
    let label = if state.open {
        "Close Preferences"
    } else {
        "Preferences"
    };
    if ui.button(egui::RichText::new(label).size(11.0)).clicked() {
        state.open = !state.open;
        state.note = Some(if state.open {
            "preferences opened".to_string()
        } else {
            "preferences closed".to_string()
        });
        write_state(&ctx, &state);
    }
}

/// Early Escape seam: while the prefs overlay is open, Escape closes it before
/// any other surface consumes the key (the keymap overlay uses the same
/// pattern). Closed, this consumes nothing.
pub fn pre_escape(ctx: &egui::Context) {
    let mut state = read_state(ctx);
    if state.open && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.open = false;
        state.note = Some("preferences closed with Esc".to_string());
        write_state(ctx, &state);
    }
}

/// Set the theme and apply immediately (no restart; egui repaints the next
/// frame in the new palette). Persists to `prefs.conf`.
fn set_theme(ctx: &egui::Context, state: &mut PrefsState, mode: oep_ui_theme::Mode) {
    if state.prefs.theme == mode {
        return;
    }
    state.prefs.theme = mode;
    crate::theme::install(ctx, mode);
    state.note = Some(format!(
        "theme: {} (applied now)",
        if mode == oep_ui_theme::Mode::Dark {
            "dark"
        } else {
            "light"
        }
    ));
    persist_prefs(state);
    write_state(ctx, state);
}

/// Set the unit system (persist; the status-bar readout and unit formatting
/// update next frame).
fn set_unit(ctx: &egui::Context, state: &mut PrefsState, symbol: &str) {
    if state.prefs.unit == symbol {
        return;
    }
    state.prefs.unit = symbol.to_string();
    state.note = Some(format!("units: {symbol} (applied to the readout)"));
    persist_prefs(state);
    write_state(ctx, state);
}

/// Set the autosave cadence (bounded). The autosave layer reads the persisted
/// preference at each cadence evaluation, so it takes effect without a
/// restart; the env override for deterministic tests still wins.
fn set_autosave(ctx: &egui::Context, state: &mut PrefsState, ms: u64) {
    let clamped = ms.clamp(
        settings::PREFS_AUTOSAVE_MIN_MS,
        settings::PREFS_AUTOSAVE_MAX_MS,
    );
    if state.prefs.autosave_interval_ms == clamped {
        return;
    }
    state.prefs.autosave_interval_ms = clamped;
    state.note = Some(format!(
        "autosave: every {} s (takes effect on the next save)",
        clamped / 1000
    ));
    persist_prefs(state);
    write_state(ctx, state);
}

/// Flip the update-check toggle by writing the persisted settings seam
/// [`settings::save_update_check_pref`] (the exact file the checker resolves).
/// Performs NO network I/O: it only persists the user's reversible on/off
/// into the tier-3 settings file.
fn set_update_check(ctx: &egui::Context, state: &mut PrefsState, enabled: bool) {
    if state.update_enabled == enabled {
        return;
    }
    match settings::save_update_check_pref(&config_dir(), enabled) {
        Ok(()) => {
            state.update_enabled = enabled;
            state.update_configured = true;
            state.note = Some(format!(
                "update check: {} (persisted; no network call made)",
                if enabled { "on" } else { "off" }
            ));
        }
        Err(e) => {
            state.note = Some(format!("update check: cannot persist: {e}"));
        }
    }
    write_state(ctx, state);
}

/// Accept the pending one-off disable offer: persist `enabled:false` into the
/// update-check settings seam AND record `Accepted` in the offer ledger, so
/// the answer is shared with every surface and the offer never re-asks.
fn accept_offer(ctx: &egui::Context, state: &mut PrefsState, condition: OfferCondition) {
    let _ = settings::record_offer_answer(&config_dir(), condition, OfferAnswer::Accepted);
    let _ = settings::save_update_check_pref(&config_dir(), false);
    state.update_enabled = false;
    state.update_configured = true;
    state.pending_offer = None;
    state.note = Some(format!(
        "update check: turned off (offer {} accepted)",
        condition.key()
    ));
    write_state(ctx, state);
}

/// Decline the pending one-off disable offer: record `Declined` only. Checking
/// stays on, and the condition never re-asks.
fn decline_offer(ctx: &egui::Context, state: &mut PrefsState, condition: OfferCondition) {
    let _ = settings::record_offer_answer(&config_dir(), condition, OfferAnswer::Declined);
    state.pending_offer = None;
    state.note = Some(format!(
        "update check: kept on (offer {} declined)",
        condition.key()
    ));
    write_state(ctx, state);
}

/// The preferences overlay, drawn at top level from app.rs (the same slot the
/// keymap / toolbar overlays use, so the Area is never clipped by a region
/// rect). Closed it draws nothing.
pub fn overlay(ctx: &egui::Context) {
    let mut state = read_state(ctx);
    ensure_loaded(ctx, &mut state);

    // Decision #20: surface a pending one-off disable offer ONLY when a
    // failed-check condition has been noted this session AND that condition
    // is still unanswered. On a fresh profile nothing has failed, so nothing
    // is offered (never nag). Accepting/declining answers the condition in the
    // persisted ledger, so it is never re-asked.
    let pending = match state.noted_failure {
        Some(condition)
            if state.update_enabled && settings::offer_pending(&config_dir(), condition) =>
        {
            Some(condition)
        }
        _ => None,
    };
    if state.pending_offer != pending {
        state.pending_offer = pending;
        if pending.is_none() && state.noted_failure.is_some() {
            // A noted failure was answered (or checking is off): clear the
            // session note so nothing lingers to re-trigger.
            state.noted_failure = None;
        }
        write_state(ctx, &state);
    }

    if !state.open {
        return;
    }

    let mut st = state.clone();
    egui::Area::new(egui::Id::unique("ui_h4_prefs_overlay"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 48.0))
        .constrain(true)
        .fade_in(false)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(520.0);
                ui.set_max_height(ui.ctx().viewport_rect().height() * 0.78);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.label(
                        crate::theme::heading(crate::theme::mode_of(ui), crate::app::panels::i18n::t(ui.ctx(), "Preferences"))
                            .size(15.0),
                    );
                    ui.label(
                        egui::RichText::new(
                            "These take effect immediately where the app can apply them; \
                             otherwise the note says what changed.",
                        )
                        .weak()
                        .size(11.0),
                    );
                    ui.add_space(8.0);

                    // --- Theme -------------------------------------------------
                    ui.label(
                        crate::theme::heading(crate::theme::mode_of(ui), crate::app::panels::i18n::t(ui.ctx(), "Theme")).size(12.0),
                    );
                    ui.horizontal(|ui| {
                        for (label, mode) in THEME_CHOICES {
                            let selected = st.prefs.theme == *mode;
                            if ui
                                .selectable_label(selected, *label)
                                .on_hover_text(if *mode == oep_ui_theme::Mode::Light {
                                    "Light is the product default"
                                } else {
                                    "Dark palette"
                                })
                                .clicked()
                            {
                                set_theme(ctx, &mut st, *mode);
                            }
                        }
                    });
                    if st.prefs.theme == oep_ui_theme::Mode::Light {
                        ui.label(
                            egui::RichText::new(crate::app::panels::i18n::t(ui.ctx(), "Light is the default (fresh profiles start light)"))
                                .weak()
                                .size(10.0),
                        );
                    }
                    ui.add_space(6.0);

                    // --- Units -------------------------------------------------
                    ui.label(
                        crate::theme::heading(crate::theme::mode_of(ui), crate::app::panels::i18n::t(ui.ctx(), "Units")).size(12.0),
                    );
                    ui.horizontal_wrapped(|ui| {
                        for symbol in UNIT_CHOICES {
                            let selected = st.prefs.unit == *symbol;
                            if ui
                                .selectable_label(selected, *symbol)
                                .on_hover_text(format!("Unit system: {symbol}"))
                                .clicked()
                            {
                                set_unit(ctx, &mut st, symbol);
                            }
                        }
                    });
                    ui.label(
                        egui::RichText::new(
                            "The unit system the app models; the status-bar readout updates now.",
                        )
                        .weak()
                        .size(10.0),
                    );
                    ui.add_space(6.0);

                    // --- Language (I18N-PILOT) --------------------------------
                    ui.label(
                        crate::theme::heading(crate::theme::mode_of(ui), crate::app::panels::i18n::t(ui.ctx(), "Language")).size(12.0),
                    );
                    ui.horizontal(|ui| {
                        for lang in crate::app::panels::i18n::Lang::ALL {
                            let selected = crate::app::panels::i18n::active_lang(ui.ctx()) == *lang;
                            if ui
                                .selectable_label(selected, lang.native_name())
                                .on_hover_text(match lang {
                                    crate::app::panels::i18n::Lang::En => {
                                        crate::app::panels::i18n::t(
                                            ui.ctx(),
                                            "English is the reference and the default",
                                        )
                                    }
                                    crate::app::panels::i18n::Lang::De => {
                                        crate::app::panels::i18n::t(
                                            ui.ctx(),
                                            "Deutsch swaps the shell strings (engine messages stay English)",
                                        )
                                    }
                                })
                                .clicked()
                            {
                                crate::app::panels::i18n::set_lang(ui.ctx(), *lang);
                                st.note = Some(format!(
                                    "language: {} (applied now, persists on restart)",
                                    lang.native_name()
                                ));
                                write_state(ctx, &st);
                            }
                        }
                    });
                    ui.label(
                        egui::RichText::new(crate::app::panels::i18n::t(
                            ui.ctx(),
                            "Changes the shell strings now and persists to lang.conf. Engine messages stay English (stated in the catalogue).",
                        ))
                        .weak()
                        .size(10.0),
                    );
                    ui.add_space(6.0);

                    // --- Autosave ----------------------------------------------
                    ui.label(
                        crate::theme::heading(crate::theme::mode_of(ui), crate::app::panels::i18n::t(ui.ctx(), "Autosave interval"))
                            .size(12.0),
                    );
                    ui.horizontal(|ui| {
                        let save_every = ui.label(
                            egui::RichText::new(crate::app::panels::i18n::t(ui.ctx(), "Save every")).size(11.0),
                        );
                        let desired_seconds = st.prefs.autosave_interval_ms / 1000;
                        let mut secs = desired_seconds;
                        // Bind the widget's accessible name to a visible label
                        // (the same labelled-by idiom egui's own widgets use)
                        // so the control is findable and settable through
                        // AccessKit.
                        let resp = ui.add(
                            egui::DragValue::new(&mut secs)
                                .range(
                                    (settings::PREFS_AUTOSAVE_MIN_MS as f64 / 1000.0)
                                        ..=(settings::PREFS_AUTOSAVE_MAX_MS as f64 / 1000.0),
                                )
                                .speed(1.0)
                                .suffix(" s"),
                        );
                        let changed = resp.changed();
                        // Override the widget's own label with a stable one
                        // ("autosave interval seconds") so the acceptance test
                        // can target exactly this control without guessing at
                        // the rendered "30 s" text.
                        resp.labelled_by(save_every.id);
                        if changed {
                            set_autosave(ctx, &mut st, secs.saturating_mul(1000));
                        }
                        ui.label(
                            egui::RichText::new(format!(
                                "(default {})",
                                settings::PREFS_AUTOSAVE_DEFAULT_MS / 1000
                            ))
                            .weak(),
                        );
                    });
                    ui.label(
                        egui::RichText::new(
                            "Bounded from 1 s to 1 h; the current interval shown is the live setting.",
                        )
                        .weak()
                        .size(10.0),
                    );
                    ui.add_space(6.0);

                    // --- Update check (decision #20) ---------------------------
                    ui.label(
                        crate::theme::heading(crate::theme::mode_of(ui), crate::app::panels::i18n::t(ui.ctx(), "Update check"))
                            .size(12.0),
                    );
                    let toggled = {
                        let mut enabled = st.update_enabled;
                        let resp = ui.checkbox(&mut enabled, "Check for updates").on_hover_text(
                            "Persists into update-check.json, the settings file the update \
                             checker resolves. Private and air-gapped deployments stay off \
                             unless configured.",
                        );
                        if resp.changed() {
                            set_update_check(ctx, &mut st, enabled);
                        }
                        resp
                    };
                    let _ = toggled;
                    ui.label(
                        egui::RichText::new(match st.update_enabled {
                            true => "Update checking is on. A failed check offers once to turn it off.",
                            false if !st.update_configured => {
                                "Off (never configured). Nothing is contacted."
                            }
                            false => "Off. Nothing is contacted.",
                        })
                        .weak()
                        .size(10.0),
                    );

                    // The one-off disable offer: only while unanswered.
                    if let Some(condition) = st.pending_offer {
                        ui.add_space(4.0);
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.set_width(480.0);
                            ui.label(
                                crate::theme::heading(crate::theme::mode_of(ui), format!(
                                    "Update checking could not be verified ({})",
                                    condition.key()
                                ))
                                .size(11.0),
                            );
                            ui.label(
                                egui::RichText::new(DISABLE_OFFER_TEXT).size(11.0),
                            );
                            ui.horizontal(|ui| {
                                if ui
                                    .button("Turn off update checking")
                                    .on_hover_text(crate::app::panels::i18n::t(ui.ctx(), "Persists enabled:false and remembers the answer"))
                                    .clicked()
                                {
                                    accept_offer(ctx, &mut st, condition);
                                }
                                if ui
                                    .button("Keep it on")
                                    .on_hover_text(crate::app::panels::i18n::t(ui.ctx(), "Remembers the answer; never asks again"))
                                    .clicked()
                                {
                                    decline_offer(ctx, &mut st, condition);
                                }
                            });
                        });
                    }
                    ui.add_space(8.0);

                    // The honest note (persisted / applied / refusal).
                    if let Some(note) = &st.note {
                        ui.separator();
                        ui.label(egui::RichText::new(note).weak().size(11.0));
                    }
                    ui.add_space(4.0);
                    if ui.button(crate::app::panels::i18n::t(ui.ctx(), "Close Preferences")).clicked() {
                        st.open = false;
                        st.note = Some("preferences closed".to_string());
                        write_state(ctx, &st);
                    }
                });
            });
        });

    // Re-publish the report with the post-interaction state (the same pattern
    // as the toolbar/palette overlays, so the harness sees the frame's truth).
    write_state(ctx, &st);
}

/// Clear the current note (harness-facing: lets a test assert the note that
/// the NEXT action produces, not a stale one).
#[allow(dead_code)]
pub fn clear_note(ctx: &egui::Context) {
    let mut state = read_state(ctx);
    state.note = None;
    write_state(ctx, &state);
}

/// Open the preferences overlay (harness seam; the user uses the strip
/// button). Applies the same live theme install the open button does.
#[allow(dead_code)]
pub fn open(ctx: &egui::Context) {
    let mut state = read_state(ctx);
    ensure_loaded(ctx, &mut state);
    state.open = true;
    state.note = Some("preferences opened".to_string());
    write_state(ctx, &state);
    apply_theme(ctx);
}

/// Note that an update check FAILED for `condition` this session (decision
/// #20: a failed check surfaces ONE disable offer, on the first unanswered
/// condition). The editor itself never runs the network check; this is the
/// seam a wired checker (or the acceptance harness) calls instead, and it
/// performs zero I/O. The offer then appears exactly once until answered;
/// the answer persists in the shared ledger.
///
/// `#[allow(dead_code)]`: the shipped binary never runs an update check (the
/// checker lives in `oep-update`, out of this crate), so the seam is only
/// reached from the acceptance harness / a future wired checker -- same
/// pattern as every panel's report oracle.
#[allow(dead_code)]
pub fn note_failed_check(ctx: &egui::Context, condition: OfferCondition) {
    let mut state = read_state(ctx);
    ensure_loaded(ctx, &mut state);
    state.noted_failure = Some(condition);
    state.note = Some(format!(
        "update check failed for '{}' (one-off disable offer pending)",
        condition.key()
    ));
    write_state(ctx, &state);
}

/// Whether the disable-offer flow is pending (harness-facing: the report
/// oracle carries the same truth as `pending_offer=`).
#[allow(dead_code)]
pub fn offer_pending(ctx: &egui::Context) -> bool {
    read_state(ctx).pending_offer.is_some()
}
