use crate::mathlang::ast::{BinaryOp, Expr, SumKind, UnaryOp};

const PREC_ADD: u8 = 1;
const PREC_MUL: u8 = 2;
const PREC_UNARY: u8 = 3;
const PREC_POW: u8 = 4;
const PREC_ATOM: u8 = 5;

pub fn expr_to_sage(expr: &Expr) -> String {
    match expr {
        Expr::Number { value, .. } => value.clone(),
        Expr::Ident { name, .. } => ident_to_sage(name),
        Expr::Unary { op, expr, .. } => {
            let inner = maybe_paren(expr, PREC_UNARY);
            match op {
                UnaryOp::Neg => format!("-{inner}"),
                UnaryOp::Pos => format!("+{inner}"),
            }
        }
        Expr::Binary { op, lhs, rhs, .. } => binary_to_sage(*op, lhs, rhs),
        Expr::Call { name, args, .. } => call_to_sage(name, args),
        Expr::Equation { lhs, rhs, .. } => {
            format!("{}=={}", expr_to_sage(lhs), expr_to_sage(rhs))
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
                expr_to_sage(integrand),
                ident_to_sage(var),
                expr_to_sage(lower),
                expr_to_sage(upper)
            ),
            _ => format!(
                "integrate({}, {})",
                expr_to_sage(integrand),
                ident_to_sage(var)
            ),
        },
        Expr::Derivative { var, expr, .. } => {
            format!("diff({}, {})", expr_to_sage(expr), ident_to_sage(var))
        }
        Expr::Limit {
            var, target, expr, ..
        } => format!(
            "limit({}, {}={})",
            expr_to_sage(expr),
            ident_to_sage(var),
            expr_to_sage(target)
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
                expr_to_sage(expr),
                ident_to_sage(var),
                expr_to_sage(lower),
                expr_to_sage(upper)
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
                .map(expr_to_sage)
                .unwrap_or_else(|| "-5".to_string());
            let upper = upper
                .as_deref()
                .map(expr_to_sage)
                .unwrap_or_else(|| "5".to_string());
            format!(
                "plot({}, ({}, {}, {}))",
                expr_to_sage(expr),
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
            None => format!("__localcas_taylor_auto__({})", expr_to_sage(expr)),
            Some(var) => {
                let point = point
                    .as_deref()
                    .map(expr_to_sage)
                    .unwrap_or_else(|| "0".to_string());
                format!(
                    "({}).taylor({}, {}, {})",
                    expr_to_sage(expr),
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
            expr_to_sage(expr),
            var,
            expr_to_sage(lower),
            expr_to_sage(upper)
        ),
        Expr::FindRoot {
            expr,
            var,
            lower,
            upper,
            ..
        } => format!(
            "__localcas_find_root__({}, '{}', {}, {})",
            expr_to_sage(expr),
            var,
            expr_to_sage(lower),
            expr_to_sage(upper)
        ),
        Expr::NSolve {
            equation,
            var,
            guess,
            ..
        } => format!(
            "__localcas_nsolve__({}, '{}', {})",
            expr_to_sage(equation),
            var,
            expr_to_sage(guess)
        ),
        Expr::Vector { items, .. } => format!("vector([{}])", join_args(items)),
        Expr::Matrix { rows, .. } => {
            let rendered_rows = rows
                .iter()
                .map(|row| format!("[{}]", join_args(row)))
                .collect::<Vec<_>>()
                .join(", ");
            format!("matrix(SR, [{rendered_rows}])")
        }
        Expr::EquationList { equations, .. } => format!("[{}]", join_args(equations)),
    }
}

fn binary_to_sage(op: BinaryOp, lhs: &Expr, rhs: &Expr) -> String {
    match op {
        BinaryOp::Add => format!(
            "{}+{}",
            maybe_paren(lhs, PREC_ADD),
            maybe_paren(rhs, PREC_ADD)
        ),
        BinaryOp::Sub => {
            let rhs_sage = if precedence(rhs) <= PREC_ADD {
                wrap(expr_to_sage(rhs))
            } else {
                expr_to_sage(rhs)
            };
            format!("{}-{}", maybe_paren(lhs, PREC_ADD), rhs_sage)
        }
        BinaryOp::Mul | BinaryOp::ImplicitMul => format!(
            "{}*{}",
            maybe_paren(lhs, PREC_MUL),
            maybe_paren(rhs, PREC_MUL)
        ),
        BinaryOp::Cross => format!(
            "__localcas_cross__({}, {})",
            expr_to_sage(lhs),
            expr_to_sage(rhs)
        ),
        BinaryOp::Div => {
            let rhs_sage = if precedence(rhs) <= PREC_MUL {
                wrap(expr_to_sage(rhs))
            } else {
                expr_to_sage(rhs)
            };
            format!("{}/{}", maybe_paren(lhs, PREC_MUL), rhs_sage)
        }
        BinaryOp::Pow => {
            let base = if precedence(lhs) < PREC_ATOM {
                wrap(expr_to_sage(lhs))
            } else {
                expr_to_sage(lhs)
            };
            let exponent = if precedence(rhs) < PREC_UNARY {
                wrap(expr_to_sage(rhs))
            } else {
                expr_to_sage(rhs)
            };
            format!("{base}**{exponent}")
        }
    }
}

fn maybe_paren(expr: &Expr, parent_prec: u8) -> String {
    let rendered = expr_to_sage(expr);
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
        | Expr::EquationList { .. } => PREC_ATOM,
    }
}

fn call_to_sage(name: &str, args: &[Expr]) -> String {
    match name {
        "approx" => match args {
            [expr] => format!("N({})", expr_to_sage(expr)),
            [expr, digits] => format!("N({}, digits={})", expr_to_sage(expr), expr_to_sage(digits)),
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
            format!("__localcas_solve_auto__({})", expr_to_sage(&args[0]))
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

fn join_args(args: &[Expr]) -> String {
    args.iter().map(expr_to_sage).collect::<Vec<_>>().join(", ")
}

fn ident_to_sage(name: &str) -> String {
    match name {
        "inf" => "oo".to_string(),
        "i" | "I" => "I".to_string(),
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
            "__localcas_nint__",
            "__localcas_find_root__",
            "__localcas_nsolve__",
            "nint",
            "find_root",
            "nsolve",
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
}
