//! Inspect view rendering: output-first overview, themed analysis cards,
//! interactive `egui_plot` graph with non-color markers, keyboard-accessible
//! actions, and a separate interactive plot window.

use egui_plot::{AxisHints, HLine, LineStyle, MarkerShape, Plot, Points, Text, VLine};

use crate::inspect::{
    insert_text_for_form, notable_values_csv, roots_csv, stationary_csv, FormEntry,
    InspectAnalysis, InspectStatus, MarkerKind, PlotMarker, PlotSection, Section,
};
use crate::plot::plot_data_to_csv;

use super::inspect_integration::InspectUiState;
use super::plot_window::curve_color;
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
        let mut window_open = true;
        let mut actions = Vec::new();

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
                    &mut actions,
                );
            });
        self.inspect.analysis = stored_analysis;
        if !window_open {
            actions.push(InspectAction::Close);
        }
        // Deduplicate Close actions from the window X and header button.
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
        let title = format!(
            "Inspect plot — f({}) = {}",
            analysis.variable, analysis.expression
        );
        let viewport_id = egui::ViewportId::from_hash_of("localcas_inspect_plot_window");
        let widget_id = egui::Id::unique("localcas_inspect_plot_full_widget");
        let selected = self.inspect.selected_marker;
        let mut close_plot = false;
        let mut copy_csv = false;
        let mut copy_summary = false;
        let mut select_marker = None;
        ctx.show_viewport_immediate(
            viewport_id,
            egui::ViewportBuilder::default()
                .with_title(title)
                .with_app_id("localcas-inspect-plot")
                .with_inner_size([900.0, 640.0])
                .with_min_inner_size([260.0, 240.0])
                .with_resizable(true),
            |ui, _class| {
                if ui.input(|input| input.viewport().close_requested()) {
                    close_plot = true;
                    return;
                }
                super::scheme::apply_visuals(ui.ctx(), scheme);
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::new()
                            .fill(color32(scheme.ui.background))
                            .inner_margin(egui::Margin::same(8)),
                    )
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "f({}) = {}",
                                    analysis.variable, analysis.expression
                                ))
                                .monospace()
                                .strong(),
                            );
                            if ui
                                .button("Close plot window")
                                .on_hover_text("Close this Inspect plot window")
                                .clicked()
                            {
                                close_plot = true;
                            }
                            if ui
                                .button("Copy CSV")
                                .on_hover_text("Copy visible sampled plot points as CSV")
                                .clicked()
                            {
                                copy_csv = true;
                            }
                            if ui
                                .button("Copy summary")
                                .on_hover_text("Copy the inspected expression and plot range")
                                .clicked()
                            {
                                copy_summary = true;
                            }
                        });
                        ui.separator();
                        draw_inspect_plot(
                            ui,
                            scheme,
                            plot,
                            widget_id,
                            selected,
                            (ui.available_height() - 96.0).max(180.0),
                            &analysis.variable,
                        );
                        if let Some(index) = selected {
                            if let Some(marker) = plot.markers.get(index) {
                                ui.add(
                                    egui::Label::new(format!(
                                        "Selected marker: {} — {}",
                                        marker.accessible_label(),
                                        marker.detail
                                    ))
                                    .wrap(),
                                );
                            }
                        }
                        ui.separator();
                        marker_list_ui(ui, scheme, plot, selected, true, &mut |action| {
                            if let InspectAction::SelectMarker(index) = action {
                                select_marker = Some(index);
                            }
                        });
                    });
            },
        );
        let csv = plot_data_to_csv(&plot.data);
        let summary = format!(
            "f({}) = {} on [{}, {}]",
            analysis.variable, analysis.expression, analysis.range[0], analysis.range[1]
        );
        self.inspect.analysis = stored_analysis;
        if close_plot {
            self.inspect.full_plot_open = false;
        }
        if copy_csv {
            self.inspect_copy(ctx, "plot CSV", csv);
        }
        if copy_summary {
            self.inspect_copy(ctx, "plot summary", summary);
        }
        if let Some(index) = select_marker {
            self.inspect.selected_marker = if self.inspect.selected_marker == Some(index) {
                None
            } else {
                Some(index)
            };
        }
    }
}

