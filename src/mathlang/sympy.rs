//! Friendly AST lowering to explicit SymPy Python call expressions.
//!
//! The generated code contains only explicit constructors/functions from the
//! SymPy worker's allow-listed helper namespace and free variable names. It
//! never interpolates raw user text into executable Python, and unsupported
//! friendly constructs are rejected with backend capability diagnostics.

use crate::cas::{BackendCapabilities, BackendFeature};
use crate::mathlang::ast::{BinaryOp, Calculation, Expr, SumKind, UnaryOp};
use crate::mathlang::diagnostics::{Diagnostic, Span};

const PREC_ADD: u8 = 1;
const PREC_MUL: u8 = 2;
const PREC_UNARY: u8 = 3;
const PREC_POW: u8 = 4;
const PREC_ATOM: u8 = 5;

const PYTHON_KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield",
];

/// Build the explicit sympy diagnostic for a disabled backend capability.
pub fn unsupported_diagnostic(feature: BackendFeature, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: BackendCapabilities::sympy().unsupported_message(feature),
        hint: Some(format!(
            "select SageMath in Settings for {}",
            feature.label()
        )),
    }
}

fn unsupported_unknown_call(name: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by SymPy backend: unknown function `{name}`; select SageMath in Settings for advanced Sage-only helpers."
        ),
        hint: Some("use a supported SymPy function or select SageMath in Settings".to_string()),
    }
}

fn unsupported_solve_form(span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: "unsupported by SymPy backend: this solve(...) argument form; select SageMath in Settings for solving equations.".to_string(),
        hint: Some("write solve(equation) or solve(equation, x) or solve([equations], [x, y])".to_string()),
    }
}

/// Lower an Inspect target expression into the SymPy worker's structured
/// inspect helper call.
pub fn inspect_to_sympy(
    expr_source: &str,
    var: &str,
    point_source: &str,
    order: u32,
    range: [f64; 2],
) -> Result<String, Vec<crate::mathlang::diagnostics::Diagnostic>> {
    let expr = crate::mathlang::parse_expression(expr_source)?;
    let point = crate::mathlang::parse_expression(point_source)?;
    let expr_code = expr_to_sympy(&expr).map_err(|diagnostic| vec![diagnostic])?;
    let point_code = expr_to_sympy(&point).map_err(|diagnostic| vec![diagnostic])?;
    Ok(format!(
        "__localcas_inspect__(({}), {}, ({}), {}, {}, {})",
        expr_code,
        quoted(var),
        point_code,
        order,
        format_inspect_number(range[0]),
        format_inspect_number(range[1])
    ))
}

fn format_inspect_number(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{value:.1}")
    } else {
        format!("{value}")
    }
}

/// Lower a friendly expression to explicit SymPy Python expression code.
pub fn expr_to_sympy(expr: &Expr) -> Result<String, Diagnostic> {
    lower(expr)
}

/// Lower a friendly constant declaration (`name = const`) assignment RHS.
pub fn constant_declaration_code(name: &str) -> String {
    format!("var({})", quoted(name))
}

/// Lower a complete friendly calculation for the SymPy backend.
pub fn calculation_to_sympy(
    calculation: &Calculation,
) -> Result<(String, String, crate::mathlang::CalculationKind), Diagnostic> {
    match calculation {
        Calculation::Expression(expr) => {
            let code = lower(expr)?;
            Ok((
                code.clone(),
                code,
                crate::mathlang::CalculationKind::Expression,
            ))
        }
        Calculation::Assignment { name, value, .. } => {
            let code = lower(value)?;
            Ok((
                format!("{name} = {code}"),
                code,
                crate::mathlang::CalculationKind::Assignment { name: name.clone() },
            ))
        }
        Calculation::ConstantDeclaration { name, .. } => {
            let code = constant_declaration_code(name);
            Ok((
                format!("{name} = {code}"),
                code,
                crate::mathlang::CalculationKind::Constant { name: name.clone() },
            ))
        }
        Calculation::RawSage { span, .. } => {
            Err(unsupported_diagnostic(BackendFeature::RawCode, *span))
        }
    }
}

