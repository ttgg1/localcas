use super::helpers::imaginary_unit_binding_diagnostic;
use super::helpers::*;
use super::ParseResult;
use super::Parser;
use crate::mathlang::ast::*;
use crate::mathlang::diagnostics::{Diagnostic, Span};
use crate::mathlang::lexer::TokenKind;
use crate::mathlang::names::*;

pub(super) fn validate_transform_variable(
    command: &str,
    name: &str,
    span: Span,
    role: &str,
) -> ParseResult<()> {
    if is_imaginary_unit_name(name) {
        Err(imaginary_unit_binding_diagnostic(
            name,
            span,
            &format!("the `{command}` {role} variable"),
        ))
    } else if is_reserved_constant_name(name) {
        let hint = if name.starts_with("__") {
            "names starting with `__` are reserved for internal use; choose another variable name, e.g. `t`"
                .to_string()
        } else {
            "choose another variable name, e.g. `t`".to_string()
        };
        Err(Diagnostic {
            span,
            message: format!(
                "`{name}` is a built-in or reserved name and cannot be used as the `{command}` {role} variable"
            ),
            hint: Some(hint),
        })
    } else {
        Ok(())
    }
}
impl Parser {
    pub(super) fn parse_transform(
        &mut self,
        command: &str,
        kind: TransformKind,
        start: usize,
    ) -> ParseResult<Expr> {
        let open = self
            .advance()
            .expect("transform parser entered only when `(` is next");
        let signature = format!("{command}(expr, source, target)");
        let arity_error = |found: usize, span: Span| Diagnostic {
            span,
            message: format!(
                "`{command}(...)` expects 3 arguments (expr, source, target), found {found}"
            ),
            hint: Some(format!("write `{signature}`")),
        };
        if matches!(self.peek_kind(), Some(TokenKind::RParen)) {
            let close_span = self.peek().expect("peeked token").span;
            return Err(arity_error(0, close_span));
        }
        self.expect_after_open(&open)?;

        let first = self.parse_maybe_equation()?;
        if matches!(self.peek_kind(), Some(TokenKind::DoubleEquals)) {
            let token = self.peek().expect("peeked token");
            return Err(Diagnostic {
                span: token.span,
                message: format!(
                    "`{command}(...)` expects a scalar expression as its first argument, not an equation"
                ),
                hint: Some(format!(
                    "write `{command}(expr, source, target)` with one scalar expression"
                )),
            });
        }
        if let Some(kind_name) = non_scalar_argument_kind(&first) {
            return Err(Diagnostic {
                span: first.span(),
                message: format!(
                    "`{command}(...)` expects a scalar expression as its first argument, not {kind_name}"
                ),
                hint: Some(format!(
                    "write `{command}(expr, source, target)` with one scalar expression"
                )),
            });
        }

        match self.peek_kind() {
            Some(TokenKind::Comma) => {
                self.advance();
            }
            Some(TokenKind::RParen) => {
                let span = self.peek().expect("peeked token").span;
                return Err(arity_error(1, span));
            }
            Some(_) => {
                let token = self.peek().expect("peeked token").clone();
                return Err(Diagnostic {
                    span: token.span,
                    message: format!(
                        "expected `,` or `)` in call to `{command}`, found `{}`",
                        token.lexeme
                    ),
                    hint: Some(format!("write `{signature}`")),
                });
            }
            None => return Err(self.unclosed_paren(open.span)),
        }

        let (source, _) = self.parse_transform_variable(command, "source", &signature, 1)?;
        match self.peek_kind() {
            Some(TokenKind::Comma) => {
                self.advance();
            }
            Some(TokenKind::RParen) => {
                let span = self.peek().expect("peeked token").span;
                return Err(arity_error(2, span));
            }
            Some(_) => {
                let token = self.peek().expect("peeked token").clone();
                return Err(Diagnostic {
                    span: token.span,
                    message: format!(
                        "expected `,` or `)` in call to `{command}`, found `{}`",
                        token.lexeme
                    ),
                    hint: Some(format!("write `{signature}`")),
                });
            }
            None => return Err(self.unclosed_paren(open.span)),
        }

        let (target, target_span) =
            self.parse_transform_variable(command, "target", &signature, 2)?;
        if source == target {
            return Err(Diagnostic {
                span: target_span,
                message: format!(
                    "`{command}(...)` source and target variables must be distinct, found `{source}` for both"
                ),
                hint: Some(format!(
                    "choose different variable names, e.g. `{command}(expr, t, s)`"
                )),
            });
        }

        let close_span = match self.peek_kind() {
            Some(TokenKind::RParen) => self.advance().expect("peeked token").span,
            Some(TokenKind::Comma) => {
                let token = self.peek().expect("peeked token");
                return Err(Diagnostic {
                    span: token.span,
                    message: format!(
                        "too many arguments to `{command}(...)`: expects 3 arguments (expr, source, target)"
                    ),
                    hint: Some(format!(
                        "remove the extra argument; write `{signature}`"
                    )),
                });
            }
            Some(_) => {
                let token = self.peek().expect("peeked token").clone();
                return Err(Diagnostic {
                    span: token.span,
                    message: format!(
                        "expected `)` in call to `{command}`, found `{}`",
                        token.lexeme
                    ),
                    hint: Some(format!("write `{signature}`")),
                });
            }
            None => return Err(self.unclosed_paren(open.span)),
        };

        if expression_free_variables(&first)
            .iter()
            .any(|(name, _)| name == &target)
        {
            return Err(Diagnostic {
                span: target_span,
                message: format!(
                    "`{command}(...)` target variable `{target}` must be fresh; it appears in the input expression"
                ),
                hint: Some(format!(
                    "choose a target variable that does not occur in the expression, e.g. `{command}(expr, t, u)`"
                )),
            });
        }

        Ok(Expr::Transform {
            kind,
            expr: Box::new(first),
            source,
            target,
            span: Span::new(start, close_span.end),
        })
    }

    pub(super) fn parse_transform_variable(
        &mut self,
        command: &str,
        role: &str,
        signature: &str,
        found_before: usize,
    ) -> ParseResult<(String, Span)> {
        match self.peek() {
            Some(token) if matches!(token.kind, TokenKind::RParen) => {
                let span = token.span;
                Err(Diagnostic {
                    span,
                    message: format!(
                        "`{command}(...)` expects 3 arguments (expr, source, target), found {found_before}"
                    ),
                    hint: Some(format!("write `{signature}`")),
                })
            }
            None => Err(Diagnostic {
                span: self.eof_span(),
                message: format!(
                    "expected a {role} variable identifier in `{command}(...)`, found end of input"
                ),
                hint: Some(format!(
                    "write plain variable names such as `{command}(expr, t, s)`"
                )),
            }),
            Some(token) if matches!(token.kind, TokenKind::Hash) => Err(self
                .physical_constant_role_diagnostic(&format!("the `{command}` {role} variable"))
                .expect("peeked hash token")),
            Some(_) => {
                let token = self.advance().expect("peeked token");
                match token.kind {
                    TokenKind::Ident(name) => {
                        validate_transform_variable(command, &name, token.span, role)?;
                        Ok((name, token.span))
                    }
                    _ => Err(Diagnostic {
                        span: token.span,
                        message: format!(
                            "expected a {role} variable identifier in `{command}(...)`, found `{}`",
                            token.lexeme
                        ),
                        hint: Some(format!(
                            "write plain variable names such as `{command}(expr, t, s)`"
                        )),
                    }),
                }
            }
        }
    }
}
