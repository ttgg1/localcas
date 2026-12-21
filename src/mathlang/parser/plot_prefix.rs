use std::ops::Range;

use super::helpers::*;
use super::units::{expr_mentions_units, unit_token_base_is_known};
use super::{ParseResult, Parser};
use crate::mathlang::ast::*;
use crate::mathlang::diagnostics::{Diagnostic, Span};
use crate::mathlang::lexer::{Token, TokenKind};
use crate::mathlang::names::is_imaginary_unit_name;

pub(super) fn is_prefix_plot_input(tokens: &[Token]) -> bool {
    matches!(
        tokens.first(),
        Some(Token {
            kind: TokenKind::Ident(name),
            ..
        }) if name == "plot"
    ) && !matches!(
        tokens.get(1).map(|token| &token.kind),
        Some(TokenKind::LParen)
    )
}

impl Parser {
    pub(super) fn parse_plot_prefix(&mut self) -> ParseResult<Expr> {
        let plot_token = self
            .advance()
            .expect("prefix plot parser entered only when `plot` is first");
        let start = plot_token.span.start;
        let after_plot = self.pos;
        if after_plot >= self.tokens.len() {
            return Err(plot_prefix_usage_diagnostic(self.eof_span()));
        }
        if let Some(split) = self.find_plot_prefix_dotdot_split(after_plot) {
            return self.finish_plot_prefix(start, split);
        }
        if let Some(split) = self.find_plot_prefix_space_split(after_plot) {
            return self.finish_plot_prefix(start, split);
        }
        self.parse_plot_prefix_fallback(start, after_plot)
    }

    fn find_plot_prefix_dotdot_split(&self, after_plot: usize) -> Option<PlotPrefixSplit> {
        let tokens = &self.tokens;
        let n = tokens.len();
        let upper_start = scan_bound_atom_start(tokens, after_plot, n)?;
        let mut depth = 0usize;
        let mut dotdots = Vec::new();
        for (index, token) in tokens.iter().enumerate().skip(after_plot) {
            match token.kind {
                TokenKind::LParen | TokenKind::LBracket => depth += 1,
                TokenKind::RParen | TokenKind::RBracket => depth = depth.saturating_sub(1),
                TokenKind::DotDot if depth == 0 => dotdots.push(index),
                _ => {}
            }
        }
        for dot in dotdots.into_iter().rev() {
            if upper_start != dot + 1 {
                continue;
            }
            let Some(lower_start) = scan_bound_atom_start(tokens, after_plot, dot) else {
                continue;
            };
            if lower_start <= after_plot {
                continue;
            }
            if self.plot_expression_slice_ok(after_plot, lower_start) {
                return Some(PlotPrefixSplit {
                    expression: after_plot..lower_start,
                    lower: lower_start..dot,
                    upper: upper_start..n,
                });
            }
        }
        None
    }

    fn find_plot_prefix_space_split(&self, after_plot: usize) -> Option<PlotPrefixSplit> {
        let tokens = &self.tokens;
        let n = tokens.len();
        let upper_start = scan_bound_atom_start(tokens, after_plot, n)?;
        let lower_start = scan_bound_atom_start(tokens, after_plot, upper_start)?;
        if lower_start <= after_plot {
            return None;
        }
        if !self.plot_expression_slice_ok(after_plot, lower_start) {
            return None;
        }
        Some(PlotPrefixSplit {
            expression: after_plot..lower_start,
            lower: lower_start..upper_start,
            upper: upper_start..n,
        })
    }

    fn plot_expression_slice_ok(&self, start: usize, end: usize) -> bool {
        let mut parser = Parser::for_slice(
            self.tokens[start..end].to_vec(),
            self.tokens[end].span.start,
        );
        parser.stop_adjacent_numbers = true;
        parser.parse_expr().is_ok() && parser.peek().is_none()
    }

    fn finish_plot_prefix(&self, start: usize, split: PlotPrefixSplit) -> ParseResult<Expr> {
        let expression = self.parse_plot_prefix_expression(&split.expression)?;
        let lower = self.parse_plot_prefix_bound_slice(&split.lower, "lower")?;
        let upper = self.parse_plot_prefix_bound_slice(&split.upper, "upper")?;
        self.build_plot_prefix(start, expression, lower, upper)
    }

