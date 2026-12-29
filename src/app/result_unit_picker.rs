//! App-level compatible-unit picker for result-card Convert actions.

use crate::assist::{
    conversion_input, next_step_actions, unit_picker_rows, AssistRow, NextStepAction,
};
use crate::cas::BackendFeature;
use crate::mathlang::units::UnitDimension;

use super::assist_popup::{row_tooltip, selected_metadata_ui};
use super::result_card::{self, ResultCardRequest};
use super::{selected_entry, LayoutMode, LocalCasApp, Outcome};
use crate::mathlang::CalculationKind;

const PICKER_AREA_ID: &str = "localcas-result-unit-picker";

/// Active result-card compatible-unit picker state.
#[derive(Debug, Clone, PartialEq)]
pub struct ResultUnitPickerState {
    pub entry_id: u64,
    pub source: String,
    pub dimension: UnitDimension,
    pub query: String,
    pub selected: usize,
    pub anchor: egui::Rect,
}

impl ResultUnitPickerState {
    fn new(entry_id: u64, source: String, dimension: UnitDimension, anchor: egui::Rect) -> Self {
        Self {
            entry_id,
            source,
            dimension,
            query: String::new(),
            selected: 0,
            anchor,
        }
    }
}

fn popup_rect_id() -> egui::Id {
    egui::Id::unique("localcas-result-unit-picker-rect")
}

fn search_id() -> egui::Id {
    egui::Id::unique("localcas-result-unit-picker-search")
}

fn store_picker_rect(ctx: &egui::Context, rect: egui::Rect) {
    ctx.data_mut(|data| data.insert_temp(popup_rect_id(), rect));
}

fn clear_picker_rect(ctx: &egui::Context) {
    ctx.data_mut(|data| data.remove::<egui::Rect>(popup_rect_id()));
}

pub(super) fn result_unit_picker_contains(ctx: &egui::Context, pos: egui::Pos2) -> bool {
    ctx.data(|data| data.get_temp::<egui::Rect>(popup_rect_id()))
        .is_some_and(|rect| rect.contains(pos))
}

#[cfg(test)]
pub(super) fn stored_picker_rect(ctx: &egui::Context) -> Option<egui::Rect> {
    ctx.data(|data| data.get_temp::<egui::Rect>(popup_rect_id()))
}

impl LocalCasApp {
    fn picker_remains_valid(&self, picker: &ResultUnitPickerState) -> bool {
        if unit_picker_rows("", Some(picker.dimension)).is_empty() {
            return false;
        }
        let Some(entry) = self
            .session
            .entries
            .iter()
            .find(|entry| entry.id == picker.entry_id)
        else {
            return false;
        };
        // Desk renders only the selected entry's result card, so a picker for
        // another entry no longer has a card to anchor to.
        if self.settings.layout == LayoutMode::Desk
            && selected_entry(&self.session).map(|entry| entry.id) != Some(picker.entry_id)
        {
            return false;
        }
        if !matches!(entry.outcome, Outcome::Value { .. }) {
            return false;
        }
        if matches!(entry.kind, CalculationKind::RawSage | CalculationKind::Plot) {
            return false;
        }
        next_step_actions(&entry.input).into_iter().any(|action| {
            matches!(
                action,
                NextStepAction::Convert { source, dimension }
                    if source == picker.source && dimension == picker.dimension
            )
        })
    }
}

fn unit_row_label(row: &AssistRow) -> String {
    if row.detail.is_empty() {
        row.display.clone()
    } else {
        format!("{}  —  {}", row.display, row.detail)
    }
}

impl LocalCasApp {
    /// Apply one result-card request. Derived inputs submit through the normal
    /// bridge path; Convert opens/toggles the app-level unit picker; QuickFix
    /// only rewrites and focuses the editor through the shared rewrite helper.
    pub(super) fn apply_result_card_request(&mut self, request: ResultCardRequest) {
        match request {
            ResultCardRequest::ShowSteps(input) | ResultCardRequest::NextStep(input) => {
                self.result_unit_picker = None;
                self.submit_derived_input(input);
            }
            ResultCardRequest::QuickFix { new_input, cursor } => {
                self.result_unit_picker = None;
                self.apply_quick_fix_edit(&new_input, cursor);
            }
            ResultCardRequest::OpenPlot { entry_id } => {
                let _ = self.open_plot_entry_window(entry_id);
            }
            ResultCardRequest::Convert {
                entry_id,
                source,
                dimension,
                anchor,
            } => {
                let toggle_off = self
                    .result_unit_picker
                    .as_ref()
                    .is_some_and(|picker| picker.entry_id == entry_id);
                if toggle_off {
                    self.result_unit_picker = None;
                } else {
                    self.result_unit_picker = Some(ResultUnitPickerState::new(
                        entry_id, source, dimension, anchor,
                    ));
                }
            }
        }
    }

    /// Render the active result-card unit picker as a foreground popup.
    pub(super) fn result_unit_picker_ui(&mut self, ctx: &egui::Context) {
        let Some(mut picker) = self.result_unit_picker.take() else {
            clear_picker_rect(ctx);
            return;
        };
        if !self.picker_remains_valid(&picker) {
            clear_picker_rect(ctx);
            return;
        }

        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            ctx.input_mut(|input| {
                input.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
            });
            clear_picker_rect(ctx);
            return;
        }

