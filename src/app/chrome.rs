use super::{
    all_schemes, apply_visuals, help_panel_visible, scheme_by_id, tour, LayoutMode, LocalCasApp,
};
use crate::sage::BridgeStatus;

/// Logical size of the dedicated header brand mark beside the app title.
pub(super) const HEADER_MARK_SIZE: f32 = 26.0;

impl LocalCasApp {
    pub(super) fn header_brand_texture(&self) -> Option<&egui::TextureHandle> {
        self.header_mark_texture
            .as_ref()
            .or(self.logo_texture.as_ref())
    }

    /// Render the shared header and the active layout (Rail or Desk) chrome.
    pub(super) fn chrome_ui(&mut self, ui: &mut egui::Ui, available_width: f32) {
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

    pub(super) fn header_ui(&mut self, ui: &mut egui::Ui) {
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

    pub(super) fn settings_dialog_ui(&mut self, ctx: &egui::Context) {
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
