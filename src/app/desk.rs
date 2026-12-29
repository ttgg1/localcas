use crate::cas::{BackendMetadata, BackendRegistry};
use crate::help;
use crate::help::Template;

use super::preview;
use super::result_card;
use super::scheme::{accessible_row_child, accessible_row_info, math_style, paint_row_focus};
use super::selected_entry;
use super::tour::TourTarget;
use super::{HistoryEntry, LocalCasApp};

impl LocalCasApp {
    /// Left history sidebar for the Calculator desk (newest-first).
    pub(super) fn desk_history_ui(&mut self, ui: &mut egui::Ui) {
        self.tour_targets
            .insert(TourTarget::DeskHistory, ui.max_rect());
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.strong("History");
            ui.weak(format!("({})", self.session.entries.len()));
        });
        ui.separator();

        let mut clicked_id = None;
        let scheme = self.active_scheme();
        let entries = &self.session.entries;
        if entries.is_empty() {
            ui.add_space(16.0);
            ui.weak("No calculations yet.");
        } else {
            let active_id = selected_entry(&self.session).map(|entry| entry.id);
            let total = entries.len();
            let registry = self.registry.clone();
            egui::ScrollArea::vertical()
                .id_salt("desk_history_scroll")
                .auto_shrink([false, false])
                .show_rows(ui, 28.0, total, |ui, row_range| {
                    for row in row_range {
                        let index = total - 1 - row;
                        let entry = &entries[index];
                        if history_row(ui, entry, active_id == Some(entry.id), &scheme, &registry) {
                            clicked_id = Some(entry.id);
                        }
                    }
                });
        }

        if let Some(id) = clicked_id {
            self.select_history_entry(id);
        }
    }

    /// Main Calculator desk area: large centered preview, input, templates,
    /// and the result card for the selected (or latest) entry.
    pub(super) fn desk_view(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .id_salt("desk_main_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(8.0);
                ui.heading("Calculator desk");
                ui.add_space(10.0);

                self.sync_compiled_input();
                let mut preview_rect = None;
                {
                    let style = math_style(&self.active_scheme(), ui.ctx().pixels_per_point());
                    let compiled = self.compiled_input.as_ref().map(|(_, result)| result);
                    let raw_badge = self.active_code_label();
                    ui.vertical_centered(|ui| {
                        ui.add_space(6.0);
                        preview_rect = Some(preview::show_large_input_preview_with_label(
                            ui,
                            &mut self.renderer,
                            compiled,
                            &style,
                            &raw_badge,
                        ));
                        ui.add_space(6.0);
                    });
                }
                if let Some(rect) = preview_rect {
                    self.tour_targets.insert(TourTarget::Preview, rect);
                }
                ui.add_space(8.0);

                self.desk_input_card(ui);
                ui.add_space(8.0);

                let mut clicked_template: Option<&'static Template> = None;
                let templates_response = ui.horizontal_wrapped(|ui| {
                    ui.weak("Templates:");
                    for template in help::templates() {
                        let response =
                            ui.add(egui::Button::new(template.label))
                                .on_hover_text(format!(
                                    "Insert `{}` … `{}`",
                                    template.before, template.after
                                ));
                        if response.clicked() {
                            clicked_template = Some(template);
                        }
                    }
                });
                self.tour_targets
                    .insert(TourTarget::DeskTemplates, templates_response.response.rect);
                if let Some(template) = clicked_template {
                    self.apply_template(ui.ctx(), template);
                }

                ui.add_space(12.0);
                self.desk_result_ui(ui);
                ui.add_space(12.0);
            });
        self.result_unit_picker_ui(ui.ctx());
    }

    fn desk_result_ui(&mut self, ui: &mut egui::Ui) {
        result_card::clear_next_step_buttons(ui.ctx());
        ui.strong("Result");
        ui.add_space(4.0);
        let scheme = self.active_scheme();
        let style = math_style(&scheme, ui.ctx().pixels_per_point());
        let session_names = super::help_panel::session_var_names(&self.session.entries);
        let capabilities = self.active_capabilities();
        let plot_open = self.selected_plot_open_availability();
        let result_request = {
            let LocalCasApp {
                session,
                browser,
                renderer,
                plot_textures,
                plot_image_resizes,
                bridge,
                typst,
                tour_targets,
                registry,
                ..
            } = self;
            match selected_entry(session) {
                Some(entry) => {
                    let (rect, request) = result_card::result_card(
                        ui,
                        entry,
                        renderer,
                        plot_textures,
                        plot_image_resizes,
                        bridge,
                        typst,
                        &style,
                        &scheme,
                        &browser.constants_catalog,
                        &session_names,
                        &capabilities,
                        registry,
                        plot_open.as_ref(),
                    );
                    tour_targets.insert(TourTarget::DeskResult, rect);
                    request
                }
                None => {
                    let response = egui::Frame::group(ui.style())
                        .inner_margin(egui::Margin::symmetric(14, 12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.weak("No calculations yet. Enter a calculation above.");
                        });
                    tour_targets.insert(TourTarget::DeskResult, response.response.rect);
                    None
                }
            }
        };
        if let Some(request) = result_request {
            self.apply_result_card_request(request);
        }
    }

    fn select_history_entry(&mut self, id: u64) {
        let Some(input) = self
            .session
            .entries
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| entry.input.clone())
        else {
            return;
        };
        self.session.select(Some(id));
        self.input = input;
        self.diagnostics.clear();
        self.diagnostic_submitted = false;
        self.compiled_input = None;
        self.assist_popup = None;
        self.result_unit_picker = None;
        self.history_cursor = None;
        self.pending_cursor = Some(self.input.len());
        self.focus_input = true;
    }
}

