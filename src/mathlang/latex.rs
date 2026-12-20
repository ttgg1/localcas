use crate::mathlang::ast::{BinaryOp, Calculation, Expr, SumKind, UnaryOp};
use crate::mathlang::names::{split_pde_suffix_identifier, PDE_VARIABLES};

const PREC_ADD: u8 = 1;
const PREC_MUL: u8 = 2;
const PREC_UNARY: u8 = 3;
const PREC_POW: u8 = 4;
const PREC_ATOM: u8 = 5;

#[derive(Clone, Copy)]
enum LatexCtx<'a> {
    Plain,
    Ode(&'a str),
    Pde(&'a str),
}

impl<'a> LatexCtx<'a> {
    fn ode_dep(self) -> Option<&'a str> {
        match self {
            LatexCtx::Ode(dep) => Some(dep),
            _ => None,
        }
    }

    fn pde_dep(self) -> Option<&'a str> {
        match self {
            LatexCtx::Pde(dep) => Some(dep),
            _ => None,
        }
    }
}

pub fn calculation_to_latex(calc: &Calculation) -> Option<String> {
    match calc {
        Calculation::Expression(expr) => Some(expr_to_latex(expr)),
        Calculation::Assignment { name, value, .. } => Some(format!(
            "{} = {}",
            ident_to_latex(name),
            expr_to_latex(value)
        )),
        Calculation::ConstantDeclaration { name, .. } => {
            Some(format!("{} = \\mathrm{{const}}", ident_to_latex(name)))
        }
        Calculation::RawSage { .. } => None,
    }
}

pub fn expr_to_latex(expr: &Expr) -> String {
    expr_to_latex_ctx(expr, LatexCtx::Plain)
}

