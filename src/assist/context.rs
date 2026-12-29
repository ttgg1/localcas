//! Pure popup trigger detection, popup state updates, and key routing.

use crate::assist::completion::{
    completion_context, completion_popup, completion_popup_ranked, completion_rows,
    completion_site, ranked_completion_rows,
};
use crate::assist::constants::{constant_note, constant_picker_rows};
use crate::assist::units::{expr_dimension, unit_picker_rows};
use crate::assist::{AssistPopup, PopupMode, UsageStore};
use crate::cas::BackendCapabilities;
use crate::constants::ConstantsCatalog;
use crate::help::{unit_context_details, UnitContextKind};
use crate::mathlang::ast::Calculation;
use crate::mathlang::parser::parse;
use crate::mathlang::units::UnitDimension;

#[derive(Clone, Copy)]
struct CompletionRanking<'a> {
    capabilities: &'a BackendCapabilities,
    usage: &'a UsageStore,
    now_secs: u64,
}

impl CompletionRanking<'_> {
    fn popup(
        self,
        input: &str,
        cursor: usize,
        query: &str,
        replace_start: usize,
        session_vars: &[String],
    ) -> Option<AssistPopup> {
        let site = completion_site(input, cursor);
        completion_popup_ranked(
            query,
            replace_start,
            session_vars,
            site,
            self.capabilities,
            self.usage,
            self.now_secs,
        )
    }

    fn rows(
        self,
        input: &str,
        cursor: usize,
        query: &str,
        session_vars: &[String],
    ) -> Vec<crate::assist::AssistRow> {
        let site = completion_site(input, cursor);
        ranked_completion_rows(
            query,
            session_vars,
            site,
            self.capabilities,
            self.usage,
            self.now_secs,
        )
    }
}

fn legacy_completion_popup(
    input: &str,
    cursor: usize,
    query: &str,
    replace_start: usize,
    session_vars: &[String],
) -> Option<AssistPopup> {
    let context = completion_context(input, cursor);
    completion_popup(query, replace_start, session_vars, context)
}

fn legacy_completion_rows(
    input: &str,
    cursor: usize,
    query: &str,
    session_vars: &[String],
) -> Vec<crate::assist::AssistRow> {
    let context = completion_context(input, cursor);
    completion_rows(query, session_vars, context)
}

fn completion_popup_for(
    ranking: Option<CompletionRanking<'_>>,
    input: &str,
    cursor: usize,
    query: &str,
    replace_start: usize,
    session_vars: &[String],
) -> Option<AssistPopup> {
    match ranking {
        Some(ranking) => ranking.popup(input, cursor, query, replace_start, session_vars),
        None => legacy_completion_popup(input, cursor, query, replace_start, session_vars),
    }
}

fn completion_rows_for(
    ranking: Option<CompletionRanking<'_>>,
    input: &str,
    cursor: usize,
    query: &str,
    session_vars: &[String],
) -> Vec<crate::assist::AssistRow> {
    match ranking {
        Some(ranking) => ranking.rows(input, cursor, query, session_vars),
        None => legacy_completion_rows(input, cursor, query, session_vars),
    }
}

/// Build the active popup for `input` at `cursor_byte`, if any.
///
/// Automatic popups open only for `#` constants, unclosed `unit(...)` calls,
/// and conversion targets after `to ` / `-> ` with trailing whitespace. Unit
/// popups at numeric/quantity continuation positions and ordinary word
/// completions require `explicit_tab` (Tab) so ordinary typing never opens a
/// popup by itself.
pub fn popup_for_input(
    input: &str,
    cursor_byte: usize,
    catalog: &ConstantsCatalog,
    session_vars: &[String],
    explicit_tab: bool,
) -> Option<AssistPopup> {
    popup_for_input_inner(
        input,
        cursor_byte,
        catalog,
        session_vars,
        explicit_tab,
        None,
    )
}

/// Build the active popup using capability-filtered, usage-ranked completion
/// rows for the current site. Constants and unit pickers keep their dedicated
/// triggers and catalog order.
#[allow(clippy::too_many_arguments)]
pub fn popup_for_input_ranked(
    input: &str,
    cursor_byte: usize,
    catalog: &ConstantsCatalog,
    session_vars: &[String],
    explicit_tab: bool,
    capabilities: &BackendCapabilities,
    usage: &UsageStore,
    now_secs: u64,
) -> Option<AssistPopup> {
    popup_for_input_inner(
        input,
        cursor_byte,
        catalog,
        session_vars,
        explicit_tab,
        Some(CompletionRanking {
            capabilities,
            usage,
            now_secs,
        }),
    )
}

