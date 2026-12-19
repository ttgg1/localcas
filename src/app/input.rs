use crate::help::Template;
use crate::mathlang::{compile, CalculationKind};
use crate::sage::{EvalKind, EvalRequest};

use super::scheme::{math_style, plot_style};

use super::help_panel::{
    self, byte_offset_from_char, char_index_from_byte, insert_template, route_completion_keys,
    session_var_names, CompletionKeyAction, CompletionKeys, CompletionState,
};
use super::preview;
use super::{HistoryEntry, LocalCasApp};

pub(super) fn input_id() -> egui::Id {
    egui::Id::unique("localcas-input")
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

fn completion_popup_ui(
    ui: &egui::Ui,
    response: &egui::Response,
    state: &CompletionState,
) -> Option<usize> {
    let mut clicked = None;
    let width = response.rect.width().max(160.0);
    let below = response.rect.bottom() + 2.0;
    let space_below = ui.ctx().content_rect().bottom() - below;
    let (pivot, position) = if space_below >= 140.0 {
        (
            egui::Align2::LEFT_TOP,
            egui::pos2(response.rect.left(), below),
        )
    } else {
        (
            egui::Align2::LEFT_BOTTOM,
            egui::pos2(response.rect.left(), response.rect.top() - 2.0),
        )
    };
    egui::Area::new(egui::Id::unique("localcas-completion-popup"))
        .order(egui::Order::Foreground)
        .pivot(pivot)
        .fixed_pos(position)
        .movable(false)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_min_width(width);
                ui.set_max_width(width);
                egui::ScrollArea::vertical()
                    .id_salt("localcas-completion-candidates")
                    .max_height(220.0)
                    .show(ui, |ui| {
                        for (index, candidate) in state.candidates.iter().enumerate() {
                            let label = format!("{}  —  {}", candidate.text, candidate.detail);
                            let row = egui::Button::selectable(index == state.selected, label)
                                .min_size(egui::vec2(ui.available_width(), 0.0));
                            if ui.add(row).clicked() {
                                clicked = Some(index);
                            }
                        }
                    });
            });
        });
    clicked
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
                    let preview_rect =
                        preview::show_input_preview(ui, &mut self.renderer, compiled, &style);
                    self.tour_targets
                        .insert(super::tour::TourTarget::Preview, preview_rect);
                }
                ui.add_space(6.0);

                let input_focused = ui.memory(|memory| memory.has_focus(input_id()));
                let keys_enabled = !self.settings_open;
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

                let output = egui::TextEdit::singleline(&mut self.input)
                    .id(input_id())
                    .event_filter(egui::EventFilter {
                        tab: true,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: false,
                    })
                    .font(egui::TextStyle::Monospace)
                    .hint_text("Type a calculation…")
                    .desired_width(f32::INFINITY)
                    .margin(egui::Margin::symmetric(8, 6))
                    .show(ui);
                let cursor_char = output.cursor_range.map(|range| range.primary.index.0);
                let response = output.response.response;
                let cursor_byte = cursor_char
                    .map(|index| byte_offset_from_char(&self.input, index))
                    .or_else(|| editor_cursor_byte(ui.ctx(), &self.input));
                let cursor = cursor_byte.unwrap_or(self.input.len());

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

                if response.changed() {
                    self.history_cursor = None;
                    self.refresh_diagnostics();
                    // Plain typing closes any popup and never opens one.
                    self.completion = None;
                }

                let mut completion = self.completion.take();
                let mut accept: Option<(String, usize)> = None;
                let mut refocus = false;
                let focused = response.has_focus();
                let vars = session_var_names(&self.session.entries);
                let route_keys = CompletionKeys {
                    enter: enter_pressed && (focused || response.lost_focus()),
                    escape: escape_pressed,
                    tab: focused && tab_pressed,
                    backtab: focused && backtab_pressed,
                };

                if route_keys.enter || route_keys.escape || route_keys.tab || route_keys.backtab {
                    if route_keys.tab || route_keys.backtab {
                        ui.input_mut(|input| {
                            input.consume_key(egui::Modifiers::NONE, egui::Key::Tab);
                            input.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab);
                        });
                    }
                    match route_completion_keys(
                        &self.input,
                        cursor,
                        &mut completion,
                        route_keys,
                        &vars,
                    ) {
                        CompletionKeyAction::Submit => {
                            self.submit_input();
                            completion = None;
                            refocus = true;
                        }
                        CompletionKeyAction::Accept {
                            input: new_input,
                            cursor: new_cursor,
                        } => {
                            accept = Some((new_input, new_cursor));
                            refocus = true;
                        }
                        CompletionKeyAction::ClearInput => {
                            self.clear_input();
                            completion = None;
                            refocus = true;
                        }
                        CompletionKeyAction::None => {
                            refocus = true;
                        }
                    }
                } else if focused && (up_pressed || down_pressed) {
                    if let Some(state) = completion.as_mut() {
                        state.cycle(up_pressed && !down_pressed);
                    } else {
                        let up = up_pressed && !down_pressed;
                        if let Some((cursor_index, recalled)) =
                            recall_history(&self.session.entries, self.history_cursor, up)
                        {
                            self.history_cursor = Some(cursor_index);
                            self.input = recalled;
                            self.refresh_diagnostics();
                            set_editor_cursor(ui.ctx(), &self.input, self.input.len());
                        }
                    }
                    refocus = true;
                }

                if keys_enabled && accept.is_none() {
                    if let Some(state) = completion.as_ref() {
                        if let Some(clicked) = completion_popup_ui(ui, &response, state) {
                            let mut chosen = state.clone();
                            chosen.selected = clicked;
                            accept = chosen.accept(&self.input, cursor);
                            refocus = true;
                        }
                    }
                }

                if let Some((new_input, new_cursor)) = accept {
                    self.input = new_input;
                    self.history_cursor = None;
                    completion = None;
                    set_editor_cursor(ui.ctx(), &self.input, new_cursor);
                    self.refresh_diagnostics();
                    refocus = true;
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

                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.weak("Enter evaluate · Tab complete · F1 help · Esc clear");
                    ui.weak("Up/Down history");
                });

                self.completion = completion;

                if !self.settings_open && (refocus || self.focus_input) {
                    response.request_focus();
                    self.focus_input = false;
                }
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
            self.compiled_input = Some((self.input.clone(), compile(&self.input)));
        }
    }

    pub(super) fn current_help_context(&self, ctx: &egui::Context) -> help_panel::HelpContext {
        let cursor = editor_cursor_byte(ctx, &self.input);
        help_panel::HelpContext::new(help_panel::context_key_for(&self.input, cursor))
    }

    pub(super) fn apply_example(&mut self, example: &str) {
        self.input = example.to_string();
        self.diagnostics.clear();
        self.diagnostic_submitted = false;
        self.history_cursor = None;
        self.completion = None;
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
        self.completion = None;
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

    fn clear_input(&mut self) {
        self.input.clear();
        self.diagnostics.clear();
        self.diagnostic_submitted = false;
        self.compiled_input = None;
        self.history_cursor = None;
        self.completion = None;
        self.pending_cursor = None;
    }

    fn submit_input(&mut self) {
        let trimmed = self.input.trim().to_string();
        if trimmed.is_empty() {
            self.diagnostics.clear();
            self.diagnostic_submitted = false;
            return;
        }
        match compile(&trimmed) {
            Ok(compiled) => {
                let id = self.session.next_id;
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
                let (kind, name) = eval_target(&compiled.kind);

                let style = plot_style(&self.active_scheme());
                let plot_style_field = if kind == EvalKind::Plot {
                    self.pending_plot_backgrounds.insert(id, style.background);
                    Some(style)
                } else {
                    None
                };

                self.session.push_pending(id, trimmed, &compiled);
                self.bridge.submit(EvalRequest {
                    id,
                    kind,
                    code: compiled.sage_code,
                    name,
                    plot_path,
                    plot_style: plot_style_field,
                });
                self.clear_input();
            }
            Err(diagnostics) => {
                self.diagnostics = diagnostics.clone();
                self.diagnostic_submitted = true;
                self.compiled_input = Some((self.input.clone(), Err(diagnostics)));
            }
        }
    }
}

