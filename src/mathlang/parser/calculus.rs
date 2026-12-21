use std::ops::Range;

use super::helpers::*;
use super::units::{expr_mentions_units, unit_token_base_is_known};
use super::ParseResult;
use super::Parser;
use crate::mathlang::ast::*;
use crate::mathlang::diagnostics::{Diagnostic, Span};
use crate::mathlang::lexer::{Token, TokenKind};
use crate::mathlang::names::is_imaginary_unit_name;

impl Parser {
    pub(super) fn parse_plot(&mut self, start: usize) -> ParseResult<Expr> {
        let open = self
            .advance()
            .expect("plot parser entered only when `(` is next");
        self.expect_after_open(&open)?;

        let expr = self.parse_expr()?;
        let (var, lower, upper) = match self.peek_kind() {
            Some(TokenKind::RParen) => ("x".to_string(), None, None),
            Some(TokenKind::Comma) => {
                self.advance();
                let var = self.expect_binding_ident("plot range variable", "a plot variable")?;
                self.expect_token(TokenKind::Equals, "`=`")?;
                let lower = self.parse_expr()?;
                self.expect_token(TokenKind::DotDot, "`..`")?;
                let upper = self.parse_expr()?;
                (var, Some(Box::new(lower)), Some(Box::new(upper)))
            }
            Some(_) => {
                let token = self.peek().expect("peeked token");
                return Err(Diagnostic {
                    span: token.span,
                    message: format!(
                        "expected `,` or `)` in call to `plot`, found `{}`",
                        token.lexeme
                    ),
                    hint: None,
                });
            }
            None => return Err(self.unclosed_paren(open.span)),
        };

        let close_span = match self.advance() {
            Some(Token {
                kind: TokenKind::RParen,
                span,
                ..
            }) => span,
            Some(token) => {
                return Err(Diagnostic {
                    span: token.span,
                    message: format!("expected `)`, found `{}`", token.lexeme),
                    hint: Some("add a matching `)`".to_string()),
                });
            }
            None => return Err(self.unclosed_paren(open.span)),
        };

        Ok(Expr::Plot {
            expr: Box::new(expr),
            var,
            lower,
            upper,
            span: Span::new(start, close_span.end),
        })
    }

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
        let mut parser = Parser {
            tokens: self.tokens[start..end].to_vec(),
            pos: 0,
            input_len: self.tokens[end].span.start,
            stop_at_differential: false,
            stop_adjacent_numbers: true,
            allow_prime: false,
        };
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
        let mut parser = Parser {
            tokens: self.tokens[range.clone()].to_vec(),
            pos: 0,
            input_len: eof,
            stop_at_differential: false,
            stop_adjacent_numbers: true,
            allow_prime: false,
        };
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
        let mut parser = Parser {
            tokens: self.tokens[range.clone()].to_vec(),
            pos: 0,
            input_len: eof,
            stop_at_differential: false,
            stop_adjacent_numbers: false,
            allow_prime: false,
        };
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
        let mut expression_parser = Parser {
            tokens: self.tokens[after_plot..].to_vec(),
            pos: 0,
            input_len: self.input_len,
            stop_at_differential: false,
            stop_adjacent_numbers: true,
            allow_prime: false,
        };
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
        let mut bounds_parser = Parser {
            tokens: self.tokens[bounds_start..].to_vec(),
            pos: 0,
            input_len: self.input_len,
            stop_at_differential: false,
            stop_adjacent_numbers: false,
            allow_prime: false,
        };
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

