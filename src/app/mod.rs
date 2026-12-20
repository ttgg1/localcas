mod branding;
mod browser;
mod desk;
pub mod help_panel;
pub mod input;
mod paths;
mod preview;
mod rail;
mod result_card;
pub mod scheme;
mod state;
pub mod tour;
mod typst;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::mathlang::diagnostics::Diagnostic;
use crate::mathlang::CompiledCalculation;
use crate::render::MathRenderer;
use crate::sage::{BridgeEvent, BridgeHandle, BridgeStatus};
use typst::TypstManager;

pub use browser::{BrowserAction, BrowserState, BrowserTab, FormulaEditor};
pub use help_panel::{
    build_completion_state, context_key_for, current_word, insert_template, replace_completion,
    session_var_names, CompletionState, HelpActions, HelpContext,
};
pub use input::recall_history;
pub use paths::{cache_dir, config_dir, data_dir};
use scheme::{all_schemes, apply_visuals, math_style, plot_style, scheme_by_id, ColorScheme};
pub use state::{
    load_history, load_settings, outcome_from_result, outcome_from_result_with_background,
    save_history, save_settings, selected_entry, HistoryEntry, LayoutMode, Outcome, Session,
    Settings, HISTORY_CAP,
};

pub type PlotTextures = HashMap<(PathBuf, [u8; 3]), Result<egui::TextureHandle, String>>;

/// Below this content width the help rail/drawer auto-collapses unless the
/// user explicitly toggles it open (it remains toggleable at any width).
pub const HELP_AUTO_COLLAPSE_WIDTH: f32 = 900.0;

/// Logical size of the dedicated header brand mark beside the app title.
const HEADER_MARK_SIZE: f32 = 26.0;

pub fn help_panel_visible(
    help_open: bool,
    available_width: f32,
    explicit_narrow_open: bool,
) -> bool {
    help_open && (explicit_narrow_open || available_width >= HELP_AUTO_COLLAPSE_WIDTH)
}

pub fn toggle_help_state(
    help_open: bool,
    explicit_narrow_open: bool,
    available_width: f32,
) -> (bool, bool) {
    let visible = help_panel_visible(help_open, available_width, explicit_narrow_open);
    let narrow = available_width < HELP_AUTO_COLLAPSE_WIDTH;
    if visible {
        (false, false)
    } else {
        (true, narrow)
    }
}

pub fn run() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("localcas")
        .with_inner_size([1100.0, 760.0])
        .with_min_inner_size([720.0, 520.0]);
    if let Some(icon) = branding::window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "localcas",
        options,
        Box::new(|cc| Ok(Box::new(LocalCasApp::new(cc)))),
    )
}

pub struct LocalCasApp {
    pub settings: Settings,
    pub settings_open: bool,
    pub settings_layout: LayoutMode,
    pub settings_scheme: String,
    pub settings_sage_python: String,
    pub settings_pandoc: String,
    pub settings_error: Option<String>,
    pub session: Session,
    pub input: String,
    pub diagnostics: Vec<Diagnostic>,
    pub diagnostic_submitted: bool,
    pub compiled_input: Option<(String, Result<CompiledCalculation, Vec<Diagnostic>>)>,
    pub completion: Option<CompletionState>,
    pub pending_cursor: Option<usize>,
    pub logo_texture: Option<egui::TextureHandle>,
    pub header_mark_texture: Option<egui::TextureHandle>,
    pub renderer: MathRenderer,
    pub render_generation: u64,
    pub last_scheme_id: String,
    pub bridge: BridgeHandle,
    pub typst: TypstManager,
    pub status: BridgeStatus,
    pub plot_textures: PlotTextures,
    pub plot_dir: PathBuf,
    pub pending_plot_backgrounds: HashMap<u64, [u8; 3]>,
    pub history_cursor: Option<usize>,
    pub help_open: bool,
    pub help_explicit_narrow: bool,
    pub focus_input: bool,
    pub replay_warning: Option<String>,
    pub browser: BrowserState,
    pub tour: tour::TourState,
    pub tour_layout: LayoutMode,
    pub tour_targets: tour::TourTargets,
    pub tour_callout_size: egui::Vec2,
}

