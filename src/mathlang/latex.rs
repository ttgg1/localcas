use crate::mathlang::ast::{BinaryOp, Calculation, ConversionTarget, Expr, SumKind, UnaryOp};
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
        Expr::PhysicalConstant { name, .. } => physical_constant_latex(name),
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
        Expr::Quantity { value, unit, .. } => {
            format!("{}\\,{}", expr_to_latex_ctx(value, ctx), unit.latex())
        }
        Expr::UnitQuantity { unit, .. } => unit.latex(),
        Expr::Conversion { expr, target, .. } => {
            let target_tex = match target {
                ConversionTarget::Units(unit) => unit.latex(),
                ConversionTarget::Base => "\\mathrm{base}".to_string(),
            };
            format!("{} \\to {}", expr_to_latex_ctx(expr, ctx), target_tex)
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
        Expr::Quantity { .. } => PREC_MUL,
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
        | Expr::UnitQuantity { .. } => PREC_ATOM,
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
    if let Some(symbol) = constant_symbol(name) {
        return symbol.to_string();
    }
    if let Some((base, subscript)) = name.split_once('_') {
        let base_tex = symbol_command(base).map_or_else(|| base.to_string(), str::to_string);
        let sub_tex =
            symbol_command(subscript).map_or_else(|| subscript.to_string(), str::to_string);
        format!("{base_tex}_{{{sub_tex}}}")
    } else {
        symbol_command(name).map_or_else(|| name.to_string(), str::to_string)
    }
}

/// Typeset an identifier exactly like expression LaTeX previews do.
pub fn identifier_latex(name: &str) -> String {
    ident_to_latex(name)
}

/// Escape arbitrary text for safe inclusion inside a LaTeX `\mathrm{...}` group.
pub fn escape_latex_text(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => escaped.push_str("\\backslash "),
            '_' => escaped.push_str("\\_"),
            '{' => escaped.push_str("\\{"),
            '}' => escaped.push_str("\\}"),
            '#' => escaped.push_str("\\#"),
            '$' => escaped.push_str("\\$"),
            '%' => escaped.push_str("\\%"),
            '&' => escaped.push_str("\\&"),
            '^' => escaped.push_str("\\hat{}"),
            '~' => escaped.push_str("\\sim "),
            other => escaped.push(other),
        }
    }
    escaped
}

/// Typeset a physical constant without exposing the `#name` input sigil.
///
/// Common SciPy aliases render as their conventional LaTeX symbols; other
/// normalized slugs fall back to a readable escaped `\mathrm{...}` form.
pub fn physical_constant_latex(name: &str) -> String {
    match name {
        "c" | "speed_of_light" => "c".to_string(),
        "hbar" => "\\hbar".to_string(),
        "mu_0" => "\\mu_{0}".to_string(),
        "epsilon_0" => "\\epsilon_{0}".to_string(),
        "h" | "Planck" => "h".to_string(),
        "G" | "gravitational_constant" => "G".to_string(),
        "g" => "g".to_string(),
        "e" | "elementary_charge" => "e".to_string(),
        "eV" | "electron_volt" => "\\mathrm{eV}".to_string(),
        "R" | "gas_constant" => "R".to_string(),
        "alpha" | "fine_structure" => "\\alpha".to_string(),
        "N_A" | "Avogadro" => "N_{A}".to_string(),
        "k" | "Boltzmann" | "k_B" => "k_{B}".to_string(),
        "sigma" | "Stefan_Boltzmann" => "\\sigma".to_string(),
        "m_e" | "electron_mass" => "m_{e}".to_string(),
        "m_p" | "proton_mass" => "m_{p}".to_string(),
        "m_n" | "neutron_mass" => "m_{n}".to_string(),
        "u" | "atomic_mass" => "u".to_string(),
        "Rydberg" => "R_{\\infty}".to_string(),
        "Wien" => "\\mathrm{Wien}".to_string(),
        _ => format!("\\mathrm{{{}}}", escape_latex_text(name)),
    }
}

fn constant_symbol(name: &str) -> Option<&'static str> {
    match name {
        "pi" => Some("\\pi"),
        "golden_ratio" => Some("\\phi"),
        "euler_gamma" => Some("\\gamma_E"),
        "catalan" => Some("G"),
        "log2" => Some("\\log(2)"),
        "khinchin" => Some("K_0"),
        "glaisher" => Some("A"),
        "twinprime" => Some("C_2"),
        "mertens" => Some("B_1"),
        "inf" | "oo" | "infinity" => Some("\\infty"),
        "i" | "I" => Some("\\mathrm{i}"),
        _ => None,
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
#[path = "latex_tests.rs"]
mod tests;
