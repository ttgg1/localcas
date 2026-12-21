use crate::help::{self, Completion, Template};
use crate::mathlang::CalculationKind;

use super::{HistoryEntry, Outcome};

/// Which help entry the contextual help panel should display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HelpContext {
    pub key: &'static str,
}

impl HelpContext {
    pub fn new(key: &'static str) -> Self {
        Self { key }
    }
}

impl Default for HelpContext {
    fn default() -> Self {
        Self { key: "quick_start" }
    }
}

/// Actions collected while rendering the shared help panel.
///
/// The caller applies them after the panel has been drawn (for example in the
/// rail or the Calculator desk drawer).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HelpActions {
    pub load_example: Option<String>,
    pub insert_template: Option<&'static Template>,
    pub open_examples: bool,
    pub open_formulas: bool,
    pub open_constants: bool,
    pub open_guide: bool,
    pub start_tour: bool,
}

/// Completion popup state for the current input word.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CompletionState {
    pub candidates: Vec<Completion>,
    pub selected: usize,
    pub word_start: usize,
}

impl CompletionState {
    pub fn selected_completion(&self) -> Option<&Completion> {
        self.candidates.get(self.selected)
    }

    /// Move the selection forward or backward, wrapping at the ends.
    pub fn cycle(&mut self, backwards: bool) {
        let len = self.candidates.len();
        if len == 0 {
            return;
        }
        self.selected %= len;
        if backwards {
            self.selected = (self.selected + len - 1) % len;
        } else {
            self.selected = (self.selected + 1) % len;
        }
    }

    /// Replace the current word up to the cursor with the selected candidate.
    pub fn accept(&self, input: &str, cursor_byte: usize) -> Option<(String, usize)> {
        let candidate = self.selected_completion()?;
        Some(replace_completion(
            input,
            cursor_byte,
            self.word_start,
            &candidate.text,
        ))
    }
}

/// Render the shared contextual help panel.
///
/// Used by the right help rail and reusable by the Calculator desk drawer.
/// Interactions are collected into `actions`; the caller applies them after
/// drawing.
pub fn help_panel(
    ui: &mut egui::Ui,
    context: &HelpContext,
    actions: &mut HelpActions,
) -> egui::Rect {
    let entry = help::entry(context.key).unwrap_or_else(help::quick_start);

    let output = egui::ScrollArea::vertical()
        .id_salt("localcas_help_panel")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.heading(entry.title);
            ui.weak(entry.category);
            ui.add_space(2.0);
            ui.add(egui::Label::new(entry.summary).wrap());

            ui.add_space(6.0);
            if ui
                .button("Guided tour")
                .on_hover_text("Replay the guided tour from the beginning")
                .clicked()
            {
                actions.start_tour = true;
            }

            ui.add_space(8.0);
            ui.strong("Syntax");
            for form in entry.syntax {
                ui.add(egui::Label::new(egui::RichText::new(*form).monospace()).wrap());
            }

            ui.add_space(8.0);
            ui.strong("Sage:");
            ui.add(egui::Label::new(egui::RichText::new(entry.sage_equivalent).monospace()).wrap());

            if !entry.examples.is_empty() {
                ui.add_space(8.0);
                ui.strong("Examples");
                for example in entry.examples {
                    let button = egui::Button::new(egui::RichText::new(example.input).monospace());
                    if ui.add(button).clicked() {
                        actions.load_example = Some(example.input.to_string());
                    }
                }
            }

            if let Some(note) = entry.note {
                ui.add_space(8.0);
                ui.add(egui::Label::new(egui::RichText::new(note).weak()).wrap());
            }

            ui.add_space(8.0);
            ui.separator();
            ui.strong("Collections");
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("Browse examples")
                    .on_hover_text("Open the curated examples catalog")
                    .clicked()
                {
                    actions.open_examples = true;
                }
                if ui
                    .button("Formula collection")
                    .on_hover_text("Browse the physics & math formula collection")
                    .clicked()
                {
                    actions.open_formulas = true;
                }
                if ui
                    .button("Constants catalog")
                    .on_hover_text(
                        "Browse Sage mathematical constants and SciPy physical constants",
                    )
                    .clicked()
                {
                    actions.open_constants = true;
                }
                if ui
                    .button("Guide & reference")
                    .on_hover_text("Browse the offline in-app Guide and reference topics")
                    .clicked()
                {
                    actions.open_guide = true;
                }
            });

            ui.add_space(8.0);
            ui.strong("Templates");
            ui.horizontal_wrapped(|ui| {
                for template in help::templates() {
                    let button = egui::Button::new(template.label);
                    let response = ui.add(button).on_hover_text(format!(
                        "Insert `{}` … `{}`",
                        template.before, template.after
                    ));
                    if response.clicked() {
                        actions.insert_template = Some(template);
                    }
                }
            });
        });
    output.inner_rect
}