fn render_inspect_content(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: Option<&InspectAnalysis>,
    state: &mut InspectUiState,
    confirmation: Option<&str>,
    actions: &mut Vec<InspectAction>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.heading("Inspect");
        if let Some(analysis) = analysis {
            ui.label(
                egui::RichText::new(format!(
                    "f({}) = {}",
                    analysis.variable, analysis.expression
                ))
                .monospace()
                .strong(),
            );
            ui.label(egui::RichText::new(format!("Backend: {}", analysis.backend_name)).small());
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
    if let Some(message) = confirmation {
        let response = ui.add(egui::Label::new(egui::RichText::new(message).small().weak()).wrap());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::accesskit::Role::Status, true, message)
        });
    }
    let Some(analysis) = analysis else {
        wrapped_label(ui, "No Inspect target is selected.");
        return;
    };
    status_ui(ui, scheme, &analysis.status);
    if !matches!(analysis.status, InspectStatus::Ready) {
        render_overview_card(ui, scheme, analysis, actions);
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

    render_overview_card(ui, scheme, analysis, actions);
    render_forms_card(ui, scheme, analysis, actions);
    render_plot_card(ui, scheme, analysis, state, actions);
    render_derivatives_card(ui, scheme, analysis, actions);
    render_series_card(ui, scheme, analysis, state, actions);
    render_roots_card(ui, scheme, analysis, actions);
    render_stationary_card(ui, scheme, analysis, actions);
    render_multivariable_card(ui, scheme, analysis, actions);
    render_limits_card(ui, scheme, analysis, actions);
    render_intervals_card(ui, scheme, analysis, actions);
    render_additional_card(ui, scheme, analysis, actions);
    render_provenance_card(ui, scheme, analysis, actions);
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
    ui.add_space(6.0);
    let response = egui::Frame::new()
        .fill(color32(scheme.ui.surface))
        .stroke(egui::Stroke::new(1.0, color32(scheme.ui.widget_stroke)))
        .corner_radius(egui::CornerRadius::same(scheme.ui.rounding))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(title).strong());
            ui.add_space(2.0);
            add_contents(ui);
        });
    let _ = response;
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

fn copy_insert_buttons(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    label: &str,
    copy_text: String,
    insert_text: String,
    actions: &mut Vec<InspectAction>,
) {
    ui.horizontal_wrapped(|ui| {
        let copy = ui.button("Copy");
        copy.widget_info(|| {
            egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, format!("Copy {label}"))
        });
        let copy = copy.on_hover_text(format!("Copy {label} to the clipboard"));
        if copy.clicked() {
            actions.push(InspectAction::Copy {
                label: label.to_string(),
                text: copy_text,
            });
        }
        let insert = ui.button("Insert");
        insert.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::accesskit::Role::Button,
                true,
                format!("Insert {label} into input"),
            )
        });
        let insert = insert.on_hover_text(format!(
            "Insert {label} into the input editor without evaluating (input is not auto-evaluated)"
        ));
        if insert.clicked() {
            actions.push(InspectAction::Insert(insert_text));
        }
        let _ = scheme;
    });
}

