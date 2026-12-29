use super::state::{load_guide_example_action, BrowserAction, BrowserState};
use super::GUIDE_ROW_HEIGHT;
use crate::app::scheme::{accessible_row_child, accessible_row_info};
use crate::help::guide::{
    self, GuideBlock, GuideDocument, GuideInline, GuideSearchHit, GuideSection,
};

fn inline_text_job(
    ui: &egui::Ui,
    spans: &[GuideInline],
    prefix: Option<&str>,
) -> egui::text::LayoutJob {
    let body = egui::TextStyle::Body.resolve(ui.style());
    let mono = egui::TextStyle::Monospace.resolve(ui.style());
    let visuals = ui.visuals();
    let mut job = egui::text::LayoutJob::default();
    if let Some(prefix) = prefix {
        let mut format = egui::TextFormat::simple(body.clone(), visuals.text_color());
        format.color = visuals.weak_text_color();
        job.append(prefix, 0.0, format);
    }
    for span in spans {
        match span {
            GuideInline::Text(text) => {
                job.append(
                    text,
                    0.0,
                    egui::TextFormat::simple(body.clone(), visuals.text_color()),
                );
            }
            GuideInline::Code(text) => {
                let mut format =
                    egui::TextFormat::simple(mono.clone(), visuals.strong_text_color());
                format.background = visuals.faint_bg_color;
                format.background_corner_radius = egui::CornerRadius::same(2);
                job.append(text, 0.0, format);
            }
            GuideInline::Bold(text) => {
                job.append(
                    text,
                    0.0,
                    egui::TextFormat::simple(body.clone(), visuals.strong_text_color()),
                );
            }
        }
    }
    job
}

fn inline_ui(ui: &mut egui::Ui, spans: &[GuideInline], prefix: Option<&str>) {
    let job = inline_text_job(ui, spans, prefix);
    ui.add(egui::Label::new(job).wrap());
}

fn example_block_ui(
    ui: &mut egui::Ui,
    example: &crate::help::GuideExample,
    action: &mut BrowserAction,
) {
    egui::Frame::group(ui.style())
        .fill(ui.visuals().faint_bg_color)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width().max(1.0));
            ui.weak("localcas example");
            ui.add(egui::Label::new(egui::RichText::new(&example.input).monospace()).wrap());
            if ui
                .button("Load")
                .on_hover_text("Load into input (replaces current text; does not run)")
                .clicked()
            {
                *action = load_guide_example_action(example);
            }
        });
}

fn guide_block_ui(ui: &mut egui::Ui, block: &GuideBlock, action: &mut BrowserAction) {
    match block {
        GuideBlock::Paragraph(spans) => {
            inline_ui(ui, spans, None);
            ui.add_space(4.0);
        }
        GuideBlock::Bullets(items) => {
            for item in items {
                inline_ui(ui, item, Some("• "));
            }
            ui.add_space(4.0);
        }
        GuideBlock::Code { language, text } => {
            egui::Frame::group(ui.style())
                .fill(ui.visuals().faint_bg_color)
                .inner_margin(egui::Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width().max(1.0));
                    if let Some(language) = language
                        .as_deref()
                        .filter(|language| !language.trim().is_empty())
                    {
                        ui.weak(language);
                    }
                    ui.add(egui::Label::new(egui::RichText::new(text).monospace()).wrap());
                });
            ui.add_space(6.0);
        }
        GuideBlock::Example(example) => {
            example_block_ui(ui, example, action);
            ui.add_space(6.0);
        }
    }
}

/// Render one embedded Guide section with scheme-aware native egui widgets.
///
/// Prose and code labels remain selectable; `Load` buttons on `localcas`
/// examples populate `action.load_input` and `action.close`.
pub(super) fn guide_section_detail_ui(
    ui: &mut egui::Ui,
    document: &GuideDocument,
    section: &GuideSection,
    action: &mut BrowserAction,
) {
    ui.add(egui::Label::new(egui::RichText::new(&document.title).heading()).wrap());
    ui.horizontal_wrapped(|ui| {
        ui.weak(document.topic);
        ui.weak("·");
        ui.weak(document.source_path);
    });
    ui.add_space(4.0);
    ui.separator();
    ui.add_space(2.0);
    ui.add(egui::Label::new(egui::RichText::new(&section.title).strong().size(18.0)).wrap());
    ui.add_space(4.0);
    if section.blocks.is_empty() {
        ui.weak("This section has no content.");
    }
    for block in &section.blocks {
        guide_block_ui(ui, block, action);
    }
}

