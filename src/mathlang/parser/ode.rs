use super::helpers::*;
use super::ParseResult;
use super::Parser;
use crate::mathlang::ast::*;
use crate::mathlang::diagnostics::{Diagnostic, Span};
use crate::mathlang::lexer::{Token, TokenKind};
use crate::mathlang::names::*;

pub(super) fn has_top_level_ode_syntax(tokens: &[Token]) -> bool {
    let mut depth = 0usize;
    for token in tokens {
        match token.kind {
            TokenKind::LParen | TokenKind::LBracket => depth += 1,
            TokenKind::RParen | TokenKind::RBracket => depth = depth.saturating_sub(1),
            TokenKind::Prime | TokenKind::DoubleEquals if depth == 0 => return true,
            _ => {}
        }
    }
    false
}
pub(super) fn validate_ode_binding(
    name: &str,
    span: Span,
    role: &str,
    example: &str,
) -> ParseResult<()> {
    if is_imaginary_unit_name(name) {
        Err(imaginary_unit_binding_diagnostic(name, span, role))
    } else if is_reserved_constant_name(name) {
        let hint = if name.starts_with("__") {
            format!(
                "names starting with `__` are reserved for internal use; choose another variable name, e.g. `{example}`"
            )
        } else {
            format!("choose another variable name, e.g. `{example}`")
        };
        Err(Diagnostic {
            span,
            message: format!(
                "`{name}` is a built-in or reserved name and cannot be used as {role}"
            ),
            hint: Some(hint),
        })
    } else {
        Ok(())
    }
}

#[derive(Clone)]
pub(super) struct PrimeOccurrence {
    name: String,
    order: u32,
    arg: Option<Expr>,
    span: Span,
}

#[derive(Clone)]
pub(super) struct DepCallOccurrence {
    args: Vec<Expr>,
    span: Span,
}

pub(super) fn collect_ode_refs(
    expr: &Expr,
    dep: Option<&str>,
    primes: &mut Vec<PrimeOccurrence>,
    calls: &mut Vec<DepCallOccurrence>,
) {
    match expr {
        Expr::Prime {
            name,
            order,
            arg,
            span,
        } => {
            primes.push(PrimeOccurrence {
                name: name.clone(),
                order: *order,
                arg: arg.as_deref().cloned(),
                span: *span,
            });
            if let Some(arg) = arg {
                collect_ode_refs(arg, dep, primes, calls);
            }
        }
        Expr::Call { name, args, span } => {
            if dep.is_some_and(|dep| dep == name) {
                calls.push(DepCallOccurrence {
                    args: args.clone(),
                    span: *span,
                });
            }
            for arg in args {
                collect_ode_refs(arg, dep, primes, calls);
            }
        }
        Expr::Unary { expr, .. } => collect_ode_refs(expr, dep, primes, calls),
        Expr::Factorial { expr, .. } => collect_ode_refs(expr, dep, primes, calls),
        Expr::Binary { lhs, rhs, .. } | Expr::Equation { lhs, rhs, .. } => {
            collect_ode_refs(lhs, dep, primes, calls);
            collect_ode_refs(rhs, dep, primes, calls);
        }
        Expr::Integral {
            integrand,
            lower,
            upper,
            ..
        } => {
            collect_ode_refs(integrand, dep, primes, calls);
            if let Some(lower) = lower {
                collect_ode_refs(lower, dep, primes, calls);
            }
            if let Some(upper) = upper {
                collect_ode_refs(upper, dep, primes, calls);
            }
        }
        Expr::Derivative { expr, .. } => collect_ode_refs(expr, dep, primes, calls),
        Expr::Limit { target, expr, .. } => {
            collect_ode_refs(target, dep, primes, calls);
            collect_ode_refs(expr, dep, primes, calls);
        }
        Expr::SumProduct {
            expr, lower, upper, ..
        } => {
            collect_ode_refs(expr, dep, primes, calls);
            collect_ode_refs(lower, dep, primes, calls);
            collect_ode_refs(upper, dep, primes, calls);
        }
        Expr::Plot {
            expr, lower, upper, ..
        } => {
            collect_ode_refs(expr, dep, primes, calls);
            if let Some(lower) = lower {
                collect_ode_refs(lower, dep, primes, calls);
            }
            if let Some(upper) = upper {
                collect_ode_refs(upper, dep, primes, calls);
            }
        }
        Expr::Taylor { expr, point, .. } => {
            collect_ode_refs(expr, dep, primes, calls);
            if let Some(point) = point {
                collect_ode_refs(point, dep, primes, calls);
            }
        }
        Expr::NInt {
            expr, lower, upper, ..
        }
        | Expr::FindRoot {
            expr, lower, upper, ..
        } => {
            collect_ode_refs(expr, dep, primes, calls);
            collect_ode_refs(lower, dep, primes, calls);
            collect_ode_refs(upper, dep, primes, calls);
        }
        Expr::NSolve {
            equation, guess, ..
        } => {
            collect_ode_refs(equation, dep, primes, calls);
            collect_ode_refs(guess, dep, primes, calls);
        }
        Expr::Vector { items, .. } => {
            for item in items {
                collect_ode_refs(item, dep, primes, calls);
            }
        }
        Expr::Matrix { rows, .. } => {
            for row in rows {
                for entry in row {
                    collect_ode_refs(entry, dep, primes, calls);
                }
            }
        }
        Expr::EquationList { equations, .. } => {
            for equation in equations {
                collect_ode_refs(equation, dep, primes, calls);
            }
        }
        Expr::Pde { equation, .. } => collect_ode_refs(equation, dep, primes, calls),
        Expr::Transform { expr, .. } => collect_ode_refs(expr, dep, primes, calls),
        Expr::Quantity { value, .. } => collect_ode_refs(value, dep, primes, calls),
        Expr::Conversion { expr, .. } => collect_ode_refs(expr, dep, primes, calls),
        Expr::UnitQuantity { .. }
        | Expr::Number { .. }
        | Expr::Ident { .. }
        | Expr::PhysicalConstant { .. }
        | Expr::Ode { .. } => {}
    }
}

