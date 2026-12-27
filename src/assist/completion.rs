//! Enriched completion rows and contextual ranking over help completions.

use crate::assist::{AssistKind, AssistPopup, AssistRow, PopupMode};
use crate::help::{self, CompletionKind, UnitContextKind};

/// Pure completion context used to rank suggestion rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompletionContext {
    #[default]
    TopLevel,
    Function,
    UnitPosition,
    ConversionTarget,
}

impl CompletionContext {
    /// Detect the completion context for `input` at `cursor_byte`.
    pub fn detect(input: &str, cursor_byte: usize) -> Self {
        completion_context(input, cursor_byte)
    }
}

/// Detect the completion context for `input` at `cursor_byte` using shared
/// unit-context detection and the help context scanner.
pub fn completion_context(input: &str, cursor_byte: usize) -> CompletionContext {
    if let Some(kind) = help::unit_context_at(input, cursor_byte) {
        return match kind {
            UnitContextKind::ConversionTarget => CompletionContext::ConversionTarget,
            UnitContextKind::UnitCall | UnitContextKind::QuantitySuffix => {
                CompletionContext::UnitPosition
            }
        };
    }
    match help::context_key(input, cursor_byte) {
        "functions" => CompletionContext::Function,
        _ => CompletionContext::TopLevel,
    }
}

/// Build enriched completion rows, ranked for the active completion context.
///
/// Legacy ordering (commands -> functions -> unit keywords -> session
/// variables, dedup, case-sensitive prefix matching) is preserved within each
/// ranking tier.
pub fn completion_rows(
    query: &str,
    session_vars: &[String],
    context: CompletionContext,
) -> Vec<AssistRow> {
    let mut rows: Vec<AssistRow> = help::completions(query, session_vars)
        .into_iter()
        .map(|completion| {
            let kind = match completion.kind {
                CompletionKind::Command => AssistKind::Command,
                CompletionKind::Function => AssistKind::Function,
                CompletionKind::Unit => AssistKind::Unit,
                CompletionKind::Variable => AssistKind::Variable,
            };
            let group = match completion.kind {
                CompletionKind::Command => "Commands",
                CompletionKind::Function => "Functions",
                CompletionKind::Unit => "Units",
                CompletionKind::Variable => "Session variables",
            };
            AssistRow {
                kind,
                insert_text: completion.text.clone(),
                display: completion.text,
                detail: completion.detail.to_string(),
                signature: completion.signature,
                description: completion.description.to_string(),
                example: completion.example,
                meta: completion.detail.to_string(),
                group: Some(group.to_string()),
            }
        })
        .collect();
    rows.sort_by_key(|row| context_rank(row.kind, context));
    rows
}

fn context_rank(kind: AssistKind, context: CompletionContext) -> u8 {
    match context {
        CompletionContext::TopLevel => match kind {
            AssistKind::Command => 0,
            AssistKind::Function => 1,
            AssistKind::Variable => 2,
            AssistKind::Unit => 3,
            AssistKind::Constant => 4,
        },
        CompletionContext::Function => match kind {
            AssistKind::Function => 0,
            AssistKind::Command => 1,
            AssistKind::Variable => 2,
            AssistKind::Unit => 3,
            AssistKind::Constant => 4,
        },
        CompletionContext::UnitPosition | CompletionContext::ConversionTarget => match kind {
            AssistKind::Unit => 0,
            AssistKind::Variable => 1,
            AssistKind::Command => 2,
            AssistKind::Function => 3,
            AssistKind::Constant => 4,
        },
    }
}

