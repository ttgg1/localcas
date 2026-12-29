use crate::mathlang::ast::{Calculation, Expr};
use crate::mathlang::diagnostics::{Diagnostic, Span};
use crate::mathlang::latex::calculation_to_latex;
pub use crate::mathlang::parser::parse;
pub use crate::mathlang::parser::parse_unit;

pub mod ast;
pub mod diagnostics;
pub mod latex;
pub mod lexer;
pub mod maxima;
pub mod names;
pub mod pari_gp;
pub mod parser;
pub mod qalculate;
pub mod sage;
pub mod sympy;
pub mod units;

pub use ast::CalculationKind;
pub use maxima::expr_to_maxima;
pub use pari_gp::{calculation_to_pari_gp, expr_to_pari_gp};
pub use qalculate::{
    calculation_to_qalculate, expr_to_qalculate, QalculateConstant, QALCULATE_CONSTANTS,
};
pub use sage::expr_to_sage;
pub use sympy::expr_to_sympy;

/// Return the free symbolic variables of an expression with their source spans.
pub fn expression_free_variables(expr: &Expr) -> Vec<(String, Span)> {
    parser::expression_free_variables(expr)
}

/// Format a finite numeric parameter compactly without a trailing `.0` for
/// whole numbers. Shared by Inspect lowering, worker-call code, and UI drafts.
pub fn format_number(value: f64) -> String {
    if value == 0.0 {
        "0".to_string()
    } else if value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{value:.0}")
    } else {
        format!("{value}")
    }
}

/// Wrap a supported top-level integral input as a `steps(...)` walkthrough.
///
/// Returns `None` for anything other than a bare integral expression or when
/// the wrapped source does not parse/compile.
pub fn integration_steps_input(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let calculation = parse(trimmed).ok()?;
    let Calculation::Expression(expr) = calculation else {
        return None;
    };
    if !matches!(expr, Expr::Integral { .. }) {
        return None;
    }
    let wrapped = format!("steps({trimmed})");
    compile(&wrapped).ok()?;
    Some(wrapped)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledCalculation {
    pub input: String,
    pub latex: Option<String>,
    pub sage_display: String,
    pub sage_code: String,
    pub kind: CalculationKind,
}

/// Parse a single friendly scalar expression (not an assignment, constant
/// declaration, raw input, or multi-statement input).
pub fn parse_expression(input: &str) -> Result<Expr, Vec<Diagnostic>> {
    match parse(input)? {
        Calculation::Expression(expr) => Ok(expr),
        Calculation::Assignment { .. }
        | Calculation::ConstantDeclaration { .. }
        | Calculation::RawSage { .. } => Err(vec![Diagnostic {
            span: Span::new(0, input.len()),
            message: "expected a single scalar expression".to_string(),
            hint: None,
        }]),
    }
}

pub fn compile(input: &str) -> Result<CompiledCalculation, Vec<Diagnostic>> {
    let calculation = parse(input)?;
    let latex = calculation_to_latex(&calculation);
    let trimmed_input = input.trim().to_string();

    match calculation {
        Calculation::Expression(expr) => {
            let sage_code = expr_to_sage(&expr);
            let kind = if matches!(expr, Expr::Plot { .. }) {
                CalculationKind::Plot
            } else {
                CalculationKind::Expression
            };
            Ok(CompiledCalculation {
                input: trimmed_input,
                latex,
                sage_display: sage_code.clone(),
                sage_code,
                kind,
            })
        }
        Calculation::Assignment { name, value, .. } => {
            let sage_code = expr_to_sage(&value);
            let sage_display = format!("{name} = {sage_code}");
            Ok(CompiledCalculation {
                input: trimmed_input,
                latex,
                sage_display,
                sage_code,
                kind: CalculationKind::Assignment { name },
            })
        }
        Calculation::ConstantDeclaration { name, .. } => {
            let sage_code = format!("var('{name}')");
            let sage_display = format!("{name} = {sage_code}");
            Ok(CompiledCalculation {
                input: trimmed_input,
                latex,
                sage_display,
                sage_code,
                kind: CalculationKind::Constant { name },
            })
        }
        Calculation::RawSage { code, .. } => Ok(CompiledCalculation {
            input: trimmed_input,
            latex: None,
            sage_display: code.clone(),
            sage_code: code,
            kind: CalculationKind::RawSage,
        }),
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
