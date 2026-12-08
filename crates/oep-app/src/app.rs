//! The eframe application root for the Isolith editor UI (wave A).
//!
//! The main window is a stable shell of five named regions - model tree,
//! viewport, properties, status bar and command palette host - laid out from a
//! persisted [`config::ShellLayout`] so the sizes survive a restart. Each
//! region is rendered by one module in `panels/`; palette.rs and doc.rs are
//! compiling stubs this card leaves as the seam for UI-A6 and UI-A7, so those
//! cards own one file each without touching this file.
//!
//! eframe 0.37 calls the per-frame [`eframe::App::ui`] for every repaint of
//! the root viewport, so the smoke frame budget is counted there - never via
//! wall-clock sleeps.
//!
//! The shell renders inside a single [`egui::CentralPanel`]: each native egui
//! panel registers as an AccessKit `Pane`, and UI-A2's harness asserts exactly
//! one Pane, so the five regions are labelled child Uis with an explicit
//! [`AccessKit`] `GenericContainer` role and explicit bounds rather than five
//! native panels.

// `pub mod panels;` names `src/panels/mod.rs` (relative to this file's
// directory, per the wave file map). Public so the UI-G3 acceptance harness
// can exercise the orchestrator-granted vault content seam directly
// (autosave.rs reaches it as `super::panels`; tests reach it as
// `app::panels::vault`); the panel modules stay the owned-file seams each
// card fills.
#[path = "panels/mod.rs"]
pub mod panels;

// The single input table (UI-B1 UI-INPUT-ROUTER): pointer buttons and keys
// plus their modifiers resolve here to the command tokens `oep_shell::commands`
// validates. The panels above remain the seam toggles - this module is the one
// source of truth for command bindings, and its per-frame [`input::poll`] runs
// after the panels so they win the keys they own.
#[path = "input.rs"]
pub mod input;

// UI-G3 UI-AUTOSAVE: the bounded-autosave / crash-recovery / dirty-close-guard
// layer. A sibling module (like `input`) because it owns the recovery FILE
// format and lifecycle, and it draws its two modals as the last overlay layer
// of the shell. Wiring only: all state lives in its own context store.
#[path = "autosave.rs"]
pub mod autosave;

use eframe::egui;
use egui::accesskit::Role;

use crate::config;
use crate::theme;

use std::io::Write;

/// Root application state.
pub struct App {
    /// True when launched with `--smoke`: run a bounded number of frames then
    /// request close.
    smoke: bool,
    /// True once the close request has been issued, so the smoke line is
    /// printed exactly once.
    closing: bool,
    /// Real frames counted inside [`eframe::App::ui`].
    frames: u32,
    /// Persisted five-region shell geometry (model tree / viewport /
    /// properties / status bar / command palette host).
    layout: config::ShellLayout,
    /// Status bar fields (document name, selection count, mode), stubbed to
    /// defaults now and wired to live state by later cards.
    status: panels::status::Status,
    /// Number of suppressed features, published by the tree panel every frame
    /// (UI-C4) and shown in the status bar.
    suppressed: usize,
    /// Number of rolled-back (hidden downstream) features, published by the
    /// tree panel every frame (UI-C4) and shown in the status bar.
    rolled: usize,
    /// SOLO-BOOTSTRAP: when true, this app instance auto-creates the default
    /// local vault on first launch (shipped binary; set via [`App::solo`]).
    /// Test harnesses leave it false, so unrelated suites keep today's
    /// "first run = no vault" seam and never spawn a local PDM.
    pub solo_bootstrap: bool,
}

impl App {
    /// Create the application root, loading persisted shell geometry.
    pub fn new(smoke: bool) -> Self {
        Self::build(smoke, false)
    }

    /// SOLO-BOOTSTRAP: create the shipped first-launch experience. Identical to
    /// [`App::new`] except that a first run (no `vault.conf`) auto-creates the
    /// default local vault - zero prompts, no config file, no compose. The
    /// shipped `isolith` binary constructs through this; test harnesses use
    /// [`App::new`] and keep today's "first run = no vault" seam.
    /// `#[allow(dead_code)]`: this `#[path]`-compiled module reaches main.rs in
    /// the shipped binary but is unused in the general test binaries.
    #[allow(dead_code)]
    pub fn solo(smoke: bool) -> Self {
        Self::build(smoke, true)
    }

    fn build(smoke: bool, solo_bootstrap: bool) -> Self {
        let layout = config::ShellLayout::load_from(&config::layout_path()).unwrap_or_default();
        Self {
            smoke,
            closing: false,
            frames: 0,
            layout,
            status: Default::default(),
            suppressed: 0,
            rolled: 0,
            solo_bootstrap,
        }
    }

