use super::helpers::*;
use super::ParseResult;
use super::Parser;
use crate::mathlang::ast::*;
use crate::mathlang::diagnostics::{Diagnostic, Span};
use crate::mathlang::lexer::{Token, TokenKind};
use crate::mathlang::names::*;

impl Parser {
    pub(super) fn looks_like_parenthesized_nint_prefix(&self) -> bool {
        if !matches!(self.peek_kind(), Some(TokenKind::LParen)) {
            return false;
        }
        let mut depth = 0usize;
        let mut has_top_level_comma = false;
        let mut close_index = None;
        for (offset, token) in self.tokens[self.pos..].iter().enumerate() {
            match token.kind {
                TokenKind::LParen => depth += 1,
                TokenKind::RParen => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        close_index = Some(self.pos + offset);
                        break;
                    }
                }
                TokenKind::Comma if depth == 1 => has_top_level_comma = true,
                _ => {}
            }
        }
        if has_top_level_comma {
            return false;
        }
        let Some(close_index) = close_index else {
            return false;
        };
        let mut depth = 0usize;
        for token in &self.tokens[close_index + 1..] {
            match token.kind {
                TokenKind::LParen | TokenKind::LBracket => depth += 1,
                TokenKind::RParen | TokenKind::RBracket => {
                    depth = depth.saturating_sub(1);
                }
                TokenKind::DotDot if depth == 0 => return true,
                _ => {}
            }
        }
        false
    }

    pub(super) fn prefix_bound_atom_start(&self, min: usize, dotdot_index: usize) -> Option<usize> {
        if dotdot_index <= min || dotdot_index > self.tokens.len() {
            return None;
        }
        let mut index = dotdot_index - 1;
        let atom_start = match &self.tokens[index].kind {
            TokenKind::Number(_) | TokenKind::Ident(_) => index,
            TokenKind::RParen => {
                let mut depth = 0usize;
                let mut found = None;
                loop {
                    match self.tokens[index].kind {
                        TokenKind::RParen => depth += 1,
                        TokenKind::LParen => {
                            depth = depth.saturating_sub(1);
                            if depth == 0 {
                                found = Some(index);
                                break;
                            }
                        }
                        _ => {}
                    }
                    if index == min {
                        break;
                    }
                    index -= 1;
                }
                found?
            }
            _ => return None,
        };
        let mut start = atom_start;
        while start > min
            && matches!(
                self.tokens[start - 1].kind,
                TokenKind::Plus | TokenKind::Minus
            )
        {
            start -= 1;
        }
        Some(start)
    }

    pub(super) fn parse_nint_prefix(&mut self, start: usize) -> ParseResult<Expr> {
        let mut depth = 0usize;
        let mut dotdot_index = None;
        for (offset, token) in self.tokens[self.pos..].iter().enumerate() {
            match token.kind {
                TokenKind::LParen | TokenKind::LBracket => depth += 1,
                TokenKind::RParen | TokenKind::RBracket => {
                    depth = depth.saturating_sub(1);
                }
                TokenKind::DotDot if depth == 0 => {
                    dotdot_index = Some(self.pos + offset);
                    break;
                }
                _ => {}
            }
        }
        let Some(dotdot_index) = dotdot_index else {
            let hint =
                "write `nint x^2 0..4` or the explicit call form `nint(x^2, x=0..4)`".to_string();
            let message = if self.pos >= self.tokens.len() {
                "expected an integrand and range after `nint`, e.g. `nint x^2 0..4`".to_string()
            } else {
                "missing range `a..b` in `nint ... a..b` shorthand; expected `..` between the bounds, e.g. `nint x^2 0..4`"
                    .to_string()
            };
            return Err(Diagnostic {
                span: self.eof_span(),
                message,
                hint: Some(hint),
            });
        };
        let dotdot_token = self.tokens[dotdot_index].clone();
        let lower_bound_hint =
            "write a bound atom such as `0`, `pi`, `-inf`, or `(pi/2)` before `..`, e.g. `nint x^2 0..4`"
                .to_string();
        let Some(lower_start) = self.prefix_bound_atom_start(self.pos, dotdot_index) else {
            return Err(Diagnostic {
                span: dotdot_token.span,
                message: "malformed range in `nint ... a..b`: expected a lower bound before `..`"
                    .to_string(),
                hint: Some(lower_bound_hint),
            });
        };
        if lower_start == self.pos {
            return Err(Diagnostic {
                span: self.tokens[lower_start].span,
                message: "expected an integrand before the range in `nint ... a..b`".to_string(),
                hint: Some(
                    "write `nint x^2 0..4` or the explicit call form `nint(x^2, x=0..4)`"
                        .to_string(),
                ),
            });
        }

        let integrand_tokens = self.tokens[self.pos..lower_start].to_vec();
        let integrand_eof = self.tokens[lower_start].span.start;
        let mut integrand_parser = Parser {
            tokens: integrand_tokens,
            pos: 0,
            input_len: integrand_eof,
            stop_at_differential: self.stop_at_differential,
            stop_adjacent_numbers: self.stop_adjacent_numbers,
            allow_prime: false,
        };
        let integrand = match integrand_parser.parse_expr() {
            Ok(expr) => {
                if let Some(extra) = integrand_parser.peek() {
                    return Err(Diagnostic {
                        span: extra.span,
                        message: format!(
                            "unexpected `{}` in `nint` integrand before the range",
                            extra.lexeme
                        ),
                        hint: Some(
                            "write `nint x^2 0..4` or the explicit call form `nint(x^2, x=0..4)`"
                                .to_string(),
                        ),
                    });
                }
                expr
            }
            Err(error) => {
                let incomplete = matches!(
                    self.tokens
                        .get(lower_start.saturating_sub(1))
                        .map(|token| &token.kind),
                    Some(
                        TokenKind::Plus
                            | TokenKind::Minus
                            | TokenKind::Star
                            | TokenKind::Slash
                            | TokenKind::Caret
                            | TokenKind::Equals
                            | TokenKind::LParen
                            | TokenKind::Comma
                    )
                );
                if incomplete {
                    return Err(Diagnostic {
                        span: dotdot_token.span,
                        message:
                            "malformed range in `nint ... a..b`: expected a lower bound before `..`"
                                .to_string(),
                        hint: Some(lower_bound_hint),
                    });
                }
                return Err(error);
            }
        };
        if let Some(kind) = non_scalar_argument_kind(&integrand) {
            return Err(Diagnostic {
                span: integrand.span(),
                message: format!("`nint(...)` expects a scalar integrand, not {kind}"),
                hint: Some("write `nint x^2 0..4` or `nint(x^2, x=0..4)`".to_string()),
            });
        }

        self.pos = lower_start;
        let lower = self.parse_bound_atom()?;
        if self.pos != dotdot_index {
            let span = self
                .tokens
                .get(self.pos)
                .map(|token| token.span)
                .unwrap_or(dotdot_token.span);
            return Err(Diagnostic {
                span,
                message: "malformed range in `nint ... a..b`: expected `..` after the lower bound"
                    .to_string(),
                hint: Some(lower_bound_hint),
            });
        }
        self.advance(); // consume `..`
        let upper = match self.peek() {
            None => {
                return Err(Diagnostic {
                    span: self.eof_span(),
                    message:
                        "expected upper bound expression after `..` in `nint ... a..b`, found end of input"
                            .to_string(),
                    hint: Some("add an upper bound such as `nint x^2 0..4`".to_string()),
                });
            }
            Some(token)
                if matches!(
                    token.kind,
                    TokenKind::DotDot | TokenKind::Comma | TokenKind::RParen | TokenKind::Equals
                ) =>
            {
                let span = token.span;
                let lexeme = token.lexeme.clone();
                return Err(Diagnostic {
                    span,
                    message: format!(
                        "expected upper bound expression after `..` in `nint ... a..b`, found `{lexeme}`"
                    ),
                    hint: Some("add an upper bound such as `nint x^2 0..4`".to_string()),
                });
            }
            Some(_) => self.parse_bound_atom()?,
        };
        let end = upper.span().end;

        let free_variables = expression_free_variables(&integrand);
        match free_variables.as_slice() {
            [(name, span)] => {
                if is_imaginary_unit_name(name) {
                    return Err(imaginary_unit_binding_diagnostic(
                        name,
                        *span,
                        "a numerical integration variable",
                    ));
                }
                Ok(Expr::NInt {
                    expr: Box::new(integrand),
                    var: name.clone(),
                    lower: Box::new(lower),
                    upper: Box::new(upper),
                    span: Span::new(start, end),
                })
            }
            _ => {
                let names: Vec<&str> = free_variables
                    .iter()
                    .map(|(name, _)| name.as_str())
                    .collect();
                let message = if names.is_empty() {
                    "`nint ... a..b` shorthand needs an integrand with exactly one free variable to infer the integration variable; found no free variables. Use the explicit form `nint(expr, x=a..b)`."
                        .to_string()
                } else {
                    format!(
                        "`nint ... a..b` shorthand needs an integrand with exactly one free variable to infer the integration variable; found {} free variables ({}). Use the explicit form `nint(expr, x=a..b)`.",
                        names.len(),
                        names.join(", ")
                    )
                };
                Err(Diagnostic {
                    span: integrand.span(),
                    message,
                    hint: Some(
                        "use the explicit call form `nint(expr, x=a..b)`, e.g. `nint(x^2, x=0..4)` or `nint(1, x=0..1)`"
                            .to_string(),
                    ),
                })
            }
        }
    }

    pub(super) fn parse_nint(&mut self, start: usize) -> ParseResult<Expr> {
        self.parse_numeric_range(start, "nint", false)
    }

    pub(super) fn parse_find_root(&mut self, start: usize) -> ParseResult<Expr> {
        self.parse_numeric_range(start, "find_root", true)
    }

    pub(super) fn parse_numeric_range(
        &mut self,
        start: usize,
        call: &str,
        allow_equation: bool,
    ) -> ParseResult<Expr> {
        let open = self
            .advance()
            .expect("numeric range parser entered only when `(` is next");
        self.expect_after_open(&open)?;

        let first = if allow_equation {
            self.parse_maybe_equation()?
        } else {
            self.parse_expr()?
        };
        if call == "nint" {
            if let Some(kind) = non_scalar_argument_kind(&first) {
                return Err(Diagnostic {
                    span: first.span(),
                    message: format!("`nint(...)` expects a scalar integrand, not {kind}"),
                    hint: Some("write `nint(sin(x), x=0..pi)`".to_string()),
                });
            }
        } else if let Some(kind) = non_scalar_argument_kind(&first) {
            if kind != "an equation" {
                return Err(Diagnostic {
                    span: first.span(),
                    message: format!(
                        "`find_root(...)` expects an expression or equation, not {kind}"
                    ),
                    hint: Some(
                        "write `find_root(x^2 = 4, x=0..3)` or `find_root(x^2 - 4, x=0..3)`"
                            .to_string(),
                    ),
                });
            }
        }

        let usage = format!("{call}(expr, x=a..b)");
        match self.peek_kind() {
            Some(TokenKind::Comma) => {
                self.advance();
            }
            Some(TokenKind::RParen) => {
                let span = self.peek().expect("peeked token").span;
                return Err(Diagnostic {
                    span,
                    message: format!("`{call}(...)` requires a range, e.g. `{usage}`"),
                    hint: Some("add a range such as `x=0..pi`".to_string()),
                });
            }
            Some(TokenKind::Equals | TokenKind::DoubleEquals) if !allow_equation => {
                let token = self.peek().expect("peeked token");
                return Err(Diagnostic {
                    span: token.span,
                    message: format!(
                        "`{call}(...)` expects an expression, not an equation; write `=` only in the range bounds"
                    ),
                    hint: Some(
                        "write `nint(sin(x), x=0..pi)`; use `find_root(x^2 = 4, x=0..3)` for equations"
                            .to_string(),
                    ),
                });
            }
            Some(TokenKind::Equals) => {
                let token = self.peek().expect("peeked token");
                return Err(Diagnostic {
                    span: token.span,
                    message: format!("unexpected `=` in `{call}(...)`: expected `,` or `)`"),
                    hint: Some(format!("write `{usage}`")),
                });
            }
            Some(TokenKind::DotDot) => {
                let token = self.peek().expect("peeked token");
                return Err(Diagnostic {
                    span: token.span,
                    message: format!("unexpected `..` in `{call}(...)`: expected `,` or `)`"),
                    hint: Some(format!("write `{usage}`")),
                });
            }
            Some(_) => {
                let token = self.peek().expect("peeked token").clone();
                return Err(Diagnostic {
                    span: token.span,
                    message: format!(
                        "expected `,` or `)` in call to `{call}`, found `{}`",
                        token.lexeme
                    ),
                    hint: Some(format!("write `{usage}`")),
                });
            }
            None => return Err(self.unclosed_paren(open.span)),
        }

        let (role, binding_hint) = if call == "nint" {
            (
                "a numerical integration variable",
                "write `x=a..b` with a range such as `x=0..pi`",
            )
        } else {
            (
                "a root-finding variable",
                "write `x=a..b` with a range such as `x=0..3`",
            )
        };
        let var = self.expect_numeric_binding_ident(call, "range variable", role, binding_hint)?;
        let range_hint =
            format!("write `{var}=a..b` with `=` before the lower bound and `..` between bounds");
        match self.peek_kind() {
            Some(TokenKind::Equals) => {
                self.advance();
            }
            Some(TokenKind::DotDot) => {
                let span = self.peek().expect("peeked token").span;
                return Err(Diagnostic {
                    span,
                    message: format!("expected `=` after range variable `{var}`, found `..`"),
                    hint: Some(range_hint),
                });
            }
            Some(_) => {
                let token = self.peek().expect("peeked token").clone();
                return Err(Diagnostic {
                    span: token.span,
                    message: format!(
                        "expected `=` after range variable `{var}`, found `{}`",
                        token.lexeme
                    ),
                    hint: Some(range_hint),
                });
            }
            None => {
                return Err(Diagnostic {
                    span: self.eof_span(),
                    message: format!(
                        "expected `=` after range variable `{var}`, found end of input"
                    ),
                    hint: Some(range_hint),
                });
            }
        }

        let lower = self.parse_numeric_bound(call, &var, "lower")?;
        match self.peek_kind() {
            Some(TokenKind::DotDot) => {
                self.advance();
            }
            Some(TokenKind::Equals) => {
                let span = self.peek().expect("peeked token").span;
                return Err(Diagnostic {
                    span,
                    message: format!("expected `..` between bounds in `{call}(...)`, found `=`"),
                    hint: Some(range_hint),
                });
            }
            Some(_) => {
                let token = self.peek().expect("peeked token").clone();
                return Err(Diagnostic {
                    span: token.span,
                    message: format!(
                        "expected `..` between bounds in `{call}(...)`, found `{}`",
                        token.lexeme
                    ),
                    hint: Some(range_hint),
                });
            }
            None => {
                return Err(Diagnostic {
                    span: self.eof_span(),
                    message: format!(
                        "expected `..` between bounds in `{call}(...)`, found end of input"
                    ),
                    hint: Some(range_hint),
                });
            }
        }

        let upper = self.parse_numeric_bound(call, &var, "upper")?;
        let close_span = match self.peek_kind() {
            Some(TokenKind::RParen) => self.advance().expect("peeked closing paren").span,
            Some(TokenKind::Comma) => {
                let token = self.peek().expect("peeked token");
                return Err(Diagnostic {
                    span: token.span,
                    message: format!("too many arguments to `{call}(...)`; expected `{usage}`"),
                    hint: Some("remove the extra argument".to_string()),
                });
            }
            Some(TokenKind::Equals) => {
                let token = self.peek().expect("peeked token");
                return Err(Diagnostic {
                    span: token.span,
                    message: format!("unexpected `=` in `{call}(...)`: expected `,` or `)`"),
                    hint: Some(format!("write `{usage}`")),
                });
            }
            Some(TokenKind::DotDot) => {
                let token = self.peek().expect("peeked token");
                return Err(Diagnostic {
                    span: token.span,
                    message: format!("unexpected `..` in `{call}(...)`: expected `,` or `)`"),
                    hint: Some(format!(
                        "write `{call}(expr, x=a..b)` with a single `..` between the bounds"
                    )),
                });
            }
            Some(_) => {
                let token = self.peek().expect("peeked token").clone();
                return Err(Diagnostic {
                    span: token.span,
                    message: format!(
                        "expected `,` or `)` in call to `{call}`, found `{}`",
                        token.lexeme
                    ),
                    hint: Some(format!("write `{usage}`")),
                });
            }
            None => return Err(self.unclosed_paren(open.span)),
        };

        let span = Span::new(start, close_span.end);
        if call == "nint" {
            Ok(Expr::NInt {
                expr: Box::new(first),
                var,
                lower: Box::new(lower),
                upper: Box::new(upper),
                span,
            })
        } else {
            Ok(Expr::FindRoot {
                expr: Box::new(first),
                var,
                lower: Box::new(lower),
                upper: Box::new(upper),
                span,
            })
        }
    }

    pub(super) fn parse_numeric_bound(
        &mut self,
        call: &str,
        var: &str,
        position: &str,
    ) -> ParseResult<Expr> {
        let hint = format!("write `{var}=a..b` with lower and upper bounds such as `{var}=0..pi`");
        let operator = if position == "lower" { "=" } else { ".." };
        match self.peek() {
            Some(token)
                if matches!(
                    token.kind,
                    TokenKind::DotDot | TokenKind::Comma | TokenKind::RParen | TokenKind::Equals
                ) =>
            {
                let span = token.span;
                let lexeme = token.lexeme.clone();
                return Err(Diagnostic {
                    span,
                    message: format!(
                        "expected {position} bound expression after `{operator}` in `{call}(...)`, found `{lexeme}`"
                    ),
                    hint: Some(hint),
                });
            }
            None => {
                return Err(Diagnostic {
                    span: self.eof_span(),
                    message: format!(
                        "expected {position} bound expression after `{operator}` in `{call}(...)`, found end of input"
                    ),
                    hint: Some(hint),
                });
            }
            Some(_) => {}
        }
        let bound = self.parse_expr()?;
        if let Some(kind) = non_scalar_argument_kind(&bound) {
            return Err(Diagnostic {
                span: bound.span(),
                message: format!("`{call}(...)` expects a scalar {position} bound, not {kind}"),
                hint: Some(hint),
            });
        }
        Ok(bound)
    }

    pub(super) fn expect_numeric_binding_ident(
        &mut self,
        call: &str,
        what: &str,
        role: &str,
        hint: &str,
    ) -> ParseResult<String> {
        if let Some(diagnostic) = self.physical_constant_role_diagnostic(role) {
            return Err(diagnostic);
        }
        match self.advance() {
            Some(Token {
                kind: TokenKind::Ident(name),
                span,
                ..
            }) => {
                if is_imaginary_unit_name(&name) {
                    Err(imaginary_unit_binding_diagnostic(&name, span, role))
                } else if is_reserved_constant_name(&name) {
                    let hint = if name.starts_with("__") {
                        "names starting with `__` are reserved for internal use; choose another variable name, e.g. `x`"
                    } else {
                        "choose another variable name, e.g. `x`"
                    };
                    Err(Diagnostic {
                        span,
                        message: format!(
                            "`{name}` is a built-in or reserved name and cannot be used as {role}"
                        ),
                        hint: Some(hint.to_string()),
                    })
                } else {
                    Ok(name)
                }
            }
            Some(Token {
                kind: TokenKind::Equals,
                span,
                ..
            }) => Err(Diagnostic {
                span,
                message: format!("expected {what} before `=`, found `=`"),
                hint: Some(hint.to_string()),
            }),
            Some(token) => Err(Diagnostic {
                span: token.span,
                message: format!("expected {what} in `{call}(...)`, found `{}`", token.lexeme),
                hint: Some(hint.to_string()),
            }),
            None => Err(Diagnostic {
                span: self.eof_span(),
                message: format!("expected {what} in `{call}(...)`, found end of input"),
                hint: Some(hint.to_string()),
            }),
        }
    }

    pub(super) fn parse_nsolve(&mut self, start: usize) -> ParseResult<Expr> {
        let open = self
            .advance()
            .expect("nsolve parser entered only when `(` is next");
        self.expect_after_open(&open)?;

        let equation = self.parse_maybe_equation()?;
        if !matches!(equation, Expr::Equation { .. }) {
            let message = match non_scalar_argument_kind(&equation) {
                Some("a vector") => {
                    "`nsolve(...)` expects an equation with `=` or `==` as the first argument, not a vector"
                        .to_string()
                }
                Some("a matrix") => {
                    "`nsolve(...)` expects an equation with `=` or `==` as the first argument, not a matrix"
                        .to_string()
                }
                _ => "`nsolve(...)` expects an equation with `=` or `==` as the first argument".to_string(),
            };
            return Err(Diagnostic {
                span: equation.span(),
                message,
                hint: Some("write `nsolve(cos(x) = x, x=0.7)`".to_string()),
            });
        }

        let usage = "nsolve(equation, x=guess)";
        match self.peek_kind() {
            Some(TokenKind::Comma) => {
                self.advance();
            }
            Some(TokenKind::RParen) => {
                let span = self.peek().expect("peeked token").span;
                return Err(Diagnostic {
                    span,
                    message:
                        "`nsolve(...)` requires a starting guess, e.g. `nsolve(cos(x) = x, x=0.7)`"
                            .to_string(),
                    hint: Some("add `, x=guess`, e.g. `x=0.7`".to_string()),
                });
            }
            Some(TokenKind::Equals) => {
                let span = self.peek().expect("peeked token").span;
                return Err(Diagnostic {
                    span,
                    message: "unexpected `=` in `nsolve(...)`: expected `,` or `)`".to_string(),
                    hint: Some(format!("write `{usage}`")),
                });
            }
            Some(TokenKind::DotDot) => {
                let span = self.peek().expect("peeked token").span;
                return Err(Diagnostic {
                    span,
                    message: "unexpected `..` in `nsolve(...)`: expected `,` or `)`".to_string(),
                    hint: Some(format!("write `{usage}`")),
                });
            }
            Some(_) => {
                let token = self.peek().expect("peeked token").clone();
                return Err(Diagnostic {
                    span: token.span,
                    message: format!(
                        "expected `,` or `)` in call to `nsolve`, found `{}`",
                        token.lexeme
                    ),
                    hint: Some(format!("write `{usage}`")),
                });
            }
            None => return Err(self.unclosed_paren(open.span)),
        }

        let var = self.expect_numeric_binding_ident(
            "nsolve",
            "nsolve variable",
            "an nsolve variable",
            "write `x=guess` with the variable and a starting guess such as `x=0.7`",
        )?;
        match self.peek_kind() {
            Some(TokenKind::Equals) => {
                self.advance();
            }
            Some(TokenKind::DotDot) => {
                let span = self.peek().expect("peeked token").span;
                return Err(Diagnostic {
                    span,
                    message: format!(
                        "expected `=` after nsolve variable `{var}`, found `..`"
                    ),
                    hint: Some(format!(
                        "write `{var}=guess` with `=`; nsolve uses a starting guess, not a `..` range"
                    )),
                });
            }
            Some(_) => {
                let token = self.peek().expect("peeked token").clone();
                return Err(Diagnostic {
                    span: token.span,
                    message: format!(
                        "expected `=` after nsolve variable `{var}`, found `{}`",
                        token.lexeme
                    ),
                    hint: Some(format!(
                        "write `{var}=guess` with a starting guess such as `{var}=0.7`"
                    )),
                });
            }
            None => {
                return Err(Diagnostic {
                    span: self.eof_span(),
                    message: format!(
                        "expected `=` after nsolve variable `{var}`, found end of input"
                    ),
                    hint: Some(format!(
                        "write `{var}=guess` with a starting guess such as `{var}=0.7`"
                    )),
                });
            }
        }

        let guess = self.parse_nsolve_guess(&var)?;
        match self.peek_kind() {
            Some(TokenKind::RParen) => {
                let close = self.advance().expect("peeked closing paren for nsolve");
                Ok(Expr::NSolve {
                    equation: Box::new(equation),
                    var,
                    guess: Box::new(guess),
                    span: Span::new(start, close.span.end),
                })
            }
            Some(TokenKind::Comma) => {
                let span = self.peek().expect("peeked token").span;
                Err(Diagnostic {
                    span,
                    message: format!("too many arguments to `nsolve(...)`; expected `{usage}`"),
                    hint: Some("remove the extra argument".to_string()),
                })
            }
            Some(TokenKind::DotDot) => {
                let span = self.peek().expect("peeked token").span;
                Err(Diagnostic {
                    span,
                    message: "`nsolve(...)` expects a starting guess after `=`, not a range with `..`"
                        .to_string(),
                    hint: Some(
                        "use `x=0.7` for a starting guess; use find_root(equation, x=a..b) for a bracketed root"
                            .to_string(),
                    ),
                })
            }
            Some(TokenKind::Equals) => {
                let span = self.peek().expect("peeked token").span;
                Err(Diagnostic {
                    span,
                    message: "unexpected `=` in `nsolve(...)`: expected `,` or `)`".to_string(),
                    hint: Some(format!("write `{usage}`")),
                })
            }
            Some(_) => {
                let token = self.peek().expect("peeked token").clone();
                Err(Diagnostic {
                    span: token.span,
                    message: format!(
                        "expected `,` or `)` in call to `nsolve`, found `{}`",
                        token.lexeme
                    ),
                    hint: Some(format!("write `{usage}`")),
                })
            }
            None => Err(self.unclosed_paren(open.span)),
        }
    }

    pub(super) fn parse_nsolve_guess(&mut self, var: &str) -> ParseResult<Expr> {
        let hint = format!("write `{var}=guess` with a starting guess such as `{var}=0.7`");
        match self.peek_kind() {
            Some(TokenKind::DotDot) => {
                let span = self.peek().expect("peeked token").span;
                return Err(Diagnostic {
                    span,
                    message: "`nsolve(...)` expects a starting guess after `=`, not a range with `..`"
                        .to_string(),
                    hint: Some(
                        "use `x=0.7` for a starting guess; use find_root(equation, x=a..b) for a bracketed root"
                            .to_string(),
                    ),
                });
            }
            Some(TokenKind::Comma | TokenKind::RParen | TokenKind::Equals) => {
                let token = self.peek().expect("peeked token").clone();
                return Err(Diagnostic {
                    span: token.span,
                    message: format!(
                        "expected guess expression after `=` in `nsolve(...)`, found `{}`",
                        token.lexeme
                    ),
                    hint: Some(hint),
                });
            }
            None => {
                return Err(Diagnostic {
                    span: self.eof_span(),
                    message:
                        "expected guess expression after `=` in `nsolve(...)`, found end of input"
                            .to_string(),
                    hint: Some(hint),
                });
            }
            Some(_) => {}
        }
        let guess = self.parse_expr()?;
        if let Some(kind) = non_scalar_argument_kind(&guess) {
            return Err(Diagnostic {
                span: guess.span(),
                message: format!("`nsolve(...)` expects a scalar starting guess, not {kind}"),
                hint: Some("write `nsolve(cos(x) = x, x=0.7)`".to_string()),
            });
        }
        Ok(guess)
    }
}