    pub(super) fn parse_taylor(&mut self, start: usize) -> ParseResult<Expr> {
        let open = self
            .advance()
            .expect("taylor parser entered only when `(` is next");
        self.expect_after_open(&open)?;

        let expr = self.parse_expr()?;

        let (var, point, order) = match self.peek_kind() {
            Some(TokenKind::RParen) => (None, None, None),
            Some(TokenKind::Comma) => {
                self.advance();

                let var_token = match self.peek().cloned() {
                    Some(token) if matches!(token.kind, TokenKind::Hash) => {
                        return Err(self
                            .physical_constant_role_diagnostic("a taylor expansion variable")
                            .expect("peeked hash token"));
                    }
                    Some(token) if matches!(token.kind, TokenKind::Ident(_)) => {
                        self.advance();
                        token
                    }
                    Some(token) if matches!(token.kind, TokenKind::Equals) => {
                        return Err(Diagnostic {
                            span: token.span,
                            message: "expected expansion variable before `=`, found `=`"
                                .to_string(),
                            hint: Some(
                                "write `x=0` with the expansion variable before `=`".to_string(),
                            ),
                        });
                    }
                    Some(token) => {
                        let hint = if matches!(token.kind, TokenKind::RParen) {
                            "write `taylor(expr, x=a)` with an expansion variable and point"
                                .to_string()
                        } else {
                            "use `x=a` to name the expansion variable and point, e.g. `taylor(expr, x=0)`"
                                .to_string()
                        };
                        return Err(Diagnostic {
                            span: token.span,
                            message: format!(
                                "expected expansion variable in taylor(...), found `{}`",
                                token.lexeme
                            ),
                            hint: Some(hint),
                        });
                    }
                    None => {
                        return Err(Diagnostic {
                            span: self.eof_span(),
                            message:
                                "expected expansion variable in taylor(...), found end of input"
                                    .to_string(),
                            hint: Some(
                                "write `taylor(expr, x=a)` with an expansion variable and point"
                                    .to_string(),
                            ),
                        });
                    }
                };
                let var_span = var_token.span;
                let var = match var_token.kind {
                    TokenKind::Ident(name) => name,
                    _ => unreachable!("checked identifier token above"),
                };
                if let Some(diagnostic) =
                    reserved_binding_diagnostic(&var, var_span, "a taylor expansion variable")
                {
                    return Err(diagnostic);
                }

                match self.peek_kind() {
                    Some(TokenKind::Equals) => {
                        self.advance();
                    }
                    Some(_) => {
                        let token = self.peek().expect("peeked token");
                        return Err(Diagnostic {
                            span: token.span,
                            message: format!(
                                "expected `=` after expansion variable `{var}`, found `{}`",
                                token.lexeme
                            ),
                            hint: Some(format!("write `{var}=0` to set the expansion point")),
                        });
                    }
                    None => {
                        return Err(Diagnostic {
                            span: self.eof_span(),
                            message: format!(
                                "expected `=` after expansion variable `{var}`, found end of input"
                            ),
                            hint: Some(format!("write `{var}=0` to set the expansion point")),
                        });
                    }
                }

                match self.peek_kind() {
                    None | Some(TokenKind::RParen) | Some(TokenKind::Comma) => {
                        let (span, found) = match self.peek() {
                            Some(token) => (token.span, format!("found `{}`", token.lexeme)),
                            None => (self.eof_span(), "found end of input".to_string()),
                        };
                        return Err(Diagnostic {
                            span,
                            message: format!(
                                "expected expansion point expression after `=` in taylor(...), {found}"
                            ),
                            hint: Some(format!(
                                "write `{var}=0` or another expression such as `{var}=pi/2`"
                            )),
                        });
                    }
                    Some(_) => {}
                }
                let point = self.parse_expr()?;

                match self.peek_kind() {
                    Some(TokenKind::RParen) => (Some(var), Some(Box::new(point)), None),
                    Some(TokenKind::Comma) => {
                        self.advance();
                        let order = self.parse_taylor_order()?;
                        match self.peek_kind() {
                            Some(TokenKind::RParen) => {
                                (Some(var), Some(Box::new(point)), Some(order))
                            }
                            Some(TokenKind::Comma) => {
                                let token = self.peek().expect("peeked token");
                                return Err(Diagnostic {
                                    span: token.span,
                                    message: "too many arguments to `taylor(...)`; expected `taylor(expr, x=a, n)`"
                                        .to_string(),
                                    hint: Some("remove the extra argument".to_string()),
                                });
                            }
                            Some(_) => {
                                let token = self.peek().expect("peeked token");
                                return Err(Diagnostic {
                                    span: token.span,
                                    message: format!(
                                        "expected `)` in call to `taylor`, found `{}`",
                                        token.lexeme
                                    ),
                                    hint: None,
                                });
                            }
                            None => return Err(self.unclosed_paren(open.span)),
                        }
                    }
                    Some(TokenKind::Equals) => {
                        let token = self.peek().expect("peeked token");
                        return Err(Diagnostic {
                            span: token.span,
                            message: "unexpected `=` in `taylor(...)`: expected `,` or `)`"
                                .to_string(),
                            hint: Some(
                                "use a single `=` for the named expansion point, e.g. `taylor(expr, x=a)`"
                                    .to_string(),
                            ),
                        });
                    }
                    Some(_) => {
                        let token = self.peek().expect("peeked token");
                        return Err(Diagnostic {
                            span: token.span,
                            message: format!(
                                "expected `,` or `)` in call to `taylor`, found `{}`",
                                token.lexeme
                            ),
                            hint: None,
                        });
                    }
                    None => return Err(self.unclosed_paren(open.span)),
                }
            }
            Some(TokenKind::Equals) => {
                let token = self.peek().expect("peeked token");
                return Err(Diagnostic {
                    span: token.span,
                    message: "unexpected `=` in `taylor(...)`: expected `,` or `)`".to_string(),
                    hint: Some(
                        "use a single `=` for the named expansion point, e.g. `taylor(expr, x=a)`"
                            .to_string(),
                    ),
                });
            }
            Some(_) => {
                let token = self.peek().expect("peeked token");
                return Err(Diagnostic {
                    span: token.span,
                    message: format!(
                        "expected `,` or `)` in call to `taylor`, found `{}`",
                        token.lexeme
                    ),
                    hint: None,
                });
            }
            None => return Err(self.unclosed_paren(open.span)),
        };

        let close = self
            .advance()
            .expect("taylor parser breaks only on `)` when present");
        Ok(Expr::Taylor {
            expr: Box::new(expr),
            var,
            point,
            order,
            span: Span::new(start, close.span.end),
        })
    }

