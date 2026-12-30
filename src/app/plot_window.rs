//! Interactive plot window renderer using `egui_plot`, with scheme styling,
//! navigation controls, parameter panel, accessibility labels, and legacy PNG
//! fallback UI. Window state lives in pure [`crate::plot::PlotWindows`]; this
//! module only renders and applies UI actions.

use egui_plot::{
    AxisHints, HLine, HoverPosition, LineStyle, MarkerShape, Plot, PlotMemory, Points, Text, VLine,
};

use crate::inspect::{MarkerKind, PlotMarker};

use crate::plot::{
    format_parameter_value, is_series_visible, nearest_plot_point, plot_data_to_csv_visible,
    series_display_label, NearestPoint, PlotBounds, PlotParameter, PlotParameterDraft,
    PlotRangeBound, PlotView, PlotWindow, PlotWindows, PngFallbackStatus,
};

use super::scheme::{apply_visuals, color32, status_colors, ColorScheme, PlotPalette};

/// Default native/embedded plot window size in points.
pub const PLOT_WINDOW_DEFAULT_SIZE: [f32; 2] = [900.0, 640.0];
/// Minimum plot window size in points (narrow layouts wrap their controls).
pub const PLOT_WINDOW_MIN_SIZE: [f32; 2] = [260.0, 240.0];
const PLOT_CANVAS_MIN_HEIGHT: f32 = 180.0;
const PLOT_CANVAS_MAX_HEIGHT: f32 = 420.0;
const CURVE_LINE_WIDTH: f32 = 2.0;

/// Deterministic high-contrast curve fallback used when a scheme has no ramp
/// or a series index runs past the scheme's ramp entries.
const FALLBACK_CURVE_PALETTE: [[u8; 3]; 8] = [
    [230, 25, 75],
    [60, 180, 75],
    [0, 130, 200],
    [245, 130, 48],
    [145, 30, 180],
    [0, 150, 150],
    [210, 40, 160],
    [120, 120, 0],
];

/// Stable viewport id for the plot window owned by history entry `entry_id`.
pub fn plot_viewport_id(entry_id: u64) -> egui::ViewportId {
    egui::ViewportId::from_hash_of(("localcas_plot_window", entry_id))
}

/// Stable egui plot widget id for `entry_id`.
pub fn plot_widget_id(entry_id: u64) -> egui::Id {
    egui::Id::unique(("localcas_plot_widget", entry_id))
}

/// Window title derived from the plot input, falling back to the entry id.
pub fn plot_window_title(entry_id: u64, spec_input: &str) -> String {
    let input = spec_input.trim();
    if input.is_empty() {
        format!("Plot — entry {entry_id}")
    } else {
        format!("Plot — {input}")
    }
}

/// Scheme-aware curve color: use the scheme ramp where available, then a
/// deterministic high-contrast fallback palette.
pub fn curve_color(scheme: &ColorScheme, series_index: usize) -> egui::Color32 {
    curve_color_from_palette(&scheme.plot, series_index)
}

/// Same as [`curve_color`] for a standalone plot palette.
pub fn curve_color_from_palette(palette: &PlotPalette, series_index: usize) -> egui::Color32 {
    if let Some(color) = palette.curve_ramp.get(series_index) {
        return color32(*color);
    }
    let fallback = FALLBACK_CURVE_PALETTE[series_index % FALLBACK_CURVE_PALETTE.len()];
    color32(fallback)
}

fn format_hover_number(value: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    let formatted = format!("{value:.4}");
    let trimmed = formatted.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "-0" {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Hover readout with pointer coordinates and the nearest visible series
/// point, if any.
pub fn format_hover_readout(
    var: &str,
    position: [f64; 2],
    nearest: Option<&NearestPoint>,
) -> String {
    let coords = format!(
        "{} = {}, y = {}",
        var,
        format_hover_number(position[0]),
        format_hover_number(position[1])
    );
    match nearest {
        Some(point) => format!(
            "{coords} · nearest {} ({}, {})",
            point.label,
            format_hover_number(point.x),
            format_hover_number(point.y)
        ),
        None => format!("{coords} · no series point"),
    }
}

/// Series labels in display order, filling from last valid data then the
/// plot specification.
pub fn series_labels_for_window(window: &PlotWindow) -> Vec<String> {
    let count = window.series_count();
    (0..count)
        .map(|index| {
            if let Some(series) = window
                .last_valid_data
                .as_ref()
                .and_then(|data| data.series.get(index))
            {
                return series_display_label(series, index);
            }
            if let Some(spec_series) = window.spec.series.get(index) {
                let label = spec_series.label.trim();
                if !label.is_empty() {
                    return label.to_string();
                }
                let expression = spec_series.expression.trim();
                if !expression.is_empty() {
                    return expression.to_string();
                }
            }
            format!("series {}", index + 1)
        })
        .collect()
}

/// Render every open plot window as an immediate viewport (native OS window on
/// desktop backends, embedded egui window fallback in headless contexts).
pub fn show_plot_windows(
    ctx: &egui::Context,
    windows: &mut PlotWindows,
    scheme: &ColorScheme,
    now_ms: u64,
) {
    for entry_id in windows.list() {
        if windows.has(entry_id) {
            show_plot_window(ctx, windows, entry_id, scheme, now_ms);
        }
    }
}

/// Render one open plot window in its own immediate viewport.
pub fn show_plot_window(
    ctx: &egui::Context,
    windows: &mut PlotWindows,
    entry_id: u64,
    scheme: &ColorScheme,
    now_ms: u64,
) {
    let Some((title, raise)) = windows.get_mut(entry_id).map(|window| {
        let raise = window.take_raise_request();
        (plot_window_title(entry_id, &window.spec.input), raise)
    }) else {
        return;
    };

    apply_visuals(ctx, scheme);
    let viewport_id = plot_viewport_id(entry_id);
    let mut builder = egui::ViewportBuilder::default()
        .with_title(title)
        .with_app_id("localcas-plot")
        .with_inner_size(PLOT_WINDOW_DEFAULT_SIZE)
        .with_min_inner_size(PLOT_WINDOW_MIN_SIZE)
        .with_resizable(true);
    if raise {
        builder = builder.with_active(true);
        ctx.send_viewport_cmd_to(viewport_id, egui::ViewportCommand::Focus);
    }

    ctx.show_viewport_immediate(viewport_id, builder, |ui, _class| {
        if ui.input(|input| input.viewport().close_requested()) {
            windows.close(entry_id);
            return;
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(color32(scheme.ui.background))
                    .inner_margin(egui::Margin::same(8)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(("localcas_plot_window_scroll", entry_id))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        plot_window_ui(ui, windows, entry_id, scheme, now_ms);
                    });
            });
    });
}

