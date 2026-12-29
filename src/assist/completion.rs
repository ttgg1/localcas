//! Enriched completion rows and contextual ranking over help completions.

use crate::assist::capability::completion_is_supported;
use crate::assist::{AssistKind, AssistPopup, AssistRow, PopupMode, UsageStore};
use crate::cas::BackendCapabilities;
use crate::help::{self, CompletionKind, UnitContextKind};

/// Commands preferred at empty/top-level completion sites, in registry order
/// when usage does not reorder them within the same context tier.
const COMMON_COMMANDS: &[&str] = &["int", "d/dx", "solve", "simplify", "plot"];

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

/// Pure completion site used by the ranked completion API.
///
/// Existing legacy contexts remain available through [`CompletionContext`] and
/// [`completion_context`]. `CompletionSite` adds empty/start, call-argument,
/// and expression continuation sites without changing popup triggers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CompletionSite {
    /// Empty or whitespace-only input at the top level.
    #[default]
    Empty,
    /// General top-level position (including after a previous command/result).
    TopLevel,
    /// Inside an open call argument list (`name(` or after a comma at depth).
    CallArgument,
    /// After a binary operator or separator in an expression.
    AfterOperator,
    /// After a completed operand followed by whitespace.
    AfterOperand,
    /// Legacy help-function context.
    Function,
    /// Unit argument or quantity suffix position.
    UnitPosition,
    /// Conversion target after `to `/`-> `.
    ConversionTarget,
}

impl CompletionSite {
    /// Detect the completion site for `input` at `cursor_byte`.
    pub fn detect(input: &str, cursor_byte: usize) -> Self {
        completion_site(input, cursor_byte)
    }

    /// Map a legacy [`CompletionContext`] into a completion site.
    pub fn from_context(context: CompletionContext) -> Self {
        match context {
            CompletionContext::TopLevel => CompletionSite::TopLevel,
            CompletionContext::Function => CompletionSite::Function,
            CompletionContext::UnitPosition => CompletionSite::UnitPosition,
            CompletionContext::ConversionTarget => CompletionSite::ConversionTarget,
        }
    }
}

/// Detect the pure completion site for `input` at `cursor_byte`.
///
/// Unit/conversion detection runs first so existing trigger guards and unit
/// picker context always win. Function context follows the existing Help
/// scanner, then conservative call/operator/operand detection.
pub fn completion_site(input: &str, cursor_byte: usize) -> CompletionSite {
    if let Some(kind) = help::unit_context_at(input, cursor_byte) {
        return match kind {
            UnitContextKind::ConversionTarget => CompletionSite::ConversionTarget,
            UnitContextKind::UnitCall | UnitContextKind::QuantitySuffix => {
                CompletionSite::UnitPosition
            }
        };
    }
    if help::context_key(input, cursor_byte) == "functions" {
        return CompletionSite::Function;
    }
    let cursor = clamp_cursor_down(input, cursor_byte);
    let prefix = &input[..cursor];
    if prefix.trim().is_empty() {
        return CompletionSite::Empty;
    }
    // Ignore the partial query word when classifying the surrounding context
    // so typing inside an open popup does not change the site mid-word.
    let context = &prefix[..current_word_start(prefix)];
    if context.trim().is_empty() {
        return CompletionSite::TopLevel;
    }
    if inside_call_arguments(context) {
        return CompletionSite::CallArgument;
    }
    if ends_with_operator(context) {
        return CompletionSite::AfterOperator;
    }
    if context.chars().last().is_some_and(char::is_whitespace) {
        return CompletionSite::AfterOperand;
    }
    CompletionSite::TopLevel
}

fn current_word_start(prefix: &str) -> usize {
    let mut start = prefix.len();
    for (index, ch) in prefix.char_indices().rev() {
        if ch.is_alphanumeric() || ch == '_' {
            start = index;
        } else {
            break;
        }
    }
    start
}

fn clamp_cursor_down(input: &str, cursor_byte: usize) -> usize {
    let mut cursor = cursor_byte.min(input.len());
    while cursor > 0 && !input.is_char_boundary(cursor) {
        cursor -= 1;
    }
    cursor
}

