//! Inspect view rendering: output-first overview, themed analysis cards,
//! shared interactive `egui_plot` canvas with non-color markers,
//! keyboard-accessible actions, and a separate interactive plot window that
//! reuses the app's plot renderer, view controls, and scheme theming.

use crate::inspect::{
    insert_text_for_form, notable_values_csv, roots_csv, stationary_csv, FormEntry, FormStatus,
    InspectAnalysis, InspectStatus, MarkerKind, PlotMarker, PlotSection, Provenance, Section,
};
use crate::plot::{plot_data_to_csv_visible, PlotBounds, PlotData, PlotView};
use crate::render::{MathRenderer, MathStyle};

use super::inspect_integration::{InspectRangeError, InspectRangeField, InspectUiState};
use super::plot_window::{
    draw_shared_plot_canvas, SharedPlotCanvas, PLOT_WINDOW_DEFAULT_SIZE, PLOT_WINDOW_MIN_SIZE,
};
use super::preview;
use super::scheme::{accessible_row_info, color32, status_colors, ColorScheme};

enum InspectAction {
    Close,
    Cancel,
    Retry,
    ApplyControls,
    Copy { label: String, text: String },
    Insert(String),
    SelectMarker(usize),
    OpenFullPlot,
}

enum PlotControlAction {
    UpdateRange,
    CopyCsv,
    CopySummary,
    OpenFullPlot,
}

struct PlotControls<'a> {
    view: &'a mut PlotView,
    series_visible: &'a mut Vec<bool>,
    lower_text: &'a mut String,
    upper_text: &'a mut String,
    selected_marker: &'a mut Option<usize>,
    range_error: &'a mut Option<InspectRangeError>,
    full_window: bool,
}

/// Shared typesetting context for Inspect formulas. Expressions are converted
/// to friendly syntax when possible, parsed, and rasterized through the app's
/// existing MathRenderer; anything unparseable (or a rasterization failure)
/// degrades to the previous monospace representation.
struct InspectMath<'a> {
    renderer: &'a mut MathRenderer,
    style: MathStyle,
}

impl<'a> InspectMath<'a> {
    fn new(renderer: &'a mut MathRenderer, style: MathStyle) -> Self {
        Self { renderer, style }
    }

    fn formula_latex(raw: &str, hint: Option<&str>) -> Option<String> {
        let raw = raw.trim();
        if raw.is_empty() {
            return None;
        }
        let mut candidates: Vec<String> = Vec::new();
        let mut push = |candidate: String| {
            let candidate = candidate.trim().to_string();
            if !candidate.is_empty() && !candidates.contains(&candidate) {
                candidates.push(candidate);
            }
        };
        if let Some(hint) = hint {
            push(hint.to_string());
        }
        push(crate::inspect::friendly_expression(raw));
        push(raw.to_string());
        for candidate in candidates {
            if let Ok(calculation) = crate::mathlang::parse(&candidate) {
                if let Some(latex) = crate::mathlang::latex::calculation_to_latex(&calculation) {
                    if !latex.trim().is_empty() {
                        return Some(latex);
                    }
                }
            }
        }
        None
    }

    fn formula(&mut self, ui: &mut egui::Ui, raw: &str, hint: Option<&str>) {
        if let Some(latex) = Self::formula_latex(raw, hint) {
            preview::math_or_fallback(ui, self.renderer, &latex, raw.trim(), &self.style);
        } else if !raw.trim().is_empty() {
            mono_wrapped(ui, raw.trim());
        }
    }

    fn inline(
        &mut self,
        ui: &mut egui::Ui,
        prefix: &str,
        raw: &str,
        hint: Option<&str>,
        suffix: &str,
    ) {
        if !prefix.is_empty() {
            ui.label(egui::RichText::new(prefix).strong().monospace());
        }
        self.formula(ui, raw, hint);
        if !suffix.is_empty() {
            ui.label(suffix);
        }
    }

    fn line(
        &mut self,
        ui: &mut egui::Ui,
        prefix: &str,
        raw: &str,
        hint: Option<&str>,
        suffix: &str,
    ) {
        ui.horizontal_wrapped(|ui| {
            self.inline(ui, prefix, raw, hint, suffix);
        });
    }

    fn value_line(&mut self, ui: &mut egui::Ui, value: &str) {
        if let Some((prefix, rest)) = value.split_once(" = ") {
            self.line(ui, &format!("{prefix} ="), rest, None, "");
        } else {
            self.line(ui, "", value, None, "");
        }
    }

    fn list_line(&mut self, ui: &mut egui::Ui, label: &str, entries: &[String]) {
        if entries.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(format!("{label}:")).strong());
            for (index, entry) in entries.iter().enumerate() {
                if index > 0 {
                    ui.label(",");
                }
                self.formula(ui, entry, None);
            }
        });
    }

    fn interval_line(&mut self, ui: &mut egui::Ui, lower: &str, upper: &str, behavior: &str) {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("(").monospace());
            self.formula(ui, lower, None);
            ui.label(egui::RichText::new(",").monospace());
            self.formula(ui, upper, None);
            ui.label(format!("): {behavior}"));
        });
    }
}

fn inspect_header_frame(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::new()
        .fill(color32(scheme.ui.surface))
        .stroke(egui::Stroke::new(1.0, color32(scheme.ui.widget_stroke)))
        .corner_radius(egui::CornerRadius::same(scheme.ui.rounding))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        });
}

fn inspect_section_frame(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::new()
        .fill(color32(scheme.ui.input_bg))
        .stroke(egui::Stroke::new(1.0, color32(scheme.ui.widget_stroke)))
        .corner_radius(egui::CornerRadius::same(scheme.ui.rounding))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        });
}

impl super::LocalCasApp {
    pub(super) fn inspect_window_ui(&mut self, ctx: &egui::Context) {
        if !self.inspect.open {
            return;
        }
        let scheme = self.active_scheme();
        let screen = ctx.content_rect();
        let width = (screen.width() - 24.0).clamp(280.0, 820.0);
        let height = (screen.height() - 64.0).clamp(220.0, 4000.0);
        let pos = egui::pos2(
            screen.min.x + ((screen.width() - width) * 0.5).max(8.0),
            screen.min.y + 44.0,
        );
        let stored_analysis = self.inspect.analysis.take();
        let confirmation = self.inspect_copy_confirmation_text(ctx);
        let style = super::scheme::math_style(&scheme, ctx.pixels_per_point());
        let mut window_open = true;
        let mut actions = Vec::new();

        {
            let mut math = InspectMath::new(&mut self.renderer, style);
            egui::Window::new("Inspect")
                .id(egui::Id::unique("localcas_inspect_window"))
                .open(&mut window_open)
                .collapsible(false)
                .resizable(true)
                .default_pos(pos)
                .default_size([width, height])
                .constrain_to(screen)
                .vscroll(true)
                .show(ctx, |ui| {
                    ui.set_width(ui.available_width().max(220.0));
                    render_inspect_content(
                        ui,
                        &scheme,
                        stored_analysis.as_ref(),
                        &mut self.inspect,
                        confirmation.as_deref(),
                        &mut math,
                        &mut actions,
                    );
                });
        }
        self.inspect.analysis = stored_analysis;
        if !window_open {
            actions.push(InspectAction::Close);
        }
        let mut closed = false;
        for action in actions {
            match action {
                InspectAction::Close => {
                    if !closed {
                        closed = true;
                        self.close_inspect(ctx);
                    }
                }
                InspectAction::Cancel => self.cancel_active_inspect(),
                InspectAction::Retry => self.inspect_retry(),
                InspectAction::ApplyControls => self.apply_inspect_controls(),
                InspectAction::Copy { label, text } => self.inspect_copy(ctx, &label, text),
                InspectAction::Insert(text) => self.inspect_insert_expression(ctx, &text),
                InspectAction::SelectMarker(index) => {
                    self.inspect.selected_marker = if self.inspect.selected_marker == Some(index) {
                        None
                    } else {
                        Some(index)
                    };
                    ctx.request_repaint();
                }
                InspectAction::OpenFullPlot => {
                    self.inspect.full_plot_open = true;
                    self.inspect.full_plot_raise = true;
                    ctx.request_repaint();
                }
            }
        }
        if self.inspect.open && self.inspect.full_plot_open {
            self.inspect_full_plot_window(ctx, &scheme);
        }
    }