    fn parse_plot_prefix_expression(&self, range: &Range<usize>) -> ParseResult<Expr> {
        let eof = self
            .tokens
            .get(range.end)
            .map(|token| token.span.start)
            .unwrap_or(self.input_len);
        let mut parser = Parser::for_slice(self.tokens[range.clone()].to_vec(), eof);
        parser.stop_adjacent_numbers = true;
        let expression = parser.parse_expr()?;
        if let Some(token) = parser.peek() {
            if is_equation_operator(&token.kind) {
                return Err(plot_prefix_equation_diagnostic(token.span));
            }
            return Err(Diagnostic {
                span: token.span,
                message: format!("unexpected token `{}` in `plot` expression", token.lexeme),
                hint: Some(
                    "write a scalar expression such as `plot x^2 0 2` or use `plot(expr, x=lower..upper)`"
                        .to_string(),
                ),
            });
        }
        if let Some(diagnostic) = plot_prefix_scalar_diagnostic(&expression) {
            return Err(diagnostic);
        }
        Ok(expression)
    }

    fn parse_plot_prefix_bound_slice(&self, range: &Range<usize>, role: &str) -> ParseResult<Expr> {
        let eof = self
            .tokens
            .get(range.end)
            .map(|token| token.span.start)
            .unwrap_or(self.input_len);
        let mut parser = Parser::for_slice(self.tokens[range.clone()].to_vec(), eof);
        let bound_start_pos = parser.pos;
        let bound = parse_plot_prefix_bound_atom(&mut parser, role)?;
        if let Some(token) = parser.peek().cloned() {
            let suffix = &parser.tokens[bound_start_pos..=parser.pos];
            return Err(plot_prefix_bound_suffix_diagnostic(
                role, &bound, &token, suffix,
            ));
        }
        validate_plot_prefix_bound(bound, role)
    }

    fn parse_plot_prefix_fallback(&self, start: usize, after_plot: usize) -> ParseResult<Expr> {
        let mut expression_parser =
            Parser::for_slice(self.tokens[after_plot..].to_vec(), self.input_len);
        expression_parser.stop_adjacent_numbers = true;
        let expression = expression_parser.parse_expr()?;
        if let Some(token) = expression_parser.peek() {
            if is_equation_operator(&token.kind) {
                return Err(plot_prefix_equation_diagnostic(token.span));
            }
        }
        if expression_parser.peek().is_none() {
            return Err(Diagnostic {
                span: self.eof_span(),
                message: "`plot` prefix shorthand needs an expression and two bounds, e.g. `plot x^2 0 2`; missing bounds after the expression".to_string(),
                hint: Some(
                    "write `plot x^2 0 2` or `plot x^2 0..2`, or use the explicit call form `plot(expr, x=a..b)`"
                        .to_string(),
                ),
            });
        }
        if let Some(diagnostic) = plot_prefix_scalar_diagnostic(&expression) {
            return Err(diagnostic);
        }

        let bounds_start = after_plot + expression_parser.pos;
        let mut bounds_parser =
            Parser::for_slice(self.tokens[bounds_start..].to_vec(), self.input_len);
        if let Some(token) = bounds_parser.peek().cloned() {
            if matches!(token.kind, TokenKind::DotDot) {
                return Err(plot_prefix_missing_lower_diagnostic(token.span));
            }
        }
        let lower_start_pos = bounds_parser.pos;
        let lower = parse_plot_prefix_bound_atom(&mut bounds_parser, "lower")?;
        if let Some(next_token) = bounds_parser.peek().cloned() {
            let unit_suffix = matches!(next_token.kind, TokenKind::Ident(_))
                && unit_token_base_is_known(&next_token.lexeme)
                && bound_ends_with_number(&lower)
                && matches!(bounds_parser.peek_kind_at(1), Some(kind) if !matches!(kind, TokenKind::LParen));
            let adjacent_composite = next_token.span.start == lower.span().end
                && matches!(
                    next_token.kind,
                    TokenKind::Number(_)
                        | TokenKind::Ident(_)
                        | TokenKind::Hash
                        | TokenKind::LParen
                );
            if unit_suffix || adjacent_composite {
                let suffix = &bounds_parser.tokens[lower_start_pos..=bounds_parser.pos];
                return Err(plot_prefix_bound_suffix_diagnostic(
                    "lower",
                    &lower,
                    &next_token,
                    suffix,
                ));
            }
        }
        let lower = validate_plot_prefix_bound(lower, "lower")?;

        match bounds_parser.peek().cloned() {
            None => Err(Diagnostic {
                span: self.eof_span(),
                message: "`plot` prefix shorthand needs two bounds; found only the lower bound, missing upper bound after the expression. Expected `<lower> <upper>` or `<lower>..<upper>`, e.g. `plot x^2 0 2`.".to_string(),
                hint: Some(
                    "add an upper bound such as `plot x^2 0 2`, or use the explicit form `plot(expr, x=0..2)`"
                        .to_string(),
                ),
            }),
            Some(token) if matches!(token.kind, TokenKind::DotDot) => {
                bounds_parser.advance();
                if bounds_parser.peek().is_none() {
                    return Err(Diagnostic {
                        span: self.eof_span(),
                        message:
                            "expected upper bound after `..` in `plot` prefix shorthand, found end of input"
                                .to_string(),
                        hint: Some(
                            "add an upper bound such as `plot x^2 0..2`, or use the explicit form `plot(expr, x=lower..upper)`"
                                .to_string(),
                        ),
                    });
                }
                let upper_start_pos = bounds_parser.pos;
                let upper = parse_plot_prefix_bound_atom(&mut bounds_parser, "upper")?;
                if let Some(extra) = bounds_parser.peek().cloned() {
                    let suffix = &bounds_parser.tokens[upper_start_pos..=bounds_parser.pos];
                    return Err(plot_prefix_bound_suffix_diagnostic(
                        "upper", &upper, &extra, suffix,
                    ));
                }
                let upper = validate_plot_prefix_bound(upper, "upper")?;
                self.build_plot_prefix(start, expression, lower, upper)
            }
            Some(_) => {
                let upper_start_pos = bounds_parser.pos;
                let upper = parse_plot_prefix_bound_atom(&mut bounds_parser, "upper")?;
                if let Some(extra) = bounds_parser.peek().cloned() {
                    let suffix = &bounds_parser.tokens[upper_start_pos..=bounds_parser.pos];
                    return Err(plot_prefix_bound_suffix_diagnostic(
                        "upper", &upper, &extra, suffix,
                    ));
                }
                let upper = validate_plot_prefix_bound(upper, "upper")?;
                self.build_plot_prefix(start, expression, lower, upper)
            }
        }
    }