fn expr_to_latex_ctx(expr: &Expr, ctx: LatexCtx<'_>) -> String {
    match expr {
        Expr::Number { value, .. } => value.clone(),
        Expr::Ident { name, .. } => match ctx.pde_dep() {
            Some(dependent) => pde_ident_to_latex(name, dependent),
            None => ident_to_latex(name),
        },
        Expr::Unary { op, expr, .. } => {
            let inner = maybe_paren(expr, PREC_UNARY, ctx);
            match op {
                UnaryOp::Neg => format!("-{inner}"),
                UnaryOp::Pos => format!("+{inner}"),
            }
        }
        Expr::Binary { op, lhs, rhs, .. } => binary_to_latex(*op, lhs, rhs, ctx),
        Expr::Call { name, args, .. } => call_to_latex(name, args, ctx),
        Expr::Factorial { expr, .. } => factorial_to_latex(expr, ctx),
        Expr::Equation { lhs, rhs, .. } => {
            format!(
                "{} = {}",
                expr_to_latex_ctx(lhs, ctx),
                expr_to_latex_ctx(rhs, ctx)
            )
        }
        Expr::Integral {
            integrand,
            var,
            lower,
            upper,
            ..
        } => {
            let bounds = match (lower, upper) {
                (Some(lower), Some(upper)) => {
                    format!(
                        "_{{{}}}^{{{}}}",
                        expr_to_latex_ctx(lower, ctx),
                        expr_to_latex_ctx(upper, ctx)
                    )
                }
                (Some(lower), None) => format!("_{{{}}}", expr_to_latex_ctx(lower, ctx)),
                (None, Some(upper)) => format!("^{{{}}}", expr_to_latex_ctx(upper, ctx)),
                (None, None) => String::new(),
            };
            format!(
                "\\int{bounds} {}\\,d{}",
                expr_to_latex_ctx(integrand, ctx),
                ident_to_latex(var)
            )
        }
        Expr::Derivative { var, expr, .. } => format!(
            "\\frac{{d}}{{d{}}}\\left({}\\right)",
            ident_to_latex(var),
            expr_to_latex_ctx(expr, ctx)
        ),
        Expr::Limit {
            var, target, expr, ..
        } => format!(
            "\\lim_{{{} \\to {}}} {}",
            ident_to_latex(var),
            expr_to_latex_ctx(target, ctx),
            expr_to_latex_ctx(expr, ctx)
        ),
        Expr::SumProduct {
            kind,
            expr,
            var,
            lower,
            upper,
            ..
        } => {
            let cmd = match kind {
                SumKind::Sum => "\\sum",
                SumKind::Product => "\\prod",
            };
            format!(
                "{cmd}_{{{}={}}}^{{{}}} {}",
                ident_to_latex(var),
                expr_to_latex_ctx(lower, ctx),
                expr_to_latex_ctx(upper, ctx),
                expr_to_latex_ctx(expr, ctx)
            )
        }
        Expr::Plot {
            expr,
            var,
            lower,
            upper,
            ..
        } => {
            let range = match (lower, upper) {
                (Some(lower), Some(upper)) => format!(
                    ",\\ {} = {} \\ldots {}",
                    ident_to_latex(var),
                    expr_to_latex_ctx(lower, ctx),
                    expr_to_latex_ctx(upper, ctx)
                ),
                _ => String::new(),
            };
            format!(
                "\\operatorname{{plot}}\\left({}{}\\right)",
                expr_to_latex_ctx(expr, ctx),
                range
            )
        }
        Expr::Taylor {
            expr,
            var,
            point,
            order,
            ..
        } => {
            let mut args = vec![expr_to_latex_ctx(expr, ctx)];
            if let Some(var) = var {
                let point_tex = point
                    .as_deref()
                    .map(|point| expr_to_latex_ctx(point, ctx))
                    .unwrap_or_else(|| "0".to_string());
                args.push(format!("{} = {}", ident_to_latex(var), point_tex));
                if let Some(order) = order {
                    args.push(order.to_string());
                }
            }
            format!(
                "\\operatorname{{taylor}}\\left({}\\right)",
                args.join(",\\ ")
            )
        }
        Expr::NInt {
            expr,
            var,
            lower,
            upper,
            ..
        } => format!(
            "\\operatorname{{nint}}\\left({},\\ {} = {} \\ldots {}\\right)",
            expr_to_latex_ctx(expr, ctx),
            ident_to_latex(var),
            expr_to_latex_ctx(lower, ctx),
            expr_to_latex_ctx(upper, ctx)
        ),
        Expr::FindRoot {
            expr,
            var,
            lower,
            upper,
            ..
        } => format!(
            "\\operatorname{{find\\_root}}\\left({},\\ {} = {} \\ldots {}\\right)",
            expr_to_latex_ctx(expr, ctx),
            ident_to_latex(var),
            expr_to_latex_ctx(lower, ctx),
            expr_to_latex_ctx(upper, ctx)
        ),
        Expr::NSolve {
            equation,
            var,
            guess,
            ..
        } => format!(
            "\\operatorname{{nsolve}}\\left({},\\ {} = {}\\right)",
            expr_to_latex_ctx(equation, ctx),
            ident_to_latex(var),
            expr_to_latex_ctx(guess, ctx)
        ),
        Expr::Vector { items, .. } => {
            let entries = items
                .iter()
                .map(|item| expr_to_latex_ctx(item, ctx))
                .collect::<Vec<_>>()
                .join(" \\\\ ");
            format!("\\begin{{pmatrix}} {entries} \\end{{pmatrix}}")
        }
        Expr::Matrix { rows, .. } => {
            let entries = rows
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|entry| expr_to_latex_ctx(entry, ctx))
                        .collect::<Vec<_>>()
                        .join(" & ")
                })
                .collect::<Vec<_>>()
                .join(" \\\\ ");
            format!("\\begin{{pmatrix}} {entries} \\end{{pmatrix}}")
        }
        Expr::EquationList { equations, .. } => {
            let entries = equations
                .iter()
                .map(|equation| expr_to_latex_ctx(equation, ctx))
                .collect::<Vec<_>>()
                .join(",\\ ");
            format!("\\left[{entries}\\right]")
        }
        Expr::Prime {
            name, order, arg, ..
        } => {
            let name = ident_to_latex(name);
            let primes = "'".repeat(*order as usize);
            match arg {
                Some(arg) => format!(
                    "{name}{primes}\\left({}\\right)",
                    expr_to_latex_ctx(arg, ctx)
                ),
                None => format!("{name}{primes}"),
            }
        }
        Expr::Ode {
            equation,
            dependent,
            initial_conditions,
            ..
        } => {
            let Expr::Equation { lhs, rhs, .. } = &**equation else {
                unreachable!("ODE equation is always an equation");
            };
            let dep_ctx = LatexCtx::Ode(dependent.as_str());
            let mut parts = vec![format!(
                "{} = {}",
                expr_to_latex_ctx(lhs, dep_ctx),
                expr_to_latex_ctx(rhs, dep_ctx)
            )];
            for ic in initial_conditions {
                let primes = "'".repeat(ic.derivative_order as usize);
                parts.push(format!(
                    "{}{}\\left({}\\right) = {}",
                    ident_to_latex(dependent),
                    primes,
                    expr_to_latex_ctx(&ic.point, dep_ctx),
                    expr_to_latex_ctx(&ic.value, dep_ctx)
                ));
            }
            parts.join(",\\ ")
        }
        Expr::Pde {
            equation,
            dependent,
            ..
        } => {
            let Expr::Equation { lhs, rhs, .. } = &**equation else {
                unreachable!("PDE equation is always an equation");
            };
            let pde_ctx = LatexCtx::Pde(dependent.as_str());
            format!(
                "{} = {}",
                expr_to_latex_ctx(lhs, pde_ctx),
                expr_to_latex_ctx(rhs, pde_ctx)
            )
        }
        Expr::Transform {
            kind,
            expr,
            source,
            target,
            ..
        } => {
            let rendered = expr_to_latex_ctx(expr, ctx);
            let from = ident_to_latex(source);
            let to = ident_to_latex(target);
            match kind {
                crate::mathlang::ast::TransformKind::Laplace => {
                    format!("\\mathcal{{L}}_{{{from} \\to {to}}}\\left\\{{{rendered}\\right\\}}")
                }
                crate::mathlang::ast::TransformKind::InverseLaplace => {
                    format!(
                        "\\mathcal{{L}}^{{-1}}_{{{from} \\to {to}}}\\left\\{{{rendered}\\right\\}}"
                    )
                }
                crate::mathlang::ast::TransformKind::Fourier => {
                    format!("\\widehat{{{rendered}}}_{{{from} \\to {to}}}")
                }
                crate::mathlang::ast::TransformKind::InverseFourier => {
                    format!("\\widehat{{{rendered}}}^{{-1}}_{{{from} \\to {to}}}")
                }
            }
        }
    }
}

fn pde_ident_to_latex(name: &str, dependent: &str) -> String {
    if let Some((base, suffix)) = split_pde_suffix_identifier(name) {
        if base == dependent {
            return pde_partial_to_latex(base, suffix);
        }
    }
    ident_to_latex(name)
}

fn pde_partial_to_latex(base: &str, suffix: &str) -> String {
    let order = suffix.chars().count();
    let base_tex = ident_to_latex(base);
    let numerator = if order == 1 {
        format!("\\partial {base_tex}")
    } else {
        format!("\\partial^{{{order}}} {base_tex}")
    };
    let mut denominators = Vec::new();
    for variable in PDE_VARIABLES {
        let letter = variable.chars().next().expect("PDE variable is one char");
        let count = suffix.chars().filter(|ch| *ch == letter).count();
        if count == 0 {
            continue;
        }
        if count == 1 {
            denominators.push(format!("\\partial {variable}"));
        } else {
            denominators.push(format!("\\partial {variable}^{{{count}}}"));
        }
    }
    format!("\\frac{{{numerator}}}{{{}}}", denominators.join(" "))
}

