use crate::mathlang::ast::{BinaryOp, Calculation, Expr, SumKind, UnaryOp};
use crate::mathlang::diagnostics::{Diagnostic, Span};
use crate::mathlang::lexer::{lex, Token, TokenKind};
use crate::mathlang::names::is_reserved_constant_name;

pub fn parse(input: &str) -> Result<Calculation, Vec<Diagnostic>> {
    let trimmed_start = input.trim_start();
    if let Some(rest) = trimmed_start.strip_prefix("sage:") {
        let code = rest.trim();
        let start = input.len() - trimmed_start.len();
        let span = Span::new(start, input.len());
        if code.is_empty() {
            return Err(vec![Diagnostic {
                span,
                message: "Enter Sage code after 'sage:'".to_string(),
                hint: None,
            }]);
        }
        return Ok(Calculation::RawSage {
            code: code.to_string(),
            span,
        });
    }

    let tokens = lex(input)?;

    if tokens.is_empty() {
        return Err(vec![Diagnostic {
            span: Span::new(0, input.len()),
            message: "empty input".to_string(),
            hint: None,
        }]);
    }

    let constant_declaration = match tokens.as_slice() {
        [Token {
            kind: TokenKind::Ident(name),
            span: name_span,
            ..
        }, Token {
            kind: TokenKind::Equals,
            ..
        }, Token {
            kind: TokenKind::Ident(rhs),
            span: rhs_span,
            ..
        }] if rhs == "const" => Some((name.clone(), Span::new(name_span.start, rhs_span.end))),
        _ => None,
    };
    if let Some((name, span)) = constant_declaration {
        if is_reserved_constant_name(&name) {
            let hint = if name.starts_with("__") {
                "names starting with `__` are reserved for internal use; choose another name, e.g. `phi = const`"
            } else {
                "choose another name, e.g. `phi = const`"
            };
            return Err(vec![Diagnostic {
                span,
                message: format!(
                    "`{name}` is a built-in or reserved name and cannot be declared as a constant"
                ),
                hint: Some(hint.to_string()),
            }]);
        }
        return Ok(Calculation::ConstantDeclaration { name, span });
    }
    if let Some(token) = tokens
        .iter()
        .find(|token| matches!(&token.kind, TokenKind::Ident(name) if name == "const"))
    {
        return Err(vec![Diagnostic {
            span: token.span,
            message: "`const` can only be used in `name = const`".to_string(),
            hint: Some("declare a symbolic constant with e.g. `phi = const`".to_string()),
        }]);
    }

    let assignment = matches!(
        (tokens.first(), tokens.get(1)),
        (
            Some(Token {
                kind: TokenKind::Ident(_),
                ..
            }),
            Some(Token {
                kind: TokenKind::Equals,
                ..
            })
        )
    );

    let mut parser = Parser {
        tokens,
        pos: 0,
        input_len: input.len(),
        stop_at_differential: false,
    };

    if assignment {
        let name_token = parser
            .advance()
            .expect("assignment check guarantees identifier token");
        let name = match name_token.kind {
            TokenKind::Ident(name) => name,
            _ => unreachable!("assignment check guarantees identifier token"),
        };
        parser
            .advance()
            .expect("assignment check guarantees equals token");
        let value = parser.parse_expr().map_err(|diagnostic| vec![diagnostic])?;
        if let Some(token) = parser.peek() {
            return Err(vec![leftover_diagnostic(token)]);
        }
        let span = Span::new(name_token.span.start, value.span().end);
        return Ok(Calculation::Assignment { name, value, span });
    }

    let expr = parser.parse_expr().map_err(|diagnostic| vec![diagnostic])?;

    if let Some(token) = parser.peek() {
        return Err(vec![leftover_diagnostic(token)]);
    }

    Ok(Calculation::Expression(expr))
}

fn leftover_diagnostic(token: &Token) -> Diagnostic {
    if matches!(token.kind, TokenKind::Equals) {
        Diagnostic {
            span: token.span,
            message: "unexpected `=`: equations are only allowed inside solve(...)".to_string(),
            hint: Some("use solve(equation, variable) to solve an equation".to_string()),
        }
    } else {
        Diagnostic {
            span: token.span,
            message: format!("unexpected token `{}`", token.lexeme),
            hint: None,
        }
    }
}

