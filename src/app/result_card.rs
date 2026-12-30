#[cfg(test)]
use crate::assist::quick_fixes_for_error;
use crate::assist::{
    next_step_actions, quick_fixes_for_error_with_prefix, NextStepAction, NextStepKind,
    QuickFixKind,
};
#[cfg(test)]
use crate::cas::registry::builtin_registry;
use crate::cas::{BackendCapabilities, BackendFeature, BackendRegistry};
use crate::constants::ConstantsCatalog;
use crate::mathlang::units::UnitDimension;
use crate::mathlang::CalculationKind;
use crate::render::{decode_png_on_background, MathRenderer, MathStyle};
use crate::sage::BridgeHandle;

use super::plot_image_resize::{show_resizable_plot_image, PLOT_IMAGE_RESET_LABEL};
use super::plot_integration::PlotOpenAvailability;
use super::preview;
use super::scheme::{status_colors, ColorScheme};
use super::state::{copy_latex_text, copy_plain_text, outcome_status_label};
use super::typst::{TypstManager, TypstStatus};
use super::{HistoryEntry, Outcome, PlotImageResizes, PlotTextures};

/// Action requested from a rendered result card.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum ResultCardRequest {
    ShowSteps(String),
    NextStep(String),
    Convert {
        entry_id: u64,
        source: String,
        dimension: UnitDimension,
        anchor: egui::Rect,
    },
    QuickFix {
        new_input: String,
        cursor: usize,
    },
    OpenPlot {
        entry_id: u64,
    },
    Inspect {
        target: crate::inspect::InspectTarget,
    },
}

fn next_step_buttons_id() -> egui::Id {
    egui::Id::unique("localcas-next-step-buttons")
}

/// How long a result-card copy confirmation stays visible.
const COPY_CONFIRMATION_TTL_SECS: f64 = 2.5;

#[derive(Clone)]
struct CopyConfirmation {
    entry_id: u64,
    message: String,
    expires_at: f64,
}

fn copy_confirmation_id() -> egui::Id {
    egui::Id::unique("localcas-copy-confirmation")
}

/// Record a copy confirmation for one result card, replacing any previous one.
pub(super) fn record_copy_confirmation(
    ctx: &egui::Context,
    entry_id: u64,
    message: impl Into<String>,
) {
    let now = ctx.input(|input| input.time);
    let confirmation = CopyConfirmation {
        entry_id,
        message: message.into(),
        expires_at: now + COPY_CONFIRMATION_TTL_SECS,
    };
    ctx.data_mut(|data| data.insert_temp(copy_confirmation_id(), confirmation));
    ctx.request_repaint_after(std::time::Duration::from_secs_f64(
        COPY_CONFIRMATION_TTL_SECS,
    ));
}

fn copy_confirmation_for(ui: &egui::Ui, entry_id: u64) -> Option<String> {
    let now = ui.input(|input| input.time);
    let confirmation = ui
        .ctx()
        .data(|data| data.get_temp::<CopyConfirmation>(copy_confirmation_id()))?;
    if confirmation.entry_id != entry_id {
        return None;
    }
    if now >= confirmation.expires_at {
        ui.ctx().data_mut(|data| {
            data.remove::<CopyConfirmation>(copy_confirmation_id());
        });
        return None;
    }
    Some(confirmation.message)
}

fn copy_with_confirmation(ui: &egui::Ui, entry_id: u64, message: impl Into<String>, text: String) {
    ui.ctx().copy_text(text);
    record_copy_confirmation(ui.ctx(), entry_id, message);
}

fn copy_confirmation_ui(ui: &mut egui::Ui, entry_id: u64) {
    let Some(message) = copy_confirmation_for(ui, entry_id) else {
        return;
    };
    let response = ui.add(
        egui::Label::new(egui::RichText::new(message.as_str()).small().weak())
            .wrap()
            .show_tooltip_when_elided(false),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::accesskit::Role::Status, true, message.clone())
    });
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.clear_value();
        node.set_label(message.as_str());
    });
}

