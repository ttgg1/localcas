//! Shared assist metadata and popup state for in-place pickers/completions.

pub mod capability;
pub mod completion;
pub mod constants;
pub mod context;
pub mod inline;
pub mod insertion;
pub mod next_steps;
pub mod quick_fixes;
pub mod units;
pub mod usage;

pub use capability::{
    completion_is_supported, completion_missing_features, completion_required_features,
    completion_syntax_supported,
};
pub use completion::{
    completion_context, completion_popup, completion_popup_ranked, completion_rows,
    completion_site, ranked_completion_rows, CompletionContext, CompletionSite,
};
pub use constants::{constant_for_token, constant_note, constant_picker_rows, ConstantDetails};
pub use context::{
    popup_for_input, popup_for_input_ranked, route_assist_keys, update_popup, update_popup_ranked,
    AssistKeyAction, AssistKeys,
};
pub use inline::{inline_help, inline_help_with_prefix, InlineHelp};
pub use insertion::{apply_accept, skeleton_for_completion, skeleton_for_row, InsertionSkeleton};
pub use next_steps::{
    conversion_input, matrix_shape, next_step_actions, MatrixShape, NextStepAction, NextStepKind,
};
pub use quick_fixes::{
    quick_fixes_for_diagnostics, quick_fixes_for_diagnostics_with_prefix, quick_fixes_for_error,
    quick_fixes_for_error_with_prefix, replace_span, AppliedEdit, QuickFix, QuickFixKind,
};
pub use units::{expr_dimension, unit_for_token, unit_picker_rows, UnitTokenMetadata};
pub use usage::{
    score_entry, usage_key, usage_path, usage_path_in, UsageEntry, UsageStore, MAX_USAGE_ENTRIES,
    USAGE_FILE, USAGE_VERSION,
};

/// Kind of suggestion represented by an [`AssistRow`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssistKind {
    Command,
    Function,
    Unit,
    Constant,
    Variable,
}

/// Which in-place popup is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PopupMode {
    #[default]
    Completion,
    Constants,
    Units,
}

/// One selectable assist row with display text and insertable replacement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssistRow {
    pub kind: AssistKind,
    /// Exact replacement text, e.g. `#c`, `ft`, `mean`.
    pub insert_text: String,
    /// Primary row label.
    pub display: String,
    /// Short one-line description/detail.
    pub detail: String,
    /// Canonical signature/argument shape, e.g. `mean(list)`, `sin(x)`, `m`.
    pub signature: String,
    /// Concise description.
    pub description: String,
    /// One compile-checked example, or value display for constants.
    pub example: String,
    /// Secondary metadata such as value/units/source/CODATA or family info.
    pub meta: String,
    /// Optional category/family grouping heading.
    pub group: Option<String>,
}

impl AssistRow {
    /// Skeleton derived from the Help template for this row, if any.
    pub fn skeleton(&self) -> Option<InsertionSkeleton> {
        skeleton_for_row(self)
    }
}

/// Active in-place popup state and selection.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AssistPopup {
    pub mode: PopupMode,
    pub rows: Vec<AssistRow>,
    pub selected: usize,
    /// Byte offset where replacement begins; the replaced span is
    /// `replace_start..cursor` on accept.
    pub replace_start: usize,
    pub query: String,
    pub note: Option<String>,
}

impl AssistPopup {
    pub fn selected_row(&self) -> Option<&AssistRow> {
        self.rows.get(self.selected)
    }

    /// Move the highlighted row by one, wrapping at either end.
    pub fn move_selection(&mut self, backwards: bool) {
        let len = self.rows.len();
        if len == 0 {
            self.selected = 0;
            return;
        }
        let current = self.selected.min(len - 1);
        self.selected = if backwards {
            if current == 0 {
                len - 1
            } else {
                current - 1
            }
        } else {
            (current + 1) % len
        };
    }

    /// Replace rows and clamp the selection to the new list.
    pub fn set_rows(&mut self, rows: Vec<AssistRow>) {
        self.rows = rows;
        if self.rows.is_empty() {
            self.selected = 0;
        } else if self.selected >= self.rows.len() {
            self.selected = self.rows.len() - 1;
        }
    }

    /// Accept the selected row, replacing `replace_start..cursor` while
    /// preserving any text after the cursor. Returns `(new_input, new_cursor)`.
    pub fn accept(&self, input: &str, cursor_byte: usize) -> Option<(String, usize)> {
        let row = self.selected_row()?;
        Some(apply_accept(row, input, self.replace_start, cursor_byte))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(insert_text: &str) -> AssistRow {
        AssistRow {
            kind: AssistKind::Unit,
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

    #[test]
    fn popup_default_mode_is_completion_and_selection_wraps() {
        let popup = AssistPopup::default();
        assert_eq!(popup.mode, PopupMode::Completion);
        assert!(popup.selected_row().is_none());

        let mut popup = AssistPopup::default();
        popup.set_rows(vec![row("m"), row("km"), row("cm")]);
        assert_eq!(popup.selected, 0);
        popup.move_selection(false);
        assert_eq!(popup.selected_row().unwrap().insert_text, "km");
        popup.move_selection(false);
        assert_eq!(popup.selected_row().unwrap().insert_text, "cm");
        popup.move_selection(false);
        assert_eq!(popup.selected, 0);
        popup.move_selection(true);
        assert_eq!(popup.selected_row().unwrap().insert_text, "cm");

        popup.selected = 99;
        popup.move_selection(false);
        assert_eq!(popup.selected, 0);

        popup.set_rows(vec![row("ft")]);
        assert_eq!(popup.selected, 0);
        popup.set_rows(Vec::new());
        assert_eq!(popup.selected, 0);
        assert!(popup.selected_row().is_none());
    }

    #[test]
    fn popup_accept_replaces_trigger_and_preserves_suffix() {
        let mut popup = AssistPopup {
            mode: PopupMode::Units,
            rows: vec![row("m/s")],
            selected: 0,
            replace_start: 2,
            query: "m".to_string(),
            note: None,
        };
        assert_eq!(
            popup.accept("5 km + 2", 4),
            Some(("5 m/s + 2".to_string(), 5))
        );

        // Invalid offsets are clamped to char boundaries and input length.
        popup.replace_start = 1;
        assert_eq!(
            popup.accept("é", 99),
            Some(("m/s".to_string(), 3)),
            "replace_start 1 is inside the two-byte character"
        );
        popup.replace_start = usize::MAX;
        assert_eq!(
            popup.accept("5 m", 3),
            Some(("5 mm/s".to_string(), 6)),
            "replace_start past cursor clamps to cursor"
        );
    }

    #[test]
    fn popup_accept_returns_none_without_rows() {
        let popup = AssistPopup::default();
        assert_eq!(popup.accept("5 m", 3), None);
    }
}
