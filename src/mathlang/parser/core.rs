use super::helpers::*;
use super::ParseResult;
use super::Parser;
use crate::mathlang::ast::*;
use crate::mathlang::diagnostics::{Diagnostic, Span};
use crate::mathlang::lexer::{Token, TokenKind};
use crate::mathlang::names::*;

impl Parser {
    pub(super) fn parse_expr(&mut self) -> ParseResult<Expr> {
        self.parse_add_sub()
    }

    pub(super) fn parse_add_sub(&mut self) -> ParseResult<Expr> {
        let mut lhs = self.parse_mul()?;

        loop {
            let op = match self.peek_kind() {
                Some(TokenKind::Plus) => BinaryOp::Add,
                Some(TokenKind::Minus) => BinaryOp::Sub,
                _ => break,
            };
            let op_span = self.peek().expect("peeked operator").span;
            self.advance();
            let rhs = self.parse_mul()?;
            let lhs_is_vector = is_vector_valued(&lhs);
            let rhs_is_vector = is_vector_valued(&rhs);
            let matrix_involved = is_matrix_shaped(&lhs) || is_matrix_shaped(&rhs);
            // An opaque left operand (identifier or expression built from one)
            // may be an assigned matrix/vector, so defer vector-on-right
            // mixing to the worker instead of claiming it is a scalar.
            let defer_to_worker = rhs_is_vector && !lhs_is_vector && is_opaque_operand(&lhs);
            if lhs_is_vector != rhs_is_vector && !matrix_involved && !defer_to_worker {
                return Err(vector_scalar_arithmetic(op, op_span, lhs_is_vector));
            }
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

    pub(super) fn parse_mul(&mut self) -> ParseResult<Expr> {
        let mut lhs = self.parse_unary()?;

        loop {
            if self.stop_at_differential && self.peek().is_some_and(is_differential) {
                break;
            }
            if self.stop_adjacent_numbers && matches!(self.peek_kind(), Some(TokenKind::Number(_)))
            {
                break;
            }
            if matches!(self.peek_kind(), Some(TokenKind::Ident(name)) if name == "to")
                && self.to_stops_implicit_mul(&lhs)
            {
                break;
            }

            if let Some(cross_token) = self.cross_candidate() {
                let next_is_lbracket = matches!(self.peek_kind_at(1), Some(TokenKind::LBracket));
                let lhs_is_vector = is_vector_valued(&lhs);
                match cross_token.kind {
                    TokenKind::Cross => {
                        if !(lhs_is_vector && next_is_lbracket) {
                            return Err(cross_misuse(&cross_token));
                        }
                    }
                    TokenKind::Ident(_) => {
                        if next_is_lbracket {
                            if !lhs_is_vector {
                                return Err(cross_misuse(&cross_token));
                            }
                        } else if lhs_is_vector && self.cross_followed_by_numeric_literal() {
                            return Err(cross_misuse(&cross_token));
                        }
                    }
                    _ => unreachable!("cross_candidate only returns `x` or `×` tokens"),
                }
                if lhs_is_vector && next_is_lbracket {
                    self.advance();
                    let rhs = self.parse_unary()?;
                    let span = Span::new(lhs.span().start, rhs.span().end);
                    lhs = Expr::Binary {
                        op: BinaryOp::Cross,
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                        span,
                    };
                    continue;
                }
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
                | Some(TokenKind::LParen)
                | Some(TokenKind::Hash) => BinaryOp::ImplicitMul,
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

    pub(super) fn cross_candidate(&self) -> Option<Token> {
        let token = self.peek()?;
        match &token.kind {
            TokenKind::Cross => Some(token.clone()),
            TokenKind::Ident(name) if name == "x" => Some(token.clone()),
            _ => None,
        }
    }

    pub(super) fn cross_followed_by_numeric_literal(&self) -> bool {
        match self.peek_kind_at(1) {
            Some(TokenKind::Number(_)) => true,
            Some(TokenKind::Plus | TokenKind::Minus) => {
                matches!(self.peek_kind_at(2), Some(TokenKind::Number(_)))
            }
            _ => false,
        }
    }

    pub(super) fn parse_unary(&mut self) -> ParseResult<Expr> {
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

    pub(super) fn parse_power(&mut self) -> ParseResult<Expr> {
        let base = self.parse_primary()?;
        let base = self.parse_postfix_factorial(base)?;

        if matches!(self.peek_kind(), Some(TokenKind::Caret)) {
            let caret_span = self.peek().expect("peeked caret").span;
            if is_vector_valued(&base) {
                return Err(Diagnostic {
                    span: caret_span,
                    message: "vector powers are not supported".to_string(),
                    hint: Some(
                        "use norm(u), dot(u, u), or extract components; `*` between vectors is the dot product"
                            .to_string(),
                    ),
                });
            }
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

    pub(super) fn parse_postfix_factorial(&mut self, operand: Expr) -> ParseResult<Expr> {
        if !matches!(self.peek_kind(), Some(TokenKind::Bang)) {
            return Ok(operand);
        }
        let bang = self.advance().expect("peeked `!`");
        if matches!(self.peek_kind(), Some(TokenKind::Bang)) {
            let second = self.advance().expect("peeked second `!`");
            return Err(Diagnostic {
                span: Span::new(operand.span().start, second.span.end),
                message: "double factorial `!!` is not supported".to_string(),
                hint: Some(
                    "use `(n!)!` for repeated factorial or `factorial(n)*factorial(n-1)` for a double-factorial product"
                        .to_string(),
                ),
            });
        }
        let span = Span::new(operand.span().start, bang.span.end);
        if let Some(diagnostic) = factorial_operand_diagnostic(&operand, span) {
            return Err(diagnostic);
        }
        Ok(Expr::Factorial {
            expr: Box::new(operand),
            span,
        })
    }

    pub(super) fn parse_primary(&mut self) -> ParseResult<Expr> {
        let Some(token) = self.advance() else {
            return Err(Diagnostic {
                span: self.eof_span(),
                message: "expected expression, found end of input".to_string(),
                hint: None,
            });
        };

        match token.kind {
            TokenKind::Number(value) => {
                let number = Expr::Number {
                    value,
                    span: token.span,
                };
                if let Some((unit, unit_span)) = self.parse_quantity_unit_suffix()? {
                    Ok(Expr::Quantity {
                        value: Box::new(number),
                        unit,
                        span: Span::new(token.span.start, unit_span.end),
                    })
                } else {
                    Ok(number)
                }
            }
            TokenKind::Ident(name) => {
                if matches!(self.peek_kind(), Some(TokenKind::Prime)) {
                    return self.parse_prime_suffix(name, token.span);
                }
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
                } else if name == "plot" {
                    if matches!(self.peek_kind(), Some(TokenKind::LParen)) {
                        self.parse_plot(token.span.start)
                    } else {
                        Err(Diagnostic {
                            span: token.span,
                            message: "parenthesis-free `plot <expr> <lower> <upper>` shorthand is only available as a whole top-level input".to_string(),
                            hint: Some("use the call form `plot(expr, x=lower..upper)` inside expressions and assignments, e.g. `a = plot(sin(x))`".to_string()),
                        })
                    }
                } else if name == "taylor" && matches!(self.peek_kind(), Some(TokenKind::LParen)) {
                    self.parse_taylor(token.span.start)
                } else if name == "nint" {
                    if matches!(self.peek_kind(), Some(TokenKind::LParen))
                        && !self.looks_like_parenthesized_nint_prefix()
                    {
                        self.parse_nint(token.span.start)
                    } else {
                        self.parse_nint_prefix(token.span.start)
                    }
                } else if name == "find_root" && matches!(self.peek_kind(), Some(TokenKind::LParen))
                {
                    self.parse_find_root(token.span.start)
                } else if name == "nsolve" && matches!(self.peek_kind(), Some(TokenKind::LParen)) {
                    self.parse_nsolve(token.span.start)
                } else if name == "ode" && matches!(self.peek_kind(), Some(TokenKind::LParen)) {
                    self.parse_ode(token.span.start)
                } else if name == "unit" && matches!(self.peek_kind(), Some(TokenKind::LParen)) {
                    self.parse_unit_call(token.span.start)
                } else if name == "steps" {
                    if matches!(self.peek_kind(), Some(TokenKind::LParen)) {
                        self.parse_call(name, token.span.start)
                    } else {
                        Err(Diagnostic {
                            span: token.span,
                            message: "`steps(...)` requires parentheses around an integral argument, e.g. `steps(int x^2 dx)`".to_string(),
                            hint: Some("write `steps(int x^2 dx)`".to_string()),
                        })
                    }
                } else if matches!(self.peek_kind(), Some(TokenKind::LParen))
                    && TransformKind::from_command_name(&name).is_some()
                {
                    let kind = TransformKind::from_command_name(&name)
                        .expect("checked transform command name");
                    self.parse_transform(&name, kind, token.span.start)
                } else if matches!(self.peek_kind(), Some(TokenKind::LParen))
                    && !is_imaginary_unit_name(&name)
                {
                    self.parse_call(name, token.span.start)
                } else {
                    Ok(Expr::Ident {
                        name,
                        span: token.span,
                    })
                }
            }
            TokenKind::Prime => Err(malformed_prime_diagnostic(token.span)),
            TokenKind::Equals => Err(Diagnostic {
                span: token.span,
                message: "expected expression before `=`".to_string(),
                hint: Some(
                    "write both sides of an equation such as `x^2 = 4`, or use solve(equation, variable)"
                        .to_string(),
                ),
            }),
            TokenKind::DoubleEquals => Err(Diagnostic {
                span: token.span,
                message: "expected expression before `==`".to_string(),
                hint: Some(
                    "write both sides of an equation such as `x^2 == 4`, or use solve(equation, variable)"
                        .to_string(),
                ),
            }),
            TokenKind::Hash => self.parse_physical_constant(token.span.start),
            TokenKind::Bang => Err(Diagnostic {
                span: token.span,
                message: "`!` is a postfix factorial operator and cannot be used as a prefix"
                    .to_string(),
                hint: Some("write factorial after an expression, e.g. `5!` or `n!`".to_string()),
            }),
            TokenKind::Semicolon => Err(unexpected_semicolon_diagnostic(token.span)),
            TokenKind::LParen => self.parse_group(token.span),
            TokenKind::LBracket => self.parse_bracket_literal(token),
            _ => Err(Diagnostic {
                span: token.span,
                message: format!("expected expression, found `{}`", token.lexeme),
                hint: None,
            }),
        }
    }

    pub(super) fn parse_prime_suffix(
        &mut self,
        name: String,
        name_span: Span,
    ) -> ParseResult<Expr> {
        let mut order = 0u32;
        let mut last_prime_end = name_span.end;
        while matches!(self.peek_kind(), Some(TokenKind::Prime)) {
            let token = self.advance().expect("peeked prime");
            order += 1;
            last_prime_end = token.span.end;
        }
        let prime_span = Span::new(name_span.start, last_prime_end);
        if order > 2 {
            return Err(Diagnostic {
                span: prime_span,
                message: format!(
                    "ODE order {order} is not supported; only first- and second-order ODEs are supported"
                ),
                hint: Some(
                    "write a first-order equation such as `y' == k*y` or a second-order equation such as `y'' + omega^2 y == 0`"
                        .to_string(),
                ),
            });
        }
        if !self.allow_prime {
            return Err(Diagnostic {
                span: prime_span,
                message: "prime notation is only valid in an ODE equation, e.g. `y' == k*y`"
                    .to_string(),
                hint: Some(
                    "write a full ODE equation such as `y' == k*y`, or use d/dx for an ordinary derivative"
                        .to_string(),
                ),
            });
        }
        if matches!(self.peek_kind(), Some(TokenKind::LParen)) {
            let open = self.advance().expect("peeked `(`");
            if matches!(self.peek_kind(), Some(TokenKind::RParen)) {
                let token = self.peek().expect("peeked `)`");
                return Err(Diagnostic {
                    span: token.span,
                    message: "expected expression, found `)`".to_string(),
                    hint: Some(
                        "write a variable or point inside the parentheses, e.g. `y'(t)` or `y'(0)`"
                            .to_string(),
                    ),
                });
            }
            if self.peek().is_none() {
                return Err(self.unclosed_paren(open.span));
            }
            let arg = self.parse_expr()?;
            match self.peek().cloned() {
                Some(token) if matches!(token.kind, TokenKind::RParen) => {
                    self.advance();
                    Ok(Expr::Prime {
                        name,
                        order,
                        arg: Some(Box::new(arg)),
                        span: Span::new(name_span.start, token.span.end),
                    })
                }
                Some(token) => Err(Diagnostic {
                    span: token.span,
                    message: format!("expected `)`, found `{}`", token.lexeme),
                    hint: Some(
                        "write a single variable or point, e.g. `y'(t)` or `y'(0)`".to_string(),
                    ),
                }),
                None => Err(self.unclosed_paren(open.span)),
            }
        } else {
            Ok(Expr::Prime {
                name,
                order,
                arg: None,
                span: prime_span,
            })
        }
    }

    pub(super) fn parse_physical_constant(&mut self, start: usize) -> ParseResult<Expr> {
        let hash_end = start + 1;
        let Some(next) = self.peek().cloned() else {
            return Err(Diagnostic {
                span: Span::new(start, hash_end),
                message: "`#` must be immediately followed by a physical constant name, e.g. `#c`"
                    .to_string(),
                hint: Some(
                    "write a SciPy physical constant such as `#c`, `#hbar`, or `#m_e`".to_string(),
                ),
            });
        };

        if matches!(next.kind, TokenKind::Hash) {
            self.advance();
            return Err(Diagnostic {
                span: Span::new(start, next.span.end),
                message:
                    "malformed physical constant: `#` must be followed by a name, not another `#`"
                        .to_string(),
                hint: Some("write a single `#` before the constant name, e.g. `#c`".to_string()),
            });
        }

        if next.span.start != hash_end {
            self.advance();
            let message = if matches!(next.kind, TokenKind::Ident(_)) {
                "`#` must be immediately followed by a physical constant name with no whitespace"
                    .to_string()
            } else {
                format!(
                    "malformed physical constant: expected an ASCII name immediately after `#`, found `{}`",
                    next.lexeme
                )
            };
            let hint = if matches!(next.kind, TokenKind::Ident(_)) {
                format!("remove the space and write `#{}`, e.g. `#c`", next.lexeme)
            } else {
                "write a physical constant name such as `#c`, `#hbar`, or `#m_e`".to_string()
            };
            return Err(Diagnostic {
                span: Span::new(start, next.span.end),
                message,
                hint: Some(hint),
            });
        }

        let (name, end) = match &next.kind {
            TokenKind::Ident(name) => {
                self.advance();
                if !next.lexeme.is_ascii() {
                    return Err(Diagnostic {
                        span: Span::new(start, next.span.end),
                        message: format!(
                            "physical constant names must be ASCII; found `{}`",
                            next.lexeme
                        ),
                        hint: Some("use ASCII SciPy names such as `#c` or `#m_e`".to_string()),
                    });
                }
                (name.clone(), next.span.end)
            }
            TokenKind::Number(digits) if digits.chars().all(|ch| ch.is_ascii_digit()) => {
                let suffix = self.peek_at(1).cloned();
                let Some(suffix) = suffix else {
                    self.advance();
                    return Err(Diagnostic {
                        span: Span::new(start, next.span.end),
                        message: format!(
                            "malformed physical constant: expected an ASCII name immediately after `#`, found `{}`",
                            next.lexeme
                        ),
                        hint: Some(
                            "write a physical constant name such as `#c`, `#hbar`, or `#m_e`"
                                .to_string(),
                        ),
                    });
                };
                let TokenKind::Ident(suffix_name) = &suffix.kind else {
                    self.advance();
                    return Err(Diagnostic {
                        span: Span::new(start, next.span.end),
                        message: format!(
                            "malformed physical constant: expected an ASCII name immediately after `#`, found `{}`",
                            next.lexeme
                        ),
                        hint: Some(
                            "write a physical constant name such as `#c`, `#hbar`, or `#m_e`"
                                .to_string(),
                        ),
                    });
                };
                if suffix.span.start != next.span.end || !suffix.lexeme.starts_with('_') {
                    self.advance();
                    return Err(Diagnostic {
                        span: Span::new(start, next.span.end),
                        message: format!(
                            "malformed physical constant: expected an ASCII name immediately after `#`, found `{}`",
                            next.lexeme
                        ),
                        hint: Some(
                            "write a physical constant name such as `#c`, `#hbar`, or `#m_e`"
                                .to_string(),
                        ),
                    });
                }
                let combined_lexeme = format!("{}{}", next.lexeme, suffix.lexeme);
                self.advance();
                self.advance();
                if !combined_lexeme.is_ascii() {
                    return Err(Diagnostic {
                        span: Span::new(start, suffix.span.end),
                        message: format!(
                            "physical constant names must be ASCII; found `{}`",
                            combined_lexeme
                        ),
                        hint: Some("use ASCII SciPy names such as `#c` or `#m_e`".to_string()),
                    });
                }
                (format!("{digits}{suffix_name}"), suffix.span.end)
            }
            _ => {
                self.advance();
                return Err(Diagnostic {
                    span: Span::new(start, next.span.end),
                    message: format!(
                        "malformed physical constant: expected an ASCII name immediately after `#`, found `{}`",
                        next.lexeme
                    ),
                    hint: Some(
                        "write a physical constant name such as `#c`, `#hbar`, or `#m_e`"
                            .to_string(),
                    ),
                });
            }
        };

        let span = Span::new(start, end);
        if name == "i" || name == "I" {
            return Err(Diagnostic {
                span,
                message: format!(
                    "`#{name}` is not a physical constant; use bare `{name}` for the imaginary unit"
                ),
                hint: Some(format!("write `{name}` without `#` for the imaginary unit")),
            });
        }
        if is_physical_constant_alias(&name) || is_physical_constant_slug(&name) {
            return Ok(Expr::PhysicalConstant { name, span });
        }
        if name.contains('_') {
            return Err(Diagnostic {
                span,
                message: format!(
                    "malformed physical constant name `#{name}`; slugs use lowercase ASCII letters, digits, and single underscores"
                ),
                hint: Some(
                    "write a lowercase normalized SciPy key such as `#electron_mass`".to_string(),
                ),
            });
        }
        Err(Diagnostic {
            span,
            message: format!("unknown physical constant name `#{name}`"),
            hint: Some(
                "use a supported alias such as `#c`, `#hbar`, or `#m_e`; names are case-sensitive"
                    .to_string(),
            ),
        })
    }

    pub(super) fn parse_call(&mut self, name: String, start: usize) -> ParseResult<Expr> {
        let open = self
            .advance()
            .expect("call parser entered only when `(` is next");
        let arity = command_arity(&name);
        if let Some(arity) = arity {
            if matches!(self.peek_kind(), Some(TokenKind::RParen)) {
                let close = self.peek().expect("peeked token");
                return Err(arity_diagnostic(&name, arity, 0, close.span));
            }
        }
        self.expect_after_open(&open)?;

        let mut args = Vec::new();
        loop {
            let arg = if name == "solve" && args.is_empty() {
                if matches!(self.peek_kind(), Some(TokenKind::LBracket)) {
                    self.parse_solve_equation_list()?
                } else {
                    self.parse_maybe_equation()?
                }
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
                    if matches!(token.kind, TokenKind::Semicolon) {
                        return Err(unexpected_semicolon_diagnostic(span));
                    }
                    if is_equation_operator(&token.kind) {
                        return Err(extra_equation_operator_diagnostic(token));
                    }
                    return Err(Diagnostic {
                        span,
                        message: format!(
                            "expected `,` or `)` in call to `{name}`, found `{lexeme}`"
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
        if let Some(arity) = arity {
            let count = args.len();
            if count < arity.min {
                return Err(arity_diagnostic(&name, arity, count, close.span));
            }
            if count > arity.max {
                return Err(Diagnostic {
                    span: args[arity.max].span(),
                    message: format!(
                        "too many arguments to `{name}`: expects {}, found {count}",
                        arity.expected
                    ),
                    hint: Some(arity_hint(&name, arity.signature)),
                });
            }
        }
        if let Some(arity) = arity {
            if name == "steps" {
                validate_steps_argument(&args)?;
            }
            if is_scalar_argument_call(&name) {
                validate_scalar_arguments(&name, &args, arity.signature)?;
            }
            if name == "partition" {
                validate_partition_arguments(&args, arity.signature)?;
            }
        }
        if name == "solve" {
            if let Some(arg) = args.get(1) {
                validate_solve_variable(arg)?;
            }
        }
        if name == "solve"
            && args.len() == 2
            && !matches!(args[0], Expr::EquationList { .. })
            && matches!(args[1], Expr::Vector { .. } | Expr::Matrix { .. })
        {
            let span = args[1].span();
            let hint = "write solve(x + y = 3, x) or solve([x + y = 3], [x, y])";
            let message = if matches!(args[1], Expr::Vector { .. }) {
                "solve(equation, variable) expects a single variable for one equation; use solve([equations], [variables]) for a system"
            } else {
                "solve(equation, variable) expects a single variable, not a matrix"
            };
            return Err(Diagnostic {
                span,
                message: message.to_string(),
                hint: Some(hint.to_string()),
            });
        }
        Ok(Expr::Call {
            name,
            args,
            span: Span::new(start, close.span.end),
        })
    }

    pub(super) fn parse_maybe_equation(&mut self) -> ParseResult<Expr> {
        let lhs = self.parse_expr()?;
        let operator = match self.peek() {
            Some(token) if is_equation_operator(&token.kind) => {
                self.advance().expect("peeked equation operator")
            }
            _ => return Ok(lhs),
        };
        let missing_rhs = match self.peek() {
            None => true,
            Some(token) => matches!(
                token.kind,
                TokenKind::Comma
                    | TokenKind::Semicolon
                    | TokenKind::RParen
                    | TokenKind::RBracket
                    | TokenKind::Equals
                    | TokenKind::DoubleEquals
            ),
        };
        if missing_rhs {
            return Err(missing_equation_rhs_diagnostic(
                &operator,
                self.peek(),
                self.eof_span(),
            ));
        }
        let rhs = self.parse_expr()?;
        if let Some(token) = self.peek() {
            if matches!(token.kind, TokenKind::DoubleEquals)
                || (matches!(operator.kind, TokenKind::DoubleEquals)
                    && matches!(token.kind, TokenKind::Equals))
            {
                return Err(extra_equation_operator_diagnostic(token));
            }
        }
        let span = Span::new(lhs.span().start, rhs.span().end);
        Ok(Expr::Equation {
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
            span,
        })
    }

    pub(super) fn parse_equation_auto_solve(&mut self) -> ParseResult<Expr> {
        let equation = self.parse_maybe_equation()?;
        if !matches!(equation, Expr::Equation { .. }) {
            if let Some(token) = self.peek() {
                return Err(top_level_equation_leftover_diagnostic(token));
            }
            return Err(Diagnostic {
                span: self.eof_span(),
                message: "expected a top-level equation such as `x^2 == 4`".to_string(),
                hint: Some("write `lhs == rhs`, e.g. `x^2 == 4`".to_string()),
            });
        }
        if let Some(token) = self.peek() {
            return Err(top_level_equation_leftover_diagnostic(token));
        }
        let span = equation.span();
        Ok(Expr::Call {
            name: "solve".to_string(),
            args: vec![equation],
            span,
        })
    }

    pub(super) fn parse_solve_equation_list(&mut self) -> ParseResult<Expr> {
        let open = self
            .advance()
            .expect("solve equation list parser entered only when `[` is next");
        let hint =
            "write each system equation with `=` or `==`, e.g. solve([x + y = 3, x - y = 1], [x, y])";
        let previous_guard = self.stop_adjacent_numbers;
        self.stop_adjacent_numbers = true;
        let result = (|| {
            match self.peek() {
                None => return Err(self.unclosed_bracket(open.span)),
                Some(token) if matches!(token.kind, TokenKind::RBracket) => {
                    return Err(Diagnostic {
                        span: token.span,
                        message: "solve(...) equation list cannot be empty".to_string(),
                        hint: Some(
                            "list at least one equation, e.g. solve([x + y = 3, x - y = 1], [x, y])"
                                .to_string(),
                        ),
                    });
                }
                Some(token) if matches!(token.kind, TokenKind::Comma) => {
                    return Err(Diagnostic {
                        span: token.span,
                        message: "expected equation, found `,`".to_string(),
                        hint: Some(hint.to_string()),
                    });
                }
                Some(_) => {}
            }

            let mut equations = Vec::new();
            loop {
                match self.peek() {
                    None => return Err(self.unclosed_bracket(open.span)),
                    Some(token) if matches!(token.kind, TokenKind::RBracket) => {
                        return Err(Diagnostic {
                            span: token.span,
                            message: "expected equation after `,`, found `]`".to_string(),
                            hint: Some(
                                "remove the trailing comma or add another equation".to_string(),
                            ),
                        });
                    }
                    Some(token) if matches!(token.kind, TokenKind::Comma) => {
                        return Err(Diagnostic {
                            span: token.span,
                            message: "expected equation, found `,`".to_string(),
                            hint: Some(hint.to_string()),
                        });
                    }
                    Some(_) => {}
                }

                let item = self.parse_maybe_equation()?;
                match &item {
                    Expr::Equation { .. } => equations.push(item),
                    Expr::Vector { .. } | Expr::Matrix { .. } => {
                        return Err(Diagnostic {
                            span: item.span(),
                            message: "solve(...) equation list entries must be equations, not vectors or matrices"
                                .to_string(),
                            hint: Some(hint.to_string()),
                        });
                    }
                    _ => {
                        return Err(Diagnostic {
                            span: item.span(),
                            message: "solve(...) equation list entries must be equations with `=` or `==`"
                                .to_string(),
                            hint: Some(hint.to_string()),
                        });
                    }
                }

                match self.peek() {
                    Some(token) if matches!(token.kind, TokenKind::Comma) => {
                        self.advance();
                    }
                    Some(token) if matches!(token.kind, TokenKind::RBracket) => {
                        let end = token.span.end;
                        self.advance();
                        return Ok(Expr::EquationList {
                            equations,
                            span: Span::new(open.span.start, end),
                        });
                    }
                    Some(token) if is_equation_operator(&token.kind) => {
                        return Err(extra_equation_operator_diagnostic(token));
                    }
                    Some(token) => {
                        return Err(Diagnostic {
                            span: token.span,
                            message: format!(
                                "expected `,` or `]` in solve(...) equation list, found `{}`",
                                token.lexeme
                            ),
                            hint: Some(hint.to_string()),
                        });
                    }
                    None => return Err(self.unclosed_bracket(open.span)),
                }
            }
        })();
        self.stop_adjacent_numbers = previous_guard;
        result
    }

    pub(super) fn parse_group(&mut self, open_span: Span) -> ParseResult<Expr> {
        if let Some(token) = self.peek() {
            if matches!(token.kind, TokenKind::RParen) {
                return Err(Diagnostic {
                    span: token.span,
                    message: "expected expression, found `)`".to_string(),
                    hint: None,
                });
            }
            if matches!(token.kind, TokenKind::Semicolon) {
                return Err(Diagnostic {
                    span: token.span,
                    message: "binomial shortcut `(n; k)` requires an expression before `;`"
                        .to_string(),
                    hint: Some("write e.g. `(5; 2)` or use `binom(n, k)`".to_string()),
                });
            }
        }

        let previous_guard = self.stop_adjacent_numbers;
        self.stop_adjacent_numbers = false;
        let inner_result = self.parse_expr_with_conversion();
        self.stop_adjacent_numbers = previous_guard;
        let mut inner = inner_result?;

        match self.peek() {
            Some(token) if matches!(token.kind, TokenKind::Semicolon) => {
                let semicolon = self.advance().expect("peeked `;`");
                match self.peek() {
                    None => return Err(self.unclosed_paren(open_span)),
                    Some(token)
                        if matches!(token.kind, TokenKind::RParen | TokenKind::Semicolon) =>
                    {
                        return Err(binomial_missing_after_diagnostic(semicolon.span));
                    }
                    Some(_) => {}
                }

                self.stop_adjacent_numbers = false;
                let rhs_result = self.parse_expr_with_conversion();
                self.stop_adjacent_numbers = previous_guard;
                let rhs = rhs_result?;

                match self.peek() {
                    Some(token) if matches!(token.kind, TokenKind::RParen) => {
                        let close_span = token.span;
                        self.advance();
                        let args = vec![inner, rhs];
                        validate_scalar_arguments("binom", &args, "binom(n, k)")?;
                        Ok(Expr::Call {
                            name: "binom".to_string(),
                            args,
                            span: Span::new(open_span.start, close_span.end),
                        })
                    }
                    Some(token) if matches!(token.kind, TokenKind::Semicolon) => Err(Diagnostic {
                        span: token.span,
                        message:
                            "binomial shortcut `(n; k)` accepts exactly two parts separated by `;`"
                                .to_string(),
                        hint: Some(
                            "remove the extra `;` and use one semicolon, e.g. `(n; k)`".to_string(),
                        ),
                    }),
                    Some(token) if matches!(token.kind, TokenKind::Comma) => {
                        Err(binomial_comma_free_diagnostic(token.span))
                    }
                    Some(token) => Err(Diagnostic {
                        span: token.span,
                        message: format!(
                            "expected `)`, found `{}` in binomial shortcut `(n; k)`",
                            token.lexeme
                        ),
                        hint: Some(
                            "write exactly two expressions separated by `;`, e.g. `(n; k)`"
                                .to_string(),
                        ),
                    }),
                    None => Err(self.unclosed_paren(open_span)),
                }
            }
            Some(token) if matches!(token.kind, TokenKind::RParen) => {
                let close_span = token.span;
                self.advance();
                set_span(&mut inner, Span::new(open_span.start, close_span.end));
                Ok(inner)
            }
            Some(token) if matches!(token.kind, TokenKind::Comma) => {
                if self.group_has_top_level_semicolon() {
                    Err(binomial_comma_free_diagnostic(token.span))
                } else {
                    Err(Diagnostic {
                        span: token.span,
                        message: format!("expected `)`, found `{}`", token.lexeme),
                        hint: Some("add a matching `)`".to_string()),
                    })
                }
            }
            Some(token) => Err(Diagnostic {
                span: token.span,
                message: format!("expected `)`, found `{}`", token.lexeme),
                hint: Some("add a matching `)`".to_string()),
            }),
            None => Err(self.unclosed_paren(open_span)),
        }
    }

    pub(super) fn group_has_top_level_semicolon(&self) -> bool {
        let mut depth = 0usize;
        for token in &self.tokens[self.pos..] {
            match token.kind {
                TokenKind::LParen | TokenKind::LBracket => depth += 1,
                TokenKind::RParen | TokenKind::RBracket => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                }
                TokenKind::Semicolon if depth == 0 => return true,
                _ => {}
            }
        }
        false
    }
}
