//! Pure quick-fix suggestions and exact-span editor rewrites.
//!
//! All suggestions are derived from the input text, parser diagnostics, and
//! existing pure catalogs (unit metadata, runtime constants catalog, Help
//! command/function registry). Candidates are compile-validated through the
//! normal friendly parser before they are offered. Nothing here evaluates an
//! expression, calls the worker, or changes history.

use std::collections::{HashMap, HashSet};

use crate::assist::constants::constant_for_token;
use crate::assist::units::{expr_dimension, unit_picker_rows};
use crate::constants::{ConstantSource, ConstantsCatalog};
use crate::help::{completions, CompletionKind};
use crate::mathlang::ast::{Calculation, ConversionTarget, Expr};
use crate::mathlang::diagnostics::{Diagnostic, Span};
use crate::mathlang::lexer::{lex, Token, TokenKind};
use crate::mathlang::names::{is_imaginary_unit_name, FRIENDLY_COMMANDS, FRIENDLY_FUNCTIONS};
use crate::mathlang::units::{composite_unit_dimension, UNIT_ALIASES};
use crate::mathlang::{compile, expression_free_variables, parse};

/// Category of a quick-fix rewrite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuickFixKind {
    NameTypo,
    UnitTypo,
    Delimiter,
    EquationOperator,
    ConversionTarget,
    SolveFor,
    UnknownConstant,
}

/// One actionable rewrite offered next to a diagnostic or error result card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickFix {
    pub kind: QuickFixKind,
    pub label: String,
    pub tooltip: String,
    pub span: Span,
    pub replacement: String,
    pub new_input: String,
    pub cursor: usize,
}

/// Result of applying a quick-fix rewrite to the editor input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedEdit {
    pub input: String,
    pub cursor: usize,
}

/// Replace exactly `span` in `input` with `replacement`.
///
/// Returns `None` for out-of-range, reversed, or non-character-boundary byte
/// spans. The resulting cursor is placed immediately after the inserted
/// replacement, in bytes.
pub fn replace_span(input: &str, span: Span, replacement: &str) -> Option<AppliedEdit> {
    if span.start > span.end || span.end > input.len() {
        return None;
    }
    if !input.is_char_boundary(span.start) || !input.is_char_boundary(span.end) {
        return None;
    }
    let mut next = String::with_capacity(input.len() - (span.end - span.start) + replacement.len());
    next.push_str(&input[..span.start]);
    next.push_str(replacement);
    next.push_str(&input[span.end..]);
    Some(AppliedEdit {
        cursor: span.start + replacement.len(),
        input: next,
    })
}

/// Build actionable quick fixes for inline parser diagnostics.
pub fn quick_fixes_for_diagnostics(
    input: &str,
    diagnostics: &[Diagnostic],
    catalog: &ConstantsCatalog,
) -> Vec<QuickFix> {
    quick_fixes_for_diagnostics_with_prefix(input, diagnostics, catalog, "sage:")
}

/// Build inline quick fixes for a backend-specific raw-input prefix.
pub fn quick_fixes_for_diagnostics_with_prefix(
    input: &str,
    diagnostics: &[Diagnostic],
    catalog: &ConstantsCatalog,
    raw_prefix: &str,
) -> Vec<QuickFix> {
    if is_raw_input(input, raw_prefix) || diagnostics.is_empty() {
        return Vec::new();
    }

    let tokens = lex(input).ok();
    let mut fixes = Vec::new();
    let mut counts: HashMap<QuickFixKind, usize> = HashMap::new();

    for diagnostic in diagnostics {
        if counts_for(&counts, QuickFixKind::NameTypo) >= 3
            && counts_for(&counts, QuickFixKind::UnitTypo) >= 3
            && counts_for(&counts, QuickFixKind::UnknownConstant) >= 3
            && counts_for(&counts, QuickFixKind::Delimiter) >= 3
            && counts_for(&counts, QuickFixKind::EquationOperator) >= 3
        {
            break;
        }

        if is_unknown_unit_message(&diagnostic.message) {
            add_unit_typo_fixes(input, diagnostic, &mut fixes, &mut counts);
        } else if is_unknown_constant_message(&diagnostic.message) {
            add_inline_constant_fixes(input, diagnostic, catalog, &mut fixes, &mut counts);
        } else if is_unclosed_message(&diagnostic.message) {
            add_unclosed_delimiter_fix(
                input,
                diagnostic,
                tokens.as_deref(),
                &mut fixes,
                &mut counts,
            );
        } else if is_equation_operator_message(&diagnostic.message) {
            add_equation_operator_fix(
                input,
                diagnostic,
                tokens.as_deref(),
                &mut fixes,
                &mut counts,
            );
        } else {
            add_extra_closer_fix(
                input,
                diagnostic,
                tokens.as_deref(),
                &mut fixes,
                &mut counts,
            );
        }
    }

    fixes
}

/// Build actionable quick fixes for a result-card runtime error input.
pub fn quick_fixes_for_error(
    input: &str,
    catalog: &ConstantsCatalog,
    session_names: &[String],
) -> Vec<QuickFix> {
    quick_fixes_for_error_with_prefix(input, catalog, session_names, "sage:")
}

/// Build result-card quick fixes for a backend-specific raw-input prefix.
pub fn quick_fixes_for_error_with_prefix(
    input: &str,
    catalog: &ConstantsCatalog,
    session_names: &[String],
    raw_prefix: &str,
) -> Vec<QuickFix> {
    if is_raw_input(input, raw_prefix) {
        return Vec::new();
    }

    let tokens = lex(input).ok();
    let mut fixes = Vec::new();
    let mut counts: HashMap<QuickFixKind, usize> = HashMap::new();

    if let Some(tokens) = &tokens {
        add_conversion_target_fixes(input, tokens, &mut fixes, &mut counts);
    }

    let parsed = parse(input).ok();
    if let Some(calculation) = &parsed {
        add_solve_for_fixes(
            input,
            calculation,
            tokens.as_deref(),
            catalog,
            session_names,
            &mut fixes,
            &mut counts,
        );
        add_unknown_call_fixes(
            input,
            calculation,
            tokens.as_deref(),
            session_names,
            &mut fixes,
            &mut counts,
        );
    }

    if let Some(tokens) = &tokens {
        add_runtime_constant_fixes(input, tokens, catalog, &mut fixes, &mut counts);
    }

    fixes
}

fn is_raw_input(input: &str, raw_prefix: &str) -> bool {
    !raw_prefix.is_empty() && input.trim_start().starts_with(raw_prefix)
}

fn counts_for(counts: &HashMap<QuickFixKind, usize>, kind: QuickFixKind) -> usize {
    counts.get(&kind).copied().unwrap_or(0)
}

fn push_fix(
    fixes: &mut Vec<QuickFix>,
    counts: &mut HashMap<QuickFixKind, usize>,
    mut fix: QuickFix,
) {
    if counts_for(counts, fix.kind) >= 3 {
        return;
    }
    if fixes.iter().any(|existing| {
        existing.kind == fix.kind
            && existing.span == fix.span
            && existing.replacement == fix.replacement
    }) {
        return;
    }
    fix.tooltip = ensure_no_auto_eval_note(fix.tooltip);
    *counts.entry(fix.kind).or_insert(0) += 1;
    fixes.push(fix);
}

fn ensure_no_auto_eval_note(tooltip: String) -> String {
    if tooltip.to_lowercase().contains("enter") && tooltip.to_lowercase().contains("submit") {
        tooltip
    } else {
        format!(
            "{tooltip} The input is only rewritten and will not be evaluated until you press Enter or submit."
        )
    }
}

fn rewrite_tooltip(action: &str) -> String {
    format!(
        "{action} The input is only rewritten and will not be evaluated until you press Enter or submit."
    )
}

fn build_fix(
    input: &str,
    kind: QuickFixKind,
    label: String,
    tooltip: String,
    span: Span,
    replacement: &str,
) -> Option<QuickFix> {
    let edit = replace_span(input, span, replacement)?;
    Some(QuickFix {
        kind,
        label,
        tooltip,
        span,
        replacement: replacement.to_string(),
        new_input: edit.input,
        cursor: edit.cursor,
    })
}

// ---------------------------------------------------------------------------
// Shared deterministic similarity helpers
// ---------------------------------------------------------------------------

fn similarity_threshold(query: &str) -> Option<usize> {
    let len = query.chars().count();
    if len < 2 {
        return None;
    }
    Some(3usize.min((len / 3).max(1)))
}