fn history_code_prefix(metadata: &BackendMetadata) -> String {
    if metadata.id == "sage" {
        format!("{}:", metadata.code_label)
    } else if metadata.id == "qalculate" {
        format!("{} code:", metadata.display_name)
    } else {
        format!("{} code:", metadata.code_label)
    }
}

fn history_row(
    ui: &mut egui::Ui,
    entry: &HistoryEntry,
    active: bool,
    scheme: &super::scheme::ColorScheme,
    registry: &BackendRegistry,
) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 28.0), egui::Sense::click());

    let fill = if active {
        Some(ui.visuals().selection.bg_fill)
    } else if response.hovered() {
        Some(ui.visuals().widgets.hovered.bg_fill)
    } else {
        None
    };
    if let Some(fill) = fill {
        ui.painter().rect_filled(rect, 4, fill);
    }
    let text_color = if active {
        ui.visuals().selection.stroke.color
    } else {
        ui.visuals().text_color()
    };

    let row_text = if entry.input.trim().is_empty() {
        entry.sage_display.as_str()
    } else {
        entry.input.as_str()
    };
    let metadata = registry.metadata_or_fallback(entry.backend);
    let tooltip = if entry.sage_display.is_empty() {
        format!("{}\nBackend: {}", entry.input, metadata.display_name)
    } else {
        let code_prefix = history_code_prefix(&metadata);
        format!(
            "{}\nBackend: {}\n{} {}",
            entry.input, metadata.display_name, code_prefix, entry.sage_display
        )
    };

    let description = format!(
        "{tooltip}\nStatus: {}",
        result_card::outcome_status_detail(&entry.outcome)
    );
    accessible_row_info(
        ui,
        &response,
        egui::accesskit::Role::ListItem,
        row_text,
        description,
        Some(active),
    );
    let mut child = accessible_row_child(
        ui,
        &response,
        egui::UiBuilder::new()
            .id_salt(("desk-history-row", entry.id))
            .max_rect(rect.shrink2(egui::vec2(8.0, 4.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.style_mut().interaction.selectable_labels = false;
    result_card::status_dot(&mut child, &entry.outcome, scheme);
    preview::backend_badge_named(&mut child, &metadata.display_name);
    let label = egui::Label::new(egui::RichText::new(row_text).monospace().color(text_color))
        .truncate()
        .selectable(false);
    child.add(label);

    let response = response.on_hover_text(tooltip);
    paint_row_focus(ui, &response, rect, 4.0, active);
    response.clicked()
}
