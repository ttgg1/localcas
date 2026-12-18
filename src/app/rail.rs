use crate::mathlang::CalculationKind;
use crate::render::{MathRenderer, MathStyle};
use crate::sage::BridgeHandle;

use super::help_panel::{help_panel, HelpActions};
use super::preview;
use super::result_card;
use super::scheme::math_style;
use super::{HistoryEntry, LocalCasApp, PlotTextures};

impl LocalCasApp {
    pub(super) fn help_rail_ui(&mut self, ui: &mut egui::Ui) {
        let context = self.current_help_context(ui.ctx());
        let mut actions = HelpActions::default();
        help_panel(ui, &context, &mut actions);
        if let Some(example) = actions.load_example {
            self.apply_example(&example);
        }
        if let Some(template) = actions.insert_template {
            self.apply_template(ui.ctx(), template);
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
        let style = math_style(&self.active_scheme());
        let entries = &self.session.entries;
        let selected = self.session.selected;
        let renderer = &mut self.renderer;
        let plot_textures = &mut self.plot_textures;
        let bridge = &self.bridge;

        egui::ScrollArea::vertical()
            .id_salt("rail_history")
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if entries.is_empty() {
                    ui.add_space(24.0);
                    ui.vertical_centered(|ui| {
                        ui.weak("No calculations yet");
                        ui.weak("Type an expression below and press Enter.");
                    });
                    return;
                }
                for entry in entries {
                    entry_card(
                        ui,
                        entry,
                        selected == Some(entry.id),
                        renderer,
                        plot_textures,
                        bridge,
                        &style,
                    );
                    ui.add_space(8.0);
                }
            });
    }
}

fn entry_card(
    ui: &mut egui::Ui,
    entry: &HistoryEntry,
    selected: bool,
    renderer: &mut MathRenderer,
    plot_textures: &mut PlotTextures,
    bridge: &BridgeHandle,
    math_style: &MathStyle,
) {
    let mut frame = egui::Frame::group(ui.style()).inner_margin(egui::Margin::symmetric(12, 10));
    if selected {
        frame = frame.stroke(ui.visuals().selection.stroke);
    }
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            egui::RichText::new(entry.input.as_str())
                .monospace()
                .strong(),
        );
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
                    preview::math_or_fallback(ui, renderer, latex, &entry.sage_display, math_style);
                }
            }
        }
        ui.separator();
        result_card::outcome_view(ui, entry, renderer, plot_textures, bridge, math_style);
    });
}