/// Clamp a byte offset to the nearest char boundary at or before it.
pub fn clamp_char_boundary_down(input: &str, offset: usize) -> usize {
    let mut offset = offset.min(input.len());
    while offset > 0 && !input.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

/// Convert a character index from a text cursor into a clamped byte offset.
pub fn byte_offset_from_char(input: &str, char_index: usize) -> usize {
    input
        .char_indices()
        .nth(char_index)
        .map(|(byte, _)| byte)
        .unwrap_or(input.len())
}

/// Convert a byte offset into a character index for setting a text cursor.
pub fn char_index_from_byte(input: &str, byte_offset: usize) -> usize {
    let byte = clamp_char_boundary_down(input, byte_offset);
    input[..byte].chars().count()
}

/// Identifier prefix immediately before the cursor, plus its byte start.
///
/// Word characters are ASCII alphanumerics/underscore and alphabetic letters
/// (including Greek). Mid-character byte offsets snap back to a char boundary.
pub fn current_word(input: &str, cursor_byte: usize) -> (String, usize) {
    let cursor = clamp_char_boundary_down(input, cursor_byte);
    let mut start = cursor;
    for (index, ch) in input[..cursor].char_indices().rev() {
        if is_word_char(ch) {
            start = index;
        } else {
            break;
        }
    }
    (input[start..cursor].to_string(), start)
}

fn is_word_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch.is_alphabetic()
}

/// Insert `before` at the cursor and `after` right after it.
///
/// Returns the new text and the byte cursor position immediately after
/// `before` (between the prefix and suffix placeholders).
pub fn insert_template(input: &str, cursor_byte: usize, template: &Template) -> (String, usize) {
    let cursor = clamp_char_boundary_down(input, cursor_byte);
    let mut out = String::with_capacity(input.len() + template.before.len() + template.after.len());
    out.push_str(&input[..cursor]);
    out.push_str(template.before);
    out.push_str(template.after);
    out.push_str(&input[cursor..]);
    (out, cursor + template.before.len())
}

/// Resolve the help context key for the current input and cursor position.
pub fn context_key_for(input: &str, cursor_byte: Option<usize>) -> &'static str {
    if input.trim().is_empty() {
        return "quick_start";
    }
    if input.trim_start().starts_with("sage:") {
        return "raw_sage";
    }
    help::context_key(input, cursor_byte.unwrap_or(input.len()))
}

/// Collect unique session variable and constant names from successful history
/// entries in order.
pub fn session_var_names(entries: &[HistoryEntry]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut names = Vec::new();
    for entry in entries {
        if !matches!(&entry.outcome, Outcome::Value { .. } | Outcome::Plot { .. }) {
            continue;
        }
        let name = match &entry.kind {
            CalculationKind::Assignment { name } | CalculationKind::Constant { name } => name,
            _ => continue,
        };
        if !name.is_empty() && seen.insert(name.clone()) {
            names.push(name.clone());
        }
    }
    names
}

