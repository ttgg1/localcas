use crate::render::{decode_png_on_background, MathRenderer, MathStyle};
use crate::sage::BridgeHandle;

use super::preview;
use super::scheme::{color32, status_colors, ColorScheme};
use super::state::{copy_latex_text, copy_plain_text, outcome_status_label};
use super::{HistoryEntry, Outcome, PlotTextures};

/// Small scheme-driven status dot for a history outcome (with a tooltip label).
pub(super) fn status_dot(
    ui: &mut egui::Ui,
    outcome: &Outcome,
    scheme: &ColorScheme,
) -> egui::Response {
    let colors = status_colors(scheme);
    let (glyph, color) = match outcome {
        Outcome::Pending => ("●", colors.pending),
        Outcome::Value { .. } => ("●", colors.success),
        Outcome::Plot { .. } => ("●", colors.plot),
        Outcome::Error { .. } => ("●", colors.error),
        Outcome::Cancelled => ("○", colors.cancelled),
    };
    ui.label(egui::RichText::new(glyph).color(color))
        .on_hover_text(outcome_status_label(outcome))
}

/// Result card for the selected (or latest) history entry in the desk view.
pub(super) fn result_card(
    ui: &mut egui::Ui,
    entry: &HistoryEntry,
    renderer: &mut MathRenderer,
    plot_textures: &mut PlotTextures,
    bridge: &BridgeHandle,
    math_style: &MathStyle,
    scheme: &ColorScheme,
) {
    egui::Frame::group(ui.style())
        .inner_margin(egui::Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                status_dot(ui, &entry.outcome, scheme);
                ui.label(
                    egui::RichText::new(entry.input.as_str())
                        .monospace()
                        .strong(),
                );
            });
            ui.separator();
            outcome_view(
                ui,
                entry,
                renderer,
                plot_textures,
                bridge,
                math_style,
                320.0,
            );
        });
}

/// Shared rendering of a history entry's outcome.
///
/// Used by the REPL rail history cards and the Calculator desk result card.
pub(super) fn outcome_view(
    ui: &mut egui::Ui,
    entry: &HistoryEntry,
    renderer: &mut MathRenderer,
    plot_textures: &mut PlotTextures,
    bridge: &BridgeHandle,
    math_style: &MathStyle,
    max_plot_height: f32,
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
                preview::math_or_fallback_limited(
                    ui,
                    renderer,
                    latex,
                    fallback,
                    math_style,
                    max_plot_height.max(40.0),
                );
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
                    ui.ctx()
                        .copy_text(copy_latex_text(latex.as_deref(), text.as_str()));
                }
                if ui.button("Copy Sage").clicked() {
                    ui.ctx().copy_text(entry.sage_display.clone());
                }
                if ui.button("Copy text").clicked() {
                    ui.ctx().copy_text(copy_plain_text(
                        latex.as_deref(),
                        text.as_str(),
                        stdout.as_str(),
                    ));
                }
            });
        }
        Outcome::Plot {
            image_path,
            background,
        } => {
            let key = (image_path.clone(), *background);
            let texture = plot_textures.entry(key).or_insert_with(|| {
                let decoded = decode_png_on_background(image_path, *background)?;
                let color_image = egui::ColorImage::from_rgba_unmultiplied(
                    [decoded.width as usize, decoded.height as usize],
                    &decoded.rgba,
                );
                Ok(ui.ctx().load_texture(
                    format!(
                        "plot-{}-{:02x}{:02x}{:02x}",
                        entry.id, background[0], background[1], background[2]
                    ),
                    color_image,
                    egui::TextureOptions::LINEAR,
                ))
            });
            match texture {
                Ok(handle) => {
                    // Show the stored plot surface behind the image too, so a
                    // legacy/transparent image stays legible with its own
                    // background after switching schemes.
                    egui::Frame::new()
                        .fill(color32(*background))
                        .corner_radius(4)
                        .inner_margin(egui::Margin::same(0))
                        .show(ui, |ui| {
                            let max_width = ui.available_width().max(1.0);
                            let max_height = max_plot_height.clamp(40.0, 320.0);
                            let image = egui::Image::from_texture(&*handle)
                                .max_size(egui::vec2(max_width, max_height))
                                .maintain_aspect_ratio(true);
                            ui.add(image);
                        });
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
