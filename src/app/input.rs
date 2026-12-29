use crate::assist::{
    inline_help_with_prefix, popup_for_input_ranked, quick_fixes_for_diagnostics_with_prefix,
    route_assist_keys, update_popup_ranked, AssistKeyAction, AssistKeys, AssistKind, AssistPopup,
    AssistRow, PopupMode, QuickFixKind,
};
use crate::cas::{eval_target, request_from_compiled, BackendFeature};
use crate::help::Template;
use crate::mathlang::CalculationKind;
use crate::sage::EvalKind;

use super::assist_popup;
use super::help_panel::{
    self, byte_offset_from_char, char_index_from_byte, insert_template, session_var_names,
};
use super::preview;
use super::scheme::{math_style, plot_style};
use super::{compiled_from_lowered, HistoryEntry, LocalCasApp};

pub(super) fn input_id() -> egui::Id {
    egui::Id::unique("localcas-input")
}

fn inline_help_rect_id() -> egui::Id {
    egui::Id::unique("localcas-inline-help-rect")
}

fn quick_fix_buttons_id() -> egui::Id {
    egui::Id::unique("localcas-quick-fix-buttons")
}

fn quick_fix_button_contains(ctx: &egui::Context, pos: egui::Pos2) -> bool {
    ctx.data(|data| data.get_temp::<Vec<egui::Rect>>(quick_fix_buttons_id()))
        .is_some_and(|buttons| buttons.iter().any(|rect| rect.contains(pos)))
}

fn editor_cursor_byte(ctx: &egui::Context, input: &str) -> Option<usize> {
    let state = egui::TextEdit::load_state(ctx, input_id())?;
    let range = state.cursor.char_range()?;
    Some(byte_offset_from_char(input, range.primary.index.0))
}

fn set_editor_cursor(ctx: &egui::Context, input: &str, byte: usize) {
    let char_index = char_index_from_byte(input, byte);
    let mut state = egui::TextEdit::load_state(ctx, input_id()).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::one(
            egui::text::CCursor::new(char_index),
        )));
    egui::TextEdit::store_state(ctx, input_id(), state);
}

/// Recall a previous non-empty input from history.
///
/// `cursor` is the index into `entries` of the currently recalled entry, or
/// `None` before recall starts. Pressing up moves toward older entries and
/// pressing down moves toward newer entries. Entries with blank input are
/// skipped. Returns the new cursor and recalled text, or `None` when there is
/// nothing to recall in that direction.
pub fn recall_history(
    entries: &[HistoryEntry],
    cursor: Option<usize>,
    up: bool,
) -> Option<(usize, String)> {
    let nonempty: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| (!entry.input.trim().is_empty()).then_some(index))
        .collect();
    if nonempty.is_empty() {
        return None;
    }
    let index = match (cursor, up) {
        (None, true) => *nonempty.last()?,
        (None, false) => return None,
        (Some(cursor), true) => *nonempty.iter().rev().find(|&&index| index < cursor)?,
        (Some(cursor), false) => *nonempty.iter().find(|&&index| index > cursor)?,
    };
    Some((index, entries[index].input.clone()))
}

impl LocalCasApp {
    pub(super) fn input_card(&mut self, ui: &mut egui::Ui) {
        self.input_card_inner(ui, true);
    }

    /// Input card without the inline preview, used by the Calculator desk
    /// where the large preview sits above the input.
    pub(super) fn desk_input_card(&mut self, ui: &mut egui::Ui) {
        self.input_card_inner(ui, false);
    }

    fn input_card_inner(&mut self, ui: &mut egui::Ui, show_preview: bool) {
        let frame_response = egui::Frame::group(ui.style())
            .inner_margin(egui::Margin::symmetric(12, 10))
            .fill(ui.visuals().faint_bg_color)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());

                if let Some(cursor) = self.pending_cursor.take() {
                    set_editor_cursor(ui.ctx(), &self.input, cursor);
                }