fn render_unavailable_or_error<T>(
    ui: &mut egui::Ui,
    section: &Section<T>,
    unsupported: &mut Vec<String>,
) -> bool {
    match section {
        Section::Ready(_) => false,
        Section::Unsupported(reason) => {
            ui.add(
                egui::Label::new(egui::RichText::new(format!("Unsupported: {reason}")).weak())
                    .wrap(),
            );
            unsupported.push(reason.clone());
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

fn render_overview_card(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: &InspectAnalysis,
    actions: &mut Vec<InspectAction>,
) {
    card(ui, scheme, "Overview", |ui| {
        if let Some(overview) = section_ready(&analysis.overview) {
            ui.label(
                egui::RichText::new(format!("f({}) = {}", overview.variable, overview.original))
                    .monospace()
                    .strong(),
            );
            if let Some(simplified) = &overview.simplified {
                wrapped_label(ui, &format!("Simplified form: {simplified}"));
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
        } else {
            let mut sink = Vec::new();
            let _ = render_unavailable_or_error(ui, &analysis.overview, &mut sink);
        }
        copy_insert_buttons(
            ui,
            scheme,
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

fn provenance_label(exact: bool) -> &'static str {
    if exact {
        "exact / symbolic"
    } else {
        "numeric"
    }
}

fn render_forms_card(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: &InspectAnalysis,
    actions: &mut Vec<InspectAction>,
) {
    card(ui, scheme, "Alternative and simplified forms", |ui| {
        let mut unsupported = Vec::new();
        if render_unavailable_or_error(ui, &analysis.forms, &mut unsupported) {
            return;
        }
        let Some(forms) = section_ready(&analysis.forms) else {
            return;
        };
        wrapped_label(ui, "Original form (always preserved):");
        mono_wrapped(ui, &forms.original);
        copy_insert_buttons(
            ui,
            scheme,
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
            form_ui(ui, scheme, form, analysis, actions);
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
    scheme: &ColorScheme,
    form: &FormEntry,
    analysis: &InspectAnalysis,
    actions: &mut Vec<InspectAction>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(form.label.as_str()).strong());
        if form.preferred {
            ui.label(egui::RichText::new("Preferred output").small().weak());
        }
        ui.label(
            egui::RichText::new(provenance_label(matches!(
                analysis.provenance,
                Section::Ready(ref provenance) if provenance.exact
            )))
            .small()
            .weak(),
        );
    });
    mono_wrapped(ui, &form.expression);
    if let Some(caveat) = &form.caveat {
        wrapped_label(ui, &format!("Caveat: {caveat}"));
    }
    if form.kind == "simplified" && form.expression.trim() == analysis.expression.trim() {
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
    copy_insert_buttons(
        ui,
        scheme,
        &form.label,
        form.expression.clone(),
        insert_text_for_form(form),
        actions,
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
        if let Some(error) = &state.range_error {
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
            ui.label(format!("{} range", analysis.variable));
            let error_color = ui.visuals().error_fg_color;
            let lower_bad = state
                .range_error
                .as_deref()
                .is_some_and(|m| m.contains("lower"));
            let lower_frame = if lower_bad {
                egui::Frame::new()
                    .stroke(egui::Stroke::new(1.5, error_color))
                    .inner_margin(egui::Margin::same(1))
            } else {
                egui::Frame::NONE
            };
            let lower = lower_frame
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut state.range_lower_text)
                            .id_salt("inspect_range_lower")
                            .desired_width(72.0)
                            .hint_text("lower"),
                    )
                    .accessible_name(format!("Inspect plot {} lower bound", analysis.variable))
                })
                .inner
                .on_hover_text("Lower numeric plot bound (exclusive of the upper bound)");
            let _ = lower;
            ui.label("to");
            let upper_bad = state
                .range_error
                .as_deref()
                .is_some_and(|m| m.contains("upper"));
            let upper_frame = if upper_bad {
                egui::Frame::new()
                    .stroke(egui::Stroke::new(1.5, error_color))
                    .inner_margin(egui::Margin::same(1))
            } else {
                egui::Frame::NONE
            };
            let upper = upper_frame
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut state.range_upper_text)
                            .id_salt("inspect_range_upper")
                            .desired_width(72.0)
                            .hint_text("upper"),
                    )
                    .accessible_name(format!("Inspect plot {} upper bound", analysis.variable))
                })
                .inner
                .on_hover_text("Upper numeric plot bound (must exceed the lower bound)");
            let _ = upper;
            if ui
                .button("Update range")
                .on_hover_text("Re-run Inspect once with this plot range and the series controls")
                .clicked()
            {
                actions.push(InspectAction::ApplyControls);
            }
        });
        let mut unsupported = Vec::new();
        if render_unavailable_or_error(ui, &analysis.plot, &mut unsupported) {
            return;
        }
        let Some(plot) = section_ready(&analysis.plot) else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Open interactive plot window")
                .on_hover_text("Open or focus the separate interactive Inspect plot window")
                .clicked()
            {
                actions.push(InspectAction::OpenFullPlot);
            }
            if ui
                .button("Copy CSV")
                .on_hover_text("Copy sampled finite plot points as CSV")
                .clicked()
            {
                actions.push(InspectAction::Copy {
                    label: "plot CSV".to_string(),
                    text: plot_data_to_csv(&plot.data),
                });
            }
            if ui
                .button("Copy summary")
                .on_hover_text("Copy the inspected expression and plot range")
                .clicked()
            {
                actions.push(InspectAction::Copy {
                    label: "plot summary".to_string(),
                    text: format!(
                        "f({}) = {} on [{}, {}]",
                        analysis.variable,
                        analysis.expression,
                        analysis.range[0],
                        analysis.range[1]
                    ),
                });
            }
        });
        let widget_id = egui::Id::unique("localcas_inspect_plot_inline_widget");
        let canvas_height = (ui.available_width() * 0.62).clamp(180.0, 340.0);
        draw_inspect_plot(
            ui,
            scheme,
            plot,
            widget_id,
            state.selected_marker,
            canvas_height,
            &analysis.variable,
        );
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
        marker_list_ui(
            ui,
            scheme,
            plot,
            state.selected_marker,
            false,
            &mut |action| {
                if let InspectAction::SelectMarker(index) = action {
                    if state.selected_marker == Some(index) {
                        state.selected_marker = None;
                    } else {
                        state.selected_marker = Some(index);
                    }
                }
            },
        );
    });
}