/// Clear the previous frame's Next steps button rects before rendering a view.
pub(super) fn clear_next_step_buttons(ctx: &egui::Context) {
    ctx.data_mut(|data| {
        data.remove::<Vec<egui::Rect>>(next_step_buttons_id());
    });
}

/// Whether `pos` lands on a Next steps button rendered in the previous frame.
pub(super) fn next_step_button_contains(ctx: &egui::Context, pos: egui::Pos2) -> bool {
    ctx.data(|data| data.get_temp::<Vec<egui::Rect>>(next_step_buttons_id()))
        .is_some_and(|buttons| buttons.iter().any(|rect| rect.contains(pos)))
}

/// Distinct glyph for each history outcome status, so status is not conveyed
/// by color alone.
pub(super) fn outcome_status_glyph(outcome: &Outcome) -> &'static str {
    match outcome {
        Outcome::Pending => "…",
        Outcome::Value { .. } => "●",
        Outcome::Plot { .. } => "▲",
        Outcome::Error { .. } => "×",
        Outcome::Cancelled => "○",
    }
}

/// Accessible status detail for an outcome, including error text when present.
pub(super) fn outcome_status_detail(outcome: &Outcome) -> String {
    match outcome {
        Outcome::Error { message } if !message.trim().is_empty() => {
            format!("{}: {message}", outcome_status_label(outcome))
        }
        _ => outcome_status_label(outcome).to_string(),
    }
}

/// Expose an outcome status on an existing widget response via AccessKit.
pub(super) fn expose_outcome_status(ui: &egui::Ui, response: &egui::Response, outcome: &Outcome) {
    let status = outcome_status_label(outcome);
    let detail = outcome_status_detail(outcome);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::accesskit::Role::Status,
            response.enabled(),
            status.to_string(),
        )
    });
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.clear_value();
        node.set_label(status);
        node.set_description(detail);
    });
}

/// Small scheme-driven status dot for a history outcome (with a tooltip label).
pub(super) fn status_dot(
    ui: &mut egui::Ui,
    outcome: &Outcome,
    scheme: &ColorScheme,
) -> egui::Response {
    let colors = status_colors(scheme);
    let glyph = outcome_status_glyph(outcome);
    let color = match outcome {
        Outcome::Pending => colors.pending,
        Outcome::Value { .. } => colors.success,
        Outcome::Plot { .. } => colors.plot,
        Outcome::Error { .. } => colors.error,
        Outcome::Cancelled => colors.cancelled,
    };
    let response = ui
        .label(egui::RichText::new(glyph).monospace().color(color))
        .on_hover_text(outcome_status_label(outcome));
    expose_outcome_status(ui, &response, outcome);
    response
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
    plot_image_resizes: &mut PlotImageResizes,
    bridge: &BridgeHandle,
    typst: &mut TypstManager,
    math_style: &MathStyle,
    scheme: &ColorScheme,
    catalog: &ConstantsCatalog,
    session_names: &[String],
    capabilities: &BackendCapabilities,
    registry: &BackendRegistry,
    plot_open: Option<&PlotOpenAvailability>,
) -> (egui::Rect, Option<ResultCardRequest>) {
    let mut request = None;
    let response = egui::Frame::group(ui.style())
        .inner_margin(egui::Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                status_dot(ui, &entry.outcome, scheme);
                let display_name = registry.display_name(entry.backend);
                let spacing = ui.spacing().item_spacing.x;
                let small_font = egui::TextStyle::Small.resolve(ui.style());
                let badge_natural_width = ui
                    .painter()
                    .layout_no_wrap(
                        display_name.clone(),
                        small_font,
                        ui.visuals().weak_text_color(),
                    )
                    .size()
                    .x;
                let available = ui.available_width().max(1.0);
                let badge_width = badge_natural_width
                    .min((available * 0.5).max(1.0))
                    .min(available);
                let input_width = (available - badge_width - spacing).max(1.0);
                let line_height = ui
                    .text_style_height(&egui::TextStyle::Monospace)
                    .max(ui.text_style_height(&egui::TextStyle::Small));
                ui.allocate_ui_with_layout(
                    egui::vec2(input_width, line_height),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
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
                    },
                );
                if badge_natural_width <= badge_width + 0.5 {
                    preview::backend_badge_named(ui, &display_name);
                } else {
                    let badge = egui::RichText::new(display_name.as_str()).small().weak();
                    ui.allocate_ui_with_layout(
                        egui::vec2(badge_width, line_height),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.add(
                                egui::Label::new(badge)
                                    .truncate()
                                    .show_tooltip_when_elided(false),
                            )
                            .on_hover_text(format!("Produced by {display_name} backend"));
                        },
                    );
                }
            });
            ui.separator();
            request = outcome_view(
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
                plot_open,
                320.0,
                false,
            );
        });
    (response.response.rect, request)
}

