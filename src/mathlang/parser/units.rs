use super::ParseResult;
use super::Parser;
use crate::mathlang::ast::{ConversionTarget, Expr};
use crate::mathlang::diagnostics::{Diagnostic, Span};
use crate::mathlang::lexer::{Token, TokenKind};
use crate::mathlang::units::{canonicalize_unit_spelling, UnitExponent, UnitExpr};

const UNIT_EXPRESSION_HINT: &str = "write a unit such as `m`, `kg`, `m/s^2`, or `eV nm`";
const UNIT_EXPONENT_HINT: &str =
    "write an integer, signed integer, or rational exponent such as `m^2`, `s^-1`, or `m^(1/2)`";

#[derive(Clone, Copy, PartialEq, Eq)]
enum UnitParseMode {
    QuantitySuffix,
    Strict,
}

enum UnitAtomError {
    Unknown,
    ExponentOverflow,
}

impl Parser {
    pub(super) fn parse_expr_with_conversion(&mut self) -> ParseResult<Expr> {
        let expr = self.parse_expr()?;
        let Some(next) = self.peek().cloned() else {
            return Ok(expr);
        };
        match &next.kind {
            TokenKind::Ident(name) if name == "to" && self.to_is_conversion_start(&expr) => {
                self.advance();
                self.parse_conversion(&expr, "to")
            }
            TokenKind::Arrow if self.arrow_is_conversion_start(&expr) => {
                self.advance();
                self.parse_conversion(&expr, "->")
            }
            _ => Ok(expr),
        }
    }

    pub(super) fn to_stops_implicit_mul(&self, lhs: &Expr) -> bool {
        if !matches!(self.peek_kind(), Some(TokenKind::Ident(name)) if name == "to") {
            return false;
        }
        self.to_is_conversion_start(lhs)
    }

    fn to_is_conversion_start(&self, lhs: &Expr) -> bool {
        match self.peek_at(1) {
            None => expr_mentions_units(lhs),
            Some(token) => match &token.kind {
                TokenKind::Ident(name) if name == "base" || name == "optimal" => true,
                TokenKind::Ident(_) => {
                    unit_token_base_is_known(&token.lexeme) || expr_mentions_units(lhs)
                }
                TokenKind::LParen => {
                    self.parenthesized_target_starts_with_known_unit() || expr_mentions_units(lhs)
                }
                _ => false,
            },
        }
    }

    fn arrow_is_conversion_start(&self, lhs: &Expr) -> bool {
        match self.peek_at(1) {
            None => expr_mentions_units(lhs),
            Some(token) => match &token.kind {
                TokenKind::Ident(name) if name == "base" || name == "optimal" => true,
                TokenKind::Ident(_) => {
                    unit_token_base_is_known(&token.lexeme) || expr_mentions_units(lhs)
                }
                TokenKind::LParen => {
                    self.parenthesized_target_starts_with_known_unit() || expr_mentions_units(lhs)
                }
                _ => false,
            },
        }
    }

    fn parenthesized_target_starts_with_known_unit(&self) -> bool {
        let mut offset = 1usize;
        if !matches!(self.peek_kind_at(offset), Some(TokenKind::LParen)) {
            return false;
        }
        while matches!(self.peek_kind_at(offset), Some(TokenKind::LParen)) {
            offset += 1;
        }
        match self.peek_kind_at(offset) {
            Some(TokenKind::Ident(_)) => self
                .peek_at(offset)
                .is_some_and(|token| unit_token_base_is_known(&token.lexeme)),
            _ => false,
        }
    }

    fn unit_candidate_is_call(&self, offset: usize) -> bool {
        matches!(self.peek_kind_at(offset + 1), Some(TokenKind::LParen))
    }