#[cfg(test)]
pub(crate) fn render_plot_windows_test_frame(
    ctx: &egui::Context,
    windows: &mut PlotWindows,
    scheme: &ColorScheme,
    layout: super::state::LayoutMode,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    // Plot windows are layout-independent, but the helper accepts the active
    // layout so tests can exercise Rail/Desk paths uniformly.
    let _ = layout;
    super::scheme::apply_visuals(ctx, scheme);
    ctx.all_styles_mut(|style| {
        style.animation_time = 0.0;
        style.interaction.tooltip_delay = 0.0;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        },
        |ui| {
            show_plot_windows(ui.ctx(), windows, scheme, 0);
        },
    );
    output.textures_delta.clear();
    output
}

struct WindowSnapshot {
    summary: String,
    plot_var: String,
    range_editable: bool,
    range_lower_text: String,
    range_upper_text: String,
    range_lower_error: Option<crate::plot::ParameterValueError>,
    range_upper_error: Option<crate::plot::ParameterValueError>,
    range_order_error: bool,
    range_modified: bool,
    parameters: Vec<PlotParameter>,
    drafts: Vec<PlotParameterDraft>,
    view: PlotView,
    series_labels: Vec<String>,
    series_visible: Vec<bool>,
    backend_error: Option<String>,
    pending: bool,
    png_fallback: Option<PngFallbackStatus>,
    has_data: bool,
}

impl WindowSnapshot {
    fn from_window(window: &PlotWindow) -> Self {
        let series_labels = series_labels_for_window(window);
        let series_visible = (0..series_labels.len())
            .map(|index| window.is_series_visible(index))
            .collect();
        Self {
            summary: window.summary(),
            plot_var: window.spec.var.clone(),
            range_editable: window.range_editable,
            range_lower_text: window.range_lower_text.clone(),
            range_upper_text: window.range_upper_text.clone(),
            range_lower_error: window.range_lower_error,
            range_upper_error: window.range_upper_error,
            range_order_error: window.range_order_error,
            range_modified: window.range_can_reset(),
            parameters: window.spec.parameters.clone(),
            drafts: window.parameter_drafts.clone(),
            view: window.view,
            series_labels,
            series_visible,
            backend_error: window.backend_error.clone(),
            pending: window.is_pending(),
            png_fallback: window.png_fallback.clone(),
            has_data: window.last_valid_data.is_some(),
        }
    }
}

enum PlotWindowAction {
    Close,
    ResetView,
    ToggleAutoFit,
    ToggleEqualAspect,
    ToggleGrid,
    ResetParameter(String),
    ResetAllParameters,
    ResetAllAndView,
    Retry,
    SetParameterValue { name: String, value: f64 },
    SetParameterText { name: String, text: String },
    SetRangeLowerText(String),
    SetRangeUpperText(String),
    ResetRange,
    SetSeriesVisible { index: usize, visible: bool },
    CopySummary,
    CopyCsv,
    CopyPngFallback,
}

fn section_frame(scheme: &ColorScheme) -> egui::Frame {
    egui::Frame::new()
        .fill(color32(scheme.ui.surface))
        .stroke(egui::Stroke::new(1.0, color32(scheme.ui.widget_stroke)))
        .corner_radius(egui::CornerRadius::same(scheme.ui.rounding))
        .inner_margin(egui::Margin::same(10))
}

