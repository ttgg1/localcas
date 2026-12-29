use super::state::{BrowserAction, BrowserState, ConstantCopyPayloads, ConstantsLoadState};
use super::{constant_copy_payloads, insert_constant_action, CONSTANT_ROW_HEIGHT};
use crate::app::scheme::{accessible_row_child, accessible_row_info, paint_row_focus};
use crate::constants::{CatalogConstant, ConstantCategory, ConstantSource};
use crate::render::{display_size, MathRenderer, MathStyle, MathTextureState};

fn constant_meta(constant: &CatalogConstant) -> String {
    let mut text = format!("{} · {}", constant.source, constant.category);
    match constant
        .units
        .as_deref()
        .filter(|units| !units.trim().is_empty())
    {
        Some(units) => {
            text.push_str(" · ");
            text.push_str(units);
        }
        None if constant.source == ConstantSource::SciPy => {
            text.push_str(" · dimensionless");
        }
        None => {}
    }
    text
}

pub(super) fn constant_row(
    ui: &mut egui::Ui,
    constant: &CatalogConstant,
    selected: bool,
    height: f32,
) -> bool {
    let width = ui.available_width().max(1.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let meta = constant_meta(constant);
    if ui.is_rect_visible(rect) {
        if selected {
            ui.painter()
                .rect_filled(rect, 4.0, ui.visuals().selection.bg_fill);
        } else if response.hovered() {
            ui.painter()
                .rect_filled(rect, 4.0, ui.visuals().widgets.hovered.bg_fill);
        }
    }
    accessible_row_info(
        ui,
        &response,
        egui::accesskit::Role::ListItem,
        format!("{} — {}", constant.insert, constant.title),
        format!("{}\nClick to view details", meta),
        Some(selected),
    );
    if ui.is_rect_visible(rect) {
        let mut child = accessible_row_child(
            ui,
            &response,
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(egui::vec2(8.0, 4.0)))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        child.style_mut().interaction.selectable_labels = false;
        child.set_width((width - 16.0).max(1.0));
        let selected_text = ui.visuals().selection.stroke.color;
        let selected_color = |text: egui::RichText| {
            if selected {
                text.color(selected_text)
            } else {
                text
            }
        };
        child.add(
            egui::Label::new(selected_color(
                egui::RichText::new(&constant.insert).monospace().strong(),
            ))
            .truncate()
            .selectable(false),
        );
        child.add(
            egui::Label::new(selected_color(
                egui::RichText::new(&constant.title).strong(),
            ))
            .truncate()
            .selectable(false),
        );
        child.add(
            egui::Label::new(selected_color(
                egui::RichText::new(meta.as_str()).small().weak(),
            ))
            .truncate()
            .selectable(false),
        );
    }
    let response = response.on_hover_text(format!(
        "{}\n{}\nClick to view details",
        constant.insert, constant.title
    ));
    paint_row_focus(ui, &response, rect, 4.0, selected);
    response.clicked()
}

fn show_constant_preview(
    ui: &mut egui::Ui,
    renderer: &mut MathRenderer,
    latex: &str,
    style: &MathStyle,
) {
    let latex = latex.trim();
    if latex.is_empty() {
        ui.weak("No LaTeX preview.");
        return;
    }
    // The shared MathRenderer keys textures by (latex, style) and clears
    // stale generations, so switching selection or color scheme never applies
    // a previous selection's preview to the new one.
    match renderer.request(latex, style) {
        MathTextureState::Ready(texture) => {
            let max_width = ui.available_width().max(1.0);
            let desired = display_size(
                texture.resolution_vec2(),
                style.scale_percent,
                max_width,
                220.0,
            );
            ui.add(egui::Image::from_texture(&texture).fit_to_exact_size(desired));
        }
        MathTextureState::Pending => {
            ui.weak("Typesetting…");
        }
        MathTextureState::Failed => {
            ui.colored_label(
                ui.visuals().error_fg_color,
                "Could not typeset this LaTeX; showing source:",
            );
            ui.add(egui::Label::new(egui::RichText::new(latex).monospace()).wrap());
        }
    }
}

fn copy_button(
    ui: &mut egui::Ui,
    state: &mut BrowserState,
    label: &str,
    hover: &str,
    disabled_hover: &str,
    payload: Option<String>,
) {
    let response = ui.add_enabled(payload.is_some(), egui::Button::new(label));
    let response = if payload.is_some() {
        response.on_hover_text(hover)
    } else {
        response.on_disabled_hover_text(disabled_hover)
    };
    if response.clicked() {
        if let Some(text) = payload {
            ui.ctx().copy_text(text);
            let action = label.trim_start_matches("Copy ");
            state.constants_message = Some(format!("Copied {action}."));
        }
    }
}

fn detail_field(ui: &mut egui::Ui, label: &str, value: &str, monospace: bool) {
    ui.strong(label);
    let text = if monospace {
        egui::RichText::new(value).monospace()
    } else {
        egui::RichText::new(value)
    };
    ui.add(egui::Label::new(text).wrap());
    ui.add_space(2.0);
}

pub(super) fn constant_detail_ui(
    ui: &mut egui::Ui,
    state: &mut BrowserState,
    renderer: &mut MathRenderer,
    math_style: &MathStyle,
    action: &mut BrowserAction,
) {
    if let Some(message) = state.constants_message.clone() {
        ui.add(
            egui::Label::new(
                egui::RichText::new(message)
                    .small()
                    .color(ui.visuals().weak_text_color()),
            )
            .wrap(),
        );
        ui.add_space(4.0);
    }

    let Some(id) = state.selected_constant_id.clone() else {
        ui.weak(
            "Select a constant from the list to view its value, units, provenance, and actions.",
        );
        return;
    };
    let Some(constant) = state.lookup_constant(&id).cloned() else {
        ui.weak("The selected constant is no longer available.");
        return;
    };

    ui.heading(&constant.title);
    ui.add(
        egui::Label::new(egui::RichText::new(&constant.insert).monospace().strong())
            .wrap()
            .selectable(true),
    );
    ui.horizontal_wrapped(|ui| {
        ui.weak(format!("{} · {}", constant.source, constant.category));
        if let Some(units) = constant
            .units
            .as_deref()
            .filter(|units| !units.trim().is_empty())
        {
            ui.weak("·");
            ui.label(units);
        } else if constant.source == ConstantSource::SciPy {
            ui.weak("· dimensionless");
        }
    });
    ui.add_space(6.0);

    egui::Frame::group(ui.style())
        .fill(ui.visuals().faint_bg_color)
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let preview_style = MathStyle {
                font_size: 34,
                ..math_style.clone()
            };
            show_constant_preview(ui, renderer, &constant.value_latex(), &preview_style);
        });

    if !constant.description.trim().is_empty() {
        ui.add_space(4.0);
        ui.add(egui::Label::new(&constant.description).wrap());
    }

    ui.add_space(6.0);
    let qalculate = constant.source == ConstantSource::Qalculate;
    let manifest = matches!(&constant.source, ConstantSource::Manifest(_));
    let payloads: ConstantCopyPayloads = constant_copy_payloads(&constant);
    ui.horizontal_wrapped(|ui| {
        if qalculate || manifest {
            copy_button(
                ui,
                state,
                "Copy insertion",
                if manifest {
                    "Copy the manifest insertion token (for example #c or golden_ratio)"
                } else {
                    "Copy the Qalculate! insertion token (for example #c or pi)"
                },
                "No insertion token available",
                Some(payloads.name.clone()),
            );
        } else {
            copy_button(
                ui,
                state,
                "Copy name",
                "Copy the insert expression name (for example golden_ratio or #c)",
                "No name available",
                Some(payloads.name.clone()),
            );
        }
        copy_button(
            ui,
            state,
            "Copy value",
            "Copy the value / expression",
            "No value available",
            Some(payloads.value.clone()),
        );
        copy_button(
            ui,
            state,
            "Copy units",
            "Copy the units string",
            "Dimensionless constant (no units)",
            payloads.units.clone(),
        );
        copy_button(
            ui,
            state,
            "Copy LaTeX",
            "Copy the LaTeX symbol source",
            "No LaTeX available",
            Some(payloads.latex.clone()),
        );
        if !qalculate && !manifest {
            copy_button(
                ui,
                state,
                "Copy Sage",
                "Copy the Sage expression",
                "No Sage expression available",
                Some(payloads.sage.clone()),
            );
            copy_button(
                ui,
                state,
                "Copy Python",
                "Copy the SciPy Python equivalent",
                "No SciPy Python equivalent for this Sage mathematical constant",
                payloads.python.clone(),
            );
        }

        let insert_action = insert_constant_action(&constant);
        let insert_response = ui.add_enabled(
            insert_action.load_input.is_some(),
            egui::Button::new("Insert into input"),
        );
        let insert_response = if insert_action.load_input.is_some() {
            insert_response.on_hover_text("Load the expression into the input; does not run")
        } else {
            insert_response.on_disabled_hover_text("No insert expression available")
        };
        if insert_response.clicked() && insert_action.load_input.is_some() {
            action.load_input = insert_action.load_input;
            action.close = true;
        }
    });

    ui.add_space(8.0);
    detail_field(
        ui,
        if qalculate {
            "Qalculate! token"
        } else if manifest {
            "Token"
        } else {
            "Name"
        },
        &constant.insert,
        true,
    );
    let value_label = match &constant.source {
        ConstantSource::Sage => "Approximation",
        ConstantSource::SciPy => "Value (runtime float)",
        ConstantSource::Qalculate | ConstantSource::Manifest(_) => "Catalog value",
    };
    detail_field(ui, value_label, &constant.value, true);
    detail_field(
        ui,
        "Units",
        constant
            .units
            .as_deref()
            .filter(|units| !units.trim().is_empty())
            .unwrap_or("Dimensionless"),
        false,
    );
    let aliases = if constant.aliases.is_empty() {
        "None".to_string()
    } else {
        constant.aliases.join(", ")
    };
    if qalculate || manifest {
        detail_field(
            ui,
            if manifest {
                "Manifest provenance"
            } else {
                "Catalog provenance"
            },
            constant.codata.as_deref().unwrap_or("—"),
            false,
        );
        detail_field(ui, "Aliases", &aliases, true);
        detail_field(ui, "LaTeX", &constant.latex, true);
    } else {
        detail_field(
            ui,
            "Uncertainty",
            constant.uncertainty.as_deref().unwrap_or("—"),
            true,
        );
        detail_field(
            ui,
            "Relative precision/uncertainty",
            constant.relative_uncertainty.as_deref().unwrap_or("—"),
            true,
        );
        detail_field(
            ui,
            "CODATA provenance",
            constant.codata.as_deref().unwrap_or("—"),
            false,
        );
        detail_field(ui, "Aliases", &aliases, true);
        detail_field(
            ui,
            "SciPy key",
            constant.scipy_key.as_deref().unwrap_or("—"),
            true,
        );
        detail_field(ui, "Sage equivalent", &constant.sage, true);
        detail_field(
            ui,
            "Python equivalent",
            constant.python.as_deref().unwrap_or("—"),
            true,
        );
        detail_field(ui, "LaTeX", &constant.latex, true);
    }
    if let Some(notes) = constant.notes.as_deref() {
        detail_field(ui, "Notes", notes, false);
    }
}