fn lower(expr: &Expr) -> Result<String, Diagnostic> {
    match expr {
        Expr::Number { value, .. } => Ok(normalize_number_literal(value)),
        Expr::Ident { name, .. } => Ok(ident_to_sympy(name)),
        Expr::PhysicalConstant { name, .. } => {
            Ok(format!("__localcas_physical_constant__({})", quoted(name)))
        }
        Expr::Unary { op, expr, .. } => {
            let inner = maybe_paren(expr, PREC_UNARY)?;
            match op {
                UnaryOp::Neg => Ok(format!("-{inner}")),
                UnaryOp::Pos => Ok(format!("+{inner}")),
            }
        }
        Expr::Binary { op, lhs, rhs, .. } => binary_to_sympy(*op, lhs, rhs),
        Expr::Call { name, args, span } => call_to_sympy(name, args, *span),
        Expr::Factorial { expr, .. } => Ok(format!("factorial({})", lower(expr)?)),
        Expr::Equation { lhs, rhs, .. } => {
            Ok(format!("__localcas_eq__({}, {})", lower(lhs)?, lower(rhs)?))
        }
        Expr::Integral {
            integrand,
            var,
            lower: bound_lower,
            upper: bound_upper,
            ..
        } => match (bound_lower, bound_upper) {
            (Some(lower_bound), Some(upper_bound)) => Ok(format!(
                "integrate({}, var({}), {}, {})",
                lower(integrand)?,
                quoted(var),
                lower(lower_bound)?,
                lower(upper_bound)?
            )),
            _ => Ok(format!(
                "integrate({}, var({}))",
                lower(integrand)?,
                quoted(var)
            )),
        },
        Expr::Derivative { var, expr, .. } => {
            Ok(format!("diff({}, var({}))", lower(expr)?, quoted(var)))
        }
        Expr::Limit {
            var, target, expr, ..
        } => Ok(format!(
            "limit({}, var({}), {})",
            lower(expr)?,
            quoted(var),
            lower(target)?
        )),
        Expr::SumProduct {
            kind,
            expr,
            var,
            lower: bound_lower,
            upper: bound_upper,
            ..
        } => {
            let name = match kind {
                SumKind::Sum => "sum",
                SumKind::Product => "product",
            };
            Ok(format!(
                "{}({}, var({}), {}, {})",
                name,
                lower(expr)?,
                quoted(var),
                lower(bound_lower)?,
                lower(bound_upper)?
            ))
        }
        Expr::Plot { span, .. } => Err(unsupported_diagnostic(BackendFeature::Plots, *span)),
        Expr::Taylor {
            expr,
            var,
            point,
            order,
            ..
        } => match var {
            None => Ok(format!("__localcas_taylor_auto__({})", lower(expr)?)),
            Some(var) => {
                let point = match point {
                    Some(point) => lower(point)?,
                    None => "0".to_string(),
                };
                Ok(format!(
                    "__localcas_taylor__({}, var({}), {}, {})",
                    lower(expr)?,
                    quoted(var),
                    point,
                    order.unwrap_or(3)
                ))
            }
        },
        Expr::NInt {
            expr,
            var,
            lower: bound_lower,
            upper: bound_upper,
            ..
        } => Ok(format!(
            "__localcas_nint__({}, var({}), {}, {})",
            lower(expr)?,
            quoted(var),
            lower(bound_lower)?,
            lower(bound_upper)?
        )),
        Expr::FindRoot {
            expr,
            var,
            lower: bound_lower,
            upper: bound_upper,
            ..
        } => Ok(format!(
            "__localcas_find_root__({}, var({}), {}, {})",
            lower(expr)?,
            quoted(var),
            lower(bound_lower)?,
            lower(bound_upper)?
        )),
        Expr::NSolve {
            equation,
            var,
            guess,
            ..
        } => Ok(format!(
            "__localcas_nsolve__({}, var({}), {})",
            lower(equation)?,
            quoted(var),
            lower(guess)?
        )),
        Expr::Vector { items, .. } => Ok(format!("vector([{}])", join_args(items)?)),
        Expr::Matrix { rows, .. } => {
            let mut rendered_rows = Vec::with_capacity(rows.len());
            for row in rows {
                rendered_rows.push(format!("[{}]", join_args(row)?));
            }
            Ok(format!("matrix([{}])", rendered_rows.join(", ")))
        }
        Expr::EquationList { equations, .. } => Ok(format!("[{}]", join_args(equations)?)),
        Expr::Prime { span, .. } => Err(unsupported_diagnostic(BackendFeature::Odes, *span)),
        Expr::Ode { span, .. } => Err(unsupported_diagnostic(BackendFeature::Odes, *span)),
        Expr::Pde { span, .. } => Err(unsupported_diagnostic(BackendFeature::Pdes, *span)),
        Expr::Transform { span, .. } => {
            Err(unsupported_diagnostic(BackendFeature::Transforms, *span))
        }
        Expr::Quantity { span, .. } => Err(unsupported_diagnostic(
            BackendFeature::UnitsConversions,
            *span,
        )),
        Expr::UnitQuantity { span, .. } => Err(unsupported_diagnostic(
            BackendFeature::UnitsConversions,
            *span,
        )),
        Expr::Conversion { span, .. } => Err(unsupported_diagnostic(
            BackendFeature::UnitsConversions,
            *span,
        )),
    }
}