    fn inspect_full_plot_window(&mut self, ctx: &egui::Context, scheme: &ColorScheme) {
        let stored_analysis = self.inspect.analysis.take();
        let Some(analysis) = stored_analysis.as_ref() else {
            self.inspect.analysis = stored_analysis;
            self.inspect.full_plot_open = false;
            return;
        };
        let Section::Ready(plot) = &analysis.plot else {
            self.inspect.analysis = stored_analysis;
            self.inspect.full_plot_open = false;
            return;
        };
        let title = format!("Plot — inspect({})", analysis.expression);
        let viewport_id = egui::ViewportId::from_hash_of("localcas_inspect_plot_window");
        let raise = self.inspect.full_plot_raise;
        self.inspect.full_plot_raise = false;
        let mut builder = egui::ViewportBuilder::default()
            .with_title(title)
            .with_app_id("localcas-inspect-plot")
            .with_inner_size(PLOT_WINDOW_DEFAULT_SIZE)
            .with_min_inner_size(PLOT_WINDOW_MIN_SIZE)
            .with_resizable(true);
        if raise {
            builder = builder.with_active(true);
            ctx.send_viewport_cmd_to(viewport_id, egui::ViewportCommand::Focus);
        }
        let mut close_plot = false;
        let mut copy_actions: Vec<(String, String)> = Vec::new();
        let mut apply_controls = false;
        let mut local_view = self.inspect.plot_view;
        let mut local_visibility = self.inspect.plot_series_visible.clone();
        let mut local_lower = self.inspect.range_lower_text.clone();
        let mut local_upper = self.inspect.range_upper_text.clone();
        let mut local_selected = self.inspect.selected_marker;
        let mut local_range_error = self.inspect.range_error.clone();
        let confirmation = self.inspect_copy_confirmation_text(ctx);
        {
            let style = super::scheme::math_style(scheme, ctx.pixels_per_point());
            let mut math = InspectMath::new(&mut self.renderer, style);
            ctx.show_viewport_immediate(viewport_id, builder, |ui, _class| {
                if ui.input(|input| input.viewport().close_requested()) {
                    close_plot = true;
                    return;
                }
                super::scheme::apply_visuals(ui.ctx(), scheme);
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::new()
                            .fill(color32(scheme.ui.background))
                            .inner_margin(egui::Margin::same(10)),
                    )
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("localcas_inspect_plot_window_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                inspect_header_frame(ui, scheme, |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        math.inline(
                                            ui,
                                            &format!("f({}) =", analysis.variable),
                                            &analysis.expression,
                                            None,
                                            "",
                                        );
                                        if ui
                                            .button("Close window")
                                            .on_hover_text(
                                                "Close this interactive Inspect plot window",
                                            )
                                            .clicked()
                                        {
                                            close_plot = true;
                                        }
                                    });
                                });
                                if let Some(message) = confirmation.as_deref() {
                                    status_label(ui, message);
                                }
                                ui.add_space(6.0);
                                let mut controls = PlotControls {
                                    view: &mut local_view,
                                    series_visible: &mut local_visibility,
                                    lower_text: &mut local_lower,
                                    upper_text: &mut local_upper,
                                    selected_marker: &mut local_selected,
                                    range_error: &mut local_range_error,
                                    full_window: true,
                                };
                                let mut plot_actions = Vec::new();
                                render_plot_controls(
                                    ui,
                                    scheme,
                                    analysis,
                                    plot,
                                    &mut controls,
                                    &mut plot_actions,
                                );
                                for action in plot_actions {
                                    match action {
                                        PlotControlAction::UpdateRange => apply_controls = true,
                                        PlotControlAction::CopyCsv => {
                                            let csv = plot_data_to_csv_visible(
                                                &plot.data,
                                                &local_visibility,
                                            );
                                            copy_actions.push(("plot CSV".to_string(), csv));
                                        }
                                        PlotControlAction::CopySummary => {
                                            copy_actions.push((
                                                "plot summary".to_string(),
                                                plot_summary_text(analysis),
                                            ));
                                        }
                                        PlotControlAction::OpenFullPlot => {}
                                    }
                                }
                                ui.separator();
                                let canvas_height =
                                    (ui.available_height() - 180.0).clamp(220.0, 520.0);
                                let outcome = draw_shared_plot_canvas(
                                    ui,
                                    scheme,
                                    SharedPlotCanvas {
                                        widget_id: egui::Id::unique(
                                            "localcas_inspect_plot_full_widget",
                                        ),
                                        height: canvas_height,
                                        var: &analysis.variable,
                                        data: Some(&plot.data),
                                        series_visibility: &local_visibility,
                                        markers: &plot.markers,
                                        selected_marker: local_selected,
                                        view: local_view,
                                        hide_curves: false,
                                    },
                                );
                                if let Some(index) = outcome.clicked_marker {
                                    local_selected = if local_selected == Some(index) {
                                        None
                                    } else {
                                        Some(index)
                                    };
                                }
                                if outcome.double_clicked {
                                    reset_plot_view(&mut local_view, &plot.data);
                                } else if plot_view_interacted(ui, &outcome) {
                                    if let Some(bounds) = outcome.bounds {
                                        local_view.bounds = Some(bounds);
                                        local_view.auto_fit = false;
                                    }
                                } else if local_view.auto_fit {
                                    if let Some(bounds) = outcome.bounds {
                                        local_view.bounds = Some(bounds);
                                    }
                                }
                                if let Some(index) = local_selected {
                                    if let Some(marker) = plot.markers.get(index) {
                                        wrapped_label(
                                            ui,
                                            &format!(
                                                "Selected marker: {} — {}",
                                                marker.accessible_label(),
                                                marker.detail
                                            ),
                                        );
                                    }
                                }
                            });
                    });
            });
        }
        self.inspect.analysis = stored_analysis;
        if close_plot {
            self.inspect.full_plot_open = false;
        }
        self.inspect.plot_view = local_view;
        self.inspect.plot_series_visible = local_visibility;
        self.inspect.range_lower_text = local_lower;
        self.inspect.range_upper_text = local_upper;
        self.inspect.selected_marker = local_selected;
        self.inspect.range_error = local_range_error;
        for (label, text) in copy_actions {
            self.inspect_copy(ctx, &label, text);
        }
        if apply_controls {
            self.apply_inspect_controls();
        }
    }
}

fn render_inspect_content(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: Option<&InspectAnalysis>,
    state: &mut InspectUiState,
    confirmation: Option<&str>,
    math: &mut InspectMath<'_>,
    actions: &mut Vec<InspectAction>,
) {
    inspect_header_frame(ui, scheme, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.heading("Inspect");
            if let Some(analysis) = analysis {
                math.inline(
                    ui,
                    &format!("f({}) =", analysis.variable),
                    &analysis.expression,
                    None,
                    "",
                );
                ui.label(
                    egui::RichText::new(format!("Backend: {}", analysis.backend_name))
                        .small()
                        .weak(),
                );
            }
            let close = ui
                .button("Close Inspect")
                .on_hover_text("Close the Inspect view (Esc)");
            if state.focus_pending {
                close.request_focus();
                state.focus_pending = false;
            }
            if close.clicked() {
                actions.push(InspectAction::Close);
            }
        });
    });
    ui.add_space(4.0);
    if let Some(message) = confirmation {
        status_label(ui, message);
    }
    let Some(analysis) = analysis else {
        wrapped_label(ui, "No Inspect target is selected.");
        return;
    };
    status_ui(ui, scheme, &analysis.status);
    if !matches!(analysis.status, InspectStatus::Ready) {
        render_overview_card(ui, scheme, analysis, math, actions);
        match &analysis.status {
            InspectStatus::Pending => {
                ui.horizontal_wrapped(|ui| {
                    ui.spinner();
                    wrapped_label(
                        ui,
                        "Analyzing the function once through the selected backend…",
                    );
                    if analysis.request_id.is_some()
                        && ui
                            .button("Cancel")
                            .on_hover_text("Cancel the pending Inspect analysis")
                            .clicked()
                    {
                        actions.push(InspectAction::Cancel);
                    }
                });
            }
            InspectStatus::Error(message) => {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!("Inspect error: {message}"))
                            .color(ui.visuals().error_fg_color),
                    )
                    .wrap(),
                );
                if ui
                    .button("Retry")
                    .on_hover_text("Run Inspect once again for this function")
                    .clicked()
                {
                    actions.push(InspectAction::Retry);
                }
            }
            InspectStatus::Cancelled => {
                wrapped_label(
                    ui,
                    "Inspect analysis was cancelled. Press Retry to analyze again.",
                );
                if ui.button("Retry").clicked() {
                    actions.push(InspectAction::Retry);
                }
            }
            InspectStatus::Ready => {}
        }
        return;
    }

    render_overview_card(ui, scheme, analysis, math, actions);
    render_forms_card(ui, scheme, analysis, math, actions);
    render_plot_card(ui, scheme, analysis, state, actions);
    render_derivatives_card(ui, scheme, analysis, state, math, actions);
    render_series_card(ui, scheme, analysis, state, math, actions);
    render_roots_card(ui, scheme, analysis, state, math, actions);
    render_stationary_card(ui, scheme, analysis, state, math, actions);
    render_multivariable_card(ui, scheme, analysis, math, actions);
    render_limits_card(ui, scheme, analysis, math, actions);
    render_intervals_card(ui, scheme, analysis, math, actions);
    render_additional_card(ui, scheme, analysis, math, actions);
    render_provenance_card(ui, scheme, analysis, actions);
}