fn marker_glyph_legend(marker: &PlotMarker) -> String {
    format!("{} {}", marker.kind.glyph(), marker.kind.label())
}

fn marker_list_ui(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    plot: &PlotSection,
    selected: Option<usize>,
    full_window: bool,
    apply: &mut impl FnMut(InspectAction),
) {
    let _ = scheme;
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
            apply(InspectAction::SelectMarker(index));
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

fn draw_inspect_plot(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    plot: &PlotSection,
    widget_id: egui::Id,
    selected_marker: Option<usize>,
    height: f32,
    var: &str,
) {
    let axes_color = color32(scheme.plot.axes);
    let axes_width = scheme.plot.axes_width.max(1) as f32;
    let var_label = var.to_string();
    let data_for_hover = plot.data.clone();
    let marker_for_hover = plot.markers.clone();
    let selected = selected_marker;
    ui.scope(|ui| {
        let visuals = ui.visuals_mut();
        visuals.extreme_bg_color = color32(scheme.plot.background);
        visuals.override_text_color = Some(color32(scheme.plot.axes_label));
        visuals.widgets.noninteractive.bg_stroke =
            egui::Stroke::new(1.0, color32(scheme.plot.axes));
        let x_axis = AxisHints::new_x()
            .label(var_label.clone())
            .tick_label_color(color32(scheme.plot.tick_label));
        let y_axis = AxisHints::new_y()
            .label("y")
            .tick_label_color(color32(scheme.plot.tick_label));
        let plot_widget = Plot::new(("localcas_inspect_plot", widget_id))
            .id(widget_id)
            .height(height)
            .show_background(true)
            .show_axes(true)
            .show_grid(true)
            .grid_color(color32(scheme.plot.grid))
            .cursor_color(axes_color)
            .custom_x_axes(vec![x_axis])
            .custom_y_axes(vec![y_axis])
            .label_formatter(move |position| {
                let point = match position {
                    egui_plot::HoverPosition::NearDataPoint { position, .. }
                    | egui_plot::HoverPosition::Elsewhere { position } => *position,
                };
                let mut text = format!("{} = {:.4}, y = {:.4}", var_label, point.x, point.y);
                if let Some(marker) = marker_for_hover.iter().find(|marker| {
                    marker.x.is_some_and(|x| (x - point.x).abs() < 0.05)
                        && marker.y.is_none_or(|y| (y - point.y).abs() < 0.25)
                }) {
                    text.push_str(&format!(
                        " · {} {}",
                        marker.kind.glyph(),
                        marker.kind.label()
                    ));
                } else {
                    let _ = &data_for_hover;
                }
                Some(text)
            });
        plot_widget.show(ui, |plot_ui| {
            let vertical_axis = VLine::new("y-axis", 0.0)
                .color(axes_color)
                .width(axes_width);
            let horizontal_axis = HLine::new("x-axis", 0.0)
                .color(axes_color)
                .width(axes_width);
            plot_ui.add(vertical_axis);
            plot_ui.add(horizontal_axis);
            for (index, series) in plot.data.series.iter().enumerate() {
                let points: Vec<[f64; 2]> = series
                    .points
                    .iter()
                    .map(|point| [point.x, point.y])
                    .collect();
                let label = crate::plot::series_display_label(series, index);
                plot_ui.line(
                    egui_plot::Line::new(label, points)
                        .color(curve_color(scheme, index))
                        .width(2.0)
                        .id(("localcas_inspect_series", widget_id, index)),
                );
            }
            for (index, marker) in plot.markers.iter().enumerate() {
                let color = curve_color(scheme, index + 1);
                let highlight = selected == Some(index);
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
                            let shape = marker_shape(marker.kind);
                            plot_ui.add(
                                Points::new(
                                    format!("{} {}", marker.kind.glyph(), marker.kind.label()),
                                    vec![[x, y]],
                                )
                                .shape(shape)
                                .radius(if highlight { 8.0 } else { 6.0 })
                                .color(color)
                                .filled(true)
                                .highlight(highlight)
                                .allow_hover(true)
                                .id((
                                    "localcas_inspect_marker",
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
        });
    });
}

fn render_derivatives_card(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: &InspectAnalysis,
    actions: &mut Vec<InspectAction>,
) {
    card(ui, scheme, "Derivatives, sign chart & concavity", |ui| {
        let mut unsupported = Vec::new();
        if render_unavailable_or_error(ui, &analysis.derivatives, &mut unsupported) {
            return;
        }
        let Some(section) = section_ready(&analysis.derivatives) else {
            return;
        };
        for derivative in &section.derivatives {
            let label = match derivative.order {
                1 => "f'(x)",
                2 => "f''(x)",
                3 => "f'''(x)",
                _ => "derivative",
            };
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(label).strong().monospace());
                mono_wrapped(ui, &derivative.expression);
            });
            if let Some(simplified) = &derivative.simplified {
                wrapped_label(ui, &format!("Simplified: {simplified}"));
            }
            copy_insert_buttons(
                ui,
                scheme,
                &format!("derivative {}", derivative.order),
                derivative
                    .simplified
                    .clone()
                    .unwrap_or_else(|| derivative.expression.clone()),
                derivative.friendly_expression.clone(),
                actions,
            );
        }
        if !section.monotonicity.is_empty() {
            ui.separator();
            ui.label(egui::RichText::new("Monotonicity intervals").strong());
            for interval in &section.monotonicity {
                wrapped_label(
                    ui,
                    &format!(
                        "({}, {}): {}",
                        interval.lower, interval.upper, interval.behavior
                    ),
                );
            }
        }
        if !section.concavity.is_empty() {
            ui.separator();
            ui.label(egui::RichText::new("Concavity intervals").strong());
            for interval in &section.concavity {
                wrapped_label(
                    ui,
                    &format!(
                        "({}, {}): {}",
                        interval.lower, interval.upper, interval.behavior
                    ),
                );
            }
        }
        if !section.inflection_points.is_empty() {
            ui.separator();
            ui.label(egui::RichText::new("Inflection points").strong());
            for point in &section.inflection_points {
                let mut text = format!("x = {} — {}", point.expression, point.classification);
                if let Some(numeric) = point.numeric {
                    text.push_str(&format!(" (x ≈ {numeric:.6})"));
                }
                wrapped_label(ui, &text);
            }
        }
    });
}

fn render_series_card(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: &InspectAnalysis,
    state: &mut InspectUiState,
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
        let mut unsupported = Vec::new();
        if render_unavailable_or_error(ui, &analysis.series, &mut unsupported) {
            return;
        }
        let Some(series) = section_ready(&analysis.series) else {
            return;
        };
        wrapped_label(
            ui,
            &format!(
                "Around {} = {} through degree {} (defaults match taylor: a=0, n=3).",
                analysis.variable, series.point, series.order
            ),
        );
        mono_wrapped(ui, &series.polynomial);
        if let Some(note) = &series.remainder_note {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!("Remainder/validity: {note}")).small(),
                )
                .wrap(),
            );
        }
        copy_insert_buttons(
            ui,
            scheme,
            "series polynomial",
            series.polynomial.clone(),
            series.friendly_polynomial.clone(),
            actions,
        );
    });
}

