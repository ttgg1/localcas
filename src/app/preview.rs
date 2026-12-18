use crate::mathlang::diagnostics::Diagnostic;
use crate::mathlang::{CalculationKind, CompiledCalculation};
use crate::render::{MathRenderer, MathStyle};

/// Show a small `Sage` badge next to raw Sage input.
pub fn sage_badge(ui: &mut egui::Ui) {
    ui.label(egui::RichText::new("Sage").small().strong());
}

/// Render `latex` as a cached texture, falling back to monospace `fallback`
/// when rasterization fails.
pub fn math_or_fallback(
    ui: &mut egui::Ui,
    renderer: &mut MathRenderer,
    latex: &str,
    fallback: &str,
) {
    let style = MathStyle::default();
    if let Some(texture) = renderer.texture(ui.ctx(), latex, &style) {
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

/// Live preview of the current input buffer.
///
/// Empty or invalid input shows a muted placeholder instead of an error flash;
/// the first diagnostic is rendered under the input by the input card.
pub fn show_input_preview(
    ui: &mut egui::Ui,
    renderer: &mut MathRenderer,
    compiled: Option<&Result<CompiledCalculation, Vec<Diagnostic>>>,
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
                    math_or_fallback(ui, renderer, latex, latex);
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
