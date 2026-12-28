use super::{
    all_schemes, apply_visuals, has_exportable_history, help_panel_visible, scheme_by_id, tour,
    ExportFormat, LayoutMode, LocalCasApp,
};
use crate::cas::{BackendCapabilities, BackendFeature, BackendId, BackendStatus};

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
        if self.export.last_result().is_some() {
            egui::Panel::top("export_notice").show(ui, |ui| self.export_notice_ui(ui));
        }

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
        self.export.poll();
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
            status_pill(ui, self.active_backend, &self.status);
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
                    .on_hover_text("Open the Examples, Formulas, Constants & Guide browser");
                examples_rect = Some(response.rect);
                if response.clicked() {
                    self.browser.open_examples();
                }
                let export_busy = self.export.is_running();
                let export_enabled = has_exportable_history(&self.session.entries) && !export_busy;
                let export_label = if export_busy {
                    "Exporting…"
                } else {
                    "Export"
                };
                let export_response = ui
                    .add_enabled(export_enabled, egui::Button::new(export_label))
                    .on_hover_text("Export calculation history to PDF, Typst, or LaTeX")
                    .on_disabled_hover_text(if export_busy {
                        "An export is already running…"
                    } else {
                        "No completed calculations to export"
                    });
                if export_response.clicked() {
                    self.start_export(ui.ctx());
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

    pub(super) fn export_notice_ui(&mut self, ui: &mut egui::Ui) {
        self.export.poll();
        if let Some(result) = self.export.last_result().cloned() {
            let mut dismiss = false;
            ui.horizontal_wrapped(|ui| {
                match result {
                    Ok(path) => {
                        ui.colored_label(
                            ui.visuals().hyperlink_color,
                            format!("Exported to {}", path.display()),
                        );
                    }
                    Err(message) => {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!("Export failed: {message}"))
                                    .color(ui.visuals().error_fg_color),
                            )
                            .wrap(),
                        );
                    }
                }
                if ui.small_button("Dismiss").clicked() {
                    dismiss = true;
                }
            });
            if dismiss {
                self.export.dismiss();
            }
        }
    }

    pub(super) fn settings_dialog_ui(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }

        let mut save = false;
        let mut cancel = false;
        let mut start_tour = false;
        let max_scroll_height = (ctx.content_rect().height() - 120.0).max(120.0);
        let modal = egui::Modal::new(egui::Id::unique("localcas_settings")).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.heading("Settings");
            ui.add_space(8.0);
            ui.allocate_ui_with_layout(
                egui::vec2(460.0, max_scroll_height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("localcas_settings_scroll")
                        .max_height(max_scroll_height)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());

                        ui.strong("CAS backend");
                        ui.horizontal(|ui| {
                            ui.radio_value(
                                &mut self.settings_backend,
                                BackendId::Sage,
                                "SageMath (default)",
                            );
                            ui.radio_value(&mut self.settings_backend, BackendId::SymPy, "SymPy");
                            ui.radio_value(&mut self.settings_backend, BackendId::Maxima, "Maxima");
                            ui.radio_value(
                                &mut self.settings_backend,
                                BackendId::Qalculate,
                                "Qalculate!",
                            );
                            ui.radio_value(
                                &mut self.settings_backend,
                                BackendId::PariGp,
                                "PARI/GP",
                            );
                        });
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!(
                                    "Active: {}",
                                    status_text_for_backend(self.active_backend, &self.status)
                                ))
                                .small(),
                            )
                            .wrap(),
                        );
                        if self.settings_backend != self.active_backend {
                            ui.weak(format!(
                                "Save switches the active backend to {}.",
                                self.settings_backend.display_name()
                            ));
                        }
                        if let BackendStatus::Error(details) = &self.status {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(details.as_str())
                                        .small()
                                        .color(ui.visuals().error_fg_color),
                                )
                                .wrap(),
                            );
                        }
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(backend_capability_summary(
                                    self.settings_backend,
                                ))
                                .small()
                                .weak(),
                            )
                            .wrap(),
                        );

                        ui.add_space(4.0);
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

                        ui.add_space(4.0);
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

                        ui.add_space(4.0);
                        ui.strong("Sage Python interpreter");
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(
                                    "Optional override for a Python that can import sage.all; blank auto-detects.",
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
                        ui.add_space(4.0);
                        ui.strong("SymPy Python interpreter");
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(
                                    "Optional override for a Python that can import sympy; blank auto-detects.",
                                )
                                .weak(),
                            )
                            .wrap(),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut self.settings_sympy_python)
                                .hint_text("Auto-detect")
                                .desired_width(f32::INFINITY),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.strong("Maxima executable")
                                .on_hover_text(
                                    "Optional override for the maxima executable; blank auto-detects.",
                                );
                            ui.add(
                                egui::TextEdit::singleline(&mut self.settings_maxima_path)
                                    .hint_text("Auto-detect")
                                    .desired_width(f32::INFINITY),
                            );
                        });

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.strong("Qalculate! executable")
                                .on_hover_text(
                                    "Optional override for the qalc executable (validated with qalc --version); blank auto-detects qalc or /usr/bin/qalc. A Python 3 interpreter is used for the stdlib-only Qalculate! proxy. LOCALCAS_QALC_PATH is also honored.",
                                );
                            ui.add(
                                egui::TextEdit::singleline(&mut self.settings_qalc_path)
                                    .hint_text("Auto-detect")
                                    .desired_width(f32::INFINITY),
                            );
                        });

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.strong("PARI/GP executable")
                                .on_hover_text(
                                    "Optional override for the gp executable (validated with gp --version); blank auto-detects gp or /usr/bin/gp. A Python 3 interpreter is used for the stdlib-only PARI/GP proxy. LOCALCAS_GP_PATH is also honored.",
                                );
                            ui.add(
                                egui::TextEdit::singleline(&mut self.settings_gp_path)
                                    .hint_text("Auto-detect")
                                    .desired_width(f32::INFINITY),
                            );
                        });

                        ui.add_space(8.0);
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

                        ui.add_space(4.0);
                        ui.strong("Export format");
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut self.settings_export_format, ExportFormat::Pdf, "PDF");
                            ui.radio_value(
                                &mut self.settings_export_format,
                                ExportFormat::Typst,
                                "Typst",
                            );
                            ui.radio_value(
                                &mut self.settings_export_format,
                                ExportFormat::Latex,
                                "LaTeX",
                            );
                        });
                        ui.add_space(6.0);
                        ui.checkbox(
                            &mut self.settings_export_clean,
                            "Clean export (typeset only)",
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(
                                    "Omit raw Sage code, plain-text fallbacks, stdout, labels, errors, \
                                     cancelled entries, and missing-image placeholders. Only typeset \
                                     inputs/results and available plot images are exported.",
                                )
                                .weak(),
                            )
                            .wrap(),
                        );

                        ui.add_space(4.0);
                        ui.strong("Typst template (PDF and Typst export)");
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(concat!(
                                    "Optional path to a readable Typst template or inline template text. ",
                                    "Leave blank for the bundled grape-suite-inspired template. ",
                                    "Custom templates must include the // LOCALCAS_HISTORY_BODY marker line."
                                ))
                                .weak(),
                            )
                            .wrap(),
                        );
                        ui.add(
                            egui::TextEdit::multiline(&mut self.settings_export_typst_template)
                                .desired_rows(2)
                                .hint_text("Bundled template")
                                .desired_width(f32::INFINITY),
                        );

                        ui.add_space(4.0);
                        ui.strong("LaTeX preamble (LaTeX export)");
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(concat!(
                                    "Optional path to a readable LaTeX preamble file or inline preamble prefix. ",
                                    "Leave blank for the built-in standalone preamble. ",
                                    "LaTeX export does not invoke a compiler; an invalid custom preamble is ",
                                    "reported when you compile the .tex with pdflatex/TeX."
                                ))
                                .weak(),
                            )
                            .wrap(),
                        );
                        ui.add(
                            egui::TextEdit::multiline(&mut self.settings_export_latex_preamble)
                                .desired_rows(2)
                                .hint_text("Built-in preamble")
                                .desired_width(f32::INFINITY),
                        );
                        });
                },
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
            let old_backend = self.settings.backend;
            let old_sage_python = self.settings.sage_python.clone();
            let old_sympy_python = self.settings.sympy_python.clone();
            let old_maxima_path = self.settings.maxima_path.clone();
            let old_qalc_path = self.settings.qalc_path.clone();
            let old_gp_path = self.settings.gp_path.clone();
            let sage_override_path = self.settings_sage_python.trim();
            let sympy_override_path = self.settings_sympy_python.trim();
            let maxima_override_path = self.settings_maxima_path.trim();
            let qalc_override_path = self.settings_qalc_path.trim();
            let gp_override_path = self.settings_gp_path.trim();
            let pandoc_path = self.settings_pandoc.trim();
            self.settings.layout = self.settings_layout;
            self.settings.color_scheme = self.settings_scheme.clone();
            self.settings.backend = self.settings_backend;
            self.settings.sage_python = if sage_override_path.is_empty() {
                None
            } else {
                Some(sage_override_path.to_string())
            };
            self.settings.sympy_python = if sympy_override_path.is_empty() {
                None
            } else {
                Some(sympy_override_path.to_string())
            };
            self.settings.maxima_path = if maxima_override_path.is_empty() {
                None
            } else {
                Some(maxima_override_path.to_string())
            };
            self.settings.qalc_path = if qalc_override_path.is_empty() {
                None
            } else {
                Some(qalc_override_path.to_string())
            };
            self.settings.gp_path = if gp_override_path.is_empty() {
                None
            } else {
                Some(gp_override_path.to_string())
            };
            self.settings.pandoc = if pandoc_path.is_empty() {
                None
            } else {
                Some(pandoc_path.to_string())
            };
            let active_override_changed = match self.settings.backend {
                BackendId::Sage => self.settings.sage_python != old_sage_python,
                BackendId::SymPy => self.settings.sympy_python != old_sympy_python,
                BackendId::Maxima => self.settings.maxima_path != old_maxima_path,
                BackendId::Qalculate => self.settings.qalc_path != old_qalc_path,
                BackendId::PariGp => self.settings.gp_path != old_gp_path,
                BackendId::Custom(_) => false,
            };
            let backend_changed = self.settings.backend != old_backend;
            self.settings.export_format = self.settings_export_format;
            self.settings.export_clean = self.settings_export_clean;
            let export_template = self.settings_export_typst_template.trim();
            self.settings.export_typst_template = if export_template.is_empty() {
                None
            } else {
                Some(export_template.to_string())
            };
            let export_preamble = self.settings_export_latex_preamble.trim();
            self.settings.export_latex_preamble = if export_preamble.is_empty() {
                None
            } else {
                Some(export_preamble.to_string())
            };
            self.typst.set_pandoc(self.settings.pandoc.clone());
            self.browser.set_pandoc(self.settings.pandoc.clone());
            self.persist_settings();
            if backend_changed || active_override_changed {
                let backend = self.settings.backend;
                let handle = self.spawn_backend_handle(backend);
                self.switch_backend(backend, handle);
            }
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