fn binary_to_sympy(op: BinaryOp, lhs: &Expr, rhs: &Expr) -> Result<String, Diagnostic> {
    match op {
        BinaryOp::Add => Ok(format!(
            "{}+{}",
            maybe_paren(lhs, PREC_ADD)?,
            maybe_paren(rhs, PREC_ADD)?
        )),
        BinaryOp::Sub => {
            let rhs_rendered = if precedence(rhs) <= PREC_ADD {
                format!("({})", lower(rhs)?)
            } else {
                lower(rhs)?
            };
            Ok(format!("{}-{}", maybe_paren(lhs, PREC_ADD)?, rhs_rendered))
        }
        BinaryOp::Mul | BinaryOp::ImplicitMul => Ok(format!(
            "{}*{}",
            maybe_paren(lhs, PREC_MUL)?,
            maybe_paren(rhs, PREC_MUL)?
        )),
        BinaryOp::Cross => Ok(format!("cross({}, {})", lower(lhs)?, lower(rhs)?)),
        BinaryOp::Div => {
            let rhs_rendered = if precedence(rhs) <= PREC_MUL {
                format!("({})", lower(rhs)?)
            } else {
                lower(rhs)?
            };
            Ok(format!("{}/{}", maybe_paren(lhs, PREC_MUL)?, rhs_rendered))
        }
        BinaryOp::Pow => {
            let base = if precedence(lhs) < PREC_ATOM {
                format!("({})", lower(lhs)?)
            } else {
                lower(lhs)?
            };
            let exponent = if precedence(rhs) < PREC_UNARY {
                format!("({})", lower(rhs)?)
            } else {
                lower(rhs)?
            };
            Ok(format!("{base}**{exponent}"))
        }
    }
}

fn maybe_paren(expr: &Expr, parent_prec: u8) -> Result<String, Diagnostic> {
    let rendered = lower(expr)?;
    if precedence(expr) < parent_prec {
        Ok(format!("({rendered})"))
    } else {
        Ok(rendered)
    }
}

fn precedence(expr: &Expr) -> u8 {
    match expr {
        Expr::Binary { op, .. } => match op {
            BinaryOp::Add | BinaryOp::Sub => PREC_ADD,
            BinaryOp::Mul | BinaryOp::ImplicitMul | BinaryOp::Div | BinaryOp::Cross => PREC_MUL,
            BinaryOp::Pow => PREC_POW,
        },
        Expr::Unary { .. } => PREC_UNARY,
        Expr::Equation { .. } | Expr::Conversion { .. } => 0,
        Expr::Number { .. }
        | Expr::Ident { .. }
        | Expr::PhysicalConstant { .. }
        | Expr::Call { .. }
        | Expr::Factorial { .. }
        | Expr::Integral { .. }
        | Expr::Derivative { .. }
        | Expr::Limit { .. }
        | Expr::SumProduct { .. }
        | Expr::Plot { .. }
        | Expr::Taylor { .. }
        | Expr::NInt { .. }
        | Expr::FindRoot { .. }
        | Expr::NSolve { .. }
        | Expr::Vector { .. }
        | Expr::Matrix { .. }
        | Expr::EquationList { .. }
        | Expr::Prime { .. }
        | Expr::Ode { .. }
        | Expr::Pde { .. }
        | Expr::Transform { .. }
        | Expr::Quantity { .. }
        | Expr::UnitQuantity { .. } => PREC_ATOM,
    }
}