    /// Persist the current shell geometry so a restart comes back to the same
    /// sizes. Best-effort: a missing config directory is not created by the
    /// app on its own; whoever owns bootstrapping the config dir calls this
    /// after a size change.
    pub fn persist_layout(&self) {
        let path = config::layout_path();
        if let Some(parent) = path.parent() {
            if parent.exists() {
                let _ = self.layout.save_to(&path);
            }
        }
    }

    /// Draw the five-region shell inside the already-open central panel.
    fn show_shell(&mut self, ui: &mut egui::Ui) {
        let window = ui.available_rect_before_wrap();
        let region = self.layout.regions(window);

        // Top strip: command palette host. The stub `palette::show` is the
        // seam UI-A6 fills. UI-H2 adds the "Keys (?)" affordance beside it so
        // the palette surface opens the keymap the same way the `?` key does.
        // UI-H3 adds the main toolbar row (flat single row of command buttons)
        // to the SAME strip - the shell's one existing button panel - so the
        // toolbar adds no new region and no new AccessKit pane.
        self.region(
            ui,
            "command_palette_host",
            "command palette host",
            panels::RegionKind::PaletteHost,
            region.palette_host,
            |ui, app| {
                ui.horizontal(|ui| {
                    ui.label(
                        theme::heading(
                            theme::mode_of(ui),
                            crate::app::panels::i18n::t(ui.ctx(), "Command Palette Host"),
                        )
                        .size(13.0),
                    );
                    // UI-H2: the palette-host control that opens the
                    // keyboard-map overlay (a plain labelled button, so its
                    // text is its accessible name).
                    panels::keymap::host_button(ui);
                    ui.separator();
                    // UI-H3: the main command toolbar - flat single row, its
                    // buttons route through the same dispatch seam the palette
                    // uses; Customise / Reset ride the same row.
                    panels::toolbar::strip(ui);
                    ui.separator();
                    // UI-H4: the user preferences surface (theme, units,
                    // autosave cadence, update-check toggle). A labelled
                    // button opens the overlay; the toggle state is live.
                    panels::prefs::host_button(ui);
                });
                panels::palette::show(ui.ctx(), app);
            },
        );

        // Left column: model tree.
        self.region(
            ui,
            "model_tree",
            "model tree",
            panels::RegionKind::ModelTree,
            region.model_tree,
            panels::tree::show,
        );

        // Wave-E (UI-E1 UI-ASSY-TREE): the assembly tree, nested in the lower
        // portion of the model-tree column (same x-span, bottom 48%) so the
        // five locked regions keep their exact rects. Rendered after the
        // model tree so its raised panel paints over the column's lower area.
        self.region(
            ui,
            "assembly_tree",
            "assembly tree",
            panels::RegionKind::Assembly,
            region.assembly,
            panels::assy_tree::show,
        );

        // Centre column: viewport.
        self.region(
            ui,
            "viewport",
            "viewport",
            panels::RegionKind::Viewport,
            region.viewport,
            panels::viewport::show,
        );

        // Right column: properties.
        self.region(
            ui,
            "properties",
            "properties",
            panels::RegionKind::Properties,
            region.properties,
            panels::properties::show,
        );

        // Wave-F (UI-F1 UI-SHEET): the drafting region (sheet tree + sheet
        // properties), nested in the lower portion of the properties column
        // (right column) so the five locked regions keep their exact rects.
        // Rendered after the properties panel so its raised panel paints over
        // the column's lower area, exactly like the assembly tree in the
        // model-tree column.
        self.region(
            ui,
            "drafting",
            "drafting",
            panels::RegionKind::Drafting,
            region.drafting,
            panels::sheet::show,
        );

        // Bottom strip: status bar.
        self.region(
            ui,
            "status_bar",
            "status bar",
            panels::RegionKind::StatusBar,
            region.status_bar,
            |ui, app| {
                panels::status::show(ui, &app.status);
                // UI-C4: the status bar also reports the honest suppressed and
                // rolled-back counts the tree panel publishes each frame.
                if app.suppressed > 0 || app.rolled > 0 {
                    ui.separator();
                    if app.suppressed > 0 {
                        ui.label(format!("{} suppressed", app.suppressed));
                    }
                    if app.rolled > 0 {
                        ui.separator();
                        ui.label(format!("{} rolled back", app.rolled));
                    }
                }
                // UI-H2: the context-true footer hints (three to five keys for
                // the current context, from the registry hint priority).
                ui.separator();
                ui.label(panels::keymap::footer_text(ui.ctx()));
                // UI-H4: the live units readout (the user's unit-system
                // preference, mm default). Updates the next frame when the
                // preference changes -- no restart needed.
                ui.separator();
                ui.label(
                    egui::RichText::new(
                        crate::app::panels::i18n::t(ui.ctx(), "units: {}")
                            .replace("{}", &panels::prefs::active_unit(ui.ctx())),
                    )
                    .weak(),
                );
            },
        );
    }