fn status_label(ui: &mut egui::Ui, text: &str) {
    let response = ui.add(egui::Label::new(egui::RichText::new(text).small().weak()).wrap());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Status, true, text));
}

fn status_ui(ui: &mut egui::Ui, scheme: &ColorScheme, status: &InspectStatus) {
    let colors = status_colors(scheme);
    let (label, color) = match status {
        InspectStatus::Pending => (status.label(), colors.pending),
        InspectStatus::Ready => (status.label(), colors.success),
        InspectStatus::Cancelled => (status.label(), colors.cancelled),
        InspectStatus::Error(_) => (status.label(), colors.error),
    };
    let response = ui
        .add(egui::Label::new(egui::RichText::new(label.as_str()).monospace().color(color)).wrap());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::accesskit::Role::Status, true, label.clone())
    });
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.clear_value();
        node.set_label(label.as_str());
        node.set_description(label);
    });
}

fn card(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    ui.add_space(10.0);
    egui::Frame::new()
        .fill(color32(scheme.ui.surface))
        .stroke(egui::Stroke::new(1.0, color32(scheme.ui.widget_stroke)))
        .corner_radius(egui::CornerRadius::same(scheme.ui.rounding))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(title).strong().size(15.0));
            });
            ui.add_space(4.0);
            add_contents(ui);
        });
}

fn wrapped_label(ui: &mut egui::Ui, text: &str) {
    ui.add(
        egui::Label::new(text)
            .wrap()
            .show_tooltip_when_elided(false),
    );
}

fn mono_wrapped(ui: &mut egui::Ui, text: &str) {
    ui.add(
        egui::Label::new(egui::RichText::new(text).monospace())
            .wrap()
            .show_tooltip_when_elided(false),
    );
}

fn provenance_label(provenance: Provenance) -> &'static str {
    provenance.label()
}

fn provenance_tag(ui: &mut egui::Ui, provenance: Provenance) {
    ui.label(
        egui::RichText::new(format!("Provenance: {}", provenance_label(provenance)))
            .small()
            .weak(),
    );
}

fn expression_actions(
    ui: &mut egui::Ui,
    label: &str,
    copy_text: String,
    insert_text: String,
    insertable: bool,
    actions: &mut Vec<InspectAction>,
) {
    ui.horizontal_wrapped(|ui| {
        let copy = ui.button("Copy");
        copy.widget_info(|| {
            egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, format!("Copy {label}"))
        });
        if copy
            .on_hover_text(format!("Copy {label} to the clipboard"))
            .clicked()
        {
            actions.push(InspectAction::Copy {
                label: label.to_string(),
                text: copy_text,
            });
        }
        if insertable {
            let insert = ui.button("Insert");
            insert.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::accesskit::Role::Button,
                    true,
                    format!("Insert {label} into input"),
                )
            });
            if insert
                .on_hover_text(format!(
                    "Insert {label} into the input editor without evaluating (input is not auto-evaluated)"
                ))
                .clicked()
            {
                actions.push(InspectAction::Insert(insert_text));
            }
        } else {
            ui.label(
                egui::RichText::new("Insert unavailable: not friendly-parser syntax; copy raw text.")
                    .small()
                    .weak(),
            );
        }
    });
}

fn copy_insert_buttons(
    ui: &mut egui::Ui,
    label: &str,
    copy_text: String,
    insert_text: String,
    actions: &mut Vec<InspectAction>,
) {
    expression_actions(ui, label, copy_text, insert_text, true, actions);
}

fn copy_button(
    ui: &mut egui::Ui,
    label: &str,
    button_label: &str,
    tooltip: &str,
    text: String,
    actions: &mut Vec<InspectAction>,
) {
    let button = ui.button(button_label);
    button.widget_info(|| {
        egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, format!("Copy {label}"))
    });
    if button.on_hover_text(tooltip).clicked() {
        actions.push(InspectAction::Copy {
            label: label.to_string(),
            text,
        });
    }
}

fn render_unavailable_or_error<T>(ui: &mut egui::Ui, section: &Section<T>) -> bool {
    match section {
        Section::Ready(_) => false,
        Section::Unsupported(reason) => {
            ui.add(
                egui::Label::new(egui::RichText::new(format!("Unsupported: {reason}")).weak())
                    .wrap(),
            );
            true
        }
        Section::Error(message) => {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!("Error: {message}"))
                        .color(ui.visuals().error_fg_color),
                )
                .wrap(),
            );
            true
        }
    }
}

fn render_gaps(ui: &mut egui::Ui, gaps: &[String]) {
    if gaps.is_empty() {
        return;
    }
    ui.separator();
    ui.label(egui::RichText::new("Not computed in this view").strong());
    for gap in gaps {
        ui.add(
            egui::Label::new(
                egui::RichText::new(format!("Not computed: {gap}"))
                    .small()
                    .weak(),
            )
            .wrap(),
        );
    }
}

fn friendly_insert(text: &str) -> (String, bool) {
    let friendly = crate::inspect::friendly_expression(text);
    let valid = matches!(
        crate::mathlang::parse(&friendly),
        Ok(crate::mathlang::ast::Calculation::Expression(_))
    );
    (friendly, valid)
}

fn render_overview_card(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: &InspectAnalysis,
    math: &mut InspectMath<'_>,
    actions: &mut Vec<InspectAction>,
) {
    card(ui, scheme, "Overview", |ui| {
        if let Some(overview) = section_ready(&analysis.overview) {
            math.line(
                ui,
                &format!("f({}) =", overview.variable),
                &overview.original,
                None,
                "",
            );
            if let Some(simplified) = &overview.simplified {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Simplified form:").strong());
                    math.formula(ui, simplified, None);
                });
            }
            wrapped_label(ui, &format!("Variable: {}", overview.variable));
            wrapped_label(ui, &format!("Backend: {}", overview.backend_name));
            wrapped_label(ui, &format!("Summary: {}", overview.summary));
            if let Some(periodicity) = &overview.periodicity {
                wrapped_label(ui, &format!("Periodicity: {periodicity}"));
            }
            if let Some(domain) = &overview.domain {
                wrapped_label(ui, &format!("Domain: {domain}"));
            }
            for assumption in &overview.assumptions {
                wrapped_label(ui, &format!("Assumption: {assumption}"));
            }
            ui.add(
                egui::Label::new(
                    egui::RichText::new("Structure/family/parity are read from the parsed input; symbolic forms and analysis come from the backend.")
                        .small()
                        .weak(),
                )
                .wrap(),
            );
            provenance_tag(ui, Provenance::Structural);
        } else {
            let _ = render_unavailable_or_error(ui, &analysis.overview);
        }
        copy_insert_buttons(
            ui,
            "original expression",
            analysis.expression.clone(),
            analysis.expression.clone(),
            actions,
        );
    });
}

fn section_ready<T>(section: &Section<T>) -> Option<&T> {
    match section {
        Section::Ready(value) => Some(value),
        _ => None,
    }
}

