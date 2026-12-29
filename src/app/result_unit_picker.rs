//! App-level compatible-unit picker for result-card Convert actions.

use crate::assist::{
    conversion_input, next_step_actions, unit_picker_rows, AssistRow, NextStepAction,
};
use crate::cas::BackendFeature;
use crate::mathlang::units::UnitDimension;

use super::assist_popup::{
    clear_selection_scroll, row_tooltip, selected_metadata_ui, selection_scroll_needed,
};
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

fn scroll_tracker_id() -> egui::Id {
    egui::Id::unique("localcas-result-unit-picker-scroll-key")
}

fn search_focus_active_id() -> egui::Id {
    egui::Id::unique("localcas-result-unit-picker-focus-active")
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

#[cfg(test)]
pub(super) fn search_has_focus(ctx: &egui::Context) -> bool {
    ctx.memory(|memory| memory.has_focus(search_id()))
}

impl LocalCasApp {
    fn restore_editor_focus_from_picker(&mut self, ctx: &egui::Context) {
        if self.settings_open {
            return;
        }
        self.focus_input = true;
        ctx.memory_mut(|memory| memory.request_focus(super::input::input_id()));
    }

    /// Close the picker, clear stored geometry/scroll state, and restore editor
    /// focus when the search field had owned focus.
    fn close_result_unit_picker(&mut self, ctx: &egui::Context) {
        self.result_unit_picker = None;
        clear_picker_rect(ctx);
        clear_selection_scroll(ctx, scroll_tracker_id());
        let was_active = ctx.data_mut(|data| {
            data.remove_temp::<bool>(search_focus_active_id())
                .unwrap_or(false)
        });
        if was_active {
            self.restore_editor_focus_from_picker(ctx);
        }
    }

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
            ResultCardRequest::Inspect { target } => {
                self.result_unit_picker = None;
                self.open_inspect_target(target);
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
            self.close_result_unit_picker(ctx);
            return;
        };
        if !self.picker_remains_valid(&picker) {
            self.close_result_unit_picker(ctx);
            return;
        }

        ctx.data_mut(|data| data.insert_temp(search_focus_active_id(), true));

        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            ctx.input_mut(|input| {
                input.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
            });
            self.close_result_unit_picker(ctx);
            return;
        }

        let previous_rect = ctx.data(|data| data.get_temp::<egui::Rect>(popup_rect_id()));
        let request_search_focus = previous_rect.is_none();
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
            self.close_result_unit_picker(ctx);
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
                        let search_response = ui.add(
                            egui::TextEdit::singleline(&mut picker.query)
                                .id(search_id())
                                .hint_text("Search compatible units…")
                                .desired_width(f32::INFINITY),
                        );
                        let search_response =
                            search_response.accessible_name("Search compatible units");
                        search_response
                            .ctx
                            .accesskit_node_builder(search_response.id, |node| {
                                node.set_description(
                                    "Type to filter compatible units; Up/Down select, Enter accepts, Esc closes.",
                                );
                            });
                        if request_search_focus {
                            search_response.request_focus();
                        }
                        if picker.query != query_before {
                            picker.selected = 0;
                        }
                        ui.separator();
                        let display_rows = unit_picker_rows(&picker.query, Some(picker.dimension));
                        if display_rows.is_empty() {
                            picker.selected = 0;
                        } else if picker.selected >= display_rows.len() {
                            picker.selected = display_rows.len() - 1;
                        }
                        let scroll_needed = selection_scroll_needed(
                            ui,
                            scroll_tracker_id(),
                            picker.selected,
                            &picker.query,
                        );
                        egui::ScrollArea::vertical()
                            .id_salt("localcas-result-unit-picker-rows")
                            .max_height(max_list_height)
                            .animated(false)
                            .show(ui, |ui| {
                                if display_rows.is_empty() {
                                    ui.weak("No compatible units");
                                }
                                let mut last_group: Option<&str> = None;
                                for (index, row) in display_rows.iter().enumerate() {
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
                                    if selected && scroll_needed {
                                        response.scroll_to_me(Some(egui::Align::Center));
                                    }
                                    if response.clicked() {
                                        clicked_row = Some(index);
                                    }
                                }
                            });
                        if let Some(row) = display_rows.get(picker.selected) {
                            ui.separator();
                            selected_metadata_ui(ui, row);
                        }
                    }
                });
                picker_rect = Some(frame.response.rect);
            });

        if let Some(rect) = picker_rect {
            store_picker_rect(ctx, rect);
        }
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

        if let Some(index) = clicked_row.or(keyboard_choice) {
            if let Some(row) = rows.get(index) {
                let derived = conversion_input(&picker.source, &row.insert_text);
                self.close_result_unit_picker(ctx);
                self.submit_derived_input(derived);
                return;
            }
        }
        self.result_unit_picker = Some(picker);
    }
}
