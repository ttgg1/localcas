use super::{
    all_schemes, apply_visuals, has_exportable_history, help_drawer_width, help_presentation,
    scheme_by_id, tour, BackendAvailability, ExportFormat, HelpPresentation, LayoutMode,
    LocalCasApp, DESK_CENTER_MIN_WIDTH, DESK_HELP_MIN_WIDTH, DESK_HISTORY_MIN_WIDTH,
    HELP_DRAWER_MARGIN,
};
use crate::app::scheme::{accessible_row_info, paint_row_focus};
use crate::cas::{BackendCapabilities, BackendFeature, BackendId, BackendStatus};

/// Logical size of the dedicated header brand mark beside the app title.
pub(super) const HEADER_MARK_SIZE: f32 = 26.0;

fn settings_modal_id() -> egui::Id {
    egui::Id::unique("localcas_settings")
}

fn settings_modal_area() -> egui::Area {
    egui::Modal::default_area(settings_modal_id()).accessible_name("Settings")
}

/// Layer of the Settings modal, used to block background focus while it is open.
pub(super) fn settings_modal_layer() -> egui::LayerId {
    settings_modal_area().layer()
}

impl LocalCasApp {
    pub(super) fn header_brand_texture(&self) -> Option<&egui::TextureHandle> {
        self.header_mark_texture
            .as_ref()
            .or(self.logo_texture.as_ref())
    }

    /// Render the shared header and the active layout (Rail or Desk) chrome.
    pub(super) fn chrome_ui(&mut self, ui: &mut egui::Ui, available_width: f32) {
        super::result_card::snapshot_focus_for_copy(ui.ctx());
        self.tour_targets.clear();
        egui::Panel::top("header").show(ui, |ui| self.header_ui(ui));
        if self.export.is_running() || self.export.last_result().is_some() {
            egui::Panel::top("export_notice").show(ui, |ui| self.export_notice_ui(ui));
        }

        let presentation =
            help_presentation(self.help_open, available_width, self.help_explicit_narrow);
        let show_help = presentation != HelpPresentation::Hidden;
        if show_help {
            let context = self.current_help_context(ui.ctx());
            let entry_key = crate::help::entry(context.key)
                .unwrap_or_else(crate::help::quick_start)
                .key;
            self.help_details.sync(true, entry_key);
        } else {
            self.help_details.sync(false, "");
        }
        let content_rect = ui.available_rect_before_wrap();
        match self.settings.layout {
            LayoutMode::Rail => {
                if show_help && presentation == HelpPresentation::Docked {
                    egui::Panel::right("help_rail")
                        .default_size(300.0)
                        .min_size(220.0)
                        .resizable(true)
                        .show(ui, |ui| self.help_rail_ui(ui));
                }
                egui::CentralPanel::default().show(ui, |ui| self.rail_view(ui));
            }
            LayoutMode::Desk => {
                let history_max = if show_help && presentation == HelpPresentation::Docked {
                    (available_width - DESK_HELP_MIN_WIDTH - DESK_CENTER_MIN_WIDTH)
                        .max(DESK_HISTORY_MIN_WIDTH)
                } else {
                    (available_width - DESK_CENTER_MIN_WIDTH).max(DESK_HISTORY_MIN_WIDTH)
                };
                let history_response = egui::Panel::left("desk_history")
                    .default_size(260.0)
                    .min_size(DESK_HISTORY_MIN_WIDTH)
                    .max_size(history_max)
                    .resizable(true)
                    .show(ui, |ui| self.desk_history_ui(ui));
                if show_help && presentation == HelpPresentation::Docked {
                    let history_width = history_response.response.rect.width();
                    let help_max = (available_width - history_width - DESK_CENTER_MIN_WIDTH)
                        .max(DESK_HELP_MIN_WIDTH);
                    egui::Panel::right("desk_help")
                        .default_size(320.0)
                        .min_size(DESK_HELP_MIN_WIDTH)
                        .max_size(help_max)
                        .resizable(true)
                        .show(ui, |ui| self.help_rail_ui(ui));
                }
                egui::CentralPanel::default().show(ui, |ui| self.desk_view(ui));
            }
        }
        if presentation == HelpPresentation::Drawer
            && self.help_drawer_ui(ui.ctx(), content_rect, available_width)
        {
            self.toggle_help(available_width);
        }
    }