fn popup_for_input_inner(
    input: &str,
    cursor_byte: usize,
    catalog: &ConstantsCatalog,
    session_vars: &[String],
    explicit_tab: bool,
    ranking: Option<CompletionRanking<'_>>,
) -> Option<AssistPopup> {
    let cursor = clamp_cursor_down(input, cursor_byte);

    if let Some((replace_start, query)) = constants_trigger(input, cursor) {
        let rows = constant_picker_rows(catalog, &query);
        let note = constant_note(catalog);
        if rows.is_empty() && note.is_none() {
            return None;
        }
        return Some(AssistPopup {
            mode: PopupMode::Constants,
            rows,
            selected: 0,
            replace_start,
            query,
            note,
        });
    }

    if let Some(unit_context) = unit_context_details(input, cursor) {
        match unit_context.kind {
            UnitContextKind::UnitCall => {
                return units_popup(unit_context.query, unit_context.replace_start, None);
            }
            UnitContextKind::ConversionTarget => {
                let dimension = unit_context
                    .left_expression
                    .as_deref()
                    .and_then(infer_dimension);
                return units_popup(unit_context.query, unit_context.replace_start, dimension);
            }
            UnitContextKind::QuantitySuffix => {
                if !explicit_tab {
                    return None;
                }
                if !unit_context.query.is_empty() {
                    return completion_popup_for(
                        ranking,
                        input,
                        cursor,
                        &unit_context.query,
                        unit_context.replace_start,
                        session_vars,
                    );
                }
                return units_popup(unit_context.query, unit_context.replace_start, None);
            }
        }
    }

    if explicit_tab {
        let (word, word_start) = word_at(input, cursor);
        return completion_popup_for(ranking, input, cursor, &word, word_start, session_vars);
    }
    None
}

/// Refresh an existing popup while preserving selection when mode, span, and
/// rows are unchanged. An open completion popup keeps filtering as the user
/// types within the same word.
pub fn update_popup(
    existing: Option<&AssistPopup>,
    input: &str,
    cursor_byte: usize,
    catalog: &ConstantsCatalog,
    session_vars: &[String],
    explicit_tab: bool,
) -> Option<AssistPopup> {
    update_popup_inner(
        existing,
        input,
        cursor_byte,
        catalog,
        session_vars,
        explicit_tab,
        None,
    )
}

/// Refresh an existing popup using capability-filtered, usage-ranked
/// completion rows for the current site and clock.
#[allow(clippy::too_many_arguments)]
pub fn update_popup_ranked(
    existing: Option<&AssistPopup>,
    input: &str,
    cursor_byte: usize,
    catalog: &ConstantsCatalog,
    session_vars: &[String],
    explicit_tab: bool,
    capabilities: &BackendCapabilities,
    usage: &UsageStore,
    now_secs: u64,
) -> Option<AssistPopup> {
    update_popup_inner(
        existing,
        input,
        cursor_byte,
        catalog,
        session_vars,
        explicit_tab,
        Some(CompletionRanking {
            capabilities,
            usage,
            now_secs,
        }),
    )
}

fn update_popup_inner(
    existing: Option<&AssistPopup>,
    input: &str,
    cursor_byte: usize,
    catalog: &ConstantsCatalog,
    session_vars: &[String],
    explicit_tab: bool,
    ranking: Option<CompletionRanking<'_>>,
) -> Option<AssistPopup> {
    let cursor = clamp_cursor_down(input, cursor_byte);
    let next = popup_for_input_inner(input, cursor, catalog, session_vars, explicit_tab, ranking);
    match (existing, next) {
        (None, next) => next,
        (Some(existing), Some(mut next)) => {
            if existing.mode == next.mode
                && existing.replace_start == next.replace_start
                && existing.rows == next.rows
                && !next.rows.is_empty()
            {
                next.selected = existing.selected.min(next.rows.len() - 1);
            }
            Some(next)
        }
        (Some(existing), None) => {
            if existing.mode == PopupMode::Completion {
                let (word, word_start) = word_at(input, cursor);
                // Deleting the word to empty closes an open completion popup
                // instead of rebuilding the unfiltered candidate list. Keep a
                // popup that was itself opened on an empty word (explicit Tab
                // at an empty/word-boundary position) open across frames.
                let word_was_deleted = word.is_empty() && !existing.query.is_empty();
                if word_start == existing.replace_start && !word_was_deleted {
                    let rows = completion_rows_for(ranking, input, cursor, &word, session_vars);
                    if rows.is_empty() {
                        return None;
                    }
                    let selected = if rows == existing.rows {
                        existing.selected.min(rows.len() - 1)
                    } else {
                        0
                    };
                    return Some(AssistPopup {
                        mode: PopupMode::Completion,
                        rows,
                        selected,
                        replace_start: word_start,
                        query: word,
                        note: None,
                    });
                }
            }
            // An explicitly opened quantity-suffix unit picker (`9.81 ` +
            // Tab, `5 m/` + Tab) is not automatic, so ordinary handling above
            // returns `None` while typing keeps the caret in the same suffix
            // span. Preserve and filter that picker instead of closing it.
            if existing.mode == PopupMode::Units
                && existing.replace_start <= cursor
                && existing.replace_start <= input.len()
                && input.is_char_boundary(existing.replace_start)
            {
                let same_trigger =
                    unit_context_details(input, existing.replace_start).is_some_and(|context| {
                        context.kind == UnitContextKind::QuantitySuffix
                            && context.replace_start == existing.replace_start
                    });
                if same_trigger {
                    let query = &input[existing.replace_start..cursor];
                    if query.chars().any(char::is_whitespace) {
                        return None;
                    }
                    let rows = unit_picker_rows(query, None);
                    if rows.is_empty() {
                        return None;
                    }
                    let selected = if rows == existing.rows {
                        existing.selected.min(rows.len() - 1)
                    } else {
                        0
                    };
                    return Some(AssistPopup {
                        mode: PopupMode::Units,
                        rows,
                        selected,
                        replace_start: existing.replace_start,
                        query: query.to_string(),
                        note: None,
                    });
                }
            }
            None
        }
    }
}

