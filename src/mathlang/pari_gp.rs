//! Friendly AST lowering to explicit PARI/GP expressions and metadata.
//!
//! The generated code contains only explicit PARI/GP operators and function
//! calls plus validated symbolic names. Unsupported friendly constructs are
//! rejected with positioned PARI/GP diagnostics before any worker dispatch.

use crate::cas::BackendFeature;
use crate::mathlang::ast::{BinaryOp, Calculation, Expr, UnaryOp};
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

const GP_RESERVED_KEYWORDS: &[&str] = &[
    "alias",
    "alarm",
    "allocatemem",
    "break",
    "breakpoint",
    "catch",
    "component",
    "const",
    "default",
    "error",
    "eval",
    "evalstr",
    "extern",
    "fileopen",
    "for",
    "forcomposite",
    "fordiv",
    "forell",
    "forfactored",
    "forinv",
    "forpart",
    "forprime",
    "forqfvec",
    "forstep",
    "forsubgroup",
    "forsquarefree",
    "forvec",
    "getenv",
    "gettime",
    "gp_read_str",
    "if",
    "iferr",
    "install",
    "kill",
    "my",
    "next",
    "print",
    "quit",
    "read",
    "readstr",
    "readvec",
    "return",
    "self",
    "setbinop",
    "setdebug",
    "setdump",
    "setrand",
    "Str",
    "system",
    "timer",
    "trap",
    "uninstall",
    "until",
    "while",
    "write",
    "write1",
    "writebin",
    "writeexport",
    "writefile",
    "writetex",
];

const GP_FUNCTION_NAMES: &[&str] = &[
    "abs",
    "acos",
    "acosh",
    "arg",
    "arrangements",
    "asin",
    "asinh",
    "atan",
    "atanh",
    "approx",
    "binom",
    "boltzmann",
    "binomial",
    "bose_einstein",
    "charpoly",
    "choose",
    "conj",
    "conjugate",
    "cos",
    "cosh",
    "cot",
    "cross",
    "csc",
    "curl",
    "det",
    "diff",
    "div",
    "eigenvalues",
    "eigenvectors",
    "erf",
    "eulerphi",
    "exp",
    "expand",
    "factor",
    "factorial",
    "Factorial",
    "falling_factorial",
    "fermi_dirac",
    "find_root",
    "floor",
    "fourier",
    "gamma",
    "gaussian",
    "gcd",
    "grad",
    "im",
    "imag_part",
    "integrate",
    "inverse",
    "inverse_fourier",
    "inverse_laplace",
    "isprime",
    "laplacian",
    "laplace",
    "lcm",
    "limit",
    "ln",
    "log",
    "matdet",
    "matrank",
    "maxwell_boltzmann",
    "mean",
    "mod",
    "moebius",
    "multinomial",
    "nextprime",
    "nint",
    "norm",
    "normal",
    "nsolve",
    "numdiv",
    "ode",
    "partition",
    "perm",
    "physical_constant",
    "physical_constants",
    "pde",
    "plot",
    "polar",
    "polcoeff",
    "poldegree",
    "pollead",
    "polresultant",
    "polroots",
    "precprime",
    "prime",
    "primepi",
    "prod",
    "product",
    "rank",
    "re",
    "real",
    "real_part",
    "rect",
    "rising_factorial",
    "round",
    "rref",
    "sgn",
    "sign",
    "simplify",
    "sin",
    "sinh",
    "solve",
    "sqrt",
    "stddev",
    "steps",
    "subst",
    "sum",
    "tan",
    "tanh",
    "taylor",
    "trace",
    "transpose",
    "unit",
    "valuation",
    "variance",
    "vector",
];

fn unsupported_diagnostic(feature: BackendFeature, span: Span) -> Diagnostic {
    unsupported_phrase(feature.label(), span)
}

fn unsupported_phrase(feature: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by PARI/GP backend: {feature}; select SageMath in Settings for {feature}."
        ),
        hint: Some(format!("select SageMath in Settings for {feature}")),
    }
}

fn unsupported_unknown_call(name: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by PARI/GP backend: unknown function `{name}`; select SageMath in Settings for advanced Sage-only helpers."
        ),
        hint: Some("use a supported PARI/GP function or select SageMath in Settings".to_string()),
    }
}