    fn parse_conversion(&mut self, expr: &Expr, keyword: &str) -> ParseResult<Expr> {
        let Some(next) = self.peek().cloned() else {
            return Err(Diagnostic {
                span: self.eof_span(),
                message: format!(
                    "expected conversion target after `{keyword}`, found end of input"
                ),
                hint: Some(format!(
                    "write a unit target such as `{keyword} ft` or `{keyword} base`"
                )),
            });
        };

        if let TokenKind::Ident(name) = &next.kind {
            if name == "optimal" {
                let token = self.advance().expect("peeked optimal token");
                return Err(Diagnostic {
                    span: token.span,
                    message: format!("`{keyword} optimal` is not implemented yet"),
                    hint: Some(
                        "use `to base` for SI base units or convert to an explicit unit such as `to ft`"
                            .to_string(),
                    ),
                });
            }
            if name == "base" {
                let token = self.advance().expect("peeked base token");
                let span = Span::new(expr.span().start, token.span.end);
                return Ok(Expr::Conversion {
                    expr: Box::new(expr.clone()),
                    target: ConversionTarget::Base,
                    span,
                });
            }
        }

        let (unit, unit_span) = self.parse_unit_expression(UnitParseMode::Strict)?;
        let span = Span::new(expr.span().start, unit_span.end);
        Ok(Expr::Conversion {
            expr: Box::new(expr.clone()),
            target: ConversionTarget::Units(unit),
            span,
        })
    }

    pub(super) fn parse_quantity_unit_suffix(&mut self) -> ParseResult<Option<(UnitExpr, Span)>> {
        let Some(token) = self.peek() else {
            return Ok(None);
        };
        if !matches!(token.kind, TokenKind::Ident(_)) || !unit_token_base_is_known(&token.lexeme) {
            return Ok(None);
        }
        if self.unit_candidate_is_call(0) {
            return Ok(None);
        }
        let (unit, span) = self.parse_unit_expression(UnitParseMode::QuantitySuffix)?;
        Ok(Some((unit, span)))
    }

    pub(super) fn parse_unit_call(&mut self, start: usize) -> ParseResult<Expr> {
        let open = self
            .advance()
            .expect("unit call parser entered only when `(` is next");
        match self.peek() {
            None => return Err(self.unclosed_paren(open.span)),
            Some(token) if matches!(token.kind, TokenKind::RParen) => {
                return Err(Diagnostic {
                    span: token.span,
                    message: "`unit(...)` expects 1 argument, found 0".to_string(),
                    hint: Some("write `unit(m)` with one unit expression".to_string()),
                });
            }
            Some(token) if matches!(token.kind, TokenKind::Comma) => {
                return Err(expected_unit_expression_diagnostic(token));
            }
            Some(_) => {}
        }

        let (unit, _unit_span) = self.parse_unit_expression(UnitParseMode::Strict)?;

        match self.peek().cloned() {
            Some(token) if matches!(token.kind, TokenKind::RParen) => {
                self.advance();
                Ok(Expr::UnitQuantity {
                    unit,
                    span: Span::new(start, token.span.end),
                })
            }
            Some(comma) if matches!(comma.kind, TokenKind::Comma) => {
                let found = self.count_unit_call_arguments();
                let span = match self.peek_at(1) {
                    Some(token) => token.span,
                    None => comma.span,
                };
                Err(Diagnostic {
                    span,
                    message: format!("`unit(...)` expects 1 argument, found {found}"),
                    hint: Some("write `unit(m)` with one unit expression".to_string()),
                })
            }
            Some(token) => Err(unexpected_unit_token_diagnostic(&token)),
            None => Err(self.unclosed_paren(open.span)),
        }
    }

