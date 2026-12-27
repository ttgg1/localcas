//! Friendly AST lowering to explicit Maxima expressions.
//!
//! The generated code contains only explicit Maxima operators and function
//! calls plus validated symbolic names. Unsupported friendly constructs are
//! rejected with positioned backend capability diagnostics.

use crate::cas::BackendFeature;
use crate::mathlang::ast::{BinaryOp, Calculation, Expr, SumKind, UnaryOp};
use crate::mathlang::diagnostics::{Diagnostic, Span};

const PREC_ADD: u8 = 1;
const PREC_MUL: u8 = 2;
const PREC_UNARY: u8 = 3;
const PREC_POW: u8 = 4;
const PREC_ATOM: u8 = 5;

const NAMED_SAGE_CONSTANTS: &[&str] = &[
    "golden_ratio",
    "euler_gamma",
    "catalan",
    "log2",
    "khinchin",
    "glaisher",
    "twinprime",
    "mertens",
];

/// Build the explicit Maxima diagnostic for a disabled backend capability.
pub fn unsupported_diagnostic(feature: BackendFeature, span: Span) -> Diagnostic {
    unsupported_phrase(feature.label(), span)
}

fn unsupported_phrase(feature: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by Maxima backend: {feature}; select SageMath in Settings for {feature}."
        ),
        hint: Some(format!("select SageMath in Settings for {feature}")),
    }
}

fn unsupported_unknown_call(name: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by Maxima backend: unknown function `{name}`; select SageMath in Settings for advanced Sage-only helpers."
        ),
        hint: Some("use a supported Maxima function or select SageMath in Settings".to_string()),
    }
}

fn unsupported_solve_form(span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: "unsupported by Maxima backend: this solve(...) argument form; select SageMath in Settings for solving equations.".to_string(),
        hint: Some(
            "write solve(equation), solve(equation, x), or solve([equations], [x, y])".to_string(),
        ),
    }
}

fn unsupported_taylor_auto(span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: "unsupported by Maxima backend: taylor(...) without an expansion variable; select SageMath in Settings for taylor series.".to_string(),
        hint: Some(
            "write taylor(expr, x=a) with an expansion variable, or select SageMath in Settings"
                .to_string(),
        ),
    }
}

fn unsupported_approx_form(span: Span) -> Diagnostic {
    unsupported_phrase("approx(...) argument form", span)
}

fn unsupported_call_form(name: &str, span: Span) -> Diagnostic {
    unsupported_phrase(&format!("{name}(...) argument form"), span)
}

fn unsafe_identifier(name: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by Maxima backend: unsafe identifier `{name}`; select SageMath in Settings for symbolic evaluation."
        ),
        hint: Some(
            "use letters, digits, and underscores in variable names, or select SageMath in Settings"
                .to_string(),
        ),
    }
}

/// Lower a friendly expression to explicit Maxima expression code.
pub fn expr_to_maxima(expr: &Expr) -> Result<String, Diagnostic> {
    lower(expr)
}

/// Lower a friendly constant declaration (`name = const`) assignment RHS.
///
/// Maxima symbols do not need explicit `var`-style creation; quoting the symbol
/// (`phi: 'phi`) keeps the declared constant bound to its own symbolic name.
pub fn constant_declaration_code(name: &str) -> String {
    format!("'{name}")
}