fn header_frame(scheme: &ColorScheme) -> egui::Frame {
    egui::Frame::new()
        .fill(color32(scheme.ui.surface))
        .stroke(egui::Stroke::new(1.0, color32(scheme.ui.widget_stroke)))
        .corner_radius(egui::CornerRadius::same(scheme.ui.rounding))
        .inner_margin(egui::Margin::symmetric(10, 8))
}

fn section_heading(ui: &mut egui::Ui, scheme: &ColorScheme, title: &str) {
    ui.horizontal(|ui| {
        let (bar, _) = ui.allocate_exact_size(egui::vec2(3.0, 15.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(bar, egui::CornerRadius::same(2), color32(scheme.ui.accent));
        ui.add(egui::Label::new(
            egui::RichText::new(title).strong().size(14.5),
        ));
    });
}

fn plot_window_ui(
    ui: &mut egui::Ui,
    windows: &mut PlotWindows,
    entry_id: u64,
    scheme: &ColorScheme,
    now_ms: u64,
) {
    let Some(snapshot) = windows.get(entry_id).map(WindowSnapshot::from_window) else {
        return;
    };
    let mut actions = Vec::new();

    header_frame(scheme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(snapshot.summary.as_str())
                        .monospace()
                        .strong()
                        .size(15.0),
                )
                .wrap(),
            );
            if ui
                .add(egui::Button::new("Close window"))
                .on_hover_text("Close this interactive plot window")
                .clicked()
            {
                actions.push(PlotWindowAction::Close);
            }
        });
    });
    ui.add_space(4.0);

    if let Some(error) = &snapshot.backend_error {
        section_frame(scheme).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(format!("Plot error: {error}"))
                        .color(ui.visuals().error_fg_color),
                );
                if ui
                    .button("Retry")
                    .on_hover_text("Re-evaluate the plot with the current parameters")
                    .clicked()
                {
                    actions.push(PlotWindowAction::Retry);
                }
                if ui
                    .button("Reset")
                    .on_hover_text("Reset parameters and plot view")
                    .clicked()
                {
                    actions.push(PlotWindowAction::ResetAllAndView);
                }
            });
        });
        ui.add_space(8.0);
    }
    if snapshot.pending {
        ui.label(
            egui::RichText::new("Pending — updating plot…")
                .strong()
                .color(status_colors(scheme).pending),
        );
        ui.add_space(4.0);
    }

    if let Some(fallback) = &snapshot.png_fallback {
        section_frame(scheme).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("Legacy PNG fallback").strong());
                let detail = match (&fallback.path, fallback.available, &fallback.message) {
                    (Some(path), true, _) => path.display().to_string(),
                    (_, true, _) => "available".to_string(),
                    (_, false, Some(message)) if !message.trim().is_empty() => message.clone(),
                    (_, false, _) => "unavailable".to_string(),
                };
                ui.add(egui::Label::new(detail).wrap());
            });
        });
        ui.add_space(8.0);
    }

    section_frame(scheme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        section_heading(ui, scheme, "Plot variable and range");
        ui.horizontal_wrapped(|ui| {
            ui.label("Plot variable");
            ui.label(egui::RichText::new(snapshot.plot_var.as_str()).monospace())
                .on_hover_text(
                    "Independent plot variable (read-only; edit the plot expression to change it)",
                );
        });
        if snapshot.range_editable {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{} range", snapshot.plot_var));
                let error_color = ui.visuals().error_fg_color;
                let mut lower_buffer = snapshot.range_lower_text.clone();
                let lower_frame = if snapshot.range_lower_error.is_some() {
                    egui::Frame::new()
                        .stroke(egui::Stroke::new(1.5, error_color))
                        .inner_margin(egui::Margin::same(1))
                } else {
                    egui::Frame::NONE
                };
                let lower_response = lower_frame
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut lower_buffer)
                                .id_salt(("plot_range_lower", entry_id))
                                .desired_width(72.0)
                                .hint_text("lower"),
                        )
                        .accessible_name(format!("Plot {} lower bound", snapshot.plot_var))
                    })
                    .inner
                    .on_hover_text(format!(
                        "Lower numeric bound for {} (exclusive of the upper bound)",
                        snapshot.plot_var
                    ));
                if lower_response.changed() {
                    actions.push(PlotWindowAction::SetRangeLowerText(lower_buffer));
                }
                if let Some(error) = snapshot.range_lower_error {
                    lower_response.on_hover_text(error.to_string());
                    ui.label(
                        egui::RichText::new(error.to_string())
                            .small()
                            .color(error_color),
                    );
                }

                ui.label("to");
                let mut upper_buffer = snapshot.range_upper_text.clone();
                let upper_frame = if snapshot.range_upper_error.is_some() {
                    egui::Frame::new()
                        .stroke(egui::Stroke::new(1.5, error_color))
                        .inner_margin(egui::Margin::same(1))
                } else {
                    egui::Frame::NONE
                };
                let upper_response = upper_frame
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut upper_buffer)
                                .id_salt(("plot_range_upper", entry_id))
                                .desired_width(72.0)
                                .hint_text("upper"),
                        )
                        .accessible_name(format!("Plot {} upper bound", snapshot.plot_var))
                    })
                    .inner
                    .on_hover_text(format!(
                        "Upper numeric bound for {} (must exceed the lower bound)",
                        snapshot.plot_var
                    ));
                if upper_response.changed() {
                    actions.push(PlotWindowAction::SetRangeUpperText(upper_buffer));
                }
                if let Some(error) = snapshot.range_upper_error {
                    upper_response.on_hover_text(error.to_string());
                    ui.label(
                        egui::RichText::new(error.to_string())
                            .small()
                            .color(error_color),
                    );
                }

                if snapshot.range_modified
                    && ui
                        .button("Reset range")
                        .on_hover_text("Restore the original plot bounds")
                        .clicked()
                {
                    actions.push(PlotWindowAction::ResetRange);
                }
            });
            if snapshot.range_order_error {
                ui.label(
                    egui::RichText::new(format!(
                        "Lower bound must be less than upper bound for {}.",
                        snapshot.plot_var
                    ))
                    .small()
                    .color(ui.visuals().error_fg_color),
                );
            }
        } else {
            ui.label(format!(
                "Range: {} from {} to {} (symbolic bounds; edit the plot expression to change)",
                snapshot.plot_var, snapshot.range_lower_text, snapshot.range_upper_text
            ));
        }
    });

    if !snapshot.parameters.is_empty() {
        ui.add_space(8.0);
        section_frame(scheme).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_heading(ui, scheme, "Plot parameters");
            for (index, parameter) in snapshot.parameters.iter().enumerate() {
                if index > 0 {
                    ui.add_space(4.0);
                }
                let draft = snapshot.drafts.get(index);
                let text = draft
                    .map(|draft| draft.text.clone())
                    .unwrap_or_else(|| format_parameter_value(parameter.value));
                let error = draft.and_then(|draft| draft.error);
                let mut slider_value = parameter.value;
                let (low, high) = parameter.slider_bounds();
                let step = parameter.effective_step();
                ui.horizontal_wrapped(|ui| {
                    let label_id = ui
                        .label(
                            egui::RichText::new(parameter.name.as_str())
                                .monospace()
                                .strong(),
                        )
                        .id;
                    let slider_response = ui
                        .add(
                            egui::Slider::new(&mut slider_value, low..=high)
                                .step_by(step)
                                .show_value(false),
                        )
                        .labelled_by(label_id)
                        .accessible_name(format!("Parameter {} slider", parameter.name))
                        .on_hover_text(format!(
                            "Adjust {} (range {low}..={high}, step {step})",
                            parameter.name
                        ));
                    if slider_response.changed() {
                        actions.push(PlotWindowAction::SetParameterValue {
                            name: parameter.name.clone(),
                            value: parameter.snap_to_step(slider_value),
                        });
                    }

                    let mut text_buffer = text;
                    let error_color = ui.visuals().error_fg_color;
                    let frame = if error.is_some() {
                        egui::Frame::new()
                            .stroke(egui::Stroke::new(1.5, error_color))
                            .inner_margin(egui::Margin::same(1))
                    } else {
                        egui::Frame::NONE
                    };
                    let edit_response = frame
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut text_buffer)
                                    .id_salt(("plot_parameter_text", entry_id, &parameter.name))
                                    .desired_width(72.0)
                                    .hint_text("value"),
                            )
                            .accessible_name(format!("Parameter {} numeric value", parameter.name))
                        })
                        .inner;
                    if edit_response.changed() {
                        actions.push(PlotWindowAction::SetParameterText {
                            name: parameter.name.clone(),
                            text: text_buffer,
                        });
                    }
                    if let Some(error) = error {
                        edit_response.on_hover_text(error.to_string());
                        ui.label(
                            egui::RichText::new(error.to_string())
                                .small()
                                .color(error_color),
                        );
                    }

                    if ui
                        .button(format!("Reset {}", parameter.name))
                        .on_hover_text(format!(
                            "Reset {} to its default value {}",
                            parameter.name,
                            format_parameter_value(parameter.default)
                        ))
                        .clicked()
                    {
                        actions.push(PlotWindowAction::ResetParameter(parameter.name.clone()));
                    }
                });
            }
            ui.add_space(6.0);
            if ui
                .button("Reset all parameters")
                .on_hover_text("Reset every plot parameter to its default value")
                .clicked()
            {
                actions.push(PlotWindowAction::ResetAllParameters);
            }
        });
    }

    if !snapshot.series_labels.is_empty() {
        ui.add_space(8.0);
        section_frame(scheme).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_heading(ui, scheme, "Series");
            ui.horizontal_wrapped(|ui| {
                for (index, label) in snapshot.series_labels.iter().enumerate() {
                    let mut visible = snapshot.series_visible.get(index).copied().unwrap_or(true);
                    let response = ui
                        .checkbox(&mut visible, label.as_str())
                        .on_hover_text(format!("Show or hide series {label}"));
                    if response.changed() {
                        actions.push(PlotWindowAction::SetSeriesVisible { index, visible });
                    }
                }
            });
            let all_hidden = snapshot
                .series_labels
                .iter()
                .enumerate()
                .all(|(index, _)| !snapshot.series_visible.get(index).copied().unwrap_or(true));
            if all_hidden {
                ui.label(
                    egui::RichText::new("All series hidden — enable a series to view it.").weak(),
                );
            }
        });
    }

    ui.add_space(8.0);
    section_frame(scheme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        section_heading(ui, scheme, "View");
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Reset view")
                .on_hover_text("Reset zoom and pan to the plotted bounds")
                .clicked()
            {
                actions.push(PlotWindowAction::ResetView);
            }
            if toggle_button(
                ui,
                "Auto-fit",
                snapshot.view.auto_fit,
                "Fit the view to the current plot data",
            ) {
                actions.push(PlotWindowAction::ToggleAutoFit);
            }
            if toggle_button(
                ui,
                "Equal aspect",
                snapshot.view.equal_aspect,
                "Use equal x and y scaling",
            ) {
                actions.push(PlotWindowAction::ToggleEqualAspect);
            }
            if toggle_button(ui, "Grid", snapshot.view.grid, "Show or hide the plot grid") {
                actions.push(PlotWindowAction::ToggleGrid);
            }
        });
    });

    ui.add_space(8.0);
    section_frame(scheme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        section_heading(ui, scheme, "Copy");
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Copy summary")
                .on_hover_text("Copy the current expression with parameter substitutions")
                .clicked()
            {
                actions.push(PlotWindowAction::CopySummary);
            }
            let csv_enabled = snapshot.has_data && snapshot.backend_error.is_none();
            if ui
                .add_enabled(csv_enabled, egui::Button::new("Copy CSV"))
                .on_hover_text("Copy visible sampled series as CSV")
                .clicked()
            {
                actions.push(PlotWindowAction::CopyCsv);
            }
            let png_ready = snapshot
                .png_fallback
                .as_ref()
                .is_some_and(|fallback| fallback.available && fallback.path.is_some());
            if ui
                .add_enabled(png_ready, egui::Button::new("Copy PNG fallback"))
                .on_hover_text("Copy the legacy PNG fallback path")
                .clicked()
            {
                actions.push(PlotWindowAction::CopyPngFallback);
            }
        });
    });

    for action in actions {
        let keep_open = apply_plot_action(ui.ctx(), windows, entry_id, action, now_ms);
        if !keep_open {
            return;
        }
    }
    if !windows.has(entry_id) {
        return;
    }

    ui.add_space(8.0);
    draw_plot_canvas(ui, windows, entry_id, scheme);
}