    fn count_unit_call_arguments(&self) -> usize {
        let mut depth = 0usize;
        let mut count = 1usize;
        for token in &self.tokens[self.pos..] {
            match token.kind {
                TokenKind::LParen => depth += 1,
                TokenKind::RParen => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                }
                TokenKind::Comma if depth == 0 => count += 1,
                _ => {}
            }
        }
        count
    }

    fn parse_unit_expression(&mut self, mode: UnitParseMode) -> ParseResult<(UnitExpr, Span)> {
        let (mut lhs, first_span) = self.parse_unit_factor(mode)?;
        let start = first_span.start;
        let mut end = first_span.end;

        while let Some(token) = self.peek().cloned() {
            match token.kind {
                TokenKind::Slash | TokenKind::Star => {
                    let is_slash = matches!(token.kind, TokenKind::Slash);
                    if mode == UnitParseMode::QuantitySuffix {
                        match self.peek_at(1) {
                            Some(next)
                                if matches!(next.kind, TokenKind::Ident(_))
                                    && unit_token_base_is_known(&next.lexeme)
                                    && !self.unit_candidate_is_call(1) => {}
                            Some(next) if matches!(next.kind, TokenKind::LParen) => {
                                let saved = self.pos;
                                self.advance();
                                match self.parse_unit_factor(UnitParseMode::QuantitySuffix) {
                                    Ok((rhs, rhs_span)) => {
                                        let combined = if is_slash {
                                            lhs.divided_by(&rhs)
                                        } else {
                                            lhs.multiply(&rhs)
                                        };
                                        let Some(combined) = combined else {
                                            return Err(unit_exponent_too_large_diagnostic(
                                                rhs_span,
                                            ));
                                        };
                                        lhs = combined;
                                        end = rhs_span.end;
                                        continue;
                                    }
                                    Err(_) => {
                                        self.pos = saved;
                                        break;
                                    }
                                }
                            }
                            _ => break,
                        }
                    }
                    self.advance();
                    let (rhs, rhs_span) = self.parse_unit_factor(mode)?;
                    let combined = if is_slash {
                        lhs.divided_by(&rhs)
                    } else {
                        lhs.multiply(&rhs)
                    };
                    let Some(combined) = combined else {
                        return Err(unit_exponent_too_large_diagnostic(rhs_span));
                    };
                    lhs = combined;
                    end = rhs_span.end;
                }
                TokenKind::Ident(_) => {
                    if mode == UnitParseMode::QuantitySuffix
                        && (!unit_token_base_is_known(&token.lexeme)
                            || self.unit_candidate_is_call(0))
                    {
                        break;
                    }
                    let (rhs, rhs_span) = self.parse_unit_factor(mode)?;
                    let Some(combined) = lhs.multiply(&rhs) else {
                        return Err(unit_exponent_too_large_diagnostic(rhs_span));
                    };
                    lhs = combined;
                    end = rhs_span.end;
                }
                TokenKind::LParen if mode == UnitParseMode::Strict => {
                    let (rhs, rhs_span) = self.parse_unit_factor(mode)?;
                    let Some(combined) = lhs.multiply(&rhs) else {
                        return Err(unit_exponent_too_large_diagnostic(rhs_span));
                    };
                    lhs = combined;
                    end = rhs_span.end;
                }
                _ => break,
            }
        }

        Ok((lhs, Span::new(start, end)))
    }

    fn parse_unit_factor(&mut self, _mode: UnitParseMode) -> ParseResult<(UnitExpr, Span)> {
        let Some(token) = self.peek().cloned() else {
            return Err(Diagnostic {
                span: self.eof_span(),
                message: "expected unit expression, found end of input".to_string(),
                hint: Some(UNIT_EXPRESSION_HINT.to_string()),
            });
        };

        match &token.kind {
            TokenKind::Ident(_) => {
                let (canonical, shorthand) = match parse_unit_atom_token(&token) {
                    Ok(atom) => atom,
                    Err(UnitAtomError::Unknown) => {
                        return Err(unknown_unit_diagnostic(&token));
                    }
                    Err(UnitAtomError::ExponentOverflow) => {
                        return Err(unit_exponent_too_large_diagnostic(token.span));
                    }
                };
                self.advance();
                let mut exponent = shorthand
                    .map(UnitExponent::from_int)
                    .unwrap_or_else(|| UnitExponent::from_int(1));
                let mut end = token.span.end;

                if shorthand.is_none() {
                    if let Some((minus, number)) = self.adjacent_negative_shorthand(token.span) {
                        let TokenKind::Number(value) = &number.kind else {
                            unreachable!("adjacent_negative_shorthand requires a number token");
                        };
                        let magnitude = value
                            .parse::<i64>()
                            .map_err(|_| unit_exponent_too_large_diagnostic(number.span))?;
                        self.advance();
                        self.advance();
                        exponent = UnitExponent::from_int(-magnitude);
                        end = number.span.end;
                        let _ = minus;
                    }
                }

                if matches!(self.peek_kind(), Some(TokenKind::Caret)) {
                    let caret = self.advance().expect("peeked caret");
                    let (caret_exponent, caret_end) = self.parse_unit_caret_exponent()?;
                    let Some(combined) = exponent.multiplied_by(caret_exponent) else {
                        return Err(unit_exponent_too_large_diagnostic(Span::new(
                            caret.span.start,
                            caret_end,
                        )));
                    };
                    exponent = combined;
                    end = caret_end;
                }

                let unit = if exponent.is_zero() {
                    UnitExpr::dimensionless()
                } else {
                    UnitExpr::single(canonical, exponent)
                };
                Ok((unit, Span::new(token.span.start, end)))
            }
            TokenKind::LParen => {
                let open = self.advance().expect("peeked `(`");
                if let Some(next) = self.peek() {
                    if matches!(next.kind, TokenKind::RParen) {
                        return Err(expected_unit_expression_diagnostic(next));
                    }
                }
                let (mut unit, _inner_span) = self.parse_unit_expression(UnitParseMode::Strict)?;
                let close = match self.peek().cloned() {
                    Some(token) if matches!(token.kind, TokenKind::RParen) => {
                        self.advance();
                        token
                    }
                    Some(token) => {
                        return Err(Diagnostic {
                            span: token.span,
                            message: format!(
                                "expected `)` in unit expression, found `{}`",
                                token.lexeme
                            ),
                            hint: Some("add a matching `)`".to_string()),
                        });
                    }
                    None => return Err(self.unclosed_paren(open.span)),
                };
                let mut end = close.span.end;
                if matches!(self.peek_kind(), Some(TokenKind::Caret)) {
                    let caret = self.advance().expect("peeked caret");
                    let (exponent, caret_end) = self.parse_unit_caret_exponent()?;
                    let Some(powered) = unit.pow(exponent) else {
                        return Err(unit_exponent_too_large_diagnostic(Span::new(
                            caret.span.start,
                            caret_end,
                        )));
                    };
                    unit = powered;
                    end = caret_end;
                }
                Ok((unit, Span::new(open.span.start, end)))
            }
            _ => Err(expected_unit_expression_diagnostic(&token)),
        }
    }

    fn adjacent_negative_shorthand(&self, atom_span: Span) -> Option<(Token, Token)> {
        let minus = self.peek()?.clone();
        if !matches!(minus.kind, TokenKind::Minus) || minus.span.start != atom_span.end {
            return None;
        }
        let number = self.peek_at(1)?.clone();
        if number.span.start != minus.span.end {
            return None;
        }
        let TokenKind::Number(value) = &number.kind else {
            return None;
        };
        if !value.chars().all(|ch| ch.is_ascii_digit()) {
            return None;
        }
        Some((minus, number))
    }

    fn parse_unit_caret_exponent(&mut self) -> ParseResult<(UnitExponent, usize)> {
        let Some(next) = self.peek().cloned() else {
            return Err(Diagnostic {
                span: self.eof_span(),
                message: "expected a unit exponent after `^`, found end of input".to_string(),
                hint: Some(UNIT_EXPONENT_HINT.to_string()),
            });
        };

        let mut outer_sign = 1i64;
        if matches!(next.kind, TokenKind::Plus | TokenKind::Minus) {
            let token = self.advance().expect("peeked sign token");
            if matches!(token.kind, TokenKind::Minus) {
                outer_sign = -1;
            }
        }

        let Some(token) = self.peek().cloned() else {
            return Err(Diagnostic {
                span: self.eof_span(),
                message: "expected a unit exponent after `^`, found end of input".to_string(),
                hint: Some(UNIT_EXPONENT_HINT.to_string()),
            });
        };

        match &token.kind {
            TokenKind::Number(value) => {
                if !value.chars().all(|ch| ch.is_ascii_digit()) {
                    return Err(integer_unit_exponent_diagnostic(&token));
                }
                let magnitude = value
                    .parse::<i64>()
                    .map_err(|_| unit_exponent_too_large_diagnostic(token.span))?;
                let signed = outer_sign
                    .checked_mul(magnitude)
                    .ok_or_else(|| unit_exponent_too_large_diagnostic(token.span))?;
                self.advance();
                Ok((
                    UnitExponent::new(signed, 1).expect("denominator is one"),
                    token.span.end,
                ))
            }
            TokenKind::LParen => {
                let open = self.advance().expect("peeked `(`");
                let (numerator, _) = self.parse_unit_parenthesized_integer(&open)?;
                let numerator = outer_sign
                    .checked_mul(numerator)
                    .ok_or_else(|| unit_exponent_too_large_diagnostic(token.span))?;
                let denominator = if matches!(self.peek_kind(), Some(TokenKind::Slash)) {
                    self.advance();
                    let (denominator, denominator_span) =
                        self.parse_unit_parenthesized_integer(&open)?;
                    if denominator == 0 {
                        return Err(Diagnostic {
                            span: denominator_span,
                            message: "unit exponent denominator cannot be zero".to_string(),
                            hint: Some(UNIT_EXPONENT_HINT.to_string()),
                        });
                    }
                    denominator
                } else {
                    1
                };
                let close = match self.peek().cloned() {
                    Some(token) if matches!(token.kind, TokenKind::RParen) => {
                        self.advance();
                        token
                    }
                    Some(token) => {
                        return Err(Diagnostic {
                            span: token.span,
                            message: format!(
                                "expected `)` in unit exponent, found `{}`",
                                token.lexeme
                            ),
                            hint: Some(UNIT_EXPONENT_HINT.to_string()),
                        });
                    }
                    None => return Err(self.unclosed_paren(open.span)),
                };
                let exponent = UnitExponent::new(numerator, denominator)
                    .ok_or_else(|| unit_exponent_too_large_diagnostic(token.span))?;
                Ok((exponent, close.span.end))
            }
            _ => Err(expected_unit_exponent_diagnostic(&token)),
        }
    }

    fn parse_unit_parenthesized_integer(&mut self, open: &Token) -> ParseResult<(i64, Span)> {
        let Some(first) = self.peek().cloned() else {
            return Err(Diagnostic {
                span: self.eof_span(),
                message: "expected a unit exponent after `^`, found end of input".to_string(),
                hint: Some(UNIT_EXPONENT_HINT.to_string()),
            });
        };
        let mut sign = 1i64;
        if matches!(first.kind, TokenKind::Plus | TokenKind::Minus) {
            let token = self.advance().expect("peeked sign token");
            if matches!(token.kind, TokenKind::Minus) {
                sign = -1;
            }
        }
        let Some(token) = self.peek().cloned() else {
            return Err(Diagnostic {
                span: self.eof_span(),
                message: "expected a unit exponent after `^`, found end of input".to_string(),
                hint: Some(UNIT_EXPONENT_HINT.to_string()),
            });
        };
        let TokenKind::Number(value) = &token.kind else {
            return Err(expected_unit_exponent_diagnostic(&token));
        };
        if !value.chars().all(|ch| ch.is_ascii_digit()) {
            return Err(integer_unit_exponent_diagnostic(&token));
        }
        let magnitude = value
            .parse::<i64>()
            .map_err(|_| unit_exponent_too_large_diagnostic(token.span))?;
        let signed = sign
            .checked_mul(magnitude)
            .ok_or_else(|| unit_exponent_too_large_diagnostic(token.span))?;
        self.advance();
        let span = token.span;
        let _ = open;
        Ok((signed, span))
    }
}