fn constants_status_ui(ui: &mut egui::Ui, state: &mut BrowserState, action: &mut BrowserAction) {
    let status = state.constants_status.clone();
    match status {
        ConstantsLoadState::Loading => {
            let text = if state.constants_catalog.scipy_entries().next().is_some() {
                "Refreshing physical constants…"
            } else {
                "Loading physical constants…"
            };
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::Spinner::new());
                ui.weak(text);
            });
        }
        ConstantsLoadState::Ready => {
            let text = if state
                .constants_catalog
                .qalculate_catalog_entries()
                .next()
                .is_some()
            {
                "Qalculate! built-in constants catalog loaded.".to_string()
            } else if let Some(entry) = state.constants_catalog.manifest_catalog_entries().next() {
                format!(
                    "{} manifest-defined constants catalog loaded.",
                    entry.source
                )
            } else {
                match state.constants_catalog.codata.as_deref() {
                    Some(codata) => {
                        format!("Physical constants loaded from runtime SciPy ({codata}).")
                    }
                    None => "Physical constants loaded from runtime SciPy.".to_string(),
                }
            };
            ui.weak(text);
        }
        ConstantsLoadState::Unavailable(message) => {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    format!("Physical constants unavailable: {message}"),
                );
                if ui
                    .button("Retry")
                    .on_hover_text("Retry loading the SciPy physical constants catalog")
                    .clicked()
                {
                    state.mark_constants_refreshing();
                    action.refresh_constants = true;
                }
            });
            if state.constants_supported() {
                let note = constants_remaining_note(state);
                ui.weak(note);
            }
        }
        ConstantsLoadState::Error(message) => {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    format!("Could not load physical constants: {message}"),
                );
                if ui
                    .button("Retry")
                    .on_hover_text("Retry loading the physical constants catalog")
                    .clicked()
                {
                    state.mark_constants_refreshing();
                    action.refresh_constants = true;
                }
            });
            if state.constants_supported() {
                let note = constants_remaining_note(state);
                ui.weak(note);
            }
        }
    }
}