fn render_roots_card(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: &InspectAnalysis,
    actions: &mut Vec<InspectAction>,
) {
    card(ui, scheme, "Roots and zeroes", |ui| {
        let mut unsupported = Vec::new();
        if render_unavailable_or_error(ui, &analysis.roots, &mut unsupported) {
            return;
        }
        let Some(roots) = section_ready(&analysis.roots) else {
            return;
        };
        ui.label(egui::RichText::new("Real roots (first)").strong());
        if roots.real.is_empty() {
            wrapped_label(ui, "No real roots returned by the backend solver.");
        }
        for root in &roots.real {
            let mut text = format!("x = {}", root.expression);
            if let Some(approx) = &root.approximation {
                text.push_str(&format!(" ≈ {approx}"));
            }
            if let Some(multiplicity) = root.multiplicity {
                text.push_str(&format!(" · multiplicity {multiplicity}"));
            }
            if let Some(interval) = &root.interval {
                text.push_str(&format!(" · isolating interval {interval}"));
            }
            wrapped_label(ui, &text);
        }
        ui.separator();
        ui.label(egui::RichText::new("Complex roots").strong());
        if roots.complex.is_empty() {
            wrapped_label(ui, "No complex roots returned by the backend solver.");
        }
        for root in &roots.complex {
            let mut text = format!("x = {}", root.expression);
            if let Some(approx) = &root.approximation {
                text.push_str(&format!(" ≈ {approx}"));
            }
            if let Some(multiplicity) = root.multiplicity {
                text.push_str(&format!(" · multiplicity {multiplicity}"));
            }
            wrapped_label(ui, &text);
        }
        if let Some(note) = &roots.note {
            wrapped_label(ui, note);
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Copy roots")
                .on_hover_text("Copy root list")
                .clicked()
            {
                actions.push(InspectAction::Copy {
                    label: "roots".to_string(),
                    text: roots.text(&analysis.variable),
                });
            }
            if ui
                .button("Copy CSV")
                .on_hover_text("Copy roots as CSV")
                .clicked()
            {
                actions.push(InspectAction::Copy {
                    label: "roots CSV".to_string(),
                    text: roots_csv(roots, &analysis.variable),
                });
            }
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
                out.push('\n');
            }
        }
        out
    }
}