fn toggle_button(ui: &mut egui::Ui, label: &str, active: bool, tooltip: &str) -> bool {
    let clicked = ui
        .add(egui::Button::new(label).selected(active))
        .on_hover_text(format!(
            "{tooltip} (currently {})",
            if active { "on" } else { "off" }
        ))
        .clicked();
    // Explicit text state keeps the toggle readable without relying on color.
    ui.label(if active { "On" } else { "Off" });
    clicked
}

fn apply_plot_action(
    ctx: &egui::Context,
    windows: &mut PlotWindows,
    entry_id: u64,
    action: PlotWindowAction,
    now_ms: u64,
) -> bool {
    match action {
        PlotWindowAction::Close => {
            windows.close(entry_id);
            return false;
        }
        PlotWindowAction::ResetView => {
            let _ = windows.reset_view(entry_id);
        }
        PlotWindowAction::ToggleAutoFit => {
            let next = windows
                .get(entry_id)
                .is_some_and(|window| !window.view.auto_fit);
            let _ = windows.set_auto_fit(entry_id, next);
        }
        PlotWindowAction::ToggleEqualAspect => {
            let next = windows
                .get(entry_id)
                .is_some_and(|window| !window.view.equal_aspect);
            let _ = windows.set_equal_aspect(entry_id, next);
        }
        PlotWindowAction::ToggleGrid => {
            let next = windows
                .get(entry_id)
                .is_some_and(|window| !window.view.grid);
            let _ = windows.set_grid(entry_id, next);
        }
        PlotWindowAction::ResetParameter(name) => {
            let _ = windows.reset_parameter(entry_id, &name, now_ms);
        }
        PlotWindowAction::ResetAllParameters => {
            let _ = windows.reset_all_parameters(entry_id, now_ms);
        }
        PlotWindowAction::ResetAllAndView => {
            let _ = windows.reset_all_parameters(entry_id, now_ms);
            let _ = windows.reset_view(entry_id);
        }
        PlotWindowAction::Retry => {
            let _ = windows.retry_resample(entry_id, now_ms);
        }
        PlotWindowAction::SetParameterValue { name, value } => {
            let _ = windows.set_parameter_value(entry_id, &name, value, now_ms);
        }
        PlotWindowAction::SetParameterText { name, text } => {
            let _ = windows.set_parameter_text(entry_id, &name, &text, now_ms);
        }
        PlotWindowAction::SetRangeLowerText(text) => {
            let _ = windows.set_range_text(entry_id, PlotRangeBound::Lower, &text, now_ms);
        }
        PlotWindowAction::SetRangeUpperText(text) => {
            let _ = windows.set_range_text(entry_id, PlotRangeBound::Upper, &text, now_ms);
        }
        PlotWindowAction::ResetRange => {
            let _ = windows.reset_range(entry_id, now_ms);
        }
        PlotWindowAction::SetSeriesVisible { index, visible } => {
            let _ = windows.set_series_visible(entry_id, index, visible);
        }
        PlotWindowAction::CopySummary => {
            if let Some(window) = windows.get(entry_id) {
                ctx.copy_text(window.summary());
            }
        }
        PlotWindowAction::CopyCsv => {
            if let Some(window) = windows.get(entry_id) {
                if let Some(data) = &window.last_valid_data {
                    if window.backend_error.is_none() {
                        ctx.copy_text(plot_data_to_csv_visible(data, &window.series_visibility));
                    }
                }
            }
        }
        PlotWindowAction::CopyPngFallback => {
            if let Some(window) = windows.get(entry_id) {
                if let Some(fallback) = &window.png_fallback {
                    if fallback.available {
                        if let Some(path) = &fallback.path {
                            ctx.copy_text(path.to_string_lossy().into_owned());
                        }
                    }
                }
            }
        }
    }
    true
}