fn call_to_sympy(name: &str, args: &[Expr], span: Span) -> Result<String, Diagnostic> {
    match name {
        "approx" => match args {
            [expr] => Ok(format!("N({})", lower(expr)?)),
            [expr, digits] => Ok(format!("N({}, {})", lower(expr)?, lower(digits)?)),
            _ => Ok(format!("N({})", join_args(args)?)),
        },
        "solve" => solve_to_sympy(args, span),
        "integrate" => {
            if args.len() >= 2 {
                let mut rendered = vec![lower(&args[0])?];
                rendered.push(symbol_argument(&args[1])?);
                for arg in &args[2..] {
                    rendered.push(lower(arg)?);
                }
                Ok(format!("integrate({})", rendered.join(", ")))
            } else {
                Ok(format!("integrate({})", join_args(args)?))
            }
        }
        "diff" => {
            if args.len() >= 2 {
                let mut rendered = vec![lower(&args[0])?];
                rendered.push(symbol_argument(&args[1])?);
                for arg in &args[2..] {
                    rendered.push(lower(arg)?);
                }
                Ok(format!("diff({})", rendered.join(", ")))
            } else {
                Ok(format!("diff({})", join_args(args)?))
            }
        }
        "limit" => {
            if args.len() == 3 {
                Ok(format!(
                    "limit({}, {}, {})",
                    lower(&args[0])?,
                    symbol_argument(&args[1])?,
                    lower(&args[2])?
                ))
            } else {
                Ok(format!("limit({})", join_args(args)?))
            }
        }
        "sum" | "product" => {
            if args.len() == 4 {
                Ok(format!(
                    "{}({}, {}, {}, {})",
                    name,
                    lower(&args[0])?,
                    symbol_argument(&args[1])?,
                    lower(&args[2])?,
                    lower(&args[3])?
                ))
            } else {
                Ok(format!("{name}({})", join_args(args)?))
            }
        }
        "inspect" if args.len() == 1 => Ok(format!("__localcas_inspect__({})", lower(&args[0])?)),
        "steps" => Err(unsupported_diagnostic(
            BackendFeature::AdvancedHelpers,
            span,
        )),
        "unit" => Err(unsupported_diagnostic(
            BackendFeature::UnitsConversions,
            span,
        )),
        "normal"
        | "gaussian"
        | "normal_cdf"
        | "normal_mean"
        | "normal_variance"
        | "normal_stddev"
        | "binomial"
        | "binomial_cdf"
        | "binomial_mean"
        | "binomial_variance"
        | "binomial_stddev"
        | "poisson"
        | "poisson_cdf"
        | "poisson_mean"
        | "poisson_variance"
        | "poisson_stddev"
        | "exponential"
        | "exponential_cdf"
        | "exponential_mean"
        | "exponential_variance"
        | "exponential_stddev"
        | "uniform"
        | "uniform_cdf"
        | "uniform_mean"
        | "uniform_variance"
        | "uniform_stddev"
        | "geometric"
        | "geometric_cdf"
        | "geometric_mean"
        | "geometric_variance"
        | "geometric_stddev" => Err(unsupported_diagnostic(BackendFeature::Distributions, span)),
        "mean" | "variance" | "stddev" => {
            Err(unsupported_diagnostic(BackendFeature::Statistics, span))
        }
        "boltzmann" | "fermi_dirac" | "bose_einstein" | "maxwell_boltzmann" | "partition" => Err(
            unsupported_diagnostic(BackendFeature::AdvancedHelpers, span),
        ),
        "laplace" | "inverse_laplace" | "fourier" | "inverse_fourier" => {
            Err(unsupported_diagnostic(BackendFeature::Transforms, span))
        }
        "gamma" => Ok(format!("__localcas_gamma__({})", join_args(args)?)),
        "sin" | "cos" | "tan" | "cot" | "sec" | "csc" | "sinh" | "cosh" | "tanh" | "exp"
        | "sqrt" | "simplify" | "factor" | "expand" | "abs" | "conjugate" | "polar" | "rect"
        | "arg" => Ok(format!("{name}({})", join_args(args)?)),
        "ln" | "log" => Ok(format!("log({})", join_args(args)?)),
        "asin" | "arcsin" => Ok(format!("asin({})", join_args(args)?)),
        "acos" | "arccos" => Ok(format!("acos({})", join_args(args)?)),
        "atan" | "arctan" => Ok(format!("atan({})", join_args(args)?)),
        "conj" => Ok(format!("conjugate({})", join_args(args)?)),
        "real_part" | "re" => Ok(format!("re({})", join_args(args)?)),
        "imag_part" | "im" => Ok(format!("im({})", join_args(args)?)),
        "binom" | "choose" => Ok(format!("binomial({})", join_args(args)?)),
        "factorial" => Ok(format!("factorial({})", join_args(args)?)),
        "perm" | "arrangements" | "falling_factorial" => {
            Ok(format!("falling_factorial({})", join_args(args)?))
        }
        "rising_factorial" => Ok(format!("rising_factorial({})", join_args(args)?)),
        "multinomial" => Ok(format!("multinomial({})", join_args(args)?)),
        "det" | "transpose" | "inverse" | "rank" | "trace" | "rref" | "eigenvalues"
        | "eigenvectors" | "charpoly" | "dot" | "cross" | "norm" | "grad" | "div" | "curl"
        | "laplacian" => Ok(format!("{name}({})", join_args(args)?)),
        _ => Err(unsupported_unknown_call(name, span)),
    }
}