pub(super) fn find_dependent_usage(expr: &Expr, dep: &str) -> Option<Span> {
    match expr {
        Expr::Ident { name, span } if name == dep => Some(*span),
        Expr::Prime { span, .. } => Some(*span),
        Expr::Call { name, args, span } => {
            if name == dep {
                Some(*span)
            } else {
                args.iter().find_map(|arg| find_dependent_usage(arg, dep))
            }
        }
        Expr::Unary { expr, .. } => find_dependent_usage(expr, dep),
        Expr::Factorial { expr, .. } => find_dependent_usage(expr, dep),
        Expr::Binary { lhs, rhs, .. } | Expr::Equation { lhs, rhs, .. } => {
            find_dependent_usage(lhs, dep).or_else(|| find_dependent_usage(rhs, dep))
        }
        Expr::Integral {
            integrand,
            lower,
            upper,
            ..
        } => find_dependent_usage(integrand, dep)
            .or_else(|| lower.as_ref().and_then(|e| find_dependent_usage(e, dep)))
            .or_else(|| upper.as_ref().and_then(|e| find_dependent_usage(e, dep))),
        Expr::Derivative { expr, .. } => find_dependent_usage(expr, dep),
        Expr::Limit { target, expr, .. } => {
            find_dependent_usage(target, dep).or_else(|| find_dependent_usage(expr, dep))
        }
        Expr::SumProduct {
            expr, lower, upper, ..
        } => find_dependent_usage(expr, dep)
            .or_else(|| find_dependent_usage(lower, dep))
            .or_else(|| find_dependent_usage(upper, dep)),
        Expr::Plot {
            expr, lower, upper, ..
        } => find_dependent_usage(expr, dep)
            .or_else(|| lower.as_ref().and_then(|e| find_dependent_usage(e, dep)))
            .or_else(|| upper.as_ref().and_then(|e| find_dependent_usage(e, dep))),
        Expr::Taylor { expr, point, .. } => find_dependent_usage(expr, dep)
            .or_else(|| point.as_ref().and_then(|e| find_dependent_usage(e, dep))),
        Expr::NInt {
            expr, lower, upper, ..
        }
        | Expr::FindRoot {
            expr, lower, upper, ..
        } => find_dependent_usage(expr, dep)
            .or_else(|| find_dependent_usage(lower, dep))
            .or_else(|| find_dependent_usage(upper, dep)),
        Expr::NSolve {
            equation, guess, ..
        } => find_dependent_usage(equation, dep).or_else(|| find_dependent_usage(guess, dep)),
        Expr::Vector { items, .. } => items
            .iter()
            .find_map(|item| find_dependent_usage(item, dep)),
        Expr::Matrix { rows, .. } => rows
            .iter()
            .flatten()
            .find_map(|entry| find_dependent_usage(entry, dep)),
        Expr::EquationList { equations, .. } => equations
            .iter()
            .find_map(|equation| find_dependent_usage(equation, dep)),
        Expr::Transform { expr, .. } => find_dependent_usage(expr, dep),
        Expr::Quantity { value, .. } => find_dependent_usage(value, dep),
        Expr::Conversion { expr, .. } => find_dependent_usage(expr, dep),
        Expr::UnitQuantity { .. }
        | Expr::Number { .. }
        | Expr::Ident { .. }
        | Expr::PhysicalConstant { .. }
        | Expr::Ode { .. }
        | Expr::Pde { .. } => None,
    }
}