fn binary_to_latex(op: BinaryOp, lhs: &Expr, rhs: &Expr, ctx: LatexCtx<'_>) -> String {
    match op {
        BinaryOp::Add => format!(
            "{} + {}",
            maybe_paren(lhs, PREC_ADD, ctx),
            maybe_paren(rhs, PREC_ADD, ctx)
        ),
        BinaryOp::Sub => {
            let rhs_tex = if precedence(rhs) <= PREC_ADD {
                wrap(expr_to_latex_ctx(rhs, ctx))
            } else {
                expr_to_latex_ctx(rhs, ctx)
            };
            format!("{} - {}", maybe_paren(lhs, PREC_ADD, ctx), rhs_tex)
        }
        BinaryOp::Mul => format!(
            "{} \\cdot {}",
            maybe_paren(lhs, PREC_MUL, ctx),
            maybe_paren(rhs, PREC_MUL, ctx)
        ),
        BinaryOp::ImplicitMul => {
            let separator = if is_imaginary_unit_ident(lhs) || is_imaginary_unit_ident(rhs) {
                ""
            } else {
                " "
            };
            format!(
                "{}{}{}",
                maybe_paren(lhs, PREC_MUL, ctx),
                separator,
                maybe_paren(rhs, PREC_MUL, ctx)
            )
        }
        BinaryOp::Cross => format!(
            "{} \\times {}",
            maybe_paren(lhs, PREC_MUL, ctx),
            maybe_paren(rhs, PREC_MUL, ctx)
        ),
        BinaryOp::Div => format!(
            "\\frac{{{}}}{{{}}}",
            expr_to_latex_ctx(lhs, ctx),
            expr_to_latex_ctx(rhs, ctx)
        ),
        BinaryOp::Pow => {
            let base = if precedence(lhs) < PREC_ATOM {
                wrap(expr_to_latex_ctx(lhs, ctx))
            } else {
                expr_to_latex_ctx(lhs, ctx)
            };
            format!("{}^{{{}}}", base, expr_to_latex_ctx(rhs, ctx))
        }
    }
}

fn maybe_paren(expr: &Expr, parent_prec: u8, ctx: LatexCtx<'_>) -> String {
    let rendered = expr_to_latex_ctx(expr, ctx);
    if precedence(expr) < parent_prec {
        wrap(rendered)
    } else {
        rendered
    }
}

fn is_imaginary_unit_ident(expr: &Expr) -> bool {
    matches!(expr, Expr::Ident { name, .. } if name == "i" || name == "I")
}

fn wrap(rendered: String) -> String {
    format!("\\left({rendered}\\right)")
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

fn call_to_latex(name: &str, args: &[Expr], ctx: LatexCtx<'_>) -> String {
    if ctx.ode_dep() == Some(name) {
        let rendered_args = args
            .iter()
            .map(|arg| expr_to_latex_ctx(arg, ctx))
            .collect::<Vec<_>>()
            .join(",\\ ");
        return format!("{}\\left({rendered_args}\\right)", ident_to_latex(name));
    }
    let joined_args = || {
        args.iter()
            .map(|arg| expr_to_latex_ctx(arg, ctx))
            .collect::<Vec<_>>()
            .join(",\\ ")
    };
    match name {
        "sqrt" if args.len() == 1 => {
            format!("\\sqrt{{{}}}", expr_to_latex_ctx(&args[0], ctx))
        }
        "abs" if args.len() == 1 => {
            format!("\\left|{}\\right|", expr_to_latex_ctx(&args[0], ctx))
        }
        "binom" | "choose" if args.len() == 2 => format!(
            "\\binom{{{}}}{{{}}}",
            binomial_arg_to_latex(&args[0], ctx),
            binomial_arg_to_latex(&args[1], ctx)
        ),
        "factorial" if args.len() == 1 => factorial_to_latex(&args[0], ctx),
        _ => match function_command(name) {
            Some(command) => format!("{command}\\left({}\\right)", joined_args()),
            None => format!("\\operatorname{{{}}}\\left({}\\right)", name, joined_args()),
        },
    }
}

fn factorial_to_latex(operand: &Expr, ctx: LatexCtx<'_>) -> String {
    let nested_factorial = matches!(operand, Expr::Factorial { .. })
        || matches!(
            operand,
            Expr::Call { name, .. } if name == "factorial"
        );
    if nested_factorial {
        return format!("{}!", wrap(expr_to_latex_ctx(operand, ctx)));
    }
    format!("{}!", maybe_paren(operand, PREC_ATOM, ctx))
}

fn binomial_arg_to_latex(expr: &Expr, ctx: LatexCtx<'_>) -> String {
    // Pinned preview wants `\binom{-\frac{1}{2}}{k}` for negative rational
    // binomial arguments; generic division would render `\frac{-1}{2}`, so
    // hoist a leading unary minus in the numerator.
    if let Expr::Binary {
        op: BinaryOp::Div,
        lhs,
        rhs,
        ..
    } = expr
    {
        if let Expr::Unary {
            op: UnaryOp::Neg,
            expr: numerator,
            ..
        } = &**lhs
        {
            return format!(
                "-\\frac{{{}}}{{{}}}",
                expr_to_latex_ctx(numerator, ctx),
                expr_to_latex_ctx(rhs, ctx)
            );
        }
    }
    expr_to_latex_ctx(expr, ctx)
}

fn function_command(name: &str) -> Option<&'static str> {
    match name {
        "sin" => Some("\\sin"),
        "cos" => Some("\\cos"),
        "tan" => Some("\\tan"),
        "cot" => Some("\\cot"),
        "sec" => Some("\\sec"),
        "csc" => Some("\\csc"),
        "sinh" => Some("\\sinh"),
        "cosh" => Some("\\cosh"),
        "tanh" => Some("\\tanh"),
        "coth" => Some("\\coth"),
        "asin" | "arcsin" => Some("\\arcsin"),
        "acos" | "arccos" => Some("\\arccos"),
        "atan" | "arctan" => Some("\\arctan"),
        "ln" => Some("\\ln"),
        "log" => Some("\\log"),
        "exp" => Some("\\exp"),
        _ => None,
    }
}