fn solve_to_sympy(args: &[Expr], span: Span) -> Result<String, Diagnostic> {
    match args {
        [equations] if matches!(equations, Expr::EquationList { .. }) => {
            Ok(format!("__localcas_solve_system__({})", lower(equations)?))
        }
        [equations, variables] if matches!(equations, Expr::EquationList { .. }) => Ok(format!(
            "__localcas_solve_system__({}, {})",
            lower(equations)?,
            symbol_list_argument(variables)?
        )),
        [equation] => Ok(format!("__localcas_solve_auto__({})", lower(equation)?)),
        [equation, variable] => Ok(format!(
            "__localcas_solve_one__({}, {})",
            lower(equation)?,
            symbol_argument(variable)?
        )),
        _ => Err(unsupported_solve_form(span)),
    }
}

fn symbol_argument(expr: &Expr) -> Result<String, Diagnostic> {
    match expr {
        Expr::Ident { name, .. } => Ok(format!("var({})", quoted(name))),
        _ => lower(expr),
    }
}

fn symbol_list_argument(expr: &Expr) -> Result<String, Diagnostic> {
    match expr {
        Expr::Vector { items, .. } => {
            let mut rendered = Vec::with_capacity(items.len());
            for item in items {
                rendered.push(symbol_argument(item)?);
            }
            Ok(format!("[{}]", rendered.join(", ")))
        }
        _ => lower(expr),
    }
}

fn join_args(args: &[Expr]) -> Result<String, Diagnostic> {
    let mut rendered = Vec::with_capacity(args.len());
    for arg in args {
        rendered.push(lower(arg)?);
    }
    Ok(rendered.join(", "))
}

fn ident_to_sympy(name: &str) -> String {
    match name {
        "inf" | "infinity" | "oo" => "oo".to_string(),
        "i" | "I" => "I".to_string(),
        "pi" | "e" | "golden_ratio" | "euler_gamma" | "catalan" | "log2" | "khinchin"
        | "glaisher" | "twinprime" | "mertens" => name.to_string(),
        _ if PYTHON_KEYWORDS.contains(&name) => format!("var({})", quoted(name)),
        _ => name.to_string(),
    }
}

fn normalize_number_literal(value: &str) -> String {
    let split = value.find(['.', 'e', 'E']).unwrap_or(value.len());
    let (integer_part, suffix) = value.split_at(split);
    if integer_part.is_empty() {
        return format!("0{value}");
    }
    if !integer_part.bytes().all(|byte| byte.is_ascii_digit()) {
        return value.to_string();
    }
    let trimmed = integer_part.trim_start_matches('0');
    let integer_part = if trimmed.is_empty() { "0" } else { trimmed };
    format!("{integer_part}{suffix}")
}

fn quoted(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('\'');
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch => out.push(ch),
        }
    }
    out.push('\'');
    out
}

#[cfg(test)]
#[path = "sympy_tests.rs"]
mod tests;