    fn build_plot_prefix(
        &self,
        start: usize,
        expression: Expr,
        lower: Expr,
        upper: Expr,
    ) -> ParseResult<Expr> {
        let free_variables = expression_free_variables(&expression);
        let var = match free_variables.as_slice() {
            [(name, span)] => {
                if is_imaginary_unit_name(name) {
                    return Err(imaginary_unit_binding_diagnostic(
                        name,
                        *span,
                        "a plot variable",
                    ));
                }
                name.clone()
            }
            [] => {
                return Err(Diagnostic {
                    span: expression.span(),
                    message: "`plot` prefix shorthand needs an expression with exactly one free variable to infer the plot variable; found no free variables. Use the explicit form `plot(expr, x=lower..upper)`.".to_string(),
                    hint: Some(
                        "use the explicit call form `plot(expr, x=lower..upper)`, e.g. `plot(1, x=0..1)` or `plot(sin(x), x=-5..5)`"
                            .to_string(),
                    ),
                });
            }
            _ => {
                let names: Vec<&str> = free_variables
                    .iter()
                    .map(|(name, _)| name.as_str())
                    .collect();
                return Err(Diagnostic {
                    span: expression.span(),
                    message: format!(
                        "`plot` prefix shorthand needs an expression with exactly one free variable to infer the plot variable; found {} free variables ({}). Use the explicit form `plot(expr, x=lower..upper)`.",
                        names.len(),
                        names.join(", ")
                    ),
                    hint: Some(
                        "use the explicit call form `plot(expr, x=lower..upper)`, e.g. `plot(x*y, x=0..1)` or `plot(sin(x), x=-5..5)`"
                            .to_string(),
                    ),
                });
            }
        };
        let end = upper.span().end;
        Ok(Expr::Plot {
            expr: Box::new(expression),
            var,
            lower: Some(Box::new(lower)),
            upper: Some(Box::new(upper)),
            span: Span::new(start, end),
        })
    }
}

struct PlotPrefixSplit {
    expression: Range<usize>,
    lower: Range<usize>,
    upper: Range<usize>,
}