fn render_forms_card(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: &InspectAnalysis,
    math: &mut InspectMath<'_>,
    actions: &mut Vec<InspectAction>,
) {
    card(ui, scheme, "Alternative and simplified forms", |ui| {
        if render_unavailable_or_error(ui, &analysis.forms) {
            return;
        }
        let Some(forms) = section_ready(&analysis.forms) else {
            return;
        };
        wrapped_label(ui, "Original form (always preserved):");
        math.formula(ui, &forms.original, None);
        copy_insert_buttons(
            ui,
            "original form",
            forms.original.clone(),
            forms.original.clone(),
            actions,
        );
        if forms.forms.is_empty() {
            wrapped_label(
                ui,
                "No distinct simplified or equivalent forms were returned for this expression.",
            );
            return;
        }
        for form in &forms.forms {
            ui.separator();
            form_ui(ui, form, &forms.original, math, actions);
        }
        if let Some(caveat) = &forms.caveat {
            ui.separator();
            ui.add(
                egui::Label::new(egui::RichText::new(format!("Caveat: {caveat}")).small()).wrap(),
            );
        }
    });
}

fn form_ui(
    ui: &mut egui::Ui,
    form: &FormEntry,
    original: &str,
    math: &mut InspectMath<'_>,
    actions: &mut Vec<InspectAction>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(form.label.as_str()).strong());
        if form.status == FormStatus::Ready && form.preferred {
            ui.label(egui::RichText::new("Preferred output").small().weak());
        }
        provenance_tag(ui, form.provenance);
    });
    match form.status {
        FormStatus::Ready => {
            let hint = form.friendly_expression.as_str();
            math.formula(
                ui,
                &form.expression,
                if hint.trim().is_empty() {
                    None
                } else {
                    Some(hint)
                },
            );
            if let Some(caveat) = &form.caveat {
                wrapped_label(ui, &format!("Caveat: {caveat}"));
            }
            if let Some(reason) = &form.reason {
                wrapped_label(ui, &format!("Note: {reason}"));
            }
            if form.kind == "simplified" && form.expression.trim() == original.trim() {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(
                            "The backend returned the original expression as already simplified.",
                        )
                        .small()
                        .weak(),
                    )
                    .wrap(),
                );
            }
            expression_actions(
                ui,
                &form.label,
                form.expression.clone(),
                insert_text_for_form(form),
                form.friendly_valid,
                actions,
            );
        }
        FormStatus::Unsupported => {
            let reason = form
                .reason
                .as_deref()
                .unwrap_or("The backend did not provide this form.");
            wrapped_label(ui, &format!("Unsupported: {reason}"));
        }
        FormStatus::Error => {
            let reason = form
                .reason
                .as_deref()
                .unwrap_or("The backend failed to compute this form.");
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!("Error: {reason}"))
                        .color(ui.visuals().error_fg_color),
                )
                .wrap(),
            );
        }
    }
}

fn plot_summary_text(analysis: &InspectAnalysis) -> String {
    format!(
        "f({}) = {} on [{}, {}]",
        analysis.variable,
        analysis.expression,
        crate::mathlang::format_number(analysis.range[0]),
        crate::mathlang::format_number(analysis.range[1])
    )
}

fn plot_view_interacted(ui: &egui::Ui, outcome: &super::plot_window::SharedPlotOutcome) -> bool {
    outcome.dragged
        || outcome.drag_stopped
        || (outcome.contains_pointer
            && ui.input(|input| {
                input.zoom_delta() != 1.0
                    || input.smooth_scroll_delta() != egui::Vec2::ZERO
                    || input.pointer.any_down()
            }))
}

fn reset_plot_view(view: &mut PlotView, data: &PlotData) {
    view.auto_fit = true;
    view.bounds = PlotBounds::from_data(data).or(view.bounds);
}

fn set_auto_fit(view: &mut PlotView, data: &PlotData, auto_fit: bool) {
    view.auto_fit = auto_fit;
    if auto_fit {
        if let Some(bounds) = PlotBounds::from_data(data) {
            view.bounds = Some(bounds);
        }
    }
}

fn toggle_plot_button(ui: &mut egui::Ui, label: &str, active: bool, tooltip: &str) -> bool {
    let clicked = ui
        .add(egui::Button::new(label).selected(active))
        .on_hover_text(format!(
            "{tooltip} (currently {})",
            if active { "on" } else { "off" }
        ))
        .clicked();
    ui.label(if active { "On" } else { "Off" });
    clicked
}

fn render_plot_controls(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: &InspectAnalysis,
    plot: &PlotSection,
    controls: &mut PlotControls<'_>,
    actions: &mut Vec<PlotControlAction>,
) {
    ui.add_space(2.0);
    inspect_section_frame(ui, scheme, |ui| {
        ui.label(egui::RichText::new(format!("Plot variable: {}", analysis.variable)).strong());
        if let Some(error) = controls.range_error.as_ref() {
            let message = error.message();
            let response = ui.label(
                egui::RichText::new(message.as_str())
                    .small()
                    .color(ui.visuals().error_fg_color),
            );
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::accesskit::Role::Status, true, message.clone())
            });
        }
        let error_color = ui.visuals().error_fg_color;
        let lower_bad = controls
            .range_error
            .as_ref()
            .and_then(InspectRangeError::field)
            == Some(InspectRangeField::Lower);
        let upper_bad = controls
            .range_error
            .as_ref()
            .and_then(InspectRangeError::field)
            == Some(InspectRangeField::Upper);
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{} range", analysis.variable));
            let lower_frame = if lower_bad {
                egui::Frame::new()
                    .stroke(egui::Stroke::new(1.5, error_color))
                    .inner_margin(egui::Margin::same(1))
            } else {
                egui::Frame::NONE
            };
            lower_frame
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(controls.lower_text)
                            .id_salt("inspect_range_lower")
                            .desired_width(72.0)
                            .hint_text("lower"),
                    )
                    .accessible_name(format!("Inspect plot {} lower bound", analysis.variable))
                })
                .inner
                .on_hover_text("Lower numeric plot bound (exclusive of the upper bound)");
            ui.label("to");
            let upper_frame = if upper_bad {
                egui::Frame::new()
                    .stroke(egui::Stroke::new(1.5, error_color))
                    .inner_margin(egui::Margin::same(1))
            } else {
                egui::Frame::NONE
            };
            upper_frame
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(controls.upper_text)
                            .id_salt("inspect_range_upper")
                            .desired_width(72.0)
                            .hint_text("upper"),
                    )
                    .accessible_name(format!("Inspect plot {} upper bound", analysis.variable))
                })
                .inner
                .on_hover_text("Upper numeric plot bound (must exceed the lower bound)");
            if ui
                .button("Reset range")
                .on_hover_text("Restore the inspected range bounds")
                .clicked()
            {
                *controls.lower_text = crate::mathlang::format_number(analysis.range[0]);
                *controls.upper_text = crate::mathlang::format_number(analysis.range[1]);
                *controls.range_error = None;
            }
            if ui
                .button("Update range")
                .on_hover_text("Re-run Inspect once with this plot range and the series controls")
                .clicked()
            {
                actions.push(PlotControlAction::UpdateRange);
            }
        });
    });

    ui.add_space(8.0);
    inspect_section_frame(ui, scheme, |ui| {
        ui.label(egui::RichText::new("View").strong());
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Reset view")
                .on_hover_text("Reset zoom and pan to the plotted bounds")
                .clicked()
            {
                reset_plot_view(controls.view, &plot.data);
            }
            let auto_fit = controls.view.auto_fit;
            if toggle_plot_button(
                ui,
                "Auto-fit",
                auto_fit,
                "Fit the view to the current plot data",
            ) {
                set_auto_fit(controls.view, &plot.data, !auto_fit);
            }
            let equal_aspect = controls.view.equal_aspect;
            if toggle_plot_button(
                ui,
                "Equal aspect",
                equal_aspect,
                "Use equal x and y scaling",
            ) {
                controls.view.equal_aspect = !equal_aspect;
            }
            let grid = controls.view.grid;
            if toggle_plot_button(ui, "Grid", grid, "Show or hide the plot grid") {
                controls.view.grid = !grid;
            }
        });
    });

    let series_count = plot.data.series.len();
    controls.series_visible.resize(series_count, true);
    controls.series_visible.truncate(series_count);
    ui.add_space(8.0);
    inspect_section_frame(ui, scheme, |ui| {
        ui.label(egui::RichText::new("Series").strong());
        ui.horizontal_wrapped(|ui| {
            for (index, series) in plot.data.series.iter().enumerate() {
                let label = crate::plot::series_display_label(series, index);
                let mut visible = controls.series_visible[index];
                let response = ui
                    .checkbox(&mut visible, label.as_str())
                    .on_hover_text(format!("Show or hide series {label}"));
                if response.changed() {
                    controls.series_visible[index] = visible;
                }
            }
        });
        if series_count > 0 && controls.series_visible.iter().all(|visible| !*visible) {
            ui.label(egui::RichText::new("All series hidden — enable a series to view it.").weak());
        }
    });

    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        if !controls.full_window
            && ui
                .button("Open interactive plot window")
                .on_hover_text("Open or raise the shared interactive plot window for Inspect")
                .clicked()
        {
            actions.push(PlotControlAction::OpenFullPlot);
        }
        if ui
            .button("Copy CSV")
            .on_hover_text("Copy visible sampled finite plot points as CSV")
            .clicked()
        {
            actions.push(PlotControlAction::CopyCsv);
        }
        if ui
            .button("Copy summary")
            .on_hover_text("Copy the inspected expression and plot range")
            .clicked()
        {
            actions.push(PlotControlAction::CopySummary);
        }
    });

    ui.add_space(6.0);
    marker_list_ui(
        ui,
        plot,
        *controls.selected_marker,
        controls.full_window,
        controls.selected_marker,
    );
}

