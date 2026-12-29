use crate::cas::manifest::CatalogKind;
use crate::cas::{BackendCapabilities, BackendRegistry};
use crate::mathlang::CalculationKind;
use crate::render::{MathRenderer, MathStyle};
use crate::sage::BridgeHandle;

use super::help_panel::{
    help_panel_with_backend_metadata_and_note, session_var_names, HelpActions,
};
use super::plot_integration::PlotOpenAvailability;
use super::preview;
use super::result_card::{self, ResultCardRequest};
use super::scheme::math_style;
use super::tour::TourTarget;
use super::typst::TypstManager;
use super::{HistoryEntry, LocalCasApp, PlotImageResizes, PlotTextures};

/// Reserve for a wrapped Next steps row (up to three button rows) plus its
/// spacing above the following rows.
const RAIL_NEXT_STEPS_WORST_CASE_HEIGHT: f32 = 60.0;
/// Reserve for a wrapped error-card quick-fix action row (up to three button
/// rows alongside Copy Sage) plus its spacing above the following rows.
const RAIL_ERROR_QUICK_FIX_WORST_CASE_HEIGHT: f32 = 60.0;
/// Fixed height (points) for each virtualized rail history row.
///
/// Sized for the worst case: input preview (60), result/plot preview (100),
/// copy/Show steps action buttons, one compact inline Copy Typst failure line,
/// a wrapped Next steps row, and a wrapped error quick-fix row, with room for
/// frame margins and item spacing so row content never overlaps cards below
/// or hides the action controls.
const RAIL_HISTORY_ROW_HEIGHT: f32 =
    290.0 + RAIL_NEXT_STEPS_WORST_CASE_HEIGHT + RAIL_ERROR_QUICK_FIX_WORST_CASE_HEIGHT;
/// Maximum height reserved for a plot thumbnail in the rail history.
const RAIL_PLOT_MAX_HEIGHT: f32 = 100.0;

impl LocalCasApp {
    pub(super) fn help_rail_ui(&mut self, ui: &mut egui::Ui) {
        let context = self.current_help_context(ui.ctx());
        let mut actions = HelpActions::default();
        let registry = self.registry.clone();
        for error in registry.user_errors() {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!("Manifest load error: {error}"))
                        .small()
                        .color(ui.visuals().warn_fg_color),
                )
                .wrap(),
            );
        }
        let display_name = self.active_display_name();
        let capabilities = self.active_capabilities();
        let manifest_note = matches!(
            self.browser.active_catalog_kind(),
            CatalogKind::Inline | CatalogKind::External
        )
        .then(|| format!("Constants: manifest-defined catalog for {display_name}."));
        let panel_rect = help_panel_with_backend_metadata_and_note(
            ui,
            &context,
            &mut actions,
            &mut self.help_details,
            self.active_backend,
            &display_name,
            &capabilities,
            manifest_note.as_deref(),
        );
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
        if actions.open_constants {
            self.browser.open_constants();
        }
        if actions.open_guide {
            self.browser.open_guide();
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
        self.result_unit_picker_ui(ui.ctx());
    }

    fn history_view(&mut self, ui: &mut egui::Ui) {
        result_card::clear_next_step_buttons(ui.ctx());
        let style = math_style(&self.active_scheme(), ui.ctx().pixels_per_point());
        let session_names = session_var_names(&self.session.entries);
        let capabilities = self.active_capabilities();
        let plot_availability = self.plot_open_availability_map();
        let entries = &self.session.entries;
        let selected = self.session.selected;
        let renderer = &mut self.renderer;
        let plot_textures = &mut self.plot_textures;
        let plot_image_resizes = &mut self.plot_image_resizes;
        let bridge = &self.bridge;
        let typst = &mut self.typst;
        let catalog = &self.browser.constants_catalog;
        let registry = self.registry.clone();
        let total = entries.len();
        let mut result_request = None;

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
                    if let Some(request) = entry_card(
                        ui,
                        entry,
                        selected == Some(entry.id),
                        renderer,
                        plot_textures,
                        plot_image_resizes,
                        bridge,
                        typst,
                        &style,
                        catalog,
                        &session_names,
                        &capabilities,
                        &registry,
                        &plot_availability,
                    ) {
                        result_request = Some(request);
                    }
                }
            });
        self.tour_targets
            .insert(TourTarget::RailHistory, scroll.inner_rect);
        if let Some(request) = result_request {
            self.apply_result_card_request(request);
        }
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
    plot_image_resizes: &mut PlotImageResizes,
    bridge: &BridgeHandle,
    typst: &mut TypstManager,
    math_style: &MathStyle,
    catalog: &crate::constants::ConstantsCatalog,
    session_names: &[String],
    capabilities: &BackendCapabilities,
    registry: &BackendRegistry,
    plot_availability: &std::collections::HashMap<u64, PlotOpenAvailability>,
) -> Option<ResultCardRequest> {
    let mut result_request = None;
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
            let card = frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height((RAIL_HISTORY_ROW_HEIGHT - 20.0).max(0.0));
                ui.horizontal(|ui| {
                    let display_name = registry.display_name(entry.backend);
                    preview::backend_badge_named(ui, &display_name);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(entry.input.as_str())
                                .monospace()
                                .strong(),
                        )
                        .truncate()
                        .show_tooltip_when_elided(false),
                    )
                    .on_hover_text(entry.input.as_str());
                });
                match &entry.kind {
                    CalculationKind::RawSage => {
                        ui.horizontal(|ui| {
                            preview::raw_badge(ui, &registry.code_label(entry.backend));
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(entry.sage_display.as_str())
                                        .monospace()
                                        .weak(),
                                )
                                .truncate()
                                .show_tooltip_when_elided(false),
                            )
                            .on_hover_text(entry.sage_display.as_str());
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
                result_request = result_card::outcome_view(
                    ui,
                    entry,
                    renderer,
                    plot_textures,
                    plot_image_resizes,
                    bridge,
                    typst,
                    math_style,
                    catalog,
                    session_names,
                    capabilities,
                    registry,
                    plot_availability.get(&entry.id),
                    RAIL_PLOT_MAX_HEIGHT,
                    true,
                );
            });
            result_card::expose_outcome_status(ui, &card.response, &entry.outcome);
        },
    );
    result_request
}

#[cfg(test)]
#[path = "rail_tests.rs"]
mod tests;