    /// Render Help as a bounded non-modal right-side overlay drawer so narrow
    /// windows keep the center column readable. Returns true when the visible
    /// Close Help button was activated.
    fn help_drawer_ui(
        &mut self,
        ctx: &egui::Context,
        content_rect: egui::Rect,
        available_width: f32,
    ) -> bool {
        let width = help_drawer_width(available_width);
        let max_height = (content_rect.height() - 2.0 * HELP_DRAWER_MARGIN).max(120.0);
        let pos = egui::pos2(
            content_rect.max.x - width - HELP_DRAWER_MARGIN,
            content_rect.min.y + HELP_DRAWER_MARGIN,
        );
        let mut close_requested = false;
        egui::Area::new(egui::Id::unique("localcas_help_drawer"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .movable(false)
            .role(egui::accesskit::Role::Region)
            .accessible_name("Help drawer")
            .constrain_to(content_rect)
            .default_size(egui::vec2(width, max_height))
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.set_max_height(max_height);
                egui::Frame::popup(ui.style())
                    .inner_margin(egui::Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_width(width - 20.0);
                        ui.set_max_height(max_height - 16.0);
                        ui.horizontal(|ui| {
                            ui.weak("Help drawer");
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .button("Close Help")
                                        .on_hover_text("Close the Help drawer (F1)")
                                        .clicked()
                                    {
                                        close_requested = true;
                                    }
                                },
                            );
                        });
                        ui.separator();
                        self.help_rail_ui(ui);
                    });
            });
        close_requested
    }

    pub(super) fn header_ui(&mut self, ui: &mut egui::Ui) {
        self.export.poll();
        let available_width = ui.ctx().content_rect().width();
        let mut settings_rect = None;
        let mut examples_rect = None;
        let header = if available_width >= 900.0 {
            ui.horizontal(|ui| {
                self.header_brand_and_status_ui(ui);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.header_settings_button_ui(ui, &mut settings_rect);
                    self.header_examples_button_ui(ui, &mut examples_rect);
                    self.header_export_button_ui(ui);
                    self.header_help_button_ui(ui, available_width);
                });
            })
        } else {
            ui.horizontal_wrapped(|ui| {
                self.header_brand_and_status_ui(ui);
                self.header_help_button_ui(ui, available_width);
                self.header_export_button_ui(ui);
                self.header_examples_button_ui(ui, &mut examples_rect);
                self.header_settings_button_ui(ui, &mut settings_rect);
            })
        };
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
        self.header_notices_ui(ui);
    }

    fn header_brand_and_status_ui(&mut self, ui: &mut egui::Ui) {
        if let Some(mark) = self.header_brand_texture() {
            ui.add(
                egui::Image::from_texture(mark)
                    .fit_to_exact_size(egui::vec2(HEADER_MARK_SIZE, HEADER_MARK_SIZE)),
            );
            ui.add_space(2.0);
        }
        ui.label(egui::RichText::new("localcas").strong().size(18.0));
        ui.add_space(8.0);
        let active_name = self.active_display_name();
        if status_pill(ui, &active_name, &self.status) {
            self.open_settings(ui.ctx());
        }
    }

    fn header_settings_button_ui(
        &mut self,
        ui: &mut egui::Ui,
        settings_rect: &mut Option<egui::Rect>,
    ) {
        let response = ui
            .button("Settings")
            .on_hover_text("Open settings (Ctrl+,)");
        *settings_rect = Some(response.rect);
        if response.clicked() {
            self.open_settings(ui.ctx());
        }
    }

    fn header_examples_button_ui(
        &mut self,
        ui: &mut egui::Ui,
        examples_rect: &mut Option<egui::Rect>,
    ) {
        let response = ui
            .button("Examples")
            .on_hover_text("Open the Examples, Formulas, Constants & Guide browser");
        *examples_rect = Some(response.rect);
        if response.clicked() {
            self.browser.open_examples();
        }
    }

    fn header_export_button_ui(&mut self, ui: &mut egui::Ui) {
        let export_busy = self.export.is_running();
        let export_enabled = has_exportable_history(&self.session.entries) && !export_busy;
        let export_label = if self.export.is_cancelling() {
            "Cancelling…"
        } else if export_busy {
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
    }

    fn header_help_button_ui(&mut self, ui: &mut egui::Ui, available_width: f32) {
        if ui
            .button("Help")
            .on_hover_text("Toggle help (F1)")
            .clicked()
        {
            self.toggle_help(available_width);
        }
    }

    fn header_notices_ui(&mut self, ui: &mut egui::Ui) {
        let settings_error = self.settings_error.clone();
        let manifest_errors = self
            .registry
            .user_errors()
            .iter()
            .map(|error| error.to_string())
            .collect::<Vec<_>>();
        let replay_warning = self.replay_warning.clone();
        if settings_error.is_none() && manifest_errors.is_empty() && replay_warning.is_none() {
            return;
        }
        let mut dismiss_replay = false;
        ui.vertical(|ui| {
            if let Some(error) = settings_error.as_deref() {
                ui.add(
                    egui::Label::new(egui::RichText::new(error).color(ui.visuals().error_fg_color))
                        .wrap(),
                );
            }
            if !manifest_errors.is_empty() {
                let details = manifest_errors.join("\n");
                let warn = ui.visuals().warn_fg_color;
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!("Manifest errors ({})", manifest_errors.len()))
                            .color(warn),
                    )
                    .wrap(),
                )
                .on_hover_text(details);
                for error in &manifest_errors {
                    ui.add(egui::Label::new(egui::RichText::new(error).color(warn)).wrap());
                }
            }
            if let Some(warning) = replay_warning.as_deref() {
                let warn = ui.visuals().warn_fg_color;
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new("⚠ Warning:").strong().color(warn))
                            .wrap(),
                    );
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new("Session state partially restored").color(warn),
                        )
                        .wrap(),
                    )
                    .on_hover_text(warning);
                    if ui
                        .small_button("Dismiss")
                        .on_hover_text("Dismiss replay warning")
                        .clicked()
                    {
                        dismiss_replay = true;
                    }
                });
                ui.add(egui::Label::new(egui::RichText::new(warning).color(warn)).wrap());
            }
        });
        if dismiss_replay {
            self.dismiss_replay_warning();
        }
    }

    pub(super) fn export_notice_ui(&mut self, ui: &mut egui::Ui) {
        self.export.poll();
        let running = self.export.is_running();
        let cancelling = self.export.is_cancelling();
        let result = self.export.last_result().cloned();
        let was_cancelled = self.export.last_was_cancelled();
        if !running && result.is_none() {
            return;
        }
        let mut cancel_export = false;
        let mut dismiss = false;
        ui.horizontal_wrapped(|ui| {
            if running {
                ui.spinner();
                if cancelling {
                    ui.add(egui::Label::new("Cancelling export…").wrap());
                } else {
                    ui.add(egui::Label::new("Exporting history in background…").wrap());
                    if ui
                        .button("Cancel")
                        .on_hover_text("Cancel the running export")
                        .clicked()
                    {
                        cancel_export = true;
                    }
                }
            } else if let Some(result) = result {
                match result {
                    Ok(path) => {
                        ui.colored_label(
                            ui.visuals().hyperlink_color,
                            format!("Exported to {}", path.display()),
                        );
                    }
                    Err(_) if was_cancelled => {
                        ui.add(egui::Label::new("Export cancelled.").wrap());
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
            }
        });
        if cancel_export {
            self.export.cancel();
        }
        if dismiss {
            self.export.dismiss();
        }
    }

    pub(super) fn settings_dialog_ui(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            self.settings_modal_was_open = false;
            return;
        }
        if !self.settings_modal_was_open {
            self.settings_modal_was_open = true;
            self.settings_focus_pending = true;
        }

        let registry = self.registry.clone();
        let entries = settings_backend_entries(&registry);
        let manifest_errors = registry.user_errors().to_vec();
        let active_name = registry.display_name(self.active_backend);

        let mut save = false;
        let mut cancel = false;
        let mut start_tour = false;
        let mut reset_usage = false;
        let max_scroll_height = (ctx.content_rect().height() - 120.0).max(120.0);
        let modal = egui::Modal::new(settings_modal_id())
            .area(settings_modal_area())
            .show(ctx, |ui| {
            ui.set_width(460.0);
            ui.heading("Settings");
            ui.add_space(4.0);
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

                        let selected_entry = entries
                            .iter()
                            .find(|entry| entry.id == self.settings_backend);
                        let selected_name = selected_entry
                            .map(|entry| entry.display_name.clone())
                            .unwrap_or_else(|| registry.display_name(self.settings_backend));
                        let selected_label = selected_entry
                            .map(|entry| entry.label.clone())
                            .unwrap_or_else(|| selected_name.clone());
                        let selected_override = selected_entry
                            .map(|entry| {
                                draft_override_for_entry(&self.settings_overrides, entry)
                            })
                            .unwrap_or(None);
                        let selected_availability = self.availability_for(
                            self.settings_backend,
                            selected_override.as_deref(),
                        );
                        let selected_text = format!(
                            "{} — {}",
                            selected_label,
                            selected_availability.status_text()
                        );
                        ui.horizontal(|ui| {
                            let backend_label = ui.label("CAS backend");
                            let combo_width = (ui.available_width() - 82.0).max(150.0);
                            let combo = egui::ComboBox::from_id_salt(
                                "localcas_settings_cas_backend",
                            )
                            .selected_text(selected_text.as_str())
                            .width(combo_width)
                            .show_ui(ui, |ui| {
                                for entry in &entries {
                                    let draft_override = draft_override_for_entry(
                                        &self.settings_overrides,
                                        entry,
                                    );
                                    let availability = self.availability_for(
                                        entry.id,
                                        draft_override.as_deref(),
                                    );
                                    let option_text = format!(
                                        "{} — {}",
                                        entry.label,
                                        availability.status_text()
                                    );
                                    let tooltip = backend_availability_tooltip(
                                        entry.label.as_str(),
                                        &availability,
                                    );
                                    ui.selectable_value(
                                        &mut self.settings_backend,
                                        entry.id,
                                        option_text,
                                    )
                                    .on_hover_text(tooltip);
                                }
                            });
                            let combo_response = combo
                                .response
                                .on_hover_text(backend_availability_tooltip(
                                    selected_label.as_str(),
                                    &selected_availability,
                                ))
                                .labelled_by(backend_label.id);
                            if self.settings_focus_pending {
                                combo_response.request_focus();
                                self.settings_focus_pending = false;
                            }
                            if ui
                                .button("Refresh")
                                .on_hover_text(
                                    "Re-probe all registered backends using the current overrides",
                                )
                                .clicked()
                            {
                                self.refresh_discovery();
                            }
                        });
                        let (selected_detail, selected_is_error) =
                            backend_availability_detail(&selected_availability);
                        let detail_color = if selected_is_error {
                            ui.visuals().error_fg_color
                        } else {
                            ui.visuals().weak_text_color()
                        };
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(selected_detail.as_str())
                                    .small()
                                    .color(detail_color),
                            )
                            .wrap(),
                        )
                        .on_hover_text(selected_detail.as_str());
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(
                                    "Auto-detected at startup; Refresh re-probes; overrides take precedence.",
                                )
                                .small()
                                .weak(),
                            )
                            .wrap(),
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!(
                                    "Active: {}",
                                    status_text_for_backend_named(&active_name, &self.status)
                                ))
                                .small(),
                            )
                            .wrap(),
                        );
                        if !entries
                            .iter()
                            .any(|entry| entry.id == self.settings_backend)
                        {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(format!(
                                        "Selected backend `{}` is not available in loaded manifests.",
                                        self.settings_backend.as_str()
                                    ))
                                    .small()
                                    .color(ui.visuals().warn_fg_color),
                                )
                                .wrap(),
                            );
                        }
                        if self.settings_backend != self.active_backend {
                            ui.weak(format!(
                                "Save switches the active backend to {}.",
                                selected_name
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
                        let selected_capabilities = registry
                            .capabilities(self.settings_backend)
                            .unwrap_or_else(|| BackendCapabilities::for_backend(self.settings_backend));
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(backend_capability_summary(
                                    &selected_name,
                                    &selected_capabilities,
                                ))
                                .small()
                                .weak(),
                            )
                            .wrap(),
                        );
                        if !manifest_errors.is_empty() {
                            ui.add_space(4.0);
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(format!(
                                        "Manifest load errors ({}):",
                                        manifest_errors.len()
                                    ))
                                    .small()
                                    .color(ui.visuals().warn_fg_color),
                                )
                                .wrap(),
                            );
                            for error in &manifest_errors {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(error.to_string())
                                            .small()
                                            .color(ui.visuals().warn_fg_color),
                                    )
                                    .wrap(),
                                );
                            }
                        }

                        ui.add_space(2.0);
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

                        ui.add_space(2.0);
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

                        for entry in entries
                            .iter()
                            .filter(|entry| entry.show_override && !entry.override_key.is_empty())
                        {
                            ui.add_space(3.0);
                            let override_changed = {
                                let value = self
                                    .settings_overrides
                                    .entry(entry.override_key.clone())
                                    .or_default();
                                let editor_id = egui::Id::unique((
                                    "localcas_backend_override",
                                    entry.id.as_str(),
                                ));
                                if entry.python_style {
                                    ui.strong(entry.override_label.as_str());
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(entry.override_tooltip.as_str())
                                                .weak(),
                                        )
                                        .wrap(),
                                    );
                                    ui.add(
                                        egui::TextEdit::singleline(value)
                                            .id(editor_id)
                                            .hint_text("Auto-detect")
                                            .desired_width(f32::INFINITY),
                                    )
                                    .changed()
                                } else {
                                    ui.horizontal(|ui| {
                                        ui.strong(entry.override_label.as_str()).on_hover_text(
                                            entry.override_tooltip.as_str(),
                                        );
                                        ui.add(
                                            egui::TextEdit::singleline(value)
                                                .id(editor_id)
                                                .hint_text("Auto-detect")
                                                .desired_width(f32::INFINITY),
                                        )
                                        .changed()
                                    })
                                    .inner
                                }
                            };
                            if override_changed {
                                self.invalidate_discovery(entry.id);
                            }
                        }

                        ui.add_space(4.0);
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

                        ui.add_space(2.0);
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
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(error.as_str()).color(ui.visuals().error_fg_color),
                    )
                    .wrap(),
                );
            }
            if let Some(status) = &self.settings_usage_status {
                ui.add_space(6.0);
                ui.add(egui::Label::new(egui::RichText::new(status.as_str()).small().weak()).wrap());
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
                let reset_response = ui
                    .add(egui::Button::new("Reset completion usage"))
                    .on_hover_text(
                        "Clear learned completion usage counters and remove usage.json",
                    );
                if reset_response.clicked() {
                    reset_usage = true;
                }
            });
        });

        let should_close = modal.should_close();
        if reset_usage {
            self.reset_completion_usage();
        }
        if start_tour {
            self.close_settings(ctx);
            self.start_tour(ctx);
        } else if save {
            let old_backend = self.settings.backend;
            let old_overrides = self.settings.effective_overrides();
            let mut overrides = old_overrides.clone();
            for entry in entries
                .iter()
                .filter(|entry| !entry.override_key.is_empty())
            {
                if !entry.show_override {
                    overrides.remove(&entry.override_key);
                    continue;
                }
                let normalized = self
                    .settings_overrides
                    .get(&entry.override_key)
                    .map(|value| value.trim())
                    .filter(|value| !value.is_empty())
                    .map(str::to_string);
                match normalized {
                    Some(value) => {
                        overrides.insert(entry.override_key.clone(), value);
                    }
                    None => {
                        overrides.remove(&entry.override_key);
                    }
                }
            }
            let pandoc_path = self.settings_pandoc.trim();
            self.settings.layout = self.settings_layout;
            self.settings.color_scheme = self.settings_scheme.clone();
            self.settings.backend = self.settings_backend;
            self.settings.replace_overrides(overrides);
            self.settings.pandoc = if pandoc_path.is_empty() {
                None
            } else {
                Some(pandoc_path.to_string())
            };
            let active_override_changed = registry
                .metadata(self.settings.backend)
                .map(|metadata| {
                    let key = metadata.override_key.as_str();
                    old_overrides.get(key) != self.settings.backend_overrides.get(key)
                })
                .unwrap_or(false);
            let overrides_changed = self.settings.effective_overrides() != old_overrides;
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
            } else if overrides_changed {
                self.invalidate_result_cache();
            }
            self.close_settings(ctx);
            self.refresh_discovery();
        } else if cancel || should_close {
            self.close_settings(ctx);
        }

        // Live-apply the draft scheme after a picker change; Cancel reverts
        // on the next frame through `settings.color_scheme`.
        if self.settings_open {
            apply_visuals(ctx, &scheme_by_id(&self.settings_scheme));
        }
    }
}