fn plot_canvas_height(width: f32, available_height: f32) -> f32 {
    let width = if width.is_finite() && width > 0.0 {
        width
    } else {
        PLOT_CANVAS_MIN_HEIGHT
    };
    let preferred = (width * 0.65).clamp(PLOT_CANVAS_MIN_HEIGHT, PLOT_CANVAS_MAX_HEIGHT);
    if available_height.is_finite() && available_height > 0.0 {
        preferred.min((available_height - 28.0).max(120.0))
    } else {
        preferred
    }
}

fn bounds_to_plot(bounds: PlotBounds) -> egui_plot::PlotBounds {
    egui_plot::PlotBounds::from_min_max([bounds.x_min, bounds.y_min], [bounds.x_max, bounds.y_max])
}

fn plot_bounds_from_egui(bounds: &egui_plot::PlotBounds) -> Option<PlotBounds> {
    let min = bounds.min();
    let max = bounds.max();
    PlotBounds::new(min[0], max[0], min[1], max[1])
}

fn bounds_differ(left: Option<PlotBounds>, right: PlotBounds) -> bool {
    let Some(left) = left else {
        return true;
    };
    let close = |a: f64, b: f64| (a - b).abs() <= 1e-12 * a.abs().max(b.abs()).max(1.0);
    !(close(left.x_min, right.x_min)
        && close(left.x_max, right.x_max)
        && close(left.y_min, right.y_min)
        && close(left.y_max, right.y_max))
}