    pub(super) fn parse_taylor_order(&mut self) -> ParseResult<u32> {
        let Some(token) = self.peek().cloned() else {
            return Err(Diagnostic {
                span: self.eof_span(),
                message: "expected non-negative integer order in taylor(...), found end of input"
                    .to_string(),
                hint: Some("provide an integer order such as `taylor(expr, x=0, 3)`".to_string()),
            });
        };
        match &token.kind {
            TokenKind::Number(value) => {
                if !value.chars().all(|ch| ch.is_ascii_digit()) {
                    return Err(Diagnostic {
                        span: token.span,
                        message: format!(
                            "taylor(...) order must be a non-negative integer, found `{}`",
                            token.lexeme
                        ),
                        hint: Some(
                            "use an integer order such as `taylor(expr, x=0, 3)`".to_string(),
                        ),
                    });
                }
                let order = value.parse::<u32>().map_err(|_| Diagnostic {
                    span: token.span,
                    message: format!(
                        "taylor(...) order `{}` is too large for a non-negative integer",
                        token.lexeme
                    ),
                    hint: Some("use a smaller integer order such as 3".to_string()),
                })?;
                self.advance();
                Ok(order)
            }
            TokenKind::Minus => Err(Diagnostic {
                span: token.span,
                message: "taylor(...) order must be a non-negative integer, found `-`".to_string(),
                hint: Some("use a non-negative integer order such as 0 or 3".to_string()),
            }),
            TokenKind::Ident(_) => Err(Diagnostic {
                span: token.span,
                message: format!(
                    "taylor(...) order must be a non-negative integer literal, found `{}`",
                    token.lexeme
                ),
                hint: Some("use an integer order such as `taylor(expr, x=0, 3)`".to_string()),
            }),
            _ => Err(Diagnostic {
                span: token.span,
                message: format!(
                    "expected non-negative integer order in taylor(...), found `{}`",
                    token.lexeme
                ),
                hint: Some("provide an integer order such as `taylor(expr, x=0, 3)`".to_string()),
            }),
        }
    }