fn guide_detail_ui(ui: &mut egui::Ui, state: &BrowserState, action: &mut BrowserAction) {
    if let Some((document, section)) = state.selected_guide() {
        guide_section_detail_ui(ui, document, section, action);
    } else if state.guide_hits.is_empty() {
        ui.add_space(8.0);
        ui.weak("No guide sections match the current search and topic filter.");
    } else {
        ui.add_space(8.0);
        ui.weak("Select a guide section from the list to view it.");
    }
}

pub(super) fn guide_section_row(
    ui: &mut egui::Ui,
    hit: &GuideSearchHit,
    selected: bool,
    height: f32,
) -> bool {
    let width = ui.available_width().max(1.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let meta = format!("{} · {}", hit.document_title, hit.topic);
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
        hit.section_title.as_str(),
        format!("{}\nClick to view section", meta),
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
                egui::RichText::new(&hit.section_title).strong(),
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
        "{}\n{}\nClick to view section",
        hit.document_title, hit.section_title
    ));
    crate::app::scheme::paint_row_focus(ui, &response, rect, 4.0, selected);
    response.clicked()
}

/// Render the offline Guide tab: search, topic filter, virtualized section
/// list, and the selected section's Markdown subset.
pub(super) fn guide_tab_ui(
    ui: &mut egui::Ui,
    state: &mut BrowserState,
    action: &mut BrowserAction,
) {
    let selected_topic_label = state
        .guide_topic
        .as_deref()
        .and_then(|topic| {
            guide::topics()
                .iter()
                .find(|source| {
                    source.id.eq_ignore_ascii_case(topic)
                        || source.topic.eq_ignore_ascii_case(topic)
                })
                .map(|source| source.topic)
        })
        .unwrap_or("All topics")
        .to_string();
    ui.horizontal_wrapped(|ui| {
        ui.label("Search:");
        ui.add(
            egui::TextEdit::singleline(&mut state.guide_query)
                .hint_text("Search titles, topics, sections, body, examples…")
                .desired_width(300.0),
        );
        ui.separator();
        ui.label("Topic:");
        egui::ComboBox::from_id_salt("browser-guide-topic")
            .selected_text(selected_topic_label)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut state.guide_topic, None, "All topics");
                for source in guide::topics() {
                    ui.selectable_value(
                        &mut state.guide_topic,
                        Some(source.id.to_string()),
                        source.topic,
                    );
                }
            });
        if ui.button("Clear").clicked() {
            state.guide_query.clear();
            state.guide_topic = None;
        }
    });
    state.refresh_guide_cache();
    let total_sections: usize = guide::documents()
        .iter()
        .map(|document| document.sections.len())
        .sum();
    ui.weak(format!(
        "Showing {} of {} sections — select a section to browse it; Load inserts an example without running.",
        state.guide_hits.len(),
        total_sections
    ));
    ui.separator();

    let body_height = ui.available_height().max(240.0);
    let list_width = (ui.available_width() * 0.38).clamp(240.0, 360.0);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(list_width, body_height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                if state.guide_hits.is_empty() {
                    if super::no_results_ui(
                        ui,
                        "No guide sections match the current search and topic filter.",
                    ) {
                        state.guide_query.clear();
                        state.guide_topic = None;
                        state.refresh_guide_cache();
                    }
                    return;
                }
                let selected = state.selected_guide_section.clone();
                let hits = &state.guide_hits;
                let mut clicked: Option<(&'static str, String)> = None;
                egui::ScrollArea::vertical()
                    .id_salt("browser-guide-sections")
                    .auto_shrink([false, false])
                    .show_rows(ui, GUIDE_ROW_HEIGHT, hits.len(), |ui, range| {
                        for index in range {
                            let hit = &hits[index];
                            let selected = selected.as_ref().is_some_and(|selection| {
                                selection.document_id == hit.document_id
                                    && selection.section_id == hit.section_id
                            });
                            if guide_section_row(ui, hit, selected, GUIDE_ROW_HEIGHT) {
                                clicked = Some((hit.document_id, hit.section_id.clone()));
                            }
                        }
                    });
                if let Some((document_id, section_id)) = clicked {
                    state.select_guide_section(document_id, &section_id);
                }
            },
        );
        ui.separator();
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width().max(180.0), body_height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("browser-guide-detail")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        guide_detail_ui(ui, state, action);
                    });
            },
        );
    });
}