fn marker_shape(kind: MarkerKind) -> MarkerShape {
    match kind {
        MarkerKind::Root => MarkerShape::Diamond,
        MarkerKind::Minimum => MarkerShape::Up,
        MarkerKind::Maximum => MarkerShape::Down,
        MarkerKind::StationaryInflection => MarkerShape::Cross,
        MarkerKind::Inflection => MarkerShape::Square,
        MarkerKind::Saddle => MarkerShape::Plus,
        MarkerKind::CriticalPoint => MarkerShape::Circle,
        MarkerKind::VerticalAsymptote => MarkerShape::Cross,
        MarkerKind::HorizontalAsymptote => MarkerShape::Asterisk,
        MarkerKind::Discontinuity => MarkerShape::Cross,
    }
}

/// Shared plot-canvas description used by both the history interactive plot
/// window and the Inspect plot card/window, so navigation, theme, range,
/// visibility, hover, and marker behavior stay unified.
pub(crate) struct SharedPlotCanvas<'a> {
    pub widget_id: egui::Id,
    pub height: f32,
    pub var: &'a str,
    pub data: Option<&'a crate::plot::PlotData>,
    pub series_visibility: &'a [bool],
    pub markers: &'a [PlotMarker],
    pub selected_marker: Option<usize>,
    pub view: PlotView,
    pub hide_curves: bool,
}

pub(crate) struct SharedPlotOutcome {
    pub hover_position: Option<[f64; 2]>,
    pub hover_readout: String,
    pub clicked_marker: Option<usize>,
    pub double_clicked: bool,
    pub contains_pointer: bool,
    pub dragged: bool,
    pub drag_stopped: bool,
    pub bounds: Option<PlotBounds>,
}

