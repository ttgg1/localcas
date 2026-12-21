use super::helpers::*;
use super::*;
use crate::mathlang::ast::{BinaryOp, Calculation, Expr, SumKind, TransformKind, UnaryOp};
use crate::mathlang::diagnostics::Span;

mod calculus;
mod combinatorics;
mod complex;
mod constants;
mod core;
mod distributions;
mod equations;
mod integration_steps;
mod matrix_semicolon;
mod numerics;
mod ode;
mod pde;
mod plot_prefix;
mod statmech;
mod transforms;
mod units;
mod vectors_matrices;

fn expr(s: &str) -> Expr {
    match parse(s).unwrap() {
        Calculation::Expression(e) => e,
        other => panic!("{other:?}"),
    }
}

fn parse_error(input: &str) -> (Span, String, Option<String>) {
    let errs = parse(input).unwrap_err();
    assert_eq!(errs.len(), 1, "{input}: {errs:?}");
    (errs[0].span, errs[0].message.clone(), errs[0].hint.clone())
}

fn assert_error(input: &str, span: Span, message: &str, hint_contains: Option<&str>) {
    let (actual_span, actual_message, hint) = parse_error(input);
    assert_eq!(actual_span, span, "{input}");
    assert_eq!(actual_message, message, "{input}");
    if let Some(needle) = hint_contains {
        let hint = hint.unwrap_or_else(|| panic!("{input}: expected a hint"));
        assert!(hint.contains(needle), "{input}: hint {hint:?}");
    }
}
