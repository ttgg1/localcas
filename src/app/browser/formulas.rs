use super::state::{BrowserAction, BrowserState, FormulaEditor};
use super::{insert_formula_action, FORMULA_ROW_HEIGHT, FORMULA_TYPST_ID, TYPST_CONVERTING_STATUS};
use crate::app::scheme::{accessible_row_child, accessible_row_info, paint_row_focus};
use crate::app::typst::{TypstOutcome, TypstStatus};
use crate::formulas::{
    self, formula_insert_input, Formula, FormulaVariable, ValidationError, LEVELS,
};
use crate::render::{display_size, MathRenderer, MathStyle, MathTextureState};

fn show_formula_preview(
    ui: &mut egui::Ui,
    renderer: &mut MathRenderer,
    latex: &str,
    style: &MathStyle,
) {
    let latex = latex.trim();
    if latex.is_empty() {
        ui.weak("No LaTeX formula yet.");
        return;
    }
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

pub(super) fn formula_row(
    ui: &mut egui::Ui,
    formula: &Formula,
    selected: bool,
    favorite: bool,
    custom: bool,
    height: f32,
) -> bool {
    let width = ui.available_width().max(1.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let meta = format!("{} · {}", formula.subject, formula.topic);
    let mut accessible_description = format!("{}\n{}", meta, formula.description);
    if favorite {
        accessible_description.push_str("\nFavorite");
    }
    if custom {
        accessible_description.push_str("\nCustom formula");
    }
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
        formula.title.as_str(),
        accessible_description,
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
        child.horizontal(|ui| {
            if favorite {
                ui.add(
                    egui::Label::new(selected_color(egui::RichText::new("★"))).selectable(false),
                );
            }
            ui.add(
                egui::Label::new(selected_color(egui::RichText::new(&formula.title).strong()))
                    .truncate()
                    .selectable(false),
            );
            if custom {
                ui.add(
                    egui::Label::new(selected_color(egui::RichText::new("custom").weak()))
                        .selectable(false),
                );
            }
        });
        child.add(
            egui::Label::new(selected_color(egui::RichText::new(meta.as_str()).small()))
                .truncate()
                .selectable(false),
        );
    }
    let response = response.on_hover_text(format!("{}\n{}", formula.title, formula.description));
    paint_row_focus(ui, &response, rect, 4.0, selected);
    response.clicked()
}

fn filter_sidebar_ui(ui: &mut egui::Ui, state: &mut BrowserState) {
    ui.strong("Subjects");
    if ui
        .selectable_label(state.subject_filter.is_none(), "All subjects")
        .clicked()
    {
        state.subject_filter = None;
        state.topic_filter = None;
    }
    for subject in formulas::subjects() {
        let selected = state.subject_filter.as_deref() == Some(subject);
        if ui
            .selectable_label(selected, egui::RichText::new(subject).small())
            .clicked()
        {
            state.subject_filter = if selected {
                None
            } else {
                Some(subject.to_string())
            };
            if let Some(topic) = &state.topic_filter {
                let valid = state.subject_filter.as_deref().is_none_or(|current| {
                    formulas::topics_for_subject(current).contains(&topic.as_str())
                });
                if !valid {
                    state.topic_filter = None;
                }
            }
        }
    }

    ui.add_space(6.0);
    ui.strong("Topics");
    if ui
        .selectable_label(state.topic_filter.is_none(), "All topics")
        .clicked()
    {
        state.topic_filter = None;
    }
    let topics: Vec<&'static str> = match state.subject_filter.as_deref() {
        Some(subject) => formulas::topics_for_subject(subject),
        None => formulas::all_topics(),
    };
    for topic in topics {
        let selected = state.topic_filter.as_deref() == Some(topic);
        if ui
            .selectable_label(selected, egui::RichText::new(topic).small())
            .clicked()
        {
            state.topic_filter = if selected {
                None
            } else {
                Some(topic.to_string())
            };
        }
    }

    ui.add_space(6.0);
    ui.strong("Level");
    if ui
        .selectable_label(state.level_filter.is_none(), "All levels")
        .clicked()
    {
        state.level_filter = None;
    }
    for level in LEVELS {
        let selected = state.level_filter.as_deref() == Some(*level);
        if ui
            .selectable_label(selected, egui::RichText::new(*level).small())
            .clicked()
        {
            state.level_filter = if selected {
                None
            } else {
                Some((*level).to_string())
            };
        }
    }

    ui.add_space(6.0);
    ui.checkbox(&mut state.favorites_only, "Favorites only");

    ui.add_space(8.0);
    ui.strong(format!("Favorites ({})", state.store.favorites.len()));
    let mut clicked: Option<String> = None;
    if state.store.favorites.is_empty() {
        ui.weak("No favorites yet");
    } else {
        let mut ids: Vec<String> = state.store.favorites.iter().cloned().collect();
        ids.sort();
        for id in ids {
            if let Some(formula) = state.lookup_formula(&id) {
                let selected = state.selected_formula_id.as_deref() == Some(id.as_str());
                if ui
                    .selectable_label(selected, format!("★ {}", formula.title))
                    .clicked()
                {
                    clicked = Some(id.clone());
                }
            }
        }
    }

    ui.add_space(6.0);
    ui.strong("Recent");
    if state.store.recent.is_empty() {
        ui.weak("No recent formulas");
    } else {
        let recent = state.store.recent.clone();
        for id in recent {
            if let Some(formula) = state.lookup_formula(&id) {
                let selected = state.selected_formula_id.as_deref() == Some(id.as_str());
                if ui
                    .selectable_label(selected, egui::RichText::new(&formula.title).small())
                    .clicked()
                {
                    clicked = Some(id.clone());
                }
            }
        }
    }
    if let Some(id) = clicked {
        state.select_formula(&id);
    }
}
fn status_error(status: &str) -> bool {
    let lower = status.to_ascii_lowercase();
    lower.contains("could not") || lower.contains("read-only") || lower.contains("failed")
}