fn unsupported_function(name: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by PARI/GP backend: function `{name}` is not available in PARI/GP; select SageMath in Settings for {name}(...)."
        ),
        hint: Some(format!(
            "use a supported PARI/GP function or select SageMath in Settings for {name}(...)"
        )),
    }
}

fn unsupported_wrong_arity(name: &str, expected: &str, found: usize, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by PARI/GP backend: {name}(...) expects {expected}, found {found}; select SageMath in Settings for {name}(...)."
        ),
        hint: Some(format!(
            "write {name}(...) with {expected}, or select SageMath in Settings"
        )),
    }
}

fn unsupported_numeric_only(name: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by PARI/GP backend: {name}(...) requires numeric or constant arguments; symbolic transcendental functions are not supported; select SageMath in Settings for symbolic {name}(...)."
        ),
        hint: Some(format!(
            "use numeric arguments with pi, e, or i, or select SageMath in Settings for symbolic {name}(...)"
        )),
    }
}

fn unsupported_constant_declaration(name: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by PARI/GP backend: constant declaration `{name} = const`; select SageMath in Settings for symbolic constant declarations."
        ),
        hint: Some(
            "assign a numeric or symbolic value instead, or select SageMath in Settings for constant declarations"
                .to_string(),
        ),
    }
}

fn unsupported_approx(span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message:
            "unsupported by PARI/GP backend: approx(...) numeric approximation; select SageMath in Settings for numeric approximation."
                .to_string(),
        hint: Some("select SageMath in Settings for configurable numeric approximation".to_string()),
    }
}

fn unsafe_identifier(name: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by PARI/GP backend: unsafe identifier `{name}`; select SageMath in Settings for symbolic evaluation."
        ),
        hint: Some(
            "use ASCII letters, digits, and underscores in variable names, or select SageMath in Settings"
                .to_string(),
        ),
    }
}

fn reserved_identifier(name: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by PARI/GP backend: reserved PARI/GP name `{name}` cannot be used as a free variable; choose another name or select SageMath in Settings."
        ),
        hint: Some(
            "choose another variable name such as `a` or `x`, or select SageMath in Settings"
                .to_string(),
        ),
    }
}

fn reserved_assignment_name(name: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by PARI/GP backend: reserved assignment name `{name}`; choose another name or select SageMath in Settings."
        ),
        hint: Some(
            "choose a different variable name such as `a` or `x`, or select SageMath in Settings"
                .to_string(),
        ),
    }
}

fn reserved_function(name: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by PARI/GP backend: reserved or dangerous function `{name}` cannot be called; select SageMath in Settings for this operation."
        ),
        hint: Some("use a supported PARI/GP function or select SageMath in Settings".to_string()),
    }
}

fn matrix_not_implemented(name: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "not implemented in PARI/GP backend: {name}(...) is not implemented; select SageMath in Settings for matrices."
        ),
        hint: Some(format!(
            "use det, transpose, inverse, rank, trace, charpoly, or eigenvalues instead, or select SageMath in Settings for {name}(...)"
        )),
    }
}

/// Lower a friendly expression to explicit PARI/GP expression code.
pub fn expr_to_pari_gp(expr: &Expr) -> Result<String, Diagnostic> {
    lower(expr)
}

/// Lower a complete friendly calculation for the PARI/GP backend.
pub fn calculation_to_pari_gp(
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
            let name = validate_assignment_name(name, *span)?;
            if matches!(value, Expr::Ident { name, .. } if name == "const") {
                return Err(unsupported_constant_declaration(&name, *span));
            }
            let code = lower(value)?;
            Ok((
                format!("{name} = {code}"),
                code,
                crate::mathlang::CalculationKind::Assignment { name },
            ))
        }
        Calculation::ConstantDeclaration { name, span } => {
            Err(unsupported_constant_declaration(name, *span))
        }
        Calculation::RawSage { span, .. } => {
            Err(unsupported_diagnostic(BackendFeature::RawCode, *span))
        }
    }
}