fn inside_call_arguments(prefix: &str) -> bool {
    let mut stack: Vec<(usize, char)> = Vec::new();
    for (index, ch) in prefix.char_indices() {
        match ch {
            '(' | '[' => stack.push((index, ch)),
            ')' | ']' => {
                stack.pop();
            }
            _ => {}
        }
    }
    stack
        .iter()
        .any(|&(index, ch)| ch == '(' && is_call_paren(prefix, index))
}

fn is_call_paren(prefix: &str, open_index: usize) -> bool {
    let Some(previous) = prefix[..open_index].chars().next_back() else {
        return false;
    };
    previous.is_alphanumeric() || matches!(previous, '_' | ')' | ']' | '\'' | '°' | 'µ' | 'Ω' | 'Å')
}

fn ends_with_operator(prefix: &str) -> bool {
    let trimmed = prefix.trim_end();
    [
        "==", "!=", "<=", ">=", "=>", "->", "≤", "≥", "≠", "≈", "+", "-", "−", "*", "/", "^", "=",
        "<", ">", ",", ";", "·", "×", "÷",
    ]
    .iter()
    .any(|operator| trimmed.ends_with(operator))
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
/// ranking tier. This compatibility wrapper ignores capabilities and usage;
/// callers that have them use [`ranked_completion_rows`].
pub fn completion_rows(
    query: &str,
    session_vars: &[String],
    context: CompletionContext,
) -> Vec<AssistRow> {
    let mut rows: Vec<AssistRow> = help::completions(query, session_vars)
        .into_iter()
        .map(row_from_completion)
        .collect();
    rows.sort_by_key(|row| context_rank(row.kind, context));
    rows
}

/// Build enriched completion rows, filtered by backend capabilities and ranked
/// by contextual site tier, usage score, and stable catalog order.
///
/// Sort tuple: context tier, descending usage score, base completion index,
/// then lexical insertion text. Usage can only reorder entries inside the same
/// context tier and only after capability filtering, so frequency/recency can
/// never override unit-first ordering, common-command context, or unsupported
/// feature filtering.
pub fn ranked_completion_rows(
    query: &str,
    session_vars: &[String],
    site: CompletionSite,
    capabilities: &BackendCapabilities,
    usage: &UsageStore,
    now_secs: u64,
) -> Vec<AssistRow> {
    let mut ranked: Vec<(u8, u32, usize, AssistRow)> = help::completions(query, session_vars)
        .into_iter()
        .enumerate()
        .filter_map(|(base_index, completion)| {
            let row = row_from_completion(completion);
            if !completion_is_supported(row.kind, &row.insert_text, capabilities) {
                return None;
            }
            let tier = site_tier(&row, site);
            let score = usage.usage_score(row.kind, &row.insert_text, now_secs);
            Some((tier, score, base_index, row))
        })
        .collect();
    ranked.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.2.cmp(&b.2))
            .then_with(|| a.3.insert_text.cmp(&b.3.insert_text))
    });
    ranked.into_iter().map(|(_, _, _, row)| row).collect()
}