fn render_plot_card(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: &InspectAnalysis,
    state: &mut InspectUiState,
    actions: &mut Vec<InspectAction>,
) {
    card(ui, scheme, "Interactive plot", |ui| {
        if render_unavailable_or_error(ui, &analysis.plot) {
            return;
        }
        let Some(plot) = section_ready(&analysis.plot) else {
            return;
        };
        provenance_tag(ui, plot.provenance);
        let mut control_actions = Vec::new();
        {
            let mut controls = PlotControls {
                view: &mut state.plot_view,
                series_visible: &mut state.plot_series_visible,
                lower_text: &mut state.range_lower_text,
                upper_text: &mut state.range_upper_text,
                selected_marker: &mut state.selected_marker,
                range_error: &mut state.range_error,
                full_window: false,
            };
            render_plot_controls(
                ui,
                scheme,
                analysis,
                plot,
                &mut controls,
                &mut control_actions,
            );
        }
        for action in control_actions {
            match action {
                PlotControlAction::UpdateRange => actions.push(InspectAction::ApplyControls),
                PlotControlAction::CopyCsv => actions.push(InspectAction::Copy {
                    label: "plot CSV".to_string(),
                    text: plot_data_to_csv_visible(&plot.data, &state.plot_series_visible),
                }),
                PlotControlAction::CopySummary => actions.push(InspectAction::Copy {
                    label: "plot summary".to_string(),
                    text: plot_summary_text(analysis),
                }),
                PlotControlAction::OpenFullPlot => actions.push(InspectAction::OpenFullPlot),
            }
        }
        let widget_id = egui::Id::unique("localcas_inspect_plot_inline_widget");
        let canvas_height = (ui.available_width() * 0.62).clamp(180.0, 340.0);
        let outcome = draw_shared_plot_canvas(
            ui,
            scheme,
            SharedPlotCanvas {
                widget_id,
                height: canvas_height,
                var: &analysis.variable,
                data: Some(&plot.data),
                series_visibility: &state.plot_series_visible,
                markers: &plot.markers,
                selected_marker: state.selected_marker,
                view: state.plot_view,
                hide_curves: false,
            },
        );
        ui.label(egui::RichText::new(format!("Hover: {}", outcome.hover_readout)).monospace());
        if outcome.double_clicked {
            reset_plot_view(&mut state.plot_view, &plot.data);
        } else if plot_view_interacted(ui, &outcome) {
            if let Some(bounds) = outcome.bounds {
                state.plot_view.bounds = Some(bounds);
                state.plot_view.auto_fit = false;
            }
        } else if state.plot_view.auto_fit {
            if let Some(bounds) = outcome.bounds {
                state.plot_view.bounds = Some(bounds);
            }
        }
        if let Some(index) = outcome.clicked_marker {
            state.selected_marker = if state.selected_marker == Some(index) {
                None
            } else {
                Some(index)
            };
        }
        if let Some(index) = state.selected_marker {
            if let Some(marker) = plot.markers.get(index) {
                wrapped_label(
                    ui,
                    &format!(
                        "Selected marker: {} — {}",
                        marker.accessible_label(),
                        marker.detail
                    ),
                );
            }
        }
    });
}

fn marker_glyph_legend(marker: &PlotMarker) -> String {
    format!("{} {}", marker.kind.glyph(), marker.kind.label())
}

fn marker_list_ui(
    ui: &mut egui::Ui,
    plot: &PlotSection,
    selected: Option<usize>,
    full_window: bool,
    selected_slot: &mut Option<usize>,
) {
    if plot.markers.is_empty() {
        ui.add(
            egui::Label::new(
                egui::RichText::new(
                    "No numeric roots, extrema, inflections, or asymptotes to annotate in this range.",
                )
                .small()
                .weak(),
            )
            .wrap(),
        );
        return;
    }
    ui.label(egui::RichText::new("Plot markers (shape + label, not color alone)").strong());
    for (index, marker) in plot.markers.iter().enumerate() {
        let is_selected = selected == Some(index);
        let label = format!(
            "{}  {} — {}",
            marker.kind.glyph(),
            marker_glyph_legend(marker),
            marker.label
        );
        let detail = format!("{} · {}", marker.accessible_label(), marker.detail);
        let response = ui.add(egui::Button::new(label).selected(is_selected));
        accessible_row_info(
            ui,
            &response,
            egui::accesskit::Role::Button,
            format!("{} {}", marker.accessible_label(), marker.label),
            detail.clone(),
            Some(is_selected),
        );
        let response = response.on_hover_text(detail);
        if response.clicked() {
            *selected_slot = if *selected_slot == Some(index) {
                None
            } else {
                Some(index)
            };
        }
        if is_selected || full_window {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!("  {}", marker.detail))
                        .small()
                        .weak(),
                )
                .wrap(),
            );
        }
    }
}

fn marker_index_for(analysis: &InspectAnalysis, kind: MarkerKind, x: Option<f64>) -> Option<usize> {
    let Section::Ready(plot) = &analysis.plot else {
        return None;
    };
    let x = x?;
    plot.markers.iter().position(|marker| {
        marker.kind == kind && marker.x.is_some_and(|existing| (existing - x).abs() < 1e-6)
    })
}

fn linked_marker_control(
    ui: &mut egui::Ui,
    label: &str,
    marker_index: Option<usize>,
    selected: Option<usize>,
    actions: &mut Vec<InspectAction>,
) {
    let Some(index) = marker_index else {
        return;
    };
    let is_selected = selected == Some(index);
    let label = if is_selected {
        format!("Selected plot marker ({label})")
    } else {
        format!("Select plot marker ({label})")
    };
    let response = ui.add(egui::Button::new(label).selected(is_selected));
    if response.clicked() {
        actions.push(InspectAction::SelectMarker(index));
    }
    if is_selected {
        wrapped_label(ui, "Linked to the selected plot marker.");
    }
}

