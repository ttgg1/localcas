mod desk;
pub mod help_panel;
pub mod input;
mod paths;
mod preview;
mod rail;
mod result_card;
pub mod scheme;
mod state;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::mathlang::diagnostics::Diagnostic;
use crate::mathlang::CompiledCalculation;
use crate::render::MathRenderer;
use crate::sage::{BridgeEvent, BridgeHandle, BridgeStatus};

pub use help_panel::{
    build_completion_state, context_key_for, current_word, insert_template, replace_completion,
    session_var_names, CompletionState, HelpActions, HelpContext,
};
pub use input::recall_history;
pub use paths::{cache_dir, config_dir, data_dir};
use scheme::{all_schemes, apply_visuals, plot_style, scheme_by_id, ColorScheme};
pub use state::{
    load_history, load_settings, outcome_from_result, outcome_from_result_with_background,
    save_history, save_settings, selected_entry, HistoryEntry, LayoutMode, Outcome, Session,
    Settings, HISTORY_CAP,
};

pub type PlotTextures = HashMap<(PathBuf, [u8; 3]), Result<egui::TextureHandle, String>>;

pub fn run() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("localcas")
            .with_inner_size([1100.0, 760.0])
            .with_min_inner_size([720.0, 520.0]),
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
    pub settings_error: Option<String>,
    pub session: Session,
    pub input: String,
    pub diagnostics: Vec<Diagnostic>,
    pub compiled_input: Option<(String, Result<CompiledCalculation, Vec<Diagnostic>>)>,
    pub completion: Option<CompletionState>,
    pub pending_cursor: Option<usize>,
    pub renderer: MathRenderer,
    pub bridge: BridgeHandle,
    pub status: BridgeStatus,
    pub plot_textures: PlotTextures,
    pub plot_dir: PathBuf,
    pub pending_plot_backgrounds: HashMap<u64, [u8; 3]>,
    pub history_cursor: Option<usize>,
    pub help_open: bool,
    pub focus_input: bool,
}

impl LocalCasApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings = load_settings(&config_dir());
        let settings_layout = settings.layout;
        let settings_scheme = settings.color_scheme.clone();
        let settings_sage_python = settings.sage_python.clone().unwrap_or_default();
        let session = Session::new(load_history(&data_dir()));
        let plot_dir = cache_dir().join("plots");
        let _ = std::fs::create_dir_all(&plot_dir);

        // Apply the persisted scheme before the first frame.
        apply_visuals(&cc.egui_ctx, &scheme_by_id(&settings.color_scheme));

        let repaint_ctx = cc.egui_ctx.clone();
        let notify: Arc<dyn Fn() + Send + Sync> = Arc::new(move || repaint_ctx.request_repaint());
        let bridge = BridgeHandle::spawn(settings.sage_python.clone(), plot_dir.clone(), notify);

        Self {
            settings,
            settings_open: false,
            settings_layout,
            settings_scheme,
            settings_sage_python,
            settings_error: None,
            session,
            input: String::new(),
            diagnostics: Vec::new(),
            compiled_input: None,
            completion: None,
            pending_cursor: None,
            renderer: MathRenderer::new(),
            bridge,
            status: BridgeStatus::Starting,
            plot_textures: HashMap::new(),
            plot_dir,
            pending_plot_backgrounds: HashMap::new(),
            history_cursor: None,
            help_open: true,
            focus_input: true,
        }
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
        self.settings_open = true;
    }

    fn close_settings(&mut self) {
        self.settings_open = false;
        self.settings_scheme = self.settings.color_scheme.clone();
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

    fn header_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("localcas").strong().size(18.0));
            ui.add_space(8.0);
            status_pill(ui, &self.status);
            if let Some(error) = &self.settings_error {
                ui.colored_label(ui.visuals().error_fg_color, error.as_str());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button("Settings")
                    .on_hover_text("Open settings (Ctrl+,)")
                    .clicked()
                {
                    self.open_settings(ui.ctx());
                }
                if ui
                    .button("Help")
                    .on_hover_text("Toggle help (F1)")
                    .clicked()
                {
                    self.help_open = !self.help_open;
                }
                if ui.button("?").on_hover_text("Toggle help (F1)").clicked() {
                    self.help_open = !self.help_open;
                }
            });
        });
    }

    fn settings_dialog_ui(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }

        let mut save = false;
        let mut cancel = false;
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
            });
        });

        let should_close = modal.should_close();
        if save {
            let override_path = self.settings_sage_python.trim();
            self.settings.layout = self.settings_layout;
            self.settings.color_scheme = self.settings_scheme.clone();
            self.settings.sage_python = if override_path.is_empty() {
                None
            } else {
                Some(override_path.to_string())
            };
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

        let ctx = ui.ctx().clone();
        apply_visuals(&ctx, &self.active_scheme());

        if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::F1)) {
            self.help_open = !self.help_open;
        }
        if !self.settings_open
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma))
        {
            self.open_settings(&ctx);
        }
        if !self.settings_open
            && ui.input_mut(|input| {
                input.consume_key(
                    egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                    egui::Key::L,
                )
            })
        {
            self.toggle_layout();
        }

        egui::Panel::top("header").show(ui, |ui| self.header_ui(ui));

        match self.settings.layout {
            LayoutMode::Rail => {
                if self.help_open {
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
                if self.help_open {
                    egui::Panel::right("desk_help")
                        .default_size(320.0)
                        .min_size(220.0)
                        .resizable(true)
                        .show(ui, |ui| self.help_rail_ui(ui));
                }
                egui::CentralPanel::default().show(ui, |ui| self.desk_view(ui));
            }
        }

        self.settings_dialog_ui(&ctx);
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
        BridgeStatus::Error(message) => format!("Error: {message}"),
    }
}

fn status_pill(ui: &mut egui::Ui, status: &BridgeStatus) {
    let text = status_text(status);
    let text_color = match status {
        BridgeStatus::Ready { .. } => ui.visuals().text_color(),
        BridgeStatus::Error(_) => ui.visuals().error_fg_color,
        BridgeStatus::Starting | BridgeStatus::Restarting => ui.visuals().weak_text_color(),
    };
    egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).small().color(text_color));
        });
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
            status_text(&BridgeStatus::Error("boom".to_string())),
            "Error: boom"
        );
    }
}
