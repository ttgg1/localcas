use crate::cas::BackendId;
use crate::mathlang::diagnostics::Diagnostic;
use crate::mathlang::{CalculationKind, CompiledCalculation};
use crate::render::{display_size, MathRenderer, MathStyle, MathTextureState};

#[allow(dead_code)]
/// Show a small `Sage` badge next to raw Sage input (compatibility wrapper).
pub fn sage_badge(ui: &mut egui::Ui) {
    raw_badge(ui, "Sage");
}

/// Show a small manifest/backend code-label badge next to raw backend input.
pub fn raw_badge(ui: &mut egui::Ui, label: &str) {
    ui.label(egui::RichText::new(label).small().strong());
}

#[allow(dead_code)]
/// Show a subtle provenance badge naming the backend that produced an entry.
pub fn backend_badge(ui: &mut egui::Ui, backend: BackendId) -> egui::Response {
    let name = backend.display_name();
    backend_badge_named(ui, name)
}

/// Show a provenance badge with a manifest-resolved display name.
pub fn backend_badge_named(ui: &mut egui::Ui, name: &str) -> egui::Response {
    ui.label(egui::RichText::new(name).small().weak())
        .on_hover_text(format!("Produced by {name} backend"))
}

fn show_math_limited(
    ui: &mut egui::Ui,
    renderer: &mut MathRenderer,
    latex: &str,
    fallback: &str,
    style: &MathStyle,
    max_height: f32,
) -> egui::Rect {
    let accessible_text = if fallback.trim().is_empty() {
        latex
    } else {
        fallback
    };
    match renderer.request(latex, style) {
        MathTextureState::Ready(texture) => {
            let max_width = ui.available_width().max(1.0);
            let desired = display_size(
                texture.resolution_vec2(),
                style.scale_percent,
                max_width,
                max_height,
            );
            ui.add(
                egui::Image::from_texture(&texture)
                    .fit_to_exact_size(desired)
                    .alt_text(accessible_text),
            )
            .on_hover_text(accessible_text)
            .rect
        }
        MathTextureState::Pending => ui.weak("Typesetting…").rect,
        MathTextureState::Failed => {
            ui.add(
                egui::Label::new(egui::RichText::new(accessible_text).monospace())
                    .truncate()
                    .show_tooltip_when_elided(false),
            )
            .on_hover_text(accessible_text)
            .rect
        }
    }
}

/// Render `latex` as an asynchronously cached texture, showing a subtle
/// placeholder while typesetting and falling back to monospace `fallback`
/// when rasterization fails.
pub fn math_or_fallback(
    ui: &mut egui::Ui,
    renderer: &mut MathRenderer,
    latex: &str,
    fallback: &str,
    style: &MathStyle,
) -> egui::Rect {
    show_math_limited(ui, renderer, latex, fallback, style, f32::INFINITY)
}

/// Variant of [`math_or_fallback`] constrained to `max_height` points (used by
/// fixed-height virtualized history rows).
pub fn math_or_fallback_limited(
    ui: &mut egui::Ui,
    renderer: &mut MathRenderer,
    latex: &str,
    fallback: &str,
    style: &MathStyle,
    max_height: f32,
) -> egui::Rect {
    show_math_limited(ui, renderer, latex, fallback, style, max_height)
}

fn truncated_preview_label(
    ui: &mut egui::Ui,
    text: &str,
    rich_text: egui::RichText,
) -> egui::Response {
    ui.add(
        egui::Label::new(rich_text)
            .truncate()
            .show_tooltip_when_elided(false),
    )
    .on_hover_text(text)
}

fn show_compiled_input_preview(
    ui: &mut egui::Ui,
    renderer: &mut MathRenderer,
    compiled: Option<&Result<CompiledCalculation, Vec<Diagnostic>>>,
    style: &MathStyle,
    raw_badge_label: &str,
) -> egui::Rect {
    let Some(compiled) = compiled else {
        return ui.weak("Type a calculation…").rect;
    };
    match compiled {
        Ok(compiled) => match &compiled.kind {
            CalculationKind::RawSage => {
                ui.horizontal(|ui| {
                    raw_badge(ui, raw_badge_label);
                    truncated_preview_label(
                        ui,
                        compiled.sage_display.as_str(),
                        egui::RichText::new(compiled.sage_display.as_str())
                            .monospace()
                            .strong(),
                    );
                })
                .response
                .rect
            }
            _ => {
                if let Some(latex) = compiled.latex.as_deref() {
                    math_or_fallback(ui, renderer, latex, latex, style)
                } else {
                    truncated_preview_label(
                        ui,
                        compiled.sage_display.as_str(),
                        egui::RichText::new(compiled.sage_display.as_str())
                            .monospace()
                            .strong(),
                    )
                    .rect
                }
            }
        },
        Err(_) => ui.weak("Preview unavailable").rect,
    }
}

/// Live preview of the current input buffer.
///
/// Empty or invalid input shows a muted placeholder instead of an error flash;
/// the first diagnostic is rendered under the input by the input card.
#[allow(dead_code)]
pub fn show_input_preview(
    ui: &mut egui::Ui,
    renderer: &mut MathRenderer,
    compiled: Option<&Result<CompiledCalculation, Vec<Diagnostic>>>,
    style: &MathStyle,
) -> egui::Rect {
    show_input_preview_with_label(ui, renderer, compiled, style, "Sage")
}

/// Live preview using the active manifest's raw-code badge label.
pub fn show_input_preview_with_label(
    ui: &mut egui::Ui,
    renderer: &mut MathRenderer,
    compiled: Option<&Result<CompiledCalculation, Vec<Diagnostic>>>,
    style: &MathStyle,
    raw_badge_label: &str,
) -> egui::Rect {
    show_compiled_input_preview(ui, renderer, compiled, style, raw_badge_label)
}

/// Larger live preview for the Calculator desk main area.
///
/// Shares the same compilation/fallback behavior and cached renderer as
/// [`show_input_preview`], with a larger math font size and the same scheme
/// foreground color.
#[allow(dead_code)]
pub fn show_large_input_preview(
    ui: &mut egui::Ui,
    renderer: &mut MathRenderer,
    compiled: Option<&Result<CompiledCalculation, Vec<Diagnostic>>>,
    style: &MathStyle,
) -> egui::Rect {
    show_large_input_preview_with_label(ui, renderer, compiled, style, "Sage")
}

/// Larger live preview using the active manifest's raw-code badge label.
pub fn show_large_input_preview_with_label(
    ui: &mut egui::Ui,
    renderer: &mut MathRenderer,
    compiled: Option<&Result<CompiledCalculation, Vec<Diagnostic>>>,
    style: &MathStyle,
    raw_badge_label: &str,
) -> egui::Rect {
    let large = MathStyle {
        font_size: 38,
        ..style.clone()
    };
    show_compiled_input_preview(ui, renderer, compiled, &large, raw_badge_label)
}
