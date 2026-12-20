use super::helpers::*;
use super::ode::find_internal_ode_identifier;
use super::ParseResult;
use super::Parser;
use crate::mathlang::ast::*;
use crate::mathlang::diagnostics::{Diagnostic, Span};
use crate::mathlang::lexer::{Token, TokenKind};
use crate::mathlang::names::*;

/// Contextual PDE trigger: a top-level `==` equation with no top-level prime
/// containing at least one `base_<suffix>` identifier whose suffix uses only
/// `x`, `y`, `z`, `t`.
pub(super) fn has_top_level_pde_equation(tokens: &[Token]) -> bool {
    let mut depth = 0usize;
    let mut has_double_equals = false;
    let mut has_prime = false;
    let mut has_suffix_identifier = false;
    for token in tokens {
        match &token.kind {
            TokenKind::LParen | TokenKind::LBracket => depth += 1,
            TokenKind::RParen | TokenKind::RBracket => depth = depth.saturating_sub(1),
            TokenKind::Prime if depth == 0 => has_prime = true,
            TokenKind::DoubleEquals if depth == 0 => has_double_equals = true,
            TokenKind::Ident(name) if split_pde_suffix_identifier(name).is_some() => {
                has_suffix_identifier = true;
            }
            _ => {}
        }
    }
    has_double_equals && !has_prime && has_suffix_identifier
}