    /// Lay out one shell region: a labelled child Ui at exactly `rect`.
    ///
    /// Keeping each region a child Ui (not a native egui panel) preserves the
    /// single-Pane AccessKit contract UI-A2's harness asserts. The node gets a
    /// stable accessible name and, because egui only bounds focusable widget
    /// nodes automatically, an explicit bounds set from the region rect so a
    /// test can assert the geometry (no overlap, no clipping) at any window
    /// size.
    ///
    /// UI-A9 UI-SHELL-CONTRAST: the region is painted as a panel - a raised
    /// fill (SURFACE_RAISED) distinct from the flat window surface, plus a 1px
    /// BORDER hairline - all from [`panels::region_frame`], resolved for the
    /// active theme mode so dark is treated as deliberately as light. The fill
    /// is painted behind the content and the hairline on top of it, so the
    /// viewport's rasterizer frame stays inside its border. Pure painting:
    /// the child Ui's `max_rect` is unchanged, so the AccessKit geometry the
    /// layout test asserts is untouched.
    fn region<R>(
        &mut self,
        ui: &mut egui::Ui,
        id_salt: &'static str,
        accessible_name: &str,
        kind: panels::RegionKind,
        rect: egui::Rect,
        add_contents: impl FnOnce(&mut egui::Ui, &mut App) -> R,
    ) {
        let mode = if ui.style().visuals.dark_mode {
            oep_ui_theme::Mode::Dark
        } else {
            oep_ui_theme::Mode::Light
        };
        let frame = panels::region_frame(kind, mode);
        // Raised fill behind the region content (drop the painter so the
        // scope can borrow `ui` mutably).
        {
            let painter = ui.painter();
            painter.rect_filled(rect, frame.corner_radius, frame.fill);
        }
        let inner = ui.scope_builder(
            egui::UiBuilder::new()
                .id_salt(id_salt)
                .max_rect(rect)
                .accessibility_label(accessible_name)
                .accessibility_role(Role::GenericContainer),
            |ui| add_contents(ui, self),
        );
        // Hairline on top, so every region's edge (viewport raster included)
        // reads as a deliberate panel seam even where content touches it.
        {
            let painter = ui.painter();
            painter.rect_stroke(
                rect,
                frame.corner_radius,
                frame.stroke,
                egui::StrokeKind::Middle,
            );
        }
        // Explicit node bounds: `fill_accesskit_node_common` only runs for
        // focusable widgets, so without this the region node has no geometry
        // for tests (or screen readers) to inspect.
        ui.ctx().accesskit_node_builder(inner.response.id, |node| {
            node.set_bounds(egui::accesskit::Rect {
                x0: rect.min.x.into(),
                y0: rect.min.y.into(),
                x1: rect.max.x.into(),
                y1: rect.max.y.into(),
            });
        });
    }
}

