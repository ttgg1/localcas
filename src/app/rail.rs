use std::collections::HashMap;
use std::path::PathBuf;

use crate::mathlang::CalculationKind;
use crate::render::{decode_png, MathRenderer};
use crate::sage::BridgeHandle;

use super::help_panel::{help_panel, HelpActions};
use super::preview;
use super::{HistoryEntry, LocalCasApp, Outcome};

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
    plot_textures: &mut HashMap<PathBuf, Result<egui::TextureHandle, String>>,
    bridge: &BridgeHandle,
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
                    preview::math_or_fallback(ui, renderer, latex, &entry.sage_display);
                }
            }
        }
        ui.separator();
        outcome_view(ui, entry, renderer, plot_textures, bridge);
    });
}

fn outcome_view(
    ui: &mut egui::Ui,
    entry: &HistoryEntry,
    renderer: &mut MathRenderer,
    plot_textures: &mut HashMap<PathBuf, Result<egui::TextureHandle, String>>,
    bridge: &BridgeHandle,
) {
    match &entry.outcome {
        Outcome::Pending => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.weak("Running…");
                if ui.button("Cancel").clicked() {
                    bridge.cancel(entry.id);
                }
            });
        }
        Outcome::Value {
            latex,
            text,
            stdout,
        } => {
            if let Some(latex) = latex.as_deref().filter(|value| !value.trim().is_empty()) {
                let fallback = if text.trim().is_empty() {
                    latex
                } else {
                    text.as_str()
                };
                preview::math_or_fallback(ui, renderer, latex, fallback);
            } else if !text.trim().is_empty() {
                ui.label(egui::RichText::new(text.as_str()).monospace());
            }

            if !stdout.is_empty() {
                ui.add_space(4.0);
                ui.weak("stdout");
                ui.label(egui::RichText::new(stdout.as_str()).monospace());
            }

            ui.horizontal_wrapped(|ui| {
                if ui.button("Copy LaTeX").clicked() {
                    let latex_value = latex
                        .as_deref()
                        .filter(|value| !value.is_empty())
                        .unwrap_or(text.as_str());
                    ui.ctx().copy_text(latex_value.to_string());
                }
                if ui.button("Copy Sage").clicked() {
                    ui.ctx().copy_text(entry.sage_display.clone());
                }
            });
        }
        Outcome::Plot { image_path } => {
            let texture = plot_textures.entry(image_path.clone()).or_insert_with(|| {
                let decoded = decode_png(image_path)?;
                let color_image = egui::ColorImage::from_rgba_unmultiplied(
                    [decoded.width as usize, decoded.height as usize],
                    &decoded.rgba,
                );
                Ok(ui.ctx().load_texture(
                    format!("plot-{}", entry.id),
                    color_image,
                    egui::TextureOptions::LINEAR,
                ))
            });
            match texture {
                Ok(handle) => {
                    let max_width = ui.available_width().max(1.0);
                    let image = egui::Image::from_texture(&*handle)
                        .max_size(egui::vec2(max_width, 320.0))
                        .maintain_aspect_ratio(true);
                    ui.add(image);
                }
                Err(err) => {
                    ui.weak(format!("Could not load plot: {err}"));
                }
            }
            ui.horizontal(|ui| {
                if ui.button("Copy Sage").clicked() {
                    ui.ctx().copy_text(entry.sage_display.clone());
                }
            });
        }
        Outcome::Error { message } => {
            egui::Frame::new()
                .fill(ui.visuals().extreme_bg_color)
                .corner_radius(4)
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.colored_label(ui.visuals().error_fg_color, message.as_str());
                });
            ui.horizontal(|ui| {
                if ui.button("Copy Sage").clicked() {
                    ui.ctx().copy_text(entry.sage_display.clone());
                }
            });
        }
        Outcome::Cancelled => {
            ui.weak("Cancelled");
        }
    }
}