fn render_derivatives_card(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: &InspectAnalysis,
    state: &InspectUiState,
    math: &mut InspectMath<'_>,
    actions: &mut Vec<InspectAction>,
) {
    card(ui, scheme, "Derivatives, sign chart & concavity", |ui| {
        if render_unavailable_or_error(ui, &analysis.derivatives) {
            return;
        }
        let Some(section) = section_ready(&analysis.derivatives) else {
            return;
        };
        let var = &analysis.variable;
        for derivative in &section.derivatives {
            let label = match derivative.order {
                1 => format!("f'({var})"),
                2 => format!("f''({var})"),
                3 => format!("f'''({var})"),
                _ => "derivative".to_string(),
            };
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(label).strong().monospace());
                provenance_tag(ui, derivative.provenance);
            });
            let hint = derivative.friendly_expression.as_str();
            math.formula(
                ui,
                &derivative.expression,
                if hint.trim().is_empty() {
                    None
                } else {
                    Some(hint)
                },
            );
            if let Some(simplified) = &derivative.simplified {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Simplified:").strong());
                    math.formula(ui, simplified, None);
                });
            }
            expression_actions(
                ui,
                &format!("derivative {}", derivative.order),
                derivative
                    .simplified
                    .clone()
                    .unwrap_or_else(|| derivative.expression.clone()),
                derivative.friendly_expression.clone(),
                derivative.friendly_valid,
                actions,
            );
        }
        if section.monotonicity.is_empty() {
            wrapped_label(ui, "Monotonicity intervals: not returned by the backend.");
        } else {
            ui.separator();
            ui.label(egui::RichText::new("Monotonicity intervals").strong());
            for interval in &section.monotonicity {
                math.interval_line(ui, &interval.lower, &interval.upper, &interval.behavior);
                if let Some(note) = &interval.note {
                    ui.add(egui::Label::new(egui::RichText::new(note).small().weak()).wrap());
                }
            }
        }
        if section.concavity.is_empty() {
            wrapped_label(ui, "Concavity intervals: not returned by the backend.");
        } else {
            ui.separator();
            ui.label(egui::RichText::new("Concavity intervals").strong());
            for interval in &section.concavity {
                math.interval_line(ui, &interval.lower, &interval.upper, &interval.behavior);
                if let Some(note) = &interval.note {
                    ui.add(egui::Label::new(egui::RichText::new(note).small().weak()).wrap());
                }
            }
        }
        if !section.inflection_points.is_empty() {
            ui.separator();
            ui.label(egui::RichText::new("Inflection points").strong());
            for point in &section.inflection_points {
                let mut suffix = format!(" — {}", point.classification);
                if let Some(numeric) = point.numeric {
                    suffix.push_str(&format!(" ({var} ≈ {numeric:.6})"));
                }
                math.line(ui, &format!("{var} ="), &point.expression, None, &suffix);
                provenance_tag(ui, point.provenance);
                let marker = marker_index_for(
                    analysis,
                    if point.classification.contains("stationary") {
                        MarkerKind::StationaryInflection
                    } else {
                        MarkerKind::Inflection
                    },
                    point.numeric,
                );
                linked_marker_control(
                    ui,
                    point.expression.as_str(),
                    marker,
                    state.selected_marker,
                    actions,
                );
            }
        }
    });
}

fn render_series_card(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: &InspectAnalysis,
    state: &mut InspectUiState,
    math: &mut InspectMath<'_>,
    actions: &mut Vec<InspectAction>,
) {
    card(ui, scheme, "Taylor / Maclaurin series", |ui| {
        if let Some(error) = &state.series_error {
            let resp = ui.label(
                egui::RichText::new(error.as_str())
                    .small()
                    .color(ui.visuals().error_fg_color),
            );
            resp.widget_info(|| {
                egui::WidgetInfo::labeled(egui::accesskit::Role::Status, true, error.clone())
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Expansion point");
            ui.add(
                egui::TextEdit::singleline(&mut state.taylor_point_text)
                    .id_salt("inspect_series_point")
                    .desired_width(90.0)
                    .hint_text("0"),
            )
            .accessible_name("Inspect series expansion point");
            ui.label("order");
            ui.add(
                egui::TextEdit::singleline(&mut state.taylor_order_text)
                    .id_salt("inspect_series_order")
                    .desired_width(48.0)
                    .hint_text("3"),
            )
            .accessible_name("Inspect series order");
            if ui
                .button("Update series")
                .on_hover_text("Re-run Inspect once with this expansion point and order")
                .clicked()
            {
                actions.push(InspectAction::ApplyControls);
            }
        });
        if render_unavailable_or_error(ui, &analysis.series) {
            return;
        }
        let Some(series) = section_ready(&analysis.series) else {
            return;
        };
        provenance_tag(ui, series.provenance);
        wrapped_label(
            ui,
            &format!(
                "Around {} = {} through degree {} (defaults match taylor: a=0, n=3).",
                analysis.variable, series.point, series.order
            ),
        );
        let series_hint = series.friendly_polynomial.as_str();
        math.formula(
            ui,
            &series.polynomial,
            if series_hint.trim().is_empty() {
                None
            } else {
                Some(series_hint)
            },
        );
        if let Some(note) = &series.remainder_note {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!("Remainder/validity: {note}")).small(),
                )
                .wrap(),
            );
        }
        expression_actions(
            ui,
            "series polynomial",
            series.polynomial.clone(),
            series.friendly_polynomial.clone(),
            series.friendly_valid,
            actions,
        );
    });
}

fn render_roots_card(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: &InspectAnalysis,
    state: &InspectUiState,
    math: &mut InspectMath<'_>,
    actions: &mut Vec<InspectAction>,
) {
    card(ui, scheme, "Roots and zeroes", |ui| {
        if render_unavailable_or_error(ui, &analysis.roots) {
            return;
        }
        let Some(roots) = section_ready(&analysis.roots) else {
            return;
        };
        let var = &analysis.variable;
        ui.label(egui::RichText::new("Real roots (first)").strong());
        if roots.real.is_empty() {
            wrapped_label(ui, "No real roots returned by the backend solver.");
        }
        for root in &roots.real {
            let mut suffix = String::new();
            if let Some(approx) = &root.approximation {
                suffix.push_str(&format!(" ≈ {approx}"));
            }
            if let Some(multiplicity) = root.multiplicity {
                suffix.push_str(&format!(" · multiplicity {multiplicity}"));
            }
            if let Some(interval) = &root.interval {
                suffix.push_str(&format!(" · approx bracket {interval}"));
            }
            math.line(ui, &format!("{var} ="), &root.expression, None, &suffix);
            provenance_tag(ui, root.provenance);
            if root.approximation.is_some() || root.numeric.is_some() {
                ui.label(
                    egui::RichText::new("Approximation/bracket: numeric")
                        .small()
                        .weak(),
                );
            }
            let (friendly, valid) = friendly_insert(&root.expression);
            expression_actions(
                ui,
                &format!("real root {}", root.expression),
                root.expression.clone(),
                friendly,
                valid,
                actions,
            );
            let marker = marker_index_for(analysis, MarkerKind::Root, root.numeric);
            linked_marker_control(ui, &root.expression, marker, state.selected_marker, actions);
        }
        ui.separator();
        ui.label(egui::RichText::new("Complex roots").strong());
        if roots.complex.is_empty() {
            wrapped_label(ui, "No complex roots returned by the backend solver.");
        }
        for root in &roots.complex {
            let mut suffix = String::new();
            if let Some(approx) = &root.approximation {
                suffix.push_str(&format!(" ≈ {approx}"));
            }
            if let Some(multiplicity) = root.multiplicity {
                suffix.push_str(&format!(" · multiplicity {multiplicity}"));
            }
            math.line(ui, &format!("{var} ="), &root.expression, None, &suffix);
            provenance_tag(ui, root.provenance);
            if root.approximation.is_some() || root.numeric.is_some() {
                ui.label(egui::RichText::new("Approximation: numeric").small().weak());
            }
            let (friendly, valid) = friendly_insert(&root.expression);
            expression_actions(
                ui,
                &format!("complex root {}", root.expression),
                root.expression.clone(),
                friendly,
                valid,
                actions,
            );
        }
        if !roots.sign_changes.is_empty() {
            ui.separator();
            ui.label(egui::RichText::new("Sign changes").strong());
            for change in &roots.sign_changes {
                wrapped_label(ui, change);
            }
        }
        if let Some(note) = &roots.note {
            wrapped_label(ui, note);
        }
        ui.horizontal_wrapped(|ui| {
            copy_button(
                ui,
                "roots",
                "Copy roots",
                "Copy root list",
                roots.text(&analysis.variable),
                actions,
            );
            copy_button(
                ui,
                "roots CSV",
                "Copy CSV",
                "Copy roots as CSV",
                roots_csv(roots, &analysis.variable),
                actions,
            );
        });
    });
}