fn constants_trigger(input: &str, cursor: usize) -> Option<(usize, String)> {
    let prefix = &input[..cursor];
    let hash = prefix.rfind('#')?;
    let name = &prefix[hash + 1..];
    if name
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        Some((hash, name.to_string()))
    } else {
        None
    }
}

fn infer_dimension(left_expression: &str) -> Option<UnitDimension> {
    match parse(left_expression.trim()) {
        Ok(Calculation::Expression(expr)) => expr_dimension(&expr),
        _ => None,
    }
}

fn units_popup(
    query: String,
    replace_start: usize,
    dimension: Option<UnitDimension>,
) -> Option<AssistPopup> {
    let rows = unit_picker_rows(&query, dimension);
    if rows.is_empty() {
        return None;
    }
    Some(AssistPopup {
        mode: PopupMode::Units,
        rows,
        selected: 0,
        replace_start,
        query,
        note: None,
    })
}

fn word_at(input: &str, cursor: usize) -> (String, usize) {
    let mut start = cursor;
    for (index, ch) in input[..cursor].char_indices().rev() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch.is_alphabetic() {
            start = index;
        } else {
            break;
        }
    }
    (input[start..cursor].to_string(), start)
}

fn clamp_cursor_down(input: &str, cursor_byte: usize) -> usize {
    let mut cursor = cursor_byte.min(input.len());
    while cursor > 0 && !input.is_char_boundary(cursor) {
        cursor -= 1;
    }
    cursor
}

/// Pure key flags relevant to popup routing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AssistKeys {
    pub up: bool,
    pub down: bool,
    pub backtab: bool,
    pub tab: bool,
    pub enter: bool,
    pub escape: bool,
    pub click_row: Option<usize>,
}

/// Outcome of routing one frame of assist keys without UI state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssistKeyAction {
    None,
    Submit,
    Accept { input: String, cursor: usize },
    Dismiss,
    ClearInput,
}