fn render_stationary_card(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: &InspectAnalysis,
    actions: &mut Vec<InspectAction>,
) {
    card(ui, scheme, "Stationary points and extrema", |ui| {
        let mut unsupported = Vec::new();
        if render_unavailable_or_error(ui, &analysis.stationary, &mut unsupported) {
            return;
        }
        let Some(section) = section_ready(&analysis.stationary) else {
            return;
        };
        if section.points.is_empty() {
            if let Some(note) = &section.note {
                wrapped_label(ui, note);
            } else {
                wrapped_label(ui, "No stationary points returned by the backend.");
            }
        }
        for point in &section.points {
            let mut text = format!("x = {} — {}", point.x, point.classification);
            if let Some(x) = point.x_numeric {
                text.push_str(&format!(" (x ≈ {x:.6})"));
            }
            wrapped_label(ui, &text);
            let mut detail = format!("f(x) = {}", point.y);
            if let Some(y) = point.y_numeric {
                detail.push_str(&format!(" (≈ {y:.6})"));
            }
            if let Some(second) = &point.second_derivative {
                detail.push_str(&format!(" · f'' = {second}"));
            }
            wrapped_label(ui, &detail);
            if let Some(note) = &point.note {
                wrapped_label(ui, note);
            }
        }
        if !section.points.is_empty() {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("Copy table")
                    .on_hover_text("Copy stationary points as CSV")
                    .clicked()
                {
                    actions.push(InspectAction::Copy {
                        label: "stationary-point table".to_string(),
                        text: stationary_csv(&section.points),
                    });
                }
            });
        }
    });
}

fn render_multivariable_card(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: &InspectAnalysis,
    _actions: &mut Vec<InspectAction>,
) {
    card(ui, scheme, "Multivariable analysis", |ui| {
        let mut unsupported = Vec::new();
        if render_unavailable_or_error(ui, &analysis.multivariable, &mut unsupported) {
            return;
        }
        let Some(section) = section_ready(&analysis.multivariable) else {
            return;
        };
        wrapped_label(ui, &format!("Variables: {}", section.variables.join(", ")));
        for (label, entries) in [
            ("Gradient", &section.gradient),
            ("Hessian", &section.hessian),
            ("Hessian eigenvalues", &section.eigenvalues),
        ] {
            if !entries.is_empty() {
                wrapped_label(ui, &format!("{label}: {}", entries.join(", ")));
            }
        }
        wrapped_label(ui, &format!("Classification: {}", section.classification));
        if let Some(note) = &section.note {
            wrapped_label(ui, note);
        }
    });
}