pub(super) fn find_internal_ode_identifier(expr: &Expr) -> Option<(String, Span)> {
    pub(super) fn internal(name: &str, span: Span) -> Option<(String, Span)> {
        name.starts_with("__").then(|| (name.to_string(), span))
    }

    match expr {
        Expr::Number { .. } | Expr::PhysicalConstant { .. } => None,
        Expr::Ident { name, span } => internal(name, *span),
        Expr::Unary { expr, .. } => find_internal_ode_identifier(expr),
        Expr::Factorial { expr, .. } => find_internal_ode_identifier(expr),
        Expr::Binary { lhs, rhs, .. } | Expr::Equation { lhs, rhs, .. } => {
            find_internal_ode_identifier(lhs).or_else(|| find_internal_ode_identifier(rhs))
        }
        Expr::Call { name, args, span } => {
            internal(name, *span).or_else(|| args.iter().find_map(find_internal_ode_identifier))
        }
        Expr::Integral {
            integrand,
            lower,
            upper,
            ..
        } => find_internal_ode_identifier(integrand)
            .or_else(|| lower.as_deref().and_then(find_internal_ode_identifier))
            .or_else(|| upper.as_deref().and_then(find_internal_ode_identifier)),
        Expr::Derivative { expr, .. } => find_internal_ode_identifier(expr),
        Expr::Limit { target, expr, .. } => {
            find_internal_ode_identifier(target).or_else(|| find_internal_ode_identifier(expr))
        }
        Expr::SumProduct {
            expr, lower, upper, ..
        } => find_internal_ode_identifier(expr)
            .or_else(|| find_internal_ode_identifier(lower))
            .or_else(|| find_internal_ode_identifier(upper)),
        Expr::Plot {
            expr, lower, upper, ..
        } => find_internal_ode_identifier(expr)
            .or_else(|| lower.as_deref().and_then(find_internal_ode_identifier))
            .or_else(|| upper.as_deref().and_then(find_internal_ode_identifier)),
        Expr::Taylor { expr, point, .. } => find_internal_ode_identifier(expr)
            .or_else(|| point.as_deref().and_then(find_internal_ode_identifier)),
        Expr::NInt {
            expr, lower, upper, ..
        }
        | Expr::FindRoot {
            expr, lower, upper, ..
        } => find_internal_ode_identifier(expr)
            .or_else(|| find_internal_ode_identifier(lower))
            .or_else(|| find_internal_ode_identifier(upper)),
        Expr::NSolve {
            equation, guess, ..
        } => find_internal_ode_identifier(equation).or_else(|| find_internal_ode_identifier(guess)),
        Expr::Vector { items, .. } => items.iter().find_map(find_internal_ode_identifier),
        Expr::Matrix { rows, .. } => rows.iter().flatten().find_map(find_internal_ode_identifier),
        Expr::EquationList { equations, .. } => {
            equations.iter().find_map(find_internal_ode_identifier)
        }
        Expr::Prime {
            name, arg, span, ..
        } => {
            internal(name, *span).or_else(|| arg.as_deref().and_then(find_internal_ode_identifier))
        }
        Expr::Ode {
            equation,
            initial_conditions,
            ..
        } => find_internal_ode_identifier(equation).or_else(|| {
            initial_conditions.iter().find_map(|ic| {
                find_internal_ode_identifier(&ic.point)
                    .or_else(|| find_internal_ode_identifier(&ic.value))
            })
        }),
        Expr::Pde { equation, .. } => find_internal_ode_identifier(equation),
        Expr::Transform { expr, .. } => find_internal_ode_identifier(expr),
        Expr::Quantity { value, .. } => find_internal_ode_identifier(value),
        Expr::Conversion { expr, .. } => find_internal_ode_identifier(expr),
        Expr::UnitQuantity { .. } => None,
    }
}

pub(super) fn reject_internal_ode_identifiers(expr: &Expr) -> ParseResult<()> {
    if let Some((name, span)) = find_internal_ode_identifier(expr) {
        return Err(Diagnostic {
            span,
            message: format!(
                "`{name}` is a built-in or reserved name and cannot be used in an ODE equation or initial condition"
            ),
            hint: Some(
                "names starting with `__` are reserved for internal use; choose another name, e.g. `k`"
                    .to_string(),
            ),
        });
    }
    Ok(())
}

pub(super) fn initial_condition_form_message(dep: &str) -> String {
    format!(
        "initial condition must have the form `{dep}(point) = value` or `{dep}'(point) = value`"
    )
}

