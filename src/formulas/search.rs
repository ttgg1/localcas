use std::collections::HashSet;

use super::model::{Formula, FormulaFilter};

fn formula_haystack(formula: &Formula) -> String {
    let mut out = String::new();
    out.push_str(&formula.id);
    out.push(' ');
    out.push_str(&formula.title);
    out.push(' ');
    out.push_str(&formula.subject);
    out.push(' ');
    out.push_str(&formula.topic);
    out.push(' ');
    out.push_str(&formula.level);
    out.push(' ');
    out.push_str(&formula.description);
    out.push(' ');
    out.push_str(&formula.latex);
    for tag in &formula.tags {
        out.push(' ');
        out.push_str(tag);
    }
    for variable in &formula.variables {
        out.push(' ');
        out.push_str(&variable.symbol);
        out.push(' ');
        out.push_str(&variable.meaning);
        out.push(' ');
        out.push_str(&variable.units);
    }
    for item in formula
        .assumptions
        .iter()
        .chain(formula.notes.iter())
        .chain(formula.alternate_forms.iter())
        .chain(formula.constants.iter())
    {
        out.push(' ');
        out.push_str(item);
    }
    if let Some(example) = &formula.friendly_example {
        out.push(' ');
        out.push_str(example);
    }
    if let Some(sage) = &formula.sage_equivalent {
        out.push(' ');
        out.push_str(sage);
    }
    out.to_lowercase()
}

pub fn formula_matches(
    formula: &Formula,
    query: &str,
    filter: &FormulaFilter,
    favorites: &HashSet<String>,
) -> bool {
    if let Some(subject) = &filter.subject {
        if formula.subject != *subject {
            return false;
        }
    }
    if let Some(topic) = &filter.topic {
        if formula.topic != *topic {
            return false;
        }
    }
    if let Some(level) = &filter.level {
        if formula.level != *level {
            return false;
        }
    }
    if filter.favorites_only && !favorites.contains(&formula.id) {
        return false;
    }
    let tokens: Vec<String> = query
        .split_whitespace()
        .map(|token| token.to_lowercase())
        .collect();
    if tokens.is_empty() {
        return true;
    }
    let haystack = formula_haystack(formula);
    tokens.iter().all(|token| haystack.contains(token))
}

pub fn search_formulas<'a, I>(
    formulas: I,
    query: &str,
    filter: &FormulaFilter,
    favorites: &HashSet<String>,
) -> Vec<&'a Formula>
where
    I: IntoIterator<Item = &'a Formula>,
{
    formulas
        .into_iter()
        .filter(|formula| formula_matches(formula, query, filter, favorites))
        .collect()
}

/// Input loaded when the user presses Insert for a formula.
///
/// A friendly example is preferred; otherwise `sage: <equivalent>` is used.
/// Returns `None` when neither is available.
pub fn formula_insert_input(formula: &Formula) -> Option<String> {
    if let Some(example) = &formula.friendly_example {
        let trimmed = example.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    if let Some(sage) = &formula.sage_equivalent {
        let trimmed = sage.trim();
        if !trimmed.is_empty() {
            return Some(format!("sage: {trimmed}"));
        }
    }
    None
}

pub fn recent_formulas<'a>(formulas: &'a [Formula], recent: &[String]) -> Vec<&'a Formula> {
    recent
        .iter()
        .filter_map(|id| formulas.iter().find(|formula| formula.id == *id))
        .collect()
}