fn expr_mentions_units(expr: &Expr) -> bool {
    match expr {
        Expr::Quantity { .. } | Expr::UnitQuantity { .. } | Expr::Conversion { .. } => true,
        Expr::Number { .. } | Expr::Ident { .. } | Expr::PhysicalConstant { .. } => false,
        Expr::Unary { expr, .. }
        | Expr::Factorial { expr, .. }
        | Expr::Derivative { expr, .. }
        | Expr::Transform { expr, .. } => expr_mentions_units(expr),
        Expr::Binary { lhs, rhs, .. } | Expr::Equation { lhs, rhs, .. } => {
            expr_mentions_units(lhs) || expr_mentions_units(rhs)
        }
        Expr::Call { args, .. } => args.iter().any(expr_mentions_units),
        Expr::Integral {
            integrand,
            lower,
            upper,
            ..
        } => {
            expr_mentions_units(integrand)
                || lower.as_deref().is_some_and(expr_mentions_units)
                || upper.as_deref().is_some_and(expr_mentions_units)
        }
        Expr::Limit { target, expr, .. } => {
            expr_mentions_units(target) || expr_mentions_units(expr)
        }
        Expr::SumProduct {
            expr, lower, upper, ..
        } => expr_mentions_units(expr) || expr_mentions_units(lower) || expr_mentions_units(upper),
        Expr::Plot {
            expr, lower, upper, ..
        } => {
            expr_mentions_units(expr)
                || lower.as_deref().is_some_and(expr_mentions_units)
                || upper.as_deref().is_some_and(expr_mentions_units)
        }
        Expr::Taylor { expr, point, .. } => {
            expr_mentions_units(expr) || point.as_deref().is_some_and(expr_mentions_units)
        }
        Expr::NInt {
            expr, lower, upper, ..
        }
        | Expr::FindRoot {
            expr, lower, upper, ..
        } => expr_mentions_units(expr) || expr_mentions_units(lower) || expr_mentions_units(upper),
        Expr::NSolve {
            equation, guess, ..
        } => expr_mentions_units(equation) || expr_mentions_units(guess),
        Expr::Vector { items, .. } => items.iter().any(expr_mentions_units),
        Expr::Matrix { rows, .. } => rows.iter().flatten().any(expr_mentions_units),
        Expr::EquationList { equations, .. } => equations.iter().any(expr_mentions_units),
        Expr::Prime { arg, .. } => arg.as_deref().is_some_and(expr_mentions_units),
        Expr::Ode {
            equation,
            initial_conditions,
            ..
        } => {
            expr_mentions_units(equation)
                || initial_conditions
                    .iter()
                    .any(|ic| expr_mentions_units(&ic.point) || expr_mentions_units(&ic.value))
        }
        Expr::Pde { equation, .. } => expr_mentions_units(equation),
    }
}