impl crate::inspect::RootsSection {
    fn text(&self, var: &str) -> String {
        let mut out = String::new();
        for (kind, roots) in [("real", &self.real), ("complex", &self.complex)] {
            for root in roots {
                out.push_str(&format!("{kind} {var} = {}", root.expression));
                if let Some(approx) = &root.approximation {
                    out.push_str(&format!(" ≈ {approx}"));
                }
                if let Some(multiplicity) = root.multiplicity {
                    out.push_str(&format!(" (multiplicity {multiplicity})"));
                }
                if let Some(interval) = &root.interval {
                    out.push_str(&format!(" bracket {interval}"));
                }
                out.push('\n');
            }
        }
        for change in &self.sign_changes {
            out.push_str(&format!("sign change: {change}\n"));
        }
        out
    }
}

fn render_stationary_card(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: &InspectAnalysis,
    state: &InspectUiState,
    math: &mut InspectMath<'_>,
    actions: &mut Vec<InspectAction>,
) {
    card(ui, scheme, "Stationary points and extrema", |ui| {
        if render_unavailable_or_error(ui, &analysis.stationary) {
            return;
        }
        let Some(section) = section_ready(&analysis.stationary) else {
            return;
        };
        let var = &analysis.variable;
        if section.points.is_empty() {
            if let Some(note) = &section.note {
                wrapped_label(ui, note);
            } else {
                wrapped_label(ui, "No stationary points returned by the backend.");
            }
        }
        for point in &section.points {
            let mut suffix = format!(" — {}", point.classification);
            if let Some(x) = point.x_numeric {
                suffix.push_str(&format!(" ({var} ≈ {x:.6})"));
            }
            math.line(ui, &format!("{var} ="), &point.x, None, &suffix);
            provenance_tag(ui, point.provenance);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(format!("f({var}) ="))
                        .strong()
                        .monospace(),
                );
                math.formula(ui, &point.y, None);
                if let Some(y) = point.y_numeric {
                    ui.label(format!("(≈ {y:.6})"));
                }
                if let Some(second) = &point.second_derivative {
                    ui.label(
                        egui::RichText::new(format!("· f''({var}) ="))
                            .strong()
                            .monospace(),
                    );
                    math.formula(ui, second, None);
                }
            });
            if let Some(note) = &point.note {
                wrapped_label(ui, note);
            }
            let (friendly, valid) = friendly_insert(&point.x);
            expression_actions(
                ui,
                &format!("stationary {var} = {}", point.x),
                point.x.clone(),
                friendly,
                valid,
                actions,
            );
            let kind = if point.classification.contains("minimum") {
                MarkerKind::Minimum
            } else if point.classification.contains("maximum") {
                MarkerKind::Maximum
            } else if point.classification.contains("stationary inflection") {
                MarkerKind::StationaryInflection
            } else if point.classification.contains("saddle") {
                MarkerKind::Saddle
            } else {
                MarkerKind::CriticalPoint
            };
            let marker = marker_index_for(analysis, kind, point.x_numeric);
            linked_marker_control(ui, &point.x, marker, state.selected_marker, actions);
        }
        if !section.points.is_empty() {
            ui.horizontal_wrapped(|ui| {
                copy_button(
                    ui,
                    "stationary-point table",
                    "Copy table",
                    "Copy stationary points as CSV",
                    stationary_csv(&section.points, var),
                    actions,
                );
            });
        }
    });
}

fn render_multivariable_card(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: &InspectAnalysis,
    math: &mut InspectMath<'_>,
    actions: &mut Vec<InspectAction>,
) {
    card(ui, scheme, "Multivariable analysis", |ui| {
        if render_unavailable_or_error(ui, &analysis.multivariable) {
            return;
        }
        let Some(section) = section_ready(&analysis.multivariable) else {
            return;
        };
        provenance_tag(ui, section.provenance);
        wrapped_label(ui, &format!("Variables: {}", section.variables.join(", ")));
        for (label, entries) in [
            ("Gradient", &section.gradient),
            ("Hessian", &section.hessian),
            ("Hessian eigenvalues", &section.eigenvalues),
        ] {
            math.list_line(ui, label, entries);
        }
        wrapped_label(ui, &format!("Classification: {}", section.classification));
        if let Some(note) = &section.note {
            wrapped_label(ui, note);
        }
        let mut text = String::new();
        text.push_str(&format!("variables: {}\n", section.variables.join(", ")));
        text.push_str(&format!("gradient: {}\n", section.gradient.join(", ")));
        text.push_str(&format!("hessian: {}\n", section.hessian.join(", ")));
        text.push_str(&format!(
            "eigenvalues: {}\n",
            section.eigenvalues.join(", ")
        ));
        text.push_str(&format!("classification: {}\n", section.classification));
        copy_button(
            ui,
            "multivariable table",
            "Copy table",
            "Copy multivariable gradient/Hessian classification text",
            text,
            actions,
        );
    });
}

fn render_limits_card(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: &InspectAnalysis,
    math: &mut InspectMath<'_>,
    actions: &mut Vec<InspectAction>,
) {
    card(ui, scheme, "Domain, limits & asymptotes", |ui| {
        if render_unavailable_or_error(ui, &analysis.limits) {
            return;
        }
        let Some(section) = section_ready(&analysis.limits) else {
            return;
        };
        provenance_tag(ui, section.provenance);
        let var = &analysis.variable;
        if let Some(domain) = &section.domain {
            wrapped_label(ui, &format!("Domain: {domain}"));
        } else {
            wrapped_label(ui, "Domain: not computed separately by the backend.");
        }
        if let Some(continuity) = &section.continuity {
            wrapped_label(ui, &format!("Continuity: {continuity}"));
        } else {
            wrapped_label(ui, "Continuity: not computed by the backend.");
        }
        if let Some(differentiability) = &section.differentiability {
            wrapped_label(ui, &format!("Differentiability: {differentiability}"));
        } else {
            wrapped_label(ui, "Differentiability: not computed by the backend.");
        }
        if let Some(range_note) = &section.range_note {
            wrapped_label(ui, &format!("Range/finiteness: {range_note}"));
        } else {
            wrapped_label(ui, "Range/finiteness: not computed by the backend.");
        }
        if !section.limits.is_empty() {
            ui.separator();
            ui.label(egui::RichText::new("Limits").strong());
            for limit in &section.limits {
                let target = if limit.direction.is_empty() {
                    limit.target.clone()
                } else {
                    format!("{}^{}", limit.target, limit.direction)
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new(format!("{var} ->"))
                            .strong()
                            .monospace(),
                    );
                    math.formula(ui, &target, None);
                    ui.label(":");
                    math.formula(ui, &limit.value, None);
                    ui.label(format!("({})", limit.kind));
                });
            }
        } else {
            wrapped_label(ui, "Limits: not returned by the backend.");
        }
        if !section.asymptotes.is_empty() {
            ui.separator();
            ui.label(egui::RichText::new("Asymptotes & singularities").strong());
            for asymptote in &section.asymptotes {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new(format!("{} asymptote:", asymptote.kind)).strong(),
                    );
                    math.formula(ui, &asymptote.location, None);
                    ui.label(format!("— {}", asymptote.detail));
                });
            }
        }
        ui.add(
            egui::Label::new(
                egui::RichText::new(
                    "Only finite limits become horizontal asymptotes; non-convergent or unevaluated limits are reported as limits, not asymptotes. One-sided limits at denominator roots show endpoint/jump behavior.",
                )
                .small()
                .weak(),
            )
            .wrap(),
        );
        render_gaps(ui, &section.gaps);
        let summary = section.text(&analysis.variable);
        if !summary.is_empty() {
            copy_button(
                ui,
                "limits and asymptotes",
                "Copy limits",
                "Copy limits and asymptotes",
                summary,
                actions,
            );
        }
    });
}

impl crate::inspect::LimitsSection {
    fn text(&self, var: &str) -> String {
        let mut out = String::new();
        if let Some(domain) = &self.domain {
            out.push_str(&format!("domain: {domain}\n"));
        }
        for limit in &self.limits {
            out.push_str(&format!(
                "lim {var} -> {}{} = {} ({})\n",
                limit.target, limit.direction, limit.value, limit.kind
            ));
        }
        for asymptote in &self.asymptotes {
            out.push_str(&format!(
                "{} asymptote: {} ({})\n",
                asymptote.kind, asymptote.location, asymptote.detail
            ));
        }
        out
    }
}