struct BackendSettingsEntry {
    id: BackendId,
    display_name: String,
    label: String,
    override_key: String,
    override_label: String,
    override_tooltip: String,
    python_style: bool,
    show_override: bool,
}

fn draft_override_for_entry(
    overrides: &std::collections::BTreeMap<String, String>,
    entry: &BackendSettingsEntry,
) -> Option<String> {
    if !entry.show_override || entry.override_key.is_empty() {
        return None;
    }
    overrides
        .get(&entry.override_key)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn backend_availability_tooltip(label: &str, availability: &BackendAvailability) -> String {
    let status = availability.status_text();
    match availability.detail_text() {
        Some(detail) => format!("{label} — {status}\n{detail}"),
        None => format!("{label} — {status}"),
    }
}

/// Status/detail line shown below the backend dropdown.
fn backend_availability_detail(availability: &BackendAvailability) -> (String, bool) {
    match availability {
        BackendAvailability::Unavailable { .. } => (
            format!(
                "Unavailable — {}",
                availability.detail_text().unwrap_or("probe failed")
            ),
            true,
        ),
        BackendAvailability::Available { .. } => {
            let status = availability.status_text();
            match availability.detail_text() {
                Some(detail) => (format!("{status} — {detail}"), false),
                None => (status, false),
            }
        }
        BackendAvailability::Unknown | BackendAvailability::Checking => {
            (availability.status_text(), false)
        }
    }
}

fn settings_backend_entries(registry: &crate::cas::BackendRegistry) -> Vec<BackendSettingsEntry> {
    use crate::cas::{DiscoveryMode, WorkerEntryPoint};
    registry
        .manifests()
        .into_iter()
        .filter_map(|manifest| {
            let id = manifest.backend_id()?;
            let metadata = &manifest.backend;
            let display_name = metadata.display_name.clone();
            let label = if id == BackendId::Sage {
                format!("{display_name} (default)")
            } else {
                display_name.clone()
            };
            let target = manifest.discovery.target.as_ref();
            let python_probe = manifest.discovery.mode == DiscoveryMode::PythonProbe;
            let (show_override, python_style, override_label, override_tooltip) =
                if let Some(target) = target {
                    let args = target.version_args.join(" ");
                    let command = target
                        .command_label
                        .clone()
                        .filter(|label| !label.is_empty())
                        .unwrap_or_else(|| metadata.code_label.clone());
                    let candidates = target.program_candidates.join(" or ");
                    let env_key = target
                        .program_env
                        .as_deref()
                        .filter(|key| !key.is_empty())
                        .or_else(|| {
                            (!metadata.override_env.is_empty())
                                .then_some(metadata.override_env.as_str())
                        });
                    let env_note = env_key
                        .map(|key| format!(" {key} is also honored."))
                        .unwrap_or_default();
                    let python_note = if python_probe
                        && matches!(
                            manifest.worker.entry_point,
                            WorkerEntryPoint::EmbeddedScript(_)
                                | WorkerEntryPoint::EmbeddedScripts(_)
                        ) {
                        format!(
                            " A Python 3 interpreter is discovered separately for the {display_name} proxy worker."
                        )
                    } else {
                        String::new()
                    };
                    (
                        true,
                        false,
                        format!("{display_name} executable"),
                        format!(
                            "Optional override for the {command} executable (validated with {command} {args}); blank auto-detects {candidates}.{python_note}{env_note}"
                        ),
                    )
                } else if python_probe {
                    let module = manifest
                        .discovery
                        .probe
                        .as_deref()
                        .and_then(imported_module_from_probe)
                        .unwrap_or_else(|| metadata.code_label.clone());
                    let env_note = if metadata.override_env.is_empty() {
                        String::new()
                    } else {
                        format!(" {} is also honored.", metadata.override_env)
                    };
                    (
                        true,
                        true,
                        format!("{} Python interpreter", metadata.code_label),
                        format!(
                            "Optional override for a Python that can import {module}; blank auto-detects.{env_note}"
                        ),
                    )
                } else {
                    (false, false, String::new(), String::new())
                };
            Some(BackendSettingsEntry {
                id,
                display_name,
                label,
                override_key: metadata.override_key.clone(),
                override_label,
                override_tooltip,
                python_style,
                show_override,
            })
        })
        .collect()
}

fn imported_module_from_probe(probe: &str) -> Option<String> {
    let after_import = probe.split("import ").nth(1)?;
    let module = after_import
        .split([';', '\n'])
        .next()?
        .split_whitespace()
        .next()?
        .trim_matches(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '.'));
    (!module.is_empty()).then(|| module.to_string())
}