pub fn status_text_for_backend(backend: BackendId, status: &BackendStatus) -> String {
    let name = backend.display_name();
    match status {
        BackendStatus::Starting => "Starting…".to_string(),
        BackendStatus::Ready { version } => {
            let version = version.trim();
            if version.is_empty() {
                format!("● {name}")
            } else if version.starts_with(name) {
                format!("● {version}")
            } else {
                format!("● {name} {version}")
            }
        }
        BackendStatus::Restarting => "Restarting…".to_string(),
        BackendStatus::Error(message) => {
            let lower = message.to_ascii_lowercase();
            if lower.contains("failed to find")
                || lower.contains("interpreter")
                || lower.contains("no python")
                || lower.contains("failed to spawn worker")
            {
                format!("{name} not found — check Settings")
            } else {
                format!("{name} error — check Settings")
            }
        }
    }
}

/// Default SageMath status label kept for compatibility with older callers.
pub fn status_text(status: &BackendStatus) -> String {
    status_text_for_backend(BackendId::Sage, status)
}

/// Full diagnostic details (shown as a tooltip and in Settings).
pub fn status_detail(status: &BackendStatus) -> Option<&str> {
    match status {
        BackendStatus::Error(message) => Some(message.as_str()),
        _ => None,
    }
}

fn backend_capability_summary(backend: BackendId) -> String {
    let capabilities = BackendCapabilities::for_backend(backend);
    let name = backend.display_name();
    let supported: Vec<&str> = BackendFeature::ALL
        .iter()
        .filter(|feature| capabilities.supports(**feature))
        .map(|feature| feature.label())
        .collect();
    let unavailable: Vec<&str> = BackendFeature::ALL
        .iter()
        .filter(|feature| !capabilities.supports(**feature))
        .map(|feature| feature.label())
        .collect();
    if unavailable.is_empty() {
        format!("{name} supports all localcas features.")
    } else {
        format!(
            "{name} supports: {}. Unavailable in {name}: {}. Select SageMath in Settings for unavailable features.",
            supported.join(", "),
            unavailable.join(", ")
        )
    }
}

fn status_pill(ui: &mut egui::Ui, backend: BackendId, status: &BackendStatus) {
    let text = status_text_for_backend(backend, status);
    let text_color = match status {
        BackendStatus::Ready { .. } => ui.visuals().text_color(),
        BackendStatus::Error(_) => ui.visuals().error_fg_color,
        BackendStatus::Starting | BackendStatus::Restarting => ui.visuals().weak_text_color(),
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