fn render_limits_card(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: &InspectAnalysis,
    actions: &mut Vec<InspectAction>,
) {
    card(ui, scheme, "Domain, limits & asymptotes", |ui| {
        let mut unsupported = Vec::new();
        if render_unavailable_or_error(ui, &analysis.limits, &mut unsupported) {
            return;
        }
        let Some(section) = section_ready(&analysis.limits) else {
            return;
        };
        if let Some(domain) = &section.domain {
            wrapped_label(ui, &format!("Domain: {domain}"));
        } else {
            wrapped_label(ui, "Domain: not computed separately by the backend.");
        }
        if let Some(continuity) = &section.continuity {
            wrapped_label(ui, &format!("Continuity: {continuity}"));
        }
        if let Some(differentiability) = &section.differentiability {
            wrapped_label(ui, &format!("Differentiability: {differentiability}"));
        }
        if let Some(range_note) = &section.range_note {
            wrapped_label(ui, &format!("Range/finiteness: {range_note}"));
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
                wrapped_label(
                    ui,
                    &format!(
                        "{} -> {}: {} ({})",
                        analysis.variable, target, limit.value, limit.kind
                    ),
                );
            }
        }
        if !section.asymptotes.is_empty() {
            ui.separator();
            ui.label(egui::RichText::new("Asymptotes & singularities").strong());
            for asymptote in &section.asymptotes {
                wrapped_label(
                    ui,
                    &format!(
                        "{} asymptote: {} — {}",
                        asymptote.kind, asymptote.location, asymptote.detail
                    ),
                );
            }
        }
        let summary = section.text(&analysis.variable);
        if !summary.is_empty() && ui.button("Copy limits").clicked() {
            actions.push(InspectAction::Copy {
                label: "limits and asymptotes".to_string(),
                text: summary,
            });
        }
    });
}