fn split_trailing_digits(raw: &str) -> (&str, Option<&str>) {
    let bytes = raw.as_bytes();
    let mut index = bytes.len();
    while index > 0 && bytes[index - 1].is_ascii_digit() {
        index -= 1;
    }
    if index == bytes.len() || index == 0 {
        (raw, None)
    } else {
        (&raw[..index], Some(&raw[index..]))
    }
}

fn unit_token_base_is_known(raw: &str) -> bool {
    let (base, _) = split_trailing_digits(raw);
    !base.is_empty() && canonicalize_unit_spelling(base).is_some()
}

fn parse_unit_atom_token(token: &Token) -> Result<(String, Option<i64>), UnitAtomError> {
    let (base, digits) = split_trailing_digits(&token.lexeme);
    if base.is_empty() {
        return Err(UnitAtomError::Unknown);
    }
    let Some(canonical) = canonicalize_unit_spelling(base) else {
        return Err(UnitAtomError::Unknown);
    };
    let exponent = match digits {
        None => None,
        Some(digits) => Some(
            digits
                .parse::<i64>()
                .map_err(|_| UnitAtomError::ExponentOverflow)?,
        ),
    };
    Ok((canonical, exponent))
}

fn unknown_unit_diagnostic(token: &Token) -> Diagnostic {
    Diagnostic {
        span: token.span,
        message: format!("unknown unit `{}`", token.lexeme),
        hint: Some(
            "use a supported unit such as `m`, `kg`, `s`, `ft`, `eV`, or `J/(kg K)`".to_string(),
        ),
    }
}