pub(super) fn formula_detail_ui(
    ui: &mut egui::Ui,
    state: &mut BrowserState,
    renderer: &mut MathRenderer,
    math_style: &MathStyle,
    action: &mut BrowserAction,
) {
    if let Some(status) = state.status_message.clone() {
        let color = if status_error(&status) {
            ui.visuals().error_fg_color
        } else {
            ui.visuals().weak_text_color()
        };
        ui.add(egui::Label::new(egui::RichText::new(status).small().color(color)).wrap());
        ui.add_space(4.0);
    }

    let Some(id) = state.selected_formula_id.clone() else {
        ui.weak("Select a formula from the list, or use Add formula to create your own.");
        return;
    };
    let Some(formula) = state.lookup_formula(&id).cloned() else {
        ui.weak("The selected formula is no longer available.");
        return;
    };
    let is_custom = state.is_custom(&id);

    ui.heading(&formula.title);
    ui.horizontal_wrapped(|ui| {
        ui.strong(&formula.subject);
        ui.weak("·");
        ui.label(&formula.topic);
        ui.weak("·");
        ui.label(&formula.level);
        if is_custom {
            ui.label(egui::RichText::new("custom").small().strong());
        }
    });
    if !formula.tags.is_empty() {
        let tags = formula
            .tags
            .iter()
            .map(|tag| format!("#{tag}"))
            .collect::<Vec<_>>()
            .join(" ");
        ui.weak(tags);
    }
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
            show_formula_preview(ui, renderer, &formula.latex, &preview_style);
        });

    if !formula.description.trim().is_empty() {
        ui.add_space(4.0);
        ui.add(egui::Label::new(&formula.description).wrap());
    }

    ui.add_space(6.0);
    let mut typst_request = false;
    let mut typst_error: Option<String> = None;
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Copy LaTeX")
            .on_hover_text("Copy the formula LaTeX source")
            .clicked()
        {
            ui.ctx().copy_text(formula.latex.clone());
            state.status_message = Some("Copied LaTeX.".to_string());
        }

        let sage = formula
            .sage_equivalent
            .as_deref()
            .map(str::trim)
            .filter(|sage| !sage.is_empty());
        let sage_resp = ui.add_enabled(sage.is_some(), egui::Button::new("Copy Sage"));
        let sage_resp = if sage.is_some() {
            sage_resp.on_hover_text("Copy the Sage equivalent")
        } else {
            sage_resp.on_disabled_hover_text("No Sage equivalent for this formula")
        };
        if sage_resp.clicked() {
            if let Some(sage) = sage {
                ui.ctx().copy_text(sage.to_string());
                state.status_message = Some("Copied Sage.".to_string());
            }
        }

        match state.typst.status(FORMULA_TYPST_ID, &formula.latex) {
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
                    state.status_message = Some("Copied Typst.".to_string());
                }
            }
            Some(TypstStatus::Failed(message)) => {
                typst_error = Some(message.clone());
                if ui
                    .button("Copy Typst")
                    .on_hover_text("Retry conversion with pandoc")
                    .clicked()
                {
                    typst_request = true;
                }
            }
            None => {
                if ui
                    .button("Copy Typst")
                    .on_hover_text("Convert and copy Typst math body via pandoc")
                    .clicked()
                {
                    typst_request = true;
                }
            }
        }

        let insert = formula_insert_input(&formula);
        let insert_resp = ui.add_enabled(insert.is_some(), egui::Button::new("Insert into input"));
        let insert_resp = if insert.is_some() {
            insert_resp.on_hover_text(
                "Load the friendly example (or sage: equivalent) into the input; does not run",
            )
        } else {
            insert_resp.on_disabled_hover_text("No friendly example or Sage equivalent to insert")
        };
        if insert_resp.clicked() {
            let insert_action = insert_formula_action(&formula);
            if insert_action.load_input.is_some() {
                action.load_input = insert_action.load_input;
                action.close = true;
            }
        }

        let favorite = state.store.favorites.contains(&id);
        if ui
            .button(if favorite {
                "★ Unfavorite"
            } else {
                "☆ Favorite"
            })
            .clicked()
        {
            state.toggle_favorite(&id);
        }

        if is_custom {
            if ui.button("Edit").clicked() {
                state.begin_edit_formula(&id);
            }
            if state.pending_delete_formula_id.as_deref() != Some(id.as_str())
                && ui.button("Delete").clicked()
            {
                state.request_delete_formula(&id);
            }
        }
    });
    if is_custom && state.pending_delete_formula_id.as_deref() == Some(id.as_str()) {
        ui.add_space(4.0);
        egui::Frame::group(ui.style())
            .fill(ui.visuals().faint_bg_color)
            .inner_margin(egui::Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(
                    egui::Label::new(format!(
                        "Delete custom formula \"{}\"? This also removes it from favorites and recent formulas.",
                        formula.title
                    ))
                    .wrap(),
                );
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button("Confirm delete")
                        .on_hover_text(format!("Permanently delete \"{}\"", formula.title))
                        .clicked()
                    {
                        state.confirm_delete_formula();
                    }
                    if ui.button("Cancel").clicked() {
                        state.cancel_delete_formula();
                    }
                });
            });
    }
    if typst_request {
        state
            .typst
            .request(ui.ctx(), FORMULA_TYPST_ID, &formula.latex);
        state.status_message = Some(TYPST_CONVERTING_STATUS.to_string());
    }
    if let Some(message) = typst_error {
        ui.colored_label(
            ui.visuals().error_fg_color,
            format!("Copy Typst failed: {message}"),
        );
    }

    ui.add_space(8.0);
    if !formula.variables.is_empty() {
        ui.strong("Variables");
        for variable in &formula.variables {
            ui.horizontal_wrapped(|ui| {
                ui.monospace(egui::RichText::new(&variable.symbol).strong());
                ui.label("—");
                ui.add(egui::Label::new(&variable.meaning).wrap());
                if !variable.units.trim().is_empty() {
                    ui.weak(format!("[{}]", variable.units));
                }
            });
        }
        ui.add_space(4.0);
    }
    if !formula.assumptions.is_empty() {
        ui.strong("Assumptions & conditions");
        for item in &formula.assumptions {
            ui.add(egui::Label::new(format!("• {item}")).wrap());
        }
        ui.add_space(4.0);
    }
    if !formula.notes.is_empty() {
        ui.strong("Notes");
        for item in &formula.notes {
            ui.add(egui::Label::new(format!("• {item}")).wrap());
        }
        ui.add_space(4.0);
    }
    if !formula.alternate_forms.is_empty() {
        ui.strong("Alternate forms");
        for item in &formula.alternate_forms {
            ui.add(egui::Label::new(egui::RichText::new(item).monospace()).wrap());
        }
        ui.add_space(4.0);
    }
    if !formula.constants.is_empty() {
        ui.strong("Constants");
        for item in &formula.constants {
            ui.add(egui::Label::new(egui::RichText::new(item).monospace()).wrap());
        }
        ui.add_space(4.0);
    }
    if let Some(example) = formula.friendly_example.as_deref() {
        ui.strong("Friendly example");
        ui.add(egui::Label::new(egui::RichText::new(example).monospace()).wrap());
        ui.add_space(4.0);
    }
    if let Some(sage) = formula.sage_equivalent.as_deref() {
        ui.strong("Sage equivalent");
        ui.add(egui::Label::new(egui::RichText::new(sage).monospace()).wrap());
    }
}

