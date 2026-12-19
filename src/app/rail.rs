use crate::mathlang::CalculationKind;
use crate::render::{MathRenderer, MathStyle};
use crate::sage::BridgeHandle;

use super::help_panel::{help_panel, HelpActions};
use super::preview;
use super::result_card;
use super::scheme::math_style;
use super::tour::TourTarget;
use super::typst::TypstManager;
use super::{HistoryEntry, LocalCasApp, PlotTextures};

/// Fixed height (points) for each virtualized rail history row.
///
/// Sized for the worst case: input preview (60), result/plot preview (100),
/// action buttons, and one compact inline Copy Typst failure line, with room
/// for frame margins and item spacing so row content never overlaps cards
/// below or hides the action controls.
const RAIL_HISTORY_ROW_HEIGHT: f32 = 300.0;
/// Maximum height reserved for a plot thumbnail in the rail history.
const RAIL_PLOT_MAX_HEIGHT: f32 = 100.0;

impl LocalCasApp {
    pub(super) fn help_rail_ui(&mut self, ui: &mut egui::Ui) {
        let context = self.current_help_context(ui.ctx());
        let mut actions = HelpActions::default();
        let panel_rect = help_panel(ui, &context, &mut actions);
        self.tour_targets.insert(TourTarget::HelpPanel, panel_rect);
        if let Some(example) = actions.load_example {
            self.apply_example(&example);
        }
        if let Some(template) = actions.insert_template {
            self.apply_template(ui.ctx(), template);
        }
        if actions.open_examples {
            self.browser.open_examples();
        }
        if actions.open_formulas {
            self.browser.open_formulas();
        }
        if actions.start_tour {
            self.start_tour(ui.ctx());
        }
    }

    pub(super) fn rail_view(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("rail_input")
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                ui.add_space(8.0);
                self.input_card(ui);
            });
        self.history_view(ui);
    }

    fn history_view(&mut self, ui: &mut egui::Ui) {
        let style = math_style(&self.active_scheme(), ui.ctx().pixels_per_point());
        let entries = &self.session.entries;
        let selected = self.session.selected;
        let renderer = &mut self.renderer;
        let plot_textures = &mut self.plot_textures;
        let bridge = &self.bridge;
        let typst = &mut self.typst;
        let total = entries.len();

        if total == 0 {
            let history_rect = ui.available_rect_before_wrap();
            ui.add_space(24.0);
            ui.vertical_centered(|ui| {
                ui.weak("No calculations yet");
                ui.weak("Type an expression below and press Enter.");
            });
            self.tour_targets
                .insert(TourTarget::RailHistory, history_rect);
            return;
        }
        let scroll = egui::ScrollArea::vertical()
            .id_salt("rail_history")
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show_rows(ui, RAIL_HISTORY_ROW_HEIGHT, total, |ui, row_range| {
                for index in row_range {
                    let entry = &entries[index];
                    entry_card(
                        ui,
                        entry,
                        selected == Some(entry.id),
                        renderer,
                        plot_textures,
                        bridge,
                        typst,
                        &style,
                    );
                }
            });
        self.tour_targets
            .insert(TourTarget::RailHistory, scroll.inner_rect);
    }
}

fn selected_card_stroke(visuals: &egui::Visuals) -> egui::Stroke {
    egui::Stroke::new(1.5, visuals.selection.bg_fill)
}

#[allow(clippy::too_many_arguments)]
fn entry_card(
    ui: &mut egui::Ui,
    entry: &HistoryEntry,
    selected: bool,
    renderer: &mut MathRenderer,
    plot_textures: &mut PlotTextures,
    bridge: &BridgeHandle,
    typst: &mut TypstManager,
    math_style: &MathStyle,
) {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), RAIL_HISTORY_ROW_HEIGHT),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            // Keep any unexpected overflow clipped to this fixed row rather
            // than letting it paint over the next history card.
            ui.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));
            let mut frame =
                egui::Frame::group(ui.style()).inner_margin(egui::Margin::symmetric(12, 10));
            if selected {
                frame = frame.stroke(selected_card_stroke(ui.visuals()));
            }
            frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height((RAIL_HISTORY_ROW_HEIGHT - 20.0).max(0.0));
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(entry.input.as_str())
                            .monospace()
                            .strong(),
                    )
                    .truncate(),
                )
                .on_hover_text(entry.input.as_str());
                match &entry.kind {
                    CalculationKind::RawSage => {
                        ui.horizontal(|ui| {
                            preview::sage_badge(ui);
                            ui.label(
                                egui::RichText::new(entry.sage_display.as_str())
                                    .monospace()
                                    .weak(),
                            );
                        });
                    }
                    _ => {
                        if let Some(latex) = entry.latex.as_deref() {
                            preview::math_or_fallback_limited(
                                ui,
                                renderer,
                                latex,
                                &entry.sage_display,
                                math_style,
                                60.0,
                            );
                        }
                    }
                }
                ui.separator();
                result_card::outcome_view(
                    ui,
                    entry,
                    renderer,
                    plot_textures,
                    bridge,
                    typst,
                    math_style,
                    RAIL_PLOT_MAX_HEIGHT,
                    true,
                );
            });
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::scheme::{apply_visuals, scheme_by_id};

    #[test]
    fn selected_card_stroke_uses_scheme_selection_fill() {
        egui::__run_test_ui(|ui| {
            let scheme = scheme_by_id("dark_laboratory");
            apply_visuals(ui.ctx(), &scheme);
            let stroke = selected_card_stroke(ui.visuals());
            assert_eq!(stroke.color, ui.visuals().selection.bg_fill);
        });
    }

    #[test]
    fn rail_row_height_fits_worst_case_compact_content() {
        // Frame margins + input label + input preview + separator + result
        // preview + action row + compact failure line + vertical item spacing.
        let worst_case = 20.0 + 18.0 + 60.0 + 8.0 + 100.0 + 26.0 + 16.0 + 6.0 * 3.0;
        assert!(
            RAIL_HISTORY_ROW_HEIGHT >= worst_case,
            "rail row {RAIL_HISTORY_ROW_HEIGHT} cannot fit worst-case content {worst_case}"
        );
        assert!(RAIL_HISTORY_ROW_HEIGHT - 20.0 >= worst_case - 20.0);
    }
}
