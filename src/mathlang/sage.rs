use crate::mathlang::ast::{BinaryOp, Expr, SumKind, UnaryOp};
use crate::mathlang::names::{pde_marker_name, split_pde_suffix_identifier};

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

pub fn expr_to_sage(expr: &Expr) -> String {
    expr_to_sage_ctx(expr, SageCtx::Plain)
}

fn ode_marker(order: u32) -> String {
    format!("__localcas_ode_y{order}__")
}

fn expr_to_sage_ctx(expr: &Expr, ctx: SageCtx<'_>) -> String {
    match expr {
        Expr::Number { value, .. } => value.clone(),
        Expr::Ident { name, .. } => match ctx {
            SageCtx::Ode(dep) if name == dep => ode_marker(0),
            SageCtx::Pde(dependent) => pde_ident_to_sage(name, dependent),
            _ => ident_to_sage(name),
        },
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
            format!(
                "plot({}, ({}, {}, {}))",
                expr_to_sage_ctx(expr, ctx),
                ident_to_sage(var),
                lower,
                upper
            )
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
    }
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
        Expr::Equation { .. } => 0,
        Expr::Number { .. }
        | Expr::Ident { .. }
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
        | Expr::Transform { .. } => PREC_ATOM,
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
        "inf" => "oo".to_string(),
        "i" | "I" => "I".to_string(),
        "lambda" => "SR.symbol('lambda')".to_string(),
        _ => name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mathlang::ast::{BinaryOp, Calculation, Expr};
    use crate::mathlang::diagnostics::Span;
    use crate::mathlang::parser::parse;

    fn sage(s: &str) -> String {
        match parse(s).unwrap() {
            Calculation::Expression(expr) => expr_to_sage(&expr),
            other => panic!("expected expression, got {other:?}"),
        }
    }

    #[test]
    fn sage_operators_precedence_and_constants() {
        assert_eq!(sage("2 * x"), "2*x");
        assert_eq!(sage("2x"), "2*x");
        assert_eq!(sage("x/(x+1)"), "x/(x+1)");
        assert_eq!(sage("(x+1)(x-1)"), "(x+1)*(x-1)");
        assert_eq!(sage("x/(x*2)"), "x/(x*2)");
        assert_eq!(sage("-(x + 1)"), "-(x+1)");
        assert_eq!(sage("(x + 1)^2"), "(x+1)**2");
        assert_eq!(sage("(1/x)^2"), "(1/x)**2");
        assert_eq!(sage("(x^2)^3"), "(x**2)**3");
        assert_eq!(sage("2^3^2"), "2**3**2");
        assert_eq!(sage("-x^2"), "-x**2");
        assert_eq!(sage("1 - (2 - 3)"), "1-(2-3)");
        assert_eq!(sage("pi + e + inf"), "pi+e+oo");
        assert_eq!(sage("lim x->-inf 1/x"), "limit(1/x, x=-oo)");
    }

    #[test]
    fn sage_function_mappings() {
        assert_eq!(sage("ln(x)"), "log(x)");
        assert_eq!(sage("log(x)"), "log(x)");
        assert_eq!(sage("asin(x)"), "arcsin(x)");
        assert_eq!(sage("arcsin(x)"), "arcsin(x)");
        assert_eq!(sage("acos(x)"), "arccos(x)");
        assert_eq!(sage("arccos(x)"), "arccos(x)");
        assert_eq!(sage("atan(x)"), "arctan(x)");
        assert_eq!(sage("arctan(x)"), "arctan(x)");
        assert_eq!(sage("approx(pi)"), "N(pi)");
        assert_eq!(sage("approx(pi, 10)"), "N(pi, digits=10)");
        assert_eq!(sage("solve(x^2 = 4)"), "__localcas_solve_auto__(x**2==4)");
        assert_eq!(
            sage("solve(x^2 = 4, x)"),
            "__localcas_solve_one__(x**2==4, x)"
        );
        assert_eq!(sage("simplify(x + x)"), "simplify(x+x)");
        assert_eq!(sage("factor(x^2 - 1)"), "factor(x**2-1)");
        assert_eq!(sage("expand((x+1)^2)"), "expand((x+1)**2)");
        assert_eq!(sage("sqrt(x + 1)"), "sqrt(x+1)");
        assert_eq!(sage("abs(x - 1)"), "abs(x-1)");
        assert_eq!(sage("f(x, y)"), "f(x, y)");
    }

    #[test]
    fn sage_calculus_and_constructs() {
        assert_eq!(sage("int x dx"), "integrate(x, x)");
        assert_eq!(sage("d/dθ sin(θ)"), "diff(sin(theta), theta)");
        assert_eq!(sage("sum 1/n^2, n=-inf..inf"), "sum(1/n**2, n, -oo, oo)");
        assert_eq!(sage("Σ 1/n^2, n=1..10"), "sum(1/n**2, n, 1, 10)");
        assert_eq!(sage("∏ 1/n^2, n=1..10"), "product(1/n**2, n, 1, 10)");
        assert_eq!(sage("plot(x^2, y=-1..2)"), "plot(x**2, (y, -1, 2))");
    }

    #[test]
    fn sage_lowering_targets_stay_within_shared_reserved_names() {
        use crate::mathlang::names::is_reserved_constant_name;

        for target in [
            "N",
            "diff",
            "integrate",
            "limit",
            "sum",
            "product",
            "solve",
            "simplify",
            "factor",
            "expand",
            "plot",
            "log",
            "arcsin",
            "arccos",
            "arctan",
            "var",
            "oo",
            "pi",
            "e",
            "vector",
            "dot",
            "cross",
            "norm",
            "grad",
            "div",
            "curl",
            "laplacian",
            "matrix",
            "SR",
            "Integer",
            "RealNumber",
            "det",
            "transpose",
            "inverse",
            "rank",
            "trace",
            "rref",
            "eigenvalues",
            "eigenvectors",
            "charpoly",
            "__localcas_det__",
            "__localcas_transpose__",
            "__localcas_inverse__",
            "__localcas_rank__",
            "__localcas_trace__",
            "__localcas_rref__",
            "__localcas_eigenvalues__",
            "__localcas_eigenvectors__",
            "__localcas_charpoly__",
            "__localcas_solve_system__",
            "__localcas_solve_one__",
            "__localcas_add__",
            "__localcas_sub__",
            "__localcas_dot__",
            "__localcas_cross__",
            "__localcas_norm__",
            "__localcas_grad__",
            "__localcas_div__",
            "__localcas_curl__",
            "__localcas_laplacian__",
            "__localcas_polar__",
            "__localcas_rect__",
            "__localcas_multinomial__",
            "__localcas_gamma__",
            "binomial",
            "factorial",
            "falling_factorial",
            "rising_factorial",
            "__localcas_nint__",
            "__localcas_find_root__",
            "__localcas_nsolve__",
            "__localcas_ode__",
            "__localcas_ode_y0__",
            "__localcas_ode_y1__",
            "__localcas_ode_y2__",
            "__localcas_pde__",
            "__localcas_laplace__",
            "__localcas_inverse_laplace__",
            "__localcas_fourier__",
            "__localcas_inverse_fourier__",
            "nint",
            "find_root",
            "nsolve",
            "ode",
            "pde",
            "laplace",
            "inverse_laplace",
            "fourier",
            "inverse_fourier",
        ] {
            assert!(
                is_reserved_constant_name(target),
                "lowering target `{target}` is missing from the reserved vocabulary"
            );
        }
    }

    #[test]
    fn sage_lowering_direct_ast_equation_and_plot_defaults() {
        assert_eq!(
            expr_to_sage(&Expr::Equation {
                lhs: Box::new(Expr::Ident {
                    name: "x".into(),
                    span: Span::new(0, 1),
                }),
                rhs: Box::new(Expr::Number {
                    value: "2".into(),
                    span: Span::new(2, 3),
                }),
                span: Span::new(0, 3),
            }),
            "x==2"
        );
        assert_eq!(
            expr_to_sage(&Expr::Binary {
                op: BinaryOp::Mul,
                lhs: Box::new(Expr::Number {
                    value: "2".into(),
                    span: Span::new(0, 1),
                }),
                rhs: Box::new(Expr::Ident {
                    name: "inf".into(),
                    span: Span::new(1, 4),
                }),
                span: Span::new(0, 4),
            }),
            "2*oo"
        );
    }

    #[test]
    fn sage_lowers_taylor_forms() {
        assert_eq!(sage("taylor(sin(x))"), "__localcas_taylor_auto__(sin(x))");
        assert_eq!(sage("taylor(ln(x), x=1)"), "(log(x)).taylor(x, 1, 3)");
        assert_eq!(sage("taylor(exp(x), x=0, 5)"), "(exp(x)).taylor(x, 0, 5)");
        assert_eq!(
            sage("taylor(sin(phi*x), x=0, 3)"),
            "(sin(phi*x)).taylor(x, 0, 3)"
        );
        assert_eq!(
            sage("taylor(sin(θ), θ=0, 2)"),
            "(sin(theta)).taylor(theta, 0, 2)"
        );
        assert_eq!(
            sage("taylor(sin(x), x=pi/2)"),
            "(sin(x)).taylor(x, pi/2, 3)"
        );
        assert_eq!(sage("taylor(sin(x), x=0, 0)"), "(sin(x)).taylor(x, 0, 0)");
        assert_eq!(
            sage("taylor(sin(x)) + 1"),
            "__localcas_taylor_auto__(sin(x))+1"
        );
        assert_eq!(
            sage("2*taylor(exp(x), x=0, 2)"),
            "2*(exp(x)).taylor(x, 0, 2)"
        );
    }

    #[test]
    fn sage_lowers_vector_literals_and_arithmetic() {
        assert_eq!(sage("[1,2,3]"), "vector([1, 2, 3])");
        assert_eq!(sage("[x, y, z]"), "vector([x, y, z])");
        assert_eq!(sage("[phi, 0, 1]"), "vector([phi, 0, 1])");
        assert_eq!(sage("[θ, 1]"), "vector([theta, 1])");
        assert_eq!(sage("[x+1, 2x, sin(x)]"), "vector([x+1, 2*x, sin(x)])");
        assert_eq!(
            sage("[1,2,3]*[1,2,3]"),
            "vector([1, 2, 3])*vector([1, 2, 3])"
        );
        assert_eq!(
            sage("[1,2,3]*[x,y,z]"),
            "vector([1, 2, 3])*vector([x, y, z])"
        );
        assert_eq!(sage("2*[1,2,3]"), "2*vector([1, 2, 3])");
        assert_eq!(sage("[1,2,3]*2"), "vector([1, 2, 3])*2");
        assert_eq!(sage("x*[1,2,3]"), "x*vector([1, 2, 3])");
        assert_eq!(sage("[1,2,3]*x"), "vector([1, 2, 3])*x");
        assert_eq!(
            sage("[1,2,3] + [4,5,6] - [1,0,0]"),
            "vector([1, 2, 3])+vector([4, 5, 6])-vector([1, 0, 0])"
        );
    }

    #[test]
    fn sage_lowers_cross_shortcut_and_vector_calculus_calls() {
        assert_eq!(
            sage("[1,2,3] x [1,2,3]"),
            "__localcas_cross__(vector([1, 2, 3]), vector([1, 2, 3]))"
        );
        assert_eq!(
            sage("[1,2,3]x[x,y,z]"),
            "__localcas_cross__(vector([1, 2, 3]), vector([x, y, z]))"
        );
        assert_eq!(
            sage("[1,2,3] × [1,2,3]"),
            "__localcas_cross__(vector([1, 2, 3]), vector([1, 2, 3]))"
        );
        assert_eq!(
            sage("[x,y,z] x [1,2,3] + [1,0,0]"),
            "__localcas_cross__(vector([x, y, z]), vector([1, 2, 3]))+vector([1, 0, 0])"
        );
        assert_eq!(
            sage("dot([1,2,3], [x,y,z])"),
            "__localcas_dot__(vector([1, 2, 3]), vector([x, y, z]))"
        );
        assert_eq!(
            sage("cross([x,y,z], [1,2,3])"),
            "__localcas_cross__(vector([x, y, z]), vector([1, 2, 3]))"
        );
        assert_eq!(
            sage("norm([1,2,3])"),
            "__localcas_norm__(vector([1, 2, 3]))"
        );
        assert_eq!(
            sage("grad(x^2*y + z^3, [x,y,z])"),
            "__localcas_grad__(x**2*y+z**3, vector([x, y, z]))"
        );
        assert_eq!(sage("grad(x^2)"), "__localcas_grad__(x**2)");
        assert_eq!(
            sage("div([x^2*y, y*z, z^2], [x,y,z])"),
            "__localcas_div__(vector([x**2*y, y*z, z**2]), vector([x, y, z]))"
        );
        assert_eq!(
            sage("curl([x^2*y, y*z, z^2], [x,y,z])"),
            "__localcas_curl__(vector([x**2*y, y*z, z**2]), vector([x, y, z]))"
        );
        assert_eq!(
            sage("laplacian(x^2*y + z^3, [x,y,z])"),
            "__localcas_laplacian__(x**2*y+z**3, vector([x, y, z]))"
        );
        assert_eq!(
            sage("laplacian(phi*x^2, [x])"),
            "__localcas_laplacian__(phi*x**2, vector([x]))"
        );
        assert_eq!(
            sage("norm([1,2,3] x [4,5,6])"),
            "__localcas_norm__(__localcas_cross__(vector([1, 2, 3]), vector([4, 5, 6])))"
        );
    }

    #[test]
    fn sage_lowers_matrix_literals_arithmetic_and_commands() {
        assert_eq!(sage("[[1,2],[3,4]]"), "matrix(SR, [[1, 2], [3, 4]])");
        assert_eq!(sage("[[x, y], [1, phi]]"), "matrix(SR, [[x, y], [1, phi]])");
        assert_eq!(
            sage("[[θ, 1], [0, π]]"),
            "matrix(SR, [[theta, 1], [0, pi]])"
        );
        assert_eq!(
            sage("[[x+1, 2x], [sin(x), 1/2]]"),
            "matrix(SR, [[x+1, 2*x], [sin(x), 1/2]])"
        );
        assert_eq!(
            sage("[[1,2],[3,4]]*[x,y]"),
            "matrix(SR, [[1, 2], [3, 4]])*vector([x, y])"
        );
        assert_eq!(
            sage("[[1,2],[3,4]]*[[1,2],[3,4]]"),
            "matrix(SR, [[1, 2], [3, 4]])*matrix(SR, [[1, 2], [3, 4]])"
        );
        assert_eq!(sage("2*[[1,2],[3,4]]"), "2*matrix(SR, [[1, 2], [3, 4]])");
        assert_eq!(sage("[[1,2],[3,4]]*2"), "matrix(SR, [[1, 2], [3, 4]])*2");
        assert_eq!(sage("x*[[1,2],[3,4]]"), "x*matrix(SR, [[1, 2], [3, 4]])");
        assert_eq!(sage("[[1,2],[3,4]]*x"), "matrix(SR, [[1, 2], [3, 4]])*x");
        assert_eq!(
            sage("[[1,2],[3,4]] + [[1,0],[0,1]]"),
            "matrix(SR, [[1, 2], [3, 4]])+matrix(SR, [[1, 0], [0, 1]])"
        );
        assert_eq!(
            sage("[[1,2],[3,4]] - [[1,0],[0,1]]"),
            "matrix(SR, [[1, 2], [3, 4]])-matrix(SR, [[1, 0], [0, 1]])"
        );
        assert_eq!(
            sage("[[1,2],[3,4]] + [1,2]"),
            "matrix(SR, [[1, 2], [3, 4]])+vector([1, 2])"
        );
        assert_eq!(
            sage("[1,2] + [[1,2],[3,4]]"),
            "vector([1, 2])+matrix(SR, [[1, 2], [3, 4]])"
        );
        assert_eq!(
            sage("[[1,2],[3,4]] - [1,2]"),
            "matrix(SR, [[1, 2], [3, 4]])-vector([1, 2])"
        );
        assert_eq!(
            sage("[1,2] - [[1,2],[3,4]]"),
            "vector([1, 2])-matrix(SR, [[1, 2], [3, 4]])"
        );
        assert_eq!(sage("M + [1,2]"), "M+vector([1, 2])");
        assert_eq!(sage("2*M + [1,2]"), "2*M+vector([1, 2])");
        assert_eq!(sage("(M) - [1,2]"), "M-vector([1, 2])");
        assert_eq!(
            sage("det([[1,2],[3,4]])"),
            "__localcas_det__(matrix(SR, [[1, 2], [3, 4]]))"
        );
        assert_eq!(
            sage("det([[1,2],[3,4]]) + 1"),
            "__localcas_det__(matrix(SR, [[1, 2], [3, 4]]))+1"
        );
        assert_eq!(
            sage("transpose([[1,2],[3,4]])"),
            "__localcas_transpose__(matrix(SR, [[1, 2], [3, 4]]))"
        );
        assert_eq!(
            sage("inverse([[1,2],[3,4]])"),
            "__localcas_inverse__(matrix(SR, [[1, 2], [3, 4]]))"
        );
        assert_eq!(
            sage("rank([[1,2],[3,4]])"),
            "__localcas_rank__(matrix(SR, [[1, 2], [3, 4]]))"
        );
        assert_eq!(
            sage("trace([[1,2],[3,4]])"),
            "__localcas_trace__(matrix(SR, [[1, 2], [3, 4]]))"
        );
        assert_eq!(
            sage("rref([[1,2],[3,4]])"),
            "__localcas_rref__(matrix(SR, [[1, 2], [3, 4]]))"
        );
        assert_eq!(
            sage("eigenvalues([[2,-1],[-1,2]])"),
            "__localcas_eigenvalues__(matrix(SR, [[2, -1], [-1, 2]]))"
        );
        assert_eq!(
            sage("eigenvectors([[2,-1],[-1,2]])"),
            "__localcas_eigenvectors__(matrix(SR, [[2, -1], [-1, 2]]))"
        );
        assert_eq!(
            sage("charpoly([[2,-1],[-1,2]])"),
            "__localcas_charpoly__(matrix(SR, [[2, -1], [-1, 2]]))"
        );
    }

    #[test]
    fn sage_lowers_solve_system_lists_and_preserves_existing_solve_forms() {
        assert_eq!(
            sage("solve([x+y=3, x-y=1], [x,y])"),
            "__localcas_solve_system__([x+y==3, x-y==1], vector([x, y]))"
        );
        assert_eq!(
            sage("solve([x+y=3, x-y=1])"),
            "__localcas_solve_system__([x+y==3, x-y==1])"
        );
        assert_eq!(
            sage("solve([x+y=phi, x-y=1], [x, y])"),
            "__localcas_solve_system__([x+y==phi, x-y==1], vector([x, y]))"
        );
        assert_eq!(sage("solve(x^2 = 4)"), "__localcas_solve_auto__(x**2==4)");
        assert_eq!(
            sage("solve(x^2 = 4, x)"),
            "__localcas_solve_one__(x**2==4, x)"
        );
        assert_eq!(
            sage("solve(x = 1, vars)"),
            "__localcas_solve_one__(x==1, vars)"
        );
    }

    #[test]
    fn sage_lowers_imaginary_unit_and_complex_helpers() {
        assert_eq!(sage("i"), "I");
        assert_eq!(sage("I"), "I");
        assert_eq!(sage("2i"), "2*I");
        assert_eq!(sage("i theta"), "I*theta");
        assert_eq!(sage("i^2"), "I**2");
        assert_eq!(sage("(1 + 2i) * (3 - i)"), "(1+2*I)*(3-I)");
        assert_eq!(sage("abs(3 + 4i)"), "abs(3+4*I)");
        assert_eq!(sage("exp(i*pi)"), "exp(I*pi)");
        assert_eq!(sage("exp(i*theta)"), "exp(I*theta)");
        assert_eq!(sage("exp(i*φ)"), "exp(I*phi)");
        assert_eq!(sage("arg(i)"), "arg(I)");
        assert_eq!(sage("arg(x + I)"), "arg(x+I)");
        assert_eq!(sage("conjugate(3 + 4i)"), "conjugate(3+4*I)");
        assert_eq!(sage("conj(3 + 4i)"), "conjugate(3+4*I)");
        assert_eq!(sage("re(z + 1)"), "real_part(z+1)");
        assert_eq!(sage("real_part(3 + 4i)"), "real_part(3+4*I)");
        assert_eq!(sage("im(3 + 4i)"), "imag_part(3+4*I)");
        assert_eq!(sage("imag_part(x)"), "imag_part(x)");
        assert_eq!(sage("j^2"), "j**2");
        assert_eq!(sage("i(theta)"), "I*theta");
        assert_eq!(sage("I(2)"), "I*2");
        assert_eq!(sage("i(x+1)"), "I*(x+1)");
        assert_eq!(sage("exp(i(theta))"), "exp(I*theta)");
        assert_eq!(sage("exp(i(omega*t))"), "exp(I*omega*t)");
    }

    #[test]
    fn sage_lowers_phasor_helpers_for_precedence() {
        assert_eq!(sage("polar(2, pi/3)"), "__localcas_polar__(2, pi/3)");
        assert_eq!(sage("polar(r, theta)"), "__localcas_polar__(r, theta)");
        assert_eq!(sage("rect(2, pi/3)"), "__localcas_rect__(2, pi/3)");
        assert_eq!(sage("rect(r, theta)"), "__localcas_rect__(r, theta)");
        assert_eq!(sage("polar(2, pi/3)^2"), "__localcas_polar__(2, pi/3)**2");
        assert_eq!(sage("rect(2, pi/3)^2"), "__localcas_rect__(2, pi/3)**2");
        assert_eq!(sage("1 / polar(2, pi/3)"), "1/__localcas_polar__(2, pi/3)");
        assert_eq!(sage("x / polar(2, pi/3)"), "x/__localcas_polar__(2, pi/3)");
        assert_eq!(sage("2 * rect(2, pi/3)"), "2*__localcas_rect__(2, pi/3)");
        assert_eq!(sage("-polar(2, pi/3)"), "-__localcas_polar__(2, pi/3)");
        assert_eq!(
            sage("polar(x + 1, theta)"),
            "__localcas_polar__(x+1, theta)"
        );
        assert_eq!(sage("polar(2, x + 1)"), "__localcas_polar__(2, x+1)");
        assert_eq!(sage("rect(x + 1, theta)"), "__localcas_rect__(x+1, theta)");
        assert_eq!(sage("polar(2, pi/3) + 1"), "__localcas_polar__(2, pi/3)+1");
        assert_eq!(sage("polar(2, pi/3) * x"), "__localcas_polar__(2, pi/3)*x");
        assert_eq!(sage("2 * polar(2, pi/3)"), "2*__localcas_polar__(2, pi/3)");
    }

    #[test]
    fn sage_lowers_numerical_methods() {
        assert_eq!(
            sage("nint(sin(x), x=0..pi)"),
            "__localcas_nint__(sin(x), 'x', 0, pi)"
        );
        assert_eq!(
            sage("nint(exp(-x^2), x=-inf..inf)"),
            "__localcas_nint__(exp(-x**2), 'x', -oo, oo)"
        );
        assert_eq!(
            sage("nint(sin(θ), θ=0..π)"),
            "__localcas_nint__(sin(theta), 'theta', 0, pi)"
        );
        assert_eq!(sage("nint x^2 0..4"), "__localcas_nint__(x**2, 'x', 0, 4)");
        assert_eq!(
            sage("nint sin(x) 0..pi"),
            "__localcas_nint__(sin(x), 'x', 0, pi)"
        );
        assert_eq!(
            sage("nint sin(θ) 0..π"),
            "__localcas_nint__(sin(theta), 'theta', 0, pi)"
        );
        assert_eq!(
            sage("nint exp(-x^2) -inf..inf"),
            "__localcas_nint__(exp(-x**2), 'x', -oo, oo)"
        );
        assert_eq!(
            sage("nint(sin(φ), φ=0..pi)"),
            "__localcas_nint__(sin(phi), 'phi', 0, pi)"
        );
        assert_eq!(sage("nint(x, x=0..1)"), "__localcas_nint__(x, 'x', 0, 1)");
        assert_eq!(sage("nint(x, t=0..2)"), "__localcas_nint__(x, 't', 0, 2)");
        assert_eq!(
            sage("find_root(x^2 - 4, t=0..3)"),
            "__localcas_find_root__(x**2-4, 't', 0, 3)"
        );
        assert_eq!(
            sage("nint(sin(x), x=0..pi/2)"),
            "__localcas_nint__(sin(x), 'x', 0, pi/2)"
        );
        assert_eq!(
            sage("nint(sin(x), x=-pi/2..pi/2)"),
            "__localcas_nint__(sin(x), 'x', -pi/2, pi/2)"
        );
        assert_eq!(
            sage("find_root(cos(x) = x, x=0..1)"),
            "__localcas_find_root__(cos(x)==x, 'x', 0, 1)"
        );
        assert_eq!(
            sage("find_root(x^2 - 4, x=0..3)"),
            "__localcas_find_root__(x**2-4, 'x', 0, 3)"
        );
        assert_eq!(
            sage("find_root(x^2 = 4, x=0..3)"),
            "__localcas_find_root__(x**2==4, 'x', 0, 3)"
        );
        assert_eq!(
            sage("find_root(cos(θ) = θ, θ=0..1)"),
            "__localcas_find_root__(cos(theta)==theta, 'theta', 0, 1)"
        );
        assert_eq!(
            sage("nsolve(cos(x) = x, x=0.7)"),
            "__localcas_nsolve__(cos(x)==x, 'x', 0.7)"
        );
        assert_eq!(
            sage("nsolve(x^2 = 4, x=2)"),
            "__localcas_nsolve__(x**2==4, 'x', 2)"
        );
        assert_eq!(
            sage("nsolve(cos(θ) = θ, θ=0.7)"),
            "__localcas_nsolve__(cos(theta)==theta, 'theta', 0.7)"
        );
        assert_eq!(
            sage("nsolve(cos(φ) = φ, φ=0.7)"),
            "__localcas_nsolve__(cos(phi)==phi, 'phi', 0.7)"
        );
        assert_eq!(
            sage("1 + nint(sin(x), x=0..pi)"),
            "1+__localcas_nint__(sin(x), 'x', 0, pi)"
        );
        assert_eq!(
            sage("2 * nint(sin(x), x=0..pi)"),
            "2*__localcas_nint__(sin(x), 'x', 0, pi)"
        );
        assert_eq!(
            sage("nint(sin(x), x=0..pi)^2"),
            "__localcas_nint__(sin(x), 'x', 0, pi)**2"
        );
        assert_eq!(
            sage("nsolve(cos(x) = x, x=0.7) + 0"),
            "__localcas_nsolve__(cos(x)==x, 'x', 0.7)+0"
        );
        assert_eq!(
            sage("nint((int sin(x) dx), x=0..pi)"),
            "__localcas_nint__(integrate(sin(x), x), 'x', 0, pi)"
        );
        assert_eq!(
            sage("find_root(taylor(x^2 - 4), x=0..3)"),
            "__localcas_find_root__(__localcas_taylor_auto__(x**2-4), 'x', 0, 3)"
        );
    }

    #[test]
    fn sage_lowers_ode_shorthand_and_explicit_forms() {
        for (input, expected) in [
            (
                "y' == k*y",
                "__localcas_ode__(__localcas_ode_y1__, k*__localcas_ode_y0__, 'y', 'x', 1, [])",
            ),
            (
                "y'(t) == -lambda*y(t)",
                "__localcas_ode__(__localcas_ode_y1__, -SR.symbol('lambda')*__localcas_ode_y0__, 'y', 't', 1, [])",
            ),
            (
                "y'' + omega^2 y == 0",
                "__localcas_ode__(__localcas_ode_y2__+omega**2*__localcas_ode_y0__, 0, 'y', 'x', 2, [])",
            ),
            (
                "y' == k*y, y(0) == 1",
                "__localcas_ode__(__localcas_ode_y1__, k*__localcas_ode_y0__, 'y', 'x', 1, [[0, 0, 1]])",
            ),
            (
                "y'' + omega^2 y == 0, y(0) == 1, y'(0) == 0",
                "__localcas_ode__(__localcas_ode_y2__+omega**2*__localcas_ode_y0__, 0, 'y', 'x', 2, [[0, 0, 1], [1, 0, 0]])",
            ),
            (
                "ode(y' = k*y, y, x)",
                "__localcas_ode__(__localcas_ode_y1__, k*__localcas_ode_y0__, 'y', 'x', 1, [])",
            ),
            (
                "ode(y' = k*y, y, x, y(0) = 1)",
                "__localcas_ode__(__localcas_ode_y1__, k*__localcas_ode_y0__, 'y', 'x', 1, [[0, 0, 1]])",
            ),
            (
                "ode(y' = k*y, y, t)",
                "__localcas_ode__(__localcas_ode_y1__, k*__localcas_ode_y0__, 'y', 't', 1, [])",
            ),
            (
                "y' == k*y, y(0) == y0",
                "__localcas_ode__(__localcas_ode_y1__, k*__localcas_ode_y0__, 'y', 'x', 1, [[0, 0, y0]])",
            ),
            (
                "y' == k*y, y(pi/2) == 1",
                "__localcas_ode__(__localcas_ode_y1__, k*__localcas_ode_y0__, 'y', 'x', 1, [[0, pi/2, 1]])",
            ),
            (
                "y' == phi y",
                "__localcas_ode__(__localcas_ode_y1__, phi*__localcas_ode_y0__, 'y', 'x', 1, [])",
            ),
            (
                "y'(τ) == -λ y(τ)",
                "__localcas_ode__(__localcas_ode_y1__, -SR.symbol('lambda')*__localcas_ode_y0__, 'y', 'tau', 1, [])",
            ),
        ] {
            assert_eq!(sage(input), expected, "{input}");
        }
    }

    #[test]
    fn sage_lowers_pde_suffix_shorthand_and_keeps_context() {
        for (input, expected) in [
            (
                "u_t + c*u_x == 0",
                "__localcas_pde__(__localcas_pde_u_t__+c*__localcas_pde_u_x__, 0, 'u', ['x', 't'], 1)",
            ),
            (
                "u_t == a*u_x",
                "__localcas_pde__(__localcas_pde_u_t__, a*__localcas_pde_u_x__, 'u', ['x', 't'], 1)",
            ),
            (
                "u_x + u_y == 0",
                "__localcas_pde__(__localcas_pde_u_x__+__localcas_pde_u_y__, 0, 'u', ['x', 'y'], 1)",
            ),
            (
                "u_t == 0",
                "__localcas_pde__(__localcas_pde_u_t__, 0, 'u', ['x', 't'], 1)",
            ),
            (
                "u_t + u == 0",
                "__localcas_pde__(__localcas_pde_u_t__+__localcas_pde_u__, 0, 'u', ['x', 't'], 1)",
            ),
            (
                "u_t == alpha*u_xx",
                "__localcas_pde__(__localcas_pde_u_t__, alpha*__localcas_pde_u_xx__, 'u', ['x', 't'], 2)",
            ),
            (
                "u_tt == c^2*u_xx",
                "__localcas_pde__(__localcas_pde_u_tt__, c**2*__localcas_pde_u_xx__, 'u', ['x', 't'], 2)",
            ),
            (
                "u_xx + u_yy == 0",
                "__localcas_pde__(__localcas_pde_u_xx__+__localcas_pde_u_yy__, 0, 'u', ['x', 'y'], 2)",
            ),
            (
                "φ_t + α*φ_x == 0",
                "__localcas_pde__(__localcas_pde_phi_t__+alpha*__localcas_pde_phi_x__, 0, 'phi', ['x', 't'], 1)",
            ),
            (
                "u_t == λ*u_x",
                "__localcas_pde__(__localcas_pde_u_t__, SR.symbol('lambda')*__localcas_pde_u_x__, 'u', ['x', 't'], 1)",
            ),
            (
                "u_t == x",
                "__localcas_pde__(__localcas_pde_u_t__, x, 'u', ['x', 't'], 1)",
            ),
            (
                "λ_t == 0",
                "__localcas_pde__(__localcas_pde_lambda_t__, 0, 'lambda', ['x', 't'], 1)",
            ),
        ] {
            assert_eq!(sage(input), expected, "{input}");
        }

        // Outside PDE equations underscore identifiers lower unchanged.
        assert_eq!(sage("u_t + c*u_x"), "u_t+c*u_x");
        assert_eq!(
            sage("solve(u_t = 0, x)"),
            "__localcas_solve_one__(u_t==0, x)"
        );
    }

    #[test]
    fn sage_lowers_transform_calls() {
        for (input, expected) in [
            ("laplace(1, t, s)", "__localcas_laplace__(1, 't', 's')"),
            (
                "laplace(exp(-a*t), t, s)",
                "__localcas_laplace__(exp(-a*t), 't', 's')",
            ),
            ("laplace(t^2, t, s)", "__localcas_laplace__(t**2, 't', 's')"),
            (
                "laplace(sin(omega*t), t, s)",
                "__localcas_laplace__(sin(omega*t), 't', 's')",
            ),
            (
                "inverse_laplace(1/(s + a), s, t)",
                "__localcas_inverse_laplace__(1/(s+a), 's', 't')",
            ),
            (
                "inverse_laplace(s/(s^2 + omega^2), s, t)",
                "__localcas_inverse_laplace__(s/(s**2+omega**2), 's', 't')",
            ),
            (
                "fourier(exp(-x^2), x, k)",
                "__localcas_fourier__(exp(-x**2), 'x', 'k')",
            ),
            (
                "inverse_fourier(sqrt(pi)*exp(-k^2/4), k, x)",
                "__localcas_inverse_fourier__(sqrt(pi)*exp(-k**2/4), 'k', 'x')",
            ),
            (
                "  laplace ( exp(-a*t) , t , s )  ",
                "__localcas_laplace__(exp(-a*t), 't', 's')",
            ),
            (
                "fourier(exp(-θ*x^2), x, ω)",
                "__localcas_fourier__(exp(-theta*x**2), 'x', 'omega')",
            ),
            (
                "inverse_fourier(exp(-σ^2/4), σ, κ)",
                "__localcas_inverse_fourier__(exp(-sigma**2/4), 'sigma', 'kappa')",
            ),
            (
                "1 + laplace(exp(-a*t), t, s)",
                "1+__localcas_laplace__(exp(-a*t), 't', 's')",
            ),
            (
                "2 * inverse_fourier(F, k, x)",
                "2*__localcas_inverse_fourier__(F, 'k', 'x')",
            ),
            (
                "inverse_laplace(laplace(exp(-a*t), t, s), s, t)",
                "__localcas_inverse_laplace__(__localcas_laplace__(exp(-a*t), 't', 's'), 's', 't')",
            ),
        ] {
            assert_eq!(sage(input), expected, "{input}");
        }
    }

    #[test]
    fn sage_lowers_combinatorics_and_factorial_forms() {
        for (input, expected) in [
            ("binom(n,k)", "binomial(n, k)"),
            ("choose(n, k)", "binomial(n, k)"),
            ("(n;k)", "binomial(n, k)"),
            ("(5; 2 + 1)", "binomial(5, 2+1)"),
            ("binom(-1/2,k)", "binomial(-1/2, k)"),
            ("choose(n + 1, k - 1)", "binomial(n+1, k-1)"),
            ("factorial(n)", "factorial(n)"),
            ("n!", "factorial(n)"),
            ("n !", "factorial(n)"),
            ("(n+1)!", "factorial(n+1)"),
            ("(n + 1)!", "factorial(n+1)"),
            ("(-n)!", "factorial(-n)"),
            ("(n!)!", "factorial(factorial(n))"),
            ("n!^2", "factorial(n)**2"),
            ("2n!", "2*factorial(n)"),
            ("-n!", "-factorial(n)"),
            ("perm(5,2)", "falling_factorial(5, 2)"),
            ("arrangements(5,2)", "falling_factorial(5, 2)"),
            ("falling_factorial(5,2)", "falling_factorial(5, 2)"),
            ("rising_factorial(5,2)", "rising_factorial(5, 2)"),
            ("multinomial(3,1,2)", "__localcas_multinomial__(3, 1, 2)"),
            ("gamma(5)", "__localcas_gamma__(5)"),
            ("gamma(1/2)", "__localcas_gamma__(1/2)"),
            ("1 + 2*binom(5,2)", "1+2*binomial(5, 2)"),
            ("gamma*x", "gamma*x"),
        ] {
            assert_eq!(sage(input), expected, "{input}");
        }
        for (input, expected) in [("a = 5!", "factorial(5)"), ("a = (5; 2)", "binomial(5, 2)")] {
            let Calculation::Assignment { value, .. } = parse(input).unwrap() else {
                panic!("{input}: expected assignment");
            };
            assert_eq!(expr_to_sage(&value), expected, "{input}");
        }
    }
}
