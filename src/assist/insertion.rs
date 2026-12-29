//! Pure skeleton insertion mechanics for assist rows.
//!
//! Skeletons are derived from the Help registry templates so command insertion
//! shapes stay in one place. Accepting a row replaces the trigger span and
//! places the cursor inside the template while preserving any suffix after the
//! cursor.

use crate::assist::{AssistKind, AssistRow};
use crate::help::{self, Template};

/// Text and interior cursor position for accepting an assist row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InsertionSkeleton {
    /// Complete text inserted at the replacement span.
    pub text: String,
    /// Byte offset inside `text` where the cursor lands.
    pub cursor_offset: usize,
}

impl InsertionSkeleton {
    pub fn new(text: impl Into<String>, cursor_offset: usize) -> Self {
        Self {
            text: text.into(),
            cursor_offset,
        }
    }
}

/// Commands that accept with their Help template skeleton. Other completions
/// keep their existing plain insertion behavior.
const SKELETON_COMMANDS: &[&str] = &["int", "d/dx", "solve", "plot"];

/// Resolve the skeleton for a completion name/text from Help templates.
///
/// Templates match by their label (`d/dx`, `solve`, `plot`, ...) or by the
/// leading command token in their `before` text (`int` for the `∫` template).
/// Unmapped names return `None`.
pub fn skeleton_for_completion(text: &str) -> Option<InsertionSkeleton> {
    help::templates()
        .iter()
        .find(|template| {
            let name = template_name(template);
            SKELETON_COMMANDS.contains(&name) && (template.label == text || name == text)
        })
        .map(skeleton_for_template)
}

/// Resolve the insertion skeleton for an assist row, if it maps to a Help
/// template. Only command rows use templates; other rows insert plain text.
pub fn skeleton_for_row(row: &AssistRow) -> Option<InsertionSkeleton> {
    if row.kind != AssistKind::Command {
        return None;
    }
    skeleton_for_completion(&row.insert_text)
}

/// Accept `row` against `input`, replacing `replace_start..cursor_byte` while
/// preserving text after the cursor. Returns `(new_input, new_cursor_byte)`.
///
/// This is the single accept path shared by keyboard and click acceptance.
pub fn apply_accept(
    row: &AssistRow,
    input: &str,
    replace_start: usize,
    cursor_byte: usize,
) -> (String, usize) {
    let cursor = clamp_cursor(input, cursor_byte);
    let mut start = replace_start.min(cursor);
    while start > 0 && !input.is_char_boundary(start) {
        start -= 1;
    }
    let suffix = &input[cursor..];
    let skeleton = skeleton_for_row(row)
        .unwrap_or_else(|| InsertionSkeleton::new(row.insert_text.clone(), row.insert_text.len()));
    let cursor_offset = clamp_cursor(&skeleton.text, skeleton.cursor_offset);
    let mut insert = skeleton.text.as_str();
    let template_suffix = &skeleton.text[cursor_offset..];
    if let Some(token) = template_suffix_token(template_suffix) {
        if suffix_supplies_token(suffix, token) {
            insert = &skeleton.text[..cursor_offset];
        }
    }
    let mut next = String::with_capacity(input.len() - (cursor - start) + insert.len());
    next.push_str(&input[..start]);
    next.push_str(insert);
    next.push_str(suffix);
    (next, start + cursor_offset)
}

fn skeleton_for_template(template: &Template) -> InsertionSkeleton {
    let mut text = String::with_capacity(template.before.len() + template.after.len());
    text.push_str(template.before);
    text.push_str(template.after);
    InsertionSkeleton::new(text, template.before.len())
}

fn template_name(template: &Template) -> &str {
    let end = template
        .before
        .find(|ch: char| ch.is_whitespace() || ch == '(')
        .unwrap_or(template.before.len());
    &template.before[..end]
}

/// A template suffix that duplicates an existing simple token, such as the
/// ` dx` after `int `. Returns the token without surrounding whitespace.
fn template_suffix_token(suffix: &str) -> Option<&str> {
    if !suffix.chars().next().is_some_and(char::is_whitespace) {
        return None;
    }
    let token = suffix.trim_start_matches(char::is_whitespace);
    if token.is_empty() || !token.chars().all(|ch| ch.is_alphanumeric() || ch == '_') {
        return None;
    }
    Some(token)
}

fn suffix_supplies_token(suffix: &str, token: &str) -> bool {
    let Some(rest) = suffix
        .trim_start_matches(char::is_whitespace)
        .strip_prefix(token)
    else {
        return false;
    };
    !rest
        .chars()
        .next()
        .is_some_and(|ch| ch.is_alphanumeric() || ch == '_')
}