fn copy_focus_snapshot_id() -> egui::Id {
    egui::Id::unique("localcas-copy-focus-snapshot")
}

/// Capture the pre-render focus owner so copy-button clicks can keep focus
/// where it was even after the editor surrendered focus on the pointer click.
pub(super) fn snapshot_focus_for_copy(ctx: &egui::Context) {
    let focused = ctx.memory(|memory| memory.focused());
    ctx.data_mut(|data| data.insert_temp(copy_focus_snapshot_id(), focused));
}

fn focus_before_copy(ui: &egui::Ui) -> Option<egui::Id> {
    ui.ctx()
        .data(|data| data.get_temp::<Option<egui::Id>>(copy_focus_snapshot_id()))
        .unwrap_or_else(|| ui.memory(|memory| memory.focused()))
}

fn restore_copy_focus(ui: &egui::Ui, focus_before: Option<egui::Id>, copied: bool) {
    if copied {
        if let Some(id) = focus_before {
            ui.memory_mut(|memory| memory.request_focus(id));
        }
    }
}

fn copy_code_button(ui: &mut egui::Ui, entry: &HistoryEntry, registry: &BackendRegistry) -> bool {
    let code_label = registry.code_label(entry.backend);
    if ui.button(format!("Copy {code_label}")).clicked() {
        copy_with_confirmation(
            ui,
            entry.id,
            format!("Copied {code_label}."),
            entry.sage_display.clone(),
        );
        return true;
    }
    false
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
    registry: &BackendRegistry,
) -> bool {
    let mut show_steps_clicked = false;
    let mut typst_failure: Option<&str> = None;
    let mut typst_request: Option<&str> = None;
    let focus_before = focus_before_copy(ui);
    let mut copied = false;
    ui.horizontal_wrapped(|ui| {
        if ui.button("Copy LaTeX").clicked() {
            copy_with_confirmation(ui, entry.id, "Copied LaTeX.", copy_latex_text(latex, text));
            copied = true;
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
                        copy_with_confirmation(ui, entry.id, "Copied Typst.", converted.clone());
                        copied = true;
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
                        copied = true;
                    }
                }
                None => {
                    if ui
                        .button("Copy Typst")
                        .on_hover_text("Copy Typst math body (wrap in $…$ in Typst)")
                        .clicked()
                    {
                        typst_request = Some(typst_latex);
                        copied = true;
                    }
                }
            }
        }
        if copy_code_button(ui, entry, registry) {
            copied = true;
        }
        if ui.button("Copy text").clicked() {
            copy_with_confirmation(
                ui,
                entry.id,
                "Copied text.",
                copy_plain_text(latex, text, stdout),
            );
            copied = true;
        }
        if show_steps
            && ui
                .button("Show steps")
                .on_hover_text("Compute SymPy manualintegrate steps for this integral")
                .clicked()
        {
            show_steps_clicked = true;
        }
        copy_confirmation_ui(ui, entry.id);
    });
    restore_copy_focus(ui, focus_before, copied);
    if let Some(message) = typst_failure {
        let full = format!("Copy Typst failed: {message}");
        let label = egui::RichText::new(full.as_str())
            .small()
            .color(ui.visuals().error_fg_color);
        let response = if compact_failure {
            ui.add(
                egui::Label::new(label)
                    .truncate()
                    .show_tooltip_when_elided(false),
            )
        } else {
            ui.add(
                egui::Label::new(label)
                    .wrap()
                    .show_tooltip_when_elided(false),
            )
        };
        response.on_hover_text(full.as_str());
    }
    if let Some(typst_latex) = typst_request {
        typst.request(ui.ctx(), entry.id, typst_latex);
    }
    show_steps_clicked
}

