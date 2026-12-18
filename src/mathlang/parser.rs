use crate::mathlang::ast::{BinaryOp, Calculation, Expr, UnaryOp};
use crate::mathlang::diagnostics::{Diagnostic, Span};
use crate::mathlang::lexer::{lex, Token, TokenKind};

pub fn parse(input: &str) -> Result<Calculation, Vec<Diagnostic>> {
    let tokens = lex(input)?;

    if tokens.is_empty() {
        return Err(vec![Diagnostic {
            span: Span::new(0, input.len()),
            message: "empty input".to_string(),
            hint: None,
        }]);
    }

    let mut parser = Parser {
        tokens,
        pos: 0,
        input_len: input.len(),
    };

    let expr = parser.parse_expr().map_err(|diagnostic| vec![diagnostic])?;

    if let Some(token) = parser.peek() {
        return Err(vec![Diagnostic {
            span: token.span,
            message: format!("unexpected token `{}`", token.lexeme),
            hint: None,
        }]);
    }

    Ok(Calculation::Expression(expr))
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    input_len: usize,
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
                if matches!(self.peek_kind(), Some(TokenKind::LParen)) {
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
            let arg = self.parse_expr()?;
            args.push(arg);

            match self.peek_kind() {
                Some(TokenKind::Comma) => {
                    self.advance();
                }
                Some(TokenKind::RParen) => break,
                Some(_) => {
                    let token = self.peek().expect("peeked token");
                    return Err(Diagnostic {
                        span: token.span,
                        message: format!(
                            "expected `,` or `)` in call to `{name}`, found `{}`",
                            token.lexeme
                        ),
                        hint: None,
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
    use crate::mathlang::ast::{BinaryOp, UnaryOp};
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

        let err = parse("x = 2").unwrap_err();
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
}