pub(super) fn clamp_cursor(input: &str, cursor_byte: usize) -> usize {
    let mut cursor = cursor_byte.min(input.len());
    while cursor > 0 && !input.is_char_boundary(cursor) {
        cursor -= 1;
    }
    cursor
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assist::{AssistPopup, PopupMode};

    fn command_row(insert_text: &str) -> AssistRow {
        AssistRow {
            kind: AssistKind::Command,
            insert_text: insert_text.to_string(),
            display: insert_text.to_string(),
            detail: String::new(),
            signature: insert_text.to_string(),
            description: String::new(),
            example: String::new(),
            meta: String::new(),
            group: None,
        }
    }

    fn popup_for(insert_text: &str, replace_start: usize) -> AssistPopup {
        AssistPopup {
            mode: PopupMode::Completion,
            rows: vec![command_row(insert_text)],
            selected: 0,
            replace_start,
            query: insert_text.to_string(),
            note: None,
        }
    }

    fn splice(text: &str, cursor: usize, typed: &str) -> (String, usize) {
        let mut next = String::new();
        next.push_str(&text[..cursor]);
        next.push_str(typed);
        next.push_str(&text[cursor..]);
        (next, cursor + typed.len())
    }

    #[test]
    fn supported_help_templates_resolve_to_skeleton_text_and_cursor_offset() {
        for name in SKELETON_COMMANDS {
            let template = help::templates()
                .iter()
                .find(|template| template_name(template) == *name)
                .unwrap_or_else(|| panic!("missing Help template for `{name}`"));
            let expected = InsertionSkeleton::new(
                format!("{}{}", template.before, template.after),
                template.before.len(),
            );
            let by_label = skeleton_for_completion(template.label)
                .unwrap_or_else(|| panic!("missing skeleton by label `{}`", template.label));
            assert_eq!(by_label, expected, "label `{}`", template.label);
            let by_name = skeleton_for_completion(name)
                .unwrap_or_else(|| panic!("missing skeleton by name `{name}`"));
            assert_eq!(by_name, expected, "name `{name}`");
        }
    }

    #[test]
    fn required_command_skeletons_have_exact_text_and_cursor_offsets() {
        let expected = [
            ("int", "int  dx", 4),
            ("d/dx", "d/dx ", 5),
            ("solve", "solve(, x)", 6),
            ("plot", "plot(, x=-5..5)", 5),
        ];
        for (name, text, cursor_offset) in expected {
            assert_eq!(
                skeleton_for_completion(name),
                Some(InsertionSkeleton::new(text, cursor_offset)),
                "`{name}`"
            );
        }
        for unmapped in [
            "lim", "sum", "simplify", "factor", "expand", "approx", "sin",
        ] {
            assert_eq!(skeleton_for_completion(unmapped), None, "`{unmapped}`");
        }
        assert_eq!(skeleton_for_completion("unknown"), None);
    }

    #[test]
    fn int_accept_empty_yields_template_and_typing_integrand_fills_gap() {
        let popup = popup_for("int", 0);
        let (text, cursor) = popup.accept("", 0).expect("int accept");
        assert_eq!((text.as_str(), cursor), ("int  dx", 4));
        assert_eq!(splice(&text, cursor, "x^2"), ("int x^2 dx".to_string(), 7));

        // Completing a partially typed trigger replaces only that span.
        let popup = popup_for("int", 0);
        let (text, cursor) = popup.accept("int", 3).expect("int trigger accept");
        assert_eq!((text.as_str(), cursor), ("int  dx", 4));
    }

    #[test]
    fn int_accept_duplicate_dx_guard_preserves_existing_suffix() {
        let popup = popup_for("int", 0);
        assert_eq!(
            popup.accept("dx", 0),
            Some(("int dx".to_string(), 4)),
            "existing `dx` suffix must not be duplicated"
        );
        assert_eq!(
            popup.accept(" dx", 0),
            Some(("int  dx".to_string(), 4)),
            "existing ` dx` suffix must not be duplicated"
        );
        assert_eq!(
            popup.accept("int dx", 3),
            Some(("int  dx".to_string(), 4)),
            "completed trigger immediately before ` dx`"
        );
        assert_eq!(
            popup.accept("int dx", 4),
            Some(("int dx".to_string(), 4)),
            "completed trigger immediately before `dx`"
        );
        assert_eq!(
            popup.accept("   dx + 1", 0),
            Some(("int    dx + 1".to_string(), 4)),
            "optional whitespace and suffix after `dx` are preserved"
        );
        assert_eq!(
            popup.accept("dx + 1", 0),
            Some(("int dx + 1".to_string(), 4))
        );
        assert_eq!(
            popup.accept("dx)", 0),
            Some(("int dx)".to_string(), 4)),
            "punctuation ends the `dx` word"
        );
        assert_eq!(
            popup.accept("dx2", 0),
            Some(("int  dxdx2".to_string(), 4)),
            "`dx2` is not a standalone `dx` token"
        );
        assert_eq!(
            popup.accept("dxy", 0),
            Some(("int  dxdxy".to_string(), 4)),
            "`dxy` is not a standalone `dx` token"
        );
        assert_eq!(
            popup.accept("+1", 0),
            Some(("int  dx+1".to_string(), 4)),
            "unrelated suffix gets the full skeleton"
        );
        assert_eq!(
            popup.accept(" +1", 0),
            Some(("int  dx +1".to_string(), 4)),
            "unrelated spaced suffix gets the full skeleton"
        );
    }

    #[test]
    fn other_skeleton_commands_replace_trigger_and_place_cursor() {
        let cases = [
            ("d/dx", "", "d/dx ", 5),
            ("solve", "so", "solve(, x)", 6),
            ("plot", "pl", "plot(, x=-5..5)", 5),
        ];
        for (name, input, expected_text, expected_cursor) in cases {
            let popup = popup_for(name, 0);
            let (text, cursor) = popup
                .accept(input, input.len())
                .unwrap_or_else(|| panic!("accept `{name}`"));
            assert_eq!(
                (text.as_str(), cursor),
                (expected_text, expected_cursor),
                "`{name}`"
            );
        }

        let popup = popup_for("solve", 0);
        let (text, cursor) = popup.accept("so", 2).expect("solve accept");
        assert_eq!(
            splice(&text, cursor, "x^2 - 4 = 0"),
            ("solve(x^2 - 4 = 0, x)".to_string(), 17)
        );
    }

    #[test]
    fn plain_rows_and_non_commands_fallback_to_end_cursor_insertion() {
        let function = AssistRow {
            kind: AssistKind::Function,
            insert_text: "sin".to_string(),
            display: "sin".to_string(),
            detail: String::new(),
            signature: "sin(x)".to_string(),
            description: String::new(),
            example: String::new(),
            meta: String::new(),
            group: None,
        };
        let popup = AssistPopup {
            mode: PopupMode::Completion,
            rows: vec![function],
            selected: 0,
            replace_start: 0,
            query: "si".to_string(),
            note: None,
        };
        assert_eq!(popup.accept("si(x)", 2), Some(("sin(x)".to_string(), 3)));

        let mut variable = command_row("plot");
        variable.kind = AssistKind::Variable;
        let popup = AssistPopup {
            mode: PopupMode::Completion,
            rows: vec![variable],
            selected: 0,
            replace_start: 0,
            query: "pl".to_string(),
            note: None,
        };
        assert_eq!(
            popup.accept("pl + 1", 2),
            Some(("plot + 1".to_string(), 4)),
            "non-command rows insert plain text"
        );

        let popup = popup_for("sum", 0);
        assert_eq!(
            popup.accept("s", 1),
            Some(("sum".to_string(), 3)),
            "unmapped template commands keep plain insertion"
        );

        assert_eq!(
            command_row("int").skeleton(),
            Some(InsertionSkeleton::new("int  dx", 4))
        );
        assert_eq!(command_row("det").skeleton(), None);
    }

    #[test]
    fn utf8_prefix_suffix_and_mid_char_offsets_are_safe() {
        // UTF-8 prefix and suffix around the replacement span.
        let popup = popup_for("int", 3);
        let (text, cursor) = popup.accept("π x + 1", 4).expect("utf8 accept");
        assert_eq!((text.as_str(), cursor), ("π int  dx + 1", 7));
        assert_eq!(
            splice(&text, cursor, "x"),
            ("π int x dx + 1".to_string(), 8)
        );

        // UTF-8 suffix after the cursor is preserved byte-for-byte.
        let popup = popup_for("int", 0);
        assert_eq!(
            popup.accept("π + dx", 0),
            Some(("int  dxπ + dx".to_string(), 4))
        );
        assert_eq!(
            popup.accept("  dx π", 0),
            Some(("int   dx π".to_string(), 4))
        );
        assert_eq!(
            popup.accept("dπ", 0),
            Some(("int  dxdπ".to_string(), 4)),
            "Unicode letter after `d` is not a `dx` token boundary"
        );
        assert_eq!(
            popup.accept("dxπ", 0),
            Some(("int  dxdxπ".to_string(), 4)),
            "Unicode letter continues the `dx` identifier"
        );

        // Mid-character and out-of-range offsets clamp without panicking.
        assert_eq!(popup.accept("é", 99), Some(("int  dx".to_string(), 4)));
        let popup = popup_for("int", 1);
        assert_eq!(
            popup.accept("aé dx", 2),
            Some(("aint  dxé dx".to_string(), 5))
        );
    }
}