impl crate::inspect::LimitsSection {
    fn text(&self, var: &str) -> String {
        let mut out = String::new();
        for limit in &self.limits {
            out.push_str(&format!(
                "lim {} -> {}{} = {} ({})\n",
                var, limit.target, limit.direction, limit.value, limit.kind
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
    _actions: &mut Vec<InspectAction>,
) {
    card(ui, scheme, "Monotonicity, symmetry & periodicity", |ui| {
        let mut unsupported = Vec::new();
        if render_unavailable_or_error(ui, &analysis.intervals, &mut unsupported) {
            return;
        }
        let Some(section) = section_ready(&analysis.intervals) else {
            return;
        };
        for (label, entries) in [
            ("Monotonicity", &section.monotonicity),
            ("Concavity", &section.concavity),
        ] {
            if !entries.is_empty() {
                ui.label(egui::RichText::new(label).strong());
                for interval in entries {
                    wrapped_label(
                        ui,
                        &format!(
                            "({}, {}): {}",
                            interval.lower, interval.upper, interval.behavior
                        ),
                    );
                }
            }
        }
        if !section.symmetry.is_empty() {
            wrapped_label(
                ui,
                &format!("Symmetry/parity: {}", section.symmetry.join(", ")),
            );
        }
        if let Some(periodicity) = &section.periodicity {
            wrapped_label(ui, &format!("Periodicity: {periodicity}"));
        }
    });
}

fn render_additional_card(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: &InspectAnalysis,
    actions: &mut Vec<InspectAction>,
) {
    card(ui, scheme, "Additional useful analysis", |ui| {
        let mut unsupported = Vec::new();
        if render_unavailable_or_error(ui, &analysis.additional, &mut unsupported) {
            return;
        }
        let Some(section) = section_ready(&analysis.additional) else {
            return;
        };
        if let Some(poly) = &section.polynomial {
            ui.label(egui::RichText::new("Polynomial / rational anatomy").strong());
            wrapped_label(ui, &format!("Kind: {}", poly.kind));
            if let Some(degree) = poly.degree {
                wrapped_label(ui, &format!("Degree: {degree}"));
            }
            if let Some(leading) = &poly.leading {
                wrapped_label(ui, &format!("Leading coefficient: {leading}"));
            }
            if let Some(numerator) = &poly.numerator {
                wrapped_label(ui, &format!("Numerator: {numerator}"));
            }
            if let Some(denominator) = &poly.denominator {
                wrapped_label(ui, &format!("Denominator: {denominator}"));
            }
            if let Some(factorization) = &poly.factorization {
                wrapped_label(ui, &format!("Factorization: {factorization}"));
            }
            if !poly.intercepts.is_empty() {
                wrapped_label(ui, &format!("Intercepts: {}", poly.intercepts.join(", ")));
            }
            if !poly.fixed_points.is_empty() {
                wrapped_label(
                    ui,
                    &format!("Fixed points: {}", poly.fixed_points.join(", ")),
                );
            }
            if !poly.removable_holes.is_empty() {
                wrapped_label(
                    ui,
                    &format!("Removable holes: {}", poly.removable_holes.join(", ")),
                );
            }
        }
        if !section.notable_values.is_empty() {
            ui.separator();
            ui.label(egui::RichText::new("Notable values table").strong());
            for row in &section.notable_values {
                wrapped_label(
                    ui,
                    &format!(
                        "{} = {} · f = {} · f' = {} · f'' = {}",
                        analysis.variable, row.x, row.f, row.f1, row.f2
                    ),
                );
            }
            if ui
                .button("Copy notable values CSV")
                .on_hover_text("Copy notable-values table as CSV")
                .clicked()
            {
                actions.push(InspectAction::Copy {
                    label: "notable values CSV".to_string(),
                    text: notable_values_csv(&section.notable_values, &analysis.variable),
                });
            }
        }
        for (label, value) in [
            ("Antiderivative", &section.antiderivative),
            ("Definite integral", &section.definite_integral),
            ("Curvature", &section.curvature),
            ("Arc length", &section.arc_length),
        ] {
            if let Some(value) = value {
                ui.separator();
                wrapped_label(ui, &format!("{label}: {value}"));
            }
        }
        if !section.fixed_points.is_empty() && section.polynomial.is_none() {
            wrapped_label(
                ui,
                &format!("Fixed points: {}", section.fixed_points.join(", ")),
            );
        }
        if !section.removable_holes.is_empty() && section.polynomial.is_none() {
            wrapped_label(
                ui,
                &format!("Removable holes: {}", section.removable_holes.join(", ")),
            );
        }
    });
}

fn render_provenance_card(
    ui: &mut egui::Ui,
    scheme: &ColorScheme,
    analysis: &InspectAnalysis,
    actions: &mut Vec<InspectAction>,
) {
    card(ui, scheme, "CAS provenance, assumptions & warnings", |ui| {
        let mut unsupported = Vec::new();
        if render_unavailable_or_error(ui, &analysis.provenance, &mut unsupported) {
            return;
        }
        let Some(section) = section_ready(&analysis.provenance) else {
            return;
        };
        wrapped_label(
            ui,
            &format!(
                "Provenance: {} · Backend: {}",
                provenance_label(section.exact),
                section.backend_name
            ),
        );
        for assumption in &section.assumptions {
            wrapped_label(ui, &format!("Assumption: {assumption}"));
        }
        for warning in &section.warnings {
            wrapped_label(ui, &format!("Warning: {warning}"));
        }
        for (section_name, reason) in &section.unsupported {
            wrapped_label(ui, &format!("Unsupported ({section_name}): {reason}"));
        }
        if ui
            .button("Copy provenance")
            .on_hover_text("Copy assumptions, warnings, and unsupported reasons")
            .clicked()
        {
            let mut text = format!(
                "backend: {}\nprovenance: {}\n",
                section.backend_name,
                provenance_label(section.exact)
            );
            for assumption in &section.assumptions {
                text.push_str(&format!("assumption: {assumption}\n"));
            }
            for warning in &section.warnings {
                text.push_str(&format!("warning: {warning}\n"));
            }
            for (section_name, reason) in &section.unsupported {
                text.push_str(&format!("unsupported {section_name}: {reason}\n"));
            }
            actions.push(InspectAction::Copy {
                label: "provenance".to_string(),
                text,
            });
        }
        let _ = analysis;
    });
}

#[cfg(test)]
#[path = "inspect_integration_tests.rs"]
mod tests;
