use crate::mathlang::ast::{BinaryOp, ConversionTarget, Expr, SumKind, UnaryOp};
use crate::mathlang::names::{pde_marker_name, split_pde_suffix_identifier};
use crate::mathlang::units::UnitExpr;

const PREC_ADD: u8 = 1;
const PREC_MUL: u8 = 2;
const PREC_UNARY: u8 = 3;
const PREC_POW: u8 = 4;
const PREC_ATOM: u8 = 5;

#[derive(Clone, Copy)]
enum SageCtx<'a> {
    Plain,
    Ode(&'a str),
    Pde(&'a str),
}

impl<'a> SageCtx<'a> {
    fn ode_dep(self) -> Option<&'a str> {
        match self {
            SageCtx::Ode(dep) => Some(dep),
            _ => None,
        }
    }
}

/// Lower an Inspect target expression into the worker's structured inspect
/// helper call. The expression and point use the shared friendly parser and
/// Sage expression lowering.
pub fn inspect_to_sage(
    expr_source: &str,
    var: &str,
    point_source: &str,
    order: u32,
    range: [f64; 2],
) -> Result<String, Vec<crate::mathlang::diagnostics::Diagnostic>> {
    let expr = crate::mathlang::parse_expression(expr_source)?;
    let point = crate::mathlang::parse_expression(point_source)?;
    let expr_code = expr_to_sage(&expr);
    let point_code = expr_to_sage(&point);
    Ok(format!(
        "__localcas_inspect__(({}), {}, ({}), {}, {}, {})",
        expr_code,
        sage_string_literal(var),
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

pub fn expr_to_sage(expr: &Expr) -> String {
    expr_to_sage_ctx(expr, SageCtx::Plain)
}

fn sage_string_literal(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len() + 2);
    escaped.push('"');
    for ch in text.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            _ => escaped.push(ch),
        }
    }
    escaped.push('"');
    escaped
}

/// Render an expression back into friendly input syntax for plot labels.
pub fn expr_to_friendly_source(expr: &Expr) -> String {
    // Precedence levels match the friendly parser: `!` binds tighter than `^`,
    // `^` is right-associative, unary binds looser than `^` but tighter than
    // `*`/`/`, and multiplication/division are left-associative.
    const PREC_ADD: u8 = 1;
    const PREC_MUL: u8 = 2;
    const PREC_UNARY: u8 = 3;
    const PREC_POW: u8 = 4;
    const PREC_FACTORIAL: u8 = 5;
    const PREC_ATOM: u8 = 6;

    fn source_prec(expr: &Expr) -> u8 {
        match expr {
            Expr::Binary { op, .. } => match op {
                BinaryOp::Add | BinaryOp::Sub => PREC_ADD,
                BinaryOp::Mul | BinaryOp::ImplicitMul | BinaryOp::Div | BinaryOp::Cross => PREC_MUL,
                BinaryOp::Pow => PREC_POW,
            },
            Expr::Unary { .. } => PREC_UNARY,
            Expr::Factorial { .. } => PREC_FACTORIAL,
            _ => PREC_ATOM,
        }
    }

    fn render(expr: &Expr, parent_prec: u8) -> String {
        let prec = source_prec(expr);
        let text = match expr {
            Expr::Number { value, .. } => value.clone(),
            Expr::Ident { name, .. } => name.clone(),
            Expr::PhysicalConstant { name, .. } => format!("#{name}"),
            Expr::Unary { op, expr, .. } => {
                let inner = render(expr, prec + 1);
                match op {
                    UnaryOp::Neg => format!("-{inner}"),
                    UnaryOp::Pos => format!("+{inner}"),
                }
            }
            Expr::Binary { op, lhs, rhs, .. } => {
                let (symbol, spacing) = match op {
                    BinaryOp::Add => ("+", true),
                    BinaryOp::Sub => ("-", true),
                    BinaryOp::Mul => ("*", false),
                    BinaryOp::ImplicitMul => ("*", false),
                    BinaryOp::Div => ("/", false),
                    BinaryOp::Pow => ("^", false),
                    BinaryOp::Cross => ("×", true),
                };
                let lhs_prec = if matches!(op, BinaryOp::Pow) {
                    prec + 1
                } else {
                    prec
                };
                let rhs_prec = if matches!(op, BinaryOp::Pow) {
                    prec
                } else {
                    prec + 1
                };
                let left = render(lhs, lhs_prec);
                let right = render(rhs, rhs_prec);
                if spacing {
                    format!("{left} {symbol} {right}")
                } else {
                    format!("{left}{symbol}{right}")
                }
            }
            Expr::Call { name, args, .. } => {
                let rendered = args
                    .iter()
                    .map(|arg| render(arg, 0))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{name}({rendered})")
            }
            Expr::Factorial { expr, .. } => format!("{}!", render(expr, prec + 1)),
            Expr::Equation { lhs, rhs, .. } => {
                format!("{} = {}", render(lhs, 0), render(rhs, 0))
            }
            Expr::Vector { items, .. } => {
                let rendered = items
                    .iter()
                    .map(|item| render(item, 0))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("[{rendered}]")
            }
            Expr::Taylor {
                expr,
                var,
                point,
                order,
                ..
            } => {
                let mut parts = vec![render(expr, 0)];
                if let Some(var) = var {
                    let point = point
                        .as_deref()
                        .map(|point| render(point, 0))
                        .unwrap_or_else(|| "0".to_string());
                    parts.push(format!("{var}={point}"));
                    if let Some(order) = order {
                        parts.push(order.to_string());
                    }
                }
                format!("taylor({})", parts.join(", "))
            }
            other => expr_to_sage(other),
        };
        if prec < parent_prec {
            format!("({text})")
        } else {
            text
        }
    }

    render(expr, 0)
}