fn row_from_completion(completion: help::Completion) -> AssistRow {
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

fn site_tier(row: &AssistRow, site: CompletionSite) -> u8 {
    match site {
        CompletionSite::Empty | CompletionSite::TopLevel => top_level_tier(row),
        CompletionSite::Function => context_rank(row.kind, CompletionContext::Function),
        CompletionSite::UnitPosition => context_rank(row.kind, CompletionContext::UnitPosition),
        CompletionSite::ConversionTarget => {
            context_rank(row.kind, CompletionContext::ConversionTarget)
        }
        CompletionSite::CallArgument => call_argument_tier(row),
        CompletionSite::AfterOperator | CompletionSite::AfterOperand => expression_tier(row),
    }
}

fn top_level_tier(row: &AssistRow) -> u8 {
    if row.kind == AssistKind::Command && COMMON_COMMANDS.contains(&row.insert_text.as_str()) {
        return 0;
    }
    match row.kind {
        AssistKind::Command => 1,
        AssistKind::Function => 2,
        AssistKind::Variable => 3,
        AssistKind::Unit => 4,
        AssistKind::Constant => 5,
    }
}

fn call_argument_tier(row: &AssistRow) -> u8 {
    if row.kind == AssistKind::Variable || row.kind == AssistKind::Constant || is_math_constant(row)
    {
        return 0;
    }
    match row.kind {
        AssistKind::Function => 1,
        AssistKind::Unit => 2,
        AssistKind::Command => 3,
        AssistKind::Variable | AssistKind::Constant => 0,
    }
}

fn expression_tier(row: &AssistRow) -> u8 {
    if is_math_constant(row) {
        return 0;
    }
    match row.kind {
        AssistKind::Function => 0,
        AssistKind::Variable => 1,
        AssistKind::Unit => 2,
        AssistKind::Command => 3,
        AssistKind::Constant => 0,
    }
}

fn is_math_constant(row: &AssistRow) -> bool {
    row.kind == AssistKind::Function && row.detail.starts_with("Constant ")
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

/// Build a ranked completion popup using the current site, capabilities,
/// usage store, and explicit clock. Returns `None` when no rows remain after
/// capability filtering or prefix matching.
pub fn completion_popup_ranked(
    query: &str,
    replace_start: usize,
    session_vars: &[String],
    site: CompletionSite,
    capabilities: &BackendCapabilities,
    usage: &UsageStore,
    now_secs: u64,
) -> Option<AssistPopup> {
    let rows = ranked_completion_rows(query, session_vars, site, capabilities, usage, now_secs);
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
    use crate::assist::{usage_key, UsageEntry};

    fn boost(store: &mut UsageStore, kind: AssistKind, text: &str, count: u32, last: u64) {
        store.entries.insert(
            usage_key(kind, text),
            UsageEntry {
                count,
                last_used_secs: last,
            },
        );
    }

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

    fn sage_caps() -> BackendCapabilities {
        BackendCapabilities::sage()
    }

    fn octave_caps() -> BackendCapabilities {
        let id = crate::cas::BackendId::custom("octave").expect("octave id");
        BackendCapabilities {
            backend: id,
            numeric_evaluation: true,
            matrices: true,
            vectors: true,
            complex: true,
            session_assignments: true,
            replay: true,
            ..BackendCapabilities::custom(id)
        }
    }

    fn ranked(
        query: &str,
        session_vars: &[String],
        site: CompletionSite,
        caps: &BackendCapabilities,
        usage: &UsageStore,
        now_secs: u64,
    ) -> Vec<AssistRow> {
        ranked_completion_rows(query, session_vars, site, caps, usage, now_secs)
    }

    #[test]
    fn completion_site_detection_is_conservative() {
        assert_eq!(CompletionSite::detect("", 0), CompletionSite::Empty);
        assert_eq!(CompletionSite::detect("   ", 3), CompletionSite::Empty);
        assert_eq!(CompletionSite::detect("x", 1), CompletionSite::TopLevel);
        assert_eq!(
            CompletionSite::detect("x + ", 4),
            CompletionSite::AfterOperator
        );
        assert_eq!(
            CompletionSite::detect("2*", 2),
            CompletionSite::AfterOperator
        );
        assert_eq!(
            CompletionSite::detect("x == ", 5),
            CompletionSite::AfterOperator
        );
        assert_eq!(
            CompletionSite::detect("x ", 2),
            CompletionSite::AfterOperand
        );
        assert_eq!(
            CompletionSite::detect("x + y ", 6),
            CompletionSite::AfterOperand
        );
        // Numeric continuation keeps the existing unit-suffix trigger.
        assert_eq!(
            CompletionSite::detect("2 + 3 ", 6),
            CompletionSite::UnitPosition
        );
        assert_eq!(
            CompletionSite::detect("sin(", 4),
            CompletionSite::CallArgument
        );
        assert_eq!(
            CompletionSite::detect("sin(x, ", 7),
            CompletionSite::CallArgument
        );
        assert_eq!(
            CompletionSite::detect("solve(x = 1, ", 13),
            CompletionSite::CallArgument
        );
        assert_eq!(
            CompletionSite::detect("(x + ", 5),
            CompletionSite::AfterOperator
        );
        // A partial query word does not discard surrounding context.
        assert_eq!(
            CompletionSite::detect("x + s", 5),
            CompletionSite::AfterOperator
        );
        assert_eq!(
            CompletionSite::detect("x + sin", 7),
            CompletionSite::AfterOperator
        );
        assert_eq!(
            CompletionSite::detect("int s", 5),
            CompletionSite::AfterOperand
        );
        assert_eq!(
            CompletionSite::detect("x", 1),
            CompletionSite::TopLevel,
            "a lone top-level word stays TopLevel"
        );
        assert_eq!(
            CompletionSite::detect("sin(s", 5),
            CompletionSite::CallArgument
        );

        // Existing unit/conversion triggers win before call/operator detection.
        assert_eq!(
            CompletionSite::detect("9.81 ", 5),
            CompletionSite::UnitPosition
        );
        assert_eq!(
            CompletionSite::detect("5 m to ", 7),
            CompletionSite::ConversionTarget
        );
        assert_eq!(
            CompletionSite::detect("unit(k", 6),
            CompletionSite::UnitPosition
        );
        assert_eq!(
            completion_context("x ", 2),
            CompletionContext::TopLevel,
            "legacy context detection stays unchanged"
        );
        assert_eq!(
            CompletionSite::from_context(completion_context("5 m to ", 7)),
            CompletionSite::ConversionTarget
        );
    }

    #[test]
    fn compatibility_wrapper_preserves_order_and_ignores_capability_filtering() {
        let legacy = completion_rows("s", &[], CompletionContext::TopLevel);
        assert!(
            position(&legacy, "simplify") < position(&legacy, "sin"),
            "legacy top-level commands stay ahead of functions"
        );
        assert!(legacy.iter().any(|row| row.insert_text == "simplify"));
        assert!(legacy.iter().any(|row| row.insert_text == "sin"));

        let sage = sage_caps();
        let empty_usage = UsageStore::new();
        let ranked_legacy_equiv = ranked(
            "s",
            &[],
            CompletionSite::from_context(CompletionContext::TopLevel),
            &sage,
            &empty_usage,
            1_000,
        );
        assert!(ranked_legacy_equiv
            .iter()
            .any(|row| row.insert_text == "simplify"));
        assert!(ranked_legacy_equiv
            .iter()
            .any(|row| row.insert_text == "sin"));

        // With Sage (all supported) and no usage, ranked rows for preserved
        // sites match the legacy wrapper's exact order.
        for context in [
            CompletionContext::Function,
            CompletionContext::UnitPosition,
            CompletionContext::ConversionTarget,
        ] {
            let legacy = completion_rows("", &[], context);
            let ranked_rows = ranked(
                "",
                &[],
                CompletionSite::from_context(context),
                &sage,
                &empty_usage,
                1_000,
            );
            assert_eq!(ranked_rows, legacy, "{context:?}");
        }

        // The old API has no capabilities parameter, so unsupported entries are
        // still present there while the ranked API filters them.
        let octave = octave_caps();
        assert!(legacy.iter().any(|row| row.insert_text == "simplify"));
        let filtered = ranked(
            "s",
            &[],
            CompletionSite::TopLevel,
            &octave,
            &empty_usage,
            1_000,
        );
        assert!(!filtered.iter().any(|row| row.insert_text == "simplify"));
        assert!(filtered.iter().any(|row| row.insert_text == "sin"));
    }

    #[test]
    fn top_level_empty_prefers_supported_common_commands_first() {
        let sage = sage_caps();
        let usage = UsageStore::new();
        let rows = ranked("", &[], CompletionSite::Empty, &sage, &usage, 1_000);
        assert_eq!(
            inserted(&rows)[..5],
            ["int", "d/dx", "solve", "simplify", "plot"]
        );

        let top = ranked("", &[], CompletionSite::TopLevel, &sage, &usage, 1_000);
        assert_eq!(
            inserted(&top)[..5],
            ["int", "d/dx", "solve", "simplify", "plot"]
        );

        // Capability filtering removes common commands unsupported by Octave.
        let octave = octave_caps();
        let rows = ranked("", &[], CompletionSite::Empty, &octave, &usage, 1_000);
        for disabled in ["int", "d/dx", "solve", "simplify", "plot", "sage:"] {
            assert!(
                !rows.iter().any(|row| row.insert_text == disabled),
                "Octave must not suggest `{disabled}`"
            );
        }
        assert!(rows.iter().any(|row| row.insert_text == "sin"));
        assert!(rows.iter().any(|row| row.insert_text == "det"));
        assert!(rows.iter().any(|row| row.insert_text == "dot"));

        // A query still filters the candidate list.
        let si = ranked("si", &[], CompletionSite::Empty, &sage, &usage, 1_000);
        assert!(si.iter().any(|row| row.insert_text == "simplify"));
        assert!(si.iter().any(|row| row.insert_text == "sin"));
        assert!(!si.iter().any(|row| row.insert_text == "cos"));
        assert!(ranked("zz", &[], CompletionSite::Empty, &sage, &usage, 1_000).is_empty());
    }

    #[test]
    fn site_tiers_keep_context_ahead_of_usage_and_units_first() {
        let sage = sage_caps();
        let mut usage = UsageStore::new();
        let now = 1_000_000;
        // Heavy usage of a function/command cannot cross context tiers.
        boost(&mut usage, AssistKind::Function, "mean", 100, now);
        boost(&mut usage, AssistKind::Command, "simplify", 100, now);

        let unit_rows = ranked("m", &[], CompletionSite::UnitPosition, &sage, &usage, now);
        assert!(position(&unit_rows, "m") < position(&unit_rows, "mean"));

        let conversion_rows = ranked(
            "m",
            &[],
            CompletionSite::ConversionTarget,
            &sage,
            &usage,
            now,
        );
        assert!(position(&conversion_rows, "m") < position(&conversion_rows, "mean"));

        let top_rows = ranked("si", &[], CompletionSite::TopLevel, &sage, &usage, now);
        assert!(
            position(&top_rows, "simplify") < position(&top_rows, "sin"),
            "common-command context tier beats usage"
        );

        let vars = vec!["alpha".to_string(), "vel".to_string()];
        let after_op = ranked("", &vars, CompletionSite::AfterOperator, &sage, &usage, now);
        let mean_pos = position(&after_op, "mean");
        let alpha_pos = position(&after_op, "alpha");
        let unit_pos = position(&after_op, "m");
        let command_pos = position(&after_op, "int");
        assert!(mean_pos < command_pos);
        assert!(alpha_pos < command_pos);
        assert!(unit_pos < command_pos);
        assert!(mean_pos < unit_pos);

        let after_operand = ranked("", &vars, CompletionSite::AfterOperand, &sage, &usage, now);
        assert!(position(&after_operand, "mean") < position(&after_operand, "int"));

        let call_arg = ranked("", &vars, CompletionSite::CallArgument, &sage, &usage, now);
        let pi_pos = position(&call_arg, "pi");
        let alpha_pos = position(&call_arg, "alpha");
        let sin_pos = position(&call_arg, "sin");
        let unit_pos = position(&call_arg, "m");
        let command_pos = position(&call_arg, "int");
        assert!(pi_pos < command_pos);
        assert!(alpha_pos < command_pos);
        assert!(sin_pos < command_pos);
        assert!(unit_pos < command_pos);
    }

    #[test]
    fn usage_reorders_only_within_same_context_tier() {
        let sage = sage_caps();
        let now = 1_000_000;
        let mut usage = UsageStore::new();
        let empty = UsageStore::new();

        let baseline = ranked("si", &[], CompletionSite::TopLevel, &sage, &empty, now);
        assert!(position(&baseline, "sin") < position(&baseline, "sinh"));
        assert!(position(&baseline, "simplify") < position(&baseline, "sin"));

        // Recency/frequency boost `sinh` above `sin` (same function tier).
        boost(&mut usage, AssistKind::Function, "sinh", 5, now);
        let boosted = ranked("si", &[], CompletionSite::TopLevel, &sage, &usage, now);
        assert!(position(&boosted, "sinh") < position(&boosted, "sin"));
        // But it cannot cross the common-command tier.
        assert!(position(&boosted, "simplify") < position(&boosted, "sinh"));

        // Deterministic repeated calls and synthetic recency ordering.
        let first = ranked("si", &[], CompletionSite::TopLevel, &sage, &usage, now);
        let second = ranked("si", &[], CompletionSite::TopLevel, &sage, &usage, now);
        assert_eq!(first, second);

        let mut recency = UsageStore::new();
        recency.entries.insert(
            usage_key(AssistKind::Function, "sin"),
            UsageEntry {
                count: 1,
                last_used_secs: 0,
            },
        );
        recency.entries.insert(
            usage_key(AssistKind::Function, "sinh"),
            UsageEntry {
                count: 1,
                last_used_secs: now,
            },
        );
        let recent_rows = ranked("si", &[], CompletionSite::TopLevel, &sage, &recency, now);
        assert!(position(&recent_rows, "sinh") < position(&recent_rows, "sin"));

        // Equal usage entries keep the stable catalog order (sin before sinh).
        let mut tied = UsageStore::new();
        boost(&mut tied, AssistKind::Function, "sin", 1, now);
        boost(&mut tied, AssistKind::Function, "sinh", 1, now);
        let tied_rows = ranked("si", &[], CompletionSite::TopLevel, &sage, &tied, now);
        assert!(position(&tied_rows, "sin") < position(&tied_rows, "sinh"));

        // Repeated accepted uses increment the same entry and break the tie by
        // frequency; duplicate recordings do not create duplicate rows.
        let mut recorded = UsageStore::new();
        recorded.record_use(AssistKind::Function, "sinh", now);
        recorded.record_use(AssistKind::Function, "sinh", now);
        assert_eq!(
            recorded
                .entries
                .get(&usage_key(AssistKind::Function, "sinh")),
            Some(&UsageEntry {
                count: 2,
                last_used_secs: now,
            })
        );
        let recorded_rows = ranked("si", &[], CompletionSite::TopLevel, &sage, &recorded, now);
        assert!(position(&recorded_rows, "sinh") < position(&recorded_rows, "sin"));
        assert_eq!(
            recorded_rows
                .iter()
                .filter(|row| row.insert_text == "sinh")
                .count(),
            1
        );
    }

    #[test]
    fn frequency_cannot_leak_capability_disabled_entries() {
        let octave = octave_caps();
        let now = 1_000_000;
        let mut usage = UsageStore::new();
        for (kind, text) in [
            (AssistKind::Command, "int"),
            (AssistKind::Command, "solve"),
            (AssistKind::Command, "simplify"),
            (AssistKind::Command, "plot"),
            (AssistKind::Function, "normal"),
            (AssistKind::Function, "mean"),
            (AssistKind::Unit, "m"),
        ] {
            boost(&mut usage, kind, text, 100, now);
        }
        let rows = ranked("", &[], CompletionSite::Empty, &octave, &usage, now);
        for disabled in ["int", "solve", "simplify", "plot", "normal", "mean", "m"] {
            assert!(
                !rows.iter().any(|row| row.insert_text == disabled),
                "usage must not leak disabled `{disabled}`"
            );
        }
        // Unsupported entries remain absent in their dedicated site too.
        let call = ranked("", &[], CompletionSite::CallArgument, &octave, &usage, now);
        assert!(!call.iter().any(|row| row.insert_text == "m"));
    }

    #[test]
    fn ranked_rows_filter_syntax_unmapped_constants_and_helpers() {
        let usage = UsageStore::new();
        let qalculate = BackendCapabilities::qalculate();
        let q_rows = ranked("", &[], CompletionSite::Empty, &qalculate, &usage, 1_000);
        for hidden in [
            "euler_gamma",
            "log2",
            "khinchin",
            "glaisher",
            "twinprime",
            "mertens",
            "factor",
            "approx",
            "lim",
            "taylor",
            "nint",
            "find_root",
            "nsolve",
        ] {
            assert!(
                !q_rows.iter().any(|row| row.insert_text == hidden),
                "Qalculate! must not suggest `{hidden}`"
            );
        }
        for visible in [
            "pi",
            "e",
            "golden_ratio",
            "catalan",
            "int",
            "d/dx",
            "sum",
            "prod",
            "simplify",
            "expand",
            "solve",
            "unit",
        ] {
            assert!(
                q_rows.iter().any(|row| row.insert_text == visible),
                "Qalculate! should suggest `{visible}`"
            );
        }

        let maxima = BackendCapabilities::maxima();
        let m_rows = ranked("", &[], CompletionSite::Empty, &maxima, &usage, 1_000);
        for hidden in [
            "golden_ratio",
            "euler_gamma",
            "catalan",
            "log2",
            "khinchin",
            "glaisher",
            "twinprime",
            "mertens",
        ] {
            assert!(
                !m_rows.iter().any(|row| row.insert_text == hidden),
                "Maxima must not suggest `{hidden}`"
            );
        }
        for visible in [
            "pi", "e", "i", "inf", "simplify", "factor", "approx", "taylor",
        ] {
            assert!(
                m_rows.iter().any(|row| row.insert_text == visible),
                "Maxima should suggest `{visible}`"
            );
        }

        let pari = BackendCapabilities::pari_gp();
        let p_rows = ranked("", &[], CompletionSite::Empty, &pari, &usage, 1_000);
        for hidden in [
            "golden_ratio",
            "euler_gamma",
            "catalan",
            "log2",
            "khinchin",
            "glaisher",
            "twinprime",
            "mertens",
            "approx",
            "cot",
            "sec",
            "csc",
            "rref",
            "eigenvectors",
        ] {
            assert!(
                !p_rows.iter().any(|row| row.insert_text == hidden),
                "PARI/GP must not suggest `{hidden}`"
            );
        }
        for visible in [
            "pi",
            "e",
            "i",
            "inf",
            "factor",
            "simplify",
            "det",
            "transpose",
            "inverse",
            "rank",
            "trace",
            "eigenvalues",
            "charpoly",
            "gamma",
        ] {
            assert!(
                p_rows.iter().any(|row| row.insert_text == visible),
                "PARI/GP should suggest `{visible}`"
            );
        }
    }

    #[test]
    fn ranked_rows_keep_skeleton_and_metadata_behavior() {
        let sage = sage_caps();
        let usage = UsageStore::new();
        let rows = ranked("int", &[], CompletionSite::TopLevel, &sage, &usage, 1_000);
        let int_row = rows
            .iter()
            .find(|row| row.insert_text == "int")
            .expect("int row");
        let skeleton = int_row.skeleton().expect("int skeleton");
        assert_eq!(skeleton.text, "int  dx");
        assert_eq!(skeleton.cursor_offset, 4);
        assert_eq!(
            skeleton,
            crate::assist::skeleton_for_completion("int").expect("completion skeleton")
        );
        assert!(int_row
            .example
            .chars()
            .next()
            .is_some_and(|_| crate::mathlang::compile(&int_row.example).is_ok()));

        let legacy = completion_rows("int", &[], CompletionContext::TopLevel);
        let legacy_int = legacy
            .iter()
            .find(|row| row.insert_text == "int")
            .expect("legacy int row");
        assert_eq!(legacy_int.skeleton(), Some(skeleton));

        // Non-command rows still insert plain text without a skeleton.
        let sin = rows.iter().position(|row| row.insert_text == "sin");
        assert!(sin.is_none() || rows[sin.unwrap()].skeleton().is_none());
    }
}