fn lower(expr: &Expr) -> Result<String, Diagnostic> {
    match expr {
        Expr::Number { value, .. } => Ok(normalize_number_literal(value)),
        Expr::Ident { name, span } => ident_to_pari_gp(name, *span),
        Expr::PhysicalConstant { span, .. } => Err(unsupported_diagnostic(
            BackendFeature::PhysicalConstants,
            *span,
        )),
        Expr::Unary { op, expr, .. } => {
            let rendered = lower(expr)?;
            let inner = if precedence(expr) < PREC_UNARY || rendered.starts_with(['+', '-']) {
                format!("({rendered})")
            } else {
                rendered
            };
            match op {
                UnaryOp::Neg => Ok(format!("-{inner}")),
                UnaryOp::Pos => Ok(format!("+{inner}")),
            }
        }
        Expr::Binary {
            op, lhs, rhs, span, ..
        } => binary_to_pari_gp(*op, lhs, rhs, *span),
        Expr::Call { name, args, span } => call_to_pari_gp(name, args, *span),
        Expr::Factorial { expr, .. } => Ok(format!("({})!", lower(expr)?)),
        Expr::Equation { lhs, rhs, .. } => Ok(format!("{} == {}", lower(lhs)?, lower(rhs)?)),
        Expr::Integral { span, .. }
        | Expr::Derivative { span, .. }
        | Expr::Limit { span, .. }
        | Expr::SumProduct { span, .. }
        | Expr::Taylor { span, .. }
        | Expr::NInt { span, .. }
        | Expr::FindRoot { span, .. } => {
            Err(unsupported_diagnostic(BackendFeature::Calculus, *span))
        }
        Expr::Plot { span, .. } => Err(unsupported_diagnostic(BackendFeature::Plots, *span)),
        Expr::NSolve { span, .. } => Err(unsupported_diagnostic(BackendFeature::Solve, *span)),
        Expr::Vector { span, .. } => Err(unsupported_diagnostic(BackendFeature::Vectors, *span)),
        Expr::Matrix { rows, .. } => {
            let mut rendered_rows = Vec::with_capacity(rows.len());
            for row in rows {
                rendered_rows.push(join_args(row)?);
            }
            Ok(format!("[{}]", rendered_rows.join("; ")))
        }
        Expr::EquationList { span, .. } => {
            Err(unsupported_diagnostic(BackendFeature::Solve, *span))
        }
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

fn binary_to_pari_gp(
    op: BinaryOp,
    lhs: &Expr,
    rhs: &Expr,
    span: Span,
) -> Result<String, Diagnostic> {
    match op {
        BinaryOp::Add => {
            let lhs_rendered = maybe_paren(lhs, PREC_ADD)?;
            let rhs_rendered = lower(rhs)?;
            let rhs_rendered = if precedence(rhs) < PREC_ADD || rhs_rendered.starts_with(['+', '-'])
            {
                format!("({rhs_rendered})")
            } else {
                rhs_rendered
            };
            Ok(format!("{lhs_rendered}+{rhs_rendered}"))
        }
        BinaryOp::Sub => {
            let lhs_rendered = maybe_paren(lhs, PREC_ADD)?;
            let rhs_rendered = lower(rhs)?;
            let rhs_rendered =
                if precedence(rhs) <= PREC_ADD || rhs_rendered.starts_with(['+', '-']) {
                    format!("({rhs_rendered})")
                } else {
                    rhs_rendered
                };
            Ok(format!("{lhs_rendered}-{rhs_rendered}"))
        }
        BinaryOp::Mul | BinaryOp::ImplicitMul => Ok(format!(
            "{}*{}",
            maybe_paren(lhs, PREC_MUL)?,
            maybe_paren(rhs, PREC_MUL)?
        )),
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
        BinaryOp::Cross => Err(unsupported_diagnostic(BackendFeature::Vectors, span)),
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
        Expr::Call { name, args, .. } => match (name.as_str(), args.len()) {
            ("rect", _) => PREC_ADD,
            ("polar", _) | ("log", 2) => PREC_MUL,
            ("perm" | "arrangements" | "falling_factorial" | "rising_factorial", 2) => {
                if nonnegative_integer_literal(&args[1]).is_some() {
                    PREC_ATOM
                } else {
                    PREC_MUL
                }
            }
            ("multinomial", _) => PREC_MUL,
            ("inverse", _) => PREC_POW,
            _ => PREC_ATOM,
        },
        Expr::Number { .. }
        | Expr::Ident { .. }
        | Expr::PhysicalConstant { .. }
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

fn call_to_pari_gp(name: &str, args: &[Expr], span: Span) -> Result<String, Diagnostic> {
    match name {
        "sin" | "cos" | "tan" | "asin" | "arcsin" | "acos" | "arccos" | "atan" | "arctan"
        | "sinh" | "cosh" | "tanh" | "asinh" | "acosh" | "atanh" | "exp" | "sqrt" | "gamma" => {
            numeric_unary_call(name, args, span, normalized_function_name(name))
        }
        "ln" => numeric_unary_call(name, args, span, "log"),
        "log" => log_to_pari_gp(args, span),
        "abs" => unary_call(name, args, span, "abs"),
        "round" => unary_call(name, args, span, "round"),
        "floor" => unary_call(name, args, span, "floor"),
        "ceil" => unary_call(name, args, span, "ceil"),
        "sgn" => unary_call(name, args, span, "sign"),
        "cot" | "sec" | "csc" | "erf" => Err(unsupported_function(name, span)),
        "simplify" => unary_call(name, args, span, "simplify"),
        "expand" => match args {
            [arg] => Ok(format!("({})", lower(arg)?)),
            _ => Err(unsupported_wrong_arity(
                name,
                "1 argument",
                args.len(),
                span,
            )),
        },
        "factor" => unary_call(name, args, span, "factor"),
        "gcd" | "lcm" => variadic_nested_call(name, args, span, 2),
        "mod" => match args {
            [a, b] => Ok(format!("lift(Mod({}, {}))", lower(a)?, lower(b)?)),
            _ => Err(unsupported_wrong_arity(
                name,
                "2 arguments",
                args.len(),
                span,
            )),
        },
        "isprime" | "nextprime" | "precprime" | "prime" | "primepi" | "eulerphi" | "numdiv"
        | "moebius" | "polroots" => unary_call(name, args, span, name),
        "valuation" => binary_call(name, args, span, name),
        "polresultant" => arity_between_call(name, args, span, 2, 3, name),
        "poldegree" => arity_between_call(name, args, span, 1, 2, name),
        "polcoeff" => arity_between_call(name, args, span, 2, 3, name),
        "pollead" => arity_between_call(name, args, span, 1, 2, name),
        "subst" => match args {
            [expr, from, to] => Ok(format!(
                "subst({}, {}, {})",
                lower(expr)?,
                lower(from)?,
                lower(to)?
            )),
            _ => Err(unsupported_wrong_arity(
                name,
                "3 arguments",
                args.len(),
                span,
            )),
        },
        "det" => unary_call(name, args, span, "matdet"),
        "transpose" => unary_call(name, args, span, "mattranspose"),
        "inverse" => match args {
            [matrix] => Ok(format!("({})^-1", lower(matrix)?)),
            _ => Err(unsupported_wrong_arity(
                name,
                "1 argument",
                args.len(),
                span,
            )),
        },
        "rank" => unary_call(name, args, span, "matrank"),
        "trace" => unary_call(name, args, span, "trace"),
        "charpoly" => unary_call(name, args, span, "charpoly"),
        "eigenvalues" => match args {
            [matrix] => Ok(format!("polroots(charpoly({}))", lower(matrix)?)),
            _ => Err(unsupported_wrong_arity(
                name,
                "1 argument",
                args.len(),
                span,
            )),
        },
        "rref" | "eigenvectors" => Err(matrix_not_implemented(name, span)),
        "conjugate" | "conj" => unary_call(name, args, span, "conj"),
        "real_part" | "re" => unary_call(name, args, span, "real"),
        "imag_part" | "im" => unary_call(name, args, span, "imag"),
        "arg" => unary_call(name, args, span, "arg"),
        "polar" => polar_to_pari_gp(args, span),
        "rect" => rect_to_pari_gp(args, span),
        "binom" | "choose" => binary_call(name, args, span, "binomial"),
        "factorial" | "Factorial" => match args {
            [arg] => Ok(format!("({})!", lower(arg)?)),
            _ => Err(unsupported_wrong_arity(
                name,
                "1 argument",
                args.len(),
                span,
            )),
        },
        "perm" | "arrangements" | "falling_factorial" => {
            falling_factorial_to_pari_gp(name, args, span)
        }
        "rising_factorial" => rising_factorial_to_pari_gp(args, span),
        "multinomial" => multinomial_to_pari_gp(args, span),
        "approx" => Err(unsupported_approx(span)),
        "diff" | "integrate" | "limit" | "taylor" | "sum" | "prod" | "product" | "nint"
        | "find_root" => Err(unsupported_diagnostic(BackendFeature::Calculus, span)),
        "solve" | "nsolve" => Err(unsupported_diagnostic(BackendFeature::Solve, span)),
        "plot" => Err(unsupported_diagnostic(BackendFeature::Plots, span)),
        "unit" => Err(unsupported_diagnostic(
            BackendFeature::UnitsConversions,
            span,
        )),
        "steps" | "boltzmann" | "fermi_dirac" | "bose_einstein" | "maxwell_boltzmann"
        | "partition" => Err(unsupported_diagnostic(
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
        "laplace" | "inverse_laplace" | "fourier" | "inverse_fourier" => {
            Err(unsupported_diagnostic(BackendFeature::Transforms, span))
        }
        "ode" => Err(unsupported_diagnostic(BackendFeature::Odes, span)),
        "pde" => Err(unsupported_diagnostic(BackendFeature::Pdes, span)),
        _ if is_gp_reserved_call_name(name) => Err(reserved_function(name, span)),
        _ => Err(unsupported_unknown_call(name, span)),
    }
}

fn normalized_function_name(name: &str) -> &str {
    match name {
        "arcsin" => "asin",
        "arccos" => "acos",
        "arctan" => "atan",
        other => other,
    }
}

fn unary_call(name: &str, args: &[Expr], span: Span, target: &str) -> Result<String, Diagnostic> {
    match args {
        [arg] => Ok(format!("{target}({})", lower(arg)?)),
        _ => Err(unsupported_wrong_arity(
            name,
            "1 argument",
            args.len(),
            span,
        )),
    }
}

fn binary_call(name: &str, args: &[Expr], span: Span, target: &str) -> Result<String, Diagnostic> {
    match args {
        [left, right] => Ok(format!("{target}({}, {})", lower(left)?, lower(right)?)),
        _ => Err(unsupported_wrong_arity(
            name,
            "2 arguments",
            args.len(),
            span,
        )),
    }
}

fn arity_between_call(
    name: &str,
    args: &[Expr],
    span: Span,
    minimum: usize,
    maximum: usize,
    target: &str,
) -> Result<String, Diagnostic> {
    if args.len() < minimum || args.len() > maximum {
        let expected = if minimum == maximum {
            format!("{minimum} arguments")
        } else {
            format!("{minimum} or {maximum} arguments")
        };
        return Err(unsupported_wrong_arity(name, &expected, args.len(), span));
    }
    Ok(format!("{target}({})", join_args(args)?))
}

fn variadic_nested_call(
    name: &str,
    args: &[Expr],
    span: Span,
    minimum: usize,
) -> Result<String, Diagnostic> {
    if args.len() < minimum {
        return Err(unsupported_wrong_arity(
            name,
            &format!("at least {minimum} arguments"),
            args.len(),
            span,
        ));
    }
    let mut iter = args.iter().rev();
    let first = iter.next().expect("minimum is at least one");
    let mut rendered = lower(first)?;
    for arg in iter {
        rendered = format!("{name}({}, {})", lower(arg)?, rendered);
    }
    Ok(rendered)
}

fn numeric_unary_call(
    name: &str,
    args: &[Expr],
    span: Span,
    target: &str,
) -> Result<String, Diagnostic> {
    match args {
        [arg] => {
            if !is_numeric_constant_expr(arg) {
                return Err(unsupported_numeric_only(name, span));
            }
            Ok(format!("{target}({})", lower(arg)?))
        }
        _ => Err(unsupported_wrong_arity(
            name,
            "1 argument",
            args.len(),
            span,
        )),
    }
}

fn log_to_pari_gp(args: &[Expr], span: Span) -> Result<String, Diagnostic> {
    match args {
        [arg] => {
            if !is_numeric_constant_expr(arg) {
                return Err(unsupported_numeric_only("log", span));
            }
            Ok(format!("log({})", lower(arg)?))
        }
        [arg, base] => {
            if !is_numeric_constant_expr(arg) || !is_numeric_constant_expr(base) {
                return Err(unsupported_numeric_only("log", span));
            }
            Ok(format!("log({})/log({})", lower(arg)?, lower(base)?))
        }
        _ => Err(unsupported_wrong_arity(
            "log",
            "1 or 2 arguments",
            args.len(),
            span,
        )),
    }
}

fn polar_to_pari_gp(args: &[Expr], span: Span) -> Result<String, Diagnostic> {
    match args {
        [radius, angle] => {
            if !is_numeric_constant_expr(radius) || !is_numeric_constant_expr(angle) {
                return Err(unsupported_numeric_only("polar", span));
            }
            let radius_text = maybe_paren(radius, PREC_MUL)?;
            let angle_text = lower(angle)?;
            Ok(format!("{radius_text}*exp(I*({angle_text}))"))
        }
        _ => Err(unsupported_wrong_arity(
            "polar",
            "2 arguments",
            args.len(),
            span,
        )),
    }
}

fn rect_to_pari_gp(args: &[Expr], span: Span) -> Result<String, Diagnostic> {
    match args {
        [radius, angle] => {
            if !is_numeric_constant_expr(radius) || !is_numeric_constant_expr(angle) {
                return Err(unsupported_numeric_only("rect", span));
            }
            let radius_text = maybe_paren(radius, PREC_MUL)?;
            let angle_text = lower(angle)?;
            Ok(format!(
                "{radius_text}*cos({angle_text})+I*{radius_text}*sin({angle_text})"
            ))
        }
        _ => Err(unsupported_wrong_arity(
            "rect",
            "2 arguments",
            args.len(),
            span,
        )),
    }
}

fn falling_factorial_to_pari_gp(
    name: &str,
    args: &[Expr],
    span: Span,
) -> Result<String, Diagnostic> {
    match args {
        [n, k] => {
            if let Some(count) = nonnegative_integer_literal(k) {
                return falling_product(n, count);
            }
            let n_factorial = factorial_atom(n)?;
            let difference = render_subtraction(n, k)?;
            Ok(format!("{n_factorial}/({difference})!"))
        }
        _ => Err(unsupported_wrong_arity(
            name,
            "2 arguments",
            args.len(),
            span,
        )),
    }
}

fn rising_factorial_to_pari_gp(args: &[Expr], span: Span) -> Result<String, Diagnostic> {
    match args {
        [n, k] => {
            if let Some(count) = nonnegative_integer_literal(k) {
                return rising_product(n, count);
            }
            let n_text = additive_operand(n)?;
            let k_text = additive_operand(k)?;
            let numerator = format!("{n_text}+{k_text}-1");
            let denominator = format!("{n_text}-1");
            Ok(format!("({numerator})!/({denominator})!"))
        }
        _ => Err(unsupported_wrong_arity(
            "rising_factorial",
            "2 arguments",
            args.len(),
            span,
        )),
    }
}

fn falling_product(n: &Expr, count: u64) -> Result<String, Diagnostic> {
    let n_text = additive_operand(n)?;
    if count == 0 {
        return Ok("1".to_string());
    }
    let dummy = fresh_product_variable(n);
    Ok(format!("prod({dummy}=0, {}, {n_text}-{dummy})", count - 1))
}

fn rising_product(n: &Expr, count: u64) -> Result<String, Diagnostic> {
    let n_text = additive_operand(n)?;
    if count == 0 {
        return Ok("1".to_string());
    }
    let dummy = fresh_product_variable(n);
    Ok(format!("prod({dummy}=0, {}, {n_text}+{dummy})", count - 1))
}

fn nonnegative_integer_literal(expr: &Expr) -> Option<u64> {
    let Expr::Number { value, .. } = expr else {
        return None;
    };
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let trimmed = value.trim_start_matches('0');
    if trimmed.is_empty() {
        Some(0)
    } else {
        trimmed.parse::<u64>().ok()
    }
}

fn fresh_product_variable(expr: &Expr) -> String {
    let used: Vec<String> = crate::mathlang::expression_free_variables(expr)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    for index in 0u32.. {
        let candidate = if index == 0 {
            "j".to_string()
        } else {
            format!("j{}", index - 1)
        };
        if !used.iter().any(|name| name == &candidate) {
            return candidate;
        }
    }
    unreachable!("fresh product variable search must terminate")
}

fn multinomial_to_pari_gp(args: &[Expr], span: Span) -> Result<String, Diagnostic> {
    if args.len() < 2 {
        return Err(unsupported_wrong_arity(
            "multinomial",
            "at least 2 arguments",
            args.len(),
            span,
        ));
    }
    let mut sum_terms = Vec::with_capacity(args.len());
    let mut factorial_terms = Vec::with_capacity(args.len());
    for arg in args {
        sum_terms.push(additive_operand(arg)?);
        factorial_terms.push(factorial_atom(arg)?);
    }
    Ok(format!(
        "({})!/({})",
        sum_terms.join("+"),
        factorial_terms.join("*")
    ))
}

fn factorial_atom(expr: &Expr) -> Result<String, Diagnostic> {
    let rendered = lower(expr)?;
    match expr {
        Expr::Number { .. } | Expr::Ident { .. } => Ok(format!("{rendered}!")),
        _ => Ok(format!("({rendered})!")),
    }
}

fn additive_operand(expr: &Expr) -> Result<String, Diagnostic> {
    let rendered = lower(expr)?;
    if precedence(expr) <= PREC_ADD || rendered.starts_with(['+', '-']) {
        Ok(format!("({rendered})"))
    } else {
        Ok(rendered)
    }
}

fn render_subtraction(lhs: &Expr, rhs: &Expr) -> Result<String, Diagnostic> {
    let lhs_text = additive_operand(lhs)?;
    let rhs_text = additive_operand(rhs)?;
    Ok(format!("{lhs_text}-{rhs_text}"))
}

fn is_numeric_constant_expr(expr: &Expr) -> bool {
    match expr {
        Expr::Number { .. } => true,
        Expr::Ident { name, .. } => matches!(
            name.as_str(),
            "pi" | "π" | "e" | "i" | "I" | "inf" | "oo" | "infinity" | "∞"
        ),
        Expr::Unary { expr, .. } => is_numeric_constant_expr(expr),
        Expr::Binary { op, lhs, rhs, .. } => {
            !matches!(op, BinaryOp::Cross)
                && is_numeric_constant_expr(lhs)
                && is_numeric_constant_expr(rhs)
        }
        Expr::Call { args, .. } => args.iter().all(is_numeric_constant_expr),
        Expr::Factorial { expr, .. } => is_numeric_constant_expr(expr),
        _ => false,
    }
}

fn join_args(args: &[Expr]) -> Result<String, Diagnostic> {
    let mut rendered = Vec::with_capacity(args.len());
    for arg in args {
        rendered.push(lower(arg)?);
    }
    Ok(rendered.join(", "))
}

fn ident_to_pari_gp(name: &str, span: Span) -> Result<String, Diagnostic> {
    let normalized = match name {
        "π" => "pi",
        "∞" => "inf",
        other => other,
    };
    match normalized {
        "pi" => Ok("Pi".to_string()),
        "e" => Ok("exp(1)".to_string()),
        "i" | "I" => Ok("I".to_string()),
        "inf" | "oo" | "infinity" => Ok("oo".to_string()),
        _ if NAMED_SAGE_CONSTANTS.contains(&normalized) => Err(unsupported_phrase(
            &format!("constant `{normalized}`"),
            span,
        )),
        _ => {
            validate_identifier(normalized, span)?;
            if is_gp_reserved_identifier(normalized) {
                return Err(reserved_identifier(normalized, span));
            }
            Ok(normalized.to_string())
        }
    }
}

fn validate_assignment_name(name: &str, span: Span) -> Result<String, Diagnostic> {
    validate_identifier(name, span)?;
    if is_reserved_assignment_name(name) {
        Err(reserved_assignment_name(name, span))
    } else {
        Ok(name.to_string())
    }
}

fn is_reserved_assignment_name(name: &str) -> bool {
    name == "const"
        || NAMED_SAGE_CONSTANTS.contains(&name)
        || matches!(
            name,
            "pi" | "π" | "e" | "i" | "I" | "inf" | "∞" | "oo" | "infinity"
        )
        || matches!(name, "Pi" | "Euler" | "Catalan")
        || is_gp_reserved_identifier(name)
}

fn is_gp_reserved_identifier(name: &str) -> bool {
    is_gp_reserved_keyword(name)
        || GP_FUNCTION_NAMES.contains(&name)
        || matches!(name, "Pi" | "Euler" | "Catalan" | "oo")
}

fn is_gp_reserved_call_name(name: &str) -> bool {
    is_gp_reserved_keyword(name) || GP_FUNCTION_NAMES.contains(&name)
}

fn is_gp_reserved_keyword(name: &str) -> bool {
    name.starts_with("lc_")
        || name.starts_with("__")
        || name.starts_with("print")
        || name.starts_with("write")
        || GP_RESERVED_KEYWORDS.contains(&name)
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
#[path = "pari_gp_tests.rs"]
mod tests;