        let previous_rect = ctx.data(|data| data.get_temp::<egui::Rect>(popup_rect_id()));
        let clicked_outside = ctx
            .input(|input| {
                input
                    .pointer
                    .any_click()
                    .then(|| input.pointer.interact_pos())
                    .flatten()
            })
            .is_some_and(|pos| {
                !previous_rect.is_some_and(|rect| rect.contains(pos))
                    && !result_card::next_step_button_contains(ctx, pos)
            });
        if clicked_outside {
            clear_picker_rect(ctx);
            return;
        }

        let capabilities = self.active_capabilities();
        let units_supported = capabilities.supports(BackendFeature::UnitsConversions);
        let rows = if units_supported {
            unit_picker_rows(&picker.query, Some(picker.dimension))
        } else {
            Vec::new()
        };
        if rows.is_empty() {
            picker.selected = 0;
        } else if picker.selected >= rows.len() {
            picker.selected = rows.len() - 1;
        }

        let screen = ctx.content_rect();
        let margin = 4.0;
        let max_width = (screen.width() - 2.0 * margin).max(1.0);
        let width = picker.anchor.width().max(220.0).min(max_width);
        let below = picker.anchor.bottom() + 2.0;
        let above = picker.anchor.top() - 2.0;
        let space_below = screen.bottom() - below;
        let space_above = above - screen.top();
        let (pivot, position_y) = if space_below >= 180.0 || space_below >= space_above {
            (egui::Align2::LEFT_TOP, below)
        } else {
            (egui::Align2::LEFT_BOTTOM, above)
        };
        let min_x = screen.left() + margin;
        let max_x = (screen.right() - margin - width).max(min_x);
        let x = picker.anchor.left().clamp(min_x, max_x);
        let position = egui::pos2(x, position_y);
        let max_list_height = ((screen.height() - 2.0 * margin) - 90.0).clamp(60.0, 220.0);

        let mut clicked_row = None;
        let mut keyboard_choice = None;
        let mut query_changed = false;

        let search_focused = ctx.memory(|memory| memory.has_focus(search_id()));
        if search_focused {
            let down = ctx
                .input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown));
            let up =
                ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp));
            let enter =
                ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
            if !rows.is_empty() {
                if down {
                    picker.selected = (picker.selected + 1) % rows.len();
                } else if up {
                    picker.selected = if picker.selected == 0 {
                        rows.len() - 1
                    } else {
                        picker.selected - 1
                    };
                }
                if enter {
                    keyboard_choice = Some(picker.selected);
                }
            }
        }

        let mut picker_rect = None;
        egui::Area::new(egui::Id::unique(PICKER_AREA_ID))
            .order(egui::Order::Foreground)
            .pivot(pivot)
            .fixed_pos(position)
            .movable(false)
            .constrain_to(screen.shrink(margin))
            .show(ctx, |ui| {
                let frame = egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_min_width(width);
                    ui.set_max_width(width);
                    ui.horizontal(|ui| {
                        ui.strong("Convert to");
                        ui.weak(picker.source.as_str());
                    });
                    if !units_supported {
                        ui.add(
                            egui::Label::new(egui::RichText::new(
                                capabilities.unsupported_message_with_backend_name(
                                    BackendFeature::UnitsConversions,
                                    &self.active_display_name(),
                                ),
                            ))
                            .wrap(),
                        );
                        ui.separator();
                        ui.weak("No compatible units available in this backend.");
                    } else {
                        let query_before = picker.query.clone();
                        ui.add(
                            egui::TextEdit::singleline(&mut picker.query)
                                .id(search_id())
                                .hint_text("Search compatible units…")
                                .desired_width(f32::INFINITY),
                        );
                        if picker.query != query_before {
                            query_changed = true;
                        }
                        ui.separator();
                        egui::ScrollArea::vertical()
                            .id_salt("localcas-result-unit-picker-rows")
                            .max_height(max_list_height)
                            .show(ui, |ui| {
                                if rows.is_empty() {
                                    ui.weak("No compatible units");
                                }
                                let mut last_group: Option<&str> = None;
                                for (index, row) in rows.iter().enumerate() {
                                    if let Some(group) = row.group.as_deref() {
                                        if last_group != Some(group) {
                                            ui.add_space(2.0);
                                            ui.add(egui::Label::new(
                                                egui::RichText::new(group).small().strong(),
                                            ));
                                            last_group = Some(group);
                                        }
                                    }
                                    let selected = index == picker.selected;
                                    let button =
                                        egui::Button::selectable(selected, unit_row_label(row))
                                            .min_size(egui::vec2(ui.available_width(), 0.0));
                                    let response = ui.add(button).on_hover_text(row_tooltip(row));
                                    if response.clicked() {
                                        clicked_row = Some(index);
                                    }
                                    if selected {
                                        selected_metadata_ui(ui, row);
                                    }
                                }
                            });
                    }
                });
                picker_rect = Some(frame.response.rect);
            });

        if let Some(rect) = picker_rect {
            store_picker_rect(ctx, rect);
        }
        if query_changed {
            picker.selected = 0;
        }

        if let Some(index) = clicked_row.or(keyboard_choice) {
            if let Some(row) = rows.get(index) {
                let derived = conversion_input(&picker.source, &row.insert_text);
                clear_picker_rect(ctx);
                self.submit_derived_input(derived);
                return;
            }
        }
        self.result_unit_picker = Some(picker);
    }
}