/// Route popup keys: Up/Down move wrapping selection, Tab/click accept the
/// selected row, Enter always submits, Escape dismisses first then clears.
pub fn route_assist_keys(
    input: &str,
    cursor_byte: usize,
    popup: &mut Option<AssistPopup>,
    keys: AssistKeys,
) -> AssistKeyAction {
    if keys.enter {
        *popup = None;
        return AssistKeyAction::Submit;
    }
    if keys.escape {
        if popup.is_some() {
            *popup = None;
            return AssistKeyAction::Dismiss;
        }
        return AssistKeyAction::ClearInput;
    }
    let Some(active) = popup.as_mut() else {
        return AssistKeyAction::None;
    };
    if keys.tab || keys.click_row.is_some() {
        if let Some(index) = keys.click_row {
            if index >= active.rows.len() {
                return AssistKeyAction::None;
            }
            active.selected = index;
        }
        let accepted = active.accept(input, cursor_byte);
        *popup = None;
        return match accepted {
            Some((input, cursor)) => AssistKeyAction::Accept { input, cursor },
            None => AssistKeyAction::None,
        };
    }
    if keys.up || keys.backtab {
        active.move_selection(true);
    } else if keys.down {
        active.move_selection(false);
    }
    AssistKeyAction::None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assist::{AssistKind, AssistPopup};
    use crate::constants::ConstantsCatalog;
    use crate::sage::protocol::{ConstantEntry, ErrorInfo, Response};

    fn wire_entry(
        name: &str,
        title: &str,
        aliases: &[&str],
        value: &str,
        unit: &str,
    ) -> ConstantEntry {
        ConstantEntry {
            name: name.into(),
            title: title.into(),
            aliases: aliases.iter().map(|alias| (*alias).to_string()).collect(),
            scipy_key: title.into(),
            value: value.into(),
            unit: unit.into(),
            uncertainty: "0.0".into(),
            relative_uncertainty: "0.0".into(),
        }
    }

    fn catalog() -> ConstantsCatalog {
        ConstantsCatalog::from_response(Response::Constants {
            id: 10,
            ok: true,
            available: true,
            codata: Some("CODATA 2022".into()),
            entries: vec![
                wire_entry(
                    "speed_of_light_in_vacuum",
                    "speed of light in vacuum",
                    &["c", "speed_of_light"],
                    "299792458.0",
                    "m s^-1",
                ),
                wire_entry(
                    "reduced_planck_constant",
                    "reduced Planck constant",
                    &["hbar"],
                    "1.054571817e-34",
                    "J s",
                ),
                wire_entry(
                    "boltzmann_constant",
                    "Boltzmann constant",
                    &["k", "Boltzmann", "k_B"],
                    "1.380649e-23",
                    "J K^-1",
                ),
                wire_entry(
                    "avogadro_constant",
                    "Avogadro constant",
                    &["N_A", "Avogadro"],
                    "6.02214076e23",
                    "mol^-1",
                ),
                wire_entry(
                    "slug_with_underscore",
                    "Slug with underscore",
                    &[],
                    "42.0",
                    "m",
                ),
            ],
            error: None,
        })
        .expect("fixture catalog")
    }

    fn unavailable_catalog() -> ConstantsCatalog {
        ConstantsCatalog::from_response(Response::Constants {
            id: 11,
            ok: true,
            available: false,
            codata: None,
            entries: Vec::new(),
            error: Some(ErrorInfo {
                kind: "ImportError".into(),
                message: "SciPy unavailable for popup test".into(),
            }),
        })
        .expect("unavailable fixture")
    }

    fn select_insert(popup: &mut AssistPopup, insert: &str) {
        let index = popup
            .rows
            .iter()
            .position(|row| row.insert_text == insert)
            .unwrap_or_else(|| {
                panic!(
                    "missing `{insert}` in {:?}",
                    popup
                        .rows
                        .iter()
                        .map(|row| &row.insert_text)
                        .collect::<Vec<_>>()
                )
            });
        popup.selected = index;
    }

    #[test]
    fn constants_trigger_filters_and_accepts_qualified_aliases() {
        let catalog = catalog();
        let popup = popup_for_input("#", 1, &catalog, &[], false).expect("# popup");
        assert_eq!(popup.mode, PopupMode::Constants);
        assert_eq!(popup.replace_start, 0);
        assert_eq!(popup.query, "");
        assert!(popup.note.is_none());
        assert!(popup
            .rows
            .iter()
            .any(|row| row.insert_text == "#c" && row.kind == AssistKind::Constant));

        let popup = popup_for_input("#spe", 4, &catalog, &[], false).expect("#spe popup");
        assert_eq!(popup.query, "spe");
        assert_eq!(popup.replace_start, 0);
        assert_eq!(popup.rows[0].insert_text, "#c");
        assert_eq!(popup.accept("#spe", 4), Some(("#c".to_string(), 2)));

        let popup =
            popup_for_input("#speed_of_light", 15, &catalog, &[], false).expect("alias popup");
        let mut popup = popup;
        select_insert(&mut popup, "#speed_of_light");
        assert_eq!(
            popup.accept("#speed_of_light", 15),
            Some(("#speed_of_light".to_string(), 15))
        );

        let mut popup =
            popup_for_input("#slug_with_underscore", 21, &catalog, &[], false).expect("slug popup");
        assert_eq!(popup.rows[0].insert_text, "#slug_with_underscore");
        select_insert(&mut popup, "#slug_with_underscore");
        assert_eq!(
            popup.accept("#slug_with_underscore", 21),
            Some(("#slug_with_underscore".to_string(), 21))
        );

        let input = "2 + #spe + 1";
        let cursor = 8;
        let popup = popup_for_input(input, cursor, &catalog, &[], false).expect("mid input popup");
        assert_eq!(popup.replace_start, 4);
        assert_eq!(
            popup.accept(input, cursor),
            Some(("2 + #c + 1".to_string(), 6))
        );

        // Typing within the token filters; deleting the trigger closes.
        assert!(popup_for_input("#", 1, &catalog, &[], false).is_some());
        assert!(popup_for_input("", 0, &catalog, &[], false).is_none());
        assert!(popup_for_input("pi", 2, &catalog, &[], false).is_none());
        assert!(popup_for_input("# ", 2, &catalog, &[], false).is_none());
        assert!(popup_for_input("#c + 1", 6, &catalog, &[], false).is_none());
    }

    #[test]
    fn unavailable_constants_keep_static_fallback_and_note() {
        let catalog = unavailable_catalog();
        let popup = popup_for_input("#", 1, &catalog, &[], false).expect("# popup");
        assert_eq!(popup.mode, PopupMode::Constants);
        assert_eq!(
            popup.note.as_deref(),
            Some("SciPy unavailable for popup test")
        );
        assert!(popup
            .rows
            .iter()
            .any(|row| row.insert_text == "pi" && row.meta.contains("Sage · exact")));
        assert!(!popup
            .rows
            .iter()
            .any(|row| row.insert_text.starts_with('#')));

        let mut popup = popup_for_input("#pi", 3, &catalog, &[], false).expect("#pi popup");
        assert_eq!(
            popup.note.as_deref(),
            Some("SciPy unavailable for popup test")
        );
        assert_eq!(popup.rows[0].insert_text, "pi");
        select_insert(&mut popup, "pi");
        assert_eq!(popup.accept("#pi", 3), Some(("pi".to_string(), 2)));

        let popup = popup_for_input("#spe", 4, &catalog, &[], false)
            .expect("unavailable note remains visible");
        assert!(popup.rows.is_empty());
        assert!(popup.note.is_some());
    }

    #[test]
    fn unit_call_trigger_replaces_argument_and_preserves_parens() {
        let catalog = catalog();
        let popup = popup_for_input("unit(", 5, &catalog, &[], false).expect("unit( popup");
        assert_eq!(popup.mode, PopupMode::Units);
        assert_eq!(popup.replace_start, 5);
        assert_eq!(popup.query, "");
        let mut popup = popup;
        select_insert(&mut popup, "m");
        assert_eq!(popup.accept("unit(", 5), Some(("unit(m".to_string(), 6)));

        let mut popup = popup_for_input("unit(k", 6, &catalog, &[], false).expect("unit(k popup");
        assert_eq!(popup.replace_start, 5);
        assert_eq!(popup.query, "k");
        select_insert(&mut popup, "kg");
        assert_eq!(popup.accept("unit(k", 6), Some(("unit(kg".to_string(), 7)));

        let mut popup = popup_for_input("unit(k)", 6, &catalog, &[], false).expect("closed suffix");
        assert_eq!(popup.replace_start, 5);
        select_insert(&mut popup, "kg");
        assert_eq!(
            popup.accept("unit(k)", 6),
            Some(("unit(kg)".to_string(), 7))
        );

        assert!(popup_for_input("unit(m)", 7, &catalog, &[], false).is_none());
        let popup = popup_for_input("unit(m)", 7, &catalog, &[], true)
            .expect("closed unit call falls back to normal completion");
        assert_eq!(popup.mode, PopupMode::Completion);
    }

    #[test]
    fn conversion_target_trigger_filters_by_dimension_and_falls_back_to_all_units() {
        let catalog = catalog();
        let popup = popup_for_input("5 m to ", 7, &catalog, &[], false).expect("to popup");
        assert_eq!(popup.mode, PopupMode::Units);
        assert_eq!(popup.replace_start, 7);
        assert_eq!(popup.query, "");
        assert!(popup
            .rows
            .iter()
            .all(|row| row.group.as_deref() == Some("Length")));
        assert!(popup.rows.iter().any(|row| row.insert_text == "ft"));
        assert!(!popup.rows.iter().any(|row| row.insert_text == "s"));
        let mut popup = popup;
        select_insert(&mut popup, "m");
        assert_eq!(
            popup.accept("5 m to ", 7),
            Some(("5 m to m".to_string(), 8))
        );

        let popup = popup_for_input("100 km/h to ", 12, &catalog, &[], false).expect("speed popup");
        assert!(popup.rows.iter().any(|row| row.insert_text == "m/s"));
        assert!(popup.rows.iter().any(|row| row.insert_text == "km/h"));
        assert!(popup.rows.iter().any(|row| row.insert_text == "mph"));
        assert!(!popup.rows.iter().any(|row| row.insert_text == "kg"));

        let popup =
            popup_for_input("25 °C to ", 10, &catalog, &[], false).expect("temperature popup");
        assert!(popup.rows.iter().any(|row| row.insert_text == "degC"));
        assert!(popup.rows.iter().any(|row| row.insert_text == "degF"));
        assert!(popup.rows.iter().any(|row| row.insert_text == "K"));
        assert!(!popup.rows.iter().any(|row| row.insert_text == "m"));

        let popup =
            popup_for_input("x to ", 5, &catalog, &[], false).expect("unknown dimension popup");
        assert!(popup.rows.iter().any(|row| row.insert_text == "m"));
        assert!(popup.rows.iter().any(|row| row.insert_text == "s"));
        assert!(popup.rows.iter().any(|row| row.insert_text == "kg"));
        let groups: std::collections::HashSet<&str> = popup
            .rows
            .iter()
            .filter_map(|row| row.group.as_deref())
            .collect();
        assert!(groups.len() > 1, "all units should be grouped by family");

        let popup = popup_for_input("5 m -> ", 8, &catalog, &[], false).expect("arrow popup");
        assert_eq!(popup.mode, PopupMode::Units);
        assert!(popup
            .rows
            .iter()
            .all(|row| row.group.as_deref() == Some("Length")));

        let mut popup =
            popup_for_input("5 m to k", 8, &catalog, &[], false).expect("partial target");
        assert_eq!(popup.query, "k");
        assert_eq!(popup.replace_start, 7);
        select_insert(&mut popup, "km");
        assert_eq!(
            popup.accept("5 m to k", 8),
            Some(("5 m to km".to_string(), 9))
        );
    }

    #[test]
    fn conversion_trigger_requires_keyword_space_and_left_expression() {
        let catalog = catalog();
        for (input, cursor) in [
            ("5 m to", 6),
            ("5 m->", 5),
            ("to = 5", 6),
            ("to(2)", 5),
            ("to ", 3),
            ("to", 2),
            ("5 m ->k", 7),
            ("lim x-> ", 8),
        ] {
            assert!(
                popup_for_input(input, cursor, &catalog, &[], false).is_none(),
                "`{input}` must not automatically trigger a conversion popup"
            );
        }
        assert!(popup_for_input("5 m to ", 7, &catalog, &[], false).is_some());
        assert!(popup_for_input("5 m -> ", 8, &catalog, &[], false).is_some());
        assert!(popup_for_input("x to ", 5, &catalog, &[], false).is_some());
    }

    #[test]
    fn explicit_tab_opens_units_only_at_unit_positions_and_completions_elsewhere() {
        let catalog = catalog();
        assert!(popup_for_input("9.81 ", 5, &catalog, &[], false).is_none());
        let mut popup = popup_for_input("9.81 ", 5, &catalog, &[], true).expect("tab after number");
        assert_eq!(popup.mode, PopupMode::Units);
        assert_eq!(popup.replace_start, 5);
        assert_eq!(popup.query, "");
        select_insert(&mut popup, "m");
        assert_eq!(popup.accept("9.81 ", 5), Some(("9.81 m".to_string(), 6)));

        assert!(popup_for_input("5 m/", 4, &catalog, &[], false).is_none());
        let mut popup = popup_for_input("5 m/", 4, &catalog, &[], true).expect("tab after slash");
        assert_eq!(popup.mode, PopupMode::Units);
        assert_eq!(popup.replace_start, 4);
        select_insert(&mut popup, "s");
        assert_eq!(popup.accept("5 m/", 4), Some(("5 m/s".to_string(), 5)));

        let popup = popup_for_input("x ", 2, &catalog, &[], true).expect("normal completion tab");
        assert_eq!(popup.mode, PopupMode::Completion);
        assert_ne!(popup.mode, PopupMode::Units);
        assert_eq!(popup.replace_start, 2);
        assert_eq!(popup.query, "");
        assert!(!popup.rows.is_empty());

        let popup = popup_for_input("si", 2, &catalog, &[], true).expect("word completion tab");
        assert_eq!(popup.mode, PopupMode::Completion);
        assert_eq!(popup.replace_start, 0);
        assert_eq!(popup.query, "si");
        assert!(popup.rows.iter().any(|row| row.insert_text == "sin"));

        for (input, cursor) in [("x", 1), ("x ", 2), ("5 m", 3), ("2 + 3", 5)] {
            assert!(
                popup_for_input(input, cursor, &catalog, &[], false).is_none(),
                "ordinary typing `{input}` must not open a popup"
            );
        }
    }

    #[test]
    fn completed_quantity_tab_falls_back_to_word_completion() {
        let catalog = catalog();
        assert!(popup_for_input("5 m", 3, &catalog, &[], false).is_none());
        let mut popup = popup_for_input("5 m", 3, &catalog, &[], true)
            .expect("completed quantity tab should open word completion");
        assert_eq!(popup.mode, PopupMode::Completion);
        assert_eq!(popup.replace_start, 2);
        assert_eq!(popup.query, "m");
        select_insert(&mut popup, "mm");
        assert_eq!(popup.accept("5 m", 3), Some(("5 mm".to_string(), 4)));

        let popup = popup_for_input("5 m/", 4, &catalog, &[], true).expect("unit continuation");
        assert_eq!(popup.mode, PopupMode::Units);
        assert_eq!(popup.query, "");
    }

    #[test]
    fn selection_accept_preserves_prefix_suffix_and_unicode_boundaries() {
        let catalog = catalog();
        let input = "π + #spe + 1";
        let cursor = input.find("#spe").unwrap() + 4;
        let popup = popup_for_input(input, cursor, &catalog, &[], false).expect("unicode prefix");
        assert_eq!(popup.replace_start, 5);
        let accepted = popup.accept(input, cursor).expect("accept");
        assert_eq!(accepted.0, "π + #c + 1");
        assert_eq!(accepted.1, 7);

        let input = "π + unit(k";
        let cursor = input.len();
        let popup = popup_for_input(input, cursor, &catalog, &[], false).expect("unicode unit");
        assert_eq!(popup.replace_start, 10);
        let mut popup = popup;
        select_insert(&mut popup, "kg");
        let accepted = popup.accept(input, cursor).expect("accept unit");
        assert_eq!(accepted.0, "π + unit(kg");
        assert_eq!(accepted.1, 12);

        // Out-of-range / inside-character offsets are clamped without panicking.
        let popup = AssistPopup {
            mode: PopupMode::Units,
            rows: vec![crate::assist::AssistRow {
                kind: AssistKind::Unit,
                insert_text: "m".into(),
                display: "m".into(),
                detail: String::new(),
                signature: "m".into(),
                description: String::new(),
                example: "5 m".into(),
                meta: String::new(),
                group: None,
            }],
            selected: 0,
            replace_start: 1,
            query: String::new(),
            note: None,
        };
        let accepted = popup.accept("é", 99).expect("clamped accept");
        assert_eq!(accepted, ("m".to_string(), 1));
    }

    #[test]
    fn update_popup_preserves_selection_and_filters_open_completion_popup() {
        let catalog = catalog();
        let popup = popup_for_input("#", 1, &catalog, &[], false).expect("constants popup");
        let mut existing = popup;
        existing.selected = 2;
        let updated = update_popup(Some(&existing), "#", 1, &catalog, &[], false)
            .expect("same popup preserved");
        assert_eq!(updated.selected, 2);
        assert_eq!(updated.mode, PopupMode::Constants);

        let filtered =
            update_popup(Some(&updated), "#spe", 4, &catalog, &[], false).expect("filtered popup");
        assert_eq!(filtered.mode, PopupMode::Constants);
        assert_eq!(filtered.query, "spe");
        assert_eq!(filtered.replace_start, 0);
        assert!(filtered.rows.iter().any(|row| row.insert_text == "#c"));

        assert!(update_popup(Some(&filtered), "", 0, &catalog, &[], false).is_none());

        let unit = popup_for_input("unit(", 5, &catalog, &[], false).expect("unit popup");
        assert!(update_popup(Some(&unit), "unit", 4, &catalog, &[], false).is_none());

        let completion = popup_for_input("s", 1, &catalog, &[], true).expect("completion popup");
        let typed = update_popup(Some(&completion), "si", 2, &catalog, &[], false)
            .expect("typing filters completion popup");
        assert_eq!(typed.mode, PopupMode::Completion);
        assert_eq!(typed.query, "si");
        assert_eq!(typed.replace_start, 0);
        assert!(typed.rows.iter().any(|row| row.insert_text == "sin"));
        assert!(typed.rows.iter().any(|row| row.insert_text == "simplify"));
        assert!(!typed.rows.iter().any(|row| row.insert_text == "cos"));

        let mut completion_selected = completion;
        completion_selected.selected = completion_selected.rows.len() - 1;
        let unchanged = update_popup(Some(&completion_selected), "s", 1, &catalog, &[], false)
            .expect("same completion rows");
        assert_eq!(unchanged.selected, completion_selected.selected);

        assert!(update_popup(Some(&typed), "si ", 3, &catalog, &[], false).is_none());
    }

    #[test]
    fn update_popup_closes_completion_when_word_is_deleted_to_empty() {
        let catalog = catalog();
        let completion = popup_for_input("s", 1, &catalog, &[], true).expect("completion popup");
        assert_eq!(completion.mode, PopupMode::Completion);
        assert_eq!(completion.query, "s");

        // Deleting the word to empty closes instead of showing every candidate.
        assert!(update_popup(Some(&completion), "", 0, &catalog, &[], false).is_none());

        // Typing still filters within the same word, and deleting back to the
        // empty word closes the popup.
        let filtered = update_popup(Some(&completion), "si", 2, &catalog, &[], false)
            .expect("typing filters open completion popup");
        assert_eq!(filtered.mode, PopupMode::Completion);
        assert_eq!(filtered.query, "si");
        assert!(filtered.rows.iter().any(|row| row.insert_text == "sin"));
        let narrowed = update_popup(Some(&filtered), "s", 1, &catalog, &[], false)
            .expect("backspace narrows completion popup");
        assert_eq!(narrowed.query, "s");
        assert!(update_popup(Some(&narrowed), "", 0, &catalog, &[], false).is_none());

        // Explicit Tab with an empty query still opens a completion list, and
        // it persists across no-change frames until the word is edited away.
        let explicit_empty = popup_for_input("", 0, &catalog, &[], true)
            .expect("explicit Tab on empty word opens completions");
        assert_eq!(explicit_empty.mode, PopupMode::Completion);
        assert_eq!(explicit_empty.query, "");
        let kept = update_popup(Some(&explicit_empty), "", 0, &catalog, &[], false)
            .expect("explicit empty-word popup persists");
        assert_eq!(kept.mode, PopupMode::Completion);
        assert!(kept.rows.iter().any(|row| row.insert_text == "sin"));
        let typed = update_popup(Some(&kept), "s", 1, &catalog, &[], false).expect("typed word");
        assert!(update_popup(Some(&typed), "", 0, &catalog, &[], false).is_none());
    }

    #[test]
    fn conversion_trigger_survives_huge_exponent_without_panicking() {
        let catalog = catalog();
        let literal = "5 m^(1e-2147483648) to ";
        let _ = popup_for_input(literal, literal.len(), &catalog, &[], false);
        let input = "(5 m)^(1e-2147483648) to ";
        let popup = popup_for_input(input, input.len(), &catalog, &[], false)
            .expect("unknown dimension still falls back to all units");
        assert_eq!(popup.mode, PopupMode::Units);
        assert!(popup.rows.iter().any(|row| row.insert_text == "m"));
        assert!(popup.rows.iter().any(|row| row.insert_text == "s"));
    }

    #[test]
    fn update_popup_filters_open_explicit_quantity_unit_picker_without_reopening() {
        let catalog = catalog();
        let picker = popup_for_input("9.81 ", 5, &catalog, &[], true).expect("Tab unit picker");
        assert_eq!(picker.mode, PopupMode::Units);
        let all_len = picker.rows.len();

        let mut picker = picker;
        picker.selected = 1;
        let filtered = update_popup(Some(&picker), "9.81 k", 6, &catalog, &[], false)
            .expect("typing keeps explicit unit picker open");
        assert_eq!(filtered.mode, PopupMode::Units);
        assert_eq!(filtered.replace_start, 5);
        assert_eq!(filtered.query, "k");
        assert!(filtered.rows.len() < all_len);
        assert!(filtered.rows.iter().any(|row| row.insert_text == "kg"));
        assert!(filtered.rows.iter().any(|row| row.insert_text == "km"));
        assert_eq!(filtered.selected, 0, "row list changed resets selection");

        let narrowed = update_popup(Some(&filtered), "9.81 kg", 7, &catalog, &[], false)
            .expect("more typing narrows explicit unit picker");
        assert_eq!(narrowed.mode, PopupMode::Units);
        assert_eq!(narrowed.replace_start, 5);
        assert_eq!(narrowed.query, "kg");
        assert!(narrowed.rows.iter().any(|row| row.insert_text == "kg"));

        // Removing the query still filters within the same suffix span.
        let cleared_query = update_popup(Some(&filtered), "9.81 ", 5, &catalog, &[], false)
            .expect("empty query keeps picker on same span");
        assert_eq!(cleared_query.mode, PopupMode::Units);
        assert_eq!(cleared_query.query, "");
        assert_eq!(cleared_query.rows.len(), all_len);

        // Deleting the trigger space changes the span and closes the picker.
        assert!(update_popup(Some(&filtered), "9.81", 4, &catalog, &[], false).is_none());

        // A dismissed picker is not reopened by ordinary typing.
        assert!(update_popup(None, "9.81 k", 6, &catalog, &[], false).is_none());

        // Unit-continuation pickers (`5 m/` + Tab) filter the same way.
        let slash_picker =
            popup_for_input("5 m/", 4, &catalog, &[], true).expect("slash unit picker");
        let filtered_slash = update_popup(Some(&slash_picker), "5 m/s", 5, &catalog, &[], false)
            .expect("typing after slash filters unit picker");
        assert_eq!(filtered_slash.mode, PopupMode::Units);
        assert_eq!(filtered_slash.replace_start, 4);
        assert_eq!(filtered_slash.query, "s");
        assert!(filtered_slash.rows.iter().any(|row| row.insert_text == "s"));
    }

    #[test]
    fn key_routing_moves_selection_accepts_submits_and_dismisses() {
        let catalog = catalog();
        let mut popup = popup_for_input("5 m to ", 7, &catalog, &[], false).expect("unit popup");
        assert!(popup.rows.len() > 2);
        let mut state = Some(popup.clone());

        assert_eq!(
            route_assist_keys(
                "5 m to ",
                7,
                &mut state,
                AssistKeys {
                    up: true,
                    ..Default::default()
                }
            ),
            AssistKeyAction::None
        );
        assert_eq!(
            state.as_ref().unwrap().selected,
            state.as_ref().unwrap().rows.len() - 1
        );

        assert_eq!(
            route_assist_keys(
                "5 m to ",
                7,
                &mut state,
                AssistKeys {
                    down: true,
                    ..Default::default()
                }
            ),
            AssistKeyAction::None
        );
        assert_eq!(state.as_ref().unwrap().selected, 0);

        state.as_mut().unwrap().selected = 1;
        let selected_insert = state.as_ref().unwrap().rows[1].insert_text.clone();
        let action = route_assist_keys(
            "5 m to ",
            7,
            &mut state,
            AssistKeys {
                tab: true,
                ..Default::default()
            },
        );
        assert_eq!(
            action,
            AssistKeyAction::Accept {
                input: format!("5 m to {selected_insert}"),
                cursor: 7 + selected_insert.len(),
            }
        );
        assert!(state.is_none());

        let mut state = Some(popup.clone());
        let action = route_assist_keys(
            "5 m to ",
            7,
            &mut state,
            AssistKeys {
                enter: true,
                ..Default::default()
            },
        );
        assert_eq!(action, AssistKeyAction::Submit);
        assert!(state.is_none());

        let mut state = Some(popup.clone());
        let action = route_assist_keys(
            "5 m to ",
            7,
            &mut state,
            AssistKeys {
                escape: true,
                ..Default::default()
            },
        );
        assert_eq!(action, AssistKeyAction::Dismiss);
        assert!(state.is_none());
        let action = route_assist_keys(
            "5 m to ",
            7,
            &mut state,
            AssistKeys {
                escape: true,
                ..Default::default()
            },
        );
        assert_eq!(action, AssistKeyAction::ClearInput);

        let mut state = Some(popup.clone());
        let insert = state.as_ref().unwrap().rows[2].insert_text.clone();
        let action = route_assist_keys(
            "5 m to ",
            7,
            &mut state,
            AssistKeys {
                click_row: Some(2),
                ..Default::default()
            },
        );
        assert_eq!(
            action,
            AssistKeyAction::Accept {
                input: format!("5 m to {insert}"),
                cursor: 7 + insert.len(),
            }
        );
        assert!(state.is_none());

        let mut closed = None;
        assert_eq!(
            route_assist_keys(
                "5 m to ",
                7,
                &mut closed,
                AssistKeys {
                    up: true,
                    ..Default::default()
                }
            ),
            AssistKeyAction::None
        );
        assert_eq!(
            route_assist_keys(
                "5 m to ",
                7,
                &mut closed,
                AssistKeys {
                    enter: true,
                    ..Default::default()
                }
            ),
            AssistKeyAction::Submit
        );

        // Rebuild popup variable to silence unused mut warning patterns.
        popup.selected = 0;
        assert_eq!(popup.selected, 0);
    }
}