fn eval_target(kind: &CalculationKind) -> (EvalKind, Option<String>) {
    match kind {
        CalculationKind::Expression => (EvalKind::Expression, None),
        CalculationKind::Assignment { name } | CalculationKind::Constant { name } => {
            (EvalKind::Assignment, Some(name.clone()))
        }
        CalculationKind::Plot => (EvalKind::Plot, None),
        CalculationKind::RawSage => (EvalKind::Raw, None),
    }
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
mod tests {
    use super::*;
    use crate::app::{HistoryEntry, Outcome};
    use crate::mathlang::CalculationKind;

    fn entry_with_input(id: u64, input: &str) -> HistoryEntry {
        HistoryEntry {
            id,
            input: input.to_string(),
            latex: None,
            sage_display: String::new(),
            kind: CalculationKind::Expression,
            outcome: Outcome::Value {
                latex: None,
                text: String::new(),
                stdout: String::new(),
            },
            created_at_secs: id,
        }
    }

    #[test]
    fn recall_history_cycles_nonempty_inputs() {
        let entries = vec![
            entry_with_input(1, "a = 5"),
            entry_with_input(2, "int x dx"),
            entry_with_input(3, " "),
            entry_with_input(4, "sin(x)"),
        ];
        assert_eq!(
            recall_history(&entries, None, true),
            Some((3, "sin(x)".into()))
        );
        assert_eq!(
            recall_history(&entries, Some(3), true),
            Some((1, "int x dx".into()))
        );
        assert_eq!(
            recall_history(&entries, Some(1), true),
            Some((0, "a = 5".into()))
        );
        assert_eq!(
            recall_history(&entries, Some(0), false),
            Some((1, "int x dx".into()))
        );
        assert_eq!(recall_history(&entries, Some(3), false), None);
        assert_eq!(recall_history(&[], None, true), None);
    }

    #[test]
    fn diagnostic_tone_distinguishes_live_hint_from_submitted_error() {
        assert_eq!(diagnostic_tone(false), DiagnosticTone::Hint);
        assert_eq!(diagnostic_tone(true), DiagnosticTone::Error);
    }

    #[test]
    fn constant_kind_submits_as_assignment_with_name() {
        assert_eq!(
            eval_target(&CalculationKind::Constant { name: "phi".into() }),
            (crate::sage::EvalKind::Assignment, Some("phi".into()))
        );
        assert_eq!(
            eval_target(&CalculationKind::Assignment { name: "a".into() }),
            (crate::sage::EvalKind::Assignment, Some("a".into()))
        );
        assert_eq!(
            eval_target(&CalculationKind::Expression),
            (crate::sage::EvalKind::Expression, None)
        );
        assert_eq!(
            eval_target(&CalculationKind::Plot),
            (crate::sage::EvalKind::Plot, None)
        );
        assert_eq!(
            eval_target(&CalculationKind::RawSage),
            (crate::sage::EvalKind::Raw, None)
        );
    }

    #[test]
    fn completion_keys_enter_always_submits_without_opening_or_accepting() {
        let vars = vec!["a".to_string()];
        for input in ["pi", "e", "a", "s", "inf"] {
            let mut completion = None;
            let action = route_completion_keys(
                input,
                input.len(),
                &mut completion,
                CompletionKeys {
                    enter: true,
                    ..Default::default()
                },
                &vars,
            );
            assert_eq!(
                action,
                CompletionKeyAction::Submit,
                "`{input}` + Enter must evaluate, not complete"
            );
            assert!(
                completion.is_none(),
                "`{input}` + Enter must not open a completion popup"
            );
        }
    }

    #[test]
    fn completion_keys_tab_cycles_accepts_and_escape_dismisses() {
        // Multiple candidates: Tab opens the popup and selects the first one.
        let mut completion = None;
        let action = route_completion_keys(
            "s",
            1,
            &mut completion,
            CompletionKeys {
                tab: true,
                ..Default::default()
            },
            &[],
        );
        assert_eq!(action, CompletionKeyAction::None);
        let opened = completion.clone().expect("Tab opens popup for `s`");
        assert!(opened.candidates.len() > 1);
        assert_eq!(opened.selected, 0);

        route_completion_keys(
            "s",
            1,
            &mut completion,
            CompletionKeys {
                tab: true,
                ..Default::default()
            },
            &[],
        );
        assert_eq!(completion.as_ref().unwrap().selected, 1);
        route_completion_keys(
            "s",
            1,
            &mut completion,
            CompletionKeys {
                backtab: true,
                ..Default::default()
            },
            &[],
        );
        assert_eq!(completion.as_ref().unwrap().selected, 0);

        // Escape dismisses before clearing; a second Escape clears.
        let action = route_completion_keys(
            "s",
            1,
            &mut completion,
            CompletionKeys {
                escape: true,
                ..Default::default()
            },
            &[],
        );
        assert_eq!(action, CompletionKeyAction::None);
        assert!(completion.is_none());
        let action = route_completion_keys(
            "s",
            1,
            &mut completion,
            CompletionKeys {
                escape: true,
                ..Default::default()
            },
            &[],
        );
        assert_eq!(action, CompletionKeyAction::ClearInput);

        // Single candidate: Tab accepts the identical candidate directly.
        let mut completion = None;
        let action = route_completion_keys(
            "inf",
            3,
            &mut completion,
            CompletionKeys {
                tab: true,
                ..Default::default()
            },
            &[],
        );
        assert_eq!(
            action,
            CompletionKeyAction::Accept {
                input: "inf".to_string(),
                cursor: 3
            }
        );
        assert!(completion.is_none());

        // `pi`: sole candidate, Tab accepts identical text.
        let mut completion = None;
        let action = route_completion_keys(
            "pi",
            2,
            &mut completion,
            CompletionKeys {
                tab: true,
                ..Default::default()
            },
            &[],
        );
        assert_eq!(
            action,
            CompletionKeyAction::Accept {
                input: "pi".to_string(),
                cursor: 2
            }
        );

        // `e`: Tab opens the candidate list (including `e` itself).
        let mut completion = None;
        let action = route_completion_keys(
            "e",
            1,
            &mut completion,
            CompletionKeys {
                tab: true,
                ..Default::default()
            },
            &[],
        );
        assert_eq!(action, CompletionKeyAction::None);
        let popup = completion.expect("Tab opens popup for `e`");
        assert!(popup.candidates.iter().any(|c| c.text == "e"));

        // Session variable `a`: typing still never opens a popup; Tab exposes it.
        let vars = vec!["a".to_string()];
        let mut completion = None;
        let action = route_completion_keys(
            "a",
            1,
            &mut completion,
            CompletionKeys {
                enter: true,
                ..Default::default()
            },
            &vars,
        );
        assert_eq!(action, CompletionKeyAction::Submit);
        assert!(completion.is_none());

        let mut completion = None;
        let action = route_completion_keys(
            "a",
            1,
            &mut completion,
            CompletionKeys {
                tab: true,
                ..Default::default()
            },
            &vars,
        );
        assert_eq!(action, CompletionKeyAction::None);
        let popup = completion.expect("Tab opens popup for session variable `a`");
        assert!(popup.candidates.iter().any(|c| c.text == "a"));
    }
}