fn expected_unit_expression_diagnostic(token: &Token) -> Diagnostic {
    Diagnostic {
        span: token.span,
        message: format!("expected unit expression, found `{}`", token.lexeme),
        hint: Some(UNIT_EXPRESSION_HINT.to_string()),
    }
}

fn unexpected_unit_token_diagnostic(token: &Token) -> Diagnostic {
    Diagnostic {
        span: token.span,
        message: format!("unexpected `{}` in unit expression", token.lexeme),
        hint: Some(
            "combine units with `*`, `/`, spaces, or parentheses, e.g. `kg m/s^2`".to_string(),
        ),
    }
}

fn expected_unit_exponent_diagnostic(token: &Token) -> Diagnostic {
    Diagnostic {
        span: token.span,
        message: format!(
            "expected a unit exponent after `^`, found `{}`",
            token.lexeme
        ),
        hint: Some(UNIT_EXPONENT_HINT.to_string()),
    }
}

fn integer_unit_exponent_diagnostic(token: &Token) -> Diagnostic {
    Diagnostic {
        span: token.span,
        message: format!(
            "unit exponent must be an integer or rational, found `{}`",
            token.lexeme
        ),
        hint: Some(UNIT_EXPONENT_HINT.to_string()),
    }
}

fn unit_exponent_too_large_diagnostic(span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: "unit exponent is too large".to_string(),
        hint: Some(UNIT_EXPONENT_HINT.to_string()),
    }
}