pub(super) fn single_equals_pde_diagnostic(tokens: &[Token]) -> Option<Diagnostic> {
    let mut depth = 0usize;
    let mut single_equals = None;
    let mut has_double_equals = false;
    let mut has_prime = false;
    let mut has_suffix_identifier = false;
    for token in tokens {
        match &token.kind {
            TokenKind::LParen | TokenKind::LBracket => depth += 1,
            TokenKind::RParen | TokenKind::RBracket => depth = depth.saturating_sub(1),
            TokenKind::Prime if depth == 0 => has_prime = true,
            TokenKind::DoubleEquals if depth == 0 => has_double_equals = true,
            TokenKind::Equals if depth == 0 && single_equals.is_none() => {
                single_equals = Some(token.span)
            }
            TokenKind::Ident(name) if split_pde_suffix_identifier(name).is_some() => {
                has_suffix_identifier = true;
            }
            _ => {}
        }
    }
    if has_double_equals || has_prime || !has_suffix_identifier {
        return None;
    }
    let span = single_equals?;
    Some(Diagnostic {
        span,
        message: "PDE shorthand requires `==`, e.g. `u_t + c*u_x == 0`".to_string(),
        hint: Some(
            "write `==` for a top-level PDE equation, or use raw `sage:` for unsupported forms"
                .to_string(),
        ),
    })
}
pub(super) fn pde_leftover_diagnostic(token: &Token) -> Diagnostic {
    if matches!(token.kind, TokenKind::Comma) {
        Diagnostic {
            span: token.span,
            message: "initial and boundary conditions are not supported for PDEs yet".to_string(),
            hint: Some(
                "solve the PDE without initial or boundary conditions, or use raw `sage:` for unsupported forms"
                    .to_string(),
            ),
        }
    } else if matches!(token.kind, TokenKind::DoubleEquals) {
        Diagnostic {
            span: token.span,
            message: "unexpected `==` in PDE equation".to_string(),
            hint: Some("write one PDE equation without initial or boundary conditions".to_string()),
        }
    } else {
        leftover_diagnostic(token)
    }
}
pub(super) fn validate_pde_binding(name: &str, span: Span) -> ParseResult<()> {
    if is_imaginary_unit_name(name) {
        Err(imaginary_unit_binding_diagnostic(
            name,
            span,
            "a PDE dependent variable",
        ))
    } else if is_reserved_constant_name(name) {
        let hint = if name.starts_with("__") {
            "names starting with `__` are reserved for internal use; choose another variable name, e.g. `u`"
                .to_string()
        } else {
            "choose another variable name, e.g. `u`".to_string()
        };
        Err(Diagnostic {
            span,
            message: format!(
                "`{name}` is a built-in or reserved name and cannot be used as a PDE dependent variable"
            ),
            hint: Some(hint),
        })
    } else {
        Ok(())
    }
}
pub(super) fn reject_internal_pde_identifiers(expr: &Expr) -> ParseResult<()> {
    if let Some((name, span)) = find_internal_ode_identifier(expr) {
        return Err(Diagnostic {
            span,
            message: format!(
                "`{name}` is a built-in or reserved name and cannot be used in a PDE equation"
            ),
            hint: Some(
                "names starting with `__` are reserved for internal use; choose another name, e.g. `u_t`"
                    .to_string(),
            ),
        });
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PdeOccurrenceKind {
    Ident,
    Call,
}

pub(super) struct PdeOccurrence {
    name: String,
    span: Span,
    kind: PdeOccurrenceKind,
}

pub(super) fn collect_pde_occurrences(expr: &Expr, occurrences: &mut Vec<PdeOccurrence>) {
    match expr {
        Expr::Number { .. } => {}
        Expr::Ident { name, span } => occurrences.push(PdeOccurrence {
            name: name.clone(),
            span: *span,
            kind: PdeOccurrenceKind::Ident,
        }),
        Expr::Unary { expr, .. } => collect_pde_occurrences(expr, occurrences),
        Expr::Factorial { expr, .. } => collect_pde_occurrences(expr, occurrences),
        Expr::Binary { lhs, rhs, .. } | Expr::Equation { lhs, rhs, .. } => {
            collect_pde_occurrences(lhs, occurrences);
            collect_pde_occurrences(rhs, occurrences);
        }
        Expr::Call { name, args, span } => {
            occurrences.push(PdeOccurrence {
                name: name.clone(),
                span: *span,
                kind: PdeOccurrenceKind::Call,
            });
            for arg in args {
                collect_pde_occurrences(arg, occurrences);
            }
        }
        Expr::Integral {
            integrand,
            lower,
            upper,
            ..
        } => {
            collect_pde_occurrences(integrand, occurrences);
            if let Some(lower) = lower {
                collect_pde_occurrences(lower, occurrences);
            }
            if let Some(upper) = upper {
                collect_pde_occurrences(upper, occurrences);
            }
        }
        Expr::Derivative { expr, .. } => collect_pde_occurrences(expr, occurrences),
        Expr::Limit { target, expr, .. } => {
            collect_pde_occurrences(target, occurrences);
            collect_pde_occurrences(expr, occurrences);
        }
        Expr::SumProduct {
            expr, lower, upper, ..
        } => {
            collect_pde_occurrences(expr, occurrences);
            collect_pde_occurrences(lower, occurrences);
            collect_pde_occurrences(upper, occurrences);
        }
        Expr::Plot {
            expr, lower, upper, ..
        } => {
            collect_pde_occurrences(expr, occurrences);
            if let Some(lower) = lower {
                collect_pde_occurrences(lower, occurrences);
            }
            if let Some(upper) = upper {
                collect_pde_occurrences(upper, occurrences);
            }
        }
        Expr::Taylor { expr, point, .. } => {
            collect_pde_occurrences(expr, occurrences);
            if let Some(point) = point {
                collect_pde_occurrences(point, occurrences);
            }
        }
        Expr::NInt {
            expr, lower, upper, ..
        }
        | Expr::FindRoot {
            expr, lower, upper, ..
        } => {
            collect_pde_occurrences(expr, occurrences);
            collect_pde_occurrences(lower, occurrences);
            collect_pde_occurrences(upper, occurrences);
        }
        Expr::NSolve {
            equation, guess, ..
        } => {
            collect_pde_occurrences(equation, occurrences);
            collect_pde_occurrences(guess, occurrences);
        }
        Expr::Vector { items, .. } => {
            for item in items {
                collect_pde_occurrences(item, occurrences);
            }
        }
        Expr::Matrix { rows, .. } => {
            for row in rows {
                for entry in row {
                    collect_pde_occurrences(entry, occurrences);
                }
            }
        }
        Expr::EquationList { equations, .. } => {
            for equation in equations {
                collect_pde_occurrences(equation, occurrences);
            }
        }
        Expr::Prime { arg, .. } => {
            if let Some(arg) = arg {
                collect_pde_occurrences(arg, occurrences);
            }
        }
        Expr::PhysicalConstant { .. } => {}
        Expr::Ode { .. } | Expr::Pde { .. } => {}
        Expr::Transform { expr, .. } => collect_pde_occurrences(expr, occurrences),
        Expr::Quantity { value, .. } => collect_pde_occurrences(value, occurrences),
        Expr::Conversion { expr, .. } => collect_pde_occurrences(expr, occurrences),
        Expr::UnitQuantity { .. } => {}
    }
}

pub(super) fn build_pde(equation: Expr, span: Span) -> ParseResult<Expr> {
    let Expr::Equation {
        ref lhs, ref rhs, ..
    } = equation
    else {
        unreachable!("PDE expression is always an equation");
    };
    for side in [lhs.as_ref(), rhs.as_ref()] {
        if let Some(kind) = non_scalar_argument_kind(side) {
            return Err(Diagnostic {
                span: side.span(),
                message: format!("PDE equation sides must be scalar expressions, not {kind}"),
                hint: Some("write a scalar PDE such as `u_t + c*u_x == 0`".to_string()),
            });
        }
    }
    reject_internal_pde_identifiers(&equation)?;

    let mut occurrences = Vec::new();
    collect_pde_occurrences(&equation, &mut occurrences);
    let Some(first) = occurrences
        .iter()
        .find(|occ| split_pde_suffix_identifier(&occ.name).is_some())
    else {
        return Err(Diagnostic {
            span,
            message: "PDE solving needs at least one partial derivative term such as `u_t`"
                .to_string(),
            hint: Some("write a PDE such as `u_t + c*u_x == 0`".to_string()),
        });
    };
    let (dependent, _) =
        split_pde_suffix_identifier(&first.name).expect("first PDE occurrence has a valid suffix");
    validate_pde_binding(dependent, first.span)?;

    let mut letters = Vec::new();
    let mut order = 0u32;
    let dependent_prefix = format!("{dependent}_");
    for occurrence in &occurrences {
        if let Some((base, suffix)) = split_pde_suffix_identifier(&occurrence.name) {
            validate_pde_binding(base, occurrence.span)?;
            if base != dependent {
                return Err(Diagnostic {
                    span: occurrence.span,
                    message: format!(
                        "multiple dependent fields `{dependent}` and `{base}` in one PDE equation; use a single dependent function such as `{dependent}`"
                    ),
                    hint: Some(format!(
                        "enter one PDE at a time with one dependent function such as `{dependent}`"
                    )),
                });
            }
            if occurrence.kind == PdeOccurrenceKind::Call {
                return Err(Diagnostic {
                    span: occurrence.span,
                    message: format!(
                        "`{}` is a PDE derivative term and cannot be used as a function call",
                        occurrence.name
                    ),
                    hint: Some(format!(
                        "write the derivative term directly, e.g. `{dependent}_{suffix}` without parentheses"
                    )),
                });
            }
            for ch in suffix.chars() {
                if !letters.contains(&ch) {
                    letters.push(ch);
                }
            }
            order = order.max(suffix.chars().count() as u32);
            continue;
        }
        if let Some(rest) = occurrence.name.strip_prefix(&dependent_prefix) {
            let message = if rest.is_empty() {
                format!(
                    "`{}` has an empty PDE suffix; suffixes must use one or more letters from x, y, z, t",
                    occurrence.name
                )
            } else {
                format!(
                    "malformed PDE suffix `{rest}` on `{}`; suffixes may use only letters x, y, z, t",
                    occurrence.name
                )
            };
            return Err(Diagnostic {
                span: occurrence.span,
                message,
                hint: Some(format!(
                    "write derivative terms such as `{dependent}_t` or `{dependent}_xx` (suffix letters x, y, z, t)"
                )),
            });
        }
        if occurrence.name == dependent && occurrence.kind == PdeOccurrenceKind::Call {
            return Err(Diagnostic {
                span: occurrence.span,
                message: format!(
                    "PDE shorthand does not use explicit function calls like `{dependent}(...)`; write bare `{dependent}` for the function value or suffix partials such as `{dependent}_t`"
                ),
                hint: Some("write a PDE such as `u_t + c*u_x == 0`".to_string()),
            });
        }
    }

    let mut independent: Vec<String> = PDE_VARIABLES
        .iter()
        .filter(|variable| {
            variable
                .chars()
                .next()
                .is_some_and(|ch| letters.contains(&ch))
        })
        .map(|variable| (*variable).to_string())
        .collect();
    if independent == vec!["t".to_string()] {
        independent.insert(0, "x".to_string());
    }

    Ok(Expr::Pde {
        equation: Box::new(equation),
        dependent: dependent.to_string(),
        independent,
        order,
        span,
    })
}
impl Parser {
    pub(super) fn parse_pde_shorthand(&mut self) -> ParseResult<Expr> {
        let lhs = self.parse_expr()?;
        match self.peek_kind() {
            Some(TokenKind::DoubleEquals) => {
                self.advance();
            }
            Some(TokenKind::Equals) => {
                let token = self.peek().expect("peeked `=`").clone();
                return Err(Diagnostic {
                    span: token.span,
                    message: "PDE shorthand requires `==`, e.g. `u_t + c*u_x == 0`".to_string(),
                    hint: Some(
                        "write `==` for a top-level PDE equation, or use raw `sage:` for unsupported forms"
                            .to_string(),
                    ),
                });
            }
            Some(_) => {
                let token = self.peek().expect("peeked token").clone();
                return Err(Diagnostic {
                    span: token.span,
                    message: format!("expected `==` in PDE equation, found `{}`", token.lexeme),
                    hint: Some("write one equation such as `u_t + c*u_x == 0`".to_string()),
                });
            }
            None => {
                return Err(Diagnostic {
                    span: self.eof_span(),
                    message: "expected `==` in PDE equation, found end of input".to_string(),
                    hint: Some("write one equation such as `u_t + c*u_x == 0`".to_string()),
                });
            }
        }
        let rhs = self.parse_expr()?;
        if let Some(token) = self.peek() {
            return Err(pde_leftover_diagnostic(token));
        }
        let equation_span = Span::new(lhs.span().start, rhs.span().end);
        let equation = Expr::Equation {
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
            span: equation_span,
        };
        build_pde(equation, equation_span)
    }
}