fn constants_remaining_note(state: &BrowserState) -> String {
    if state
        .constants_catalog
        .qalculate_catalog_entries()
        .next()
        .is_some()
    {
        "Qalculate! built-in constants remain available.".to_string()
    } else if let Some(entry) = state.constants_catalog.manifest_catalog_entries().next() {
        format!(
            "{} manifest-defined constants remain available.",
            entry.source
        )
    } else {
        "Sage mathematical constants remain available.".to_string()
    }
}

pub(super) fn constants_tab_ui(
    ui: &mut egui::Ui,
    state: &mut BrowserState,
    renderer: &mut MathRenderer,
    math_style: &MathStyle,
    action: &mut BrowserAction,
) {
    if !state.constants_supported() {
        let message = state.constants_unavailable_message();
        ui.add_space(8.0);
        ui.add(
            egui::Label::new(egui::RichText::new(message).color(ui.visuals().warn_fg_color)).wrap(),
        );
        ui.add_space(4.0);
        ui.weak("No physical or mathematical constants catalog is loaded for this backend.");
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Search:");
        ui.add(
            egui::TextEdit::singleline(&mut state.constants_query)
                .hint_text("Search name, alias, title, description, units, value…")
                .desired_width(260.0),
        );
        ui.separator();
        ui.label("Source:");
        ui.selectable_value(&mut state.constants_source, None, "All");
        let has_sage = state.constants_catalog.sage_entries().next().is_some();
        let has_scipy = state.constants_catalog.scipy_entries().next().is_some();
        let has_qalculate = state
            .constants_catalog
            .qalculate_catalog_entries()
            .next()
            .is_some();
        let manifest_source = state
            .constants_catalog
            .manifest_catalog_entries()
            .next()
            .map(|entry| entry.source.clone());
        if has_sage {
            ui.selectable_value(
                &mut state.constants_source,
                Some(ConstantSource::Sage),
                "Sage",
            );
        }
        if has_scipy {
            ui.selectable_value(
                &mut state.constants_source,
                Some(ConstantSource::SciPy),
                "SciPy",
            );
        }
        if has_qalculate {
            ui.selectable_value(
                &mut state.constants_source,
                Some(ConstantSource::Qalculate),
                "Qalculate!",
            );
        }
        if let Some(source) = manifest_source {
            let label = source.as_str().to_string();
            ui.selectable_value(&mut state.constants_source, Some(source), label);
        }
        ui.separator();
        egui::ComboBox::from_id_salt("browser-constants-category")
            .selected_text(
                state
                    .constants_category
                    .map_or("All categories", |category| category.as_str()),
            )
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut state.constants_category, None, "All categories");
                ui.selectable_value(
                    &mut state.constants_category,
                    Some(ConstantCategory::Mathematical),
                    "Mathematical",
                );
                ui.selectable_value(
                    &mut state.constants_category,
                    Some(ConstantCategory::Physical),
                    "Physical",
                );
            });
        ui.label("Unit:");
        ui.add(
            egui::TextEdit::singleline(&mut state.constants_unit)
                .hint_text("Unit contains…")
                .desired_width(110.0),
        );
        if ui.button("Clear").clicked() {
            state.constants_query.clear();
            state.constants_source = None;
            state.constants_category = None;
            state.constants_unit.clear();
        }
        let loading = state.constants_status == ConstantsLoadState::Loading;
        let refresh = ui.add_enabled(!loading, egui::Button::new("Refresh"));
        let refresh = if loading {
            refresh.on_disabled_hover_text("Physical constants are already loading…")
        } else {
            refresh.on_hover_text("Reload the runtime SciPy physical constants catalog")
        };
        if refresh.clicked() {
            state.mark_constants_refreshing();
            action.refresh_constants = true;
        }
    });
    constants_status_ui(ui, state, action);
    state.refresh_constants_cache();
    ui.weak(format!(
        "Showing {} of {} constants — select a row for details; Insert loads the expression without running.",
        state.constants_entries.len(),
        state.constants_catalog.entries.len()
    ));
    ui.separator();

    let body_height = ui.available_height().max(240.0);
    let list_width = (ui.available_width() * 0.42).clamp(280.0, 380.0);
    ui.horizontal_top(|ui| {
        let mut clicked: Option<String> = None;
        ui.allocate_ui_with_layout(
            egui::vec2(list_width, body_height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                if state.constants_entries.is_empty() {
                    if super::no_results_ui(
                        ui,
                        "No constants match the current search and filters.",
                    ) {
                        state.constants_query.clear();
                        state.constants_source = None;
                        state.constants_category = None;
                        state.constants_unit.clear();
                        state.refresh_constants_cache();
                    }
                    return;
                }
                let state_ref: &BrowserState = state;
                let entries = &state_ref.constants_entries;
                let catalog = &state_ref.constants_catalog;
                let selected = state_ref.selected_constant_id.as_deref();
                egui::ScrollArea::vertical()
                    .id_salt("browser-constants-scroll")
                    .auto_shrink([false, false])
                    .show_rows(ui, CONSTANT_ROW_HEIGHT, entries.len(), |ui, range| {
                        for index in range {
                            let id = &entries[index];
                            let Some(constant) = catalog.get(id) else {
                                continue;
                            };
                            let selected_row = selected == Some(id.as_str());
                            if constant_row(ui, constant, selected_row, CONSTANT_ROW_HEIGHT) {
                                clicked = Some(id.clone());
                            }
                        }
                    });
            },
        );
        if let Some(id) = clicked {
            state.select_constant(&id);
        }
        ui.separator();
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width().max(180.0), body_height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("browser-constants-detail")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        constant_detail_ui(ui, state, renderer, math_style, action);
                    });
            },
        );
    });
}