fn edit_distance(left: &[char], right: &[char]) -> usize {
    let mut previous: Vec<usize> = (0..=right.len()).collect();
    let mut current = vec![0usize; right.len() + 1];
    for (left_index, left_char) in left.iter().enumerate() {
        current[0] = left_index + 1;
        for (right_index, right_char) in right.iter().enumerate() {
            let substitution = previous[right_index] + usize::from(left_char != right_char);
            let deletion = previous[right_index + 1] + 1;
            let insertion = current[right_index] + 1;
            current[right_index + 1] = substitution.min(deletion).min(insertion);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[right.len()]
}

struct CandidateMatch {
    distance: usize,
    order: usize,
    replacement: String,
    term: String,
}

fn ranked_replacements(mut candidates: Vec<CandidateMatch>) -> Vec<String> {
    candidates.sort_by(|left, right| {
        left.distance
            .cmp(&right.distance)
            .then_with(|| left.order.cmp(&right.order))
            .then_with(|| left.replacement.cmp(&right.replacement))
            .then_with(|| left.term.cmp(&right.term))
    });
    let mut seen = HashSet::new();
    let mut replacements = Vec::new();
    for candidate in candidates {
        if seen.insert(candidate.replacement.clone()) {
            replacements.push(candidate.replacement);
        }
    }
    replacements.truncate(3);
    replacements
}

fn lowercase_chars(value: &str) -> Vec<char> {
    value.to_lowercase().chars().collect()
}

fn unit_candidates(query: &str) -> Vec<String> {
    let Some(threshold) = similarity_threshold(query) else {
        return Vec::new();
    };
    let query_chars = lowercase_chars(query);
    let mut candidates = Vec::new();
    let mut order = 0usize;

    for row in unit_picker_rows("", None) {
        let term_chars = lowercase_chars(&row.insert_text);
        let distance = edit_distance(&query_chars, &term_chars);
        if distance <= threshold {
            candidates.push(CandidateMatch {
                distance,
                order,
                replacement: row.insert_text.clone(),
                term: row.insert_text,
            });
        }
        order += 1;
    }
    for &(alias, canonical) in UNIT_ALIASES {
        let term_chars = lowercase_chars(alias);
        let distance = edit_distance(&query_chars, &term_chars);
        if distance <= threshold {
            candidates.push(CandidateMatch {
                distance,
                order,
                replacement: canonical.to_string(),
                term: alias.to_string(),
            });
        }
        order += 1;
    }
    ranked_replacements(candidates)
}

fn catalog_available(catalog: &ConstantsCatalog) -> bool {
    catalog.available && catalog.error.is_none()
}

fn constant_candidates(catalog: &ConstantsCatalog, query: &str) -> Vec<String> {
    if !catalog_available(catalog) {
        return Vec::new();
    }
    let Some(threshold) = similarity_threshold(query) else {
        return Vec::new();
    };
    let query_chars = lowercase_chars(query);
    let query_lower = query.to_lowercase();
    let mut candidates = Vec::new();

    for (order, constant) in catalog.entries.iter().enumerate() {
        if !matches!(
            &constant.source,
            ConstantSource::SciPy | ConstantSource::Qalculate | ConstantSource::Manifest(_)
        ) {
            continue;
        }
        let token = match &constant.source {
            ConstantSource::Manifest(_) => {
                let insert = constant.insert.trim();
                if !insert.is_empty() {
                    if constant.category == crate::constants::ConstantCategory::Physical
                        && !insert.starts_with('#')
                    {
                        format!("#{insert}")
                    } else {
                        insert.to_string()
                    }
                } else if constant.category == crate::constants::ConstantCategory::Physical {
                    format!("#{}", constant.name)
                } else {
                    constant.name.clone()
                }
            }
            ConstantSource::Qalculate
                if constant.category != crate::constants::ConstantCategory::Physical =>
            {
                constant.insert.trim().to_string()
            }
            ConstantSource::Qalculate | ConstantSource::SciPy => {
                format!("#{}", constant.name)
            }
            ConstantSource::Sage => continue,
        };
        let replacement = constant_for_token(catalog, &token)
            .map(|details| details.token)
            .unwrap_or(token);
        let mut terms: Vec<&str> = constant.aliases.iter().map(String::as_str).collect();
        terms.push(constant.name.as_str());
        for term in terms {
            if term.is_empty() {
                continue;
            }
            let term_lower = term.to_lowercase();
            let distance = if term_lower.starts_with(&query_lower) && query_chars.len() >= 3 {
                0
            } else {
                edit_distance(&query_chars, &lowercase_chars(term))
            };
            if distance <= threshold {
                candidates.push(CandidateMatch {
                    distance,
                    order,
                    replacement: replacement.clone(),
                    term: term.to_string(),
                });
            }
        }
    }
    ranked_replacements(candidates)
}

fn is_help_callable(completion: &crate::help::Completion) -> bool {
    matches!(
        completion.kind,
        CompletionKind::Command | CompletionKind::Function
    ) && (completion.detail.starts_with("Command ") || completion.detail.starts_with("Function "))
}

fn call_candidates() -> Vec<(usize, String)> {
    let mut seen = HashSet::new();
    let mut candidates = Vec::new();
    for completion in completions("", &[]) {
        if !is_help_callable(&completion) {
            continue;
        }
        if !is_callable_identifier(&completion.text) {
            continue;
        }
        if seen.insert(completion.text.clone()) {
            candidates.push((candidates.len(), completion.text));
        }
    }
    candidates
}

fn is_callable_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

fn known_call_names() -> HashSet<String> {
    let mut names = HashSet::new();
    for completion in completions("", &[]) {
        if is_help_callable(&completion) {
            names.insert(completion.text);
        }
    }
    for name in FRIENDLY_COMMANDS.iter().chain(FRIENDLY_FUNCTIONS.iter()) {
        names.insert((*name).to_string());
    }
    names
}

fn function_candidates(query: &str) -> Vec<String> {
    let Some(threshold) = similarity_threshold(query) else {
        return Vec::new();
    };
    let query_chars = lowercase_chars(query);
    let mut candidates = Vec::new();
    for (order, (_, name)) in call_candidates().into_iter().enumerate() {
        let distance = edit_distance(&query_chars, &lowercase_chars(&name));
        if distance <= threshold {
            candidates.push(CandidateMatch {
                distance,
                order,
                replacement: name.clone(),
                term: name,
            });
        }
    }
    ranked_replacements(candidates)
}

// ---------------------------------------------------------------------------
// Inline parser diagnostics: name typos
// ---------------------------------------------------------------------------

fn is_unknown_unit_message(message: &str) -> bool {
    message.starts_with("unknown unit `")
}

fn is_unknown_constant_message(message: &str) -> bool {
    message.starts_with("unknown physical constant name `#")
}

fn add_unit_typo_fixes(
    input: &str,
    diagnostic: &Diagnostic,
    fixes: &mut Vec<QuickFix>,
    counts: &mut HashMap<QuickFixKind, usize>,
) {
    let Some(raw_token) = input.get(diagnostic.span.start..diagnostic.span.end) else {
        return;
    };
    let query = raw_token.trim();
    if query.is_empty() {
        return;
    }
    for replacement in unit_candidates(query) {
        if counts_for(counts, QuickFixKind::UnitTypo) >= 3 {
            break;
        }
        let label = format!("Replace {query} with {replacement}");
        let tooltip = rewrite_tooltip(&format!(
            "Rewrite `{query}` as `{replacement}` in the input."
        ));
        let Some(fix) = build_fix(
            input,
            QuickFixKind::UnitTypo,
            label,
            tooltip,
            diagnostic.span,
            &replacement,
        ) else {
            continue;
        };
        if compile(&fix.new_input).is_err() {
            continue;
        }
        push_fix(fixes, counts, fix);
    }
}

fn add_inline_constant_fixes(
    input: &str,
    diagnostic: &Diagnostic,
    catalog: &ConstantsCatalog,
    fixes: &mut Vec<QuickFix>,
    counts: &mut HashMap<QuickFixKind, usize>,
) {
    if !catalog_available(catalog) {
        return;
    }
    let Some(raw_token) = input.get(diagnostic.span.start..diagnostic.span.end) else {
        return;
    };
    let token = raw_token.trim();
    let Some(query) = token.strip_prefix('#') else {
        return;
    };
    if query.is_empty() {
        return;
    }
    for replacement in constant_candidates(catalog, query) {
        if counts_for(counts, QuickFixKind::UnknownConstant) >= 3 {
            break;
        }
        let label = format!("Replace with {replacement}");
        let tooltip = rewrite_tooltip(&format!(
            "Rewrite `{token}` as `{replacement}` in the input."
        ));
        let Some(fix) = build_fix(
            input,
            QuickFixKind::UnknownConstant,
            label,
            tooltip,
            diagnostic.span,
            &replacement,
        ) else {
            continue;
        };
        if compile(&fix.new_input).is_err() {
            continue;
        }
        push_fix(fixes, counts, fix);
    }
}

// ---------------------------------------------------------------------------
// Inline parser diagnostics: delimiters
// ---------------------------------------------------------------------------

fn is_unclosed_message(message: &str) -> bool {
    message == "unclosed `(`" || message == "unclosed `[`"
}

fn matching_closer(kind: &TokenKind) -> Option<&'static str> {
    match kind {
        TokenKind::LParen => Some(")"),
        TokenKind::LBracket => Some("]"),
        _ => None,
    }
}

fn delimiter_scan(tokens: &[Token]) -> (Vec<TokenKind>, Vec<Span>) {
    let mut stack = Vec::new();
    let mut unmatched_closers = Vec::new();
    for token in tokens {
        match token.kind {
            TokenKind::LParen | TokenKind::LBracket => stack.push(token.kind.clone()),
            TokenKind::RParen => {
                if matches!(stack.last(), Some(TokenKind::LParen)) {
                    stack.pop();
                } else {
                    unmatched_closers.push(token.span);
                }
            }
            TokenKind::RBracket => {
                if matches!(stack.last(), Some(TokenKind::LBracket)) {
                    stack.pop();
                } else {
                    unmatched_closers.push(token.span);
                }
            }
            _ => {}
        }
    }
    (stack, unmatched_closers)
}

fn add_unclosed_delimiter_fix(
    input: &str,
    diagnostic: &Diagnostic,
    tokens: Option<&[Token]>,
    fixes: &mut Vec<QuickFix>,
    counts: &mut HashMap<QuickFixKind, usize>,
) {
    let suffix = tokens
        .map(delimiter_scan)
        .map(|(stack, _)| {
            stack
                .iter()
                .rev()
                .filter_map(matching_closer)
                .collect::<String>()
        })
        .filter(|suffix| !suffix.is_empty())
        .unwrap_or_else(|| {
            if diagnostic.message == "unclosed `(`" {
                ")".to_string()
            } else {
                "]".to_string()
            }
        });
    let label = format!("Add {suffix}");
    let span = Span::new(input.len(), input.len());
    let tooltip = rewrite_tooltip(&format!(
        "Add `{suffix}` at the end of the input to close the delimiter."
    ));
    let Some(fix) = build_fix(
        input,
        QuickFixKind::Delimiter,
        label,
        tooltip,
        span,
        &suffix,
    ) else {
        return;
    };
    if compile(&fix.new_input).is_err() {
        return;
    }
    push_fix(fixes, counts, fix);
}

fn add_extra_closer_fix(
    input: &str,
    diagnostic: &Diagnostic,
    tokens: Option<&[Token]>,
    fixes: &mut Vec<QuickFix>,
    counts: &mut HashMap<QuickFixKind, usize>,
) {
    let Some(tokens) = tokens else {
        return;
    };
    let Some(token) = tokens
        .iter()
        .find(|token| token.span == diagnostic.span)
        .cloned()
    else {
        return;
    };
    let symbol = match token.kind {
        TokenKind::RParen => ")",
        TokenKind::RBracket => "]",
        _ => return,
    };
    let (_, unmatched_closers) = delimiter_scan(tokens);
    if !unmatched_closers.contains(&token.span) {
        return;
    }
    let label = format!("Remove {symbol}");
    let tooltip = rewrite_tooltip(&format!("Remove the unmatched `{symbol}` from the input."));
    let Some(fix) = build_fix(
        input,
        QuickFixKind::Delimiter,
        label,
        tooltip,
        token.span,
        "",
    ) else {
        return;
    };
    if compile(&fix.new_input).is_err() {
        return;
    }
    push_fix(fixes, counts, fix);
}

// ---------------------------------------------------------------------------
// Inline parser diagnostics: top-level equation operator
// ---------------------------------------------------------------------------

fn is_equation_operator_message(message: &str) -> bool {
    message.starts_with("unexpected `=`:")
}

fn add_equation_operator_fix(
    input: &str,
    diagnostic: &Diagnostic,
    tokens: Option<&[Token]>,
    fixes: &mut Vec<QuickFix>,
    counts: &mut HashMap<QuickFixKind, usize>,
) {
    let Some(tokens) = tokens else {
        return;
    };
    // Valid leading assignments and constant declarations are never touched.
    if matches!(
        (tokens.first(), tokens.get(1)),
        (
            Some(Token {
                kind: TokenKind::Ident(_),
                ..
            }),
            Some(Token {
                kind: TokenKind::Equals,
                ..
            })
        )
    ) {
        return;
    }
    let Some(index) = tokens
        .iter()
        .position(|token| token.span == diagnostic.span && token.kind == TokenKind::Equals)
    else {
        return;
    };
    let mut depth = 0usize;
    for token in &tokens[..index] {
        match token.kind {
            TokenKind::LParen | TokenKind::LBracket => depth += 1,
            TokenKind::RParen | TokenKind::RBracket => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    if depth != 0 {
        return;
    }

    let tooltip = "Replace the single `=` with `==` so this becomes an equation that auto-solves without evaluating. The input is only rewritten and will not be evaluated until you press Enter or submit.".to_string();
    let Some(fix) = build_fix(
        input,
        QuickFixKind::EquationOperator,
        "Use == to solve".to_string(),
        tooltip,
        diagnostic.span,
        "==",
    ) else {
        return;
    };
    if compile(&fix.new_input).is_err() {
        return;
    }
    push_fix(fixes, counts, fix);
}

// ---------------------------------------------------------------------------
// Result-card runtime errors: conversion dimension mismatch
// ---------------------------------------------------------------------------

fn add_conversion_target_fixes(
    input: &str,
    tokens: &[Token],
    fixes: &mut Vec<QuickFix>,
    counts: &mut HashMap<QuickFixKind, usize>,
) {
    let Ok(calculation) = parse(input) else {
        return;
    };
    let expr = match &calculation {
        Calculation::Expression(expr) => expr,
        Calculation::Assignment { value, .. } => value,
        Calculation::ConstantDeclaration { .. } | Calculation::RawSage { .. } => return,
    };
    let mut conversions = Vec::new();
    collect_conversions(expr, &mut conversions);

    for conversion in conversions {
        if counts_for(counts, QuickFixKind::ConversionTarget) >= 3 {
            break;
        }
        let Expr::Conversion {
            expr: inner,
            target,
            span,
        } = conversion
        else {
            continue;
        };
        let ConversionTarget::Units(unit) = target else {
            continue;
        };
        let Some(source_dimension) = expr_dimension(inner) else {
            continue;
        };
        let Some(target_dimension) = composite_unit_dimension(unit) else {
            continue;
        };
        if source_dimension.compatible(&target_dimension) {
            continue;
        }
        let Some(target_span) = conversion_target_span(tokens, *span, inner.span()) else {
            continue;
        };
        let Some(old_target) = input.get(target_span.start..target_span.end) else {
            continue;
        };
        let old_label = old_target.trim();
        if old_label.is_empty() {
            continue;
        }
        let current_canonical = unit.canonical_string();
        for row in unit_picker_rows("", Some(source_dimension)) {
            if counts_for(counts, QuickFixKind::ConversionTarget) >= 3 {
                break;
            }
            if row.insert_text == current_canonical || row.insert_text == old_label {
                continue;
            }
            let label = format!("Replace {old_label} with {}", row.insert_text);
            let tooltip = rewrite_tooltip(&format!(
                "Replace the conversion target `{old_label}` with `{}` in the input.",
                row.insert_text
            ));
            let Some(fix) = build_fix(
                input,
                QuickFixKind::ConversionTarget,
                label,
                tooltip,
                target_span,
                &row.insert_text,
            ) else {
                continue;
            };
            if compile(&fix.new_input).is_err() {
                continue;
            }
            push_fix(fixes, counts, fix);
        }
    }
}

fn for_each_child<'a>(expr: &'a Expr, mut visit: impl FnMut(&'a Expr)) {
    match expr {
        Expr::Number { .. }
        | Expr::Ident { .. }
        | Expr::PhysicalConstant { .. }
        | Expr::UnitQuantity { .. } => {}
        Expr::Unary { expr, .. }
        | Expr::Factorial { expr, .. }
        | Expr::Derivative { expr, .. }
        | Expr::Transform { expr, .. } => visit(expr),
        Expr::Binary { lhs, rhs, .. } | Expr::Equation { lhs, rhs, .. } => {
            visit(lhs);
            visit(rhs);
        }
        Expr::Call { args, .. } | Expr::Vector { items: args, .. } => {
            for arg in args {
                visit(arg);
            }
        }
        Expr::Integral {
            integrand,
            lower,
            upper,
            ..
        } => {
            visit(integrand);
            if let Some(lower) = lower {
                visit(lower);
            }
            if let Some(upper) = upper {
                visit(upper);
            }
        }
        Expr::Limit { target, expr, .. } => {
            visit(target);
            visit(expr);
        }
        Expr::SumProduct {
            expr, lower, upper, ..
        } => {
            visit(expr);
            visit(lower);
            visit(upper);
        }
        Expr::Plot {
            expr, lower, upper, ..
        } => {
            visit(expr);
            if let Some(lower) = lower {
                visit(lower);
            }
            if let Some(upper) = upper {
                visit(upper);
            }
        }
        Expr::Taylor { expr, point, .. } => {
            visit(expr);
            if let Some(point) = point {
                visit(point);
            }
        }
        Expr::NInt {
            expr, lower, upper, ..
        }
        | Expr::FindRoot {
            expr, lower, upper, ..
        } => {
            visit(expr);
            visit(lower);
            visit(upper);
        }
        Expr::NSolve {
            equation, guess, ..
        } => {
            visit(equation);
            visit(guess);
        }
        Expr::Matrix { rows, .. } => {
            for entry in rows.iter().flatten() {
                visit(entry);
            }
        }
        Expr::EquationList { equations, .. } => {
            for equation in equations {
                visit(equation);
            }
        }
        Expr::Prime { arg, .. } => {
            if let Some(arg) = arg {
                visit(arg);
            }
        }
        Expr::Ode {
            equation,
            initial_conditions,
            ..
        } => {
            visit(equation);
            for condition in initial_conditions {
                visit(&condition.point);
                visit(&condition.value);
            }
        }
        Expr::Pde { equation, .. } => visit(equation),
        Expr::Quantity { value, .. } => visit(value),
        Expr::Conversion { expr, .. } => visit(expr),
    }
}

fn collect_conversions<'a>(expr: &'a Expr, out: &mut Vec<&'a Expr>) {
    if matches!(expr, Expr::Conversion { .. }) {
        out.push(expr);
    }
    for_each_child(expr, |child| collect_conversions(child, out));
}

fn conversion_target_span(
    tokens: &[Token],
    conversion_span: Span,
    inner_span: Span,
) -> Option<Span> {
    let mut keyword_index = None;
    for (index, token) in tokens.iter().enumerate() {
        if token.span.start < inner_span.end || token.span.end > conversion_span.end {
            continue;
        }
        let is_keyword = matches!(token.kind, TokenKind::Arrow)
            || matches!(&token.kind, TokenKind::Ident(name) if name == "to");
        if is_keyword {
            keyword_index = Some(index);
            break;
        }
    }
    let keyword_index = keyword_index?;
    let target = tokens.get(keyword_index + 1)?;
    if target.span.start >= conversion_span.end || target.span.end > conversion_span.end {
        return None;
    }
    let class_end = tokens
        .iter()
        .filter(|token| {
            token.span.start >= target.span.start && token.span.end <= conversion_span.end
        })
        .map(|token| token.span.end)
        .max()
        .unwrap_or(conversion_span.end);
    Some(Span::new(
        target.span.start,
        class_end.min(conversion_span.end),
    ))
}

// ---------------------------------------------------------------------------
// Result-card runtime errors: auto-solve unknown count
// ---------------------------------------------------------------------------

fn add_solve_for_fixes(
    input: &str,
    calculation: &Calculation,
    tokens: Option<&[Token]>,
    catalog: &ConstantsCatalog,
    session_names: &[String],
    fixes: &mut Vec<QuickFix>,
    counts: &mut HashMap<QuickFixKind, usize>,
) {
    if counts_for(counts, QuickFixKind::SolveFor) >= 3 {
        return;
    }
    let Calculation::Expression(expr) = calculation else {
        return;
    };
    let Expr::Call { name, args, .. } = expr else {
        return;
    };
    if name != "solve" || args.len() != 1 {
        return;
    }
    let equation = &args[0];
    if !matches!(equation, Expr::Equation { .. }) {
        return;
    }
    let Some(tokens) = tokens else {
        return;
    };
    // Explicit solve(...) calls and assignments stay untouched.
    if matches!(
        tokens.first().map(|token| &token.kind),
        Some(TokenKind::Ident(name)) if name == "solve"
    ) && matches!(
        tokens.get(1).map(|token| &token.kind),
        Some(TokenKind::LParen)
    ) {
        return;
    }
    // Only a depth-zero `==` is auto-solve input. Parenthesized equations
    // and parenthesized explicit solve calls must stay untouched.
    let mut depth = 0usize;
    let mut has_top_level_double_equals = false;
    for token in tokens {
        match token.kind {
            TokenKind::LParen | TokenKind::LBracket => depth += 1,
            TokenKind::RParen | TokenKind::RBracket => depth = depth.saturating_sub(1),
            TokenKind::DoubleEquals if depth == 0 => has_top_level_double_equals = true,
            _ => {}
        }
    }
    if !has_top_level_double_equals {
        return;
    }

    let mut free_variables = expression_free_variables(equation);
    free_variables.retain(|(name, _)| {
        !is_imaginary_unit_name(name)
            && !session_names.iter().any(|session| session == name)
            && !is_catalog_constant_name(catalog, name)
    });
    if free_variables.len() < 2 {
        return;
    }

    let trimmed_start = input.len() - input.trim_start().len();
    let trimmed_end = input.trim_end().len();
    if trimmed_start >= trimmed_end
        || !input.is_char_boundary(trimmed_start)
        || !input.is_char_boundary(trimmed_end)
    {
        return;
    }
    let equation_source = &input[trimmed_start..trimmed_end];
    for (name, _) in free_variables {
        if counts_for(counts, QuickFixKind::SolveFor) >= 3 {
            break;
        }
        let replacement = format!("solve({equation_source}, {name})");
        let label = format!("Solve for {name}");
        let tooltip = rewrite_tooltip(&format!(
            "Rewrite the equation as `{replacement}` so it solves for `{name}`."
        ));
        let Some(fix) = build_fix(
            input,
            QuickFixKind::SolveFor,
            label,
            tooltip,
            Span::new(trimmed_start, trimmed_end),
            &replacement,
        ) else {
            continue;
        };
        if compile(&fix.new_input).is_err() {
            continue;
        }
        push_fix(fixes, counts, fix);
    }
}

fn is_catalog_constant_name(catalog: &ConstantsCatalog, name: &str) -> bool {
    catalog.entries.iter().any(|constant| {
        matches!(
            &constant.source,
            ConstantSource::Sage | ConstantSource::Qalculate | ConstantSource::Manifest(_)
        ) && (constant.name == name
            || constant.insert.trim_start_matches('#') == name
            || constant.aliases.iter().any(|alias| alias == name))
    })
}

// ---------------------------------------------------------------------------
// Result-card runtime errors: unknown called function/command
// ---------------------------------------------------------------------------

fn add_unknown_call_fixes(
    input: &str,
    calculation: &Calculation,
    tokens: Option<&[Token]>,
    session_names: &[String],
    fixes: &mut Vec<QuickFix>,
    counts: &mut HashMap<QuickFixKind, usize>,
) {
    if counts_for(counts, QuickFixKind::NameTypo) >= 3 {
        return;
    }
    let value = match calculation {
        Calculation::Expression(expr) => expr,
        Calculation::Assignment { value, .. } => value,
        Calculation::ConstantDeclaration { .. } | Calculation::RawSage { .. } => return,
    };
    let mut calls = Vec::new();
    collect_calls(value, &mut calls);
    let known_names = known_call_names();
    let Some(tokens) = tokens else {
        return;
    };

    for (name, call_span) in calls {
        if counts_for(counts, QuickFixKind::NameTypo) >= 3 {
            break;
        }
        if name.is_empty()
            || name.starts_with("__")
            || known_names.contains(&name)
            || session_names.iter().any(|session| session == &name)
        {
            continue;
        }
        let Some(name_span) = call_name_span(input, tokens, &name, call_span) else {
            continue;
        };
        let Some(display_name) = input.get(name_span.start..name_span.end) else {
            continue;
        };
        let display_name = display_name.to_string();
        for replacement in function_candidates(&display_name) {
            if counts_for(counts, QuickFixKind::NameTypo) >= 3 {
                break;
            }
            if replacement == display_name {
                continue;
            }
            let label = format!("Replace {display_name} with {replacement}");
            let tooltip = rewrite_tooltip(&format!(
                "Rewrite `{display_name}` as `{replacement}` in the input."
            ));
            let Some(fix) = build_fix(
                input,
                QuickFixKind::NameTypo,
                label,
                tooltip,
                name_span,
                &replacement,
            ) else {
                continue;
            };
            if compile(&fix.new_input).is_err() {
                continue;
            }
            push_fix(fixes, counts, fix);
        }
    }
}

fn collect_calls(expr: &Expr, out: &mut Vec<(String, Span)>) {
    if let Expr::Call { name, span, .. } = expr {
        out.push((name.clone(), *span));
    }
    for_each_child(expr, |child| collect_calls(child, out));
}

fn call_name_span(
    input: &str,
    tokens: &[Token],
    normalized_name: &str,
    call_span: Span,
) -> Option<Span> {
    if let Some(token) = tokens.iter().find(|token| {
        token.span.start == call_span.start
            && matches!(&token.kind, TokenKind::Ident(name) if name == normalized_name)
    }) {
        return Some(token.span);
    }
    tokens
        .iter()
        .find(|token| {
            token.span.start >= call_span.start
                && token.span.end <= call_span.end
                && matches!(&token.kind, TokenKind::Ident(name) if name == normalized_name)
        })
        .map(|token| token.span)
        .filter(|span| input.get(span.start..span.end).is_some())
}

// ---------------------------------------------------------------------------
// Result-card runtime errors: unknown physical constant
// ---------------------------------------------------------------------------

fn add_runtime_constant_fixes(
    input: &str,
    tokens: &[Token],
    catalog: &ConstantsCatalog,
    fixes: &mut Vec<QuickFix>,
    counts: &mut HashMap<QuickFixKind, usize>,
) {
    if !catalog_available(catalog) {
        return;
    }
    for index in 0..tokens.len() {
        if counts_for(counts, QuickFixKind::UnknownConstant) >= 3 {
            break;
        }
        let token = &tokens[index];
        if !matches!(token.kind, TokenKind::Hash) {
            continue;
        }
        let Some(next) = tokens.get(index + 1) else {
            continue;
        };
        if next.span.start != token.span.end {
            continue;
        }
        if !matches!(&next.kind, TokenKind::Ident(_)) {
            continue;
        }
        let span = Span::new(token.span.start, next.span.end);
        let Some(raw_token) = input.get(span.start..span.end) else {
            continue;
        };
        let Some(name) = raw_token.strip_prefix('#') else {
            continue;
        };
        if name.is_empty()
            || !name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            continue;
        }
        if constant_for_token(catalog, raw_token).is_some() {
            continue;
        }
        for replacement in constant_candidates(catalog, name) {
            if counts_for(counts, QuickFixKind::UnknownConstant) >= 3 {
                break;
            }
            let label = format!("Replace with {replacement}");
            let tooltip = rewrite_tooltip(&format!(
                "Rewrite `{raw_token}` as `{replacement}` in the input."
            ));
            let Some(fix) = build_fix(
                input,
                QuickFixKind::UnknownConstant,
                label,
                tooltip,
                span,
                &replacement,
            ) else {
                continue;
            };
            if compile(&fix.new_input).is_err() {
                continue;
            }
            push_fix(fixes, counts, fix);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assist::unit_picker_rows;
    use crate::constants::ConstantsCatalog;
    use crate::mathlang::units::UnitDimension;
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

    fn fixture_entries() -> Vec<ConstantEntry> {
        vec![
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
        ]
    }

    fn available_catalog() -> ConstantsCatalog {
        ConstantsCatalog::from_response(Response::Constants {
            id: 1,
            ok: true,
            available: true,
            codata: Some("CODATA 2022".into()),
            entries: fixture_entries(),
            error: None,
        })
        .expect("fixture catalog")
    }

    fn unavailable_catalog() -> ConstantsCatalog {
        ConstantsCatalog::from_response(Response::Constants {
            id: 2,
            ok: true,
            available: false,
            codata: None,
            entries: Vec::new(),
            error: Some(ErrorInfo {
                kind: "ImportError".into(),
                message: "SciPy missing for test".into(),
            }),
        })
        .expect("unavailable fixture catalog")
    }

    fn diagnostic_fixes(input: &str, catalog: &ConstantsCatalog) -> Vec<QuickFix> {
        let diagnostics = compile(input).expect_err("input should fail to compile");
        quick_fixes_for_diagnostics(input, &diagnostics, catalog)
    }

    fn assert_fix_compiles_and_rewrites(input: &str, fix: &QuickFix) {
        assert!(
            compile(&fix.new_input).is_ok(),
            "fix `{}` produced non-compiling input `{}`",
            fix.label,
            fix.new_input
        );
        let edit = replace_span(input, fix.span, &fix.replacement).expect("valid fix span");
        assert_eq!(fix.new_input, edit.input);
        assert_eq!(fix.cursor, edit.cursor);
        let tooltip = fix.tooltip.to_lowercase();
        assert!(
            tooltip.contains("enter") && tooltip.contains("submit"),
            "tooltip must state evaluation waits for Enter/submit: {}",
            fix.tooltip
        );
    }

    fn labels(fixes: &[QuickFix]) -> Vec<&str> {
        fixes.iter().map(|fix| fix.label.as_str()).collect()
    }

    #[test]
    fn replace_span_is_utf8_safe_and_placements_are_byte_exact() {
        let edit = replace_span("2 + 3", Span::new(4, 5), "10")
            .expect("valid replacement inside expression");
        assert_eq!(edit.input, "2 + 10");
        assert_eq!(edit.cursor, 6);

        let insert = replace_span("(2", Span::new(2, 2), ")").expect("append at end");
        assert_eq!(insert.input, "(2)");
        assert_eq!(insert.cursor, 3);

        let utf8_input = "α = 5 m to fot";
        let alpha_len = "α".len();
        let span = Span::new(alpha_len, alpha_len + 1);
        let edit = replace_span(utf8_input, span, "β").expect("UTF-8 boundary replacement");
        assert_eq!(edit.input, "αβ= 5 m to fot");
        assert_eq!(edit.cursor, alpha_len + "β".len());

        assert_eq!(
            replace_span("abc", Span::new(1, 1), "XY").unwrap().cursor,
            3
        );
        assert_eq!(replace_span("abc", Span::new(1, 3), "").unwrap().cursor, 1);
        assert_eq!(replace_span("α", Span::new(0, 1), "x"), None);
        assert_eq!(replace_span("abc", Span::new(2, 1), "x"), None);
        assert_eq!(replace_span("abc", Span::new(0, 4), "x"), None);
        assert_eq!(replace_span("abc", Span::new(4, 4), "x"), None);
        assert_eq!(replace_span("abc", Span::new(1, 99), "x"), None);
    }

    #[test]
    fn unknown_unit_typos_suggest_nearest_units_with_compile_checked_labels() {
        let catalog = available_catalog();

        for (input, expected_label, expected_new, replacement, span, cursor) in [
            (
                "unit(fot)",
                "Replace fot with ft",
                "unit(ft)",
                "ft",
                Span::new(5, 8),
                7,
            ),
            (
                "unit(kgg)",
                "Replace kgg with kg",
                "unit(kg)",
                "kg",
                Span::new(5, 8),
                7,
            ),
            (
                "5 m to fot",
                "Replace fot with ft",
                "5 m to ft",
                "ft",
                Span::new(7, 10),
                9,
            ),
        ] {
            let fixes = diagnostic_fixes(input, &catalog);
            assert_eq!(fixes.len(), 1, "{input}: {fixes:?}");
            let fix = &fixes[0];
            assert_eq!(fix.kind, QuickFixKind::UnitTypo);
            assert_eq!(fix.label, expected_label);
            assert_eq!(fix.new_input, expected_new);
            assert_eq!(fix.replacement, replacement);
            assert_eq!(fix.span, span);
            assert_eq!(fix.cursor, cursor);
            assert_fix_compiles_and_rewrites(input, fix);
        }
    }

    #[test]
    fn unknown_unit_typos_skip_short_queries_and_false_positives() {
        let catalog = available_catalog();
        for input in ["unit(zzzzzz)", "unit(q)", "unit(supercalifragilistic)"] {
            assert!(
                diagnostic_fixes(input, &catalog).is_empty(),
                "{input} must not get a unit typo fix: {:?}",
                diagnostic_fixes(input, &catalog)
            );
        }
        assert!(unit_candidates("q").is_empty());
        assert!(unit_candidates("zzzzzz").is_empty());
    }

    #[test]
    fn unit_and_constant_candidates_are_deterministic_deduped_and_capped() {
        for query in ["ft", "meter", "kgg", "fot", "mss", "kmm"] {
            let first = unit_candidates(query);
            assert_eq!(first, unit_candidates(query), "deterministic for {query}");
            assert!(first.len() <= 3, "cap for {query}: {first:?}");
            let unique: HashSet<&String> = first.iter().collect();
            assert_eq!(unique.len(), first.len(), "dedup for {query}: {first:?}");
        }
        assert_eq!(
            unit_candidates("ft").first().map(String::as_str),
            Some("ft")
        );
        assert_eq!(unit_candidates("meter"), vec!["m".to_string()]);

        let catalog = available_catalog();
        for query in ["c", "sped_of_light", "speed_of_lights", "Boltzman"] {
            let first = constant_candidates(&catalog, query);
            assert_eq!(
                first,
                constant_candidates(&catalog, query),
                "deterministic for {query}"
            );
            assert!(first.len() <= 3, "cap for {query}: {first:?}");
            let unique: HashSet<&String> = first.iter().collect();
            assert_eq!(unique.len(), first.len(), "dedup for {query}: {first:?}");
        }
        assert!(constant_candidates(&catalog, "c").is_empty());
        assert!(constant_candidates(&catalog, "sp").is_empty());
        assert!(constant_candidates(&catalog, "bo").is_empty());
    }

    #[test]
    fn inline_unknown_physical_constant_uses_loaded_catalog_only() {
        let available = available_catalog();
        let fixes = diagnostic_fixes("#spe", &available);
        assert_eq!(fixes.len(), 1, "{fixes:?}");
        let fix = &fixes[0];
        assert_eq!(fix.kind, QuickFixKind::UnknownConstant);
        assert_eq!(fix.label, "Replace with #c");
        assert_eq!(fix.replacement, "#c");
        assert_eq!(fix.span, Span::new(0, 4));
        assert_eq!(fix.new_input, "#c");
        assert_eq!(fix.cursor, 2);
        assert_fix_compiles_and_rewrites("#spe", fix);

        assert!(diagnostic_fixes("#foo", &available).is_empty());
        assert!(diagnostic_fixes("#zzzzzz", &available).is_empty());
        assert!(diagnostic_fixes("#sp", &available).is_empty());
        assert!(diagnostic_fixes("#bo", &available).is_empty());
        assert!(quick_fixes_for_error("#sp", &available, &[]).is_empty());
        assert!(quick_fixes_for_error("#bo", &available, &[]).is_empty());

        let unavailable = unavailable_catalog();
        assert!(diagnostic_fixes("#spe", &unavailable).is_empty());
        assert!(diagnostic_fixes("#spe", &available)
            .iter()
            .all(|fix| compile(&fix.new_input).is_ok()));
    }

    #[test]
    fn inline_utf8_spans_and_invalid_diagnostic_spans_are_safe() {
        let catalog = available_catalog();
        let input = "α = 5 m to fot";
        let fixes = diagnostic_fixes(input, &catalog);
        assert_eq!(fixes.len(), 1, "{fixes:?}");
        let fix = &fixes[0];
        assert_eq!(fix.label, "Replace fot with ft");
        assert_eq!(fix.new_input, "α = 5 m to ft");
        assert_eq!(fix.cursor, "α = 5 m to ft".len());
        assert_fix_compiles_and_rewrites(input, fix);

        let bad_spans = [
            Diagnostic {
                span: Span::new(0, 999),
                message: "unknown unit `fot`".to_string(),
                hint: None,
            },
            Diagnostic {
                span: Span::new(0, 1),
                message: "unknown unit `fot`".to_string(),
                hint: None,
            },
            Diagnostic {
                span: Span::new(5, 2),
                message: "unexpected `=`".to_string(),
                hint: None,
            },
        ];
        assert!(quick_fixes_for_diagnostics("α", &bad_spans, &catalog).is_empty());
    }

    #[test]
    fn raw_sage_suppresses_diagnostic_and_error_fixes() {
        let catalog = available_catalog();
        let raw = Diagnostic {
            span: Span::new(5, 8),
            message: "unknown unit `fot`".to_string(),
            hint: None,
        };
        assert!(quick_fixes_for_diagnostics("sage: fot", &[raw], &catalog).is_empty());
        assert!(quick_fixes_for_error("sage: simplfy(x)", &catalog, &[]).is_empty());
        assert!(quick_fixes_for_error("sage: #sped_of_light", &catalog, &[]).is_empty());
        assert!(quick_fixes_for_error("  sage: x + y == 3", &catalog, &[]).is_empty());
        assert!(quick_fixes_for_error("sage: 5 m to s", &catalog, &[]).is_empty());
    }

    #[test]
    fn delimiter_repairs_append_missing_closers_and_remove_extra_closers() {
        let catalog = available_catalog();

        let fixes = diagnostic_fixes("(2 + 3", &catalog);
        assert_eq!(fixes.len(), 1, "{fixes:?}");
        let fix = &fixes[0];
        assert_eq!(fix.kind, QuickFixKind::Delimiter);
        assert_eq!(fix.label, "Add )");
        assert_eq!(fix.span, Span::new(6, 6));
        assert_eq!(fix.replacement, ")");
        assert_eq!(fix.new_input, "(2 + 3)");
        assert_eq!(fix.cursor, 7);
        assert_fix_compiles_and_rewrites("(2 + 3", fix);

        let fixes = diagnostic_fixes("[1, 2", &catalog);
        assert_eq!(fixes.len(), 1, "{fixes:?}");
        assert_eq!(fixes[0].label, "Add ]");
        assert_eq!(fixes[0].new_input, "[1, 2]");
        assert_fix_compiles_and_rewrites("[1, 2", &fixes[0]);

        let fixes = diagnostic_fixes("2)", &catalog);
        assert_eq!(fixes.len(), 1, "{fixes:?}");
        assert_eq!(fixes[0].label, "Remove )");
        assert_eq!(fixes[0].span, Span::new(1, 2));
        assert_eq!(fixes[0].new_input, "2");
        assert_fix_compiles_and_rewrites("2)", &fixes[0]);

        let fixes = diagnostic_fixes("[1, 2]]", &catalog);
        assert_eq!(fixes.len(), 1, "{fixes:?}");
        assert_eq!(fixes[0].label, "Remove ]");
        assert_eq!(fixes[0].span, Span::new(6, 7));
        assert_eq!(fixes[0].new_input, "[1, 2]");
        assert_fix_compiles_and_rewrites("[1, 2]]", &fixes[0]);

        let fixes = diagnostic_fixes("(2))", &catalog);
        assert_eq!(fixes.len(), 1, "{fixes:?}");
        assert_eq!(fixes[0].label, "Remove )");
        assert_eq!(fixes[0].new_input, "(2)");

        // Mismatched delimiters are never rewritten into invalid input.
        assert!(diagnostic_fixes("(2]", &catalog).is_empty());
        assert!(diagnostic_fixes("1 + )", &catalog).is_empty());
        assert!(diagnostic_fixes(")", &catalog).is_empty());
    }

    #[test]
    fn top_level_single_equals_becomes_auto_solve_equation_only() {
        let catalog = available_catalog();

        for (input, expected_new, span) in [
            ("x^2 = 4", "x^2 == 4", Span::new(4, 5)),
            ("x + y = 3", "x + y == 3", Span::new(6, 7)),
        ] {
            let fixes = diagnostic_fixes(input, &catalog);
            assert_eq!(fixes.len(), 1, "{input}: {fixes:?}");
            let fix = &fixes[0];
            assert_eq!(fix.kind, QuickFixKind::EquationOperator);
            assert_eq!(fix.label, "Use == to solve");
            assert_eq!(fix.span, span);
            assert_eq!(fix.replacement, "==");
            assert_eq!(fix.new_input, expected_new);
            assert_eq!(fix.cursor, span.start + 2);
            let tooltip = fix.tooltip.to_lowercase();
            assert!(tooltip.contains("auto-solves"), "{}", fix.tooltip);
            assert!(tooltip.contains("without evaluating"), "{}", fix.tooltip);
            assert_fix_compiles_and_rewrites(input, fix);
        }

        for valid in ["x = 4", "a = 5", "phi = const", "solve(x^2 = 4, x)"] {
            assert!(compile(valid).is_ok(), "{valid}");
            assert!(
                quick_fixes_for_diagnostics(valid, &[], &catalog).is_empty(),
                "{valid}"
            );
            assert!(
                quick_fixes_for_error(valid, &catalog, &[]).is_empty(),
                "{valid}"
            );
        }
        assert!(diagnostic_fixes("2 + (x = 4)", &catalog).is_empty());
        let extra = diagnostic_fixes("x^2 = 1 == 2", &catalog);
        assert!(
            extra
                .iter()
                .all(|fix| fix.kind != QuickFixKind::EquationOperator),
            "{extra:?}"
        );
    }

    #[test]
    fn conversion_mismatch_suggests_only_compatible_target_units() {
        let catalog = available_catalog();
        let input = "5 m to s";
        let fixes = quick_fixes_for_error(input, &catalog, &[]);
        let expected: Vec<String> = unit_picker_rows("", Some(UnitDimension::LENGTH))
            .into_iter()
            .map(|row| row.insert_text)
            .take(3)
            .collect();
        assert_eq!(
            labels(&fixes),
            expected
                .iter()
                .map(|unit| format!("Replace s with {unit}"))
                .collect::<Vec<_>>()
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
        );
        assert_eq!(fixes.len(), 3);
        for fix in &fixes {
            assert_eq!(fix.kind, QuickFixKind::ConversionTarget);
            assert_eq!(fix.span, Span::new(7, 8));
            assert_ne!(fix.replacement, "s");
            assert_eq!(fix.new_input, format!("5 m to {}", fix.replacement));
            assert_fix_compiles_and_rewrites(input, fix);
        }
        assert!(fixes.iter().any(|fix| fix.replacement == "m"));
        assert!(fixes.iter().any(|fix| fix.replacement == "km"));
        assert!(fixes
            .iter()
            .all(|fix| unit_picker_rows("", Some(UnitDimension::LENGTH))
                .iter()
                .any(|row| row.insert_text == fix.replacement)));

        assert!(quick_fixes_for_error("5 m to ft", &catalog, &[]).is_empty());
        assert!(quick_fixes_for_error("x m to s", &catalog, &[]).is_empty());
        assert!(quick_fixes_for_error("5 m + 2 s", &catalog, &[]).is_empty());

        // Aliases are compared by canonical target unit; nested conversions
        // still rewrite only the target span.
        let nested = quick_fixes_for_error("x = 5 m to s", &catalog, &[]);
        assert!(!nested.is_empty());
        assert_eq!(nested[0].new_input, "x = 5 m to m");
        assert_eq!(nested[0].span, Span::new(11, 12));
        assert_fix_compiles_and_rewrites("x = 5 m to s", &nested[0]);
    }

    #[test]
    fn auto_solve_with_multiple_unknowns_offers_one_solve_per_unknown() {
        let catalog = available_catalog();
        let input = "x + y == 3";
        let fixes = quick_fixes_for_error(input, &catalog, &[]);
        assert_eq!(labels(&fixes), vec!["Solve for x", "Solve for y"]);
        assert_eq!(fixes[0].new_input, "solve(x + y == 3, x)");
        assert_eq!(fixes[1].new_input, "solve(x + y == 3, y)");
        assert_eq!(fixes[0].span, Span::new(0, input.len()));
        assert_eq!(fixes[1].span, Span::new(0, input.len()));
        for fix in &fixes {
            assert_eq!(fix.kind, QuickFixKind::SolveFor);
            assert_eq!(
                fix.cursor,
                fix.replacement.len(),
                "cursor must follow the whole rewritten input"
            );
            assert_eq!(fix.replacement, fix.new_input);
            assert_fix_compiles_and_rewrites(input, fix);
        }

        let trimmed = quick_fixes_for_error("  x + y == 3  ", &catalog, &[]);
        assert_eq!(trimmed.len(), 2);
        assert_eq!(trimmed[0].span, Span::new(2, 2 + input.len()));

        // Session names and constants are not unknowns.
        let session = vec!["a".to_string()];
        let fixes = quick_fixes_for_error("a + x + y == 3", &catalog, &session);
        assert_eq!(labels(&fixes), vec!["Solve for x", "Solve for y"]);
        assert!(quick_fixes_for_error("a + x == 3", &catalog, &session).is_empty());
        assert!(
            quick_fixes_for_error("x + y == 3", &catalog, &["x".to_string(), "y".to_string()])
                .is_empty()
        );

        let fixes = quick_fixes_for_error("x + pi + y == 3", &catalog, &[]);
        assert_eq!(labels(&fixes), vec!["Solve for x", "Solve for y"]);
        assert!(quick_fixes_for_error("x + pi == 3", &catalog, &[]).is_empty());

        for untouched in [
            "1 + 2 == 3",
            "x^2 == 4",
            "x == 3",
            "solve(x + y == 3, x)",
            "solve(x + y == 3)",
            "solve(x^2 == 4, x)",
            "(solve(x + y == 3))",
            "((solve(x + y == 3)))",
            "(x + y == 3)",
            "((x + y == 3))",
            "x = 4",
            "phi = const",
        ] {
            assert!(
                quick_fixes_for_error(untouched, &catalog, &[]).is_empty(),
                "must stay untouched: {untouched}"
            );
        }
    }

    #[test]
    fn conversions_are_found_inside_calculus_and_plot_constructs() {
        let Calculation::Expression(conversion) =
            parse("5 m to s").expect("conversion fixture parses")
        else {
            panic!("expected conversion expression");
        };
        let number = || {
            Box::new(Expr::Number {
                value: "1".to_string(),
                span: Span::new(0, 1),
            })
        };

        let wrappers: Vec<Expr> = vec![
            Expr::Integral {
                integrand: Box::new(conversion.clone()),
                var: "x".to_string(),
                lower: Some(number()),
                upper: Some(number()),
                span: Span::new(0, 1),
            },
            Expr::Derivative {
                var: "x".to_string(),
                expr: Box::new(conversion.clone()),
                span: Span::new(0, 1),
            },
            Expr::Limit {
                var: "x".to_string(),
                target: number(),
                expr: Box::new(conversion.clone()),
                span: Span::new(0, 1),
            },
            Expr::SumProduct {
                kind: crate::mathlang::ast::SumKind::Sum,
                expr: Box::new(conversion.clone()),
                var: "n".to_string(),
                lower: number(),
                upper: number(),
                span: Span::new(0, 1),
            },
            Expr::Plot {
                expr: Box::new(conversion.clone()),
                var: "x".to_string(),
                lower: Some(number()),
                upper: Some(number()),
                span: Span::new(0, 1),
            },
            Expr::Taylor {
                expr: Box::new(conversion.clone()),
                var: Some("x".to_string()),
                point: Some(number()),
                order: Some(3),
                span: Span::new(0, 1),
            },
            Expr::NInt {
                expr: Box::new(conversion.clone()),
                var: "x".to_string(),
                lower: number(),
                upper: number(),
                span: Span::new(0, 1),
            },
            Expr::FindRoot {
                expr: Box::new(conversion.clone()),
                var: "x".to_string(),
                lower: number(),
                upper: number(),
                span: Span::new(0, 1),
            },
            Expr::NSolve {
                equation: Box::new(conversion.clone()),
                var: "x".to_string(),
                guess: number(),
                span: Span::new(0, 1),
            },
            Expr::Prime {
                name: "y".to_string(),
                order: 1,
                arg: Some(Box::new(conversion.clone())),
                span: Span::new(0, 1),
            },
            Expr::Ode {
                equation: Box::new(conversion.clone()),
                dependent: "y".to_string(),
                independent: "x".to_string(),
                initial_conditions: vec![crate::mathlang::ast::OdeInitialCondition {
                    derivative_order: 1,
                    point: (*number()).clone(),
                    value: (*number()).clone(),
                    span: Span::new(0, 1),
                }],
                order: 1,
                span: Span::new(0, 1),
            },
            Expr::Pde {
                equation: Box::new(conversion.clone()),
                dependent: "u".to_string(),
                independent: vec!["x".to_string()],
                order: 1,
                span: Span::new(0, 1),
            },
            Expr::Transform {
                kind: crate::mathlang::ast::TransformKind::Laplace,
                expr: Box::new(conversion.clone()),
                source: "t".to_string(),
                target: "s".to_string(),
                span: Span::new(0, 1),
            },
        ];

        for wrapper in &wrappers {
            let mut found = Vec::new();
            collect_conversions(wrapper, &mut found);
            assert_eq!(found.len(), 1, "{wrapper:?}");
            assert!(matches!(found[0], Expr::Conversion { .. }), "{wrapper:?}");
            assert_eq!(found[0], &conversion, "{wrapper:?}");
        }
    }

    #[test]
    fn typos_are_found_inside_calculus_and_plot_constructs() {
        let catalog = available_catalog();

        for (input, expected_new) in [
            ("d/dx (simplfy(x))", "d/dx (simplify(x))"),
            ("int simplfy(x) dx", "int simplify(x) dx"),
            ("lim x->0 simplfy(x)", "lim x->0 simplify(x)"),
            ("sum simplfy(x), n=1..2", "sum simplify(x), n=1..2"),
            ("plot(simplfy(x))", "plot(simplify(x))"),
            ("taylor(simplfy(x))", "taylor(simplify(x))"),
            ("nint(simplfy(x), x=0..1)", "nint(simplify(x), x=0..1)"),
            (
                "find_root(simplfy(x), x=0..1)",
                "find_root(simplify(x), x=0..1)",
            ),
            (
                "nsolve(simplfy(x) == 0, x=0.7)",
                "nsolve(simplify(x) == 0, x=0.7)",
            ),
        ] {
            let fixes = quick_fixes_for_error(input, &catalog, &[]);
            assert_eq!(fixes.len(), 1, "{input}: {fixes:?}");
            assert_eq!(fixes[0].new_input, expected_new, "{input}");
            assert_eq!(fixes[0].kind, QuickFixKind::NameTypo, "{input}");
            assert_eq!(fixes[0].replacement, "simplify", "{input}");
            assert_fix_compiles_and_rewrites(input, &fixes[0]);
        }
    }

    #[test]
    fn runtime_unknown_physical_constant_rewrites_exact_token_with_loaded_catalog() {
        let catalog = available_catalog();
        let input = "#sped_of_light";
        let fixes = quick_fixes_for_error(input, &catalog, &[]);
        assert_eq!(fixes.len(), 1, "{fixes:?}");
        let fix = &fixes[0];
        assert_eq!(fix.kind, QuickFixKind::UnknownConstant);
        assert_eq!(fix.label, "Replace with #c");
        assert_eq!(fix.replacement, "#c");
        assert_eq!(fix.span, Span::new(0, input.len()));
        assert_eq!(fix.new_input, "#c");
        assert_eq!(fix.cursor, 2);
        assert_fix_compiles_and_rewrites(input, fix);

        let fixes = quick_fixes_for_error("1 + #sped_of_light", &catalog, &[]);
        assert_eq!(fixes.len(), 1, "{fixes:?}");
        assert_eq!(fixes[0].span, Span::new(4, 4 + input.len()));
        assert_eq!(fixes[0].new_input, "1 + #c");
        assert_eq!(fixes[0].cursor, 6);
        assert_fix_compiles_and_rewrites("1 + #sped_of_light", &fixes[0]);

        assert!(quick_fixes_for_error("#c", &catalog, &[]).is_empty());
        assert!(quick_fixes_for_error("#foo_bar", &catalog, &[]).is_empty());
        assert!(quick_fixes_for_error("#zzzzzzzz", &catalog, &[]).is_empty());
        assert!(quick_fixes_for_error("#sped_of_light", &unavailable_catalog(), &[]).is_empty());
    }

    #[test]
    fn runtime_unknown_physical_constant_suggests_qalculate_aliases_when_loaded() {
        let catalog = crate::constants::ConstantsCatalog::static_qalculate_catalog();
        let input = "#sped_of_light";
        let fixes = quick_fixes_for_error(input, &catalog, &[]);
        assert_eq!(fixes.len(), 1, "{fixes:?}");
        let fix = &fixes[0];
        assert_eq!(fix.kind, QuickFixKind::UnknownConstant);
        assert_eq!(fix.label, "Replace with #c");
        assert_eq!(fix.replacement, "#c");
        assert_eq!(fix.new_input, "#c");
        assert_fix_compiles_and_rewrites(input, fix);

        assert!(quick_fixes_for_error("#c", &catalog, &[]).is_empty());
        assert!(quick_fixes_for_error("#speed_of_light_in_vacuum", &catalog, &[]).is_empty());

        let mut unavailable = catalog;
        unavailable.available = false;
        assert!(quick_fixes_for_error("#sped_of_light", &unavailable, &[]).is_empty());
    }

    #[test]
    fn unknown_function_typos_use_help_registry_only_and_stay_conservative() {
        let catalog = available_catalog();
        let input = "simplfy(x)";
        let fixes = quick_fixes_for_error(input, &catalog, &[]);
        assert_eq!(fixes.len(), 1, "{fixes:?}");
        let fix = &fixes[0];
        assert_eq!(fix.kind, QuickFixKind::NameTypo);
        assert_eq!(fix.label, "Replace simplfy with simplify");
        assert_eq!(fix.replacement, "simplify");
        assert_eq!(fix.span, Span::new(0, 7));
        assert_eq!(fix.new_input, "simplify(x)");
        assert_eq!(fix.cursor, 8);
        assert_fix_compiles_and_rewrites(input, fix);

        let fixes = quick_fixes_for_error("simplfy(x) + 1", &catalog, &[]);
        assert_eq!(fixes.len(), 1, "{fixes:?}");
        assert_eq!(fixes[0].new_input, "simplify(x) + 1");
        assert_eq!(fixes[0].cursor, 8);
        assert_fix_compiles_and_rewrites("simplfy(x) + 1", &fixes[0]);

        let fixes = quick_fixes_for_error("factr(x)", &catalog, &[]);
        assert_eq!(labels(&fixes), vec!["Replace factr with factor"]);
        assert_eq!(fixes[0].new_input, "factor(x)");

        let fixes = quick_fixes_for_error("Sin(x)", &catalog, &[]);
        assert_eq!(
            labels(&fixes).first().copied(),
            Some("Replace Sin with sin")
        );
        assert!(fixes.len() <= 3, "{fixes:?}");
        assert_eq!(fixes[0].new_input, "sin(x)");
        assert!(fixes.iter().all(|fix| compile(&fix.new_input).is_ok()));

        let foo = quick_fixes_for_error("foo(x)", &catalog, &[]);
        assert!(foo.is_empty(), "{foo:?}");
        assert!(quick_fixes_for_error("simplify(x)", &catalog, &[]).is_empty());
        assert!(quick_fixes_for_error("simplfy(x)", &catalog, &["simplfy".to_string()]).is_empty());
        assert!(quick_fixes_for_error("f(x)", &catalog, &[]).is_empty());
        assert!(quick_fixes_for_error("x + 1", &catalog, &[]).is_empty());
    }

    #[test]
    fn fixes_are_deterministic_and_compile_checked() {
        let catalog = available_catalog();
        for (input, diagnostics) in [
            ("unit(fot)", compile("unit(fot)").unwrap_err()),
            ("(2 + 3", compile("(2 + 3").unwrap_err()),
            ("x^2 = 4", compile("x^2 = 4").unwrap_err()),
        ] {
            let first = quick_fixes_for_diagnostics(input, &diagnostics, &catalog);
            let second = quick_fixes_for_diagnostics(input, &diagnostics, &catalog);
            assert_eq!(first, second, "deterministic diagnostics for {input}");
            for fix in &first {
                assert_fix_compiles_and_rewrites(input, fix);
            }
        }
        for input in ["5 m to s", "x + y == 3", "#sped_of_light", "simplfy(x)"] {
            let first = quick_fixes_for_error(input, &catalog, &[]);
            let second = quick_fixes_for_error(input, &catalog, &[]);
            assert_eq!(first, second, "deterministic error fixes for {input}");
            assert!(!first.is_empty(), "{input}");
            assert!(first.len() <= 3, "{input}: {first:?}");
            for fix in &first {
                assert_fix_compiles_and_rewrites(input, fix);
            }
        }
    }
}

#[cfg(test)]
mod pari_gp_tests {
    use super::*;
    use crate::constants::ConstantsCatalog;

    fn pari_gp_unavailable_catalog() -> ConstantsCatalog {
        ConstantsCatalog {
            available: false,
            codata: None,
            entries: Vec::new(),
            error: Some(crate::cas::pari_gp::constants_unavailable_message().to_string()),
        }
    }

    #[test]
    fn pari_gp_unavailable_catalog_suggests_no_constant_quick_fixes() {
        let catalog = pari_gp_unavailable_catalog();
        assert!(quick_fixes_for_error("#sped_of_light", &catalog, &[]).is_empty());
        assert!(quick_fixes_for_error("#c", &catalog, &[]).is_empty());
    }
}

#[cfg(test)]
mod manifest_quick_fix_tests {
    use super::*;
    use crate::cas::load_manifest;

    fn manifest_catalog() -> ConstantsCatalog {
        let manifest = load_manifest(
            r##"schema_version = 2

[backend]
id = "toy_quick"
display_name = "Toy Quick"
code_label = "Toy"
error_label = "Toy error"
raw_code_label = "raw toy"
thread_prefix = "toy"
override_key = "toy_path"
override_env = ""

[discovery]
mode = "direct"

[worker]
protocol = "json_lines"
startup_timeout_secs = 5
command = ["/bin/true"]
args = []

[capabilities]
cancellation_strategy = "none"
symbolic_evaluation = true
numeric_evaluation = false
exact_rationals = true
calculus = false
matrices = false
solve = false
odes = false
pdes = false
vectors = false
complex = false
combinatorics = false
distributions = false
statistics = false
transforms = false
units_conversions = false
physical_constants = true
plots = false
raw_code = false
session_assignments = true
replay = false
advanced_helpers = false

[catalog]
kind = "inline"

[[catalog.constants]]
slug = "c"
token = "c"
title = "Toy speed of light"
description = "Toy physical constant."
value = "299792458"
units = "m s^-1"
physical = true
aliases = ["speed_of_light"]
provenance = "Toy manifest constants"

[syntax]
raw_prefix = "toy:"
assignment_template = "{name} := {value}"
constant_template = "const('{name}')"
call_template = "{name}({args})"
equation_operator = "=="
add_operator = "+"
subtract_operator = "-"
multiply_operator = "*"
divide_operator = "/"
power_operator = "^"
cross_template = "cross({lhs}, {rhs})"
factorial_template = "fact({expr})"
physical_constant_template = "const('{name}')"

[syntax.constants]

[syntax.functions]
"##,
        )
        .expect("manifest");
        ConstantsCatalog::manifest_catalog(&manifest)
    }

    #[test]
    fn manifest_constants_feed_runtime_quick_fixes_and_raw_prefix_is_respected() {
        let catalog = manifest_catalog();
        let fixes = quick_fixes_for_error_with_prefix("#sped_of_light", &catalog, &[], "toy:");
        let fix = fixes
            .iter()
            .find(|fix| fix.kind == QuickFixKind::UnknownConstant)
            .expect("manifest constant typo fix");
        assert_eq!(fix.label, "Replace with #c");
        assert_eq!(fix.new_input, "#c");
        assert!(compile(&fix.new_input).is_ok());

        assert!(
            quick_fixes_for_error_with_prefix("toy: #sped_of_light", &catalog, &[], "toy:")
                .is_empty()
        );
    }
    #[test]
    fn external_manifest_constants_feed_quick_fixes() {
        let unique = format!(
            "localcas-quickfix-external-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        );
        let dir = std::env::temp_dir().join(unique);
        std::fs::create_dir_all(&dir).expect("create dir");
        std::fs::write(
            dir.join("constants.toml"),
            r#"[[constants]]
slug = "c"
token = "c"
title = "Toy speed of light"
description = "Toy physical constant."
value = "299792458"
units = "m s^-1"
physical = true
category = "physical"
aliases = ["speed_of_light"]
provenance = "Toy external constants"
"#,
        )
        .expect("write external toml catalog");
        let source = r##"schema_version = 2

[backend]
id = "toy_quick_external"
display_name = "Toy Quick External"
code_label = "Toy"
error_label = "Toy error"
raw_code_label = "raw toy"
thread_prefix = "toy"
override_key = "toy_external_quick_path"
override_env = ""

[discovery]
mode = "direct"

[worker]
protocol = "json_lines"
startup_timeout_secs = 5
command = ["/bin/true"]
args = []

[capabilities]
cancellation_strategy = "none"
symbolic_evaluation = true
numeric_evaluation = false
exact_rationals = true
calculus = false
matrices = false
solve = false
odes = false
pdes = false
vectors = false
complex = false
combinatorics = false
distributions = false
statistics = false
transforms = false
units_conversions = false
physical_constants = true
plots = false
raw_code = false
session_assignments = true
replay = false
advanced_helpers = false

[catalog]
kind = "external"
path = "constants.toml"

[syntax]
raw_prefix = "toy:"
assignment_template = "{name} := {value}"
constant_template = "const('{name}')"
call_template = "{name}({args})"
equation_operator = "=="
add_operator = "+"
subtract_operator = "-"
multiply_operator = "*"
divide_operator = "/"
power_operator = "^"
cross_template = "cross({lhs}, {rhs})"
factorial_template = "fact({expr})"
physical_constant_template = "const('{name}')"

[syntax.constants]

[syntax.functions]
"##;
        let manifest_path = dir.join("toy_quick_external.toml");
        std::fs::write(&manifest_path, source).expect("write manifest");
        let manifest = crate::cas::load_manifest_file(&manifest_path).expect("external manifest");
        let catalog = ConstantsCatalog::manifest_catalog(&manifest);
        let fixes = quick_fixes_for_error_with_prefix("#sped_of_light", &catalog, &[], "toy:");
        let fix = fixes
            .iter()
            .find(|fix| fix.kind == QuickFixKind::UnknownConstant)
            .expect("external manifest constant typo fix");
        assert_eq!(fix.label, "Replace with #c");
        assert_eq!(fix.new_input, "#c");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