fn differential_var(token: &Token) -> Option<String> {
    let TokenKind::Ident(normalized) = &token.kind else {
        return None;
    };
    let rest = token.lexeme.strip_prefix('d')?;
    let mut chars = rest.chars();
    let ch = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    if !(ch.is_ascii_alphabetic() || matches!(ch, 'α'..='ω')) {
        return None;
    }
    normalized.strip_prefix('d').map(str::to_string)
}

fn is_differential(token: &Token) -> bool {
    differential_var(token).is_some()
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    input_len: usize,
    stop_at_differential: bool,
}

type ParseResult<T> = Result<T, Diagnostic>;

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn peek_kind(&self) -> Option<&TokenKind> {
        self.peek().map(|token| &token.kind)
    }

    fn advance(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.pos).cloned();
        if token.is_some() {
            self.pos += 1;
        }
        token
    }

    fn eof_span(&self) -> Span {
        Span::new(self.input_len, self.input_len)
    }

    fn parse_expr(&mut self) -> ParseResult<Expr> {
        self.parse_add_sub()
    }

    fn parse_add_sub(&mut self) -> ParseResult<Expr> {
        let mut lhs = self.parse_mul()?;

        loop {
            let op = match self.peek_kind() {
                Some(TokenKind::Plus) => BinaryOp::Add,
                Some(TokenKind::Minus) => BinaryOp::Sub,
                _ => break,
            };
            self.advance();
            let rhs = self.parse_mul()?;
            let span = Span::new(lhs.span().start, rhs.span().end);
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span,
            };
        }

        Ok(lhs)
    }

    fn parse_mul(&mut self) -> ParseResult<Expr> {
        let mut lhs = self.parse_unary()?;

        loop {
            if self.stop_at_differential && self.peek().is_some_and(is_differential) {
                break;
            }
            let op = match self.peek_kind() {
                Some(TokenKind::Star) => {
                    self.advance();
                    BinaryOp::Mul
                }
                Some(TokenKind::Slash) => {
                    self.advance();
                    BinaryOp::Div
                }
                Some(TokenKind::Number(_))
                | Some(TokenKind::Ident(_))
                | Some(TokenKind::LParen) => BinaryOp::ImplicitMul,
                _ => break,
            };
            let rhs = self.parse_unary()?;
            let span = Span::new(lhs.span().start, rhs.span().end);
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span,
            };
        }

        Ok(lhs)
    }

    fn parse_unary(&mut self) -> ParseResult<Expr> {
        let op = match self.peek_kind() {
            Some(TokenKind::Minus) => UnaryOp::Neg,
            Some(TokenKind::Plus) => UnaryOp::Pos,
            _ => return self.parse_power(),
        };
        let token = self
            .advance()
            .expect("peeked token must be present when advancing");
        let expr = self.parse_unary()?;
        let span = Span::new(token.span.start, expr.span().end);
        Ok(Expr::Unary {
            op,
            expr: Box::new(expr),
            span,
        })
    }

    fn parse_power(&mut self) -> ParseResult<Expr> {
        let base = self.parse_primary()?;

        if matches!(self.peek_kind(), Some(TokenKind::Caret)) {
            self.advance();
            let exponent = self.parse_unary()?;
            let span = Span::new(base.span().start, exponent.span().end);
            Ok(Expr::Binary {
                op: BinaryOp::Pow,
                lhs: Box::new(base),
                rhs: Box::new(exponent),
                span,
            })
        } else {
            Ok(base)
        }
    }

    fn parse_primary(&mut self) -> ParseResult<Expr> {
        let Some(token) = self.advance() else {
            return Err(Diagnostic {
                span: self.eof_span(),
                message: "expected expression, found end of input".to_string(),
                hint: None,
            });
        };

        match token.kind {
            TokenKind::Number(value) => Ok(Expr::Number {
                value,
                span: token.span,
            }),
            TokenKind::Ident(name) => {
                if name == "int" {
                    self.parse_integral(token.span.start)
                } else if name == "lim" {
                    self.parse_limit(token.span.start)
                } else if name == "sum" {
                    self.parse_sum_product(SumKind::Sum, token.span.start)
                } else if name == "prod" {
                    self.parse_sum_product(SumKind::Product, token.span.start)
                } else if name == "d" && matches!(self.peek_kind(), Some(TokenKind::Slash)) {
                    self.parse_derivative(token.span.start)
                } else if name == "plot" && matches!(self.peek_kind(), Some(TokenKind::LParen)) {
                    self.parse_plot(token.span.start)
                } else if matches!(self.peek_kind(), Some(TokenKind::LParen)) {
                    self.parse_call(name, token.span.start)
                } else {
                    Ok(Expr::Ident {
                        name,
                        span: token.span,
                    })
                }
            }
            TokenKind::LParen => self.parse_group(token.span),
            _ => Err(Diagnostic {
                span: token.span,
                message: format!("expected expression, found `{}`", token.lexeme),
                hint: None,
            }),
        }
    }

    fn parse_call(&mut self, name: String, start: usize) -> ParseResult<Expr> {
        let open = self
            .advance()
            .expect("call parser entered only when `(` is next");
        self.expect_after_open(&open)?;

        let mut args = Vec::new();
        loop {
            let allow_equation = name == "solve" && args.is_empty();
            let arg = if allow_equation {
                self.parse_maybe_equation()?
            } else {
                self.parse_expr()?
            };
            args.push(arg);

            match self.peek_kind() {
                Some(TokenKind::Comma) => {
                    self.advance();
                }
                Some(TokenKind::RParen) => break,
                Some(_) => {
                    let token = self.peek().expect("peeked token");
                    let span = token.span;
                    let lexeme = token.lexeme.clone();
                    let hint = if matches!(token.kind, TokenKind::Equals) {
                        Some("use solve(equation, variable) to solve an equation".to_string())
                    } else {
                        None
                    };
                    return Err(Diagnostic {
                        span,
                        message: format!(
                            "expected `,` or `)` in call to `{name}`, found `{lexeme}`"
                        ),
                        hint,
                    });
                }
                None => return Err(self.unclosed_paren(open.span)),
            }
        }

        let close = self
            .advance()
            .expect("loop exits on `)` only when it is present");
        Ok(Expr::Call {
            name,
            args,
            span: Span::new(start, close.span.end),
        })
    }

    fn parse_maybe_equation(&mut self) -> ParseResult<Expr> {
        let lhs = self.parse_expr()?;
        if matches!(self.peek_kind(), Some(TokenKind::Equals)) {
            self.advance();
            let rhs = self.parse_expr()?;
            let span = Span::new(lhs.span().start, rhs.span().end);
            Ok(Expr::Equation {
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span,
            })
        } else {
            Ok(lhs)
        }
    }

    fn parse_plot(&mut self, start: usize) -> ParseResult<Expr> {
        let open = self
            .advance()
            .expect("plot parser entered only when `(` is next");
        self.expect_after_open(&open)?;

        let expr = self.parse_expr()?;
        let (var, lower, upper) = match self.peek_kind() {
            Some(TokenKind::RParen) => ("x".to_string(), None, None),
            Some(TokenKind::Comma) => {
                self.advance();
                let var = self.expect_ident("plot range variable")?;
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

    fn parse_integral(&mut self, start: usize) -> ParseResult<Expr> {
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
        self.advance();

        let (mut lower, mut upper) = match leading_bounds {
            Some((lower, upper)) => (Some(Box::new(lower)), Some(Box::new(upper))),
            None => (None, None),
        };
        let mut end = diff_token.span.end;

        if matches!(self.peek_kind(), Some(TokenKind::Comma)) {
            self.advance();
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

    fn parse_derivative(&mut self, start: usize) -> ParseResult<Expr> {
        self.advance(); // `/`
        let var = match self.peek().cloned() {
            Some(token) => match differential_var(&token) {
                Some(var) => {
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

    fn parse_limit(&mut self, start: usize) -> ParseResult<Expr> {
        let var = self.expect_ident("limit variable")?;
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

    fn parse_sum_product(&mut self, kind: SumKind, start: usize) -> ParseResult<Expr> {
        let expr = self.parse_expr()?;
        self.expect_token(TokenKind::Comma, "`,`")?;
        let var = self.expect_ident("summation variable")?;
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

    fn parse_bound_atom(&mut self) -> ParseResult<Expr> {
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

    fn expect_ident(&mut self, what: &str) -> ParseResult<String> {
        match self.advance() {
            Some(Token {
                kind: TokenKind::Ident(name),
                ..
            }) => Ok(name),
            Some(token) => Err(Diagnostic {
                span: token.span,
                message: format!("expected {what}, found `{}`", token.lexeme),
                hint: None,
            }),
            None => Err(Diagnostic {
                span: self.eof_span(),
                message: format!("expected {what}, found end of input"),
                hint: None,
            }),
        }
    }

    fn expect_token(&mut self, kind: TokenKind, what: &str) -> ParseResult<Token> {
        match self.advance() {
            Some(token) if token.kind == kind => Ok(token),
            Some(token) => Err(Diagnostic {
                span: token.span,
                message: format!("expected {what}, found `{}`", token.lexeme),
                hint: None,
            }),
            None => Err(Diagnostic {
                span: self.eof_span(),
                message: format!("expected {what}, found end of input"),
                hint: None,
            }),
        }
    }

    fn expect_after_open(&self, open: &Token) -> ParseResult<()> {
        match self.peek() {
            Some(token) if matches!(token.kind, TokenKind::RParen) => Err(Diagnostic {
                span: token.span,
                message: "expected expression, found `)`".to_string(),
                hint: None,
            }),
            None => Err(self.unclosed_paren(open.span)),
            Some(_) => Ok(()),
        }
    }

    fn parse_group(&mut self, open_span: Span) -> ParseResult<Expr> {
        if let Some(token) = self.peek() {
            if matches!(token.kind, TokenKind::RParen) {
                return Err(Diagnostic {
                    span: token.span,
                    message: "expected expression, found `)`".to_string(),
                    hint: None,
                });
            }
        }

        let mut inner = self.parse_expr()?;

        match self.peek() {
            Some(token) if matches!(token.kind, TokenKind::RParen) => {
                let close_span = token.span;
                self.advance();
                set_span(&mut inner, Span::new(open_span.start, close_span.end));
                Ok(inner)
            }
            Some(token) => Err(Diagnostic {
                span: token.span,
                message: format!("expected `)`, found `{}`", token.lexeme),
                hint: Some("add a matching `)`".to_string()),
            }),
            None => Err(self.unclosed_paren(open_span)),
        }
    }

    fn unclosed_paren(&self, open_span: Span) -> Diagnostic {
        Diagnostic {
            span: open_span,
            message: "unclosed `(`".to_string(),
            hint: Some("add a matching `)`".to_string()),
        }
    }
}

fn set_span(expr: &mut Expr, span: Span) {
    match expr {
        Expr::Number { span: s, .. }
        | Expr::Ident { span: s, .. }
        | Expr::Unary { span: s, .. }
        | Expr::Binary { span: s, .. }
        | Expr::Call { span: s, .. }
        | Expr::Equation { span: s, .. }
        | Expr::Integral { span: s, .. }
        | Expr::Derivative { span: s, .. }
        | Expr::Limit { span: s, .. }
        | Expr::SumProduct { span: s, .. }
        | Expr::Plot { span: s, .. } => *s = span,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mathlang::ast::{BinaryOp, SumKind, UnaryOp};
    use crate::mathlang::diagnostics::Span;

    fn expr(s: &str) -> Expr {
        match parse(s).unwrap() {
            Calculation::Expression(e) => e,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn precedence_and_associativity() {
        assert!(matches!(
            expr("2x + 3"),
            Expr::Binary {
                op: BinaryOp::Add,
                ..
            }
        ));
        assert!(matches!(
            expr("-x^2"),
            Expr::Unary {
                op: UnaryOp::Neg,
                ..
            }
        ));
        // -x^2 = -(x^2); 2^3^2 = 2^(3^2); 1/2x = (1/2)*x
        assert!(
            matches!(expr("2^3^2"), Expr::Binary { op: BinaryOp::Pow, rhs, .. } if matches!(*rhs, Expr::Binary { op: BinaryOp::Pow, .. }))
        );
        assert!(
            matches!(expr("1/2x"), Expr::Binary { op: BinaryOp::ImplicitMul, lhs, .. } if matches!(*lhs, Expr::Binary { op: BinaryOp::Div, .. }))
        );
    }

    #[test]
    fn implicit_multiplication_and_calls() {
        assert!(matches!(
            expr("(x+1)(x-1)"),
            Expr::Binary {
                op: BinaryOp::ImplicitMul,
                ..
            }
        ));
        assert!(
            matches!(expr("sin(x)"), Expr::Call { name, args, .. } if name == "sin" && args.len() == 1)
        );
    }

    #[test]
    fn reports_positioned_errors() {
        let e1 = parse("x +").unwrap_err();
        assert!(!e1.is_empty());
        let e2 = parse("(x+1").unwrap_err();
        assert_eq!(e2[0].span.start, 0);
        assert!(parse("2 @ 3").is_err());
    }

    #[test]
    fn unary_minus_binds_looser_than_power() {
        let Expr::Unary {
            op,
            expr: inner,
            span,
        } = expr("-x^2")
        else {
            panic!("expected unary");
        };
        assert_eq!(op, UnaryOp::Neg);
        assert_eq!(span, Span::new(0, 4));
        assert!(matches!(
            *inner,
            Expr::Binary {
                op: BinaryOp::Pow,
                ..
            }
        ));
        assert!(matches!(
            expr("+x"),
            Expr::Unary {
                op: UnaryOp::Pos,
                ..
            }
        ));
        assert!(matches!(
            expr("2^-1"),
            Expr::Binary {
                op: BinaryOp::Pow,
                rhs,
                ..
            } if matches!(*rhs, Expr::Unary { op: UnaryOp::Neg, .. })
        ));
    }

    #[test]
    fn left_associative_operators() {
        assert!(matches!(
            expr("1 - 2 - 3"),
            Expr::Binary {
                op: BinaryOp::Sub,
                lhs,
                ..
            } if matches!(*lhs, Expr::Binary { op: BinaryOp::Sub, .. })
        ));
        assert!(matches!(
            expr("2 * 3 / 4"),
            Expr::Binary {
                op: BinaryOp::Div,
                lhs,
                ..
            } if matches!(*lhs, Expr::Binary { op: BinaryOp::Mul, .. })
        ));
        assert!(matches!(
            expr("2x + 3"),
            Expr::Binary {
                op: BinaryOp::Add,
                lhs,
                rhs,
                span,
            } if matches!(*lhs, Expr::Binary { op: BinaryOp::ImplicitMul, .. })
                && matches!(*rhs, Expr::Number { .. })
                && span == Span::new(0, 6)
        ));
    }

    #[test]
    fn spans_and_literals() {
        assert_eq!(
            expr(" 1.5e-3 "),
            Expr::Number {
                value: "1.5e-3".into(),
                span: Span::new(1, 7),
            }
        );
        assert_eq!(expr("(x+1)").span(), Span::new(0, 5));
        assert_eq!(expr("2x + 3").span(), Span::new(0, 6));
        assert_eq!(expr("  x  ").span(), Span::new(2, 3));
    }

    #[test]
    fn calls_with_multiple_arguments_and_nesting() {
        assert!(matches!(
            expr("max(1, x + 2, sin(y))"),
            Expr::Call { name, args, span }
                if name == "max"
                    && args.len() == 3
                    && span == Span::new(0, 21)
                    && matches!(args[0], Expr::Number { .. })
                    && matches!(args[2], Expr::Call { ref name, .. } if name == "sin")
        ));
        assert!(matches!(
            expr("sin(x)^2"),
            Expr::Binary {
                op: BinaryOp::Pow,
                lhs,
                ..
            } if matches!(*lhs, Expr::Call { .. })
        ));
    }

    #[test]
    fn parenthesized_implicit_multiplication_and_numbers() {
        assert!(matches!(
            expr("2(x + 1)"),
            Expr::Binary {
                op: BinaryOp::ImplicitMul,
                rhs,
                ..
            } if matches!(*rhs, Expr::Binary { op: BinaryOp::Add, .. })
        ));
        assert!(matches!(
            expr("2 pi x"),
            Expr::Binary {
                op: BinaryOp::ImplicitMul,
                lhs,
                rhs,
                ..
            } if matches!(*lhs, Expr::Binary { op: BinaryOp::ImplicitMul, .. })
                && matches!(*rhs, Expr::Ident { ref name, .. } if name == "x")
        ));
    }

    #[test]
    fn reports_errors_with_useful_spans() {
        let err = parse("x +").unwrap_err();
        assert_eq!(err[0].span, Span::new(3, 3));

        let err = parse("x + )").unwrap_err();
        assert_eq!(err[0].span, Span::new(4, 5));

        let err = parse("(x+1))").unwrap_err();
        assert_eq!(err[0].span, Span::new(5, 6));

        let err = parse("2 = 3").unwrap_err();
        assert_eq!(err[0].span, Span::new(2, 3));

        let err = parse("").unwrap_err();
        assert!(!err.is_empty());

        let err = parse("sin()").unwrap_err();
        assert_eq!(err[0].span, Span::new(4, 5));

        let err = parse("f(1,").unwrap_err();
        assert!(!err.is_empty());
    }

    #[test]
    fn calculation_is_expression_for_bare_input() {
        assert!(matches!(
            parse("2+2").unwrap(),
            Calculation::Expression(Expr::Binary {
                op: BinaryOp::Add,
                ..
            })
        ));
    }

    #[test]
    fn parses_integrals_in_both_forms() {
        assert!(matches!(
            expr("int x^2 sin(x) dx"),
            Expr::Integral {
                var,
                lower: None,
                ..
            } if var == "x"
        ));
        assert!(matches!(
            expr("int x^2 sin(x) dx, x=0..pi"),
            Expr::Integral {
                lower: Some(_),
                upper: Some(_),
                ..
            }
        ));
        assert!(matches!(
            expr("int 0..pi x^2 sin(x) dx"),
            Expr::Integral {
                lower: Some(_),
                upper: Some(_),
                ..
            }
        ));
        assert!(matches!(
            expr("int 0..(2*pi) x dx"),
            Expr::Integral { upper: Some(_), .. }
        ));
        assert!(parse("int 0..pi/2 x dx").is_err()); // leading bounds must be bound atoms/parenthesized
        assert!(parse("int x^2 sin(x)").unwrap_err()[0]
            .message
            .contains("d"));
    }

    #[test]
    fn parses_derivative_limit_sum_and_solve() {
        assert!(matches!(
            expr("d/dx (x^3 e^x)"),
            Expr::Derivative { var, .. } if var == "x"
        ));
        assert!(matches!(
            expr("lim x->0 sin(x)/x"),
            Expr::Limit { var, target, .. }
                if var == "x" && matches!(*target, Expr::Number { .. })
        ));
        assert!(matches!(
            expr("sum 1/n^2, n=1..inf"),
            Expr::SumProduct {
                kind: SumKind::Sum,
                var,
                ..
            } if var == "n"
        ));
        let Calculation::Expression(e) = parse("solve(x^2 - 5x + 6 = 0, x)").unwrap() else {
            panic!()
        };
        assert!(
            matches!(e, Expr::Call { ref args, .. } if matches!(args[0], Expr::Equation { .. }))
        );
    }

    #[test]
    fn parses_plot_assignment_and_rejects_equations_outside_solve() {
        assert!(matches!(
            expr("plot(sin(x), x=-5..5)"),
            Expr::Plot {
                var,
                lower: Some(_),
                upper: Some(_),
                ..
            } if var == "x"
        ));
        assert!(matches!(
            expr("plot(sin(x))"),
            Expr::Plot {
                lower: None,
                upper: None,
                ..
            }
        ));
        let Calculation::Assignment { name, .. } = parse("a = 5").unwrap() else {
            panic!()
        };
        assert_eq!(name, "a");
        let err = parse("x^2 = 4").unwrap_err();
        assert!(err[0].hint.as_deref().unwrap_or("").contains("solve"));
        assert_eq!(
            parse("int x^2 dx, y=0..1").unwrap_err()[0].message,
            "integration variable mismatch"
        );
    }

    #[test]
    fn raw_sage_detection_and_empty_input() {
        assert!(
            matches!(parse("  sage: factor(x^2 - 1)").unwrap(), Calculation::RawSage { code, .. } if code == "factor(x^2 - 1)")
        );
        assert!(parse("sage:   ").is_err());
        assert!(parse("   ").is_err());
    }

    #[test]
    fn integral_edge_cases_and_differential_validation() {
        assert!(matches!(
            expr("int 1/(1+x^2) dx, x=-inf..inf"),
            Expr::Integral {
                var,
                lower: Some(_),
                upper: Some(_),
                ..
            } if var == "x"
        ));
        assert!(matches!(
            expr("int 0..(2*pi) x dx"),
            Expr::Integral {
                lower: Some(lower),
                upper: Some(upper),
                var,
                ..
            } if matches!(*lower, Expr::Number { ref value, .. } if value == "0")
                && matches!(*upper, Expr::Binary { .. })
                && var == "x"
        ));
        assert!(matches!(
            expr("int θ dθ"),
            Expr::Integral { var, .. } if var == "theta"
        ));
        for input in ["int x^2", "int x^2 dxy", "int x^2 dx,"] {
            assert!(parse(input).is_err(), "expected error for {input}");
        }
    }

    #[test]
    fn calculus_edge_cases() {
        assert!(matches!(
            expr("d/dθ sin(θ)"),
            Expr::Derivative { var, .. } if var == "theta"
        ));
        assert!(parse("d/x").is_err());
        assert!(parse("d/dx").is_err());
        assert!(parse("d/d").is_err());

        assert!(matches!(
            expr("lim x->(pi/2) sin(x)"),
            Expr::Limit { target, .. } if matches!(*target, Expr::Binary { .. })
        ));
        assert!(matches!(
            expr("lim x->-inf 1/x"),
            Expr::Limit { target, .. } if matches!(*target, Expr::Unary { .. })
        ));
        assert!(parse("lim x->pi/2 sin(x)").is_err()); // limit target must be a bound atom
        assert!(parse("lim x->0").is_err());
        assert!(parse("lim ->0 x").is_err());

        assert!(matches!(
            expr("prod 1/n^2, n=1..inf"),
            Expr::SumProduct {
                kind: SumKind::Product,
                var,
                ..
            } if var == "n"
        ));
        assert!(matches!(
            expr("Σ 1/n^2, n=1..inf"),
            Expr::SumProduct {
                kind: SumKind::Sum,
                ..
            }
        ));
        assert!(matches!(
            expr("∏ 1/n^2, n=1..inf"),
            Expr::SumProduct {
                kind: SumKind::Product,
                ..
            }
        ));
        assert!(matches!(
            expr("sum 1/n^2, n=-inf..inf"),
            Expr::SumProduct { lower, .. } if matches!(*lower, Expr::Unary { .. })
        ));
        assert!(parse("sum 1/n^2").is_err());

        let Calculation::Expression(call) = parse("solve(x^2 = 4)").unwrap() else {
            panic!()
        };
        assert!(matches!(
            call,
            Expr::Call { ref args, .. }
                if args.len() == 1 && matches!(args[0], Expr::Equation { .. })
        ));
        assert!(parse("simplify(x = 2)").is_err());
        assert!(parse("f(x = 2)").is_err());
    }

    #[test]
    fn plot_and_assignment_edge_cases() {
        let Expr::Plot {
            expr: inner,
            var,
            lower,
            upper,
            ..
        } = expr("plot(sin(x))")
        else {
            panic!("expected plot");
        };
        assert_eq!(var, "x");
        assert!(lower.is_none() && upper.is_none());
        assert!(matches!(*inner, Expr::Call { ref name, .. } if name == "sin"));

        let Expr::Plot {
            var, lower, upper, ..
        } = expr("plot(x^2, y=-1..2)")
        else {
            panic!("expected plot");
        };
        assert_eq!(var, "y");
        assert!(matches!(lower.as_deref(), Some(Expr::Unary { .. })));
        assert!(matches!(
            upper.as_deref(),
            Some(Expr::Number { value, .. }) if value == "2"
        ));

        let Calculation::Assignment { name, value, span } = parse("a = 5").unwrap() else {
            panic!()
        };
        assert_eq!(name, "a");
        assert!(matches!(value, Expr::Number { ref value, .. } if value == "5"));
        assert_eq!(span, Span::new(0, 5));

        assert!(parse("a =").is_err());
        assert!(parse("a = b = 2").is_err());
        assert!(parse("plot()").is_err());
        assert!(parse("plot(sin(x), x=-5)").is_err());
        assert!(parse("plot(sin(x)").is_err());
    }

    #[test]
    fn parses_symbolic_constant_declarations() {
        let Calculation::ConstantDeclaration { name, span } = parse("phi = const").unwrap() else {
            panic!()
        };
        assert_eq!(name, "phi");
        assert_eq!(span, Span::new(0, 11));
        let Calculation::ConstantDeclaration { name, span } = parse("φ = const").unwrap() else {
            panic!()
        };
        assert_eq!(name, "phi");
        assert_eq!(span, Span::new(0, 10));
        // ordinary assignment still wins when RHS is not const
        assert!(matches!(
            parse("phi = 2").unwrap(),
            Calculation::Assignment { .. }
        ));
        for bad in [
            "pi = const",
            "e = const",
            "inf = const",
            "oo = const",
            "sin = const",
            "int = const",
            "solve = const",
            "const = 3",
            "x = const + 1",
            "const",
        ] {
            let err = parse(bad).unwrap_err();
            assert!(!err.is_empty(), "{bad} should fail");
        }
        let err = parse("pi = const").unwrap_err();
        assert!(err[0].message.contains("built-in"));
        let err = parse("sin = const").unwrap_err();
        assert!(err[0].message.contains("built-in"));
        let err = parse("const = 3").unwrap_err();
        assert!(err[0].message.contains("name = const"));
        let err = parse("x = const + 1").unwrap_err();
        assert!(err[0].message.contains("name = const"));
        let err = parse("const").unwrap_err();
        assert!(err[0].message.contains("name = const"));
    }

    #[test]
    fn rejects_reserved_and_internal_constant_names_with_friendly_diagnostic() {
        let reserved = [
            // Friendly constants and worker/lowering constants.
            "pi",
            "e",
            "inf",
            "oo",
            "const",
            // Friendly functions and aliases.
            "sin",
            "cos",
            "tan",
            "cot",
            "sec",
            "csc",
            "asin",
            "arcsin",
            "acos",
            "arccos",
            "atan",
            "arctan",
            "sinh",
            "cosh",
            "tanh",
            "ln",
            "log",
            "exp",
            "sqrt",
            "abs",
            // Friendly commands/constructs.
            "int",
            "lim",
            "sum",
            "prod",
            "solve",
            "simplify",
            "factor",
            "expand",
            "approx",
            "plot",
            // Sage/worker targets emitted by friendly lowering or the worker.
            "var",
            "N",
            "diff",
            "integrate",
            "limit",
            "product",
            // Internal worker names / any leading double-underscore name.
            "__builtins__",
            "__localcas_solve_auto__",
            "__custom_internal",
        ];
        for name in reserved {
            let input = format!("{name} = const");
            let err = parse(&input).unwrap_err();
            assert_eq!(err.len(), 1, "{name}");
            assert!(
                err[0].message.contains("built-in or reserved"),
                "{input}: {:?}",
                err[0].message
            );
            assert_eq!(err[0].span, Span::new(0, input.len()), "{name}");
        }

        let err = parse("__builtins__ = const").unwrap_err();
        assert!(
            err[0].hint.as_deref().unwrap_or("").contains("internal"),
            "hint: {:?}",
            err[0].hint
        );

        // Greek names normalize before reservation checks.
        assert!(parse("π = const").unwrap_err()[0]
            .message
            .contains("built-in or reserved"));

        // Ordinary names (including single leading underscore) stay allowed.
        for good in ["phi = const", "my_var = const", "_phi = const"] {
            assert!(
                matches!(
                    parse(good).unwrap(),
                    Calculation::ConstantDeclaration { .. }
                ),
                "{good} should be allowed"
            );
        }
    }

    #[test]
    fn raw_sage_and_empty_input_edges() {
        assert!(matches!(
            parse("sage:factor(x - 1)").unwrap(),
            Calculation::RawSage { code, .. } if code == "factor(x - 1)"
        ));
        assert!(matches!(
            parse("  sage:   factor(x - 1)  ").unwrap(),
            Calculation::RawSage { code, .. } if code == "factor(x - 1)"
        ));
        let err = parse("sage:   ").unwrap_err();
        assert_eq!(err[0].message, "Enter Sage code after 'sage:'");
        assert!(parse("sage:").is_err());
        assert!(parse("   ").is_err());
    }
}