/// Lower a complete friendly calculation for the Maxima backend.
pub fn calculation_to_maxima(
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
        Calculation::Assignment {
            name, value, span, ..
        } => {
            let name = validate_identifier(name, *span)?;
            let code = lower(value)?;
            Ok((
                format!("{name} = {code}"),
                code,
                crate::mathlang::CalculationKind::Assignment { name },
            ))
        }
        Calculation::ConstantDeclaration { name, span } => {
            let name = validate_identifier(name, *span)?;
            let code = constant_declaration_code(&name);
            Ok((
                format!("{name} = {code}"),
                code,
                crate::mathlang::CalculationKind::Constant { name },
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
        Expr::Ident { name, span } => ident_to_maxima(name, *span),
        Expr::PhysicalConstant { span, .. } => Err(unsupported_diagnostic(
            BackendFeature::PhysicalConstants,
            *span,
        )),
        Expr::Unary { op, expr, .. } => {
            let inner = maybe_paren(expr, PREC_UNARY)?;
            match op {
                UnaryOp::Neg => Ok(format!("-{inner}")),
                UnaryOp::Pos => Ok(format!("+{inner}")),
            }
        }
        Expr::Binary {
            op, lhs, rhs, span, ..
        } => binary_to_maxima(*op, lhs, rhs, *span),
        Expr::Call { name, args, span } => call_to_maxima(name, args, *span),
        Expr::Factorial { expr, .. } => Ok(format!("factorial({})", lower(expr)?)),
        Expr::Equation { lhs, rhs, .. } => Ok(format!("{} = {}", lower(lhs)?, lower(rhs)?)),
        Expr::Integral {
            integrand,
            var,
            lower: bound_lower,
            upper: bound_upper,
            span,
        } => {
            let var = validate_identifier(var, *span)?;
            let body = match (bound_lower, bound_upper) {
                (Some(lower_bound), Some(upper_bound)) => format!(
                    "integrate({}, {}, {}, {})",
                    lower(integrand)?,
                    var,
                    lower(lower_bound)?,
                    lower(upper_bound)?
                ),
                _ => format!("integrate({}, {})", lower(integrand)?, var),
            };
            Ok(localize_bound_variables(&[var], body))
        }
        Expr::Derivative {
            var, expr, span, ..
        } => {
            let var = validate_identifier(var, *span)?;
            Ok(localize_bound_variables(
                std::slice::from_ref(&var),
                format!("diff({}, {})", lower(expr)?, var),
            ))
        }
        Expr::Limit {
            var,
            target,
            expr,
            span,
        } => {
            let var = validate_identifier(var, *span)?;
            Ok(localize_bound_variables(
                std::slice::from_ref(&var),
                format!("limit({}, {}, {})", lower(expr)?, var, lower(target)?),
            ))
        }
        Expr::SumProduct {
            kind,
            expr,
            var,
            lower: bound_lower,
            upper: bound_upper,
            span,
        } => {
            let var = validate_identifier(var, *span)?;
            let name = match kind {
                SumKind::Sum => "sum",
                SumKind::Product => "product",
            };
            Ok(localize_bound_variables(
                std::slice::from_ref(&var),
                format!(
                    "{}({}, {}, {}, {})",
                    name,
                    lower(expr)?,
                    var,
                    lower(bound_lower)?,
                    lower(bound_upper)?
                ),
            ))
        }
        Expr::Plot { span, .. } => Err(unsupported_diagnostic(BackendFeature::Plots, *span)),
        Expr::Taylor {
            expr,
            var,
            point,
            order,
            span,
        } => match var {
            None => Err(unsupported_taylor_auto(*span)),
            Some(var) => {
                let var = validate_identifier(var, *span)?;
                let point = match point {
                    Some(point) => lower(point)?,
                    None => "0".to_string(),
                };
                Ok(localize_bound_variables(
                    std::slice::from_ref(&var),
                    format!(
                        "taylor({}, {}, {}, {})",
                        lower(expr)?,
                        var,
                        point,
                        order.unwrap_or(3)
                    ),
                ))
            }
        },
        Expr::NInt {
            expr,
            var,
            lower: bound_lower,
            upper: bound_upper,
            span,
        } => {
            let var = validate_identifier(var, *span)?;
            Ok(localize_bound_variables(
                std::slice::from_ref(&var),
                format!(
                    "lc_nint({}, {}, {}, {})",
                    lower(expr)?,
                    var,
                    lower(bound_lower)?,
                    lower(bound_upper)?
                ),
            ))
        }
        Expr::FindRoot {
            expr,
            var,
            lower: bound_lower,
            upper: bound_upper,
            span,
        } => {
            let var = validate_identifier(var, *span)?;
            Ok(localize_bound_variables(
                std::slice::from_ref(&var),
                format!(
                    "find_root({}, {}, {}, {})",
                    lower(expr)?,
                    var,
                    lower(bound_lower)?,
                    lower(bound_upper)?
                ),
            ))
        }
        Expr::NSolve { span, .. } => Err(unsupported_diagnostic(
            BackendFeature::AdvancedHelpers,
            *span,
        )),
        Expr::Vector { span, .. } => Err(unsupported_diagnostic(BackendFeature::Vectors, *span)),
        Expr::Matrix { rows, .. } => {
            let mut rendered_rows = Vec::with_capacity(rows.len());
            for row in rows {
                rendered_rows.push(format!("[{}]", join_args(row)?));
            }
            Ok(format!("matrix({})", rendered_rows.join(", ")))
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

fn binary_to_maxima(
    op: BinaryOp,
    lhs: &Expr,
    rhs: &Expr,
    span: Span,
) -> Result<String, Diagnostic> {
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
        BinaryOp::Cross => Err(unsupported_diagnostic(BackendFeature::Vectors, span)),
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
            Ok(format!("{base}^{exponent}"))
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

fn call_to_maxima(name: &str, args: &[Expr], span: Span) -> Result<String, Diagnostic> {
    match name {
        "approx" => match args {
            [expr] => Ok(format!("float({})", lower(expr)?)),
            [expr, digits] => Ok(format!(
                "block([fpprec: {}], bfloat({}))",
                lower(digits)?,
                lower(expr)?
            )),
            _ => Err(unsupported_approx_form(span)),
        },
        "solve" => solve_to_maxima(args, span),
        "integrate" => match args {
            [integrand, var] => {
                let integrand = lower(integrand)?;
                let var = symbol_argument(name, var)?;
                Ok(localize_bound_variables(
                    std::slice::from_ref(&var),
                    format!("integrate({integrand}, {var})"),
                ))
            }
            [integrand, var, lower_bound, upper_bound] => {
                let integrand = lower(integrand)?;
                let var = symbol_argument(name, var)?;
                let lower_bound = lower(lower_bound)?;
                let upper_bound = lower(upper_bound)?;
                Ok(localize_bound_variables(
                    std::slice::from_ref(&var),
                    format!("integrate({integrand}, {var}, {lower_bound}, {upper_bound})"),
                ))
            }
            _ => Err(unsupported_call_form(name, span)),
        },
        "diff" => match args {
            [expr, var] => {
                let expr = lower(expr)?;
                let var = symbol_argument(name, var)?;
                Ok(localize_bound_variables(
                    std::slice::from_ref(&var),
                    format!("diff({expr}, {var})"),
                ))
            }
            [expr, var, order] => {
                let expr = lower(expr)?;
                let var = symbol_argument(name, var)?;
                let order = lower(order)?;
                Ok(localize_bound_variables(
                    std::slice::from_ref(&var),
                    format!("diff({expr}, {var}, {order})"),
                ))
            }
            _ => Err(unsupported_call_form(name, span)),
        },
        "limit" => {
            if let [expr, var, target] = args {
                let expr = lower(expr)?;
                let var = symbol_argument(name, var)?;
                let target = lower(target)?;
                Ok(localize_bound_variables(
                    std::slice::from_ref(&var),
                    format!("limit({expr}, {var}, {target})"),
                ))
            } else {
                Err(unsupported_call_form(name, span))
            }
        }
        "sum" | "product" => {
            if let [expr, var, lower_bound, upper_bound] = args {
                let expr = lower(expr)?;
                let var = symbol_argument(name, var)?;
                let lower_bound = lower(lower_bound)?;
                let upper_bound = lower(upper_bound)?;
                Ok(localize_bound_variables(
                    std::slice::from_ref(&var),
                    format!("{name}({expr}, {var}, {lower_bound}, {upper_bound})"),
                ))
            } else {
                Err(unsupported_call_form(name, span))
            }
        }
        "taylor" => {
            if let [expr, var, point, order] = args {
                let expr = lower(expr)?;
                let var = symbol_argument(name, var)?;
                let point = lower(point)?;
                let order = lower(order)?;
                Ok(localize_bound_variables(
                    std::slice::from_ref(&var),
                    format!("taylor({expr}, {var}, {point}, {order})"),
                ))
            } else {
                Err(unsupported_call_form(name, span))
            }
        }
        "nint" => {
            if let [expr, var, lower_bound, upper_bound] = args {
                let expr = lower(expr)?;
                let var = symbol_argument(name, var)?;
                let lower_bound = lower(lower_bound)?;
                let upper_bound = lower(upper_bound)?;
                Ok(localize_bound_variables(
                    std::slice::from_ref(&var),
                    format!("lc_nint({expr}, {var}, {lower_bound}, {upper_bound})"),
                ))
            } else {
                Err(unsupported_call_form(name, span))
            }
        }
        "find_root" => {
            if let [expr, var, lower_bound, upper_bound] = args {
                let expr = lower(expr)?;
                let var = symbol_argument(name, var)?;
                let lower_bound = lower(lower_bound)?;
                let upper_bound = lower(upper_bound)?;
                Ok(localize_bound_variables(
                    std::slice::from_ref(&var),
                    format!("find_root({expr}, {var}, {lower_bound}, {upper_bound})"),
                ))
            } else {
                Err(unsupported_call_form(name, span))
            }
        }
        "plot" => Err(unsupported_diagnostic(BackendFeature::Plots, span)),
        "unit" => Err(unsupported_diagnostic(
            BackendFeature::UnitsConversions,
            span,
        )),
        "steps" => Err(unsupported_diagnostic(
            BackendFeature::AdvancedHelpers,
            span,
        )),
        "dot" | "cross" | "norm" | "grad" | "div" | "curl" | "laplacian" | "vector" => {
            Err(unsupported_diagnostic(BackendFeature::Vectors, span))
        }
        "physical_constant" | "physical_constants" => Err(unsupported_diagnostic(
            BackendFeature::PhysicalConstants,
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
        "nsolve" => Err(unsupported_diagnostic(
            BackendFeature::AdvancedHelpers,
            span,
        )),
        "sin" | "cos" | "tan" | "cot" | "sec" | "csc" | "sinh" | "cosh" | "tanh" | "asinh"
        | "acosh" | "atanh" | "exp" | "sqrt" | "abs" | "factor" | "expand" | "transpose"
        | "rank" | "eigenvalues" | "eigenvectors" | "gamma" => renamed_call(name, args),
        "charpoly" => charpoly_to_maxima(args, span),
        "ln" | "log" => log_to_maxima(args, span),
        "asin" | "arcsin" => renamed_call("asin", args),
        "acos" | "arccos" => renamed_call("acos", args),
        "atan" | "arctan" => renamed_call("atan", args),
        "simplify" => renamed_call("lc_simplify", args),
        "conjugate" | "conj" => renamed_call("conjugate", args),
        "real_part" | "re" => renamed_call("realpart", args),
        "imag_part" | "im" => renamed_call("imagpart", args),
        "arg" => renamed_call("carg", args),
        "polar" => phasor_call("polarform", "polar", args, span),
        "rect" => phasor_call("rectform", "rect", args, span),
        "binom" | "choose" => renamed_call("binomial", args),
        "factorial" | "Factorial" => renamed_call("factorial", args),
        "perm" | "arrangements" | "falling_factorial" => renamed_call("lc_falling", args),
        "rising_factorial" => renamed_call("lc_rising", args),
        "multinomial" => renamed_call("lc_multinomial", args),
        "det" => renamed_call("determinant", args),
        "inverse" => renamed_call("invert", args),
        "trace" => renamed_call("lc_trace", args),
        "rref" => renamed_call("lc_rref", args),
        _ => Err(unsupported_unknown_call(name, span)),
    }
}

fn log_to_maxima(args: &[Expr], span: Span) -> Result<String, Diagnostic> {
    match args {
        [expr] => Ok(format!("log({})", lower(expr)?)),
        [expr, base] => Ok(format!("log({})/log({})", lower(expr)?, lower(base)?)),
        _ => Err(unsupported_call_form("log", span)),
    }
}

fn phasor_call(
    native: &str,
    call_name: &str,
    args: &[Expr],
    span: Span,
) -> Result<String, Diagnostic> {
    match args {
        [radius, angle] => {
            let radius = maybe_paren(radius, PREC_MUL)?;
            let angle = lower(angle)?;
            Ok(format!("{native}({radius}*%e^(%i*({angle})))"))
        }
        _ => Err(unsupported_call_form(call_name, span)),
    }
}

fn charpoly_to_maxima(args: &[Expr], span: Span) -> Result<String, Diagnostic> {
    match args {
        [matrix] => Ok(format!("lc_charpoly({})", lower(matrix)?)),
        [matrix, variable] => {
            let matrix = lower(matrix)?;
            let variable = symbol_argument("charpoly", variable)?;
            Ok(localize_bound_variables(
                std::slice::from_ref(&variable),
                format!("charpoly({matrix}, {variable})"),
            ))
        }
        _ => Err(unsupported_call_form("charpoly", span)),
    }
}

fn solve_to_maxima(args: &[Expr], span: Span) -> Result<String, Diagnostic> {
    match args {
        [equation] => Ok(format!("solve({})", lower(equation)?)),
        [equation, variables] => {
            let equation = lower(equation)?;
            let (rendered, names) = solve_variables(variables)?;
            Ok(localize_bound_variables(
                &names,
                format!("solve({equation}, {rendered})"),
            ))
        }
        _ => Err(unsupported_solve_form(span)),
    }
}

fn solve_variables(expr: &Expr) -> Result<(String, Vec<String>), Diagnostic> {
    match expr {
        Expr::Ident { name, span } => {
            let name = validate_identifier(name, *span)?;
            Ok((name.clone(), vec![name]))
        }
        Expr::Vector { items, .. } => {
            let mut names = Vec::with_capacity(items.len());
            for item in items {
                names.push(variable_argument(item)?);
            }
            let rendered = format!("[{}]", names.join(", "));
            Ok((rendered, names))
        }
        _ => Err(unsupported_solve_form(expr.span())),
    }
}

fn localize_bound_variables<S: AsRef<str>>(variables: &[S], body: String) -> String {
    if variables.is_empty() {
        body
    } else {
        let rendered: Vec<&str> = variables.iter().map(AsRef::as_ref).collect();
        format!("block([{}], {body})", rendered.join(", "))
    }
}

fn symbol_argument(call_name: &str, expr: &Expr) -> Result<String, Diagnostic> {
    match expr {
        Expr::Ident { name, .. } if is_valid_identifier(name) && !is_reserved_constant(name) => {
            Ok(name.clone())
        }
        _ => Err(unsupported_call_form(call_name, expr.span())),
    }
}

fn is_reserved_constant(name: &str) -> bool {
    matches!(name, "pi" | "e" | "i" | "I" | "inf" | "oo" | "infinity")
        || NAMED_SAGE_CONSTANTS.contains(&name)
}

fn variable_argument(expr: &Expr) -> Result<String, Diagnostic> {
    match expr {
        Expr::Ident { name, span } => validate_identifier(name, *span),
        _ => Err(unsupported_solve_form(expr.span())),
    }
}

fn renamed_call(target: &str, args: &[Expr]) -> Result<String, Diagnostic> {
    Ok(format!("{target}({})", join_args(args)?))
}

fn join_args(args: &[Expr]) -> Result<String, Diagnostic> {
    let mut rendered = Vec::with_capacity(args.len());
    for arg in args {
        rendered.push(lower(arg)?);
    }
    Ok(rendered.join(", "))
}

fn ident_to_maxima(name: &str, span: Span) -> Result<String, Diagnostic> {
    match name {
        "pi" => Ok("%pi".to_string()),
        "e" => Ok("%e".to_string()),
        "i" | "I" => Ok("%i".to_string()),
        "inf" | "oo" | "infinity" => Ok("inf".to_string()),
        _ if NAMED_SAGE_CONSTANTS.contains(&name) => {
            Err(unsupported_phrase(&format!("constant `{name}`"), span))
        }
        _ => validate_identifier(name, span),
    }
}

fn validate_identifier(name: &str, span: Span) -> Result<String, Diagnostic> {
    if is_valid_identifier(name) {
        Ok(name.to_string())
    } else {
        Err(unsafe_identifier(name, span))
    }
}

fn is_valid_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {
            chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        }
        _ => false,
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

#[cfg(test)]
#[path = "maxima_tests.rs"]
mod tests;