fn ode_marker(order: u32) -> String {
    format!("__localcas_ode_y{order}__")
}

fn flatten_plot_series<'a>(expr: &'a Expr, series: &mut Vec<&'a Expr>) {
    if let Expr::Vector { items, .. } = expr {
        for item in items {
            flatten_plot_series(item, series);
        }
    } else {
        series.push(expr);
    }
}

fn expr_to_sage_ctx(expr: &Expr, ctx: SageCtx<'_>) -> String {
    match expr {
        Expr::Number { value, .. } => value.clone(),
        Expr::Ident { name, .. } => match ctx {
            SageCtx::Ode(dep) if name == dep => ode_marker(0),
            SageCtx::Pde(dependent) => pde_ident_to_sage(name, dependent),
            _ => ident_to_sage(name),
        },
        Expr::PhysicalConstant { name, .. } => {
            format!("__localcas_physical_constant__('{name}')")
        }
        Expr::Unary { op, expr, .. } => {
            let inner = maybe_paren(expr, PREC_UNARY, ctx);
            match op {
                UnaryOp::Neg => format!("-{inner}"),
                UnaryOp::Pos => format!("+{inner}"),
            }
        }
        Expr::Binary { op, lhs, rhs, .. } => binary_to_sage(*op, lhs, rhs, ctx),
        Expr::Call { name, args, .. } => call_to_sage(name, args, ctx),
        Expr::Factorial { expr, .. } => format!("factorial({})", expr_to_sage_ctx(expr, ctx)),
        Expr::Equation { lhs, rhs, .. } => {
            format!(
                "{}=={}",
                expr_to_sage_ctx(lhs, ctx),
                expr_to_sage_ctx(rhs, ctx)
            )
        }
        Expr::Integral {
            integrand,
            var,
            lower,
            upper,
            ..
        } => match (lower, upper) {
            (Some(lower), Some(upper)) => format!(
                "integrate({}, ({}, {}, {}))",
                expr_to_sage_ctx(integrand, ctx),
                ident_to_sage(var),
                expr_to_sage_ctx(lower, ctx),
                expr_to_sage_ctx(upper, ctx)
            ),
            _ => format!(
                "integrate({}, {})",
                expr_to_sage_ctx(integrand, ctx),
                ident_to_sage(var)
            ),
        },
        Expr::Derivative { var, expr, .. } => {
            format!(
                "diff({}, {})",
                expr_to_sage_ctx(expr, ctx),
                ident_to_sage(var)
            )
        }
        Expr::Limit {
            var, target, expr, ..
        } => format!(
            "limit({}, {}={})",
            expr_to_sage_ctx(expr, ctx),
            ident_to_sage(var),
            expr_to_sage_ctx(target, ctx)
        ),
        Expr::SumProduct {
            kind,
            expr,
            var,
            lower,
            upper,
            ..
        } => {
            let name = match kind {
                SumKind::Sum => "sum",
                SumKind::Product => "product",
            };
            format!(
                "{}({}, {}, {}, {})",
                name,
                expr_to_sage_ctx(expr, ctx),
                ident_to_sage(var),
                expr_to_sage_ctx(lower, ctx),
                expr_to_sage_ctx(upper, ctx)
            )
        }
        Expr::Plot {
            expr,
            var,
            lower,
            upper,
            ..
        } => {
            let lower = lower
                .as_deref()
                .map(|expr| expr_to_sage_ctx(expr, ctx))
                .unwrap_or_else(|| "-5".to_string());
            let upper = upper
                .as_deref()
                .map(|expr| expr_to_sage_ctx(expr, ctx))
                .unwrap_or_else(|| "5".to_string());
            let mut series_items = Vec::new();
            flatten_plot_series(expr, &mut series_items);
            if matches!(expr.as_ref(), Expr::Vector { .. }) {
                let lowered = series_items
                    .iter()
                    .map(|item| expr_to_sage_ctx(item, ctx))
                    .collect::<Vec<_>>()
                    .join(", ");
                let labels = series_items
                    .iter()
                    .map(|item| sage_string_literal(&expr_to_friendly_source(item)))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!(
                    "plot([{lowered}], ({}, {}, {}), legend_label=[{labels}])",
                    ident_to_sage(var),
                    lower,
                    upper
                )
            } else {
                format!(
                    "plot({}, ({}, {}, {}), legend_label={})",
                    expr_to_sage_ctx(expr, ctx),
                    ident_to_sage(var),
                    lower,
                    upper,
                    sage_string_literal(&expr_to_friendly_source(expr))
                )
            }
        }
        Expr::Taylor {
            expr,
            var,
            point,
            order,
            ..
        } => match var {
            None => format!("__localcas_taylor_auto__({})", expr_to_sage_ctx(expr, ctx)),
            Some(var) => {
                let point = point
                    .as_deref()
                    .map(|expr| expr_to_sage_ctx(expr, ctx))
                    .unwrap_or_else(|| "0".to_string());
                format!(
                    "({}).taylor({}, {}, {})",
                    expr_to_sage_ctx(expr, ctx),
                    ident_to_sage(var),
                    point,
                    order.unwrap_or(3)
                )
            }
        },
        Expr::NInt {
            expr,
            var,
            lower,
            upper,
            ..
        } => format!(
            "__localcas_nint__({}, '{}', {}, {})",
            expr_to_sage_ctx(expr, ctx),
            var,
            expr_to_sage_ctx(lower, ctx),
            expr_to_sage_ctx(upper, ctx)
        ),
        Expr::FindRoot {
            expr,
            var,
            lower,
            upper,
            ..
        } => format!(
            "__localcas_find_root__({}, '{}', {}, {})",
            expr_to_sage_ctx(expr, ctx),
            var,
            expr_to_sage_ctx(lower, ctx),
            expr_to_sage_ctx(upper, ctx)
        ),
        Expr::NSolve {
            equation,
            var,
            guess,
            ..
        } => format!(
            "__localcas_nsolve__({}, '{}', {})",
            expr_to_sage_ctx(equation, ctx),
            var,
            expr_to_sage_ctx(guess, ctx)
        ),
        Expr::Vector { items, .. } => format!("vector([{}])", join_args(items, ctx)),
        Expr::Matrix { rows, .. } => {
            let rendered_rows = rows
                .iter()
                .map(|row| format!("[{}]", join_args(row, ctx)))
                .collect::<Vec<_>>()
                .join(", ");
            format!("matrix(SR, [{rendered_rows}])")
        }
        Expr::EquationList { equations, .. } => format!("[{}]", join_args(equations, ctx)),
        Expr::Prime { order, .. } => ode_marker(*order),
        Expr::Ode {
            equation,
            dependent,
            independent,
            initial_conditions,
            order,
            ..
        } => {
            let Expr::Equation { lhs, rhs, .. } = &**equation else {
                unreachable!("ODE equation is always an equation");
            };
            let dep_ctx = SageCtx::Ode(dependent.as_str());
            let conditions = initial_conditions
                .iter()
                .map(|ic| {
                    format!(
                        "[{}, {}, {}]",
                        ic.derivative_order,
                        expr_to_sage(&ic.point),
                        expr_to_sage(&ic.value)
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            format!(
                "__localcas_ode__({}, {}, '{}', '{}', {}, [{}])",
                expr_to_sage_ctx(lhs, dep_ctx),
                expr_to_sage_ctx(rhs, dep_ctx),
                dependent,
                independent,
                order,
                conditions
            )
        }
        Expr::Pde {
            equation,
            dependent,
            independent,
            order,
            ..
        } => {
            let Expr::Equation { lhs, rhs, .. } = &**equation else {
                unreachable!("PDE equation is always an equation");
            };
            let pde_ctx = SageCtx::Pde(dependent.as_str());
            let variables = independent
                .iter()
                .map(|variable| format!("'{variable}'"))
                .collect::<Vec<_>>()
                .join(", ");
            format!(
                "__localcas_pde__({}, {}, '{}', [{}], {})",
                expr_to_sage_ctx(lhs, pde_ctx),
                expr_to_sage_ctx(rhs, pde_ctx),
                dependent,
                variables,
                order
            )
        }
        Expr::Transform {
            kind,
            expr,
            source,
            target,
            ..
        } => format!(
            "{}({}, '{}', '{}')",
            kind.helper_name(),
            expr_to_sage_ctx(expr, ctx),
            source,
            target
        ),
        Expr::Quantity { value, unit, .. } => format!(
            "__localcas_quantity__({}, {})",
            expr_to_sage_ctx(value, ctx),
            quoted_unit(unit)
        ),
        Expr::UnitQuantity { unit, .. } => {
            format!("__localcas_unit__({})", quoted_unit(unit))
        }
        Expr::Conversion { expr, target, .. } => {
            let target = match target {
                ConversionTarget::Units(unit) => quoted_unit(unit),
                ConversionTarget::Base => "'base'".to_string(),
            };
            format!(
                "__localcas_convert__({}, {})",
                expr_to_sage_ctx(expr, ctx),
                target
            )
        }
    }
}

fn quoted_unit(unit: &UnitExpr) -> String {
    let canonical = unit.canonical_string();
    let mut quoted = String::with_capacity(canonical.len() + 2);
    quoted.push('\'');
    for ch in canonical.chars() {
        match ch {
            '\\' => quoted.push_str("\\\\"),
            '\'' => quoted.push_str("\\'"),
            ch if ch.is_ascii_graphic() || ch == ' ' => quoted.push(ch),
            _ => {}
        }
    }
    quoted.push('\'');
    quoted
}

fn pde_ident_to_sage(name: &str, dependent: &str) -> String {
    if name == dependent {
        return pde_marker_name(dependent, None);
    }
    if let Some((base, suffix)) = split_pde_suffix_identifier(name) {
        if base == dependent {
            return pde_marker_name(dependent, Some(suffix));
        }
    }
    ident_to_sage(name)
}

fn binary_to_sage(op: BinaryOp, lhs: &Expr, rhs: &Expr, ctx: SageCtx<'_>) -> String {
    match op {
        BinaryOp::Add => format!(
            "{}+{}",
            maybe_paren(lhs, PREC_ADD, ctx),
            maybe_paren(rhs, PREC_ADD, ctx)
        ),
        BinaryOp::Sub => {
            let rhs_sage = if precedence(rhs) <= PREC_ADD {
                wrap(expr_to_sage_ctx(rhs, ctx))
            } else {
                expr_to_sage_ctx(rhs, ctx)
            };
            format!("{}-{}", maybe_paren(lhs, PREC_ADD, ctx), rhs_sage)
        }
        BinaryOp::Mul | BinaryOp::ImplicitMul => format!(
            "{}*{}",
            maybe_paren(lhs, PREC_MUL, ctx),
            maybe_paren(rhs, PREC_MUL, ctx)
        ),
        BinaryOp::Cross => format!(
            "__localcas_cross__({}, {})",
            expr_to_sage_ctx(lhs, ctx),
            expr_to_sage_ctx(rhs, ctx)
        ),
        BinaryOp::Div => {
            let rhs_sage = if precedence(rhs) <= PREC_MUL {
                wrap(expr_to_sage_ctx(rhs, ctx))
            } else {
                expr_to_sage_ctx(rhs, ctx)
            };
            format!("{}/{}", maybe_paren(lhs, PREC_MUL, ctx), rhs_sage)
        }
        BinaryOp::Pow => {
            let base = if precedence(lhs) < PREC_ATOM {
                wrap(expr_to_sage_ctx(lhs, ctx))
            } else {
                expr_to_sage_ctx(lhs, ctx)
            };
            let exponent = if precedence(rhs) < PREC_UNARY {
                wrap(expr_to_sage_ctx(rhs, ctx))
            } else {
                expr_to_sage_ctx(rhs, ctx)
            };
            format!("{base}**{exponent}")
        }
    }
}

fn maybe_paren(expr: &Expr, parent_prec: u8, ctx: SageCtx<'_>) -> String {
    let rendered = expr_to_sage_ctx(expr, ctx);
    if precedence(expr) < parent_prec {
        wrap(rendered)
    } else {
        rendered
    }
}

fn wrap(rendered: String) -> String {
    format!("({rendered})")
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

fn call_to_sage(name: &str, args: &[Expr], ctx: SageCtx<'_>) -> String {
    if ctx.ode_dep() == Some(name) {
        return ode_marker(0);
    }
    let join_args = |args: &[Expr]| -> String {
        args.iter()
            .map(|arg| expr_to_sage_ctx(arg, ctx))
            .collect::<Vec<_>>()
            .join(", ")
    };
    match name {
        "approx" => match args {
            [expr] => format!("N({})", expr_to_sage_ctx(expr, ctx)),
            [expr, digits] => format!(
                "N({}, digits={})",
                expr_to_sage_ctx(expr, ctx),
                expr_to_sage_ctx(digits, ctx)
            ),
            _ => format!("N({})", join_args(args)),
        },
        // System solves with an equation list lower to the validating worker
        // helper so malformed shapes/types get friendly diagnostics.
        "solve" if matches!(args.first(), Some(Expr::EquationList { .. })) => {
            format!("__localcas_solve_system__({})", join_args(args))
        }
        // One-argument friendly solve is session-aware (assigned names are
        // values, free symbols are inferred); validate it in the worker.
        "solve" if args.len() == 1 => {
            format!(
                "__localcas_solve_auto__({})",
                expr_to_sage_ctx(&args[0], ctx)
            )
        }
        // Two-argument single-equation solve validates that the second argument
        // is a single variable (not an assigned vector/matrix/list).
        "solve" if args.len() == 2 => {
            format!("__localcas_solve_one__({})", join_args(args))
        }
        "det" => format!("__localcas_det__({})", join_args(args)),
        "transpose" => format!("__localcas_transpose__({})", join_args(args)),
        "inverse" => format!("__localcas_inverse__({})", join_args(args)),
        "rank" => format!("__localcas_rank__({})", join_args(args)),
        "trace" => format!("__localcas_trace__({})", join_args(args)),
        "rref" => format!("__localcas_rref__({})", join_args(args)),
        "eigenvalues" => format!("__localcas_eigenvalues__({})", join_args(args)),
        "eigenvectors" => format!("__localcas_eigenvectors__({})", join_args(args)),
        "charpoly" => format!("__localcas_charpoly__({})", join_args(args)),
        "dot" => format!("__localcas_dot__({})", join_args(args)),
        "cross" => format!("__localcas_cross__({})", join_args(args)),
        "norm" => format!("__localcas_norm__({})", join_args(args)),
        "grad" => format!("__localcas_grad__({})", join_args(args)),
        "div" => format!("__localcas_div__({})", join_args(args)),
        "curl" => format!("__localcas_curl__({})", join_args(args)),
        "laplacian" => format!("__localcas_laplacian__({})", join_args(args)),
        "conjugate" | "conj" => format!("conjugate({})", join_args(args)),
        "real_part" | "re" => format!("real_part({})", join_args(args)),
        "imag_part" | "im" => format!("imag_part({})", join_args(args)),
        "arg" => format!("arg({})", join_args(args)),
        "polar" => format!("__localcas_polar__({})", join_args(args)),
        "rect" => format!("__localcas_rect__({})", join_args(args)),
        "binom" | "choose" => format!("binomial({})", join_args(args)),
        "factorial" => format!("factorial({})", join_args(args)),
        "perm" | "arrangements" | "falling_factorial" => {
            format!("falling_factorial({})", join_args(args))
        }
        "rising_factorial" => format!("rising_factorial({})", join_args(args)),
        "multinomial" => format!("__localcas_multinomial__({})", join_args(args)),
        "gamma" => format!("__localcas_gamma__({})", join_args(args)),
        "inspect" if args.len() == 1 => format!("__localcas_inspect__({})", join_args(args)),
        "steps" => {
            if let Some(Expr::Integral {
                integrand,
                var,
                lower,
                upper,
                ..
            }) = args.first()
            {
                let lower = lower
                    .as_deref()
                    .map(|expr| expr_to_sage_ctx(expr, ctx))
                    .unwrap_or_else(|| "None".to_string());
                let upper = upper
                    .as_deref()
                    .map(|expr| expr_to_sage_ctx(expr, ctx))
                    .unwrap_or_else(|| "None".to_string());
                format!(
                    "__localcas_integration_steps__({}, '{}', {}, {})",
                    expr_to_sage_ctx(integrand, ctx),
                    ident_to_sage(var),
                    lower,
                    upper
                )
            } else {
                format!("__localcas_integration_steps__({})", join_args(args))
            }
        }
        "normal" | "gaussian" => format!("__localcas_dist_normal__({})", join_args(args)),
        "normal_cdf" => format!("__localcas_dist_normal_cdf__({})", join_args(args)),
        "normal_mean" => format!("__localcas_dist_normal_mean__({})", join_args(args)),
        "normal_variance" => format!("__localcas_dist_normal_variance__({})", join_args(args)),
        "normal_stddev" => format!("__localcas_dist_normal_stddev__({})", join_args(args)),
        "binomial" => format!("__localcas_dist_binomial__({})", join_args(args)),
        "binomial_cdf" => format!("__localcas_dist_binomial_cdf__({})", join_args(args)),
        "binomial_mean" => format!("__localcas_dist_binomial_mean__({})", join_args(args)),
        "binomial_variance" => format!("__localcas_dist_binomial_variance__({})", join_args(args)),
        "binomial_stddev" => format!("__localcas_dist_binomial_stddev__({})", join_args(args)),
        "poisson" => format!("__localcas_dist_poisson__({})", join_args(args)),
        "poisson_cdf" => format!("__localcas_dist_poisson_cdf__({})", join_args(args)),
        "poisson_mean" => format!("__localcas_dist_poisson_mean__({})", join_args(args)),
        "poisson_variance" => format!("__localcas_dist_poisson_variance__({})", join_args(args)),
        "poisson_stddev" => format!("__localcas_dist_poisson_stddev__({})", join_args(args)),
        "exponential" => format!("__localcas_dist_exponential__({})", join_args(args)),
        "exponential_cdf" => format!("__localcas_dist_exponential_cdf__({})", join_args(args)),
        "exponential_mean" => format!("__localcas_dist_exponential_mean__({})", join_args(args)),
        "exponential_variance" => {
            format!(
                "__localcas_dist_exponential_variance__({})",
                join_args(args)
            )
        }
        "exponential_stddev" => {
            format!("__localcas_dist_exponential_stddev__({})", join_args(args))
        }
        "uniform" => format!("__localcas_dist_uniform__({})", join_args(args)),
        "uniform_cdf" => format!("__localcas_dist_uniform_cdf__({})", join_args(args)),
        "uniform_mean" => format!("__localcas_dist_uniform_mean__({})", join_args(args)),
        "uniform_variance" => format!("__localcas_dist_uniform_variance__({})", join_args(args)),
        "uniform_stddev" => format!("__localcas_dist_uniform_stddev__({})", join_args(args)),
        "geometric" => format!("__localcas_dist_geometric__({})", join_args(args)),
        "geometric_cdf" => format!("__localcas_dist_geometric_cdf__({})", join_args(args)),
        "geometric_mean" => format!("__localcas_dist_geometric_mean__({})", join_args(args)),
        "geometric_variance" => {
            format!("__localcas_dist_geometric_variance__({})", join_args(args))
        }
        "geometric_stddev" => format!("__localcas_dist_geometric_stddev__({})", join_args(args)),
        "mean" | "variance" | "stddev" => {
            format!("__localcas_stats_{name}__({})", join_args(args))
        }
        "boltzmann" | "fermi_dirac" | "bose_einstein" | "maxwell_boltzmann" | "partition" => {
            format!("__localcas_statmech_{name}__({})", join_args(args))
        }
        _ => {
            let mapped = match name {
                "ln" => "log",
                "asin" | "arcsin" => "arcsin",
                "acos" | "arccos" => "arccos",
                "atan" | "arctan" => "arctan",
                _ => name,
            };
            format!("{mapped}({})", join_args(args))
        }
    }
}

fn join_args(args: &[Expr], ctx: SageCtx<'_>) -> String {
    args.iter()
        .map(|arg| expr_to_sage_ctx(arg, ctx))
        .collect::<Vec<_>>()
        .join(", ")
}

fn ident_to_sage(name: &str) -> String {
    match name {
        "inf" | "infinity" => "oo".to_string(),
        "i" | "I" => "I".to_string(),
        "lambda" => "SR.symbol('lambda')".to_string(),
        _ => name.to_string(),
    }
}

#[cfg(test)]
#[path = "sage_tests.rs"]
mod tests;