/// Error-card action row: backend code copy plus any runtime quick-fix rewrite buttons.
///
/// Quick fixes only rewrite and focus the editor through the shared
/// result-card request path; they never submit or change history.
#[cfg(test)]
fn error_actions(
    ui: &mut egui::Ui,
    entry: &HistoryEntry,
    catalog: &ConstantsCatalog,
    session_names: &[String],
) -> Option<ResultCardRequest> {
    error_actions_with_capabilities(
        ui,
        entry,
        catalog,
        session_names,
        &BackendCapabilities::sage(),
        builtin_registry(),
    )
}

fn error_actions_with_capabilities(
    ui: &mut egui::Ui,
    entry: &HistoryEntry,
    catalog: &ConstantsCatalog,
    session_names: &[String],
    capabilities: &BackendCapabilities,
    registry: &BackendRegistry,
) -> Option<ResultCardRequest> {
    let mut request = None;
    let raw_prefix = registry
        .get(entry.backend)
        .map(|manifest| manifest.syntax.raw_prefix.clone())
        .unwrap_or_else(|| "sage:".to_string());
    let mut fixes =
        quick_fixes_for_error_with_prefix(&entry.input, catalog, session_names, &raw_prefix);
    if !capabilities.supports(BackendFeature::UnitsConversions) {
        fixes.retain(|fix| {
            !matches!(
                fix.kind,
                QuickFixKind::ConversionTarget | QuickFixKind::UnitTypo
            )
        });
    }
    let focus_before = focus_before_copy(ui);
    let mut copied = false;
    ui.horizontal_wrapped(|ui| {
        if copy_code_button(ui, entry, registry) {
            copied = true;
        }
        let accent = ui.visuals().hyperlink_color;
        for fix in &fixes {
            let response = ui
                .add(egui::Button::new(
                    egui::RichText::new(fix.label.as_str()).color(accent),
                ))
                .on_hover_text(fix.tooltip.as_str());
            if response.clicked() {
                request = Some(ResultCardRequest::QuickFix {
                    new_input: fix.new_input.clone(),
                    cursor: fix.cursor,
                });
            }
        }
        copy_confirmation_ui(ui, entry.id);
    });
    restore_copy_focus(ui, focus_before, copied);
    request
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
    plot_image_resizes: &mut PlotImageResizes,
    bridge: &BridgeHandle,
    typst: &mut TypstManager,
    math_style: &MathStyle,
    catalog: &ConstantsCatalog,
    session_names: &[String],
    capabilities: &BackendCapabilities,
    registry: &BackendRegistry,
    plot_open: Option<&PlotOpenAvailability>,
    max_plot_height: f32,
    compact_failure: bool,
) -> Option<ResultCardRequest> {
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
                if compact_failure {
                    preview::math_or_fallback_limited(
                        ui,
                        renderer,
                        latex,
                        fallback,
                        math_style,
                        max_plot_height.max(40.0),
                    );
                } else {
                    // Desk result text (including multi-line steps output) keeps the
                    // normal result type size instead of shrinking to fit a plot cap.
                    preview::math_or_fallback(ui, renderer, latex, fallback, math_style);
                }
            } else if !text.trim().is_empty() {
                ui.label(egui::RichText::new(text.as_str()).monospace());
            }

            if !stdout.is_empty() {
                ui.add_space(4.0);
                ui.weak("stdout");
                ui.label(egui::RichText::new(stdout.as_str()).monospace());
            }

            let show_steps_input = show_steps_input(entry);
            let show_steps_available = show_steps_input.is_some()
                && capabilities.supports(BackendFeature::AdvancedHelpers);
            let show_steps_clicked = copy_actions(
                ui,
                entry,
                latex.as_deref(),
                text.as_str(),
                stdout.as_str(),
                typst,
                compact_failure,
                show_steps_available,
                registry,
            );
            let mut request = show_steps_clicked
                .then_some(show_steps_input)
                .flatten()
                .map(ResultCardRequest::ShowSteps);
            let all_next_steps = next_step_actions(entry.input.as_str());
            let has_conversion = all_next_steps
                .iter()
                .any(|action| matches!(action, NextStepAction::Convert { .. }));
            let next_steps =
                filter_next_step_capabilities(next_step_actions_for_entry(entry), capabilities);
            if !next_steps.is_empty() {
                let mut buttons = Vec::new();
                ui.horizontal_wrapped(|ui| {
                    ui.weak("Next steps");
                    for action in next_steps {
                        let response = ui.button(action.label()).on_hover_text(action.tooltip());
                        buttons.push(response.rect);
                        if response.clicked() {
                            request = Some(match action {
                                NextStepAction::Submit { input, .. } => {
                                    ResultCardRequest::NextStep(input)
                                }
                                NextStepAction::Convert { source, dimension } => {
                                    ResultCardRequest::Convert {
                                        entry_id: entry.id,
                                        source,
                                        dimension,
                                        anchor: response.rect,
                                    }
                                }
                            });
                        }
                    }
                });
                ui.ctx().data_mut(|data| {
                    let mut rects = data
                        .get_temp::<Vec<egui::Rect>>(next_step_buttons_id())
                        .unwrap_or_default();
                    rects.extend(buttons);
                    data.insert_temp(next_step_buttons_id(), rects);
                });
            }
            if let Some(target) = inspect_target_for_entry(entry) {
                ui.horizontal_wrapped(|ui| {
                    let response = ui
                        .button("Inspect")
                        .on_hover_text(format!(
                            "Inspect f({}) = {}: plot, derivatives, series, roots, extrema, and analysis",
                            target.variable, target.source
                        ));
                    let rect = response.rect;
                    if response.clicked() {
                        request = Some(ResultCardRequest::Inspect { target });
                    }
                    ui.ctx().data_mut(|data| {
                        let mut rects = data
                            .get_temp::<Vec<egui::Rect>>(next_step_buttons_id())
                            .unwrap_or_default();
                        rects.push(rect);
                        data.insert_temp(next_step_buttons_id(), rects);
                    });
                });
            }
            if has_conversion && !capabilities.supports(BackendFeature::UnitsConversions) {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(capabilities.unsupported_message_with_backend_name(
                            BackendFeature::UnitsConversions,
                            &registry.display_name(capabilities.backend),
                        ))
                        .small()
                        .weak(),
                    )
                    .wrap(),
                );
            }
            request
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
                    show_resizable_plot_image(
                        ui,
                        entry.id,
                        handle,
                        *background,
                        max_plot_height,
                        plot_image_resizes,
                    );
                }
                Err(err) => {
                    ui.weak(format!("Could not load plot: {err}"));
                }
            }
            let mut request = None;
            let focus_before = focus_before_copy(ui);
            let mut copied = false;
            ui.horizontal_wrapped(|ui| {
                if copy_code_button(ui, entry, registry) {
                    copied = true;
                }
                if plot_image_resizes.contains_key(&entry.id)
                    && ui
                        .add(egui::Button::new(PLOT_IMAGE_RESET_LABEL))
                        .on_hover_text("Restore this plot picture to its default size")
                        .clicked()
                {
                    plot_image_resizes.remove(&entry.id);
                }
                let default_unavailable = PlotOpenAvailability::unavailable(
                    "Interactive plot data is unavailable; showing the legacy PNG plot.",
                );
                let availability = plot_open.unwrap_or(&default_unavailable);
                let enabled = availability.is_available();
                let response = ui.add_enabled(enabled, egui::Button::new("Open interactive plot"));
                let response = if enabled {
                    response.on_hover_text(
                        "Open this plot in an interactive window with parameters and controls",
                    )
                } else {
                    response.on_disabled_hover_text(availability.reason())
                };
                if response.clicked() && enabled {
                    request = Some(ResultCardRequest::OpenPlot { entry_id: entry.id });
                }
                copy_confirmation_ui(ui, entry.id);
            });
            restore_copy_focus(ui, focus_before, copied);
            request
        }
        Outcome::Error { message } => {
            egui::Frame::new()
                .fill(ui.visuals().extreme_bg_color)
                .corner_radius(4)
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.colored_label(ui.visuals().error_fg_color, message.as_str());
                });
            error_actions_with_capabilities(
                ui,
                entry,
                catalog,
                session_names,
                capabilities,
                registry,
            )
        }
        Outcome::Cancelled => {
            ui.weak("Cancelled");
            None
        }
    }
}