    pub(super) fn parse_integral(&mut self, start: usize) -> ParseResult<Expr> {
        let saved = self.pos;
        let leading_bounds = match self.parse_bound_atom() {
            Ok(lower) if matches!(self.peek_kind(), Some(TokenKind::DotDot)) => {
                self.advance();
                let upper = self.parse_bound_atom()?;
                Some((lower, upper))
            }
            _ => {
                self.pos = saved;
                None
            }
        };

        let previous = self.stop_at_differential;
        self.stop_at_differential = true;
        let integrand_result = match self.peek() {
            None => Err(Diagnostic {
                span: self.eof_span(),
                message: "expected integrand after `int`".to_string(),
                hint: None,
            }),
            Some(token) if is_differential(token) || matches!(token.kind, TokenKind::Comma) => {
                Err(Diagnostic {
                    span: token.span,
                    message: "expected integrand before differential".to_string(),
                    hint: None,
                })
            }
            Some(_) => self.parse_expr(),
        };
        self.stop_at_differential = previous;
        let integrand = integrand_result?;

        let Some(diff_token) = self.peek().cloned() else {
            return Err(Diagnostic {
                span: self.eof_span(),
                message: "missing differential: expected `d<variable>`".to_string(),
                hint: Some("add a differential such as `dx`".to_string()),
            });
        };
        let Some(var) = differential_var(&diff_token) else {
            return Err(Diagnostic {
                span: diff_token.span,
                message: "missing differential: expected `d<variable>`".to_string(),
                hint: Some("add a differential such as `dx`".to_string()),
            });
        };
        if let Some(diagnostic) =
            reserved_binding_diagnostic(&var, diff_token.span, "an integration variable")
        {
            return Err(diagnostic);
        }
        self.advance();

        let (mut lower, mut upper) = match leading_bounds {
            Some((lower, upper)) => (Some(Box::new(lower)), Some(Box::new(upper))),
            None => (None, None),
        };
        let mut end = diff_token.span.end;

        if matches!(self.peek_kind(), Some(TokenKind::Comma)) {
            self.advance();
            if matches!(self.peek_kind(), Some(TokenKind::Hash)) {
                return Err(self
                    .physical_constant_role_diagnostic("an integration variable")
                    .expect("peeked hash token"));
            }
            let var_token = match self.advance() {
                Some(token) if matches!(token.kind, TokenKind::Ident(_)) => token,
                Some(token) => {
                    return Err(Diagnostic {
                        span: token.span,
                        message: "expected integration variable after `,`".to_string(),
                        hint: None,
                    });
                }
                None => {
                    return Err(Diagnostic {
                        span: self.eof_span(),
                        message: "expected integration variable after `,`".to_string(),
                        hint: None,
                    });
                }
            };
            let bound_var = match &var_token.kind {
                TokenKind::Ident(name) => name.clone(),
                _ => unreachable!("checked identifier token above"),
            };
            if let Some(diagnostic) =
                reserved_binding_diagnostic(&bound_var, var_token.span, "an integration variable")
            {
                return Err(diagnostic);
            }
            if bound_var != var {
                return Err(Diagnostic {
                    span: var_token.span,
                    message: "integration variable mismatch".to_string(),
                    hint: Some(format!(
                        "use `{var}=...` to match the differential `d{var}`"
                    )),
                });
            }
            self.expect_token(TokenKind::Equals, "`=`")?;
            let bound_lower = self.parse_expr()?;
            self.expect_token(TokenKind::DotDot, "`..`")?;
            let bound_upper = self.parse_expr()?;
            end = bound_upper.span().end;
            lower = Some(Box::new(bound_lower));
            upper = Some(Box::new(bound_upper));
        }

        Ok(Expr::Integral {
            integrand: Box::new(integrand),
            var,
            lower,
            upper,
            span: Span::new(start, end),
        })
    }