fn ident_to_latex(name: &str) -> String {
    if let Some((base, subscript)) = name.split_once('_') {
        let base_tex = symbol_command(base).map_or_else(|| base.to_string(), str::to_string);
        let sub_tex =
            symbol_command(subscript).map_or_else(|| subscript.to_string(), str::to_string);
        format!("{base_tex}_{{{sub_tex}}}")
    } else {
        symbol_command(name).map_or_else(|| name.to_string(), str::to_string)
    }
}

fn symbol_command(name: &str) -> Option<&'static str> {
    match name {
        "alpha" => Some("\\alpha"),
        "beta" => Some("\\beta"),
        "gamma" => Some("\\gamma"),
        "delta" => Some("\\delta"),
        "epsilon" => Some("\\epsilon"),
        "zeta" => Some("\\zeta"),
        "eta" => Some("\\eta"),
        "theta" => Some("\\theta"),
        "iota" => Some("\\iota"),
        "kappa" => Some("\\kappa"),
        "lambda" => Some("\\lambda"),
        "mu" => Some("\\mu"),
        "nu" => Some("\\nu"),
        "xi" => Some("\\xi"),
        "omicron" => Some("\\omicron"),
        "pi" => Some("\\pi"),
        "rho" => Some("\\rho"),
        "sigma" => Some("\\sigma"),
        "tau" => Some("\\tau"),
        "upsilon" => Some("\\upsilon"),
        "phi" => Some("\\phi"),
        "chi" => Some("\\chi"),
        "psi" => Some("\\psi"),
        "omega" => Some("\\omega"),
        "inf" => Some("\\infty"),
        "i" | "I" => Some("\\mathrm{i}"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mathlang::parser::parse;

    fn tex(s: &str) -> String {
        calculation_to_latex(&parse(s).unwrap()).unwrap()
    }

    #[test]
    fn latex_acceptance_examples() {
        assert_eq!(
            tex("int x^2 sin(x) dx"),
            r"\int x^{2} \sin\left(x\right)\,dx"
        );
        assert_eq!(
            tex("int x^2 sin(x) dx, x=0..pi"),
            r"\int_{0}^{\pi} x^{2} \sin\left(x\right)\,dx"
        );
        assert_eq!(
            tex("d/dx (x^3 e^x)"),
            r"\frac{d}{dx}\left(x^{3} e^{x}\right)"
        );
        assert_eq!(
            tex("lim x->0 sin(x)/x"),
            r"\lim_{x \to 0} \frac{\sin\left(x\right)}{x}"
        );
        assert_eq!(
            tex("sum 1/n^2, n=1..inf"),
            r"\sum_{n=1}^{\infty} \frac{1}{n^{2}}"
        );
        assert_eq!(
            tex("solve(x^2 - 5x + 6 = 0, x)"),
            r"\operatorname{solve}\left(x^{2} - 5 x + 6 = 0,\ x\right)"
        );
        assert_eq!(tex("a = 5"), "a = 5");
        assert_eq!(
            tex("plot(sin(x), x=-5..5)"),
            r"\operatorname{plot}\left(\sin\left(x\right),\ x = -5 \ldots 5\right)"
        );
        assert_eq!(
            calculation_to_latex(&parse("sage: factor(x^2 - 1)").unwrap()),
            None
        );
    }

    #[test]
    fn latex_symbols_functions_and_precedence() {
        assert_eq!(tex("2 * x"), r"2 \cdot x");
        assert_eq!(tex("2x"), "2 x");
        assert_eq!(tex("x/(x+1)"), r"\frac{x}{x + 1}");
        assert_eq!(tex("(x+1)(x-1)"), r"\left(x + 1\right) \left(x - 1\right)");
        assert_eq!(
            tex("ln(pi) + sqrt(v_0)"),
            r"\ln\left(\pi\right) + \sqrt{v_{0}}"
        );
    }

    #[test]
    fn latex_calculus_and_greek() {
        assert_eq!(
            tex("int 0..pi x^2 sin(x) dx"),
            r"\int_{0}^{\pi} x^{2} \sin\left(x\right)\,dx"
        );
        assert_eq!(
            tex("d/dθ sin(θ)"),
            r"\frac{d}{d\theta}\left(\sin\left(\theta\right)\right)"
        );
        assert_eq!(tex("lim x->-inf 1/x"), r"\lim_{x \to -\infty} \frac{1}{x}");
        assert_eq!(
            tex("prod 1/n^2, n=1..inf"),
            r"\prod_{n=1}^{\infty} \frac{1}{n^{2}}"
        );
        assert_eq!(
            tex("sum 1/n^2, n=1..10"),
            r"\sum_{n=1}^{10} \frac{1}{n^{2}}"
        );
    }

    #[test]
    fn latex_compiles_constants() {
        assert_eq!(tex("phi = const"), r"\phi = \mathrm{const}");
        assert_eq!(tex("θ = const"), r"\theta = \mathrm{const}");
        assert_eq!(tex("phi_1 = const"), r"\phi_{1} = \mathrm{const}");
        assert!(calculation_to_latex(&parse("sage: factor(x^2 - 1)").unwrap()).is_none());
    }

    #[test]
    fn latex_misc_functions_and_precedence() {
        assert_eq!(tex("abs(x - 1)"), r"\left|x - 1\right|");
        assert_eq!(tex("asin(x)"), r"\arcsin\left(x\right)");
        assert_eq!(tex("arcsin(x)"), r"\arcsin\left(x\right)");
        assert_eq!(tex("log(x)"), r"\log\left(x\right)");
        assert_eq!(tex("exp(x)"), r"\exp\left(x\right)");
        assert_eq!(tex("sqrt(x + 1)"), r"\sqrt{x + 1}");
        assert_eq!(tex("f(x, y)"), r"\operatorname{f}\left(x,\ y\right)");
        assert_eq!(tex("-(x + 1)"), r"-\left(x + 1\right)");
        assert_eq!(tex("(x + 1)^2"), r"\left(x + 1\right)^{2}");
        assert_eq!(tex("(1/x)^2"), r"\left(\frac{1}{x}\right)^{2}");
        assert_eq!(tex("1 - (2 - 3)"), r"1 - \left(2 - 3\right)");
        assert_eq!(
            tex("plot(cos(x))"),
            r"\operatorname{plot}\left(\cos\left(x\right)\right)"
        );
        assert_eq!(tex("v_0 + θ_1"), r"v_{0} + \theta_{1}");
        assert_eq!(
            tex("solve(x = 2, x)"),
            r"\operatorname{solve}\left(x = 2,\ x\right)"
        );
        assert_eq!(tex("a = v_0 + 1"), r"a = v_{0} + 1");
    }

    #[test]
    fn latex_renders_taylor_previews() {
        assert_eq!(
            tex("taylor(sin(x))"),
            r"\operatorname{taylor}\left(\sin\left(x\right)\right)"
        );
        assert_eq!(
            tex("taylor(ln(x), x=1)"),
            r"\operatorname{taylor}\left(\ln\left(x\right),\ x = 1\right)"
        );
        assert_eq!(
            tex("taylor(exp(x), x=0, 5)"),
            r"\operatorname{taylor}\left(\exp\left(x\right),\ x = 0,\ 5\right)"
        );
        assert_eq!(
            tex("taylor(sin(phi*x), x=0, 3)"),
            r"\operatorname{taylor}\left(\sin\left(\phi \cdot x\right),\ x = 0,\ 3\right)"
        );
        assert_eq!(
            tex("taylor(sin(θ), θ=0, 2)"),
            r"\operatorname{taylor}\left(\sin\left(\theta\right),\ \theta = 0,\ 2\right)"
        );
        assert_eq!(
            tex("taylor(ln(x), x=pi/2)"),
            r"\operatorname{taylor}\left(\ln\left(x\right),\ x = \frac{\pi}{2}\right)"
        );
        assert_eq!(
            tex("taylor(sin(x)) + 1"),
            r"\operatorname{taylor}\left(\sin\left(x\right)\right) + 1"
        );
        assert_eq!(
            tex("2*taylor(exp(x), x=0, 2)"),
            r"2 \cdot \operatorname{taylor}\left(\exp\left(x\right),\ x = 0,\ 2\right)"
        );
        assert_eq!(
            tex("taylor(sin(x))^2"),
            r"\operatorname{taylor}\left(\sin\left(x\right)\right)^{2}"
        );
    }

    #[test]
    fn latex_renders_vectors_and_vector_shortcuts() {
        assert_eq!(tex("[1,2,3]"), r"\begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix}");
        assert_eq!(
            tex("[x, y, z]"),
            r"\begin{pmatrix} x \\ y \\ z \end{pmatrix}"
        );
        assert_eq!(
            tex("[phi, 0, 1]"),
            r"\begin{pmatrix} \phi \\ 0 \\ 1 \end{pmatrix}"
        );
        assert_eq!(tex("[θ, 1]"), r"\begin{pmatrix} \theta \\ 1 \end{pmatrix}");
        assert_eq!(
            tex("[x+1, 2x, sin(x)]"),
            r"\begin{pmatrix} x + 1 \\ 2 x \\ \sin\left(x\right) \end{pmatrix}"
        );
        assert_eq!(
            tex("[1,2,3]*[x,y,z]"),
            r"\begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix} \cdot \begin{pmatrix} x \\ y \\ z \end{pmatrix}"
        );
        assert_eq!(
            tex("[1,2,3] x [x,y,z]"),
            r"\begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix} \times \begin{pmatrix} x \\ y \\ z \end{pmatrix}"
        );
        assert_eq!(
            tex("[1,2,3] × [1,2,3]"),
            r"\begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix} \times \begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix}"
        );
        assert_eq!(
            tex("2*[1,2,3]"),
            r"2 \cdot \begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix}"
        );
        assert_eq!(
            tex("[x,y,z] x [1,2,3] + [1,0,0]"),
            r"\begin{pmatrix} x \\ y \\ z \end{pmatrix} \times \begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix} + \begin{pmatrix} 1 \\ 0 \\ 0 \end{pmatrix}"
        );
    }

    #[test]
    fn latex_renders_vector_calculus_calls() {
        assert_eq!(
            tex("dot([1,2,3], [x,y,z])"),
            r"\operatorname{dot}\left(\begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix},\ \begin{pmatrix} x \\ y \\ z \end{pmatrix}\right)"
        );
        assert_eq!(
            tex("cross([x,y,z], [1,2,3])"),
            r"\operatorname{cross}\left(\begin{pmatrix} x \\ y \\ z \end{pmatrix},\ \begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix}\right)"
        );
        assert_eq!(
            tex("norm([1,2,3])"),
            r"\operatorname{norm}\left(\begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix}\right)"
        );
        assert_eq!(
            tex("grad(x^2*y + z^3, [x,y,z])"),
            r"\operatorname{grad}\left(x^{2} \cdot y + z^{3},\ \begin{pmatrix} x \\ y \\ z \end{pmatrix}\right)"
        );
        assert_eq!(tex("grad(x^2)"), r"\operatorname{grad}\left(x^{2}\right)");
        assert_eq!(
            tex("div([x^2*y, y*z, z^2], [x,y,z])"),
            r"\operatorname{div}\left(\begin{pmatrix} x^{2} \cdot y \\ y \cdot z \\ z^{2} \end{pmatrix},\ \begin{pmatrix} x \\ y \\ z \end{pmatrix}\right)"
        );
        assert_eq!(
            tex("curl([x^2*y, y*z, z^2], [x,y,z])"),
            r"\operatorname{curl}\left(\begin{pmatrix} x^{2} \cdot y \\ y \cdot z \\ z^{2} \end{pmatrix},\ \begin{pmatrix} x \\ y \\ z \end{pmatrix}\right)"
        );
        assert_eq!(
            tex("laplacian(x^2*y + z^3, [x,y,z])"),
            r"\operatorname{laplacian}\left(x^{2} \cdot y + z^{3},\ \begin{pmatrix} x \\ y \\ z \end{pmatrix}\right)"
        );
    }

    #[test]
    fn latex_renders_matrix_literals_and_commands() {
        assert_eq!(
            tex("[[1,2],[3,4]]"),
            r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}"
        );
        assert_eq!(
            tex("[[x, y], [1, phi]]"),
            r"\begin{pmatrix} x & y \\ 1 & \phi \end{pmatrix}"
        );
        assert_eq!(
            tex("[[θ, 1], [0, π]]"),
            r"\begin{pmatrix} \theta & 1 \\ 0 & \pi \end{pmatrix}"
        );
        assert_eq!(
            tex("[[x+1, 2x], [sin(x), 1/2]]"),
            r"\begin{pmatrix} x + 1 & 2 x \\ \sin\left(x\right) & \frac{1}{2} \end{pmatrix}"
        );
        assert_eq!(
            tex("[[1,2],[3,4]]*[x,y]"),
            r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix} \cdot \begin{pmatrix} x \\ y \end{pmatrix}"
        );
        assert_eq!(
            tex("2*[[1,2],[3,4]]"),
            r"2 \cdot \begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}"
        );
        assert_eq!(
            tex("[[1,2],[3,4]] + [[1,0],[0,1]]"),
            r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix} + \begin{pmatrix} 1 & 0 \\ 0 & 1 \end{pmatrix}"
        );
        assert_eq!(
            tex("det([[1,2],[3,4]])"),
            r"\operatorname{det}\left(\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}\right)"
        );
        assert_eq!(
            tex("det([[1,2],[3,4]]) + 1"),
            r"\operatorname{det}\left(\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}\right) + 1"
        );
        assert_eq!(
            tex("transpose([[1,2],[3,4]])"),
            r"\operatorname{transpose}\left(\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}\right)"
        );
        assert_eq!(
            tex("inverse([[1,2],[3,4]])"),
            r"\operatorname{inverse}\left(\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}\right)"
        );
        assert_eq!(
            tex("eigenvalues([[2,-1],[-1,2]])"),
            r"\operatorname{eigenvalues}\left(\begin{pmatrix} 2 & -1 \\ -1 & 2 \end{pmatrix}\right)"
        );
        assert_eq!(
            tex("solve([x+y=3, x-y=1], [x,y])"),
            r"\operatorname{solve}\left(\left[x + y = 3,\ x - y = 1\right],\ \begin{pmatrix} x \\ y \end{pmatrix}\right)"
        );
        assert_eq!(
            calculation_to_latex(&parse("M = [[1,2],[3,4]]").unwrap()).unwrap(),
            r"M = \begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}"
        );
    }

    #[test]
    fn latex_renders_imaginary_unit_and_complex_helpers() {
        assert_eq!(tex("i"), r"\mathrm{i}");
        assert_eq!(tex("I"), r"\mathrm{i}");
        assert_eq!(tex("2i"), r"2\mathrm{i}");
        assert_eq!(tex("4I"), r"4\mathrm{i}");
        assert_eq!(tex("i theta"), r"\mathrm{i}\theta");
        assert_eq!(tex("i θ"), r"\mathrm{i}\theta");
        assert_eq!(tex("θ i"), r"\theta\mathrm{i}");
        assert_eq!(
            tex("(1 + 2i) * (3 - i)"),
            r"\left(1 + 2\mathrm{i}\right) \cdot \left(3 - \mathrm{i}\right)"
        );
        assert_eq!(tex("abs(3 + 4i)"), r"\left|3 + 4\mathrm{i}\right|");
        assert_eq!(tex("exp(i*pi)"), r"\exp\left(\mathrm{i} \cdot \pi\right)");
        assert_eq!(
            tex("exp(i*theta)"),
            r"\exp\left(\mathrm{i} \cdot \theta\right)"
        );
        assert_eq!(tex("arg(i)"), r"\operatorname{arg}\left(\mathrm{i}\right)");
        assert_eq!(
            tex("conjugate(3 + 4i)"),
            r"\operatorname{conjugate}\left(3 + 4\mathrm{i}\right)"
        );
        assert_eq!(
            tex("conj(3 + 4i)"),
            r"\operatorname{conj}\left(3 + 4\mathrm{i}\right)"
        );
        assert_eq!(
            tex("re(2 + 3i)"),
            r"\operatorname{re}\left(2 + 3\mathrm{i}\right)"
        );
        assert_eq!(
            tex("real_part(3 + 4i)"),
            r"\operatorname{real_part}\left(3 + 4\mathrm{i}\right)"
        );
        assert_eq!(
            tex("im(3 + 4i)"),
            r"\operatorname{im}\left(3 + 4\mathrm{i}\right)"
        );
        assert_eq!(
            tex("imag_part(x)"),
            r"\operatorname{imag_part}\left(x\right)"
        );
        assert_eq!(
            tex("polar(2, pi/3)"),
            r"\operatorname{polar}\left(2,\ \frac{\pi}{3}\right)"
        );
        assert_eq!(
            tex("rect(2, pi/3)"),
            r"\operatorname{rect}\left(2,\ \frac{\pi}{3}\right)"
        );
        assert_eq!(tex("z = 3 + 4i"), r"z = 3 + 4\mathrm{i}");
        assert_eq!(tex("j^2"), r"j^{2}");
    }

    #[test]
    fn latex_renders_numerical_method_previews() {
        assert_eq!(
            tex("nint(sin(x), x=0..pi)"),
            r"\operatorname{nint}\left(\sin\left(x\right),\ x = 0 \ldots \pi\right)"
        );
        assert_eq!(
            tex("nint(exp(-x^2), x=-inf..inf)"),
            r"\operatorname{nint}\left(\exp\left(-x^{2}\right),\ x = -\infty \ldots \infty\right)"
        );
        assert_eq!(
            tex("find_root(cos(x) = x, x=0..1)"),
            r"\operatorname{find\_root}\left(\cos\left(x\right) = x,\ x = 0 \ldots 1\right)"
        );
        assert_eq!(
            tex("find_root(x^2 - 4, x=0..3)"),
            r"\operatorname{find\_root}\left(x^{2} - 4,\ x = 0 \ldots 3\right)"
        );
        assert_eq!(
            tex("nsolve(cos(x) = x, x=0.7)"),
            r"\operatorname{nsolve}\left(\cos\left(x\right) = x,\ x = 0.7\right)"
        );
        assert_eq!(
            tex("nsolve(x^2 = 4, x=2)"),
            r"\operatorname{nsolve}\left(x^{2} = 4,\ x = 2\right)"
        );
        assert_eq!(
            tex("nint x^2 0..4"),
            r"\operatorname{nint}\left(x^{2},\ x = 0 \ldots 4\right)"
        );
        assert_eq!(
            tex("nint sin(x) 0..pi"),
            r"\operatorname{nint}\left(\sin\left(x\right),\ x = 0 \ldots \pi\right)"
        );
        assert_eq!(
            tex("nint exp(-x^2) -inf..inf"),
            r"\operatorname{nint}\left(\exp\left(-x^{2}\right),\ x = -\infty \ldots \infty\right)"
        );
        assert_eq!(
            tex("nint(sin(θ), θ=0..π)"),
            r"\operatorname{nint}\left(\sin\left(\theta\right),\ \theta = 0 \ldots \pi\right)"
        );
        assert_eq!(
            tex("find_root(cos(φ) = φ, φ=0..1)"),
            r"\operatorname{find\_root}\left(\cos\left(\phi\right) = \phi,\ \phi = 0 \ldots 1\right)"
        );
        assert_eq!(
            tex("nsolve(cos(θ) = θ, θ=0.7)"),
            r"\operatorname{nsolve}\left(\cos\left(\theta\right) = \theta,\ \theta = 0.7\right)"
        );
        assert_eq!(
            tex("1 + nint(sin(x), x=0..pi)"),
            r"1 + \operatorname{nint}\left(\sin\left(x\right),\ x = 0 \ldots \pi\right)"
        );
        assert_eq!(
            tex("2*nint(sin(x), x=0..pi)"),
            r"2 \cdot \operatorname{nint}\left(\sin\left(x\right),\ x = 0 \ldots \pi\right)"
        );
        assert_eq!(
            tex("nint(sin(x), x=0..pi)^2"),
            r"\operatorname{nint}\left(\sin\left(x\right),\ x = 0 \ldots \pi\right)^{2}"
        );
        assert_eq!(
            tex("nsolve(cos(x) = x, x=0.7) + 0"),
            r"\operatorname{nsolve}\left(\cos\left(x\right) = x,\ x = 0.7\right) + 0"
        );
    }

    #[test]
    fn latex_renders_ode_primes_and_initial_conditions() {
        assert_eq!(tex("y' == k*y"), r"y' = k \cdot y");
        assert_eq!(
            tex("y'(t) == -lambda*y(t)"),
            r"y'\left(t\right) = -\lambda \cdot y\left(t\right)"
        );
        assert_eq!(tex("y'' + omega^2 y == 0"), r"y'' + \omega^{2} y = 0");
        assert_eq!(tex("y'' + ω^2 y == 0"), r"y'' + \omega^{2} y = 0");
        assert_eq!(
            tex("y' == k*y, y(0) == 1"),
            r"y' = k \cdot y,\ y\left(0\right) = 1"
        );
        assert_eq!(
            tex("y'' + omega^2 y == 0, y(0) == 1, y'(0) == 0"),
            r"y'' + \omega^{2} y = 0,\ y\left(0\right) = 1,\ y'\left(0\right) = 0"
        );
        assert_eq!(tex("ode(y' = k*y, y, x)"), r"y' = k \cdot y");
        assert_eq!(
            tex("ode(y' = k*y, y, x, y(0) = 1)"),
            r"y' = k \cdot y,\ y\left(0\right) = 1"
        );
        assert_eq!(tex("y' == phi y"), r"y' = \phi y");
        assert_eq!(
            tex("y'(τ) == -λ y(τ)"),
            r"y'\left(\tau\right) = -\lambda y\left(\tau\right)"
        );
        assert_eq!(
            tex("y' == k*y, y(a) == 1"),
            r"y' = k \cdot y,\ y\left(a\right) = 1"
        );
    }

    #[test]
    fn latex_renders_pde_suffix_partials_and_equations() {
        assert_eq!(
            tex("u_t + c*u_x == 0"),
            r"\frac{\partial u}{\partial t} + c \cdot \frac{\partial u}{\partial x} = 0"
        );
        assert_eq!(
            tex("u_t == a*u_x"),
            r"\frac{\partial u}{\partial t} = a \cdot \frac{\partial u}{\partial x}"
        );
        assert_eq!(
            tex("u_x + u_y == 0"),
            r"\frac{\partial u}{\partial x} + \frac{\partial u}{\partial y} = 0"
        );
        assert_eq!(tex("u_t == 0"), r"\frac{\partial u}{\partial t} = 0");
        assert_eq!(tex("  u_t  ==  0  "), r"\frac{\partial u}{\partial t} = 0");
        assert_eq!(
            tex("u_t == alpha*u_xx"),
            r"\frac{\partial u}{\partial t} = \alpha \cdot \frac{\partial^{2} u}{\partial x^{2}}"
        );
        assert_eq!(
            tex("u_xy == 0"),
            r"\frac{\partial^{2} u}{\partial x \partial y} = 0"
        );
        assert_eq!(
            tex("u_tx == 0"),
            r"\frac{\partial^{2} u}{\partial x \partial t} = 0"
        );
        assert_eq!(
            tex("u_xyx == 0"),
            r"\frac{\partial^{3} u}{\partial x^{2} \partial y} = 0"
        );
        assert_eq!(
            tex("u_t + u == 0"),
            r"\frac{\partial u}{\partial t} + u = 0"
        );
        assert_eq!(
            tex("φ_t + α*φ_x == 0"),
            r"\frac{\partial \phi}{\partial t} + \alpha \cdot \frac{\partial \phi}{\partial x} = 0"
        );

        // Outside PDE context underscore identifiers keep subscript rendering.
        assert_eq!(tex("v_0 + u_t"), r"v_{0} + u_{t}");
        assert_eq!(tex("u_t + c*u_x"), r"u_{t} + c \cdot u_{x}");
        assert_eq!(tex("u_t = 5"), r"u_{t} = 5");
        assert_eq!(
            tex("solve(u_t = 0, x)"),
            r"\operatorname{solve}\left(u_{t} = 0,\ x\right)"
        );
    }

    #[test]
    fn latex_renders_transform_previews() {
        assert_eq!(
            tex("laplace(1, t, s)"),
            r"\mathcal{L}_{t \to s}\left\{1\right\}"
        );
        assert_eq!(
            tex("laplace(exp(-a*t), t, s)"),
            r"\mathcal{L}_{t \to s}\left\{\exp\left(-a \cdot t\right)\right\}"
        );
        assert_eq!(
            tex("inverse_laplace(1/(s + a), s, t)"),
            r"\mathcal{L}^{-1}_{s \to t}\left\{\frac{1}{s + a}\right\}"
        );
        assert_eq!(
            tex("fourier(exp(-x^2), x, k)"),
            r"\widehat{\exp\left(-x^{2}\right)}_{x \to k}"
        );
        assert_eq!(
            tex("inverse_fourier(sqrt(pi)*exp(-k^2/4), k, x)"),
            r"\widehat{\sqrt{\pi} \cdot \exp\left(\frac{-k^{2}}{4}\right)}^{-1}_{k \to x}"
        );

        // Whitespace insensitivity, Greek variables, and composition.
        assert_eq!(
            tex("  laplace ( exp(-a*t) , t , s )  "),
            r"\mathcal{L}_{t \to s}\left\{\exp\left(-a \cdot t\right)\right\}"
        );
        assert_eq!(
            tex("fourier(exp(-θ*x^2), x, ω)"),
            r"\widehat{\exp\left(-\theta \cdot x^{2}\right)}_{x \to \omega}"
        );
        assert_eq!(
            tex("1 + laplace(t, t, s)"),
            r"1 + \mathcal{L}_{t \to s}\left\{t\right\}"
        );
        assert_eq!(
            tex("2 inverse_fourier(F, k, x)"),
            r"2 \widehat{F}^{-1}_{k \to x}"
        );
        assert_eq!(
            tex("F = laplace(exp(-a*t), t, s)"),
            r"F = \mathcal{L}_{t \to s}\left\{\exp\left(-a \cdot t\right)\right\}"
        );
    }

    #[test]
    fn latex_renders_combinatorics_and_factorial_previews() {
        for (input, expected) in [
            ("binom(n, k)", r"\binom{n}{k}"),
            ("choose(n, k)", r"\binom{n}{k}"),
            ("(n; k)", r"\binom{n}{k}"),
            ("(n + 1; 2)", r"\binom{n + 1}{2}"),
            ("(5; 2 + 1)", r"\binom{5}{2 + 1}"),
            ("((1+2); 3)", r"\binom{1 + 2}{3}"),
            ("binom(n + 1, k - 1)", r"\binom{n + 1}{k - 1}"),
            ("binom(x^2, 2)", r"\binom{x^{2}}{2}"),
            ("binom(-1/2, k)", r"\binom{-\frac{1}{2}}{k}"),
            ("factorial(n)", "n!"),
            ("n!", "n!"),
            ("n !", "n!"),
            ("5!", "5!"),
            ("(n + 1)!", r"\left(n + 1\right)!"),
            ("factorial(n + 1)", r"\left(n + 1\right)!"),
            ("(-n)!", r"\left(-n\right)!"),
            ("factorial(-n)", r"\left(-n\right)!"),
            ("n!^2", r"n!^{2}"),
            ("(n!)!", r"\left(n!\right)!"),
            ("factorial(factorial(n))", r"\left(n!\right)!"),
            ("2n!", "2 n!"),
            ("-n!", "-n!"),
            ("(n; k)!", r"\binom{n}{k}!"),
            ("perm(5, 2)", r"\operatorname{perm}\left(5,\ 2\right)"),
            (
                "arrangements(5, 2)",
                r"\operatorname{arrangements}\left(5,\ 2\right)",
            ),
            (
                "rising_factorial(5, 2)",
                r"\operatorname{rising_factorial}\left(5,\ 2\right)",
            ),
            (
                "multinomial(3, 1, 2)",
                r"\operatorname{multinomial}\left(3,\ 1,\ 2\right)",
            ),
            ("gamma(5)", r"\operatorname{gamma}\left(5\right)"),
            ("f = 5!", "f = 5!"),
            ("a = binom(5, 2)", r"a = \binom{5}{2}"),
        ] {
            assert_eq!(tex(input), expected, "{input}");
        }
    }
}