impl LocalCasApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let config_dir = config_dir();
        let settings = load_settings(&config_dir);
        let settings_layout = settings.layout;
        let settings_scheme = settings.color_scheme.clone();
        let settings_sage_python = settings.sage_python.clone().unwrap_or_default();
        let settings_pandoc = settings.pandoc.clone().unwrap_or_default();
        let session = Session::new(load_history(&data_dir()));
        let plot_dir = cache_dir().join("plots");
        let _ = std::fs::create_dir_all(&plot_dir);

        // Apply the persisted scheme before the first frame.
        let initial_scheme = scheme_by_id(&settings.color_scheme);
        apply_visuals(&cc.egui_ctx, &initial_scheme);
        let mut renderer = MathRenderer::new(&cc.egui_ctx);
        renderer.set_generation(1);

        let repaint_ctx = cc.egui_ctx.clone();
        let notify: Arc<dyn Fn() + Send + Sync> = Arc::new(move || repaint_ctx.request_repaint());
        let bridge = BridgeHandle::spawn(settings.sage_python.clone(), plot_dir.clone(), notify);
        let mut typst = TypstManager::new();
        typst.set_pandoc(settings.pandoc.clone());
        let mut browser = BrowserState::new(config_dir);
        browser.set_pandoc(settings.pandoc.clone());
        let logo_texture = branding::load_logo_texture(&cc.egui_ctx).ok();
        let header_mark_texture = branding::load_header_mark_texture(&cc.egui_ctx).ok();
        let tour = if tour::should_auto_start(&settings) {
            let mut state = tour::TourState::default();
            state.start();
            state
        } else {
            tour::TourState::default()
        };

        Self {
            settings,
            settings_open: false,
            settings_layout,
            settings_scheme,
            settings_sage_python,
            settings_pandoc,
            settings_error: None,
            session,
            input: String::new(),
            diagnostics: Vec::new(),
            diagnostic_submitted: false,
            compiled_input: None,
            completion: None,
            pending_cursor: None,
            logo_texture,
            header_mark_texture,
            renderer,
            render_generation: 1,
            last_scheme_id: initial_scheme.id.to_string(),
            bridge,
            typst,
            status: BridgeStatus::Starting,
            plot_textures: HashMap::new(),
            plot_dir,
            pending_plot_backgrounds: HashMap::new(),
            history_cursor: None,
            help_open: true,
            help_explicit_narrow: false,
            focus_input: true,
            replay_warning: None,
            browser,
            tour,
            tour_layout: settings_layout,
            tour_targets: HashMap::new(),
            tour_callout_size: tour::default_callout_size(),
        }
    }

    #[cfg(test)]
    fn test_app(ctx: &egui::Context) -> Self {
        let settings = Settings {
            tour_completed: true,
            ..Default::default()
        };
        let initial_scheme = scheme_by_id(&settings.color_scheme);
        apply_visuals(ctx, &initial_scheme);
        let mut renderer = MathRenderer::new(ctx);
        renderer.set_generation(1);
        Self {
            settings,
            settings_open: false,
            settings_layout: LayoutMode::Rail,
            settings_scheme: initial_scheme.id.to_string(),
            settings_sage_python: String::new(),
            settings_pandoc: String::new(),
            settings_error: None,
            session: Session::new(Vec::new()),
            input: String::new(),
            diagnostics: Vec::new(),
            diagnostic_submitted: false,
            compiled_input: None,
            completion: None,
            pending_cursor: None,
            logo_texture: branding::load_logo_texture(ctx).ok(),
            header_mark_texture: branding::load_header_mark_texture(ctx).ok(),
            renderer,
            render_generation: 1,
            last_scheme_id: initial_scheme.id.to_string(),
            bridge: BridgeHandle::disconnected(),
            typst: TypstManager::new(),
            status: BridgeStatus::Starting,
            plot_textures: HashMap::new(),
            plot_dir: PathBuf::from("/nonexistent/localcas-test-plots"),
            pending_plot_backgrounds: HashMap::new(),
            history_cursor: None,
            help_open: true,
            help_explicit_narrow: false,
            focus_input: true,
            replay_warning: None,
            browser: BrowserState::new(PathBuf::from("/nonexistent/localcas-test-config")),
            tour: tour::TourState::default(),
            tour_layout: LayoutMode::Rail,
            tour_targets: HashMap::new(),
            tour_callout_size: tour::default_callout_size(),
        }
    }

    pub(super) fn start_tour(&mut self, ctx: &egui::Context) {
        self.tour.start();
        self.tour_layout = self.settings.layout;
        self.tour_callout_size = tour::default_callout_size();
        self.focus_input = true;
        ctx.request_repaint();
    }

    fn sync_tour_layout(&mut self) {
        let layout = self.settings.layout;
        if self.tour_layout != layout {
            self.tour_layout = layout;
            self.tour.clamp(tour::steps_for_layout(layout).len());
        }
    }

    fn save_tour_completed(&mut self) {
        match tour::persist_tour_completed(&mut self.settings, &config_dir()) {
            Ok(()) => self.settings_error = None,
            Err(err) => {
                self.settings_error = Some(format!("Could not save settings: {err}"));
            }
        }
    }

    fn toggle_help(&mut self, available_width: f32) {
        let (open, explicit) =
            toggle_help_state(self.help_open, self.help_explicit_narrow, available_width);
        self.help_open = open;
        self.help_explicit_narrow = explicit;
    }

    /// Handle Esc/F1/Ctrl+,/Ctrl+Shift+L for the current input pass.
    fn handle_global_shortcuts(&mut self, ctx: &egui::Context) -> f32 {
        let available_width = ctx.content_rect().width();
        if available_width >= HELP_AUTO_COLLAPSE_WIDTH {
            self.help_explicit_narrow = false;
        }
        if tour::consume_escape(ctx, &mut self.tour) {
            self.save_tour_completed();
            ctx.request_repaint();
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::F1)) {
            self.toggle_help(available_width);
        }
        if !self.settings_open
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma))
        {
            self.open_settings(ctx);
        }
        if !self.settings_open
            && ctx.input_mut(|input| {
                input.consume_key(
                    egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                    egui::Key::L,
                )
            })
        {
            self.toggle_layout();
        }
        available_width
    }

    /// Scheme currently applied to the UI: the settings draft while the
    /// settings dialog is open (for live preview), otherwise the saved one.
    pub(super) fn active_scheme(&self) -> ColorScheme {
        let id = if self.settings_open {
            &self.settings_scheme
        } else {
            &self.settings.color_scheme
        };
        scheme_by_id(id)
    }

    pub fn poll_bridge_events(&mut self) {
        let mut terminal_outcome = false;
        while let Ok(event) = self.bridge.events().try_recv() {
            match event {
                BridgeEvent::Status(status) => self.status = status,
                // Started carries no status payload; the entry stays Pending
                // until a Completed/Cancelled event arrives.
                BridgeEvent::Started { .. } => {}
                BridgeEvent::Completed { id, outcome } => {
                    let kind = self
                        .session
                        .entries
                        .iter()
                        .find(|entry| entry.id == id)
                        .map(|entry| entry.kind.clone());
                    if let Some(kind) = kind {
                        let background = self
                            .pending_plot_backgrounds
                            .remove(&id)
                            .unwrap_or_else(|| plot_style(&scheme::default_scheme()).background);
                        let mapped =
                            outcome_from_result_with_background(&kind, outcome, background);
                        self.session.complete(id, mapped);
                        terminal_outcome = true;
                    }
                }
                BridgeEvent::Cancelled { id } => {
                    self.pending_plot_backgrounds.remove(&id);
                    self.session.cancel(id);
                    terminal_outcome = true;
                }
                BridgeEvent::ReplayWarning { message } => {
                    self.replay_warning = Some(message);
                }
            }
        }
        if terminal_outcome {
            let _ = save_history(&data_dir(), &self.session.history_for_save());
        }
    }

    fn open_settings(&mut self, ctx: &egui::Context) {
        ctx.memory_mut(|memory| memory.surrender_focus(input::input_id()));
        self.settings_layout = self.settings.layout;
        self.settings_scheme = self.settings.color_scheme.clone();
        self.settings_sage_python = self.settings.sage_python.clone().unwrap_or_default();
        self.settings_pandoc = self.settings.pandoc.clone().unwrap_or_default();
        self.settings_open = true;
    }

    fn close_settings(&mut self) {
        self.settings_open = false;
        self.settings_layout = self.settings.layout;
        self.settings_scheme = self.settings.color_scheme.clone();
        self.settings_sage_python = self.settings.sage_python.clone().unwrap_or_default();
        self.settings_pandoc = self.settings.pandoc.clone().unwrap_or_default();
        self.focus_input = true;
    }

    fn toggle_layout(&mut self) {
        self.settings.layout = match self.settings.layout {
            LayoutMode::Rail => LayoutMode::Desk,
            LayoutMode::Desk => LayoutMode::Rail,
        };
        self.persist_settings();
    }

    fn persist_settings(&mut self) {
        match save_settings(&config_dir(), &self.settings) {
            Ok(()) => self.settings_error = None,
            Err(err) => {
                self.settings_error = Some(format!("Could not save settings: {err}"));
            }
        }
    }

    fn header_brand_texture(&self) -> Option<&egui::TextureHandle> {
        self.header_mark_texture
            .as_ref()
            .or(self.logo_texture.as_ref())
    }

    /// Render the shared header and the active layout (Rail or Desk) chrome.
    fn chrome_ui(&mut self, ui: &mut egui::Ui, available_width: f32) {
        self.tour_targets.clear();
        egui::Panel::top("header").show(ui, |ui| self.header_ui(ui));

        let show_help =
            help_panel_visible(self.help_open, available_width, self.help_explicit_narrow);
        match self.settings.layout {
            LayoutMode::Rail => {
                if show_help {
                    egui::Panel::right("help_rail")
                        .default_size(300.0)
                        .min_size(220.0)
                        .resizable(true)
                        .show(ui, |ui| self.help_rail_ui(ui));
                }
                egui::CentralPanel::default().show(ui, |ui| self.rail_view(ui));
            }
            LayoutMode::Desk => {
                egui::Panel::left("desk_history")
                    .default_size(260.0)
                    .min_size(180.0)
                    .resizable(true)
                    .show(ui, |ui| self.desk_history_ui(ui));
                if show_help {
                    egui::Panel::right("desk_help")
                        .default_size(320.0)
                        .min_size(220.0)
                        .resizable(true)
                        .show(ui, |ui| self.help_rail_ui(ui));
                }
                egui::CentralPanel::default().show(ui, |ui| self.desk_view(ui));
            }
        }
    }

    fn header_ui(&mut self, ui: &mut egui::Ui) {
        let available_width = ui.ctx().content_rect().width();
        let mut settings_rect = None;
        let mut examples_rect = None;
        let header = ui.horizontal(|ui| {
            if let Some(mark) = self.header_brand_texture() {
                ui.add(
                    egui::Image::from_texture(mark)
                        .fit_to_exact_size(egui::vec2(HEADER_MARK_SIZE, HEADER_MARK_SIZE)),
                );
                ui.add_space(2.0);
            }
            ui.label(egui::RichText::new("localcas").strong().size(18.0));
            ui.add_space(8.0);
            status_pill(ui, &self.status);
            if let Some(error) = &self.settings_error {
                ui.colored_label(ui.visuals().error_fg_color, error.as_str());
            }
            if let Some(warning) = self.replay_warning.clone() {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    "Session state partially restored",
                )
                .on_hover_text(warning);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let response = ui
                    .button("Settings")
                    .on_hover_text("Open settings (Ctrl+,)");
                settings_rect = Some(response.rect);
                if response.clicked() {
                    self.open_settings(ui.ctx());
                }
                let response = ui
                    .button("Examples")
                    .on_hover_text("Open the Examples & Formulas browser");
                examples_rect = Some(response.rect);
                if response.clicked() {
                    self.browser.open_examples();
                }
                if ui
                    .button("Help")
                    .on_hover_text("Toggle help (F1)")
                    .clicked()
                {
                    self.toggle_help(available_width);
                }
            });
        });
        self.tour_targets
            .insert(tour::TourTarget::Header, header.response.rect);
        if let Some(rect) = settings_rect {
            self.tour_targets
                .insert(tour::TourTarget::SettingsButton, rect);
        }
        if let Some(rect) = examples_rect {
            self.tour_targets
                .insert(tour::TourTarget::ExamplesButton, rect);
        }
    }

    fn settings_dialog_ui(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }

        let mut save = false;
        let mut cancel = false;
        let mut start_tour = false;
        let modal = egui::Modal::new(egui::Id::unique("localcas_settings")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.heading("Settings");
            ui.add_space(8.0);

            ui.strong("Layout");
            ui.radio_value(
                &mut self.settings_layout,
                LayoutMode::Rail,
                "REPL + help rail",
            );
            ui.radio_value(
                &mut self.settings_layout,
                LayoutMode::Desk,
                "Calculator desk",
            );

            ui.add_space(10.0);
            ui.strong("Color scheme");
            egui::Grid::new("localcas_settings_color_scheme")
                .num_columns(2)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    let schemes = all_schemes();
                    for (index, scheme) in schemes.iter().enumerate() {
                        ui.radio_value(
                            &mut self.settings_scheme,
                            scheme.id.to_string(),
                            scheme.name,
                        );
                        if index % 2 == 1 {
                            ui.end_row();
                        }
                    }
                    if schemes.len() % 2 == 1 {
                        ui.end_row();
                    }
                });

            ui.add_space(10.0);
            ui.strong("Sage Python interpreter");
            ui.add(
                egui::Label::new(
                    egui::RichText::new(
                        "Optional override for a Python that can import sage.all. \
                         Leave blank to auto-detect; takes effect on next launch.",
                    )
                    .weak(),
                )
                .wrap(),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.settings_sage_python)
                    .hint_text("Auto-detect")
                    .desired_width(f32::INFINITY),
            );
            if let BridgeStatus::Error(details) = &self.status {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(details.as_str())
                            .small()
                            .color(ui.visuals().error_fg_color),
                    )
                    .wrap(),
                );
            }

            ui.add_space(10.0);
            ui.strong("Pandoc executable (Copy Typst)");
            ui.add(
                egui::Label::new(
                    egui::RichText::new(
                        "Optional override for the pandoc used by Copy Typst. Leave blank to use pandoc on PATH.",
                    )
                    .weak(),
                )
                .wrap(),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.settings_pandoc)
                    .hint_text("pandoc")
                    .desired_width(f32::INFINITY),
            );

            if let Some(error) = &self.settings_error {
                ui.add_space(6.0);
                ui.colored_label(ui.visuals().error_fg_color, error.as_str());
            }

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() {
                    save = true;
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
                if ui
                    .button("Guided tour")
                    .on_hover_text("Replay the guided tour from the beginning")
                    .clicked()
                {
                    start_tour = true;
                }
            });
        });

        let should_close = modal.should_close();
        if start_tour {
            self.close_settings();
            self.start_tour(ctx);
        } else if save {
            let override_path = self.settings_sage_python.trim();
            let pandoc_path = self.settings_pandoc.trim();
            self.settings.layout = self.settings_layout;
            self.settings.color_scheme = self.settings_scheme.clone();
            self.settings.sage_python = if override_path.is_empty() {
                None
            } else {
                Some(override_path.to_string())
            };
            self.settings.pandoc = if pandoc_path.is_empty() {
                None
            } else {
                Some(pandoc_path.to_string())
            };
            self.typst.set_pandoc(self.settings.pandoc.clone());
            self.browser.set_pandoc(self.settings.pandoc.clone());
            self.persist_settings();
            self.close_settings();
        } else if cancel || should_close {
            self.close_settings();
        }

        // Live-apply the draft scheme after a picker change; Cancel reverts
        // on the next frame through `settings.color_scheme`.
        if self.settings_open {
            apply_visuals(ctx, &scheme_by_id(&self.settings_scheme));
        }
    }
}