                self.sync_compiled_input();
                if show_preview {
                    let style = math_style(&self.active_scheme(), ui.ctx().pixels_per_point());
                    let compiled = self.compiled_input.as_ref().map(|(_, result)| result);
                    let raw_badge = self.active_code_label();
                    let preview_rect = preview::show_input_preview_with_label(
                        ui,
                        &mut self.renderer,
                        compiled,
                        &style,
                        &raw_badge,
                    );
                    self.tour_targets
                        .insert(super::tour::TourTarget::Preview, preview_rect);
                }
                ui.add_space(6.0);

                let input_focused = ui.memory(|memory| memory.has_focus(input_id()));
                let keys_enabled = !self.settings_open;
                let popup_open_before = self.assist_popup.is_some();
                // egui resolves Tab/Shift+Tab traversal at the start of the
                // pass from the event filter stored for the focused widget.
                // Reconcile here with the current popup state so a popup that
                // just opened still captures its Tab and a popup that just
                // closed never leaves a stale focus trap for one frame.
                if keys_enabled && input_focused {
                    if let Some(direction) = ui.input(raw_tab_direction) {
                        ui.memory_mut(|memory| {
                            memory.move_focus(if popup_open_before {
                                egui::FocusDirection::None
                            } else {
                                direction
                            });
                        });
                    }
                }
                let (up_pressed, down_pressed) =
                    if keys_enabled && (input_focused || self.focus_input) {
                        let pressed = ui.input(|input| {
                            (
                                input.key_pressed(egui::Key::ArrowUp),
                                input.key_pressed(egui::Key::ArrowDown),
                            )
                        });
                        if pressed.0 || pressed.1 {
                            ui.input_mut(|input| {
                                input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp);
                                input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown);
                            });
                        }
                        pressed
                    } else {
                        (false, false)
                    };

                // The inline help strip is an inert label, but egui surrenders
                // TextEdit focus on clicks outside its rect. Keep focus when the
                // click lands on the strip's previous-frame rect so the strip
                // stays read-only without disturbing typing focus. Result-card
                // Next steps buttons likewise submit without disturbing focus.
                let pointer_on_inline_help =
                    ui.ctx().pointer_interact_pos().is_some_and(|pos| {
                        ui.ctx()
                            .data(|data| {
                                data.get_temp::<egui::Rect>(inline_help_rect_id())
                            })
                            .is_some_and(|rect| rect.contains(pos))
                    });
                let pointer_on_quick_fix = ui.ctx().pointer_interact_pos().is_some_and(|pos| {
                    quick_fix_button_contains(ui.ctx(), pos)
                });
                let pointer_on_next_steps = ui.ctx().pointer_interact_pos().is_some_and(|pos| {
                    super::result_card::next_step_button_contains(ui.ctx(), pos)
                });
                let pointer_on_unit_picker = ui.ctx().pointer_interact_pos().is_some_and(|pos| {
                    super::result_unit_picker::result_unit_picker_contains(ui.ctx(), pos)
                });
                let preserve_pointer_focus = pointer_on_inline_help
                    || pointer_on_quick_fix
                    || pointer_on_next_steps
                    || pointer_on_unit_picker;
                let previous_surrender_focus_on = if preserve_pointer_focus {
                    let previous = ui
                        .ctx()
                        .options(|options| options.input_options.surrender_focus_on);
                    ui.ctx().options_mut(|options| {
                        options.input_options.surrender_focus_on = egui::SurrenderFocusOn::Never;
                    });
                    Some(previous)
                } else {
                    None
                };

                let output = egui::TextEdit::singleline(&mut self.input)
                    .id(input_id())
                    .event_filter(editor_event_filter(popup_open_before))
                    .font(egui::TextStyle::Monospace)
                    .hint_text("Type a calculation…")
                    .desired_width(f32::INFINITY)
                    .margin(egui::Margin::symmetric(8, 6))
                    .show(ui);
                if let Some(previous) = previous_surrender_focus_on {
                    ui.ctx().options_mut(|options| {
                        options.input_options.surrender_focus_on = previous;
                    });
                }
                let cursor_char = output.cursor_range.map(|range| range.primary.index.0);
                let response = output.response.response;
                let cursor_byte = cursor_char
                    .map(|index| byte_offset_from_char(&self.input, index))
                    .or_else(|| editor_cursor_byte(ui.ctx(), &self.input));
                let mut cursor = cursor_byte.unwrap_or(self.input.len());

                let (enter_pressed, escape_pressed, tab_pressed, backtab_pressed) = if keys_enabled
                {
                    ui.input(|input| {
                        let mut tab = false;
                        let mut backtab = false;
                        for event in &input.events {
                            if let egui::Event::Key {
                                key: egui::Key::Tab,
                                pressed: true,
                                modifiers,
                                ..
                            } = event
                            {
                                if modifiers.shift {
                                    backtab = true;
                                } else {
                                    tab = true;
                                }
                            }
                        }
                        (
                            input.key_pressed(egui::Key::Enter),
                            input.key_pressed(egui::Key::Escape),
                            tab,
                            backtab,
                        )
                    })
                } else {
                    (false, false, false, false)
                };
                // An open result-card unit picker consumes Escape first, without
                // disturbing editor input or the editor assist popup.
                let picker_escape = self.result_unit_picker.is_some() && escape_pressed;
                let escape_pressed = escape_pressed && !picker_escape;

                let focused = response.has_focus();
                let vars = session_var_names(&self.session.entries);
                let capabilities = self.active_capabilities();
                let now_secs = self.usage_now_secs();
                let mut focus_lost = false;
                if response.changed() {
                    self.history_cursor = None;
                    self.refresh_diagnostics();
                    let updated = update_popup_ranked(
                        self.assist_popup.as_ref(),
                        &self.input,
                        cursor,
                        &self.browser.constants_catalog,
                        &vars,
                        false,
                        &capabilities,
                        &self.usage,
                        now_secs,
                    );
                    self.assist_popup = self.capability_filtered_popup(updated);
                } else if self.assist_popup.is_some() {
                    // Cursor-only movement does not change the text, so
                    // validate an open popup every frame. Never open a popup
                    // here: ordinary typing without an open popup must stay
                    // popup-free, and a dismissed picker stays dismissed.
                    if focused {
                        let updated = update_popup_ranked(
                            self.assist_popup.as_ref(),
                            &self.input,
                            cursor,
                            &self.browser.constants_catalog,
                            &vars,
                            false,
                            &capabilities,
                            &self.usage,
                            now_secs,
                        );
                        self.assist_popup = self.capability_filtered_popup(updated);
                    } else if !picker_escape && self.result_unit_picker.is_none() {
                        // Clicking a popup row or pressing Esc can surrender
                        // TextEdit focus on the same frame while still
                        // interacting with the popup. Close for focus loss
                        // after popup click/key routing below. Keep the
                        // assist popup while the result-card picker owns
                        // keyboard focus.
                        focus_lost = true;
                    }
                }

                let mut popup = self.assist_popup.take();
                let mut accept: Option<(String, usize)> = None;
                let mut accepted_row: Option<AssistRow> = None;
                let mut refocus = false;
                let had_popup = popup.is_some();
                let open_assist = keys_enabled
                    && focused
                    && popup.is_none()
                    && ui.input_mut(|input| {
                        input.consume_key(egui::Modifiers::CTRL, egui::Key::Space)
                    });

                if focused && had_popup && (tab_pressed || backtab_pressed) {
                    ui.input_mut(|input| {
                        input.consume_key(egui::Modifiers::NONE, egui::Key::Tab);
                        input.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab);
                    });
                }

                let keys = AssistKeys {
                    up: focused && up_pressed && !down_pressed,
                    down: focused && down_pressed && !up_pressed,
                    backtab: focused && had_popup && backtab_pressed && !tab_pressed,
                    tab: focused && had_popup && tab_pressed && !backtab_pressed,
                    enter: enter_pressed && (focused || response.lost_focus()),
                    escape: escape_pressed && (focused || had_popup),
                    click_row: None,
                };
                let route_key = keys.enter
                    || keys.escape
                    || keys.tab
                    || keys.backtab
                    || (had_popup && (keys.up || keys.down));

                if route_key {
                    let tab_candidate = (keys.tab && popup.is_some())
                        .then(|| popup.as_ref().and_then(|state| state.selected_row().cloned()))
                        .flatten();
                    match route_assist_keys(&self.input, cursor, &mut popup, keys) {
                        AssistKeyAction::Submit => {
                            self.submit_input();
                            popup = None;
                            refocus = true;
                        }
                        AssistKeyAction::Accept {
                            input: new_input,
                            cursor: new_cursor,
                        } => {
                            accept = Some((new_input, new_cursor));
                            accepted_row = tab_candidate;
                            refocus = true;
                        }
                        AssistKeyAction::Dismiss => {
                            popup = None;
                            refocus = true;
                        }
                        AssistKeyAction::ClearInput => {
                            self.clear_input();
                            popup = None;
                            refocus = true;
                        }
                        AssistKeyAction::None => {
                            refocus = true;
                        }
                    }
                } else if open_assist {
                    popup = self.capability_filtered_popup(popup_for_input_ranked(
                        &self.input,
                        cursor,
                        &self.browser.constants_catalog,
                        &vars,
                        true,
                        &capabilities,
                        &self.usage,
                        now_secs,
                    ));
                    refocus = true;
                } else if focused && (up_pressed || down_pressed) {
                    // Popup closed: retain history recall on Up/Down.
                    let up = up_pressed && !down_pressed;
                    if let Some((cursor_index, recalled)) =
                        recall_history(&self.session.entries, self.history_cursor, up)
                    {
                        self.history_cursor = Some(cursor_index);
                        self.input = recalled;
                        cursor = self.input.len();
                        self.refresh_diagnostics();
                        set_editor_cursor(ui.ctx(), &self.input, self.input.len());
                    }
                    refocus = true;
                }

                if keys_enabled && accept.is_none() {
                    if let Some(state) = popup.as_ref() {
                        if let Some(clicked) = assist_popup::assist_popup_ui(ui, &response, state) {
                            let clicked_row = popup
                                .as_ref()
                                .and_then(|state| state.rows.get(clicked).cloned());
                            let action = route_assist_keys(
                                &self.input,
                                cursor,
                                &mut popup,
                                AssistKeys {
                                    click_row: Some(clicked),
                                    ..Default::default()
                                },
                            );
                            if let AssistKeyAction::Accept {
                                input: new_input,
                                cursor: new_cursor,
                            } = action
                            {
                                accept = Some((new_input, new_cursor));
                                accepted_row = clicked_row;
                            }
                            refocus = true;
                        }
                    }
                }

                if let Some((new_input, new_cursor)) = accept {
                    self.input = new_input;
                    cursor = new_cursor;
                    self.history_cursor = None;
                    popup = None;
                    if let Some(row) = accepted_row.take() {
                        self.record_completion_use(&row);
                    }
                    set_editor_cursor(ui.ctx(), &self.input, new_cursor);
                    self.refresh_diagnostics();
                    refocus = true;
                }

                if focus_lost && popup.is_some() {
                    // Focus moved elsewhere without selecting a row: drop the
                    // popup so a later Tab/click cannot accept a stale span.
                    popup = None;
                }

                if let Some(diagnostic) = self.diagnostics.first() {
                    ui.add_space(2.0);
                    match diagnostic_tone(self.diagnostic_submitted) {
                        DiagnosticTone::Hint => {
                            ui.weak(diagnostic.message.as_str());
                            if let Some(hint) = &diagnostic.hint {
                                ui.weak(hint.as_str());
                            }
                        }
                        DiagnosticTone::Error => {
                            ui.add(egui::Label::new(
                                egui::RichText::new(format!(
                                    "Error: {}",
                                    diagnostic.message.as_str()
                                ))
                                .color(ui.visuals().error_fg_color)
                                .strong(),
                            ));
                            if let Some(hint) = &diagnostic.hint {
                                ui.colored_label(ui.visuals().error_fg_color, hint.as_str());
                            }
                        }
                    }
                }

                let mut quick_fixes = if self.diagnostics.is_empty() {
                    Vec::new()
                } else {
                    let raw_prefix = self.active_raw_prefix();
                    quick_fixes_for_diagnostics_with_prefix(
                        &self.input,
                        &self.diagnostics,
                        &self.browser.constants_catalog,
                        &raw_prefix,
                    )
                };
                if !self.active_backend_supports(BackendFeature::UnitsConversions) {
                    quick_fixes.retain(|fix| {
                        !matches!(
                            fix.kind,
                            QuickFixKind::ConversionTarget | QuickFixKind::UnitTypo
                        )
                    });
                }
                let mut clicked_quick_fix = None;
                if !quick_fixes.is_empty() {
                    ui.add_space(2.0);
                    let accent = ui.visuals().hyperlink_color;
                    let mut buttons = Vec::new();
                    ui.horizontal_wrapped(|ui| {
                        for fix in &quick_fixes {
                            let response = ui
                                .add(egui::Button::new(
                                    egui::RichText::new(fix.label.as_str()).color(accent),
                                ))
                                .on_hover_text(fix.tooltip.as_str());
                            buttons.push(response.rect);
                            if response.clicked() {
                                clicked_quick_fix = Some((fix.new_input.clone(), fix.cursor));
                            }
                        }
                    });
                    ui.ctx().data_mut(|data| {
                        data.insert_temp(quick_fix_buttons_id(), buttons);
                    });
                } else {
                    ui.ctx().data_mut(|data| {
                        data.remove::<Vec<egui::Rect>>(quick_fix_buttons_id());
                    });
                }
                if let Some((new_input, new_cursor)) = clicked_quick_fix {
                    self.apply_quick_fix_edit(&new_input, new_cursor);
                    set_editor_cursor(ui.ctx(), &self.input, new_cursor);
                    cursor = new_cursor;
                    popup = None;
                    refocus = true;
                }

                let capabilities = self.active_capabilities();
                let raw_prefix = self.active_raw_prefix();
                let mut inline = inline_help_with_prefix(
                    &self.input,
                    cursor,
                    &self.browser.constants_catalog,
                    &raw_prefix,
                );
                if inline.is_none()
                    && !capabilities.supports(BackendFeature::PhysicalConstants)
                {
                    if let Some(token) = unsupported_constant_token(&self.input, cursor) {
                        let message = self.active_unsupported_message(
                            BackendFeature::PhysicalConstants,
                        );
                        inline = Some(crate::assist::InlineHelp {
                            token: token.clone(),
                            kind: AssistKind::Constant,
                            signature: None,
                            description: message.clone(),
                            example: None,
                            value: None,
                            units: None,
                            value_units: None,
                            provenance: None,
                            text: token,
                        });
                    }
                }
                if let Some(mut help) = inline {
                    let unsupported_feature = match help.kind {
                        AssistKind::Unit
                            if !capabilities.supports(BackendFeature::UnitsConversions) =>
                        {
                            Some(BackendFeature::UnitsConversions)
                        }
                        AssistKind::Constant
                            if !capabilities.supports(BackendFeature::PhysicalConstants) =>
                        {
                            Some(BackendFeature::PhysicalConstants)
                        }
                        _ => None,
                    };
                    if let Some(feature) = unsupported_feature {
                        help.text.push_str(" · ");
                        help.text.push_str(&self.active_unsupported_message(feature));
                    }
                    ui.add_space(2.0);
                    let strip = ui
                        .add(
                            egui::Label::new(egui::RichText::new(help.text()).weak())
                                .truncate()
                                .selectable(false)
                                .show_tooltip_when_elided(false),
                        )
                        .on_hover_text(help.text());
                    ui.ctx().data_mut(|data| {
                        data.insert_temp(inline_help_rect_id(), strip.rect);
                    });
                } else {
                    ui.ctx().data_mut(|data| {
                        data.remove::<egui::Rect>(inline_help_rect_id());
                    });
                }

                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::Label::new(
                        egui::RichText::new(
                            "Enter evaluate · Ctrl+Space assist · Tab accept when open · F1 help · Esc dismiss/clear",
                        )
                        .weak()
                        .small(),
                    ));
                    ui.add(egui::Label::new(
                        egui::RichText::new(
                            "Tab/Shift+Tab move focus when assist closed · Up/Down select/history",
                        )
                        .weak()
                        .small(),
                    ));
                });

                self.assist_popup = popup;
                if self.assist_popup.is_none() {
                    assist_popup::clear_popup_rect(ui.ctx());
                    assist_popup::clear_assist_scroll(ui.ctx());
                }
                self.last_cursor_byte = cursor.min(self.input.len());

                if picker_escape {
                    refocus = true;
                }
                if !self.settings_open
                    && (self.result_unit_picker.is_none() || picker_escape)
                    && (refocus || self.focus_input)
                {
                    if !response.has_focus() {
                        response.request_focus();
                    }
                    self.focus_input = false;
                }
                // Persist the focus-lock filter for the next pass's Tab
                // resolution, matching the settled popup state.
                let popup_open = self.assist_popup.is_some();
                ui.memory_mut(|memory| {
                    memory.set_focus_lock_filter(input_id(), editor_event_filter(popup_open));
                });
            });
        self.tour_targets.insert(
            super::tour::TourTarget::InputCard,
            frame_response.response.rect,
        );
    }

    /// Recompile the cached live preview when the input buffer changed.
    pub(super) fn sync_compiled_input(&mut self) {
        if self.input.trim().is_empty() {
            self.compiled_input = None;
        } else if self
            .compiled_input
            .as_ref()
            .map(|(text, _)| text != &self.input)
            .unwrap_or(true)
        {
            let lowered = self.lower_active(&self.input).map(compiled_from_lowered);
            self.compiled_input = Some((self.input.clone(), lowered));
        }
    }

    fn lower_active(
        &self,
        input: &str,
    ) -> Result<crate::cas::LoweredCalculation, Vec<crate::mathlang::diagnostics::Diagnostic>> {
        self.lower_input_active(input)
    }

    fn capability_filtered_popup(&self, popup: Option<AssistPopup>) -> Option<AssistPopup> {
        let capabilities = self.active_capabilities();
        if capabilities.supports(BackendFeature::UnitsConversions) {
            return popup;
        }
        let mut popup = popup?;
        if popup.mode == PopupMode::Units {
            popup.rows.clear();
            popup.selected = 0;
            popup.note = Some(self.active_unsupported_message(BackendFeature::UnitsConversions));
            return Some(popup);
        }
        popup.rows.retain(|row| row.kind != AssistKind::Unit);
        if popup.rows.is_empty() && popup.note.is_none() {
            return None;
        }
        if popup.selected >= popup.rows.len() && !popup.rows.is_empty() {
            popup.selected = popup.rows.len() - 1;
        } else if popup.rows.is_empty() {
            popup.selected = 0;
        }
        Some(popup)
    }

    pub(super) fn current_help_context(&self, ctx: &egui::Context) -> help_panel::HelpContext {
        let cursor = editor_cursor_byte(ctx, &self.input);
        let raw_prefix = self.active_raw_prefix();
        help_panel::HelpContext::new(help_panel::context_key_for_with_prefix(
            &self.input,
            cursor,
            &raw_prefix,
        ))
    }

    pub(super) fn apply_example(&mut self, example: &str) {
        self.input = example.to_string();
        self.diagnostics.clear();
        self.diagnostic_submitted = false;
        self.history_cursor = None;
        self.assist_popup = None;
        self.refresh_diagnostics();
        self.pending_cursor = Some(self.input.len());
        self.focus_input = true;
    }

    pub(super) fn apply_template(&mut self, ctx: &egui::Context, template: &Template) {
        let cursor = editor_cursor_byte(ctx, &self.input).unwrap_or(self.input.len());
        let (text, cursor) = insert_template(&self.input, cursor, template);
        self.input = text;
        self.diagnostics.clear();
        self.diagnostic_submitted = false;
        self.history_cursor = None;
        self.assist_popup = None;
        self.refresh_diagnostics();
        self.pending_cursor = Some(cursor);
        self.focus_input = true;
    }

    /// Apply a quick-fix rewrite to the editor only: update the draft, place
    /// the cursor, refresh the live preview and diagnostics, and focus the
    /// editor. Never evaluates, submits, or changes history/selection.
    pub(super) fn apply_quick_fix_edit(&mut self, new_input: &str, cursor: usize) {
        self.input = new_input.to_string();
        self.diagnostics.clear();
        self.diagnostic_submitted = false;
        self.history_cursor = None;
        self.assist_popup = None;
        self.refresh_diagnostics();
        self.pending_cursor = Some(cursor);
        self.focus_input = true;
    }

    pub(super) fn refresh_diagnostics(&mut self) {
        self.diagnostic_submitted = false;
        if self.input.trim().is_empty() {
            self.compiled_input = None;
            self.diagnostics.clear();
            return;
        }
        self.sync_compiled_input();
        let diagnostics = match &self
            .compiled_input
            .as_ref()
            .expect("compiled input cached")
            .1
        {
            Ok(_) => Vec::new(),
            Err(diagnostics) => diagnostics.clone(),
        };
        self.diagnostics = diagnostics;
    }

    pub(super) fn clear_input(&mut self) {
        self.input.clear();
        self.diagnostics.clear();
        self.diagnostic_submitted = false;
        self.compiled_input = None;
        self.history_cursor = None;
        self.assist_popup = None;
        self.result_unit_picker = None;
        self.pending_cursor = None;
    }

    fn submit_input(&mut self) {
        let trimmed = self.input.trim().to_string();
        if trimmed.is_empty() {
            self.diagnostics.clear();
            self.diagnostic_submitted = false;
            return;
        }
        if self.try_submit_inspect_command(&trimmed) {
            return;
        }
        let lowered = self
            .compiled_input
            .as_ref()
            .filter(|(text, _)| text == &trimmed)
            .map(|(_, lowered)| lowered.clone())
            .unwrap_or_else(|| self.lower_active(&trimmed).map(compiled_from_lowered));
        match lowered {
            Ok(compiled) => {
                self.submit_compiled(trimmed, compiled);
                self.clear_input();
            }
            Err(diagnostics) => {
                self.diagnostics = diagnostics.clone();
                self.diagnostic_submitted = true;
                self.compiled_input = Some((self.input.clone(), Err(diagnostics)));
            }
        }
    }

    /// Submit derived input from a result-card action using the normal
    /// pending-entry/bridge path without touching editor input, diagnostics,
    /// focus, or assist state.
    pub(crate) fn submit_derived_input(&mut self, derived: String) {
        let trimmed = derived.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        if let Ok(compiled) = self.lower_active(&trimmed).map(compiled_from_lowered) {
            self.submit_compiled(trimmed, compiled);
        }
    }

    fn submit_compiled(&mut self, trimmed: String, compiled: crate::mathlang::CompiledCalculation) {
        // Any new submission changes the selected card; retire a picker that
        // was opened for the previous result so it cannot float over or
        // convert the previously displayed entry.
        self.result_unit_picker = None;
        let backend = self.active_backend;
        if matches!(
            compiled.kind,
            CalculationKind::Assignment { .. }
                | CalculationKind::Constant { .. }
                | CalculationKind::RawSage
        ) {
            // Assignments, declared constants, and raw code can mutate the
            // session namespace, so retire cached expression results (including
            // pending requests submitted under the previous revision).
            self.invalidate_result_cache();
        }
        let cache_key = matches!(compiled.kind, CalculationKind::Expression).then(|| {
            super::result_cache::ResultCacheKey::new(
                backend,
                self.session_revision,
                compiled.sage_code.clone(),
            )
        });
        let id = self.session.next_id;
        if let Some(key) = cache_key.as_ref() {
            if let Some(result) = self.result_cache.get(key) {
                self.session
                    .push_pending_for_backend(id, trimmed, &compiled, backend);
                let background = plot_style(&self.active_scheme()).background;
                let error_label = self.registry.error_label(backend);
                let outcome = super::outcome_from_result_for_backend_with_error_label(
                    &compiled.kind,
                    Ok(result),
                    background,
                    error_label.as_str(),
                );
                self.session.complete(id, outcome);
                let _ = super::save_history(&super::data_dir(), &self.session.history_for_save());
                return;
            }
        }
        let plot_path = if compiled.kind == CalculationKind::Plot {
            Some(
                self.plot_dir
                    .join(format!("{id}.png"))
                    .to_string_lossy()
                    .into_owned(),
            )
        } else {
            None
        };
        let (kind, _) = eval_target(&compiled.kind);

        let style = plot_style(&self.active_scheme());
        let plot_style_field = if kind == EvalKind::Plot {
            self.pending_plot_backgrounds.insert(id, style.background);
            Some(style)
        } else {
            None
        };

        let plot_params = if compiled.kind == CalculationKind::Plot {
            let session_names = session_var_names(&self.session.entries);
            super::plot_integration::plot_params_for_submission(&trimmed, &session_names)
        } else {
            None
        };
        let request =
            request_from_compiled(id, &compiled, plot_path, plot_style_field, plot_params);
        self.session
            .push_pending_for_backend(id, trimmed, &compiled, backend);
        if let Some(key) = cache_key {
            self.pending_result_keys.insert(id, key);
        }
        self.bridge.submit(request);
    }
}