pub(super) fn build_ode(
    equation: Expr,
    explicit_dep: Option<(String, Span)>,
    explicit_indep: Option<(String, Span)>,
    ics: Vec<Expr>,
    span: Span,
) -> ParseResult<Expr> {
    let equation_full_span = equation.span();
    let mut primes = Vec::new();
    let mut no_calls = Vec::new();
    collect_ode_refs(&equation, None, &mut primes, &mut no_calls);

    let dependent = if let Some((dep, _)) = explicit_dep.clone() {
        for prime in &primes {
            if prime.name != dep {
                return Err(Diagnostic {
                    span: prime.span,
                    message: format!(
                        "derivative of `{}` does not match the declared dependent variable `{dep}`",
                        prime.name
                    ),
                    hint: Some(format!(
                        "write the equation using the declared dependent `{dep}`, e.g. `{dep}'`"
                    )),
                });
            }
        }
        if primes.is_empty() {
            return Err(Diagnostic {
                span: equation_full_span,
                message: format!(
                    "`ode(...)` needs a derivative of the dependent function `{dep}`, e.g. `{dep}' = ...`"
                ),
                hint: Some(format!(
                    "write a differential equation such as `ode({dep}' = k*{dep}, {dep}, x)`"
                )),
            });
        }
        dep
    } else {
        let Some(first) = primes.first() else {
            return Err(Diagnostic {
                span: equation_full_span,
                message: "ODE solving needs a derivative of a dependent function, e.g. `y'`; algebraic equations with `==` are not supported yet (use solve(...))"
                    .to_string(),
                hint: Some(
                    "write a differential equation such as `y' == k*y`, or use solve(equation, variable) for algebraic equations"
                        .to_string(),
                ),
            });
        };
        for prime in primes.iter().skip(1) {
            if prime.name != first.name {
                return Err(Diagnostic {
                    span: prime.span,
                    message: "systems of ODEs are not supported; use a single dependent function such as `y`"
                        .to_string(),
                    hint: Some(
                        "enter one ODE at a time with one dependent function".to_string(),
                    ),
                });
            }
        }
        validate_ode_binding(&first.name, first.span, "an ODE dependent variable", "y")?;
        first.name.clone()
    };

    let order = primes.iter().map(|prime| prime.order).max().unwrap_or(0);

    let mut dep_calls = Vec::new();
    let mut all_primes = Vec::new();
    collect_ode_refs(&equation, Some(&dependent), &mut all_primes, &mut dep_calls);

    let mut chosen_indep: Option<(String, Span)> = explicit_indep.clone();
    let mut note_independent = |span: Span, name: &str| -> ParseResult<()> {
        validate_ode_binding(name, span, "an ODE independent variable", "x")?;
        match &chosen_indep {
            Some((existing, _)) if existing != name => {
                if explicit_indep.is_some() {
                    Err(Diagnostic {
                            span,
                            message: format!(
                                "independent variable mismatch: `ode(...)` declares `{existing}` but the equation uses `{name}`"
                            ),
                            hint: Some(format!(
                                "use `{existing}` in the equation or declare `{name}` as the independent variable, e.g. `ode(..., {dependent}, {name})`"
                            )),
                        })
                } else {
                    Err(Diagnostic {
                            span,
                            message: format!(
                                "conflicting independent variables `{existing}` and `{name}`; use one independent variable throughout the ODE"
                            ),
                            hint: Some(format!(
                                "write `{dependent}'({existing})` and `{dependent}({existing})` with the same variable"
                            )),
                        })
                }
            }
            None => {
                chosen_indep = Some((name.to_string(), span));
                Ok(())
            }
            _ => Ok(()),
        }
    };

    for prime in &primes {
        if let Some(arg) = &prime.arg {
            match arg {
                Expr::Ident { name, span } => note_independent(*span, name)?,
                other => {
                    return Err(Diagnostic {
                        span: other.span(),
                        message: format!(
                            "derivative `{dependent}'(...)` in an ODE equation must name the independent variable, e.g. `{dependent}'(x)`"
                        ),
                        hint: Some(format!(
                            "write a variable name in parentheses, or use the default `{dependent}'`"
                        )),
                    });
                }
            }
        }
    }
    for call in &dep_calls {
        if call.args.len() != 1 {
            return Err(Diagnostic {
                span: call.span,
                message: format!(
                    "dependent function `{dependent}` must be applied to the independent variable, e.g. `{dependent}(x)`"
                ),
                hint: Some(format!(
                    "write `{dependent}` or `{dependent}(x)` for the dependent function value"
                )),
            });
        }
        match &call.args[0] {
            Expr::Ident { name, span } => note_independent(*span, name)?,
            _ => {
                let indep_hint = chosen_indep
                    .as_ref()
                    .map(|(name, _)| name.as_str())
                    .unwrap_or("x");
                return Err(Diagnostic {
                    span: call.span,
                    message: format!(
                        "dependent function `{dependent}(...)` in an ODE equation must be applied to the independent variable, e.g. `{dependent}({indep_hint})`"
                    ),
                    hint: Some(
                        "write the independent variable inside the parentheses, e.g. `y(t)`, or omit the parentheses"
                            .to_string(),
                    ),
                });
            }
        }
    }
    let independent = chosen_indep
        .map(|(name, _)| name)
        .unwrap_or_else(|| "x".to_string());
    reject_internal_ode_identifiers(&equation)?;

    let mut conditions = Vec::new();
    for ic in &ics {
        let Expr::Equation { lhs, rhs, span } = ic else {
            unreachable!("initial conditions are parsed as equations");
        };
        let (derivative_order, point) = match &**lhs {
            Expr::Call { name, args, .. } if name == &dependent => {
                if args.len() != 1 {
                    return Err(Diagnostic {
                        span: lhs.span(),
                        message: initial_condition_form_message(&dependent),
                        hint: Some(format!(
                            "write an initial condition such as `{dependent}(0) == 1`"
                        )),
                    });
                }
                (0u32, args[0].clone())
            }
            Expr::Prime {
                name,
                order: ic_order,
                arg,
                ..
            } if name == &dependent => {
                let Some(arg) = arg else {
                    return Err(Diagnostic {
                        span: lhs.span(),
                        message: format!(
                            "initial condition `{dependent}'` must specify a point, e.g. `{dependent}'(0) = value`"
                        ),
                        hint: Some(format!(
                            "write an initial condition such as `{dependent}'(0) == ...`"
                        )),
                    });
                };
                if order == 1 && *ic_order == 1 {
                    return Err(Diagnostic {
                        span: *span,
                        message: format!(
                            "a first-order ODE initial condition must have the form {dependent}(point) = value, not a derivative"
                        ),
                        hint: Some(format!(
                            "write `{dependent}(0) == ...` for a first-order ODE"
                        )),
                    });
                }
                if *ic_order >= order {
                    return Err(Diagnostic {
                        span: *span,
                        message: format!(
                            "initial condition derivative order {ic_order} must be lower than the ODE order {order}"
                        ),
                        hint: Some(if order == 1 {
                            format!(
                                "use `{dependent}(0)` for a first-order ODE initial condition"
                            )
                        } else {
                            format!(
                                "use `{dependent}(0)` or `{dependent}'(0)` for a second-order ODE initial condition"
                            )
                        }),
                    });
                }
                (*ic_order, (**arg).clone())
            }
            _ => {
                return Err(Diagnostic {
                    span: lhs.span(),
                    message: initial_condition_form_message(&dependent),
                    hint: Some(format!(
                        "write an initial condition such as `{dependent}(0) == 1`"
                    )),
                });
            }
        };
        if let Some(kind) = non_scalar_argument_kind(&point) {
            return Err(Diagnostic {
                span: point.span(),
                message: format!("initial-condition point must be a scalar expression, not {kind}"),
                hint: Some("write a point such as `0`, `pi/2`, or a single variable".to_string()),
            });
        }
        if let Some(usage_span) = find_dependent_usage(&point, &dependent) {
            return Err(Diagnostic {
                span: usage_span,
                message: format!(
                    "initial-condition point must not contain the dependent function `{dependent}` or its derivatives"
                ),
                hint: Some(
                    "write the point using numbers and symbolic parameters".to_string(),
                ),
            });
        }
        reject_internal_ode_identifiers(&point)?;
        if let Some(kind) = non_scalar_argument_kind(rhs) {
            return Err(Diagnostic {
                span: rhs.span(),
                message: format!("initial-condition value must be a scalar expression, not {kind}"),
                hint: Some(format!(
                    "write an initial condition value such as `{dependent}(0) == 1`"
                )),
            });
        }
        if let Some(usage_span) = find_dependent_usage(rhs, &dependent) {
            return Err(Diagnostic {
                span: usage_span,
                message: format!(
                    "initial condition value must not contain the dependent function `{dependent}` or its derivatives"
                ),
                hint: Some(format!(
                    "write the initial condition value using numbers and symbolic parameters, e.g. `{dependent}(0) == 1`"
                )),
            });
        }
        reject_internal_ode_identifiers(rhs)?;
        conditions.push(OdeInitialCondition {
            derivative_order,
            point,
            value: (**rhs).clone(),
            span: *span,
        });
    }

    let count = conditions.len();
    if count > 0 {
        if count > order as usize {
            let extra_span = conditions[order as usize].span;
            let message = if order == 1 {
                format!(
                    "too many initial conditions: a first-order ODE expects at most 1 initial condition, found {count}"
                )
            } else {
                format!(
                    "too many initial conditions: a second-order ODE expects 2 initial conditions, found {count}"
                )
            };
            return Err(Diagnostic {
                span: extra_span,
                message,
                hint: Some("remove the extra initial condition".to_string()),
            });
        }
        if count < order as usize {
            let last_span = conditions.last().map(|ic| ic.span).unwrap_or(span);
            let ordinal = if order == 1 { "first" } else { "second" };
            let message = format!(
                "missing initial condition: a {ordinal}-order ODE needs {order} initial conditions, found {count}"
            );
            let hint = if order == 2 {
                format!(
                    "add the missing initial condition, e.g. `{dependent}'(0) == 0` for a second-order ODE"
                )
            } else {
                format!("add the missing initial condition, e.g. `{dependent}(0) == 1`")
            };
            return Err(Diagnostic {
                span: last_span,
                message,
                hint: Some(hint),
            });
        }
        if order == 2
            && count == 2
            && conditions[0].derivative_order == conditions[1].derivative_order
        {
            let derivative_order = conditions[1].derivative_order;
            let label = if derivative_order == 0 {
                dependent.clone()
            } else {
                format!("{dependent}'")
            };
            return Err(Diagnostic {
                span: conditions[1].span,
                message: format!(
                    "initial condition for `{label}` is repeated; a second-order ODE needs both `{dependent}(point)` and `{dependent}'(point)`"
                ),
                hint: Some(format!(
                    "write e.g. `{dependent}(0) == 1, {dependent}'(0) == 0`"
                )),
            });
        }
    }

    Ok(Expr::Ode {
        equation: Box::new(equation),
        dependent,
        independent,
        initial_conditions: conditions,
        order,
        span,
    })
}
impl Parser {
    pub(super) fn parse_ode_shorthand(&mut self) -> ParseResult<Expr> {
        let previous = self.allow_prime;
        self.allow_prime = true;
        let result = (|| {
            let lhs = self.parse_expr()?;
            if matches!(self.peek_kind(), Some(TokenKind::Prime)) {
                let token = self.peek().expect("peeked prime");
                return Err(malformed_prime_diagnostic(token.span));
            }
            match self.peek_kind() {
                Some(TokenKind::DoubleEquals) => {
                    self.advance();
                }
                Some(TokenKind::Equals) => {
                    let token = self.peek().expect("peeked `=`").clone();
                    return Err(Diagnostic {
                        span: token.span,
                        message: "ODE shorthand requires `==`, e.g. `y' == k*y`".to_string(),
                        hint: Some(
                            "write `==` for the ODE shorthand, or use explicit `ode(y' = k*y, y, x)`"
                                .to_string(),
                        ),
                    });
                }
                _ => {
                    return Err(Diagnostic {
                        span: lhs.span(),
                        message:
                            "prime notation is only valid in an ODE equation with `==`, e.g. `y' == k*y`"
                                .to_string(),
                        hint: Some(
                            "add `== <right-hand side>` or use explicit `ode(y' = k*y, y, x)`"
                                .to_string(),
                        ),
                    });
                }
            }
            let rhs = self.parse_expr()?;
            let equation_span = Span::new(lhs.span().start, rhs.span().end);
            let equation = Expr::Equation {
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span: equation_span,
            };
            let mut ics = Vec::new();
            loop {
                match self.peek_kind() {
                    None => break,
                    Some(TokenKind::Comma) => {
                        let comma = self.advance().expect("peeked comma");
                        match self.peek() {
                            None => {
                                return Err(Diagnostic {
                                    span: comma.span,
                                    message:
                                        "expected initial condition after `,`, found end of input"
                                            .to_string(),
                                    hint: Some(
                                        "add a condition such as `y(0) == 1`, or remove the trailing comma"
                                            .to_string(),
                                    ),
                                });
                            }
                            Some(token) if matches!(token.kind, TokenKind::Comma) => {
                                return Err(Diagnostic {
                                    span: token.span,
                                    message: "expected initial condition, found `,`".to_string(),
                                    hint: Some(
                                        "separate initial conditions with a single comma"
                                            .to_string(),
                                    ),
                                });
                            }
                            Some(_) => {}
                        }
                        let ic_lhs = self.parse_expr()?;
                        if matches!(self.peek_kind(), Some(TokenKind::Prime)) {
                            let token = self.peek().expect("peeked prime");
                            return Err(malformed_prime_diagnostic(token.span));
                        }
                        match self.peek_kind() {
                            Some(TokenKind::DoubleEquals) => {
                                self.advance();
                            }
                            Some(TokenKind::Equals) => {
                                let token = self.peek().expect("peeked `=`").clone();
                                return Err(Diagnostic {
                                    span: token.span,
                                    message:
                                        "do not mix `=` and `==`: use `==` for initial conditions in the shorthand"
                                            .to_string(),
                                    hint: Some(
                                        "write `y(0) == 1`, or use explicit `ode(y' = k*y, y, x, y(0) = 1)`"
                                            .to_string(),
                                    ),
                                });
                            }
                            Some(_) => {
                                let token = self.peek().expect("peeked token");
                                return Err(Diagnostic {
                                    span: token.span,
                                    message: format!(
                                        "expected `==` in initial condition, found `{}`",
                                        token.lexeme
                                    ),
                                    hint: Some(
                                        "write an initial condition such as `y(0) == 1`"
                                            .to_string(),
                                    ),
                                });
                            }
                            None => {
                                return Err(Diagnostic {
                                    span: self.eof_span(),
                                    message:
                                        "expected `==` in initial condition, found end of input"
                                            .to_string(),
                                    hint: Some(
                                        "write an initial condition such as `y(0) == 1`"
                                            .to_string(),
                                    ),
                                });
                            }
                        }
                        let ic_rhs = self.parse_expr()?;
                        let span = Span::new(ic_lhs.span().start, ic_rhs.span().end);
                        ics.push(Expr::Equation {
                            lhs: Box::new(ic_lhs),
                            rhs: Box::new(ic_rhs),
                            span,
                        });
                    }
                    Some(TokenKind::DoubleEquals) => {
                        let token = self.peek().expect("peeked `==`").clone();
                        return Err(Diagnostic {
                            span: token.span,
                            message: "unexpected `==` in ODE equation".to_string(),
                            hint: Some(
                                "write one equation with optional comma-separated initial conditions"
                                    .to_string(),
                            ),
                        });
                    }
                    Some(_) => {
                        let token = self.peek().expect("peeked token");
                        return Err(leftover_diagnostic(token));
                    }
                }
            }
            let mut span = equation.span();
            if let Some(last) = ics.last() {
                span = Span::new(span.start, last.span().end);
            }
            build_ode(equation, None, None, ics, span)
        })();
        self.allow_prime = previous;
        result
    }

