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
mod tests {
    use super::*;
    use crate::app::{HistoryEntry, Outcome};
    use crate::help::{all_entries, templates};
    use crate::mathlang::CalculationKind;

    fn entry_with_outcome(id: u64, kind: CalculationKind, outcome: Outcome) -> HistoryEntry {
        HistoryEntry {
            id,
            input: String::new(),
            latex: None,
            sage_display: String::new(),
            kind,
            outcome,
            created_at_secs: id,
        }
    }

    fn succeeded() -> Outcome {
        Outcome::Value {
            latex: None,
            text: "5".to_string(),
            stdout: String::new(),
        }
    }

    #[test]
    fn current_word_handles_unicode_and_offsets() {
        assert_eq!(current_word("int x^2", 3), ("int".into(), 0));
        assert_eq!(current_word("sin(x", 3), ("sin".into(), 0));
        assert_eq!(current_word("π + x", 1), ("".into(), 0)); // mid-char offset clamps, no panic
        assert_eq!(current_word("  solve(x", 7), ("solve".into(), 2));
    }

    #[test]
    fn current_word_handles_greek_identifiers_and_clamps_out_of_range() {
        assert_eq!(current_word("sin(θ)", 6), ("θ".into(), 4));
        assert_eq!(current_word("v_0 + 1", 3), ("v_0".into(), 0));
        assert_eq!(current_word("abc", 999), ("abc".into(), 0));
        assert_eq!(current_word("π + x", 2), ("π".into(), 0));
        assert_eq!(current_word("a b", 2), ("".into(), 2));
        assert_eq!(current_word("", 0), ("".into(), 0));
    }

    #[test]
    fn insert_template_places_cursor_between_before_and_after() {
        let t = &templates()[0]; // int / dx
        assert_eq!(insert_template("", 0, t), ("int  dx".to_string(), 4));
        let (text, cur) = insert_template("x+", 2, t);
        assert_eq!((text.as_str(), cur), ("x+int  dx", 6));
        let _ = insert_template("π", 1, t); // mid-char offset clamps, no panic
    }

    #[test]
    fn insert_template_at_middle_and_end_positions() {
        let t = &templates()[0];
        let (text, cur) = insert_template("ab", 1, t);
        assert_eq!((text.as_str(), cur), ("aint  dxb", 5));
        let (text, cur) = insert_template("ab", 2, t);
        assert_eq!((text.as_str(), cur), ("abint  dx", 6));
        let (text, cur) = insert_template("ab", 99, t);
        assert_eq!((text.as_str(), cur), ("abint  dx", 6));
        let empty_suffix = &templates()[1]; // d/dx / ""
        let (text, cur) = insert_template("x", 0, empty_suffix);
        assert_eq!((text.as_str(), cur), ("d/dx x", 5));
    }

    #[test]
    fn byte_and_char_offsets_round_trip_for_unicode() {
        let input = "π + sin(θ)";
        assert_eq!(byte_offset_from_char(input, 0), 0);
        assert_eq!(byte_offset_from_char(input, 1), 2);
        assert_eq!(byte_offset_from_char(input, 2), 3);
        assert_eq!(byte_offset_from_char(input, 999), input.len());
        assert_eq!(char_index_from_byte(input, 2), 1);
        assert_eq!(char_index_from_byte(input, 1), 0); // mid-char clamps down
        assert_eq!(char_index_from_byte(input, 999), input.chars().count());
    }

    #[test]
    fn context_key_for_handles_empty_sage_and_cursor() {
        assert_eq!(context_key_for("", None), "quick_start");
        assert_eq!(context_key_for("   ", Some(2)), "quick_start");
        assert_eq!(context_key_for("int x^2 dx", Some(2)), "int");
        assert_eq!(context_key_for("int x^2 dx", None), "int");
        assert_eq!(
            context_key_for("sage: factor(x^2 - 1)", Some(0)),
            "raw_sage"
        );
        assert_eq!(context_key_for("  sage: factor(x^2 - 1)", None), "raw_sage");
        assert_eq!(context_key_for("sin(x)", Some(1)), "functions");
        assert_eq!(context_key_for("x + 1", Some(2)), "quick_start");
    }