impl Drop for App {
    /// UI-G1 UI-VAULT: tearing the app root down also tears down the spawned
    /// local `oep-pdm` child (the local vault). This covers every exit path,
    /// including the kittest harness-drop that never reaches `on_exit`, and is
    /// a cheap no-op when no local service was started. Redundant with the
    /// `on_exit` stop below by design: at most one child can be registered.
    fn drop(&mut self) {
        panels::vault::stop_local_service();
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.smoke && !self.closing {
            // Count frames in the per-frame callback; no sleep-based timing.
            // Keep requesting repaints so the idle winit event loop issues a
            // real frame each pass instead of waiting for input; the counter
            // then advances deterministically to SMOKE_FRAMES.
            self.frames += 1;
            if self.frames >= config::SMOKE_FRAMES {
                self.closing = true;
                // Flush so the smoke line survives a captured (piped) stdout.
                println!("frames={} smoke ok", self.frames);
                let _ = std::io::stdout().flush();
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ui.ctx().request_repaint();
            }
        }

        // UI-H4 UI-PREFS: apply the persisted/live theme every frame BEFORE
        // the shell draws so a preference change (and a persisted-dark
        // restart) renders immediately -- no restart needed when a preference
        // flips. Fresh profiles resolve to light, which matches the startup
        // install, so this is a no-op there.
        panels::prefs::apply_theme(ui.ctx());

        egui::CentralPanel::default().show(ui, |ui| {
            self.show_shell(ui);
        });

        // UI-H2 UI-KEYMAP: early Escape seam - while the overlay is open,
        // Escape closes it BEFORE the central panel runs, so it wins over the
        // viewport's sketch-exit Escape in every context. When the overlay is
        // closed this consumes nothing, so all surfaces keep their Escape.
        panels::keymap::pre_escape(ui.ctx());

        // UI-H4 UI-PREFS: the same early-Escape contract for the preferences
        // overlay -- while it is open, Escape closes it (never trapped).
        panels::prefs::pre_escape(ui.ctx());

        // UI-H5 UI-ONBOARDING: the same early-Escape contract for the
        // first-run guidance -- while it is shown, Escape dismisses it
        // permanently (persisted, never re-appears). Once dismissed (or never
        // shown) it consumes nothing, so all other surfaces keep their Escape.
        panels::onboarding::pre_escape(ui.ctx());

        // UI-H2 UI-KEYMAP: the `?` toggle runs after the central panel (so a
        // focused text field - palette filter, doc recent - claims the
        // literal `?` first) and before the doc panel's per-frame Escape
        // consume; when the overlay is closed this poll leaves every key
        // untouched, so the panels keep their keys exactly as before.
        panels::keymap::poll(ui.ctx());

        // The doc lifecycle seam (UI-A7) hangs off the ctx/app shape app.rs
        // already calls; it draws nothing until that card fills it.
        panels::doc::show(ui.ctx(), self);

        // UI-G1 UI-VAULT: the PDM vault panel (browse / open / check out /
        // check in and the connection model). Self-contained overlay + the
        // status-bar readout, drawn after the doc layer exactly like the
        // palette. Wiring only: the panel owns all its state.
        panels::vault::show(ui.ctx(), self);

        // UI-G2 UI-HISTORY-PANEL: the revision history + restore panel, drawn
        // beside the vault overlay over the same connection. Wiring only: the
        // panel reads the vault report oracle and owns all its state.
        panels::history::show(ui.ctx(), self);

        // UI-G3 UI-AUTOSAVE: the autosave / recovery / dirty-close layer,
        // drawn LAST so its recovery-offer and close-guard modals sit above
        // every other overlay, and after the vault panel has published its
        // fresh per-frame report this frame (the autosave dirty check reads
        // it). Wiring only: the module owns all its state.
        autosave::show(ui.ctx(), self);

        // UI-H2 UI-KEYMAP: the `?` overlay and footer hints. `poll` ran
        // before the doc panel above (its Escape wins only while its own
        // overlay is open); the overlay is drawn last so it sits above every
        // other layer. Pure context-store wiring; nothing here mutates a
        // document.
        panels::keymap::overlay(ui.ctx());

        // UI-H3 UI-TOOLBAR: the customise overlay (add / remove / reorder /
        // reset). Drawn at top level like the keymap overlay so its Area is
        // never clipped by a region rect; closed it draws nothing.
        panels::toolbar::overlay(ui.ctx());

        // UI-H4 UI-PREFS: the preferences overlay (theme, units, autosave
        // cadence, update-check toggle + one-off disable offer). Drawn at top
        // level, above the toolbar customise overlay so it never clips and the
        // offer modal sits above every other layer; closed it draws nothing.
        panels::prefs::overlay(ui.ctx());

        // UI-H5 UI-ONBOARDING: the first-run guidance overlay (names the three
        // things that matter, dismissible, never blocks the editor). Drawn at
        // top level above the other overlays so a fresh profile actually sees
        // it once; once dismissed or completed it draws nothing and never
        // reappears (persisted through the settings surface).
        panels::onboarding::show(ui.ctx());

        // The one input table (UI-B1 UI-INPUT-ROUTER) runs LAST so every
        // panel-owned key wins first this frame (palette Ctrl+K, doc panel
        // Escape + Ctrl+O/S/R, viewport drags, UI-H2 `?`); only key presses no
        // panel claimed reach the router, which resolves them to command tokens
        // and routes them through the shared registry. It draws nothing, so the
        // one-Pane AccessKit contract is untouched.
        input::poll(ui.ctx());
    }

    /// Called once on shutdown (real native run): persist the shell sizes so a
    /// restart comes back to the same layout. Best-effort and only when the
    /// config directory exists, so tests (which run under kittest and never
    /// reach a real shutdown) cannot scatter files across the host.
    ///
    /// UI-D1: oep-app enables eframe's `glow` feature (the card's honest
    /// "wgpu when available, glow otherwise" fallback), which changes
    /// `eframe::App::on_exit` to also receive the glow context. This
    /// signature-only adjustment preserves the prior behaviour; flagged as a
    /// card-required touch to app.rs (owned-files rule naming).
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(parent) = config::layout_path().parent() {
            if parent.exists() {
                self.persist_layout();
            }
        }
        // UI-G1 UI-VAULT: a real window close stops the spawned local `oep-pdm`
        // (the local vault is this host's child process; it is torn down on
        // exit and reopened on next launch from the same persist dir).
        panels::vault::stop_local_service();
        // UI-G3 UI-AUTOSAVE: the marker lifecycle on a real close. A clean
        // exit clears the marker + recovery file; a Save-on-close preserved
        // them via this module's exit disposition.
        autosave::on_exit_hook();
    }
}