fn scan_bound_atom_start(tokens: &[Token], min: usize, end: usize) -> Option<usize> {
    if end <= min {
        return None;
    }
    let index = end - 1;
    let base_start = match &tokens[index].kind {
        TokenKind::Number(_) => {
            if index > min
                && matches!(tokens[index - 1].kind, TokenKind::Hash)
                && tokens[index - 1].span.end == tokens[index].span.start
            {
                index - 1
            } else {
                index
            }
        }
        TokenKind::Ident(_) => {
            if index > min
                && matches!(tokens[index - 1].kind, TokenKind::Hash)
                && tokens[index - 1].span.end == tokens[index].span.start
            {
                index - 1
            } else if index >= min + 2
                && matches!(tokens[index - 2].kind, TokenKind::Hash)
                && matches!(tokens[index - 1].kind, TokenKind::Number(_))
                && tokens[index - 2].span.end == tokens[index - 1].span.start
                && tokens[index - 1].span.end == tokens[index].span.start
                && tokens[index].lexeme.starts_with('_')
            {
                index - 2
            } else {
                index
            }
        }
        TokenKind::Hash => index,
        TokenKind::RParen => matching_open_paren_before(tokens, min, index)?,
        _ => return None,
    };
    let mut start = base_start;
    // Keep adjacent leading number/identifier/group tokens together as one
    // malformed bound candidate instead of splitting them across expression
    // and bounds (for example the `2pi` in `plot x^2 -pi 2pi`).
    while start > min && tokens[start - 1].span.end == tokens[start].span.start {
        match tokens[start - 1].kind {
            TokenKind::Number(_) | TokenKind::Ident(_) | TokenKind::Hash => start -= 1,
            TokenKind::RParen => {
                let Some(opened) = matching_open_paren_before(tokens, min, start - 1) else {
                    break;
                };
                start = opened;
            }
            _ => break,
        }
    }
    while start > min && matches!(tokens[start - 1].kind, TokenKind::Plus | TokenKind::Minus) {
        start -= 1;
    }
    Some(start)
}

fn matching_open_paren_before(tokens: &[Token], min: usize, close_index: usize) -> Option<usize> {
    let mut depth = 0usize;
    for candidate in (min..=close_index).rev() {
        match tokens[candidate].kind {
            TokenKind::RParen => depth += 1,
            TokenKind::LParen => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(candidate);
                }
            }
            _ => {}
        }
    }
    None
}

fn plot_prefix_usage_diagnostic(span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: "`plot` prefix shorthand needs an expression and two bounds, e.g. `plot x^2 0 2`"
            .to_string(),
        hint: Some(
            "write `plot x^2 0 2` or the explicit call form `plot(expr, x=a..b)`".to_string(),
        ),
    }
}

fn plot_prefix_scalar_diagnostic(expr: &Expr) -> Option<Diagnostic> {
    non_scalar_argument_kind(expr).map(|kind| Diagnostic {
        span: expr.span(),
        message: format!("`plot` prefix shorthand expects a scalar expression, not {kind}"),
        hint: Some(
            "plot a scalar expression such as `plot x^2 0 2`, or use the explicit form `plot(expr, x=lower..upper)`"
                .to_string(),
        ),
    })
}

fn plot_prefix_equation_diagnostic(span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: "`plot` prefix shorthand expects a scalar expression, not an equation".to_string(),
        hint: Some(
            "use the explicit form `plot(expr, x=lower..upper)` for plotting an expression"
                .to_string(),
        ),
    }
}

fn validate_plot_prefix_bound(bound: Expr, role: &str) -> ParseResult<Expr> {
    if let Some(kind) = non_scalar_argument_kind(&bound) {
        return Err(Diagnostic {
            span: bound.span(),
            message: format!("`plot` prefix shorthand {role} bound must be a scalar, not {kind}"),
            hint: Some(
                "use a scalar bound atom such as `0`, `pi`, `-inf`, or `(2*pi)`".to_string(),
            ),
        });
    }
    if expr_mentions_units(&bound) {
        return Err(Diagnostic {
            span: bound.span(),
            message: format!(
                "`plot` prefix shorthand {role} bound must be dimensionless; unit quantities are not allowed"
            ),
            hint: Some(
                "use a plain number or constant bound such as `0`, `pi`, or `(2*pi)`".to_string(),
            ),
        });
    }
    Ok(bound)
}