fn editor_event_filter(popup_open: bool) -> egui::EventFilter {
    egui::EventFilter {
        tab: popup_open,
        horizontal_arrows: true,
        vertical_arrows: true,
        escape: true,
    }
}

fn raw_tab_direction(input: &egui::InputState) -> Option<egui::FocusDirection> {
    let mut tab = false;
    let mut backtab = false;
    for event in &input.events {
        if let egui::Event::Key {
            key: egui::Key::Tab,
            pressed: true,
            modifiers,
            ..
        } = event
        {
            if modifiers.shift {
                backtab = true;
            } else {
                tab = true;
            }
        }
    }
    match (tab, backtab) {
        (true, false) => Some(egui::FocusDirection::Next),
        (false, true) => Some(egui::FocusDirection::Previous),
        _ => None,
    }
}

fn unsupported_constant_token(input: &str, cursor: usize) -> Option<String> {
    let (word, start) = help_panel::current_word(input, cursor);
    if word.is_empty() {
        return None;
    }
    input[..start].ends_with('#').then(|| format!("#{word}"))
}

/// Visual treatment for inline diagnostics: live typing hints stay muted,
/// while an error from pressing Enter becomes prominent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticTone {
    Hint,
    Error,
}

pub fn diagnostic_tone(submitted_error: bool) -> DiagnosticTone {
    if submitted_error {
        DiagnosticTone::Error
    } else {
        DiagnosticTone::Hint
    }
}

#[cfg(test)]
#[path = "input_tests.rs"]
mod tests;