pub(crate) fn draw_shared_plot_canvas(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    canvas: SharedPlotCanvas<'_>,
) -> SharedPlotOutcome {
    let widget_id = canvas.widget_id;
    let height = canvas.height;
    let axes_color = color32(scheme.plot.axes);
    let axes_width = scheme.plot.axes_width.max(1) as f32;
    let var = canvas.var.to_string();
    let var_for_label = var.clone();
    let data = canvas.data;
    let visibility = canvas.series_visibility;
    let markers = canvas.markers;
    let selected_marker = canvas.selected_marker;
    let view = canvas.view;
    let hide_curves = canvas.hide_curves;
    let apply_state_bounds = view.auto_fit || PlotMemory::load(ui.ctx(), widget_id).is_none();
    let state_bounds = view.bounds;

    let scope_response = ui.scope(|ui| {
        let visuals = ui.visuals_mut();
        visuals.extreme_bg_color = color32(scheme.plot.background);
        visuals.override_text_color = Some(color32(scheme.plot.axes_label));
        visuals.widgets.noninteractive.bg_stroke =
            egui::Stroke::new(1.0, color32(scheme.plot.axes));

        let x_axis = AxisHints::new_x()
            .label(var.clone())
            .tick_label_color(color32(scheme.plot.tick_label));
        let y_axis = AxisHints::new_y()
            .label("y")
            .tick_label_color(color32(scheme.plot.tick_label));
        let mut plot = Plot::new(widget_id)
            .id(widget_id)
            .height(height)
            .auto_bounds(false)
            .show_background(true)
            .show_axes(true)
            .show_grid(view.grid)
            .grid_color(color32(scheme.plot.grid))
            .cursor_color(axes_color)
            .custom_x_axes(vec![x_axis])
            .custom_y_axes(vec![y_axis])
            .label_formatter(move |position| {
                let point = match position {
                    HoverPosition::NearDataPoint { position, .. }
                    | HoverPosition::Elsewhere { position } => *position,
                };
                let target = [point.x, point.y];
                let nearest = data.and_then(|data| nearest_plot_point(data, visibility, target));
                let mut text = format_hover_readout(&var_for_label, target, nearest.as_ref());
                if let Some(marker) = markers.iter().find(|marker| {
                    marker.x.is_some_and(|x| (x - point.x).abs() < 0.05)
                        && marker.y.is_none_or(|y| (y - point.y).abs() < 0.25)
                }) {
                    text.push_str(&format!(
                        " · {} {}",
                        marker.kind.glyph(),
                        marker.kind.label()
                    ));
                }
                Some(text)
            });
        if view.equal_aspect {
            plot = plot.data_aspect(1.0);
        }

        plot.show(ui, |plot_ui| {
            if apply_state_bounds {
                if let Some(bounds) = state_bounds {
                    plot_ui.set_plot_bounds(bounds_to_plot(bounds));
                }
            }
            let vertical_axis = VLine::new("y-axis", 0.0)
                .color(axes_color)
                .width(axes_width);
            let horizontal_axis = HLine::new("x-axis", 0.0)
                .color(axes_color)
                .width(axes_width);
            plot_ui.add(vertical_axis);
            plot_ui.add(horizontal_axis);

            if !hide_curves {
                if let Some(data) = data {
                    for (index, series) in data.series.iter().enumerate() {
                        if !is_series_visible(visibility, index) {
                            continue;
                        }
                        let points: Vec<[f64; 2]> = series
                            .points
                            .iter()
                            .map(|point| [point.x, point.y])
                            .collect();
                        plot_ui.line(
                            egui_plot::Line::new(series_display_label(series, index), points)
                                .color(curve_color(scheme, index))
                                .width(CURVE_LINE_WIDTH)
                                .id(("localcas_shared_plot_series", widget_id, index)),
                        );
                    }
                }
            }
            for (index, marker) in markers.iter().enumerate() {
                let color = curve_color(scheme, index + 1);
                let highlight = selected_marker == Some(index);
                match marker.kind {
                    MarkerKind::VerticalAsymptote | MarkerKind::Discontinuity => {
                        if let Some(x) = marker.x {
                            let style = if marker.kind == MarkerKind::Discontinuity {
                                LineStyle::dotted_dense()
                            } else {
                                LineStyle::dashed_dense()
                            };
                            plot_ui.add(
                                VLine::new(
                                    format!("{} {}", marker.kind.glyph(), marker.kind.label()),
                                    x,
                                )
                                .color(color)
                                .width(if highlight { 2.5 } else { 1.5 })
                                .style(style)
                                .allow_hover(true),
                            );
                        }
                    }
                    MarkerKind::HorizontalAsymptote => {
                        if let Some(y) = marker.y {
                            plot_ui.add(
                                HLine::new(
                                    format!("{} {}", marker.kind.glyph(), marker.kind.label()),
                                    y,
                                )
                                .color(color)
                                .width(if highlight { 2.5 } else { 1.5 })
                                .style(LineStyle::dashed_dense())
                                .allow_hover(true),
                            );
                        }
                    }
                    _ => {
                        if let (Some(x), Some(y)) = (marker.x, marker.y) {
                            plot_ui.add(
                                Points::new(
                                    format!("{} {}", marker.kind.glyph(), marker.kind.label()),
                                    vec![[x, y]],
                                )
                                .shape(marker_shape(marker.kind))
                                .radius(if highlight { 8.0 } else { 6.0 })
                                .color(color)
                                .filled(true)
                                .highlight(highlight)
                                .allow_hover(true)
                                .id((
                                    "localcas_shared_plot_marker",
                                    widget_id,
                                    index,
                                )),
                            );
                            if highlight {
                                plot_ui.text(
                                    Text::new(
                                        "selected marker",
                                        egui_plot::PlotPoint::new(x, y),
                                        marker.label.clone(),
                                    )
                                    .color(color32(scheme.plot.axes_label)),
                                );
                            }
                        }
                    }
                }
            }
        })
    });
    let plot_response = scope_response.inner;
    let transform = plot_response.transform;
    let response = plot_response.response;

    let hover_position = response.hover_pos().map(|pointer| {
        let point = transform.value_from_position(pointer);
        [point.x, point.y]
    });
    let hover_readout = hover_position
        .map(|target| {
            let nearest = data.and_then(|data| nearest_plot_point(data, visibility, target));
            format_hover_readout(&var, target, nearest.as_ref())
        })
        .unwrap_or_else(|| {
            "Hover over the plot for coordinates and nearest series point".to_string()
        });

    let clicked_marker = if response.clicked() {
        response.hover_pos().and_then(|pointer| {
            let mut best: Option<(usize, f32)> = None;
            for (index, marker) in markers.iter().enumerate() {
                let distance = if let (Some(x), Some(y)) = (marker.x, marker.y) {
                    let pos = transform.position_from_point(&egui_plot::PlotPoint::new(x, y));
                    Some(pos.distance(pointer))
                } else if matches!(
                    marker.kind,
                    MarkerKind::VerticalAsymptote | MarkerKind::Discontinuity
                ) {
                    marker.x.map(|x| {
                        let bounds = *transform.bounds();
                        let pos = transform
                            .position_from_point(&egui_plot::PlotPoint::new(x, bounds.min()[1]));
                        (pos.x - pointer.x).abs()
                    })
                } else if marker.kind == MarkerKind::HorizontalAsymptote {
                    marker.y.map(|y| {
                        let bounds = *transform.bounds();
                        let pos = transform
                            .position_from_point(&egui_plot::PlotPoint::new(bounds.min()[0], y));
                        (pos.y - pointer.y).abs()
                    })
                } else {
                    None
                };
                if let Some(distance) = distance {
                    if distance <= 12.0 && best.is_none_or(|(_, existing)| distance < existing) {
                        best = Some((index, distance));
                    }
                }
            }
            best.map(|(index, _)| index)
        })
    } else {
        None
    };

    SharedPlotOutcome {
        hover_position,
        hover_readout,
        clicked_marker,
        double_clicked: response.double_clicked(),
        contains_pointer: response.contains_pointer(),
        dragged: response.dragged(),
        drag_stopped: response.drag_stopped(),
        bounds: plot_bounds_from_egui(transform.bounds()),
    }
}