fn parse_plot_prefix_bound_atom(parser: &mut Parser, role: &str) -> ParseResult<Expr> {
    if matches!(parser.peek_kind(), Some(TokenKind::LBracket)) {
        let mut probe = Parser::for_slice(parser.tokens[parser.pos..].to_vec(), parser.input_len);
        probe.stop_at_differential = parser.stop_at_differential;
        if let Ok(expr) = probe.parse_expr() {
            if let Some(kind) = non_scalar_argument_kind(&expr) {
                return Err(Diagnostic {
                    span: expr.span(),
                    message: format!(
                        "`plot` prefix shorthand {role} bound must be a scalar, not {kind}"
                    ),
                    hint: Some(
                        "use a scalar bound atom such as `0`, `pi`, `-inf`, or `(2*pi)`"
                            .to_string(),
                    ),
                });
            }
        }
    }
    parser.parse_bound_atom()
}

fn bound_ends_with_number(expr: &Expr) -> bool {
    match expr {
        Expr::Number { .. } => true,
        Expr::Unary { expr, .. } => bound_ends_with_number(expr),
        _ => false,
    }
}

fn plot_prefix_unit_suffix_diagnostic(role: &str, bound: &Expr, unit: &Token) -> Diagnostic {
    Diagnostic {
        span: Span::new(bound.span().start, unit.span.end),
        message: format!(
            "`plot` prefix shorthand {role} bound must be dimensionless; unit quantities are not allowed"
        ),
        hint: Some("use a plain number or constant bound such as `0`, `pi`, or `(2*pi)`".to_string()),
    }
}

fn plot_prefix_bound_suffix_diagnostic(
    role: &str,
    bound: &Expr,
    leftover: &Token,
    suffix_tokens: &[Token],
) -> Diagnostic {
    if matches!(leftover.kind, TokenKind::Ident(_))
        && unit_token_base_is_known(&leftover.lexeme)
        && bound_ends_with_number(bound)
    {
        return plot_prefix_unit_suffix_diagnostic(role, bound, leftover);
    }
    if leftover.span.start == bound.span().end
        && matches!(
            leftover.kind,
            TokenKind::Number(_) | TokenKind::Ident(_) | TokenKind::Hash | TokenKind::LParen
        )
    {
        let label: String = suffix_tokens
            .iter()
            .map(|token| token.lexeme.as_str())
            .collect();
        return Diagnostic {
            span: Span::new(bound.span().start, leftover.span.end),
            message: format!(
                "malformed {role} bound `{label}` in `plot` prefix shorthand: bounds must be single bound atoms, not adjacent implicit multiplication; parenthesize arithmetic expressions such as `(2*pi)`"
            ),
            hint: Some(
                "write a single bound atom such as `0`, `pi`, `-inf`, or a parenthesized expression such as `(2*pi)`, e.g. `plot x^2 0 (2*pi)`"
                    .to_string(),
            ),
        };
    }
    plot_prefix_after_bound_diagnostic(role, leftover)
}

fn plot_prefix_missing_lower_diagnostic(span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: "malformed range in `plot` prefix shorthand: expected a lower bound before `..`"
            .to_string(),
        hint: Some(
            "write a bound atom such as `0`, `pi`, `-inf`, or `(pi/2)` before `..`, e.g. `plot x^2 0..2`, or use the explicit form `plot(expr, x=lower..upper)`"
                .to_string(),
        ),
    }
}

fn plot_prefix_after_bound_diagnostic(role: &str, token: &Token) -> Diagnostic {
    match token.kind {
        TokenKind::DotDot => Diagnostic {
            span: token.span,
            message:
                "unexpected extra `..` in `plot` prefix shorthand; use a single range separator `..`"
                    .to_string(),
            hint: Some(
                "write `plot x^2 0..2` or the explicit form `plot(expr, x=lower..upper)`"
                    .to_string(),
            ),
        },
        TokenKind::Plus
        | TokenKind::Minus
        | TokenKind::Star
        | TokenKind::Slash
        | TokenKind::Caret => Diagnostic {
            span: token.span,
            message: format!(
                "unexpected token `{}` after the {role} bound in `plot` prefix shorthand; each bound must be a single bound atom",
                token.lexeme
            ),
            hint: Some(
                "write a bound atom such as `0`, `pi`, `-inf`, or a parenthesized expression such as `(2*pi)`, e.g. `plot x^2 0 (2*pi)`"
                    .to_string(),
            ),
        },
        _ => Diagnostic {
            span: token.span,
            message: format!(
                "unexpected extra token `{}` after the plot bounds; write `plot <expr> <lower> <upper>` or `plot <expr> <lower>..<upper>`, e.g. `plot x^2 0 2`",
                token.lexeme
            ),
            hint: Some(
                "use the explicit form `plot(expr, x=lower..upper)` for other ranges".to_string(),
            ),
        },
    }
}