pub(super) fn formula_tab_ui(
    ui: &mut egui::Ui,
    state: &mut BrowserState,
    renderer: &mut MathRenderer,
    math_style: &MathStyle,
    action: &mut BrowserAction,
) {
    let body_height = ui.available_height().max(240.0);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(170.0, body_height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("browser-formula-filters")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        filter_sidebar_ui(ui, state);
                    });
            },
        );
        ui.separator();
        ui.allocate_ui_with_layout(
            egui::vec2(300.0, body_height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.formula_query)
                        .hint_text("Search formulas...")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(2.0);
                state.refresh_formula_cache();
                ui.weak(format!("{} formulas", state.formula_entries.len()));
                ui.separator();
                let mut clicked: Option<String> = None;
                if state.formula_entries.is_empty() {
                    if super::no_results_ui(ui, "No formulas match the current search and filters.")
                    {
                        state.formula_query.clear();
                        state.subject_filter = None;
                        state.topic_filter = None;
                        state.level_filter = None;
                        state.favorites_only = false;
                        state.refresh_formula_cache();
                    }
                } else {
                    let state_ref: &BrowserState = state;
                    let entries = &state_ref.formula_entries;
                    let selected = state_ref.selected_formula_id.as_deref();
                    egui::ScrollArea::vertical()
                        .id_salt("browser-formulas-scroll")
                        .auto_shrink([false, false])
                        .show_rows(ui, FORMULA_ROW_HEIGHT, entries.len(), |ui, range| {
                            for index in range {
                                let id = &entries[index];
                                let Some(formula) = state_ref.lookup_formula(id) else {
                                    continue;
                                };
                                let selected_row = selected == Some(id.as_str());
                                let favorite = state_ref.store.favorites.contains(id);
                                let custom = state_ref.store.is_custom(id);
                                if formula_row(
                                    ui,
                                    formula,
                                    selected_row,
                                    favorite,
                                    custom,
                                    FORMULA_ROW_HEIGHT,
                                ) {
                                    clicked = Some(id.clone());
                                }
                            }
                        });
                }
                if let Some(id) = clicked {
                    state.select_formula(&id);
                }
            },
        );
        ui.separator();
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width().max(180.0), body_height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("browser-formula-detail")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        formula_detail_ui(ui, state, renderer, math_style, action);
                    });
            },
        );
    });
}