impl eframe::App for LocalCasApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll_bridge_events();
        self.typst.poll(ui.ctx());

        let ctx = ui.ctx().clone();
        let active_scheme = self.active_scheme();
        if active_scheme.id != self.last_scheme_id {
            self.last_scheme_id = active_scheme.id.to_string();
            self.render_generation = self.render_generation.wrapping_add(1);
            self.renderer.set_generation(self.render_generation);
        }
        self.renderer.poll(&ctx);
        apply_visuals(&ctx, &active_scheme);

        let available_width = self.handle_global_shortcuts(&ctx);

        self.sync_tour_layout();
        self.chrome_ui(ui, available_width);

        let browser_style = math_style(&active_scheme, ctx.pixels_per_point());
        let browser_action =
            browser::browser_window_ui(&ctx, &mut self.browser, &mut self.renderer, &browser_style);
        if let Some(input) = browser_action.load_input {
            self.apply_example(&input);
            self.browser.open = false;
        } else if browser_action.close {
            self.browser.open = false;
        }

        self.settings_dialog_ui(&ctx);

        let overlay_result = tour::tour_overlay_ui(
            &ctx,
            &mut self.tour,
            self.settings.layout,
            &self.tour_targets,
            &mut self.tour_callout_size,
        );
        if overlay_result.try_demo {
            self.apply_example(tour::TOUR_DEMO_INPUT);
        }
        if overlay_result.changed_state() {
            self.focus_input = true;
            ctx.request_repaint();
        }
        if overlay_result.completed {
            self.save_tour_completed();
        }
    }
}