    #[test]
    fn session_var_names_extracts_unique_successful_assignments_in_order() {
        let entries = vec![
            entry_with_outcome(0, CalculationKind::Expression, succeeded()),
            entry_with_outcome(
                1,
                CalculationKind::Assignment { name: "a".into() },
                succeeded(),
            ),
            entry_with_outcome(
                2,
                CalculationKind::Plot,
                Outcome::Plot {
                    image_path: std::path::PathBuf::from("plot.png"),
                    background: [0, 0, 0],
                },
            ),
            entry_with_outcome(
                3,
                CalculationKind::Assignment { name: "b".into() },
                succeeded(),
            ),
            entry_with_outcome(
                4,
                CalculationKind::Assignment { name: "a".into() },
                succeeded(),
            ),
            entry_with_outcome(
                5,
                CalculationKind::Assignment { name: "".into() },
                succeeded(),
            ),
            entry_with_outcome(6, CalculationKind::RawSage, Outcome::Cancelled),
            entry_with_outcome(
                7,
                CalculationKind::Assignment {
                    name: "pending_var".into(),
                },
                Outcome::Pending,
            ),
            entry_with_outcome(
                8,
                CalculationKind::Assignment {
                    name: "cancelled_var".into(),
                },
                Outcome::Cancelled,
            ),
            entry_with_outcome(
                9,
                CalculationKind::Assignment {
                    name: "failed_var".into(),
                },
                Outcome::Error {
                    message: "boom".into(),
                },
            ),
            entry_with_outcome(
                10,
                CalculationKind::Assignment {
                    name: "plotted_var".into(),
                },
                Outcome::Plot {
                    image_path: std::path::PathBuf::from("plots/10.png"),
                    background: [0, 0, 0],
                },
            ),
            entry_with_outcome(
                11,
                CalculationKind::Constant { name: "phi".into() },
                succeeded(),
            ),
            entry_with_outcome(
                12,
                CalculationKind::Constant {
                    name: "pending_const".into(),
                },
                Outcome::Pending,
            ),
            entry_with_outcome(
                13,
                CalculationKind::Constant {
                    name: "cancelled_const".into(),
                },
                Outcome::Cancelled,
            ),
            entry_with_outcome(
                14,
                CalculationKind::Constant {
                    name: "failed_const".into(),
                },
                Outcome::Error {
                    message: "boom".into(),
                },
            ),
            entry_with_outcome(
                15,
                CalculationKind::Constant {
                    name: "plotted_const".into(),
                },
                Outcome::Plot {
                    image_path: std::path::PathBuf::from("plots/15.png"),
                    background: [0, 0, 0],
                },
            ),
        ];
        assert_eq!(
            session_var_names(&entries),
            vec!["a", "b", "plotted_var", "phi", "plotted_const"]
        );
        assert!(session_var_names(&[]).is_empty());

        let names = session_var_names(&[entry_with_outcome(
            20,
            CalculationKind::Constant { name: "phi".into() },
            succeeded(),
        )]);
        let completion = build_completion_state("ph", 0, &names).expect("phi completion");
        assert_eq!(completion.candidates.len(), 1);
        assert_eq!(completion.candidates[0].text, "phi");
        assert_eq!(completion.candidates[0].detail, "Session variable");
    }

    #[test]
    fn completion_cycles_and_accepts_replacing_word() {
        let vars = vec!["alpha".to_string()];
        let mut state = build_completion_state("si", 0, &vars).expect("si completions");
        let first = state
            .selected_completion()
            .expect("first candidate")
            .text
            .clone();
        assert!(first.starts_with("si"));
        let len = state.candidates.len();
        assert!(len > 1);

        state.cycle(true);
        assert_eq!(state.selected, len - 1);
        state.cycle(false);
        assert_eq!(state.selected, 0);

        state.selected = state
            .candidates
            .iter()
            .position(|c| c.text == "sin")
            .expect("sin candidate");
        assert_eq!(state.accept("si(x)", 2), Some(("sin(x)".to_string(), 3)));
        assert_eq!(state.accept("si + 1", 2), Some(("sin + 1".to_string(), 3)));
    }