/// Build a completion popup for `query`, or `None` when nothing matches.
pub fn completion_popup(
    query: &str,
    replace_start: usize,
    session_vars: &[String],
    context: CompletionContext,
) -> Option<AssistPopup> {
    let rows = completion_rows(query, session_vars, context);
    if rows.is_empty() {
        return None;
    }
    Some(AssistPopup {
        mode: PopupMode::Completion,
        rows,
        selected: 0,
        replace_start,
        query: query.to_string(),
        note: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inserted(rows: &[AssistRow]) -> Vec<&str> {
        rows.iter().map(|row| row.insert_text.as_str()).collect()
    }

    fn position(rows: &[AssistRow], insert: &str) -> usize {
        inserted(rows)
            .iter()
            .position(|text| *text == insert)
            .unwrap_or_else(|| panic!("missing `{insert}` in {:?}", inserted(rows)))
    }

    #[test]
    fn every_completion_row_has_metadata_and_compiling_example() {
        let session_vars = vec!["alpha".to_string(), "m".to_string()];
        let rows = completion_rows("", &session_vars, CompletionContext::TopLevel);
        assert!(!rows.is_empty());
        for row in &rows {
            assert!(
                !row.signature.is_empty(),
                "empty signature for `{}`",
                row.insert_text
            );
            assert!(
                !row.description.is_empty(),
                "empty description for `{}`",
                row.insert_text
            );
            assert!(
                !row.example.is_empty(),
                "empty example for `{}`",
                row.insert_text
            );
            assert!(
                crate::mathlang::compile(&row.example).is_ok(),
                "example `{}` for `{}` must compile",
                row.example,
                row.insert_text
            );
        }

        // Every legacy completion (including all registry entries and session
        // variables) has a matching enriched row.
        let legacy = help::completions("", &session_vars);
        for completion in &legacy {
            let row = rows
                .iter()
                .find(|row| row.insert_text == completion.text)
                .unwrap_or_else(|| panic!("missing enriched row for `{}`", completion.text));
            assert!(!row.signature.is_empty());
            assert!(!row.description.is_empty());
            assert!(!row.example.is_empty());
        }

        let to = rows
            .iter()
            .find(|row| row.insert_text == "to")
            .expect("to row");
        assert_eq!(to.example, "5 m to ft");
        let base = rows
            .iter()
            .find(|row| row.insert_text == "base")
            .expect("base row");
        assert_eq!(base.example, "5 m to base");

        let alpha = rows
            .iter()
            .find(|row| row.insert_text == "alpha")
            .expect("session variable row");
        assert_eq!(alpha.kind, AssistKind::Variable);
        assert_eq!(alpha.signature, "alpha");
        assert_eq!(alpha.description, "Session variable");
        assert_eq!(alpha.example, "alpha");
        assert_eq!(alpha.detail, "Session variable");
    }

    #[test]
    fn top_level_ranking_puts_commands_and_functions_before_units() {
        let rows = completion_rows("m", &[], CompletionContext::TopLevel);
        let function_pos = position(&rows, "mean");
        let unit_pos = position(&rows, "m");
        assert!(
            function_pos < unit_pos,
            "top-level query `m` should put functions before bare unit `m`"
        );
        let maxwell_pos = position(&rows, "maxwell_boltzmann");
        assert!(maxwell_pos < unit_pos);

        let rows = completion_rows("i", &[], CompletionContext::TopLevel);
        let command_pos = position(&rows, "int");
        let unit_pos = position(&rows, "in");
        assert!(
            command_pos < unit_pos,
            "top-level query `i` should put commands before unit `in`"
        );
    }

    #[test]
    fn unit_position_and_conversion_target_put_units_first() {
        let top = completion_rows("m", &[], CompletionContext::TopLevel);
        assert!(position(&top, "mean") < position(&top, "m"));

        for context in [
            CompletionContext::UnitPosition,
            CompletionContext::ConversionTarget,
        ] {
            let rows = completion_rows("m", &[], context);
            assert!(
                position(&rows, "m") < position(&rows, "mean"),
                "{context:?} should put unit rows before functions"
            );
        }

        let context = completion_context("9.81 ", 5);
        assert_eq!(context, CompletionContext::UnitPosition);
        let rows = completion_rows("m", &[], context);
        assert!(position(&rows, "m") < position(&rows, "mean"));

        let context = completion_context("5 m to ", 7);
        assert_eq!(context, CompletionContext::ConversionTarget);
        let rows = completion_rows("m", &[], context);
        assert!(position(&rows, "m") < position(&rows, "mean"));

        let context = completion_context("x ", 2);
        assert_eq!(context, CompletionContext::TopLevel);
        assert_ne!(context, CompletionContext::UnitPosition);
        let context = completion_context("unit(k", 6);
        assert_eq!(context, CompletionContext::UnitPosition);
    }

    #[test]
    fn completion_popup_state_and_no_match() {
        let popup =
            completion_popup("si", 2, &[], CompletionContext::TopLevel).expect("completion popup");
        assert_eq!(popup.mode, PopupMode::Completion);
        assert_eq!(popup.selected, 0);
        assert_eq!(popup.replace_start, 2);
        assert_eq!(popup.query, "si");
        assert!(popup.note.is_none());
        assert!(popup
            .rows
            .iter()
            .any(|row| row.insert_text == "sin" && row.kind == AssistKind::Function));
        assert!(popup
            .rows
            .iter()
            .any(|row| row.insert_text == "simplify" && row.kind == AssistKind::Command));

        assert!(completion_popup("zz", 0, &[], CompletionContext::TopLevel).is_none());
    }

    #[test]
    fn function_context_ranks_functions_ahead_of_commands() {
        let rows = completion_rows("i", &[], CompletionContext::Function);
        let function_pos = position(&rows, "int"); // int is also a command; pick a pure function next
        let _ = function_pos;
        let rows = completion_rows("s", &[], CompletionContext::Function);
        let function_pos = position(&rows, "sin");
        let command_pos = position(&rows, "simplify");
        assert!(function_pos < command_pos);
    }
}