/// Inspect target offered for suitable completed scalar result cards.
fn inspect_target_for_entry(entry: &HistoryEntry) -> Option<crate::inspect::InspectTarget> {
    if !matches!(entry.outcome, Outcome::Value { .. }) {
        return None;
    }
    if matches!(entry.kind, CalculationKind::RawSage | CalculationKind::Plot) {
        return None;
    }
    crate::inspect::target_for_input(&entry.input)
}

/// Next-step actions offered for a successful non-raw/non-plot entry,
/// derived from the input AST only (default SageMath capability view).
fn next_step_actions_for_entry(entry: &HistoryEntry) -> Vec<NextStepAction> {
    next_step_actions_for_entry_with_capabilities(entry, &BackendCapabilities::sage())
}

fn next_step_actions_for_entry_with_capabilities(
    entry: &HistoryEntry,
    capabilities: &BackendCapabilities,
) -> Vec<NextStepAction> {
    if !matches!(entry.outcome, Outcome::Value { .. }) {
        return Vec::new();
    }
    if matches!(entry.kind, CalculationKind::RawSage | CalculationKind::Plot) {
        return Vec::new();
    }
    filter_next_step_capabilities(next_step_actions(&entry.input), capabilities)
}

fn filter_next_step_capabilities(
    actions: Vec<NextStepAction>,
    capabilities: &BackendCapabilities,
) -> Vec<NextStepAction> {
    actions
        .into_iter()
        .filter(|action| match action {
            NextStepAction::Convert { .. } => {
                capabilities.supports(BackendFeature::UnitsConversions)
            }
            NextStepAction::Submit { kind, .. } => {
                let feature = match kind {
                    NextStepKind::Plot => BackendFeature::Plots,
                    NextStepKind::Differentiate | NextStepKind::Integrate => {
                        BackendFeature::Calculus
                    }
                    NextStepKind::SolveZero => BackendFeature::Solve,
                    NextStepKind::Det
                    | NextStepKind::Inverse
                    | NextStepKind::Eigenvalues
                    | NextStepKind::Transpose => BackendFeature::Matrices,
                };
                capabilities.supports(feature)
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "result_card_tests.rs"]
mod tests;