    #[test]
    fn completion_state_handles_empty_and_variables() {
        assert_eq!(build_completion_state("zz", 0, &[]), None);
        let vars = vec!["alpha".to_string()];
        let state = build_completion_state("al", 0, &vars).expect("alpha completion");
        assert_eq!(state.candidates.len(), 1);
        assert_eq!(state.candidates[0].text, "alpha");
        assert_eq!(state.candidates[0].detail, "Session variable");
        assert_eq!(
            state.accept("al + 1", 2),
            Some(("alpha + 1".to_string(), 5))
        );

        let mut empty = CompletionState::default();
        empty.cycle(false);
        empty.cycle(true);
        assert_eq!(empty.selected, 0);
        assert_eq!(empty.accept("x", 1), None);
    }

    #[test]
    fn update_completion_state_preserves_selection_for_same_candidates() {
        let mut initial = build_completion_state("si", 0, &[]).expect("si completions");
        initial.selected = 1;
        let updated = update_completion_state(Some(initial.clone()), "si", 0, &[])
            .expect("unchanged completions");
        assert_eq!(updated.selected, 1);

        let narrowed = update_completion_state(Some(initial.clone()), "sin", 0, &[])
            .expect("narrowed completions");
        assert_eq!(narrowed.selected, 0);
        assert_ne!(narrowed.candidates, initial.candidates);

        assert!(update_completion_state(Some(initial), "zz", 0, &[]).is_none());
    }

    #[test]
    fn replace_completion_clamps_offsets_and_replaces_only_word() {
        assert_eq!(
            replace_completion("so(x)", 2, 0, "solve"),
            ("solve(x)".to_string(), 5)
        );
        assert_eq!(
            replace_completion("π+si", 5, 3, "sin"),
            ("π+sin".to_string(), 6)
        );
        // Out-of-range offsets clamp without panicking.
        assert_eq!(
            replace_completion("ab", 99, 99, "xyz"),
            ("abxyz".to_string(), 5)
        );
        assert_eq!(replace_completion("π", 1, 0, "x"), ("xπ".to_string(), 1));
    }

    #[test]
    fn help_panel_renders_every_registry_entry_without_actions() {
        for entry in all_entries() {
            egui::__run_test_ui(|ui| {
                let mut actions = HelpActions::default();
                help_panel(ui, &HelpContext::new(entry.key), &mut actions);
                assert!(actions.load_example.is_none());
                assert!(actions.insert_template.is_none());
                assert!(!actions.open_examples);
                assert!(!actions.open_formulas);
                assert!(!actions.start_tour);
            });
        }
        egui::__run_test_ui(|ui| {
            let mut actions = HelpActions::default();
            help_panel(ui, &HelpContext::new("missing_key"), &mut actions);
            assert!(actions.load_example.is_none());
            assert!(actions.insert_template.is_none());
            assert!(!actions.open_examples);
            assert!(!actions.open_formulas);
            assert!(!actions.start_tour);
        });
    }

    fn collect_text_shapes(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(text) => {
                out.push((text.galley.text().to_string(), text.visual_bounding_rect()));
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect_text_shapes(shape, out);
                }
            }
            _ => {}
        }
    }

    fn help_panel_texts(
        ctx: &egui::Context,
        context: &HelpContext,
        actions: &mut HelpActions,
        events: Vec<egui::Event>,
    ) -> Vec<(String, egui::Rect)> {
        let output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(320.0, 700.0),
                )),
                events,
                ..Default::default()
            },
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("test_help_scroll")
                    .show(ui, |ui| help_panel(ui, context, actions));
            },
        );
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            collect_text_shapes(&clipped.shape, &mut texts);
        }
        output.drop_without_applying_deltas();
        texts
    }

    #[test]
    fn help_panel_offers_guided_tour_action_in_shared_panel() {
        let ctx = egui::Context::default();
        let context = HelpContext::new("quick_start");
        let mut actions = HelpActions::default();
        let texts = help_panel_texts(&ctx, &context, &mut actions, vec![]);
        assert!(!actions.start_tour);
        let (_, tour_rect) = texts
            .iter()
            .find(|(text, _)| text == "Guided tour")
            .expect("Guided tour button must be rendered in the shared help panel");

        // Clicking the Guided tour button sets the replay action.
        let pos = tour_rect.center();
        for events in [
            vec![egui::Event::PointerMoved(pos)],
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            vec![],
        ] {
            let mut frame_actions = HelpActions::default();
            let _ = help_panel_texts(&ctx, &context, &mut frame_actions, events);
            actions.start_tour |= frame_actions.start_tour;
        }
        assert!(
            actions.start_tour,
            "clicking Guided tour must report the start_tour action"
        );
    }
}
