use crate::mathlang::CalculationKind;
use crate::render::{decode_png_on_background, MathRenderer, MathStyle};
use crate::sage::BridgeHandle;

use super::preview;
use super::scheme::{color32, status_colors, ColorScheme};
use super::state::{copy_latex_text, copy_plain_text, outcome_status_label};
use super::typst::{TypstManager, TypstStatus};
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

/// Wrapped `steps(...)` source requested by the result-card `Show steps`
/// action for a completed successful top-level integral result.
pub(super) fn show_steps_input(entry: &HistoryEntry) -> Option<String> {
    if !matches!(entry.outcome, Outcome::Value { .. }) {
        return None;
    }
    if matches!(entry.kind, CalculationKind::RawSage | CalculationKind::Plot) {
        return None;
    }
    crate::mathlang::integration_steps_input(&entry.input)
}

/// Result card for the selected (or latest) history entry in the desk view.
#[allow(clippy::too_many_arguments)]
pub(super) fn result_card(
    ui: &mut egui::Ui,
    entry: &HistoryEntry,
    renderer: &mut MathRenderer,
    plot_textures: &mut PlotTextures,
    bridge: &BridgeHandle,
    typst: &mut TypstManager,
    math_style: &MathStyle,
    scheme: &ColorScheme,
) -> (egui::Rect, Option<String>) {
    let mut show_steps_request = None;
    let response = egui::Frame::group(ui.style())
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
            show_steps_request = outcome_view(
                ui,
                entry,
                renderer,
                plot_textures,
                bridge,
                typst,
                math_style,
                320.0,
                false,
            );
        });
    (response.response.rect, show_steps_request)
}

/// Copy/action row for a value outcome, including the guided Copy Typst flow.
#[allow(clippy::too_many_arguments)]
fn copy_actions(
    ui: &mut egui::Ui,
    entry: &HistoryEntry,
    latex: Option<&str>,
    text: &str,
    stdout: &str,
    typst: &mut TypstManager,
    compact_failure: bool,
    show_steps: bool,
) -> bool {
    let mut show_steps_clicked = false;
    let mut typst_failure: Option<&str> = None;
    let mut typst_request: Option<&str> = None;
    ui.horizontal_wrapped(|ui| {
        if ui.button("Copy LaTeX").clicked() {
            ui.ctx().copy_text(copy_latex_text(latex, text));
        }
        let typst_latex = if matches!(entry.kind, CalculationKind::RawSage) {
            None
        } else {
            latex.filter(|value| !value.trim().is_empty())
        };
        if let Some(typst_latex) = typst_latex {
            match typst.status(entry.id, typst_latex) {
                Some(TypstStatus::Pending) => {
                    ui.add_enabled(false, egui::Button::new("Converting…"))
                        .on_disabled_hover_text("Converting LaTeX to Typst with pandoc…");
                }
                Some(TypstStatus::Ready(converted)) => {
                    if ui
                        .button("Copy Typst")
                        .on_hover_text("Copy Typst math body (wrap in $…$ in Typst)")
                        .clicked()
                    {
                        ui.ctx().copy_text(converted.clone());
                    }
                }
                Some(TypstStatus::Failed(message)) => {
                    typst_failure = Some(message.as_str());
                    if ui
                        .button("Copy Typst")
                        .on_hover_text(
                            "Copy Typst math body (wrap in $…$ in Typst); click to retry",
                        )
                        .clicked()
                    {
                        typst_request = Some(typst_latex);
                    }
                }
                None => {
                    if ui
                        .button("Copy Typst")
                        .on_hover_text("Copy Typst math body (wrap in $…$ in Typst)")
                        .clicked()
                    {
                        typst_request = Some(typst_latex);
                    }
                }
            }
        }
        if ui.button("Copy Sage").clicked() {
            ui.ctx().copy_text(entry.sage_display.clone());
        }
        if ui.button("Copy text").clicked() {
            ui.ctx().copy_text(copy_plain_text(latex, text, stdout));
        }
        if show_steps
            && ui
                .button("Show steps")
                .on_hover_text("Compute SymPy manualintegrate steps for this integral")
                .clicked()
        {
            show_steps_clicked = true;
        }
    });
    if let Some(message) = typst_failure {
        let label = egui::RichText::new(format!("Copy Typst failed: {message}"))
            .small()
            .color(ui.visuals().error_fg_color);
        if compact_failure {
            ui.add(egui::Label::new(label).truncate())
                .on_hover_text(message);
        } else {
            ui.add(egui::Label::new(label).wrap());
        }
    }
    if let Some(typst_latex) = typst_request {
        typst.request(ui.ctx(), entry.id, typst_latex);
    }
    show_steps_clicked
}

/// Shared rendering of a history entry's outcome.
///
/// Used by the REPL rail history cards and the Calculator desk result card.
#[allow(clippy::too_many_arguments)]
pub(super) fn outcome_view(
    ui: &mut egui::Ui,
    entry: &HistoryEntry,
    renderer: &mut MathRenderer,
    plot_textures: &mut PlotTextures,
    bridge: &BridgeHandle,
    typst: &mut TypstManager,
    math_style: &MathStyle,
    max_plot_height: f32,
    compact_failure: bool,
) -> Option<String> {
    match &entry.outcome {
        Outcome::Pending => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.weak("Running…");
                if ui.button("Cancel").clicked() {
                    bridge.cancel(entry.id);
                }
            });
            None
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

            let show_steps_input = show_steps_input(entry);
            let show_steps_clicked = copy_actions(
                ui,
                entry,
                latex.as_deref(),
                text.as_str(),
                stdout.as_str(),
                typst,
                compact_failure,
                show_steps_input.is_some(),
            );
            if show_steps_clicked {
                show_steps_input
            } else {
                None
            }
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
            None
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
            None
        }
        Outcome::Cancelled => {
            ui.weak("Cancelled");
            None
        }
    }
}

#[cfg(test)]
#[path = "result_card_tests.rs"]
mod tests;
