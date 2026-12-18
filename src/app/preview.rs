use crate::mathlang::diagnostics::Diagnostic;
use crate::mathlang::{CalculationKind, CompiledCalculation};
use crate::render::{MathRenderer, MathStyle};

/// Show a small `Sage` badge next to raw Sage input.
pub fn sage_badge(ui: &mut egui::Ui) {
    ui.label(egui::RichText::new("Sage").small().strong());
}

fn math_or_fallback_with_style(
    ui: &mut egui::Ui,
    renderer: &mut MathRenderer,
    latex: &str,
    fallback: &str,
    style: &MathStyle,
) {
    if let Some(texture) = renderer.texture(ui.ctx(), latex, style) {
        let max_width = ui.available_width().max(1.0);
        let image = egui::Image::from_texture(&texture)
            .max_size(egui::vec2(max_width, f32::INFINITY))
            .maintain_aspect_ratio(true);
        ui.add(image);
    } else if fallback.trim().is_empty() {
        ui.monospace(latex);
    } else {
        ui.monospace(fallback);
    }
}

/// Render `latex` as a cached texture, falling back to monospace `fallback`
/// when rasterization fails.
pub fn math_or_fallback(
    ui: &mut egui::Ui,
    renderer: &mut MathRenderer,
    latex: &str,
    fallback: &str,
) {
    math_or_fallback_with_style(ui, renderer, latex, fallback, &MathStyle::default());
}

fn show_compiled_input_preview(
    ui: &mut egui::Ui,
    renderer: &mut MathRenderer,
    compiled: Option<&Result<CompiledCalculation, Vec<Diagnostic>>>,
    style: &MathStyle,
) {
    let Some(compiled) = compiled else {
        ui.weak("Type a calculation…");
        return;
    };
    match compiled {
        Ok(compiled) => match &compiled.kind {
            CalculationKind::RawSage => {
                ui.horizontal(|ui| {
                    sage_badge(ui);
                    ui.label(
                        egui::RichText::new(compiled.sage_display.as_str())
                            .monospace()
                            .strong(),
                    );
                });
            }
            _ => {
                if let Some(latex) = compiled.latex.as_deref() {
                    math_or_fallback_with_style(ui, renderer, latex, latex, style);
                } else {
                    ui.label(
                        egui::RichText::new(compiled.sage_display.as_str())
                            .monospace()
                            .strong(),
                    );
                }
            }
        },
        Err(_) => {
            ui.weak("Preview unavailable");
        }
    }
}

/// Live preview of the current input buffer.
///
/// Empty or invalid input shows a muted placeholder instead of an error flash;
/// the first diagnostic is rendered under the input by the input card.
pub fn show_input_preview(
    ui: &mut egui::Ui,
    renderer: &mut MathRenderer,
    compiled: Option<&Result<CompiledCalculation, Vec<Diagnostic>>>,
) {
    show_compiled_input_preview(ui, renderer, compiled, &MathStyle::default());
}

/// Larger live preview for the Calculator desk main area.
///
/// Shares the same compilation/fallback behavior and cached renderer as
/// [`show_input_preview`], with a larger math font size.
pub fn show_large_input_preview(
    ui: &mut egui::Ui,
    renderer: &mut MathRenderer,
    compiled: Option<&Result<CompiledCalculation, Vec<Diagnostic>>>,
) {
    let style = MathStyle {
        font_size: 38,
        ..MathStyle::default()
    };
    show_compiled_input_preview(ui, renderer, compiled, &style);
}
