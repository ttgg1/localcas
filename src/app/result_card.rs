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
) -> egui::Rect {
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
                typst,
                math_style,
                320.0,
                false,
            );
        })
        .response
        .rect
}

/// Copy/action row for a value outcome, including the guided Copy Typst flow.
fn copy_actions(
    ui: &mut egui::Ui,
    entry: &HistoryEntry,
    latex: Option<&str>,
    text: &str,
    stdout: &str,
    typst: &mut TypstManager,
    compact_failure: bool,
) {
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

            copy_actions(
                ui,
                entry,
                latex.as_deref(),
                text.as_str(),
                stdout.as_str(),
                typst,
                compact_failure,
            );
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mathlang::CalculationKind;
    use std::time::{Duration, Instant};

    fn sample_entry(id: u64) -> HistoryEntry {
        HistoryEntry {
            id,
            input: "x".to_string(),
            latex: Some("x".to_string()),
            sage_display: "sage:x".to_string(),
            kind: CalculationKind::Expression,
            outcome: Outcome::Value {
                latex: Some("x".to_string()),
                text: "x".to_string(),
                stdout: String::new(),
            },
            created_at_secs: 1,
        }
    }

    fn collect_texts(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(text) => out.push(text.galley.text().to_string()),
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect_texts(shape, out);
                }
            }
            _ => {}
        }
    }

    fn render_actions(
        ctx: &egui::Context,
        entry: &HistoryEntry,
        latex: Option<&str>,
        typst: &mut TypstManager,
    ) -> Vec<String> {
        let output = ctx.run_ui(Default::default(), |ui| {
            copy_actions(ui, entry, latex, "fallback", "out", typst, false);
        });
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            collect_texts(&clipped.shape, &mut texts);
        }
        output.drop_without_applying_deltas();
        texts
    }

    fn collect_text_rows(shape: &egui::Shape, out: &mut Vec<(String, usize)>) {
        match shape {
            egui::Shape::Text(text) => {
                out.push((text.galley.text().to_string(), text.galley.rows.len()))
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect_text_rows(shape, out);
                }
            }
            _ => {}
        }
    }

    fn render_action_rows(
        ctx: &egui::Context,
        entry: &HistoryEntry,
        latex: Option<&str>,
        typst: &mut TypstManager,
        width: f32,
        compact_failure: bool,
    ) -> Vec<(String, usize)> {
        let output = ctx.run_ui(Default::default(), |ui| {
            ui.set_width(width);
            copy_actions(ui, entry, latex, "fallback", "out", typst, compact_failure);
        });
        let mut rows = Vec::new();
        for clipped in &output.shapes {
            collect_text_rows(&clipped.shape, &mut rows);
        }
        output.drop_without_applying_deltas();
        rows
    }

    #[test]
    fn copy_typst_button_appears_after_copy_latex_only_with_non_empty_latex() {
        let ctx = egui::Context::default();
        let entry = sample_entry(1);
        let mut typst = TypstManager::new();

        let texts = render_actions(&ctx, &entry, Some(r"\frac{1}{2}"), &mut typst);
        let position = |needle: &str| {
            texts
                .iter()
                .position(|text| text == needle)
                .unwrap_or_else(|| panic!("missing `{needle}` in {texts:?}"))
        };
        let latex_pos = position("Copy LaTeX");
        let typst_pos = position("Copy Typst");
        let sage_pos = position("Copy Sage");
        assert!(
            latex_pos < typst_pos && typst_pos < sage_pos,
            "unexpected order in {texts:?}"
        );

        let texts = render_actions(&ctx, &entry, None, &mut typst);
        assert!(
            texts.iter().all(|text| text != "Copy Typst"),
            "texts: {texts:?}"
        );
        assert!(texts.iter().any(|text| text == "Copy LaTeX"));

        let texts = render_actions(&ctx, &entry, Some("   "), &mut typst);
        assert!(
            texts.iter().all(|text| text != "Copy Typst"),
            "texts: {texts:?}"
        );
    }

    #[test]
    fn copy_typst_button_is_hidden_for_raw_sage_entries() {
        let ctx = egui::Context::default();
        let raw = HistoryEntry {
            kind: CalculationKind::RawSage,
            ..sample_entry(4)
        };
        let mut typst = TypstManager::new();

        let texts = render_actions(&ctx, &raw, Some("x^2"), &mut typst);
        assert!(
            texts.iter().all(|text| text != "Copy Typst"),
            "texts: {texts:?}"
        );
        assert!(
            texts.iter().any(|text| text == "Copy LaTeX"),
            "texts: {texts:?}"
        );
    }

    #[test]
    fn copy_typst_shows_converting_while_pending_then_failed_error() {
        let ctx = egui::Context::default();
        let entry = sample_entry(2);
        let mut typst = TypstManager::new();
        typst.request(&ctx, entry.id, r"\frac{1}{2}");

        let texts = render_actions(&ctx, &entry, Some(r"\frac{1}{2}"), &mut typst);
        assert!(
            texts.iter().any(|text| text == "Converting…"),
            "texts: {texts:?}"
        );
        assert!(
            texts.iter().all(|text| text != "Copy Typst"),
            "texts: {texts:?}"
        );
        assert!(
            texts.iter().any(|text| text == "Copy LaTeX"),
            "texts: {texts:?}"
        );

        let ctx = egui::Context::default();
        let entry = sample_entry(3);
        let mut typst = TypstManager::new();
        typst.set_pandoc(Some("/nonexistent/localcas-pandoc".to_string()));
        typst.request(&ctx, entry.id, "x^2");
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            typst.poll(&ctx);
            if matches!(typst.status(entry.id, "x^2"), Some(TypstStatus::Failed(_))) {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for Typst failure"
            );
            std::thread::sleep(Duration::from_millis(10));
        }

        let texts = render_actions(&ctx, &entry, Some("x^2"), &mut typst);
        assert!(
            texts.iter().any(|text| text == "Copy LaTeX"),
            "texts: {texts:?}"
        );
        assert!(
            texts.iter().any(|text| text == "Copy Typst"),
            "texts: {texts:?}"
        );
        let error = texts
            .iter()
            .find(|text| text.starts_with("Copy Typst failed: "))
            .unwrap_or_else(|| panic!("missing failure label in {texts:?}"));
        assert!(
            error.contains("/nonexistent/localcas-pandoc"),
            "error: {error}"
        );
    }

    #[test]
    fn compact_rail_failure_label_stays_single_row_while_desk_wraps() {
        let ctx = egui::Context::default();
        let entry = sample_entry(21);
        let mut typst = TypstManager::new();
        typst.set_pandoc(Some("/nonexistent/localcas-pandoc".to_string()));
        typst.request(&ctx, entry.id, "x^2");
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            typst.poll(&ctx);
            if matches!(typst.status(entry.id, "x^2"), Some(TypstStatus::Failed(_))) {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for Typst failure"
            );
            std::thread::sleep(Duration::from_millis(10));
        }

        let compact = render_action_rows(&ctx, &entry, Some("x^2"), &mut typst, 180.0, true);
        let (compact_text, compact_rows) = compact
            .iter()
            .find(|(text, _)| text.starts_with("Copy Typst failed: "))
            .unwrap_or_else(|| panic!("missing compact failure label in {compact:?}"));
        assert!(
            compact_text.contains("/nonexistent/localcas-pandoc"),
            "compact text: {compact_text}"
        );
        assert_eq!(
            *compact_rows, 1,
            "compact failure label must stay on one row"
        );

        let desk = render_action_rows(&ctx, &entry, Some("x^2"), &mut typst, 180.0, false);
        let (_, desk_rows) = desk
            .iter()
            .find(|(text, _)| text.starts_with("Copy Typst failed: "))
            .unwrap_or_else(|| panic!("missing desk failure label in {desk:?}"));
        assert!(
            *desk_rows > 1,
            "desk failure label should wrap at a narrow width, rows={desk_rows}"
        );

        // All action controls remain rendered alongside the compact failure.
        for control in ["Copy LaTeX", "Copy Typst", "Copy Sage", "Copy text"] {
            assert!(
                compact.iter().any(|(text, _)| text == control),
                "missing `{control}` in {compact:?}"
            );
        }
    }
}