pub fn status_text(status: &BridgeStatus) -> String {
    match status {
        BridgeStatus::Starting => "Starting…".to_string(),
        BridgeStatus::Ready { version } => {
            let version = version.trim();
            if version.is_empty() {
                "● Sage".to_string()
            } else {
                format!("● Sage {version}")
            }
        }
        BridgeStatus::Restarting => "Restarting…".to_string(),
        BridgeStatus::Error(message) => {
            let lower = message.to_ascii_lowercase();
            if lower.contains("failed to find")
                || lower.contains("interpreter")
                || lower.contains("no python")
                || lower.contains("failed to spawn worker")
            {
                "Sage not found — check Settings".to_string()
            } else {
                "Sage error — check Settings".to_string()
            }
        }
    }
}

/// Full diagnostic details (shown as a tooltip and in Settings).
pub fn status_detail(status: &BridgeStatus) -> Option<&str> {
    match status {
        BridgeStatus::Error(message) => Some(message.as_str()),
        _ => None,
    }
}

fn status_pill(ui: &mut egui::Ui, status: &BridgeStatus) {
    let text = status_text(status);
    let text_color = match status {
        BridgeStatus::Ready { .. } => ui.visuals().text_color(),
        BridgeStatus::Error(_) => ui.visuals().error_fg_color,
        BridgeStatus::Starting | BridgeStatus::Restarting => ui.visuals().weak_text_color(),
    };
    let response = egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).small().color(text_color));
        })
        .response;
    if let Some(details) = status_detail(status) {
        response.on_hover_text(details);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_text_matches_bridge_states() {
        assert_eq!(status_text(&BridgeStatus::Starting), "Starting…");
        assert_eq!(
            status_text(&BridgeStatus::Ready {
                version: "10.10".to_string()
            }),
            "● Sage 10.10"
        );
        assert_eq!(
            status_text(&BridgeStatus::Ready {
                version: String::new()
            }),
            "● Sage"
        );
        assert_eq!(status_text(&BridgeStatus::Restarting), "Restarting…");
        assert_eq!(
            status_text(&BridgeStatus::Error(
                "no Python interpreter able to import sage.all was found; tried: ...".to_string()
            )),
            "Sage not found — check Settings"
        );
        let error = BridgeStatus::Error("full probe details".to_string());
        assert_eq!(
            status_text(&error),
            "Sage error — check Settings",
            "non-discovery errors also stay concise"
        );
        assert_eq!(status_detail(&error), Some("full probe details"));
        assert_eq!(status_detail(&BridgeStatus::Starting), None);
    }

    #[test]
    fn help_panel_auto_collapses_when_narrow_but_stays_toggleable() {
        assert!(help_panel_visible(true, 1100.0, false));
        assert!(!help_panel_visible(true, 700.0, false));
        assert!(help_panel_visible(true, 700.0, true));

        // Narrow + auto-collapsed: first explicit toggle opens it.
        let (open, explicit) = toggle_help_state(true, false, 700.0);
        assert_eq!((open, explicit), (true, true));
        assert!(help_panel_visible(open, 700.0, explicit));
        // Second explicit toggle closes it.
        let (open, explicit) = toggle_help_state(open, explicit, 700.0);
        assert_eq!((open, explicit), (false, false));
        // Wide + open: toggle closes.
        assert_eq!(toggle_help_state(true, false, 1100.0), (false, false));
        // Wide + closed: toggle opens.
        assert_eq!(toggle_help_state(false, false, 1100.0), (true, false));
    }

    fn raw_input(size: egui::Vec2, events: Vec<egui::Event>) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        }
    }

    fn collect_text_shapes(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(text) => {
                out.push((text.galley.text().to_string(), text.visual_bounding_rect()));
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect_text_shapes(shape, out);
                }
            }
            _ => {}
        }
    }

    fn rendered_texts(output: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            collect_text_shapes(&clipped.shape, &mut texts);
        }
        texts
    }

    fn render_header(
        ctx: &egui::Context,
        app: &mut LocalCasApp,
        size: egui::Vec2,
        events: Vec<egui::Event>,
    ) -> Vec<(String, egui::Rect)> {
        let output = ctx.run_ui(raw_input(size, events), |ui| {
            egui::Panel::top("header").show(ui, |ui| app.header_ui(ui));
        });
        let texts = rendered_texts(&output);
        output.drop_without_applying_deltas();
        texts
    }

    fn render_desk(
        ctx: &egui::Context,
        app: &mut LocalCasApp,
        size: egui::Vec2,
        events: Vec<egui::Event>,
    ) -> Vec<(String, egui::Rect)> {
        let output = ctx.run_ui(raw_input(size, events), |ui| {
            egui::CentralPanel::default().show(ui, |ui| app.desk_view(ui));
        });
        let texts = rendered_texts(&output);
        output.drop_without_applying_deltas();
        texts
    }

    fn render_help_rail(
        ctx: &egui::Context,
        app: &mut LocalCasApp,
        size: egui::Vec2,
        events: Vec<egui::Event>,
    ) -> Vec<(String, egui::Rect)> {
        let output = ctx.run_ui(raw_input(size, events), |ui| {
            egui::Panel::right("test_help_rail")
                .default_size(320.0)
                .show(ui, |ui| app.help_rail_ui(ui));
        });
        let texts = rendered_texts(&output);
        output.drop_without_applying_deltas();
        texts
    }

    fn click_positions(press: egui::PointerButton, pos: egui::Pos2) -> [Vec<egui::Event>; 4] {
        [
            vec![egui::Event::PointerMoved(pos)],
            vec![egui::Event::PointerButton {
                pos,
                button: press,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            vec![egui::Event::PointerButton {
                pos,
                button: press,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            vec![],
        ]
    }

    #[test]
    fn header_has_one_help_button_no_question_mark_and_f1_tooltip() {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| {
            style.interaction.tooltip_delay = 0.0;
            style.interaction.show_tooltips_only_when_still = false;
        });
        let mut app = LocalCasApp::test_app(&ctx);
        let size = egui::vec2(1100.0, 760.0);
        let texts = render_header(&ctx, &mut app, size, vec![]);
        let help_texts: Vec<_> = texts.iter().filter(|(text, _)| text == "Help").collect();
        assert_eq!(
            help_texts.len(),
            1,
            "header must show exactly one Help button"
        );
        assert!(
            !texts.iter().any(|(text, _)| text.trim() == "?"),
            "header must not show a duplicate `?` button"
        );

        // Hover the Help button and verify its tooltip mentions F1.
        let help_pos = help_texts[0].1.center();
        let mut tooltip_texts = Vec::new();
        for _ in 0..3 {
            let texts = render_header(
                &ctx,
                &mut app,
                size,
                vec![egui::Event::PointerMoved(help_pos)],
            );
            tooltip_texts.extend(texts.into_iter().map(|(text, _)| text));
        }
        assert!(
            tooltip_texts
                .iter()
                .any(|text| text.contains("F1") && text.to_ascii_lowercase().contains("help")),
            "Help tooltip must mention F1; saw {tooltip_texts:?}"
        );
    }

    #[test]
    fn desk_heading_has_no_duplicate_question_mark_button() {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        let texts = render_desk(&ctx, &mut app, egui::vec2(1100.0, 760.0), vec![]);
        assert!(
            texts.iter().any(|(text, _)| text == "Calculator desk"),
            "desk heading should render"
        );
        assert!(
            !texts.iter().any(|(text, _)| text.trim() == "?"),
            "desk heading must not show a duplicate `?` button"
        );
    }

    #[test]
    fn header_help_button_toggles_help_state() {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        let size = egui::vec2(1100.0, 760.0);
        assert!(app.help_open);

        for expected_open in [false, true] {
            let texts = render_header(&ctx, &mut app, size, vec![]);
            let pos = texts
                .iter()
                .find(|(text, _)| text == "Help")
                .map(|(_, rect)| rect.center())
                .expect("Help button");
            for events in click_positions(egui::PointerButton::Primary, pos) {
                let _ = render_header(&ctx, &mut app, size, events);
            }
            assert_eq!(app.help_open, expected_open);
        }
    }

    #[test]
    fn f1_toggles_help_state() {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        let size = egui::vec2(1100.0, 760.0);
        assert!(app.help_open);

        for expected_open in [false, true] {
            let output = ctx.run_ui(
                raw_input(
                    size,
                    vec![egui::Event::Key {
                        key: egui::Key::F1,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                ),
                |ui| {
                    app.handle_global_shortcuts(ui.ctx());
                },
            );
            output.drop_without_applying_deltas();
            assert_eq!(app.help_open, expected_open);
        }
    }

    fn collect_image_meshes(shape: &egui::Shape, out: &mut Vec<(egui::TextureId, egui::Rect)>) {
        match shape {
            egui::Shape::Mesh(mesh) => {
                let mut rect = egui::Rect::NOTHING;
                for vertex in &mesh.vertices {
                    rect.extend_with(vertex.pos);
                }
                if !rect.is_negative() && rect.is_finite() {
                    out.push((mesh.texture_id, rect));
                }
            }
            egui::Shape::Rect(rect) => {
                if let Some(brush) = &rect.brush {
                    if brush.uv != egui::Rect::ZERO {
                        out.push((brush.fill_texture_id, rect.rect));
                    }
                }
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect_image_meshes(shape, out);
                }
            }
            _ => {}
        }
    }

    fn rendered_image_meshes(output: &egui::FullOutput) -> Vec<(egui::TextureId, egui::Rect)> {
        let mut meshes = Vec::new();
        for clipped in &output.shapes {
            collect_image_meshes(&clipped.shape, &mut meshes);
        }
        meshes
    }

    #[test]
    fn header_draws_dedicated_mark_texture_at_26_logical_px() {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        let mark = app
            .header_mark_texture
            .as_ref()
            .expect("test app should load the header mark texture");
        let mark_id = mark.id();
        let expected_resolution = branding::header_mark_color_image()
            .expect("header mark color image")
            .resolution();
        assert_eq!(mark.resolution(), expected_resolution);
        assert_eq!(expected_resolution, [128, 128]);
        assert!(
            (24.0..=28.0).contains(&HEADER_MARK_SIZE),
            "header mark size {HEADER_MARK_SIZE} must be 24-28 logical px"
        );

        let size = egui::vec2(1100.0, 760.0);
        let output = ctx.run_ui(raw_input(size, vec![]), |ui| {
            egui::Panel::top("header").show(ui, |ui| app.header_ui(ui));
        });
        let meshes = rendered_image_meshes(&output);
        output.drop_without_applying_deltas();
        let (_, mark_rect) = meshes
            .iter()
            .find(|(texture_id, _)| *texture_id == mark_id)
            .unwrap_or_else(|| {
                panic!(
                    "header must draw the dedicated mark texture {mark_id:?}; rendered meshes: {meshes:?}"
                )
            });
        assert!((mark_rect.width() - HEADER_MARK_SIZE).abs() < 0.01);
        assert!((mark_rect.height() - HEADER_MARK_SIZE).abs() < 0.01);
    }

    #[test]
    fn header_mark_falls_back_to_logo_then_nothing() {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        app.header_mark_texture = None;
        app.logo_texture = Some(branding::load_logo_texture(&ctx).expect("logo texture"));
        assert_eq!(
            app.header_brand_texture()
                .expect("fallback logo texture")
                .resolution(),
            [256, 256]
        );
        app.logo_texture = None;
        assert!(app.header_brand_texture().is_none());
    }

    #[test]
    fn rail_desk_narrow_and_scheme_layouts_render_without_panicking() {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        for scheme_id in ["dark_laboratory", "white_paper"] {
            let scheme = scheme_by_id(scheme_id);
            apply_visuals(&ctx, &scheme);
            for layout in [LayoutMode::Rail, LayoutMode::Desk] {
                app.settings.layout = layout;
                for size in [egui::vec2(1100.0, 760.0), egui::vec2(720.0, 520.0)] {
                    app.help_open = true;
                    app.help_explicit_narrow = false;
                    app.tour_targets.clear();
                    let output = ctx.run_ui(raw_input(size, vec![]), |ui| {
                        let available_width = ui.ctx().content_rect().width();
                        app.chrome_ui(ui, available_width);
                    });
                    output.drop_without_applying_deltas();
                }
            }
        }
    }

    #[test]
    fn guided_tour_button_replays_from_first_step_without_changing_help_state() {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        let size = egui::vec2(1100.0, 760.0);
        app.help_open = true;

        let texts = render_help_rail(&ctx, &mut app, size, vec![]);
        let pos = texts
            .iter()
            .find(|(text, _)| text == "Guided tour")
            .map(|(_, rect)| rect.center())
            .expect("Guided tour button in shared help panel");
        for events in click_positions(egui::PointerButton::Primary, pos) {
            let _ = render_help_rail(&ctx, &mut app, size, events);
        }
        assert!(app.tour.active, "Guided tour button should start the tour");
        assert_eq!(app.tour.step, 0);
        assert!(app.help_open, "replaying the tour must preserve help state");
    }
}
