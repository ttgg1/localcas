use super::helpers::*;
use super::ParseResult;
use super::Parser;
use crate::mathlang::ast::*;
use crate::mathlang::diagnostics::{Diagnostic, Span};
use crate::mathlang::lexer::{Token, TokenKind};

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