fn draw_plot_canvas(
    ui: &mut egui::Ui,
    windows: &mut PlotWindows,
    entry_id: u64,
    scheme: &ColorScheme,
) {
    let height = plot_canvas_height(ui.available_width(), ui.available_height());
    let widget_id = plot_widget_id(entry_id);
    let Some(window) = windows.get(entry_id) else {
        return;
    };
    let equal_aspect = window.view.equal_aspect;
    let outcome = {
        let data = window.last_valid_data.as_ref();
        let hide_curves = window.backend_error.is_some();
        draw_shared_plot_canvas(
            ui,
            scheme,
            SharedPlotCanvas {
                widget_id,
                height,
                var: &window.spec.var,
                data,
                series_visibility: &window.series_visibility,
                markers: &[],
                selected_marker: None,
                view: window.view,
                hide_curves,
            },
        )
    };

    if let Some(target) = outcome.hover_position {
        let nearest = windows.get(entry_id).and_then(|window| {
            window
                .last_valid_data
                .as_ref()
                .and_then(|data| nearest_plot_point(data, &window.series_visibility, target))
        });
        let text = windows
            .get(entry_id)
            .map(|window| format_hover_readout(&window.spec.var, target, nearest.as_ref()))
            .unwrap_or_else(|| format_hover_readout("x", target, nearest.as_ref()));
        ui.label(egui::RichText::new(format!("Hover: {text}")).monospace());
    } else {
        ui.label(
            egui::RichText::new("Hover over the plot for coordinates and nearest series point")
                .weak(),
        );
    }

    if !windows.has(entry_id) {
        return;
    }
    let current_auto_fit = windows
        .get(entry_id)
        .is_some_and(|window| window.view.auto_fit);
    if outcome.double_clicked {
        let _ = windows.reset_view(entry_id);
        return;
    }

    let actual = outcome.bounds;
    let state_bounds = windows.get(entry_id).and_then(|window| window.view.bounds);
    if let Some(actual) = actual {
        let wheel_or_zoom = outcome.contains_pointer
            && ui.input(|input| {
                input.zoom_delta() != 1.0 || input.smooth_scroll_delta() != egui::Vec2::ZERO
            });
        let pointer_drag = outcome.dragged || outcome.drag_stopped;
        let axis_or_pointer_change =
            outcome.contains_pointer && ui.input(|input| input.pointer.any_down());
        let changed = bounds_differ(state_bounds, actual);
        if pointer_drag
            || wheel_or_zoom
            || (changed && !current_auto_fit && (axis_or_pointer_change || !equal_aspect))
        {
            let _ = windows.set_view_bounds(entry_id, actual);
        }
    }
}

#[cfg(test)]
#[path = "plot_window_tests.rs"]
mod tests;