pub fn status_text_for_backend(backend: BackendId, status: &BackendStatus) -> String {
    let name = crate::cas::registry::builtin_registry().display_name(backend);
    status_text_for_backend_named(&name, status)
}

fn status_text_for_backend_named(name: &str, status: &BackendStatus) -> String {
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

fn backend_capability_summary(name: &str, capabilities: &BackendCapabilities) -> String {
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

fn status_pill(ui: &mut egui::Ui, display_name: &str, status: &BackendStatus) -> bool {
    let text = status_text_for_backend_named(display_name, status);
    let text_color = match status {
        BackendStatus::Ready { .. } => ui.visuals().text_color(),
        BackendStatus::Error(_) => ui.visuals().error_fg_color,
        BackendStatus::Starting | BackendStatus::Restarting => ui.visuals().weak_text_color(),
    };
    let detail = status_detail(status);
    let actionable = detail.is_some();
    let font_id = egui::TextStyle::Small.resolve(ui.style());
    let galley = ui
        .painter()
        .layout_no_wrap(text.clone(), font_id, text_color);
    let padding = egui::vec2(8.0, 3.0);
    let desired = galley.size() + padding * 2.0;
    let sense = if actionable {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(desired, sense);
    ui.painter()
        .rect_filled(rect, 10.0, ui.visuals().faint_bg_color);
    ui.painter().galley(rect.min + padding, galley, text_color);
    paint_row_focus(ui, &response, rect, 10.0, false);
    let role = if actionable {
        egui::accesskit::Role::Button
    } else {
        egui::accesskit::Role::Status
    };
    if let Some(details) = detail {
        accessible_row_info(ui, &response, role, text, details, None);
        response.on_hover_text(details).clicked()
    } else {
        response.widget_info(|| egui::WidgetInfo::labeled(role, response.enabled(), text.clone()));
        false
    }
}