    pub(super) fn parse_ode(&mut self, start: usize) -> ParseResult<Expr> {
        let open = self
            .advance()
            .expect("ode parser entered only when `(` is next");
        let previous = self.allow_prime;
        self.allow_prime = true;
        let result = (|| {
            match self.peek() {
                None => return Err(self.unclosed_paren(open.span)),
                Some(token) if matches!(token.kind, TokenKind::RParen) => {
                    return Err(Diagnostic {
                        span: token.span,
                        message: "expected expression, found `)`".to_string(),
                        hint: Some("write `ode(equation, y, x)` or add a matching `)`".to_string()),
                    });
                }
                Some(_) => {}
            }
            let equation_lhs = self.parse_expr()?;
            if matches!(self.peek_kind(), Some(TokenKind::Prime)) {
                let token = self.peek().expect("peeked prime");
                return Err(malformed_prime_diagnostic(token.span));
            }
            let main_op = match self.peek_kind() {
                Some(TokenKind::DoubleEquals) => {
                    self.advance();
                    true
                }
                Some(TokenKind::Equals) => {
                    self.advance();
                    false
                }
                _ => {
                    return Err(Diagnostic {
                        span: equation_lhs.span(),
                        message: "`ode(...)` expects an equation as the first argument, e.g. `ode(y' = k*y, y, x)`"
                            .to_string(),
                        hint: Some("write the equation using `=` or `==`".to_string()),
                    });
                }
            };
            let equation_rhs = self.parse_expr()?;
            let equation_span = Span::new(equation_lhs.span().start, equation_rhs.span().end);
            let equation = Expr::Equation {
                lhs: Box::new(equation_lhs),
                rhs: Box::new(equation_rhs),
                span: equation_span,
            };
            if !matches!(self.peek_kind(), Some(TokenKind::Comma)) {
                return Err(match self.peek() {
                    None => self.unclosed_paren(open.span),
                    Some(token) if matches!(token.kind, TokenKind::RParen) => Diagnostic {
                        span: token.span,
                        message: "`ode(...)` requires a dependent and independent variable, e.g. `ode(y' = k*y, y, x)`"
                            .to_string(),
                        hint: Some(
                            "add `, <dependent>, <independent>` after the equation".to_string(),
                        ),
                    },
                    Some(token) => Diagnostic {
                        span: token.span,
                        message: format!(
                            "expected `,` after equation in ode(...), found `{}`",
                            token.lexeme
                        ),
                        hint: Some("write `ode(equation, y, x)`".to_string()),
                    },
                });
            }
            self.advance();
            let (dependent, dependent_span) =
                self.parse_ode_binding_ident("dependent variable", "y")?;
            if !matches!(self.peek_kind(), Some(TokenKind::Comma)) {
                return Err(match self.peek() {
                    None => self.unclosed_paren(open.span),
                    Some(token) if matches!(token.kind, TokenKind::RParen) => Diagnostic {
                        span: token.span,
                        message: "`ode(...)` requires an independent variable after the dependent variable"
                            .to_string(),
                        hint: Some(
                            "add `, <independent>`, e.g. `ode(y' = k*y, y, x)`".to_string(),
                        ),
                    },
                    Some(token) => Diagnostic {
                        span: token.span,
                        message: format!(
                            "expected `,` after dependent variable in ode(...), found `{}`",
                            token.lexeme
                        ),
                        hint: Some("write `ode(equation, y, x)`".to_string()),
                    },
                });
            }
            self.advance();
            let (independent, independent_span) =
                self.parse_ode_binding_ident("independent variable", "x")?;
            let mut ics = Vec::new();
            while matches!(self.peek_kind(), Some(TokenKind::Comma)) {
                let comma = self.advance().expect("peeked comma");
                match self.peek() {
                    None => {
                        return Err(Diagnostic {
                            span: comma.span,
                            message: "expected initial condition after `,`, found end of input"
                                .to_string(),
                            hint: Some(
                                "add a condition such as `y(0) = 1`, or remove the trailing comma"
                                    .to_string(),
                            ),
                        });
                    }
                    Some(token) if matches!(token.kind, TokenKind::RParen) => {
                        return Err(Diagnostic {
                            span: comma.span,
                            message: "expected initial condition after `,`, found `)`"
                                .to_string(),
                            hint: Some(
                                "remove the trailing comma or add an initial condition such as `y(0) = 1`"
                                    .to_string(),
                            ),
                        });
                    }
                    Some(token) if matches!(token.kind, TokenKind::Comma) => {
                        return Err(Diagnostic {
                            span: token.span,
                            message: "expected initial condition, found `,`".to_string(),
                            hint: Some(
                                "separate initial conditions with a single comma".to_string(),
                            ),
                        });
                    }
                    Some(_) => {}
                }
                let ic_lhs = self.parse_expr()?;
                if matches!(self.peek_kind(), Some(TokenKind::Prime)) {
                    let token = self.peek().expect("peeked prime");
                    return Err(malformed_prime_diagnostic(token.span));
                }
                let (ic_op, op_span) = match self.peek_kind() {
                    Some(TokenKind::DoubleEquals) => {
                        (true, self.advance().expect("peeked `==`").span)
                    }
                    Some(TokenKind::Equals) => (false, self.advance().expect("peeked `=`").span),
                    Some(_) => {
                        let token = self.peek().expect("peeked token");
                        return Err(Diagnostic {
                            span: token.span,
                            message: format!(
                                "expected `=` or `==` in initial condition, found `{}`",
                                token.lexeme
                            ),
                            hint: Some("write an initial condition such as `y(0) = 1`".to_string()),
                        });
                    }
                    None => return Err(self.unclosed_paren(open.span)),
                };
                if ic_op != main_op {
                    return Err(Diagnostic {
                        span: op_span,
                        message: "do not mix `=` and `==` in ode(...); use the same equality operator for the equation and initial conditions"
                            .to_string(),
                        hint: Some(
                            "write every equation and initial condition with the same operator, e.g. `ode(y' = k*y, y, x, y(0) = 1)`"
                                .to_string(),
                        ),
                    });
                }
                let ic_rhs = self.parse_expr()?;
                let span = Span::new(ic_lhs.span().start, ic_rhs.span().end);
                ics.push(Expr::Equation {
                    lhs: Box::new(ic_lhs),
                    rhs: Box::new(ic_rhs),
                    span,
                });
            }
            let close = match self.peek() {
                Some(token) if matches!(token.kind, TokenKind::RParen) => {
                    self.advance().expect("peeked `)`")
                }
                Some(token) => {
                    return Err(Diagnostic {
                        span: token.span,
                        message: format!(
                            "expected `,` or `)` in ode(...), found `{}`",
                            token.lexeme
                        ),
                        hint: Some("write `ode(equation, y, x, ...)`".to_string()),
                    });
                }
                None => return Err(self.unclosed_paren(open.span)),
            };
            build_ode(
                equation,
                Some((dependent, dependent_span)),
                Some((independent, independent_span)),
                ics,
                Span::new(start, close.span.end),
            )
        })();
        self.allow_prime = previous;
        result
    }

    pub(super) fn parse_ode_binding_ident(
        &mut self,
        what: &str,
        example: &str,
    ) -> ParseResult<(String, Span)> {
        if let Some(diagnostic) = self.physical_constant_role_diagnostic(&format!("an ODE {what}"))
        {
            return Err(diagnostic);
        }
        match self.advance() {
            Some(Token {
                kind: TokenKind::Ident(name),
                span,
                ..
            }) => {
                validate_ode_binding(&name, span, &format!("an ODE {what}"), example)?;
                Ok((name, span))
            }
            Some(token) => Err(Diagnostic {
                span: token.span,
                message: format!(
                    "expected {what} identifier in `ode(...)`, found `{}`",
                    token.lexeme
                ),
                hint: Some(format!("write a single variable name such as `{example}`")),
            }),
            None => Err(Diagnostic {
                span: self.eof_span(),
                message: format!("expected {what} identifier in `ode(...)`, found end of input"),
                hint: Some(format!("write a single variable name such as `{example}`")),
            }),
        }
    }
}