    pub(super) fn parse_derivative(&mut self, start: usize) -> ParseResult<Expr> {
        self.advance(); // `/`
        if matches!(self.peek_kind(), Some(TokenKind::Hash)) {
            return Err(self
                .physical_constant_role_diagnostic("a derivative variable")
                .expect("peeked hash token"));
        }
        let var = match self.peek().cloned() {
            Some(token) => match differential_var(&token) {
                Some(var) => {
                    if let Some(diagnostic) =
                        reserved_binding_diagnostic(&var, token.span, "a derivative variable")
                    {
                        return Err(diagnostic);
                    }
                    self.advance();
                    var
                }
                None => {
                    return Err(Diagnostic {
                        span: token.span,
                        message: "expected differential after `d/`".to_string(),
                        hint: Some("write `d/dx <expr>`".to_string()),
                    });
                }
            },
            None => {
                return Err(Diagnostic {
                    span: self.eof_span(),
                    message: "expected differential after `d/`".to_string(),
                    hint: Some("write `d/dx <expr>`".to_string()),
                });
            }
        };
        let expr = self.parse_expr()?;
        let end = expr.span().end;
        Ok(Expr::Derivative {
            var,
            expr: Box::new(expr),
            span: Span::new(start, end),
        })
    }

    pub(super) fn parse_limit(&mut self, start: usize) -> ParseResult<Expr> {
        let var = self.expect_binding_ident("limit variable", "a limit variable")?;
        self.expect_token(TokenKind::Arrow, "`->`")?;
        let target = self.parse_bound_atom()?;
        let expr = self.parse_expr()?;
        let end = expr.span().end;
        Ok(Expr::Limit {
            var,
            target: Box::new(target),
            expr: Box::new(expr),
            span: Span::new(start, end),
        })
    }

    pub(super) fn parse_sum_product(&mut self, kind: SumKind, start: usize) -> ParseResult<Expr> {
        let expr = self.parse_expr()?;
        self.expect_token(TokenKind::Comma, "`,`")?;
        let role = match kind {
            SumKind::Sum => "a summation variable",
            SumKind::Product => "a product variable",
        };
        let var = self.expect_binding_ident("summation variable", role)?;
        self.expect_token(TokenKind::Equals, "`=`")?;
        let lower = self.parse_expr()?;
        self.expect_token(TokenKind::DotDot, "`..`")?;
        let upper = self.parse_expr()?;
        let end = upper.span().end;
        Ok(Expr::SumProduct {
            kind,
            expr: Box::new(expr),
            var,
            lower: Box::new(lower),
            upper: Box::new(upper),
            span: Span::new(start, end),
        })
    }

    pub(super) fn parse_bound_atom(&mut self) -> ParseResult<Expr> {
        let Some(token) = self.peek().cloned() else {
            return Err(Diagnostic {
                span: self.eof_span(),
                message: "expected bound value, found end of input".to_string(),
                hint: None,
            });
        };
        match &token.kind {
            TokenKind::Plus | TokenKind::Minus => {
                self.advance();
                let op = if matches!(&token.kind, TokenKind::Plus) {
                    UnaryOp::Pos
                } else {
                    UnaryOp::Neg
                };
                let inner = self.parse_bound_atom()?;
                let span = Span::new(token.span.start, inner.span().end);
                Ok(Expr::Unary {
                    op,
                    expr: Box::new(inner),
                    span,
                })
            }
            TokenKind::Number(value) => {
                let value = value.clone();
                self.advance();
                Ok(Expr::Number {
                    value,
                    span: token.span,
                })
            }
            TokenKind::Ident(name) => {
                let name = name.clone();
                self.advance();
                Ok(Expr::Ident {
                    name,
                    span: token.span,
                })
            }
            TokenKind::Hash => {
                let start = token.span.start;
                self.advance();
                self.parse_physical_constant(start)
            }
            TokenKind::LParen => {
                self.advance();
                self.parse_group(token.span)
            }
            _ => Err(Diagnostic {
                span: token.span,
                message: format!("expected bound value, found `{}`", token.lexeme),
                hint: Some(
                    "use a number, variable/constant, signed atom, or parenthesized expression"
                        .to_string(),
                ),
            }),
        }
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
        let mut probe = Parser {
            tokens: parser.tokens[parser.pos..].to_vec(),
            pos: 0,
            input_len: parser.input_len,
            stop_at_differential: parser.stop_at_differential,
            stop_adjacent_numbers: false,
            allow_prime: false,
        };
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