fn render_intervals_card(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: &InspectAnalysis,
    math: &mut InspectMath<'_>,
    actions: &mut Vec<InspectAction>,
) {
    card(ui, scheme, "Monotonicity, symmetry & periodicity", |ui| {
        if render_unavailable_or_error(ui, &analysis.intervals) {
            return;
        }
        let Some(section) = section_ready(&analysis.intervals) else {
            return;
        };
        if section.monotonicity.is_empty() && section.concavity.is_empty() {
            wrapped_label(ui, "Monotonicity/concavity: not returned by the backend.");
        }
        for (label, entries) in [
            ("Monotonicity", &section.monotonicity),
            ("Concavity", &section.concavity),
        ] {
            if !entries.is_empty() {
                ui.label(egui::RichText::new(label).strong());
                for interval in entries {
                    math.interval_line(ui, &interval.lower, &interval.upper, &interval.behavior);
                }
            }
        }
        if section.symmetry.is_empty() {
            wrapped_label(ui, "Symmetry/parity: not computed by the backend.");
        } else {
            wrapped_label(
                ui,
                &format!("Symmetry/parity: {}", section.symmetry.join(", ")),
            );
        }
        if let Some(periodicity) = &section.periodicity {
            wrapped_label(ui, &format!("Periodicity: {periodicity}"));
        } else {
            wrapped_label(
                ui,
                "Periodicity: not detected or not returned by the backend.",
            );
        }
        provenance_tag(ui, section.provenance);
        let mut text = String::new();
        for (label, entries) in [
            ("monotonicity", &section.monotonicity),
            ("concavity", &section.concavity),
        ] {
            for interval in entries {
                text.push_str(&format!(
                    "{label} ({}, {}): {}\n",
                    interval.lower, interval.upper, interval.behavior
                ));
            }
        }
        text.push_str(&format!("symmetry: {}\n", section.symmetry.join(", ")));
        if let Some(periodicity) = &section.periodicity {
            text.push_str(&format!("periodicity: {periodicity}\n"));
        }
        copy_button(
            ui,
            "interval summary",
            "Copy intervals",
            "Copy monotonicity, concavity, symmetry, and periodicity text",
            text,
            actions,
        );
    });
}

fn render_additional_card(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: &InspectAnalysis,
    math: &mut InspectMath<'_>,
    actions: &mut Vec<InspectAction>,
) {
    card(ui, scheme, "Additional useful analysis", |ui| {
        if render_unavailable_or_error(ui, &analysis.additional) {
            return;
        }
        let Some(section) = section_ready(&analysis.additional) else {
            return;
        };
        if let Some(poly) = &section.polynomial {
            ui.label(egui::RichText::new("Polynomial / rational anatomy").strong());
            provenance_tag(ui, section.symbolic_provenance);
            wrapped_label(ui, &format!("Kind: {}", poly.kind));
            if let Some(degree) = poly.degree {
                wrapped_label(ui, &format!("Degree: {degree}"));
            }
            if let Some(leading) = &poly.leading {
                math.inline(ui, "Leading coefficient:", leading, None, "");
            }
            if let Some(numerator) = &poly.numerator {
                math.inline(ui, "Numerator:", numerator, None, "");
            }
            if let Some(denominator) = &poly.denominator {
                math.inline(ui, "Denominator:", denominator, None, "");
            }
            if let Some(factorization) = &poly.factorization {
                math.inline(ui, "Factorization:", factorization, None, "");
            }
            math.list_line(ui, "Intercepts", &poly.intercepts);
            math.list_line(ui, "Fixed points", &poly.fixed_points);
            math.list_line(ui, "Removable holes", &poly.removable_holes);
        }
        if !section.notable_values.is_empty() {
            ui.separator();
            ui.label(egui::RichText::new("Notable values table").strong());
            provenance_tag(ui, section.notable_values_provenance);
            for row in &section.notable_values {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new(format!("{} =", analysis.variable))
                            .strong()
                            .monospace(),
                    );
                    math.formula(ui, &row.x, None);
                    ui.label(egui::RichText::new("· f =").strong().monospace());
                    math.formula(ui, &row.f, None);
                    ui.label(egui::RichText::new("· f' =").strong().monospace());
                    math.formula(ui, &row.f1, None);
                    ui.label(egui::RichText::new("· f'' =").strong().monospace());
                    math.formula(ui, &row.f2, None);
                });
            }
            copy_button(
                ui,
                "notable values CSV",
                "Copy notable values CSV",
                "Copy notable-values table as CSV",
                notable_values_csv(&section.notable_values, &analysis.variable),
                actions,
            );
        }
        for (label, value, insertable) in [
            ("Antiderivative", &section.antiderivative, true),
            ("Definite integral", &section.definite_integral, false),
            ("Curvature", &section.curvature, false),
            ("Arc length", &section.arc_length, false),
        ] {
            if let Some(value) = value {
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(label).strong());
                    provenance_tag(
                        ui,
                        if matches!(label, "Antiderivative" | "Curvature") {
                            section.symbolic_provenance
                        } else {
                            section.integral_provenance
                        },
                    );
                });
                math.value_line(ui, value);
                let plain = if value.starts_with("k(") {
                    value
                        .split_once(" = ")
                        .map(|(_, expression)| expression)
                        .unwrap_or(value.as_str())
                } else {
                    value.as_str()
                };
                let (friendly, valid) = friendly_insert(plain);
                expression_actions(
                    ui,
                    label,
                    value.clone(),
                    friendly,
                    insertable && valid,
                    actions,
                );
            }
        }
        if section.polynomial.is_none() {
            math.list_line(ui, "Fixed points", &section.fixed_points);
            math.list_line(ui, "Removable holes", &section.removable_holes);
        }
        render_gaps(ui, &section.gaps);
    });
}

fn render_provenance_card(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: &InspectAnalysis,
    actions: &mut Vec<InspectAction>,
) {
    card(ui, scheme, "CAS provenance, assumptions & warnings", |ui| {
        if render_unavailable_or_error(ui, &analysis.provenance) {
            return;
        }
        let Some(section) = section_ready(&analysis.provenance) else {
            return;
        };
        wrapped_label(
            ui,
            &format!(
                "Overall provenance: {} · Backend: {}",
                provenance_label(section.overall),
                section.backend_name
            ),
        );
        ui.separator();
        ui.label(egui::RichText::new("Per-result provenance").strong());
        for result in &section.results {
            let mut line = format!("{}: {}", result.result, provenance_label(result.provenance));
            if let Some(detail) = &result.detail {
                line.push_str(&format!(" — {detail}"));
            }
            wrapped_label(ui, &line);
        }
        for assumption in &section.assumptions {
            wrapped_label(ui, &format!("Assumption: {assumption}"));
        }
        for warning in &section.warnings {
            wrapped_label(ui, &format!("Warning: {warning}"));
        }
        for (section_name, reason) in &section.unsupported {
            wrapped_label(ui, &format!("Unsupported ({section_name}): {reason}"));
        }
        copy_button(
            ui,
            "provenance",
            "Copy provenance",
            "Copy assumptions, per-result provenance, warnings, and unsupported reasons",
            provenance_text(section),
            actions,
        );
    });
}

fn provenance_text(section: &crate::inspect::ProvenanceSection) -> String {
    let mut text = format!(
        "backend: {}\noverall provenance: {}\n",
        section.backend_name,
        provenance_label(section.overall)
    );
    for result in &section.results {
        text.push_str(&format!(
            "result: {}: {}",
            result.result,
            provenance_label(result.provenance)
        ));
        if let Some(detail) = &result.detail {
            text.push_str(&format!(" — {detail}"));
        }
        text.push('\n');
    }
    for assumption in &section.assumptions {
        text.push_str(&format!("assumption: {assumption}\n"));
    }
    for warning in &section.warnings {
        text.push_str(&format!("warning: {warning}\n"));
    }
    for (section_name, reason) in &section.unsupported {
        text.push_str(&format!("unsupported {section_name}: {reason}\n"));
    }
    text
}

#[cfg(test)]
#[path = "inspect_integration_tests.rs"]
mod tests;