pub(super) struct EditorAction {
    pub(super) save: bool,
    pub(super) cancel: bool,
}

fn field_errors(ui: &mut egui::Ui, errors: &[ValidationError], field: &str) {
    for error in errors.iter().filter(|error| error.field == field) {
        ui.colored_label(ui.visuals().error_fg_color, &error.message);
    }
}

pub(super) fn editor_ui(
    ui: &mut egui::Ui,
    editor: &mut FormulaEditor,
    renderer: &mut MathRenderer,
    math_style: &MathStyle,
) -> EditorAction {
    editor.refresh_latex_check();
    let mut action = EditorAction {
        save: false,
        cancel: false,
    };
    let mut changed_fields: Vec<&'static str> = Vec::new();

    ui.heading(if editor.editing_id.is_some() {
        "Edit formula"
    } else {
        "Add formula"
    });
    ui.weak(
        "Required: title, subject, topic, LaTeX formula, description. Custom formulas persist to config_dir/formulas.json; built-ins stay read-only.",
    );
    ui.separator();

    egui::ScrollArea::vertical()
        .id_salt("browser-editor-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for error in editor.errors.iter().filter(|error| error.field == "save") {
                ui.colored_label(ui.visuals().error_fg_color, &error.message);
            }

            ui.label("Title *");
            if ui
                .add(egui::TextEdit::singleline(&mut editor.title).desired_width(f32::INFINITY))
                .changed()
            {
                changed_fields.push("title");
            }
            field_errors(ui, &editor.errors, "title");

            ui.add_space(4.0);
            ui.label("Subject *");
            ui.horizontal(|ui| {
                if ui
                    .add(egui::TextEdit::singleline(&mut editor.subject).desired_width(240.0))
                    .changed()
                {
                    changed_fields.push("subject");
                }
                egui::ComboBox::from_id_salt("browser-editor-subject-pick")
                    .selected_text("Pick existing")
                    .show_ui(ui, |ui| {
                        for subject in formulas::subjects() {
                            if ui.selectable_label(false, subject).clicked() {
                                editor.subject = subject.to_string();
                                changed_fields.push("subject");
                            }
                        }
                    });
            });
            field_errors(ui, &editor.errors, "subject");

            ui.add_space(4.0);
            ui.label("Topic *");
            ui.horizontal(|ui| {
                if ui
                    .add(egui::TextEdit::singleline(&mut editor.topic).desired_width(240.0))
                    .changed()
                {
                    changed_fields.push("topic");
                }
                egui::ComboBox::from_id_salt("browser-editor-topic-pick")
                    .selected_text("Pick existing")
                    .show_ui(ui, |ui| {
                        let topics = if formulas::subjects().contains(&editor.subject.trim()) {
                            formulas::topics_for_subject(editor.subject.trim())
                        } else {
                            formulas::all_topics()
                        };
                        for topic in topics {
                            if ui.selectable_label(false, topic).clicked() {
                                editor.topic = topic.to_string();
                                changed_fields.push("topic");
                            }
                        }
                    });
            });
            field_errors(ui, &editor.errors, "topic");

            ui.add_space(4.0);
            ui.label("Tags (comma-separated)");
            let _ = ui.add(
                egui::TextEdit::singleline(&mut editor.tags)
                    .hint_text("e.g. mechanics, energy")
                    .desired_width(f32::INFINITY),
            );

            ui.add_space(4.0);
            ui.label("Level");
            egui::ComboBox::from_id_salt("browser-editor-level")
                .selected_text(editor.level.as_str())
                .show_ui(ui, |ui| {
                    for level in LEVELS {
                        ui.selectable_value(&mut editor.level, (*level).to_string(), *level);
                    }
                });

            ui.add_space(8.0);
            ui.label("LaTeX formula *");
            if ui
                .add(
                    egui::TextEdit::multiline(&mut editor.latex)
                        .hint_text(r"e.g. E = \frac{1}{2} m v^2")
                        .desired_rows(3)
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace),
                )
                .changed()
            {
                changed_fields.push("latex");
            }
            if let Some((_, Err(error))) = editor
                .latex_check
                .as_ref()
                .filter(|(_, result)| result.is_err())
            {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
            egui::Frame::group(ui.style())
                .fill(ui.visuals().faint_bg_color)
                .inner_margin(egui::Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let ready = matches!(editor.latex_check.as_ref(), Some((_, Ok(()))));
                    if ready {
                        let preview_style = MathStyle {
                            font_size: 24,
                            ..math_style.clone()
                        };
                        show_formula_preview(ui, renderer, &editor.latex, &preview_style);
                    } else {
                        ui.weak("Live preview appears when the LaTeX is valid.");
                    }
                });

            ui.add_space(6.0);
            ui.label("Description *");
            if ui
                .add(
                    egui::TextEdit::multiline(&mut editor.description)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                changed_fields.push("description");
            }
            field_errors(ui, &editor.errors, "description");

            ui.add_space(8.0);
            ui.strong("Variable legend");
            let mut remove_index = None;
            for (index, variable) in editor.variables.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut variable.symbol)
                                .hint_text("symbol")
                                .desired_width(80.0),
                        )
                        .changed()
                    {
                        changed_fields.push("variables");
                    }
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut variable.meaning)
                                .hint_text("meaning")
                                .desired_width(230.0),
                        )
                        .changed()
                    {
                        changed_fields.push("variables");
                    }
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut variable.units)
                                .hint_text("units")
                                .desired_width(100.0),
                        )
                        .changed()
                    {
                        changed_fields.push("variables");
                    }
                    if ui.small_button("Remove").clicked() {
                        remove_index = Some(index);
                    }
                });
            }
            if let Some(index) = remove_index {
                editor.variables.remove(index);
                changed_fields.push("variables");
            }
            if ui.button("Add variable").clicked() {
                editor.variables.push(FormulaVariable::default());
                changed_fields.push("variables");
            }
            field_errors(ui, &editor.errors, "variables");

            ui.add_space(8.0);
            ui.label("Assumptions & conditions (one per line)");
            ui.add(
                egui::TextEdit::multiline(&mut editor.assumptions)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            );
            ui.label("Notes (one per line)");
            ui.add(
                egui::TextEdit::multiline(&mut editor.notes)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            );
            ui.label("Alternate forms (one per line)");
            ui.add(
                egui::TextEdit::multiline(&mut editor.alternate_forms)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY)
                    .font(egui::TextStyle::Monospace),
            );
            ui.label("Constants (one per line)");
            ui.add(
                egui::TextEdit::multiline(&mut editor.constants)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY)
                    .font(egui::TextStyle::Monospace),
            );
            ui.label("Friendly example (optional, compiles as friendly input)");
            ui.add(
                egui::TextEdit::singleline(&mut editor.friendly_example)
                    .desired_width(f32::INFINITY)
                    .font(egui::TextStyle::Monospace),
            );
            ui.label("Sage equivalent (optional)");
            ui.add(
                egui::TextEdit::singleline(&mut editor.sage_equivalent)
                    .desired_width(f32::INFINITY)
                    .font(egui::TextStyle::Monospace),
            );

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() {
                    action.save = true;
                }
                if ui.button("Cancel").clicked() {
                    action.cancel = true;
                }
            });
        });

    for field in changed_fields {
        editor.revalidate_field(field);
    }
    action
}

pub(super) fn reconcile_typst_outcome(status_message: &mut Option<String>, outcome: &TypstOutcome) {
    let id = match outcome {
        TypstOutcome::Copied { id, .. } | TypstOutcome::Failed { id, .. } => *id,
    };
    if id != FORMULA_TYPST_ID || status_message.as_deref() != Some(TYPST_CONVERTING_STATUS) {
        return;
    }
    match outcome {
        TypstOutcome::Copied { .. } => {
            *status_message = Some("Copied Typst.".to_string());
        }
        TypstOutcome::Failed { .. } => {
            // The failure is displayed inline from the cached Typst status.
            *status_message = None;
        }
    }
}