/// Build a completion popup state for `word`, or `None` if nothing matches.
pub fn build_completion_state(
    word: &str,
    word_start: usize,
    session_vars: &[String],
) -> Option<CompletionState> {
    let candidates = help::completions(word, session_vars);
    if candidates.is_empty() {
        None
    } else {
        Some(CompletionState {
            candidates,
            selected: 0,
            word_start,
        })
    }
}

/// Refresh the completion popup while keeping the selection when the word and
/// candidate list are unchanged (so Tab/arrow cycling survives repaints).
pub fn update_completion_state(
    existing: Option<CompletionState>,
    word: &str,
    word_start: usize,
    session_vars: &[String],
) -> Option<CompletionState> {
    let next = build_completion_state(word, word_start, session_vars)?;
    if let Some(mut current) = existing {
        if current.word_start == next.word_start && current.candidates == next.candidates {
            current.selected = current
                .selected
                .min(current.candidates.len().saturating_sub(1));
            return Some(current);
        }
    }
    Some(next)
}

/// Key presses relevant to completion popup routing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CompletionKeys {
    pub enter: bool,
    pub escape: bool,
    pub tab: bool,
    pub backtab: bool,
}

/// Outcome of routing completion-related keys for one editor frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompletionKeyAction {
    None,
    Submit,
    Accept { input: String, cursor: usize },
    ClearInput,
}

/// Route completion popup keys without UI state.
///
/// Plain typing never opens or accepts completions: the popup is only created
/// by an explicit Tab/Shift+Tab, and Enter always submits the calculation.
/// Tab opens the popup or cycles candidates (accepting a sole candidate);
/// Shift+Tab moves backward; Escape dismisses the popup before clearing input.
pub fn route_completion_keys(
    input: &str,
    cursor_byte: usize,
    completion: &mut Option<CompletionState>,
    keys: CompletionKeys,
    session_vars: &[String],
) -> CompletionKeyAction {
    if keys.enter {
        *completion = None;
        return CompletionKeyAction::Submit;
    }
    if keys.tab || keys.backtab {
        let backwards = keys.backtab && !keys.tab;
        if let Some(state) = completion.as_mut() {
            if state.candidates.len() <= 1 {
                let accepted = state.accept(input, cursor_byte);
                *completion = None;
                return match accepted {
                    Some((input, cursor)) => CompletionKeyAction::Accept { input, cursor },
                    None => CompletionKeyAction::None,
                };
            }
            state.cycle(backwards);
            return CompletionKeyAction::None;
        }
        let (word, word_start) = current_word(input, cursor_byte);
        let Some(mut state) = build_completion_state(&word, word_start, session_vars) else {
            return CompletionKeyAction::None;
        };
        if state.candidates.len() <= 1 {
            let accepted = state.accept(input, cursor_byte);
            return match accepted {
                Some((input, cursor)) => CompletionKeyAction::Accept { input, cursor },
                None => CompletionKeyAction::None,
            };
        }
        if backwards {
            state.selected = state.candidates.len() - 1;
        }
        *completion = Some(state);
        return CompletionKeyAction::None;
    }
    if keys.escape {
        if completion.is_some() {
            *completion = None;
            return CompletionKeyAction::None;
        }
        return CompletionKeyAction::ClearInput;
    }
    CompletionKeyAction::None
}

/// Replace `word_start..cursor` with `replacement`, returning the new text and
/// cursor byte position after the replacement.
pub fn replace_completion(
    input: &str,
    cursor_byte: usize,
    word_start: usize,
    replacement: &str,
) -> (String, usize) {
    let cursor = clamp_char_boundary_down(input, cursor_byte);
    let start = clamp_char_boundary_down(input, word_start.min(cursor));
    let mut out = String::with_capacity(input.len() + replacement.len());
    out.push_str(&input[..start]);
    out.push_str(replacement);
    out.push_str(&input[cursor..]);
    (out, start + replacement.len())
}

#[cfg(test)]
#[path = "help_panel_tests.rs"]
mod tests;
