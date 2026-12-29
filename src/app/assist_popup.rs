//! In-place assist popup rendering shared by Rail and Desk input cards.

use crate::assist::{AssistPopup, AssistRow};

fn popup_rect_id() -> egui::Id {
    egui::Id::unique("localcas-assist-popup-rect")
}

fn scroll_tracker_id() -> egui::Id {
    egui::Id::unique("localcas-assist-popup-scroll-key")
}

fn store_popup_rect(ctx: &egui::Context, rect: egui::Rect) {
    ctx.data_mut(|data| data.insert_temp(popup_rect_id(), rect));
}

pub(super) fn clear_popup_rect(ctx: &egui::Context) {
    ctx.data_mut(|data| data.remove::<egui::Rect>(popup_rect_id()));
}

#[cfg(test)]
pub(super) fn stored_popup_rect(ctx: &egui::Context) -> Option<egui::Rect> {
    ctx.data(|data| data.get_temp::<egui::Rect>(popup_rect_id()))
}

/// Return whether the highlighted row changed since the last rendered frame.
///
/// The tracker stores the last `(selected index, query)` pair per picker so
/// the selected row scrolls into view on keyboard/query changes without
/// fighting deliberate pointer scrolling in steady state.
pub(super) fn selection_scroll_needed(
    ui: &egui::Ui,
    tracker_id: egui::Id,
    selected: usize,
    query: &str,
) -> bool {
    let key = (selected, query.to_owned());
    let changed = ui
        .ctx()
        .data(|data| data.get_temp::<(usize, String)>(tracker_id))
        != Some(key.clone());
    if changed {
        ui.ctx().data_mut(|data| data.insert_temp(tracker_id, key));
    }
    changed
}

pub(super) fn clear_selection_scroll(ctx: &egui::Context, tracker_id: egui::Id) {
    ctx.data_mut(|data| data.remove::<(usize, String)>(tracker_id));
}

pub(super) fn clear_assist_scroll(ctx: &egui::Context) {
    clear_selection_scroll(ctx, scroll_tracker_id());
}

pub(super) fn row_tooltip(row: &AssistRow) -> String {
    let mut lines = Vec::new();
    if !row.signature.is_empty() {
        lines.push(format!("Signature: {}", row.signature));
    }
    if !row.description.is_empty() {
        lines.push(row.description.clone());
    }
    if !row.example.is_empty() {
        lines.push(format!("Example: {}", row.example));
    }
    if !row.meta.is_empty() {
        lines.push(row.meta.clone());
    }
    lines.join("\n")
}

pub(super) fn selected_metadata_ui(ui: &mut egui::Ui, row: &AssistRow) {
    if !row.signature.is_empty() {
        ui.add(egui::Label::new(
            egui::RichText::new(format!("Signature: {}", row.signature)).monospace(),
        ));
    }
    if !row.description.is_empty() {
        ui.add(egui::Label::new(egui::RichText::new(&row.description).small()).wrap());
    }
    if !row.example.is_empty() {
        ui.add(
            egui::Label::new(
                egui::RichText::new(format!("Example: {}", row.example))
                    .small()
                    .weak(),
            )
            .wrap(),
        );
    }
    if !row.meta.is_empty() {
        ui.add(
            egui::Label::new(
                egui::RichText::new(format!("Meta: {}", row.meta))
                    .small()
                    .weak(),
            )
            .wrap(),
        );
    }
    ui.add_space(4.0);
}

/// Render the active assist popup anchored to the editor response.
///
/// Returns the clicked row index, if any. The popup stays non-modal, clamps
/// horizontally to the visible screen so narrow windows keep rows reachable,
/// scrolls the highlighted row into view when selection or query changes, and
/// renders metadata for the highlighted row outside the scrolling list.
pub(super) fn assist_popup_ui(
    ui: &egui::Ui,
    response: &egui::Response,
    popup: &AssistPopup,
) -> Option<usize> {
    let mut clicked = None;
    let screen = ui.ctx().content_rect();
    let margin = 4.0;
    let max_width = (screen.width() - 2.0 * margin).max(1.0);
    let width = response.rect.width().max(180.0).min(max_width);
    let below = response.rect.bottom() + 2.0;
    let above = response.rect.top() - 2.0;
    let space_below = screen.bottom() - below;
    let space_above = above - screen.top();
    let (pivot, position_y) = if space_below >= 140.0 || space_below >= space_above {
        (egui::Align2::LEFT_TOP, below)
    } else {
        (egui::Align2::LEFT_BOTTOM, above)
    };
    let min_x = screen.left() + margin;
    let max_x = (screen.right() - margin - width).max(min_x);
    let x = response.rect.left().clamp(min_x, max_x);
    let position = egui::pos2(x, position_y);

    let area = egui::Area::new(egui::Id::unique("localcas-assist-popup"))
        .order(egui::Order::Foreground)
        .pivot(pivot)
        .fixed_pos(position)
        .movable(false)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style())
                .show(ui, |ui| {
                    ui.set_min_width(width);
                    ui.set_max_width(width);
                    if let Some(note) = &popup.note {
                        ui.add(egui::Label::new(egui::RichText::new(note).weak()).wrap());
                        if !popup.rows.is_empty() {
                            ui.separator();
                        }
                    }
                    let scroll_needed = selection_scroll_needed(
                        ui,
                        scroll_tracker_id(),
                        popup.selected,
                        &popup.query,
                    );
                    egui::ScrollArea::vertical()
                        .id_salt("localcas-assist-rows")
                        .max_height(220.0)
                        .animated(false)
                        .show(ui, |ui| {
                            let mut last_group: Option<&str> = None;
                            for (index, row) in popup.rows.iter().enumerate() {
                                if let Some(group) = row.group.as_deref() {
                                    if last_group != Some(group) {
                                        ui.add_space(2.0);
                                        ui.add(egui::Label::new(
                                            egui::RichText::new(group).small().strong(),
                                        ));
                                        last_group = Some(group);
                                    }
                                }
                                let label = if row.detail.is_empty() {
                                    row.display.clone()
                                } else {
                                    format!("{}  —  {}", row.display, row.detail)
                                };
                                let selected = index == popup.selected;
                                let button = egui::Button::selectable(selected, label)
                                    .min_size(egui::vec2(ui.available_width(), 0.0));
                                let row_response = ui.add(button).on_hover_text(row_tooltip(row));
                                if selected && scroll_needed {
                                    row_response.scroll_to_me(Some(egui::Align::Center));
                                }
                                if row_response.clicked() {
                                    clicked = Some(index);
                                }
                            }
                        });
                    if let Some(row) = popup.rows.get(popup.selected) {
                        ui.separator();
                        selected_metadata_ui(ui, row);
                    }
                })
                .response
                .rect
        });
    store_popup_rect(ui.ctx(), area.inner);
    clicked
}
