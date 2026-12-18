use crate::help;
use crate::help::Template;

use super::preview;
use super::result_card;
use super::scheme::math_style;
use super::selected_entry;
use super::{HistoryEntry, LocalCasApp};

impl LocalCasApp {
    /// Left history sidebar for the Calculator desk (newest-first).
    pub(super) fn desk_history_ui(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.strong("History");
            ui.weak(format!("({})", self.session.entries.len()));
        });
        ui.separator();

        let mut clicked_id = None;
        egui::ScrollArea::vertical()
            .id_salt("desk_history_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.session.entries.is_empty() {
                    ui.add_space(16.0);
                    ui.weak("No calculations yet.");
                    return;
                }
                let active_id = selected_entry(&self.session).map(|entry| entry.id);
                for entry in self.session.entries.iter().rev() {
                    if history_row(ui, entry, active_id == Some(entry.id)) {
                        clicked_id = Some(entry.id);
                    }
                    ui.add_space(2.0);
                }
            });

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
                ui.horizontal(|ui| {
                    ui.heading("Calculator desk");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("?").on_hover_text("Toggle help (F1)").clicked() {
                            self.help_open = !self.help_open;
                        }
                    });
                });
                ui.add_space(10.0);

                self.sync_compiled_input();
                {
                    let style = math_style(&self.active_scheme());
                    let compiled = self.compiled_input.as_ref().map(|(_, result)| result);
                    ui.vertical_centered(|ui| {
                        ui.add_space(6.0);
                        preview::show_large_input_preview(ui, &mut self.renderer, compiled, &style);
                        ui.add_space(6.0);
                    });
                }
                ui.add_space(8.0);

                self.desk_input_card(ui);
                ui.add_space(8.0);

                let mut clicked_template: Option<&'static Template> = None;
                ui.horizontal_wrapped(|ui| {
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
                if let Some(template) = clicked_template {
                    self.apply_template(ui.ctx(), template);
                }

                ui.add_space(12.0);
                self.desk_result_ui(ui);
                ui.add_space(12.0);
            });
    }

    fn desk_result_ui(&mut self, ui: &mut egui::Ui) {
        ui.strong("Result");
        ui.add_space(4.0);
        let style = math_style(&self.active_scheme());
        let LocalCasApp {
            session,
            renderer,
            plot_textures,
            bridge,
            ..
        } = self;
        match selected_entry(session) {
            Some(entry) => {
                result_card::result_card(ui, entry, renderer, plot_textures, bridge, &style)
            }
            None => {
                egui::Frame::group(ui.style())
                    .inner_margin(egui::Margin::symmetric(14, 12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.weak("No calculations yet. Enter a calculation above.");
                    });
            }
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
        self.compiled_input = None;
        self.completion = None;
        self.history_cursor = None;
        self.pending_cursor = Some(self.input.len());
        self.focus_input = true;
    }
}

fn history_row(ui: &mut egui::Ui, entry: &HistoryEntry, active: bool) -> bool {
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
    let tooltip = if entry.sage_display.is_empty() {
        entry.input.clone()
    } else {
        format!("{}\nSage: {}", entry.input, entry.sage_display)
    };

    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("desk-history-row", entry.id))
            .max_rect(rect.shrink2(egui::vec2(8.0, 4.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    result_card::status_dot(&mut child, &entry.outcome);
    let label = egui::Label::new(egui::RichText::new(row_text).monospace().color(text_color))
        .truncate()
        .selectable(false);
    child.add(label);

    response.on_hover_text(tooltip).clicked()
}
