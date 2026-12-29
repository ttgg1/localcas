use super::state::{BrowserAction, BrowserState};
use super::{load_example_action, EXAMPLE_ROW_HEIGHT};
use crate::app::scheme::{accessible_row_child, accessible_row_info, paint_row_focus};
use crate::help::examples::{self, ExampleCategory, ExampleEntry};

pub(super) fn example_row(ui: &mut egui::Ui, entry: &ExampleEntry, height: f32) -> bool {
    let width = ui.available_width().max(1.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let meta = format!("{} · {}", entry.category.label(), entry.tags.join(", "));
    let load_hint = "Click to load into input (replaces current text; does not run)";
    let accessible_description = format!(
        "{}\n{}\n{}\n{}",
        meta, entry.description, entry.input, load_hint
    );
    if ui.is_rect_visible(rect) && response.hovered() {
        ui.painter()
            .rect_filled(rect, 6.0, ui.visuals().widgets.hovered.bg_fill);
    }
    accessible_row_info(
        ui,
        &response,
        egui::accesskit::Role::Button,
        entry.title,
        accessible_description,
        None,
    );
    if ui.is_rect_visible(rect) {
        let mut child = accessible_row_child(
            ui,
            &response,
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(egui::vec2(10.0, 6.0)))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        child.style_mut().interaction.selectable_labels = false;
        child.set_width((width - 20.0).max(1.0));
        child.horizontal(|ui| {
            let row_width = ui.available_width().max(1.0);
            let spacing = ui.spacing().item_spacing.x;
            let body_font = egui::TextStyle::Body.resolve(ui.style());
            let small_font = egui::TextStyle::Small.resolve(ui.style());
            let text_color = ui.visuals().text_color();
            let weak_color = ui.visuals().weak_text_color();
            let load_text = "Load →";
            let load_width = ui
                .painter()
                .layout_no_wrap(load_text.to_string(), body_font.clone(), weak_color)
                .size()
                .x;
            let title_width = ui
                .painter()
                .layout_no_wrap(entry.title.to_string(), body_font, text_color)
                .size()
                .x;
            let meta_width = ui
                .painter()
                .layout_no_wrap(meta.clone(), small_font, weak_color)
                .size()
                .x;
            let line_height = ui
                .text_style_height(&egui::TextStyle::Body)
                .max(ui.text_style_height(&egui::TextStyle::Small));
            let load_reserve = (load_width + spacing).min((row_width - 1.0).max(0.0));
            let left_width = (row_width - load_reserve).max(1.0);
            let inner_width = (left_width - spacing).max(1.0);
            let title_budget = if title_width + meta_width <= inner_width {
                title_width.max(1.0)
            } else {
                title_width.min((inner_width * 0.5).max(1.0)).max(1.0)
            };
            let meta_budget = (inner_width - title_budget).max(1.0);
            ui.allocate_ui_with_layout(
                egui::vec2(title_budget, line_height),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(entry.title).strong())
                            .truncate()
                            .selectable(false),
                    );
                },
            );
            ui.allocate_ui_with_layout(
                egui::vec2(meta_budget, line_height),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(meta.as_str()).weak())
                            .truncate()
                            .selectable(false),
                    );
                },
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(egui::RichText::new(load_text).weak()).selectable(false));
            });
        });
        child.add(
            egui::Label::new(egui::RichText::new(entry.description).small())
                .wrap()
                .selectable(false),
        );
        child.add(
            egui::Label::new(egui::RichText::new(entry.input).monospace())
                .truncate()
                .selectable(false),
        );
    }
    let response = response.on_hover_text(format!("{}\n{}", entry.description, load_hint));
    paint_row_focus(ui, &response, rect, 6.0, false);
    response.clicked()
}

pub(super) fn example_tab_ui(
    ui: &mut egui::Ui,
    state: &mut BrowserState,
    action: &mut BrowserAction,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Search:");
        ui.add(
            egui::TextEdit::singleline(&mut state.example_query)
                .hint_text("Search title, description, tags, input...")
                .desired_width(300.0),
        );
        egui::ComboBox::from_id_salt("browser-example-category")
            .selected_text(
                state
                    .example_category
                    .map_or("All categories", |category| category.label()),
            )
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut state.example_category, None, "All categories");
                for category in ExampleCategory::ALL {
                    ui.selectable_value(
                        &mut state.example_category,
                        Some(*category),
                        category.label(),
                    );
                }
            });
        if ui.button("Clear").clicked() {
            state.example_query.clear();
            state.example_category = None;
        }
    });
    state.refresh_example_cache();
    let total = examples::all_examples().len();
    ui.weak(format!(
        "Showing {} of {} examples — click a row to load it into the input (replaces current text; does not run).",
        state.example_entries.len(),
        total
    ));
    ui.separator();

    let mut clicked: Option<String> = None;
    if state.example_entries.is_empty() {
        if super::no_results_ui(
            ui,
            "No examples match the current search and category filter.",
        ) {
            state.example_query.clear();
            state.example_category = None;
            state.refresh_example_cache();
        }
    } else {
        let entries = &state.example_entries;
        egui::ScrollArea::vertical()
            .id_salt("browser-examples-scroll")
            .auto_shrink([false, false])
            .show_rows(ui, EXAMPLE_ROW_HEIGHT, entries.len(), |ui, range| {
                for index in range {
                    let entry = &examples::all_examples()[entries[index]];
                    if example_row(ui, entry, EXAMPLE_ROW_HEIGHT) {
                        clicked = Some(load_example_action(entry).load_input.unwrap_or_default());
                    }
                }
            });
    }
    if let Some(input) = clicked {
        action.load_input = Some(input);
        action.close = true;
    }
}
