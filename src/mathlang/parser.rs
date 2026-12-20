use crate::mathlang::ast::{
    BinaryOp, Calculation, Expr, OdeInitialCondition, SumKind, TransformKind, UnaryOp,
};
use crate::mathlang::diagnostics::{Diagnostic, Span};
use crate::mathlang::lexer::{lex, Token, TokenKind};
use crate::mathlang::names::{
    is_imaginary_unit_name, is_reserved_constant_name, split_pde_suffix_identifier, PDE_VARIABLES,
};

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
        if is_imaginary_unit_name(&name) {
            return Err(vec![imaginary_unit_constant_diagnostic(&name, span)]);
        }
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
        stop_adjacent_numbers: false,
        allow_prime: false,
    };

    if assignment {
        // existing assignment path (must stay before top-level ODE detection)
        let name_token = parser
            .advance()
            .expect("assignment check guarantees identifier token");
        let name = match name_token.kind {
            TokenKind::Ident(name) => name,
            _ => unreachable!("assignment check guarantees identifier token"),
        };
        if is_imaginary_unit_name(&name) {
            return Err(vec![imaginary_unit_assignment_diagnostic(
                &name,
                name_token.span,
            )]);
        }
        if is_reserved_constant_name(&name) {
            let hint = if name.starts_with("__") {
                "names starting with `__` are reserved for internal use; choose another name, e.g. `M = [[1, 2], [3, 4]]`"
            } else {
                "choose another name, e.g. `M = [[1, 2], [3, 4]]`"
            };
            return Err(vec![Diagnostic {
                span: name_token.span,
                message: format!(
                    "`{name}` is a built-in or reserved name and cannot be used as an assignment target"
                ),
                hint: Some(hint.to_string()),
            }]);
        }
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

    if !assignment && has_top_level_pde_equation(&parser.tokens) {
        let expr = parser
            .parse_pde_shorthand()
            .map_err(|diagnostic| vec![diagnostic])?;
        return Ok(Calculation::Expression(expr));
    }
    if !assignment {
        if let Some(diagnostic) = single_equals_pde_diagnostic(&parser.tokens) {
            return Err(vec![diagnostic]);
        }
    }

    if !assignment && has_top_level_ode_syntax(&parser.tokens) {
        let expr = parser
            .parse_ode_shorthand()
            .map_err(|diagnostic| vec![diagnostic])?;
        return Ok(Calculation::Expression(expr));
    }

    let expr = parser.parse_expr().map_err(|diagnostic| vec![diagnostic])?;

    if let Some(token) = parser.peek() {
        return Err(vec![leftover_diagnostic(token)]);
    }

    Ok(Calculation::Expression(expr))
}

fn has_top_level_ode_syntax(tokens: &[Token]) -> bool {
    let mut depth = 0usize;
    for token in tokens {
        match token.kind {
            TokenKind::LParen | TokenKind::LBracket => depth += 1,
            TokenKind::RParen | TokenKind::RBracket => depth = depth.saturating_sub(1),
            TokenKind::Prime | TokenKind::DoubleEquals if depth == 0 => return true,
            _ => {}
        }
    }
    false
}

/// Contextual PDE trigger: a top-level `==` equation with no top-level prime
/// containing at least one `base_<suffix>` identifier whose suffix uses only
/// `x`, `y`, `z`, `t`.
fn has_top_level_pde_equation(tokens: &[Token]) -> bool {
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

fn single_equals_pde_diagnostic(tokens: &[Token]) -> Option<Diagnostic> {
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

fn leftover_diagnostic(token: &Token) -> Diagnostic {
    if matches!(token.kind, TokenKind::Equals) {
        Diagnostic {
            span: token.span,
            message: "unexpected `=`: equations are only allowed inside solve(...), nsolve(...), find_root(...), and ode(...)".to_string(),
            hint: Some("use solve(equation, variable), nsolve(equation, x=guess), find_root(equation, x=a..b), or ode(equation, y, x) to work with an equation".to_string()),
        }
    } else if matches!(token.kind, TokenKind::Prime) {
        malformed_prime_diagnostic(token.span)
    } else if matches!(token.kind, TokenKind::DoubleEquals) {
        Diagnostic {
            span: token.span,
            message:
                "unexpected `==`; ODE shorthand must be a top-level equation such as `y' == k*y`"
                    .to_string(),
            hint: Some(
                "write the ODE equation at the top level, or use ode(equation, y, x)".to_string(),
            ),
        }
    } else if matches!(token.kind, TokenKind::Semicolon) {
        Diagnostic {
            span: token.span,
            message:
                "unexpected `;`: semicolons are only allowed inside a binomial coefficient `(n; k)`"
                    .to_string(),
            hint: Some(
                "write a binomial coefficient such as `(5; 2)` or use `binom(n, k)`".to_string(),
            ),
        }
    } else {
        Diagnostic {
            span: token.span,
            message: format!("unexpected token `{}`", token.lexeme),
            hint: None,
        }
    }
}

fn pde_leftover_diagnostic(token: &Token) -> Diagnostic {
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
    stop_adjacent_numbers: bool,
    allow_prime: bool,
}

type ParseResult<T> = Result<T, Diagnostic>;

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn peek_kind(&self) -> Option<&TokenKind> {
        self.peek().map(|token| &token.kind)
    }

    fn peek_at(&self, offset: usize) -> Option<&Token> {
        self.tokens.get(self.pos + offset)
    }

    fn peek_kind_at(&self, offset: usize) -> Option<&TokenKind> {
        self.peek_at(offset).map(|token| &token.kind)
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

    fn parse_mul(&mut self) -> ParseResult<Expr> {
        let mut lhs = self.parse_unary()?;

        loop {
            if self.stop_at_differential && self.peek().is_some_and(is_differential) {
                break;
            }
            if self.stop_adjacent_numbers && matches!(self.peek_kind(), Some(TokenKind::Number(_)))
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

    fn cross_candidate(&self) -> Option<Token> {
        let token = self.peek()?;
        match &token.kind {
            TokenKind::Cross => Some(token.clone()),
            TokenKind::Ident(name) if name == "x" => Some(token.clone()),
            _ => None,
        }
    }

    fn cross_followed_by_numeric_literal(&self) -> bool {
        match self.peek_kind_at(1) {
            Some(TokenKind::Number(_)) => true,
            Some(TokenKind::Plus | TokenKind::Minus) => {
                matches!(self.peek_kind_at(2), Some(TokenKind::Number(_)))
            }
            _ => false,
        }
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

    fn parse_postfix_factorial(&mut self, operand: Expr) -> ParseResult<Expr> {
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
                } else if name == "plot" && matches!(self.peek_kind(), Some(TokenKind::LParen)) {
                    self.parse_plot(token.span.start)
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
            TokenKind::Bang => Err(Diagnostic {
                span: token.span,
                message: "`!` is a postfix factorial operator and cannot be used as a prefix"
                    .to_string(),
                hint: Some("write factorial after an expression, e.g. `5!` or `n!`".to_string()),
            }),
            TokenKind::Semicolon => Err(Diagnostic {
                span: token.span,
                message:
                    "unexpected `;`: semicolons are only allowed inside a binomial coefficient `(n; k)`"
                        .to_string(),
                hint: Some(
                    "write a binomial coefficient such as `(5; 2)` or use `binom(n, k)`".to_string(),
                ),
            }),
            TokenKind::LParen => self.parse_group(token.span),
            TokenKind::LBracket => self.parse_bracket_literal(token),
            _ => Err(Diagnostic {
                span: token.span,
                message: format!("expected expression, found `{}`", token.lexeme),
                hint: None,
            }),
        }
    }

    fn parse_prime_suffix(&mut self, name: String, name_span: Span) -> ParseResult<Expr> {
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

    fn parse_ode_shorthand(&mut self) -> ParseResult<Expr> {
        let previous = self.allow_prime;
        self.allow_prime = true;
        let result = (|| {
            let lhs = self.parse_expr()?;
            if matches!(self.peek_kind(), Some(TokenKind::Prime)) {
                let token = self.peek().expect("peeked prime");
                return Err(malformed_prime_diagnostic(token.span));
            }
            match self.peek_kind() {
                Some(TokenKind::DoubleEquals) => {
                    self.advance();
                }
                Some(TokenKind::Equals) => {
                    let token = self.peek().expect("peeked `=`").clone();
                    return Err(Diagnostic {
                        span: token.span,
                        message: "ODE shorthand requires `==`, e.g. `y' == k*y`".to_string(),
                        hint: Some(
                            "write `==` for the ODE shorthand, or use explicit `ode(y' = k*y, y, x)`"
                                .to_string(),
                        ),
                    });
                }
                _ => {
                    return Err(Diagnostic {
                        span: lhs.span(),
                        message:
                            "prime notation is only valid in an ODE equation with `==`, e.g. `y' == k*y`"
                                .to_string(),
                        hint: Some(
                            "add `== <right-hand side>` or use explicit `ode(y' = k*y, y, x)`"
                                .to_string(),
                        ),
                    });
                }
            }
            let rhs = self.parse_expr()?;
            let equation_span = Span::new(lhs.span().start, rhs.span().end);
            let equation = Expr::Equation {
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span: equation_span,
            };
            let mut ics = Vec::new();
            loop {
                match self.peek_kind() {
                    None => break,
                    Some(TokenKind::Comma) => {
                        let comma = self.advance().expect("peeked comma");
                        match self.peek() {
                            None => {
                                return Err(Diagnostic {
                                    span: comma.span,
                                    message:
                                        "expected initial condition after `,`, found end of input"
                                            .to_string(),
                                    hint: Some(
                                        "add a condition such as `y(0) == 1`, or remove the trailing comma"
                                            .to_string(),
                                    ),
                                });
                            }
                            Some(token) if matches!(token.kind, TokenKind::Comma) => {
                                return Err(Diagnostic {
                                    span: token.span,
                                    message: "expected initial condition, found `,`".to_string(),
                                    hint: Some(
                                        "separate initial conditions with a single comma"
                                            .to_string(),
                                    ),
                                });
                            }
                            Some(_) => {}
                        }
                        let ic_lhs = self.parse_expr()?;
                        if matches!(self.peek_kind(), Some(TokenKind::Prime)) {
                            let token = self.peek().expect("peeked prime");
                            return Err(malformed_prime_diagnostic(token.span));
                        }
                        match self.peek_kind() {
                            Some(TokenKind::DoubleEquals) => {
                                self.advance();
                            }
                            Some(TokenKind::Equals) => {
                                let token = self.peek().expect("peeked `=`").clone();
                                return Err(Diagnostic {
                                    span: token.span,
                                    message:
                                        "do not mix `=` and `==`: use `==` for initial conditions in the shorthand"
                                            .to_string(),
                                    hint: Some(
                                        "write `y(0) == 1`, or use explicit `ode(y' = k*y, y, x, y(0) = 1)`"
                                            .to_string(),
                                    ),
                                });
                            }
                            Some(_) => {
                                let token = self.peek().expect("peeked token");
                                return Err(Diagnostic {
                                    span: token.span,
                                    message: format!(
                                        "expected `==` in initial condition, found `{}`",
                                        token.lexeme
                                    ),
                                    hint: Some(
                                        "write an initial condition such as `y(0) == 1`"
                                            .to_string(),
                                    ),
                                });
                            }
                            None => {
                                return Err(Diagnostic {
                                    span: self.eof_span(),
                                    message:
                                        "expected `==` in initial condition, found end of input"
                                            .to_string(),
                                    hint: Some(
                                        "write an initial condition such as `y(0) == 1`"
                                            .to_string(),
                                    ),
                                });
                            }
                        }
                        let ic_rhs = self.parse_expr()?;
                        let span = Span::new(ic_lhs.span().start, ic_rhs.span().end);
                        ics.push(Expr::Equation {
                            lhs: Box::new(ic_lhs),
                            rhs: Box::new(ic_rhs),
                            span,
                        });
                    }
                    Some(TokenKind::DoubleEquals) => {
                        let token = self.peek().expect("peeked `==`").clone();
                        return Err(Diagnostic {
                            span: token.span,
                            message: "unexpected `==` in ODE equation".to_string(),
                            hint: Some(
                                "write one equation with optional comma-separated initial conditions"
                                    .to_string(),
                            ),
                        });
                    }
                    Some(_) => {
                        let token = self.peek().expect("peeked token");
                        return Err(leftover_diagnostic(token));
                    }
                }
            }
            let mut span = equation.span();
            if let Some(last) = ics.last() {
                span = Span::new(span.start, last.span().end);
            }
            build_ode(equation, None, None, ics, span)
        })();
        self.allow_prime = previous;
        result
    }

    fn parse_pde_shorthand(&mut self) -> ParseResult<Expr> {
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

    fn parse_ode(&mut self, start: usize) -> ParseResult<Expr> {
        let open = self
            .advance()
            .expect("ode parser entered only when `(` is next");
        let previous = self.allow_prime;
        self.allow_prime = true;
        let result = (|| {
            match self.peek() {
                None => return Err(self.unclosed_paren(open.span)),
                Some(token) if matches!(token.kind, TokenKind::RParen) => {
                    return Err(Diagnostic {
                        span: token.span,
                        message: "expected expression, found `)`".to_string(),
                        hint: Some("write `ode(equation, y, x)` or add a matching `)`".to_string()),
                    });
                }
                Some(_) => {}
            }
            let equation_lhs = self.parse_expr()?;
            if matches!(self.peek_kind(), Some(TokenKind::Prime)) {
                let token = self.peek().expect("peeked prime");
                return Err(malformed_prime_diagnostic(token.span));
            }
            let main_op = match self.peek_kind() {
                Some(TokenKind::DoubleEquals) => {
                    self.advance();
                    true
                }
                Some(TokenKind::Equals) => {
                    self.advance();
                    false
                }
                _ => {
                    return Err(Diagnostic {
                        span: equation_lhs.span(),
                        message: "`ode(...)` expects an equation as the first argument, e.g. `ode(y' = k*y, y, x)`"
                            .to_string(),
                        hint: Some("write the equation using `=` or `==`".to_string()),
                    });
                }
            };
            let equation_rhs = self.parse_expr()?;
            let equation_span = Span::new(equation_lhs.span().start, equation_rhs.span().end);
            let equation = Expr::Equation {
                lhs: Box::new(equation_lhs),
                rhs: Box::new(equation_rhs),
                span: equation_span,
            };
            if !matches!(self.peek_kind(), Some(TokenKind::Comma)) {
                return Err(match self.peek() {
                    None => self.unclosed_paren(open.span),
                    Some(token) if matches!(token.kind, TokenKind::RParen) => Diagnostic {
                        span: token.span,
                        message: "`ode(...)` requires a dependent and independent variable, e.g. `ode(y' = k*y, y, x)`"
                            .to_string(),
                        hint: Some(
                            "add `, <dependent>, <independent>` after the equation".to_string(),
                        ),
                    },
                    Some(token) => Diagnostic {
                        span: token.span,
                        message: format!(
                            "expected `,` after equation in ode(...), found `{}`",
                            token.lexeme
                        ),
                        hint: Some("write `ode(equation, y, x)`".to_string()),
                    },
                });
            }
            self.advance();
            let (dependent, dependent_span) =
                self.parse_ode_binding_ident("dependent variable", "y")?;
            if !matches!(self.peek_kind(), Some(TokenKind::Comma)) {
                return Err(match self.peek() {
                    None => self.unclosed_paren(open.span),
                    Some(token) if matches!(token.kind, TokenKind::RParen) => Diagnostic {
                        span: token.span,
                        message: "`ode(...)` requires an independent variable after the dependent variable"
                            .to_string(),
                        hint: Some(
                            "add `, <independent>`, e.g. `ode(y' = k*y, y, x)`".to_string(),
                        ),
                    },
                    Some(token) => Diagnostic {
                        span: token.span,
                        message: format!(
                            "expected `,` after dependent variable in ode(...), found `{}`",
                            token.lexeme
                        ),
                        hint: Some("write `ode(equation, y, x)`".to_string()),
                    },
                });
            }
            self.advance();
            let (independent, independent_span) =
                self.parse_ode_binding_ident("independent variable", "x")?;
            let mut ics = Vec::new();
            while matches!(self.peek_kind(), Some(TokenKind::Comma)) {
                let comma = self.advance().expect("peeked comma");
                match self.peek() {
                    None => {
                        return Err(Diagnostic {
                            span: comma.span,
                            message: "expected initial condition after `,`, found end of input"
                                .to_string(),
                            hint: Some(
                                "add a condition such as `y(0) = 1`, or remove the trailing comma"
                                    .to_string(),
                            ),
                        });
                    }
                    Some(token) if matches!(token.kind, TokenKind::RParen) => {
                        return Err(Diagnostic {
                            span: comma.span,
                            message: "expected initial condition after `,`, found `)`"
                                .to_string(),
                            hint: Some(
                                "remove the trailing comma or add an initial condition such as `y(0) = 1`"
                                    .to_string(),
                            ),
                        });
                    }
                    Some(token) if matches!(token.kind, TokenKind::Comma) => {
                        return Err(Diagnostic {
                            span: token.span,
                            message: "expected initial condition, found `,`".to_string(),
                            hint: Some(
                                "separate initial conditions with a single comma".to_string(),
                            ),
                        });
                    }
                    Some(_) => {}
                }
                let ic_lhs = self.parse_expr()?;
                if matches!(self.peek_kind(), Some(TokenKind::Prime)) {
                    let token = self.peek().expect("peeked prime");
                    return Err(malformed_prime_diagnostic(token.span));
                }
                let (ic_op, op_span) = match self.peek_kind() {
                    Some(TokenKind::DoubleEquals) => {
                        (true, self.advance().expect("peeked `==`").span)
                    }
                    Some(TokenKind::Equals) => (false, self.advance().expect("peeked `=`").span),
                    Some(_) => {
                        let token = self.peek().expect("peeked token");
                        return Err(Diagnostic {
                            span: token.span,
                            message: format!(
                                "expected `=` or `==` in initial condition, found `{}`",
                                token.lexeme
                            ),
                            hint: Some("write an initial condition such as `y(0) = 1`".to_string()),
                        });
                    }
                    None => return Err(self.unclosed_paren(open.span)),
                };
                if ic_op != main_op {
                    return Err(Diagnostic {
                        span: op_span,
                        message: "do not mix `=` and `==` in ode(...); use the same equality operator for the equation and initial conditions"
                            .to_string(),
                        hint: Some(
                            "write every equation and initial condition with the same operator, e.g. `ode(y' = k*y, y, x, y(0) = 1)`"
                                .to_string(),
                        ),
                    });
                }
                let ic_rhs = self.parse_expr()?;
                let span = Span::new(ic_lhs.span().start, ic_rhs.span().end);
                ics.push(Expr::Equation {
                    lhs: Box::new(ic_lhs),
                    rhs: Box::new(ic_rhs),
                    span,
                });
            }
            let close = match self.peek() {
                Some(token) if matches!(token.kind, TokenKind::RParen) => {
                    self.advance().expect("peeked `)`")
                }
                Some(token) => {
                    return Err(Diagnostic {
                        span: token.span,
                        message: format!(
                            "expected `,` or `)` in ode(...), found `{}`",
                            token.lexeme
                        ),
                        hint: Some("write `ode(equation, y, x, ...)`".to_string()),
                    });
                }
                None => return Err(self.unclosed_paren(open.span)),
            };
            build_ode(
                equation,
                Some((dependent, dependent_span)),
                Some((independent, independent_span)),
                ics,
                Span::new(start, close.span.end),
            )
        })();
        self.allow_prime = previous;
        result
    }

    fn parse_ode_binding_ident(
        &mut self,
        what: &str,
        example: &str,
    ) -> ParseResult<(String, Span)> {
        match self.advance() {
            Some(Token {
                kind: TokenKind::Ident(name),
                span,
                ..
            }) => {
                validate_ode_binding(&name, span, &format!("an ODE {what}"), example)?;
                Ok((name, span))
            }
            Some(token) => Err(Diagnostic {
                span: token.span,
                message: format!(
                    "expected {what} identifier in `ode(...)`, found `{}`",
                    token.lexeme
                ),
                hint: Some(format!("write a single variable name such as `{example}`")),
            }),
            None => Err(Diagnostic {
                span: self.eof_span(),
                message: format!("expected {what} identifier in `ode(...)`, found end of input"),
                hint: Some(format!("write a single variable name such as `{example}`")),
            }),
        }
    }

    fn parse_transform(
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

    fn parse_transform_variable(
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

    fn parse_bracket_literal(&mut self, open: Token) -> ParseResult<Expr> {
        match self.peek() {
            None => Err(self.unclosed_bracket(open.span)),
            Some(token) if matches!(token.kind, TokenKind::RBracket) => Err(Diagnostic {
                span: token.span,
                message: "vector literal cannot be empty".to_string(),
                hint: Some("write at least one component, e.g. `[1, 2, 3]`".to_string()),
            }),
            Some(_) if matches!(self.peek_kind(), Some(TokenKind::LBracket)) => {
                self.parse_matrix_literal(open)
            }
            Some(_) => self.parse_vector(open),
        }
    }

    fn parse_matrix_literal(&mut self, open: Token) -> ParseResult<Expr> {
        let previous_guard = self.stop_adjacent_numbers;
        self.stop_adjacent_numbers = true;
        let result = self.parse_matrix_inner(open);
        self.stop_adjacent_numbers = previous_guard;
        result
    }

    fn parse_matrix_inner(&mut self, open: Token) -> ParseResult<Expr> {
        let mut rows: Vec<Vec<Expr>> = Vec::new();
        loop {
            match self.peek() {
                None => return Err(self.unclosed_bracket(open.span)),
                Some(token) if matches!(token.kind, TokenKind::LBracket) => {
                    let row_open = self.advance().expect("peeked `[` starts a matrix row");
                    let (row, row_span) = self.parse_matrix_row(row_open)?;
                    if let Some(first_row) = rows.first() {
                        if row.len() != first_row.len() {
                            let word = |n: usize| if n == 1 { "entry" } else { "entries" };
                            return Err(Diagnostic {
                                span: row_span,
                                message: format!(
                                    "matrix row {} has {} {}, but row 1 has {}; all rows must have the same length",
                                    rows.len() + 1,
                                    row.len(),
                                    word(row.len()),
                                    first_row.len()
                                ),
                                hint: Some(
                                    "write rows with the same number of entries, e.g. `[[1, 2], [3, 4]]`"
                                        .to_string(),
                                ),
                            });
                        }
                    }
                    rows.push(row);

                    match self.peek() {
                        Some(token) if matches!(token.kind, TokenKind::Comma) => {
                            self.advance();
                            match self.peek() {
                                None => return Err(self.unclosed_bracket(open.span)),
                                Some(token) if matches!(token.kind, TokenKind::RBracket) => {
                                    return Err(Diagnostic {
                                        span: token.span,
                                        message: "expected matrix row after `,`, found `]`"
                                            .to_string(),
                                        hint: Some(
                                            "remove the trailing comma or add another row"
                                                .to_string(),
                                        ),
                                    });
                                }
                                Some(_) => {}
                            }
                        }
                        Some(token) if matches!(token.kind, TokenKind::RBracket) => {
                            let end = token.span.end;
                            self.advance();
                            return Ok(Expr::Matrix {
                                rows,
                                span: Span::new(open.span.start, end),
                            });
                        }
                        Some(token) => {
                            return Err(Diagnostic {
                                span: token.span,
                                message: format!(
                                    "expected `,` or `]` in matrix literal, found `{}`",
                                    token.lexeme
                                ),
                                hint: Some(
                                    "separate matrix rows with commas, e.g. `[[1, 2], [3, 4]]`"
                                        .to_string(),
                                ),
                            });
                        }
                        None => return Err(self.unclosed_bracket(open.span)),
                    }
                }
                Some(token) => {
                    return Err(Diagnostic {
                        span: token.span,
                        message: "matrix rows must be bracket-delimited lists such as `[1, 2]`"
                            .to_string(),
                        hint: Some(
                            "write each row in brackets separated by commas, e.g. `[[1, 2], [3, 4]]`"
                                .to_string(),
                        ),
                    });
                }
            }
        }
    }

    fn parse_matrix_row(&mut self, open: Token) -> ParseResult<(Vec<Expr>, Span)> {
        let mut items = Vec::new();
        loop {
            match self.peek() {
                None => return Err(self.unclosed_bracket(open.span)),
                Some(token) if matches!(token.kind, TokenKind::RBracket) => {
                    let span = token.span;
                    if items.is_empty() {
                        return Err(Diagnostic {
                            span,
                            message: "matrix row cannot be empty".to_string(),
                            hint: Some(
                                "write at least one entry per row, e.g. `[[1, 2], [3, 4]]`"
                                    .to_string(),
                            ),
                        });
                    }
                    return Err(Diagnostic {
                        span,
                        message: "expected matrix entry after `,`, found `]`".to_string(),
                        hint: Some("remove the trailing comma or add another entry".to_string()),
                    });
                }
                Some(token) if matches!(token.kind, TokenKind::Comma) => {
                    return Err(Diagnostic {
                        span: token.span,
                        message: "expected matrix entry, found `,`".to_string(),
                        hint: Some(
                            "write matrix entries separated by commas, e.g. `[1, 2]`".to_string(),
                        ),
                    });
                }
                Some(_) => {}
            }

            let item = self.parse_expr()?;
            if is_vector_valued(&item) || is_matrix_shaped(&item) {
                return Err(Diagnostic {
                    span: item.span(),
                    message: "matrix entries must be scalar expressions; nested vectors and matrices are not supported"
                        .to_string(),
                    hint: Some(
                        "use scalar entries such as `[[1, 2], [3, 4]]`".to_string(),
                    ),
                });
            }
            items.push(item);

            match self.peek() {
                Some(token) if matches!(token.kind, TokenKind::Comma) => {
                    self.advance();
                }
                Some(token) if matches!(token.kind, TokenKind::RBracket) => {
                    let close_span = token.span;
                    self.advance();
                    return Ok((items, Span::new(open.span.start, close_span.end)));
                }
                Some(token) => {
                    return Err(Diagnostic {
                        span: token.span,
                        message: format!(
                            "expected `,` or `]` in matrix row, found `{}`",
                            token.lexeme
                        ),
                        hint: Some(
                            "separate matrix entries with commas, e.g. `[1, 2]`".to_string(),
                        ),
                    });
                }
                None => return Err(self.unclosed_bracket(open.span)),
            }
        }
    }

    fn parse_vector(&mut self, open: Token) -> ParseResult<Expr> {
        match self.peek() {
            None => return Err(self.unclosed_bracket(open.span)),
            Some(token) if matches!(token.kind, TokenKind::RBracket) => {
                return Err(Diagnostic {
                    span: token.span,
                    message: "vector literal cannot be empty".to_string(),
                    hint: Some("write at least one component, e.g. `[1, 2, 3]`".to_string()),
                });
            }
            Some(_) => {}
        }

        let previous_guard = self.stop_adjacent_numbers;
        self.stop_adjacent_numbers = true;
        let mut items = Vec::new();
        loop {
            match self.peek() {
                None => {
                    self.stop_adjacent_numbers = previous_guard;
                    return Err(self.unclosed_bracket(open.span));
                }
                Some(token) if matches!(token.kind, TokenKind::RBracket) => {
                    let span = token.span;
                    self.stop_adjacent_numbers = previous_guard;
                    return Err(Diagnostic {
                        span,
                        message: "expected vector component after `,`, found `]`".to_string(),
                        hint: Some(
                            "remove the trailing comma or add another component".to_string(),
                        ),
                    });
                }
                Some(token) if matches!(token.kind, TokenKind::Comma) => {
                    let span = token.span;
                    self.stop_adjacent_numbers = previous_guard;
                    return Err(Diagnostic {
                        span,
                        message: "expected vector component, found `,`".to_string(),
                        hint: Some(
                            "separate components with a single comma, e.g. `[1, 2, 3]`".to_string(),
                        ),
                    });
                }
                Some(_) => {}
            }

            let item = match self.parse_expr() {
                Ok(item) => item,
                Err(err) => {
                    self.stop_adjacent_numbers = previous_guard;
                    return Err(err);
                }
            };
            if is_vector_valued(&item) || is_matrix_shaped(&item) {
                self.stop_adjacent_numbers = previous_guard;
                return Err(Diagnostic {
                    span: item.span(),
                    message: "vector components must be scalar expressions; nested vectors and matrices are not supported"
                        .to_string(),
                    hint: Some("use scalar components, e.g. `[1, 2, 3]`".to_string()),
                });
            }
            items.push(item);

            match self.peek() {
                Some(token) if matches!(token.kind, TokenKind::Comma) => {
                    self.advance();
                }
                Some(token) if matches!(token.kind, TokenKind::RBracket) => {
                    let end = token.span.end;
                    self.advance();
                    self.stop_adjacent_numbers = previous_guard;
                    return Ok(Expr::Vector {
                        items,
                        span: Span::new(open.span.start, end),
                    });
                }
                Some(token) => {
                    let span = token.span;
                    let lexeme = token.lexeme.clone();
                    self.stop_adjacent_numbers = previous_guard;
                    return Err(Diagnostic {
                        span,
                        message: format!("expected `,` or `]` in vector literal, found `{lexeme}`"),
                        hint: Some(
                            "separate vector components with commas, e.g. `[1, 2, 3]`".to_string(),
                        ),
                    });
                }
                None => {
                    self.stop_adjacent_numbers = previous_guard;
                    return Err(self.unclosed_bracket(open.span));
                }
            }
        }
    }

    fn parse_call(&mut self, name: String, start: usize) -> ParseResult<Expr> {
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
                        return Err(Diagnostic {
                            span,
                            message:
                                "unexpected `;`: semicolons are only allowed inside a binomial coefficient `(n; k)`"
                                    .to_string(),
                            hint: Some(
                                "write a binomial coefficient such as `(5; 2)` or use `binom(n, k)`"
                                    .to_string(),
                            ),
                        });
                    }
                    let hint = if matches!(token.kind, TokenKind::Equals) {
                        Some("use solve(equation, variable), nsolve(equation, x=guess), find_root(equation, x=a..b), or ode(equation, y, x) to work with an equation".to_string())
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
                    hint: Some(format!("write `{}`", arity.signature)),
                });
            }
        }
        if matches!(
            name.as_str(),
            "polar"
                | "rect"
                | "binom"
                | "choose"
                | "factorial"
                | "multinomial"
                | "perm"
                | "arrangements"
                | "falling_factorial"
                | "rising_factorial"
                | "gamma"
        ) {
            let signature =
                arity
                    .map(|arity| arity.signature)
                    .unwrap_or_else(|| match name.as_str() {
                        "polar" => "polar(r, theta)",
                        "rect" => "rect(r, theta)",
                        _ => "binom(n, k)",
                    });
            for (index, arg) in args.iter().enumerate() {
                if let Some(kind) = non_scalar_argument_kind(arg) {
                    return Err(Diagnostic {
                        span: arg.span(),
                        message: format!(
                            "`{name}` expects scalar arguments, but argument {} is {kind}",
                            index + 1
                        ),
                        hint: Some(format!("write `{signature}` with scalar arguments")),
                    });
                }
            }
        }
        if name == "solve" {
            if let Some(arg) = args.get(1) {
                match arg {
                    Expr::Ident { name: var, span } if is_imaginary_unit_name(var) => {
                        return Err(imaginary_unit_binding_diagnostic(
                            var,
                            *span,
                            "a solve variable",
                        ));
                    }
                    Expr::Vector { items, .. } => {
                        for item in items {
                            if let Expr::Ident { name: var, span } = item {
                                if is_imaginary_unit_name(var) {
                                    return Err(imaginary_unit_binding_diagnostic(
                                        var,
                                        *span,
                                        "a solve variable",
                                    ));
                                }
                            }
                        }
                    }
                    _ => {}
                }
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

    fn parse_solve_equation_list(&mut self) -> ParseResult<Expr> {
        let open = self
            .advance()
            .expect("solve equation list parser entered only when `[` is next");
        let hint =
            "write each system equation with `=`, e.g. solve([x + y = 3, x - y = 1], [x, y])";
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
                            message: "solve(...) equation list entries must be equations with `=`"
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

    fn parse_taylor(&mut self, start: usize) -> ParseResult<Expr> {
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
                if is_imaginary_unit_name(&var) {
                    return Err(imaginary_unit_binding_diagnostic(
                        &var,
                        var_span,
                        "a taylor expansion variable",
                    ));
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

    fn looks_like_parenthesized_nint_prefix(&self) -> bool {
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

    fn prefix_bound_atom_start(&self, min: usize, dotdot_index: usize) -> Option<usize> {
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

    fn parse_nint_prefix(&mut self, start: usize) -> ParseResult<Expr> {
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

    fn parse_nint(&mut self, start: usize) -> ParseResult<Expr> {
        self.parse_numeric_range(start, "nint", false)
    }

    fn parse_find_root(&mut self, start: usize) -> ParseResult<Expr> {
        self.parse_numeric_range(start, "find_root", true)
    }

    fn parse_numeric_range(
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
            Some(TokenKind::Equals) if !allow_equation => {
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

    fn parse_numeric_bound(&mut self, call: &str, var: &str, position: &str) -> ParseResult<Expr> {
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

    fn expect_numeric_binding_ident(
        &mut self,
        call: &str,
        what: &str,
        role: &str,
        hint: &str,
    ) -> ParseResult<String> {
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

    fn parse_nsolve(&mut self, start: usize) -> ParseResult<Expr> {
        let open = self
            .advance()
            .expect("nsolve parser entered only when `(` is next");
        self.expect_after_open(&open)?;

        let equation = self.parse_maybe_equation()?;
        if !matches!(equation, Expr::Equation { .. }) {
            let message = match non_scalar_argument_kind(&equation) {
                Some("a vector") => {
                    "`nsolve(...)` expects an equation with `=` as the first argument, not a vector"
                        .to_string()
                }
                Some("a matrix") => {
                    "`nsolve(...)` expects an equation with `=` as the first argument, not a matrix"
                        .to_string()
                }
                _ => "`nsolve(...)` expects an equation with `=` as the first argument".to_string(),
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

    fn parse_nsolve_guess(&mut self, var: &str) -> ParseResult<Expr> {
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

    fn parse_taylor_order(&mut self) -> ParseResult<u32> {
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
        if is_imaginary_unit_name(&var) {
            return Err(imaginary_unit_binding_diagnostic(
                &var,
                diff_token.span,
                "an integration variable",
            ));
        }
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
            if is_imaginary_unit_name(&bound_var) {
                return Err(imaginary_unit_binding_diagnostic(
                    &bound_var,
                    var_token.span,
                    "an integration variable",
                ));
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

    fn parse_derivative(&mut self, start: usize) -> ParseResult<Expr> {
        self.advance(); // `/`
        let var = match self.peek().cloned() {
            Some(token) => match differential_var(&token) {
                Some(var) => {
                    if is_imaginary_unit_name(&var) {
                        return Err(imaginary_unit_binding_diagnostic(
                            &var,
                            token.span,
                            "a derivative variable",
                        ));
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

    fn parse_limit(&mut self, start: usize) -> ParseResult<Expr> {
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

    fn parse_sum_product(&mut self, kind: SumKind, start: usize) -> ParseResult<Expr> {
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

    fn expect_binding_ident(&mut self, what: &str, role: &str) -> ParseResult<String> {
        match self.advance() {
            Some(Token {
                kind: TokenKind::Ident(name),
                span,
                ..
            }) => {
                if is_imaginary_unit_name(&name) {
                    Err(imaginary_unit_binding_diagnostic(&name, span, role))
                } else {
                    Ok(name)
                }
            }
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
        let inner_result = self.parse_expr();
        self.stop_adjacent_numbers = previous_guard;
        let mut inner = inner_result?;

        match self.peek() {
            Some(token) if matches!(token.kind, TokenKind::Semicolon) => {
                let semicolon = self.advance().expect("peeked `;`");
                match self.peek() {
                    None => return Err(self.unclosed_paren(open_span)),
                    Some(token) if matches!(token.kind, TokenKind::RParen) => {
                        return Err(Diagnostic {
                            span: semicolon.span,
                            message: "binomial shortcut `(n; k)` requires an expression after `;`"
                                .to_string(),
                            hint: Some("write e.g. `(5; 2)` or use `binom(n, k)`".to_string()),
                        });
                    }
                    Some(token) if matches!(token.kind, TokenKind::Semicolon) => {
                        return Err(Diagnostic {
                            span: semicolon.span,
                            message: "binomial shortcut `(n; k)` requires an expression after `;`"
                                .to_string(),
                            hint: Some("write e.g. `(5; 2)` or use `binom(n, k)`".to_string()),
                        });
                    }
                    Some(_) => {}
                }

                self.stop_adjacent_numbers = false;
                let rhs_result = self.parse_expr();
                self.stop_adjacent_numbers = previous_guard;
                let rhs = rhs_result?;

                match self.peek() {
                    Some(token) if matches!(token.kind, TokenKind::RParen) => {
                        let close_span = token.span;
                        self.advance();
                        for (index, arg) in [&inner, &rhs].iter().enumerate() {
                            if let Some(kind) = non_scalar_argument_kind(arg) {
                                return Err(Diagnostic {
                                    span: arg.span(),
                                    message: format!(
                                        "`binom` expects scalar arguments, but argument {} is {kind}",
                                        index + 1
                                    ),
                                    hint: Some(
                                        "write `binom(n, k)` with scalar arguments".to_string(),
                                    ),
                                });
                            }
                        }
                        Ok(Expr::Call {
                            name: "binom".to_string(),
                            args: vec![inner, rhs],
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
                    Some(token) if matches!(token.kind, TokenKind::Comma) => Err(Diagnostic {
                        span: token.span,
                        message: "binomial shortcut `(n; k)` requires comma-free sides".to_string(),
                        hint: Some(
                            "remove top-level commas inside `(n; k)` or use `binom(...)`"
                                .to_string(),
                        ),
                    }),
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
                    Err(Diagnostic {
                        span: token.span,
                        message: "binomial shortcut `(n; k)` requires comma-free sides".to_string(),
                        hint: Some(
                            "remove top-level commas inside `(n; k)` or use `binom(...)`"
                                .to_string(),
                        ),
                    })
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

    fn group_has_top_level_semicolon(&self) -> bool {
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

    fn unclosed_paren(&self, open_span: Span) -> Diagnostic {
        Diagnostic {
            span: open_span,
            message: "unclosed `(`".to_string(),
            hint: Some("add a matching `)`".to_string()),
        }
    }

    fn unclosed_bracket(&self, open_span: Span) -> Diagnostic {
        Diagnostic {
            span: open_span,
            message: "unclosed `[`".to_string(),
            hint: Some("add a matching `]`".to_string()),
        }
    }
}

#[derive(Clone, Copy)]
struct CommandArity {
    min: usize,
    max: usize,
    expected: &'static str,
    signature: &'static str,
}

fn command_arity(name: &str) -> Option<CommandArity> {
    match name {
        "abs" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "abs(x)",
        }),
        "conjugate" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "conjugate(z)",
        }),
        "conj" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "conj(z)",
        }),
        "real_part" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "real_part(z)",
        }),
        "re" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "re(z)",
        }),
        "imag_part" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "imag_part(z)",
        }),
        "im" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "im(z)",
        }),
        "arg" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "arg(z)",
        }),
        "polar" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "polar(r, theta)",
        }),
        "rect" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "rect(r, theta)",
        }),
        "binom" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "binom(n, k)",
        }),
        "choose" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "choose(n, k)",
        }),
        "factorial" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "factorial(n)",
        }),
        "multinomial" => Some(CommandArity {
            min: 2,
            max: usize::MAX,
            expected: "at least 2 arguments",
            signature: "multinomial(k1, k2, ...)",
        }),
        "perm" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "perm(n, k)",
        }),
        "arrangements" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "arrangements(n, k)",
        }),
        "falling_factorial" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "falling_factorial(n, k)",
        }),
        "rising_factorial" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "rising_factorial(n, k)",
        }),
        "gamma" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "gamma(x)",
        }),
        "dot" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "dot(u, v)",
        }),
        "cross" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "cross(u, v)",
        }),
        "norm" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "norm(u)",
        }),
        "grad" => Some(CommandArity {
            min: 1,
            max: 2,
            expected: "1 or 2 arguments",
            signature: "grad(f, [x, y, z])",
        }),
        "div" => Some(CommandArity {
            min: 1,
            max: 2,
            expected: "1 or 2 arguments",
            signature: "div(F, [x, y, z])",
        }),
        "curl" => Some(CommandArity {
            min: 1,
            max: 2,
            expected: "1 or 2 arguments",
            signature: "curl(F, [x, y, z])",
        }),
        "laplacian" => Some(CommandArity {
            min: 1,
            max: 2,
            expected: "1 or 2 arguments",
            signature: "laplacian(f, [x, y, z])",
        }),
        "det" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "det(M)",
        }),
        "transpose" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "transpose(M)",
        }),
        "inverse" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "inverse(M)",
        }),
        "rank" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "rank(M)",
        }),
        "trace" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "trace(M)",
        }),
        "rref" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "rref(M)",
        }),
        "eigenvalues" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "eigenvalues(M)",
        }),
        "eigenvectors" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "eigenvectors(M)",
        }),
        "charpoly" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "charpoly(M)",
        }),
        _ => None,
    }
}

fn arity_diagnostic(name: &str, arity: CommandArity, found: usize, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!("`{name}` expects {}, found {found}", arity.expected),
        hint: Some(format!("write `{}`", arity.signature)),
    }
}

fn imaginary_unit_assignment_diagnostic(name: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "`{name}` is the imaginary unit and cannot be used as an assignment target"
        ),
        hint: Some(format!(
            "choose another variable name such as `j`, or use raw `sage: var('{name}')` to create a literal symbolic variable named `{name}`"
        )),
    }
}

fn imaginary_unit_constant_diagnostic(name: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!("`{name}` is the imaginary unit and cannot be declared as a constant"),
        hint: Some(format!(
            "choose another constant name such as `phi`, or use raw `sage: var('{name}')` to create a literal symbolic variable named `{name}`"
        )),
    }
}

fn expression_free_variables(expr: &Expr) -> Vec<(String, Span)> {
    let mut variables = Vec::new();
    collect_free_variables(expr, &mut variables);
    variables.sort_by(|(left, _), (right, _)| left.cmp(right));
    variables
}

fn add_free_variable(variables: &mut Vec<(String, Span)>, name: &str, span: Span) {
    if variables.iter().all(|(existing, _)| existing != name) {
        variables.push((name.to_string(), span));
    }
}

fn collect_scoped_free_variables(expr: &Expr, bound: &str, variables: &mut Vec<(String, Span)>) {
    let mut inner = Vec::new();
    collect_free_variables(expr, &mut inner);
    for (name, span) in inner {
        if name != bound {
            add_free_variable(variables, &name, span);
        }
    }
}

fn collect_free_variables(expr: &Expr, variables: &mut Vec<(String, Span)>) {
    match expr {
        Expr::Number { .. } => {}
        Expr::Ident { name, span } => {
            if is_imaginary_unit_name(name) || !is_reserved_constant_name(name) {
                add_free_variable(variables, name, *span);
            }
        }
        Expr::Unary { expr, .. } => collect_free_variables(expr, variables),
        Expr::Binary { lhs, rhs, .. } => {
            collect_free_variables(lhs, variables);
            collect_free_variables(rhs, variables);
        }
        Expr::Call { args, .. } => {
            for arg in args {
                collect_free_variables(arg, variables);
            }
        }
        Expr::Factorial { expr, .. } => collect_free_variables(expr, variables),
        Expr::Equation { lhs, rhs, .. } => {
            collect_free_variables(lhs, variables);
            collect_free_variables(rhs, variables);
        }
        Expr::Integral {
            integrand,
            var,
            lower,
            upper,
            ..
        } => {
            collect_scoped_free_variables(integrand, var, variables);
            if let Some(lower) = lower {
                collect_free_variables(lower, variables);
            }
            if let Some(upper) = upper {
                collect_free_variables(upper, variables);
            }
        }
        Expr::Derivative { var, expr, .. } => {
            collect_scoped_free_variables(expr, var, variables);
        }
        Expr::Limit {
            var, target, expr, ..
        } => {
            collect_free_variables(target, variables);
            collect_scoped_free_variables(expr, var, variables);
        }
        Expr::SumProduct {
            expr,
            var,
            lower,
            upper,
            ..
        } => {
            collect_free_variables(lower, variables);
            collect_free_variables(upper, variables);
            collect_scoped_free_variables(expr, var, variables);
        }
        Expr::Plot {
            expr,
            var,
            lower,
            upper,
            ..
        } => {
            collect_scoped_free_variables(expr, var, variables);
            if let Some(lower) = lower {
                collect_free_variables(lower, variables);
            }
            if let Some(upper) = upper {
                collect_free_variables(upper, variables);
            }
        }
        Expr::Taylor {
            expr, var, point, ..
        } => {
            if let Some(var) = var {
                collect_scoped_free_variables(expr, var, variables);
            } else {
                collect_free_variables(expr, variables);
            }
            if let Some(point) = point {
                collect_free_variables(point, variables);
            }
        }
        Expr::NInt {
            expr,
            var,
            lower,
            upper,
            ..
        }
        | Expr::FindRoot {
            expr,
            var,
            lower,
            upper,
            ..
        } => {
            collect_scoped_free_variables(expr, var, variables);
            collect_free_variables(lower, variables);
            collect_free_variables(upper, variables);
        }
        Expr::NSolve {
            equation,
            var,
            guess,
            ..
        } => {
            collect_scoped_free_variables(equation, var, variables);
            collect_free_variables(guess, variables);
        }
        Expr::Vector { items, .. } => {
            for item in items {
                collect_free_variables(item, variables);
            }
        }
        Expr::Matrix { rows, .. } => {
            for row in rows {
                for entry in row {
                    collect_free_variables(entry, variables);
                }
            }
        }
        Expr::EquationList { equations, .. } => {
            for equation in equations {
                collect_free_variables(equation, variables);
            }
        }
        Expr::Prime {
            name, arg, span, ..
        } => {
            if is_imaginary_unit_name(name) || !is_reserved_constant_name(name) {
                add_free_variable(variables, name, *span);
            }
            if let Some(arg) = arg {
                collect_free_variables(arg, variables);
            }
        }
        Expr::Ode {
            equation,
            dependent,
            independent,
            initial_conditions,
            ..
        } => {
            let mut inner = Vec::new();
            collect_free_variables(equation, &mut inner);
            for (name, span) in inner {
                if name != *dependent && name != *independent {
                    add_free_variable(variables, &name, span);
                }
            }
            for ic in initial_conditions {
                let mut ic_vars = Vec::new();
                collect_free_variables(&ic.point, &mut ic_vars);
                collect_free_variables(&ic.value, &mut ic_vars);
                for (name, span) in ic_vars {
                    if name != *dependent && name != *independent {
                        add_free_variable(variables, &name, span);
                    }
                }
            }
        }
        Expr::Pde {
            equation,
            dependent,
            independent,
            ..
        } => {
            let mut inner = Vec::new();
            collect_free_variables(equation, &mut inner);
            for (name, span) in inner {
                let is_dependent = name == *dependent
                    || split_pde_suffix_identifier(&name)
                        .is_some_and(|(base, _)| base == dependent);
                if !is_dependent && !independent.contains(&name) {
                    add_free_variable(variables, &name, span);
                }
            }
        }
        Expr::Transform {
            expr,
            source,
            target,
            span,
            ..
        } => {
            collect_scoped_free_variables(expr, source, variables);
            add_free_variable(variables, target, *span);
        }
    }
}

fn imaginary_unit_binding_diagnostic(name: &str, span: Span, role: &str) -> Diagnostic {
    Diagnostic {
        span,
        message: format!("`{name}` is the imaginary unit and cannot be used as {role}"),
        hint: Some(format!(
            "choose another variable name such as `j`, or use raw `sage: var('{name}')` to create a literal symbolic variable named `{name}`"
        )),
    }
}

fn cross_misuse(token: &Token) -> Diagnostic {
    Diagnostic {
        span: token.span,
        message: "the cross-product shortcut requires a vector literal on both sides; use `*` for scalar multiplication or `cross(u, v)` for vector variables".to_string(),
        hint: Some("write `[1, 2, 3] x [4, 5, 6]` for a cross product".to_string()),
    }
}

fn vector_scalar_arithmetic(op: BinaryOp, span: Span, lhs_is_vector: bool) -> Diagnostic {
    let message = match op {
        BinaryOp::Add => "cannot add a vector and a scalar".to_string(),
        BinaryOp::Sub if lhs_is_vector => "cannot subtract a scalar from a vector".to_string(),
        BinaryOp::Sub => "cannot subtract a vector from a scalar".to_string(),
        _ => unreachable!("only addition and subtraction reach this diagnostic"),
    };
    Diagnostic {
        span,
        message,
        hint: Some(
            "write a vector on both sides, e.g. `[1, 2, 3] + [4, 5, 6]`, or use `*` for scalar multiplication"
                .to_string(),
        ),
    }
}

fn is_matrix_shaped(expr: &Expr) -> bool {
    match expr {
        Expr::Matrix { .. } => true,
        Expr::Unary { expr, .. } => is_matrix_shaped(expr),
        Expr::Binary { op, lhs, rhs, .. } => match op {
            BinaryOp::Add | BinaryOp::Sub => is_matrix_shaped(lhs) || is_matrix_shaped(rhs),
            BinaryOp::Mul | BinaryOp::ImplicitMul => {
                (is_matrix_shaped(lhs) && !is_vector_valued(rhs))
                    || (is_matrix_shaped(rhs) && !is_vector_valued(lhs))
            }
            BinaryOp::Div => is_matrix_shaped(lhs) && !is_vector_valued(rhs),
            BinaryOp::Pow => is_matrix_shaped(lhs),
            BinaryOp::Cross => false,
        },
        Expr::Call { name, .. } => {
            matches!(name.as_str(), "matrix" | "transpose" | "inverse" | "rref")
        }
        _ => false,
    }
}

fn is_opaque_operand(expr: &Expr) -> bool {
    match expr {
        Expr::Ident { .. } => true,
        Expr::Unary { expr, .. } => is_opaque_operand(expr),
        Expr::Binary { op, lhs, rhs, .. } => match op {
            BinaryOp::Cross => false,
            _ => is_opaque_operand(lhs) || is_opaque_operand(rhs),
        },
        _ => false,
    }
}

fn is_vector_valued(expr: &Expr) -> bool {
    match expr {
        Expr::Vector { .. } => true,
        Expr::Unary { expr, .. } => is_vector_valued(expr),
        Expr::Binary { op, lhs, rhs, .. } => match op {
            BinaryOp::Cross => true,
            BinaryOp::Add | BinaryOp::Sub => is_vector_valued(lhs) && is_vector_valued(rhs),
            BinaryOp::Mul | BinaryOp::ImplicitMul => is_vector_valued(lhs) != is_vector_valued(rhs),
            BinaryOp::Div => is_vector_valued(lhs) && !is_vector_valued(rhs),
            BinaryOp::Pow => false,
        },
        Expr::Call { name, .. } => matches!(name.as_str(), "cross" | "grad" | "curl"),
        _ => false,
    }
}

fn non_scalar_argument_kind(expr: &Expr) -> Option<&'static str> {
    if matches!(expr, Expr::Vector { .. }) || is_vector_valued(expr) {
        Some("a vector")
    } else if matches!(expr, Expr::Matrix { .. }) || is_matrix_shaped(expr) {
        Some("a matrix")
    } else if matches!(expr, Expr::Equation { .. } | Expr::EquationList { .. }) {
        Some("an equation")
    } else {
        None
    }
}

fn factorial_operand_diagnostic(expr: &Expr, span: Span) -> Option<Diagnostic> {
    non_scalar_argument_kind(expr).map(|kind| Diagnostic {
        span,
        message: format!("factorial expects a scalar expression, but the operand is {kind}"),
        hint: Some("apply `!` to a scalar expression such as `5!` or `n!`".to_string()),
    })
}

fn set_span(expr: &mut Expr, span: Span) {
    match expr {
        Expr::Number { span: s, .. }
        | Expr::Ident { span: s, .. }
        | Expr::Unary { span: s, .. }
        | Expr::Binary { span: s, .. }
        | Expr::Call { span: s, .. }
        | Expr::Factorial { span: s, .. }
        | Expr::Equation { span: s, .. }
        | Expr::Integral { span: s, .. }
        | Expr::Derivative { span: s, .. }
        | Expr::Limit { span: s, .. }
        | Expr::SumProduct { span: s, .. }
        | Expr::Plot { span: s, .. }
        | Expr::Taylor { span: s, .. }
        | Expr::NInt { span: s, .. }
        | Expr::FindRoot { span: s, .. }
        | Expr::NSolve { span: s, .. }
        | Expr::Vector { span: s, .. }
        | Expr::Matrix { span: s, .. }
        | Expr::EquationList { span: s, .. }
        | Expr::Prime { span: s, .. }
        | Expr::Ode { span: s, .. }
        | Expr::Pde { span: s, .. }
        | Expr::Transform { span: s, .. } => *s = span,
    }
}

fn malformed_prime_diagnostic(span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: "malformed prime: `'` must follow a variable name, e.g. `y'`".to_string(),
        hint: Some("write a derivative such as `y'` or `y''`".to_string()),
    }
}

fn validate_ode_binding(name: &str, span: Span, role: &str, example: &str) -> ParseResult<()> {
    if is_imaginary_unit_name(name) {
        Err(imaginary_unit_binding_diagnostic(name, span, role))
    } else if is_reserved_constant_name(name) {
        let hint = if name.starts_with("__") {
            format!(
                "names starting with `__` are reserved for internal use; choose another variable name, e.g. `{example}`"
            )
        } else {
            format!("choose another variable name, e.g. `{example}`")
        };
        Err(Diagnostic {
            span,
            message: format!(
                "`{name}` is a built-in or reserved name and cannot be used as {role}"
            ),
            hint: Some(hint),
        })
    } else {
        Ok(())
    }
}

#[derive(Clone)]
struct PrimeOccurrence {
    name: String,
    order: u32,
    arg: Option<Expr>,
    span: Span,
}

#[derive(Clone)]
struct DepCallOccurrence {
    args: Vec<Expr>,
    span: Span,
}

fn collect_ode_refs(
    expr: &Expr,
    dep: Option<&str>,
    primes: &mut Vec<PrimeOccurrence>,
    calls: &mut Vec<DepCallOccurrence>,
) {
    match expr {
        Expr::Prime {
            name,
            order,
            arg,
            span,
        } => {
            primes.push(PrimeOccurrence {
                name: name.clone(),
                order: *order,
                arg: arg.as_deref().cloned(),
                span: *span,
            });
            if let Some(arg) = arg {
                collect_ode_refs(arg, dep, primes, calls);
            }
        }
        Expr::Call { name, args, span } => {
            if dep.is_some_and(|dep| dep == name) {
                calls.push(DepCallOccurrence {
                    args: args.clone(),
                    span: *span,
                });
            }
            for arg in args {
                collect_ode_refs(arg, dep, primes, calls);
            }
        }
        Expr::Unary { expr, .. } => collect_ode_refs(expr, dep, primes, calls),
        Expr::Factorial { expr, .. } => collect_ode_refs(expr, dep, primes, calls),
        Expr::Binary { lhs, rhs, .. } | Expr::Equation { lhs, rhs, .. } => {
            collect_ode_refs(lhs, dep, primes, calls);
            collect_ode_refs(rhs, dep, primes, calls);
        }
        Expr::Integral {
            integrand,
            lower,
            upper,
            ..
        } => {
            collect_ode_refs(integrand, dep, primes, calls);
            if let Some(lower) = lower {
                collect_ode_refs(lower, dep, primes, calls);
            }
            if let Some(upper) = upper {
                collect_ode_refs(upper, dep, primes, calls);
            }
        }
        Expr::Derivative { expr, .. } => collect_ode_refs(expr, dep, primes, calls),
        Expr::Limit { target, expr, .. } => {
            collect_ode_refs(target, dep, primes, calls);
            collect_ode_refs(expr, dep, primes, calls);
        }
        Expr::SumProduct {
            expr, lower, upper, ..
        } => {
            collect_ode_refs(expr, dep, primes, calls);
            collect_ode_refs(lower, dep, primes, calls);
            collect_ode_refs(upper, dep, primes, calls);
        }
        Expr::Plot {
            expr, lower, upper, ..
        } => {
            collect_ode_refs(expr, dep, primes, calls);
            if let Some(lower) = lower {
                collect_ode_refs(lower, dep, primes, calls);
            }
            if let Some(upper) = upper {
                collect_ode_refs(upper, dep, primes, calls);
            }
        }
        Expr::Taylor { expr, point, .. } => {
            collect_ode_refs(expr, dep, primes, calls);
            if let Some(point) = point {
                collect_ode_refs(point, dep, primes, calls);
            }
        }
        Expr::NInt {
            expr, lower, upper, ..
        }
        | Expr::FindRoot {
            expr, lower, upper, ..
        } => {
            collect_ode_refs(expr, dep, primes, calls);
            collect_ode_refs(lower, dep, primes, calls);
            collect_ode_refs(upper, dep, primes, calls);
        }
        Expr::NSolve {
            equation, guess, ..
        } => {
            collect_ode_refs(equation, dep, primes, calls);
            collect_ode_refs(guess, dep, primes, calls);
        }
        Expr::Vector { items, .. } => {
            for item in items {
                collect_ode_refs(item, dep, primes, calls);
            }
        }
        Expr::Matrix { rows, .. } => {
            for row in rows {
                for entry in row {
                    collect_ode_refs(entry, dep, primes, calls);
                }
            }
        }
        Expr::EquationList { equations, .. } => {
            for equation in equations {
                collect_ode_refs(equation, dep, primes, calls);
            }
        }
        Expr::Pde { equation, .. } => collect_ode_refs(equation, dep, primes, calls),
        Expr::Transform { expr, .. } => collect_ode_refs(expr, dep, primes, calls),
        Expr::Number { .. } | Expr::Ident { .. } | Expr::Ode { .. } => {}
    }
}

fn find_dependent_usage(expr: &Expr, dep: &str) -> Option<Span> {
    match expr {
        Expr::Ident { name, span } if name == dep => Some(*span),
        Expr::Prime { span, .. } => Some(*span),
        Expr::Call { name, args, span } => {
            if name == dep {
                Some(*span)
            } else {
                args.iter().find_map(|arg| find_dependent_usage(arg, dep))
            }
        }
        Expr::Unary { expr, .. } => find_dependent_usage(expr, dep),
        Expr::Factorial { expr, .. } => find_dependent_usage(expr, dep),
        Expr::Binary { lhs, rhs, .. } | Expr::Equation { lhs, rhs, .. } => {
            find_dependent_usage(lhs, dep).or_else(|| find_dependent_usage(rhs, dep))
        }
        Expr::Integral {
            integrand,
            lower,
            upper,
            ..
        } => find_dependent_usage(integrand, dep)
            .or_else(|| lower.as_ref().and_then(|e| find_dependent_usage(e, dep)))
            .or_else(|| upper.as_ref().and_then(|e| find_dependent_usage(e, dep))),
        Expr::Derivative { expr, .. } => find_dependent_usage(expr, dep),
        Expr::Limit { target, expr, .. } => {
            find_dependent_usage(target, dep).or_else(|| find_dependent_usage(expr, dep))
        }
        Expr::SumProduct {
            expr, lower, upper, ..
        } => find_dependent_usage(expr, dep)
            .or_else(|| find_dependent_usage(lower, dep))
            .or_else(|| find_dependent_usage(upper, dep)),
        Expr::Plot {
            expr, lower, upper, ..
        } => find_dependent_usage(expr, dep)
            .or_else(|| lower.as_ref().and_then(|e| find_dependent_usage(e, dep)))
            .or_else(|| upper.as_ref().and_then(|e| find_dependent_usage(e, dep))),
        Expr::Taylor { expr, point, .. } => find_dependent_usage(expr, dep)
            .or_else(|| point.as_ref().and_then(|e| find_dependent_usage(e, dep))),
        Expr::NInt {
            expr, lower, upper, ..
        }
        | Expr::FindRoot {
            expr, lower, upper, ..
        } => find_dependent_usage(expr, dep)
            .or_else(|| find_dependent_usage(lower, dep))
            .or_else(|| find_dependent_usage(upper, dep)),
        Expr::NSolve {
            equation, guess, ..
        } => find_dependent_usage(equation, dep).or_else(|| find_dependent_usage(guess, dep)),
        Expr::Vector { items, .. } => items
            .iter()
            .find_map(|item| find_dependent_usage(item, dep)),
        Expr::Matrix { rows, .. } => rows
            .iter()
            .flatten()
            .find_map(|entry| find_dependent_usage(entry, dep)),
        Expr::EquationList { equations, .. } => equations
            .iter()
            .find_map(|equation| find_dependent_usage(equation, dep)),
        Expr::Transform { expr, .. } => find_dependent_usage(expr, dep),
        Expr::Number { .. } | Expr::Ident { .. } | Expr::Ode { .. } | Expr::Pde { .. } => None,
    }
}

fn find_internal_ode_identifier(expr: &Expr) -> Option<(String, Span)> {
    fn internal(name: &str, span: Span) -> Option<(String, Span)> {
        name.starts_with("__").then(|| (name.to_string(), span))
    }

    match expr {
        Expr::Number { .. } => None,
        Expr::Ident { name, span } => internal(name, *span),
        Expr::Unary { expr, .. } => find_internal_ode_identifier(expr),
        Expr::Factorial { expr, .. } => find_internal_ode_identifier(expr),
        Expr::Binary { lhs, rhs, .. } | Expr::Equation { lhs, rhs, .. } => {
            find_internal_ode_identifier(lhs).or_else(|| find_internal_ode_identifier(rhs))
        }
        Expr::Call { name, args, span } => {
            internal(name, *span).or_else(|| args.iter().find_map(find_internal_ode_identifier))
        }
        Expr::Integral {
            integrand,
            lower,
            upper,
            ..
        } => find_internal_ode_identifier(integrand)
            .or_else(|| lower.as_deref().and_then(find_internal_ode_identifier))
            .or_else(|| upper.as_deref().and_then(find_internal_ode_identifier)),
        Expr::Derivative { expr, .. } => find_internal_ode_identifier(expr),
        Expr::Limit { target, expr, .. } => {
            find_internal_ode_identifier(target).or_else(|| find_internal_ode_identifier(expr))
        }
        Expr::SumProduct {
            expr, lower, upper, ..
        } => find_internal_ode_identifier(expr)
            .or_else(|| find_internal_ode_identifier(lower))
            .or_else(|| find_internal_ode_identifier(upper)),
        Expr::Plot {
            expr, lower, upper, ..
        } => find_internal_ode_identifier(expr)
            .or_else(|| lower.as_deref().and_then(find_internal_ode_identifier))
            .or_else(|| upper.as_deref().and_then(find_internal_ode_identifier)),
        Expr::Taylor { expr, point, .. } => find_internal_ode_identifier(expr)
            .or_else(|| point.as_deref().and_then(find_internal_ode_identifier)),
        Expr::NInt {
            expr, lower, upper, ..
        }
        | Expr::FindRoot {
            expr, lower, upper, ..
        } => find_internal_ode_identifier(expr)
            .or_else(|| find_internal_ode_identifier(lower))
            .or_else(|| find_internal_ode_identifier(upper)),
        Expr::NSolve {
            equation, guess, ..
        } => find_internal_ode_identifier(equation).or_else(|| find_internal_ode_identifier(guess)),
        Expr::Vector { items, .. } => items.iter().find_map(find_internal_ode_identifier),
        Expr::Matrix { rows, .. } => rows.iter().flatten().find_map(find_internal_ode_identifier),
        Expr::EquationList { equations, .. } => {
            equations.iter().find_map(find_internal_ode_identifier)
        }
        Expr::Prime {
            name, arg, span, ..
        } => {
            internal(name, *span).or_else(|| arg.as_deref().and_then(find_internal_ode_identifier))
        }
        Expr::Ode {
            equation,
            initial_conditions,
            ..
        } => find_internal_ode_identifier(equation).or_else(|| {
            initial_conditions.iter().find_map(|ic| {
                find_internal_ode_identifier(&ic.point)
                    .or_else(|| find_internal_ode_identifier(&ic.value))
            })
        }),
        Expr::Pde { equation, .. } => find_internal_ode_identifier(equation),
        Expr::Transform { expr, .. } => find_internal_ode_identifier(expr),
    }
}

fn reject_internal_ode_identifiers(expr: &Expr) -> ParseResult<()> {
    if let Some((name, span)) = find_internal_ode_identifier(expr) {
        return Err(Diagnostic {
            span,
            message: format!(
                "`{name}` is a built-in or reserved name and cannot be used in an ODE equation or initial condition"
            ),
            hint: Some(
                "names starting with `__` are reserved for internal use; choose another name, e.g. `k`"
                    .to_string(),
            ),
        });
    }
    Ok(())
}

fn initial_condition_form_message(dep: &str) -> String {
    format!(
        "initial condition must have the form `{dep}(point) = value` or `{dep}'(point) = value`"
    )
}

fn build_ode(
    equation: Expr,
    explicit_dep: Option<(String, Span)>,
    explicit_indep: Option<(String, Span)>,
    ics: Vec<Expr>,
    span: Span,
) -> ParseResult<Expr> {
    let equation_full_span = equation.span();
    let mut primes = Vec::new();
    let mut no_calls = Vec::new();
    collect_ode_refs(&equation, None, &mut primes, &mut no_calls);

    let dependent = if let Some((dep, _)) = explicit_dep.clone() {
        for prime in &primes {
            if prime.name != dep {
                return Err(Diagnostic {
                    span: prime.span,
                    message: format!(
                        "derivative of `{}` does not match the declared dependent variable `{dep}`",
                        prime.name
                    ),
                    hint: Some(format!(
                        "write the equation using the declared dependent `{dep}`, e.g. `{dep}'`"
                    )),
                });
            }
        }
        if primes.is_empty() {
            return Err(Diagnostic {
                span: equation_full_span,
                message: format!(
                    "`ode(...)` needs a derivative of the dependent function `{dep}`, e.g. `{dep}' = ...`"
                ),
                hint: Some(format!(
                    "write a differential equation such as `ode({dep}' = k*{dep}, {dep}, x)`"
                )),
            });
        }
        dep
    } else {
        let Some(first) = primes.first() else {
            return Err(Diagnostic {
                span: equation_full_span,
                message: "ODE solving needs a derivative of a dependent function, e.g. `y'`; algebraic equations with `==` are not supported yet (use solve(...))"
                    .to_string(),
                hint: Some(
                    "write a differential equation such as `y' == k*y`, or use solve(equation, variable) for algebraic equations"
                        .to_string(),
                ),
            });
        };
        for prime in primes.iter().skip(1) {
            if prime.name != first.name {
                return Err(Diagnostic {
                    span: prime.span,
                    message: "systems of ODEs are not supported; use a single dependent function such as `y`"
                        .to_string(),
                    hint: Some(
                        "enter one ODE at a time with one dependent function".to_string(),
                    ),
                });
            }
        }
        validate_ode_binding(&first.name, first.span, "an ODE dependent variable", "y")?;
        first.name.clone()
    };

    let order = primes.iter().map(|prime| prime.order).max().unwrap_or(0);

    let mut dep_calls = Vec::new();
    let mut all_primes = Vec::new();
    collect_ode_refs(&equation, Some(&dependent), &mut all_primes, &mut dep_calls);

    let mut chosen_indep: Option<(String, Span)> = explicit_indep.clone();
    let mut note_independent = |span: Span, name: &str| -> ParseResult<()> {
        validate_ode_binding(name, span, "an ODE independent variable", "x")?;
        match &chosen_indep {
            Some((existing, _)) if existing != name => {
                if explicit_indep.is_some() {
                    Err(Diagnostic {
                            span,
                            message: format!(
                                "independent variable mismatch: `ode(...)` declares `{existing}` but the equation uses `{name}`"
                            ),
                            hint: Some(format!(
                                "use `{existing}` in the equation or declare `{name}` as the independent variable, e.g. `ode(..., {dependent}, {name})`"
                            )),
                        })
                } else {
                    Err(Diagnostic {
                            span,
                            message: format!(
                                "conflicting independent variables `{existing}` and `{name}`; use one independent variable throughout the ODE"
                            ),
                            hint: Some(format!(
                                "write `{dependent}'({existing})` and `{dependent}({existing})` with the same variable"
                            )),
                        })
                }
            }
            None => {
                chosen_indep = Some((name.to_string(), span));
                Ok(())
            }
            _ => Ok(()),
        }
    };

    for prime in &primes {
        if let Some(arg) = &prime.arg {
            match arg {
                Expr::Ident { name, span } => note_independent(*span, name)?,
                other => {
                    return Err(Diagnostic {
                        span: other.span(),
                        message: format!(
                            "derivative `{dependent}'(...)` in an ODE equation must name the independent variable, e.g. `{dependent}'(x)`"
                        ),
                        hint: Some(format!(
                            "write a variable name in parentheses, or use the default `{dependent}'`"
                        )),
                    });
                }
            }
        }
    }
    for call in &dep_calls {
        if call.args.len() != 1 {
            return Err(Diagnostic {
                span: call.span,
                message: format!(
                    "dependent function `{dependent}` must be applied to the independent variable, e.g. `{dependent}(x)`"
                ),
                hint: Some(format!(
                    "write `{dependent}` or `{dependent}(x)` for the dependent function value"
                )),
            });
        }
        match &call.args[0] {
            Expr::Ident { name, span } => note_independent(*span, name)?,
            _ => {
                let indep_hint = chosen_indep
                    .as_ref()
                    .map(|(name, _)| name.as_str())
                    .unwrap_or("x");
                return Err(Diagnostic {
                    span: call.span,
                    message: format!(
                        "dependent function `{dependent}(...)` in an ODE equation must be applied to the independent variable, e.g. `{dependent}({indep_hint})`"
                    ),
                    hint: Some(
                        "write the independent variable inside the parentheses, e.g. `y(t)`, or omit the parentheses"
                            .to_string(),
                    ),
                });
            }
        }
    }
    let independent = chosen_indep
        .map(|(name, _)| name)
        .unwrap_or_else(|| "x".to_string());
    reject_internal_ode_identifiers(&equation)?;

    let mut conditions = Vec::new();
    for ic in &ics {
        let Expr::Equation { lhs, rhs, span } = ic else {
            unreachable!("initial conditions are parsed as equations");
        };
        let (derivative_order, point) = match &**lhs {
            Expr::Call { name, args, .. } if name == &dependent => {
                if args.len() != 1 {
                    return Err(Diagnostic {
                        span: lhs.span(),
                        message: initial_condition_form_message(&dependent),
                        hint: Some(format!(
                            "write an initial condition such as `{dependent}(0) == 1`"
                        )),
                    });
                }
                (0u32, args[0].clone())
            }
            Expr::Prime {
                name,
                order: ic_order,
                arg,
                ..
            } if name == &dependent => {
                let Some(arg) = arg else {
                    return Err(Diagnostic {
                        span: lhs.span(),
                        message: format!(
                            "initial condition `{dependent}'` must specify a point, e.g. `{dependent}'(0) = value`"
                        ),
                        hint: Some(format!(
                            "write an initial condition such as `{dependent}'(0) == ...`"
                        )),
                    });
                };
                if order == 1 && *ic_order == 1 {
                    return Err(Diagnostic {
                        span: *span,
                        message: format!(
                            "a first-order ODE initial condition must have the form {dependent}(point) = value, not a derivative"
                        ),
                        hint: Some(format!(
                            "write `{dependent}(0) == ...` for a first-order ODE"
                        )),
                    });
                }
                if *ic_order >= order {
                    return Err(Diagnostic {
                        span: *span,
                        message: format!(
                            "initial condition derivative order {ic_order} must be lower than the ODE order {order}"
                        ),
                        hint: Some(if order == 1 {
                            format!(
                                "use `{dependent}(0)` for a first-order ODE initial condition"
                            )
                        } else {
                            format!(
                                "use `{dependent}(0)` or `{dependent}'(0)` for a second-order ODE initial condition"
                            )
                        }),
                    });
                }
                (*ic_order, (**arg).clone())
            }
            _ => {
                return Err(Diagnostic {
                    span: lhs.span(),
                    message: initial_condition_form_message(&dependent),
                    hint: Some(format!(
                        "write an initial condition such as `{dependent}(0) == 1`"
                    )),
                });
            }
        };
        if let Some(kind) = non_scalar_argument_kind(&point) {
            return Err(Diagnostic {
                span: point.span(),
                message: format!("initial-condition point must be a scalar expression, not {kind}"),
                hint: Some("write a point such as `0`, `pi/2`, or a single variable".to_string()),
            });
        }
        if let Some(usage_span) = find_dependent_usage(&point, &dependent) {
            return Err(Diagnostic {
                span: usage_span,
                message: format!(
                    "initial-condition point must not contain the dependent function `{dependent}` or its derivatives"
                ),
                hint: Some(
                    "write the point using numbers and symbolic parameters".to_string(),
                ),
            });
        }
        reject_internal_ode_identifiers(&point)?;
        if let Some(kind) = non_scalar_argument_kind(rhs) {
            return Err(Diagnostic {
                span: rhs.span(),
                message: format!("initial-condition value must be a scalar expression, not {kind}"),
                hint: Some(format!(
                    "write an initial condition value such as `{dependent}(0) == 1`"
                )),
            });
        }
        if let Some(usage_span) = find_dependent_usage(rhs, &dependent) {
            return Err(Diagnostic {
                span: usage_span,
                message: format!(
                    "initial condition value must not contain the dependent function `{dependent}` or its derivatives"
                ),
                hint: Some(format!(
                    "write the initial condition value using numbers and symbolic parameters, e.g. `{dependent}(0) == 1`"
                )),
            });
        }
        reject_internal_ode_identifiers(rhs)?;
        conditions.push(OdeInitialCondition {
            derivative_order,
            point,
            value: (**rhs).clone(),
            span: *span,
        });
    }

    let count = conditions.len();
    if count > 0 {
        if count > order as usize {
            let extra_span = conditions[order as usize].span;
            let message = if order == 1 {
                format!(
                    "too many initial conditions: a first-order ODE expects at most 1 initial condition, found {count}"
                )
            } else {
                format!(
                    "too many initial conditions: a second-order ODE expects 2 initial conditions, found {count}"
                )
            };
            return Err(Diagnostic {
                span: extra_span,
                message,
                hint: Some("remove the extra initial condition".to_string()),
            });
        }
        if count < order as usize {
            let last_span = conditions.last().map(|ic| ic.span).unwrap_or(span);
            let ordinal = if order == 1 { "first" } else { "second" };
            let message = format!(
                "missing initial condition: a {ordinal}-order ODE needs {order} initial conditions, found {count}"
            );
            let hint = if order == 2 {
                format!(
                    "add the missing initial condition, e.g. `{dependent}'(0) == 0` for a second-order ODE"
                )
            } else {
                format!("add the missing initial condition, e.g. `{dependent}(0) == 1`")
            };
            return Err(Diagnostic {
                span: last_span,
                message,
                hint: Some(hint),
            });
        }
        if order == 2
            && count == 2
            && conditions[0].derivative_order == conditions[1].derivative_order
        {
            let derivative_order = conditions[1].derivative_order;
            let label = if derivative_order == 0 {
                dependent.clone()
            } else {
                format!("{dependent}'")
            };
            return Err(Diagnostic {
                span: conditions[1].span,
                message: format!(
                    "initial condition for `{label}` is repeated; a second-order ODE needs both `{dependent}(point)` and `{dependent}'(point)`"
                ),
                hint: Some(format!(
                    "write e.g. `{dependent}(0) == 1, {dependent}'(0) == 0`"
                )),
            });
        }
    }

    Ok(Expr::Ode {
        equation: Box::new(equation),
        dependent,
        independent,
        initial_conditions: conditions,
        order,
        span,
    })
}

fn validate_pde_binding(name: &str, span: Span) -> ParseResult<()> {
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

fn validate_transform_variable(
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

fn reject_internal_pde_identifiers(expr: &Expr) -> ParseResult<()> {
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
enum PdeOccurrenceKind {
    Ident,
    Call,
}

struct PdeOccurrence {
    name: String,
    span: Span,
    kind: PdeOccurrenceKind,
}

fn collect_pde_occurrences(expr: &Expr, occurrences: &mut Vec<PdeOccurrence>) {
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
        Expr::Ode { .. } | Expr::Pde { .. } => {}
        Expr::Transform { expr, .. } => collect_pde_occurrences(expr, occurrences),
    }
}

fn build_pde(equation: Expr, span: Span) -> ParseResult<Expr> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mathlang::ast::{BinaryOp, SumKind, TransformKind, UnaryOp};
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
            "taylor",
            "vector",
            "dot",
            "cross",
            "norm",
            "grad",
            "div",
            "curl",
            "laplacian",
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
            "__localcas_taylor_auto__",
            "__localcas_dot__",
            "__localcas_cross__",
            "__localcas_norm__",
            "__localcas_grad__",
            "__localcas_div__",
            "__localcas_curl__",
            "__localcas_laplacian__",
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

    #[test]
    fn parses_taylor_forms_and_defaults() {
        let Expr::Taylor {
            expr: inner,
            var,
            point,
            order,
            span,
        } = expr("taylor(sin(x))")
        else {
            panic!("expected taylor");
        };
        assert!(
            matches!(*inner, Expr::Call { ref name, ref args, .. } if name == "sin" && args.len() == 1)
        );
        assert_eq!(var, None);
        assert!(point.is_none());
        assert_eq!(order, None);
        assert_eq!(span, Span::new(0, 14));

        let Expr::Taylor {
            expr: inner,
            var,
            point,
            order,
            span,
        } = expr("taylor(ln(x), x=1)")
        else {
            panic!("expected taylor");
        };
        assert!(matches!(*inner, Expr::Call { ref name, .. } if name == "ln"));
        assert_eq!(var.as_deref(), Some("x"));
        assert!(matches!(point.as_deref(), Some(Expr::Number { value, .. }) if value == "1"));
        assert_eq!(order, None);
        assert_eq!(span, Span::new(0, 18));

        let Expr::Taylor {
            expr: inner,
            var,
            point,
            order,
            span,
        } = expr("taylor(exp(x), x=0, 5)")
        else {
            panic!("expected taylor");
        };
        assert!(matches!(*inner, Expr::Call { ref name, .. } if name == "exp"));
        assert_eq!(var.as_deref(), Some("x"));
        assert!(matches!(point.as_deref(), Some(Expr::Number { value, .. }) if value == "0"));
        assert_eq!(order, Some(5));
        assert_eq!(span, Span::new(0, 22));

        let Expr::Taylor {
            expr: inner,
            var,
            point,
            order,
            ..
        } = expr("taylor(sin(phi*x), x=0, 3)")
        else {
            panic!("expected taylor");
        };
        assert!(matches!(*inner, Expr::Call { ref name, ref args, .. }
                if name == "sin"
                    && matches!(args[0], Expr::Binary { op: BinaryOp::Mul, .. })));
        assert_eq!(var.as_deref(), Some("x"));
        assert!(matches!(point.as_deref(), Some(Expr::Number { value, .. }) if value == "0"));
        assert_eq!(order, Some(3));

        // Greek variables normalize, and the expansion point may be any expression.
        let Expr::Taylor {
            expr: inner,
            var,
            order,
            ..
        } = expr("taylor(sin(θ), θ=0, 2)")
        else {
            panic!("expected taylor");
        };
        assert!(matches!(*inner, Expr::Call { ref args, .. }
                if matches!(args[0], Expr::Ident { ref name, .. } if name == "theta")));
        assert_eq!(var.as_deref(), Some("theta"));
        assert_eq!(order, Some(2));

        let Expr::Taylor { point, order, .. } = expr("taylor(sin(x), x=pi/2)") else {
            panic!("expected taylor");
        };
        assert!(matches!(
            point.as_deref(),
            Some(Expr::Binary {
                op: BinaryOp::Div,
                ..
            })
        ));
        assert_eq!(order, None);
    }

    #[test]
    fn taylor_is_whitespace_insensitive_and_composes() {
        let Expr::Taylor {
            expr: inner,
            var,
            point,
            order,
            span,
        } = expr("  taylor ( sin ( x ) , x = 0 , 2 ) ")
        else {
            panic!("expected taylor");
        };
        assert!(matches!(*inner, Expr::Call { ref name, .. } if name == "sin"));
        assert_eq!(var.as_deref(), Some("x"));
        assert!(matches!(point.as_deref(), Some(Expr::Number { value, .. }) if value == "0"));
        assert_eq!(order, Some(2));
        assert_eq!(span, Span::new(2, 34));

        let Expr::Binary {
            op: BinaryOp::Add,
            lhs,
            rhs,
            ..
        } = expr("taylor(sin(x)) + 1")
        else {
            panic!("expected addition");
        };
        assert!(matches!(
            *lhs,
            Expr::Taylor {
                var: None,
                point: None,
                order: None,
                ..
            }
        ));
        assert!(matches!(*rhs, Expr::Number { ref value, .. } if value == "1"));

        let Expr::Binary {
            op: BinaryOp::Mul,
            lhs,
            rhs,
            ..
        } = expr("2*taylor(exp(x), x=0, 2)")
        else {
            panic!("expected multiplication");
        };
        assert!(matches!(*lhs, Expr::Number { ref value, .. } if value == "2"));
        assert!(matches!(
            *rhs,
            Expr::Taylor {
                var: Some(ref var),
                point: Some(_),
                order: Some(2),
                ..
            } if var == "x"
        ));

        let Expr::Binary {
            op: BinaryOp::Pow,
            lhs,
            ..
        } = expr("taylor(sin(x))^2")
        else {
            panic!("expected power");
        };
        assert!(matches!(*lhs, Expr::Taylor { .. }));

        let Expr::Taylor {
            expr: inner,
            var: Some(ref outer_var),
            order: Some(2),
            ..
        } = expr("taylor(sin(taylor(exp(x), x=0, 1)), x=0, 2)")
        else {
            panic!("expected outer taylor");
        };
        assert_eq!(outer_var, "x");
        assert!(matches!(
            *inner,
            Expr::Call { ref args, .. }
                if matches!(args[0], Expr::Taylor { order: Some(1), .. })
        ));

        let Expr::Call { ref args, .. } = expr("sin(taylor(x, x=0, 2))") else {
            panic!("expected sin call");
        };
        assert!(matches!(
            args[0],
            Expr::Taylor {
                var: Some(_),
                order: Some(2),
                ..
            }
        ));
    }

    #[test]
    fn parses_vector_literals_and_their_spans() {
        for input in [
            "[1,2,3]",
            "[x, y, z]",
            "[phi, 0, 1]",
            "[θ, 1]",
            "[x+1, 2x, sin(x)]",
            "  [ 1 , 2 , 3 ]  ",
        ] {
            let parsed = expr(input);
            assert!(parsed.span().start < parsed.span().end, "{input}");
        }
        assert_eq!(expr("[1,2,3]").span(), Span::new(0, 7));
        assert_eq!(expr("  [1, 2, 3]  ").span(), Span::new(2, 11));
        assert_eq!(expr("[θ, 1]").span(), Span::new(0, 7));
    }

    #[test]
    fn vector_literals_reject_malformed_forms_with_positioned_diagnostics() {
        let err = parse("[]").unwrap_err();
        assert_eq!(err.len(), 1);
        assert_eq!(err[0].span, Span::new(1, 2));
        assert_eq!(err[0].message, "vector literal cannot be empty");
        assert_eq!(
            err[0].hint.as_deref(),
            Some("write at least one component, e.g. `[1, 2, 3]`")
        );

        for (input, span, message, hint) in [
            (
                "[1,2,]",
                Span::new(5, 6),
                "expected vector component after `,`, found `]`",
                "remove the trailing comma or add another component",
            ),
            (
                "[1,,2]",
                Span::new(3, 4),
                "expected vector component, found `,`",
                "separate components with a single comma, e.g. `[1, 2, 3]`",
            ),
            (
                "[,1]",
                Span::new(1, 2),
                "expected vector component, found `,`",
                "separate components with a single comma, e.g. `[1, 2, 3]`",
            ),
            (
                "[1 2]",
                Span::new(3, 4),
                "expected `,` or `]` in vector literal, found `2`",
                "separate vector components with commas, e.g. `[1, 2, 3]`",
            ),
            (
                "[1,2",
                Span::new(0, 1),
                "unclosed `[`",
                "add a matching `]`",
            ),
            ("[", Span::new(0, 1), "unclosed `[`", "add a matching `]`"),
            (
                "[1,2,",
                Span::new(0, 1),
                "unclosed `[`",
                "add a matching `]`",
            ),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert_eq!(err[0].span, span, "{input}");
            assert_eq!(err[0].message, message, "{input}");
            assert_eq!(err[0].hint.as_deref(), Some(hint), "{input}");
        }

        // Malformed component expression keeps its positioned diagnostic.
        let err = parse("[1 + , 2]").unwrap_err();
        assert_eq!(err[0].span, Span::new(5, 6));
        assert!(
            err[0].message.contains("expected expression"),
            "{:?}",
            err[0]
        );

        // Unmatched closing bracket is reported as leftover input.
        let err = parse("[1,2]]").unwrap_err();
        assert_eq!(err[0].span, Span::new(5, 6));
        assert!(err[0].message.contains("unexpected"), "{:?}", err[0]);
    }

    #[test]
    fn rejects_nested_vector_literals_with_positioned_diagnostics() {
        for (input, span) in [
            ("[1, [2,3]]", Span::new(4, 9)),
            ("[2*[1,2], 3]", Span::new(1, 8)),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert_eq!(err[0].span, span, "{input}");
            assert!(
                err[0].message.contains("vector") && err[0].message.contains("scalar"),
                "{input}: {:?}",
                err[0].message
            );
            assert!(err[0].hint.is_some(), "{input}");
        }
    }

    #[test]
    fn rejects_unsupported_vector_operators_with_positioned_diagnostics() {
        for (input, span) in [
            ("[1,2,3]^2", Span::new(7, 8)),
            ("(2*[1,2,3])^2", Span::new(11, 12)),
            ("[1,2,3]+1", Span::new(7, 8)),
            ("1+[1,2,3]", Span::new(1, 2)),
            ("[1,2,3]-1", Span::new(7, 8)),
            ("1-[1,2,3]", Span::new(1, 2)),
            ("[1,2,3]+x", Span::new(7, 8)),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert_eq!(err[0].span, span, "{input}");
            assert!(
                err[0].message.contains("vector"),
                "{input}: {:?}",
                err[0].message
            );
            assert!(err[0].hint.is_some(), "{input}");
        }

        // Supported vector combinations stay valid.
        for input in [
            "[1,2,3]+[4,5,6]",
            "2*[1,2,3] + [4,5,6]",
            "[1,2,3]*[1,2,3] + 1",
            "[1,2,3] x [4,5,6] + [1,0,0]",
            "[1,2,3]*2",
        ] {
            assert!(parse(input).is_ok(), "{input}: {:?}", parse(input));
        }
    }

    #[test]
    fn parses_cross_shortcut_and_preserves_ordinary_x() {
        for input in [
            "[1,2,3] x [1,2,3]",
            "[1,2,3]x[1,2,3]",
            "[1,2,3] x [x,y,z]",
            "[x,y,z] x [1,2,3]",
            "[1,2,3] × [1,2,3]",
            "[x, y] x [1, 2]",
            "([1,2,3]) x [4,5,6]",
            "2*[1,2,3] x [1,0,0]",
            "[1,2,3] x [1,2,3] + [1,0,0]",
            "[1,2,3] x [1,2,3] * 2",
        ] {
            assert!(
                parse(input).is_ok(),
                "{input} should parse: {:?}",
                parse(input)
            );
        }
        assert_eq!(expr("[1,2,3] x [1,2,3]").span(), Span::new(0, 17));

        // `x` remains an ordinary variable outside the vector-literal cross pattern.
        assert!(matches!(
            expr("x^2"),
            Expr::Binary {
                op: BinaryOp::Pow,
                ..
            }
        ));
        assert!(matches!(expr("x"), Expr::Ident { ref name, .. } if name == "x"));
        assert!(matches!(
            expr("2x"),
            Expr::Binary {
                op: BinaryOp::ImplicitMul,
                ..
            }
        ));
        assert!(matches!(
            expr("[1,2,3]*x"),
            Expr::Binary {
                op: BinaryOp::Mul,
                ..
            }
        ));
        assert!(matches!(
            expr("2*[1,2,3]"),
            Expr::Binary {
                op: BinaryOp::Mul,
                ..
            }
        ));
        assert_eq!(
            crate::mathlang::sage::expr_to_sage(&expr("[x,y] x [1,2]")),
            "__localcas_cross__(vector([x, y]), vector([1, 2]))"
        );
        assert_eq!(
            crate::mathlang::sage::expr_to_sage(&expr("[1,2,3] × [1,2,3]")),
            "__localcas_cross__(vector([1, 2, 3]), vector([1, 2, 3]))"
        );

        // `x` followed by an identifier, call, or parenthesis is ordinary
        // implicit multiplication, not a rejected cross candidate.
        assert!(matches!(
            expr("[1,2,3] x y"),
            Expr::Binary {
                op: BinaryOp::ImplicitMul,
                ..
            }
        ));
        assert_eq!(
            crate::mathlang::sage::expr_to_sage(&expr("[1,2,3] x y")),
            "vector([1, 2, 3])*x*y"
        );
        assert_eq!(
            crate::mathlang::sage::expr_to_sage(&expr("[1,2,3] x sin(x)")),
            "vector([1, 2, 3])*x*sin(x)"
        );
        assert!(matches!(
            expr("[1,2,3] x(x+1)"),
            Expr::Binary {
                op: BinaryOp::ImplicitMul,
                ..
            }
        ));
        assert!(matches!(
            expr("int [x,y,z] x dx"),
            Expr::Integral { ref var, ref integrand, .. }
                if var == "x"
                    && matches!(**integrand, Expr::Binary {
                        op: BinaryOp::ImplicitMul,
                        ..
                    })
        ));
        assert_eq!(
            crate::mathlang::sage::expr_to_sage(&expr("int [x,y,z] x dx")),
            "integrate(vector([x, y, z])*x, x)"
        );

        // Structural vector-valued tracking: dot products are scalars, while
        // scaled vectors and parenthesized cross products remain vectors.
        assert_eq!(
            crate::mathlang::sage::expr_to_sage(&expr("(2*[1,2,3]) x [4,5,6]")),
            "__localcas_cross__(2*vector([1, 2, 3]), vector([4, 5, 6]))"
        );
        assert_eq!(
            crate::mathlang::sage::expr_to_sage(&expr("([1,2,3] x [4,5,6]) x [7,8,9]")),
            "__localcas_cross__(__localcas_cross__(vector([1, 2, 3]), vector([4, 5, 6])), vector([7, 8, 9]))"
        );
        assert_eq!(
            crate::mathlang::sage::expr_to_sage(&expr("([1,2,3]+[4,5,6]) x [7,8,9]")),
            "__localcas_cross__(vector([1, 2, 3])+vector([4, 5, 6]), vector([7, 8, 9]))"
        );
    }

    #[test]
    fn rejects_cross_shortcut_misuse_and_malformed_vector_calls() {
        for (input, span) in [
            ("2 x [1,2,3]", Span::new(2, 3)),
            ("[1,2,3] x 2", Span::new(8, 9)),
            ("[1,2,3] x -2", Span::new(8, 9)),
            ("[1,2,3] x +2", Span::new(8, 9)),
            ("[1,2,3]*[1,2,3] x [1,0,0]", Span::new(16, 17)),
            ("2 × [1,2,3]", Span::new(2, 4)),
            ("[1,2,3] × 2", Span::new(8, 10)),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert_eq!(err[0].span, span, "{input}");
            assert!(
                err[0].message.contains("cross-product shortcut"),
                "{input}: {:?}",
                err[0].message
            );
            assert!(
                err[0].message.contains("vector"),
                "{input}: {:?}",
                err[0].message
            );
            assert!(
                err[0].message.contains("cross(u, v)"),
                "{input}: {:?}",
                err[0].message
            );
            assert!(err[0].hint.is_some(), "{input}");
        }

        for (input, span, name) in [
            ("dot([1,2,3])", Span::new(11, 12), "dot"),
            ("cross([1,2,3])", Span::new(13, 14), "cross"),
            ("norm()", Span::new(5, 6), "norm"),
            ("grad()", Span::new(5, 6), "grad"),
            ("div()", Span::new(4, 5), "div"),
            ("curl()", Span::new(5, 6), "curl"),
            ("laplacian()", Span::new(10, 11), "laplacian"),
            ("dot([1,2,3], [4,5,6], 7)", Span::new(22, 23), "dot"),
            ("norm([1,2,3], 2)", Span::new(14, 15), "norm"),
            ("grad(x, [x], y)", Span::new(13, 14), "grad"),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert_eq!(err[0].span, span, "{input}");
            assert!(err[0].message.contains(name), "{input}: {:?}", err[0]);
            assert!(err[0].message.contains("argument"), "{input}: {:?}", err[0]);
            assert!(err[0].hint.is_some(), "{input}");
        }
    }

    #[test]
    fn vector_literals_and_cross_have_expected_ast_shape() {
        let Expr::Vector { items, span } = expr("[1, x+1, sin(x)]") else {
            panic!("expected vector literal");
        };
        assert_eq!(span, Span::new(0, 16));
        assert_eq!(items.len(), 3);
        assert!(matches!(items[0], Expr::Number { ref value, .. } if value == "1"));
        assert!(matches!(
            items[1],
            Expr::Binary {
                op: BinaryOp::Add,
                ..
            }
        ));
        assert!(matches!(items[2], Expr::Call { ref name, .. } if name == "sin"));

        let Expr::Binary { op, lhs, rhs, span } = expr("[1,2,3] x [x,y,z]") else {
            panic!("expected cross binary");
        };
        assert_eq!(op, BinaryOp::Cross);
        assert_eq!(span, Span::new(0, 17));
        assert!(matches!(*lhs, Expr::Vector { .. }));
        assert!(matches!(*rhs, Expr::Vector { .. }));

        // Cross is left-associative with other multiplicative operators.
        let Expr::Binary {
            op: BinaryOp::Mul,
            lhs,
            rhs,
            ..
        } = expr("[1,2,3] x [1,2,3] * 2")
        else {
            panic!("expected multiplication");
        };
        assert!(matches!(
            *lhs,
            Expr::Binary {
                op: BinaryOp::Cross,
                ..
            }
        ));
        assert!(matches!(*rhs, Expr::Number { .. }));

        let Expr::Binary {
            op: BinaryOp::Add,
            lhs,
            rhs,
            ..
        } = expr("[x,y,z] x [1,2,3] + [1,0,0]")
        else {
            panic!("expected addition");
        };
        assert!(matches!(
            *lhs,
            Expr::Binary {
                op: BinaryOp::Cross,
                ..
            }
        ));
        assert!(matches!(*rhs, Expr::Vector { .. }));
    }

    #[test]
    fn vector_cross_precedence_and_composition() {
        assert_eq!(
            crate::mathlang::sage::expr_to_sage(&expr("[1,2,3] x [1,2,3] + [1,0,0]")),
            "__localcas_cross__(vector([1, 2, 3]), vector([1, 2, 3]))+vector([1, 0, 0])"
        );
        assert_eq!(
            crate::mathlang::sage::expr_to_sage(&expr("[1,2,3] x [1,2,3] * 2")),
            "__localcas_cross__(vector([1, 2, 3]), vector([1, 2, 3]))*2"
        );
        assert_eq!(
            crate::mathlang::sage::expr_to_sage(&expr("2 * [1,2,3] x [1,0,0]")),
            "__localcas_cross__(2*vector([1, 2, 3]), vector([1, 0, 0]))"
        );
        assert_eq!(
            crate::mathlang::sage::expr_to_sage(&expr("norm([1,2,3] x [4,5,6])")),
            "__localcas_norm__(__localcas_cross__(vector([1, 2, 3]), vector([4, 5, 6])))"
        );
        assert_eq!(
            crate::mathlang::sage::expr_to_sage(&expr("int [1,2,3]*[x,y,z] dx")),
            "integrate(vector([1, 2, 3])*vector([x, y, z]), x)"
        );
        assert_eq!(
            crate::mathlang::sage::expr_to_sage(&expr("dot([x,y,z] x [1,2,3], [1,0,0])")),
            "__localcas_dot__(__localcas_cross__(vector([x, y, z]), vector([1, 2, 3])), vector([1, 0, 0]))"
        );
    }

    #[test]
    fn taylor_rejects_malformed_forms_with_positioned_diagnostics() {
        let err = parse("taylor()").unwrap_err();
        assert_eq!(err.len(), 1);
        assert_eq!(err[0].span, Span::new(7, 8));
        assert!(
            err[0].message.contains("expected expression"),
            "{:?}",
            err[0]
        );

        for (input, span, offending) in [
            ("taylor(sin(x), x=0, -1)", Span::new(20, 21), "-"),
            ("taylor(sin(x), x=0, 2.5)", Span::new(20, 23), "2.5"),
            ("taylor(sin(x), x=0, x)", Span::new(20, 21), "x"),
            ("taylor(sin(x), x=0, 1.0)", Span::new(20, 23), "1.0"),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert_eq!(err[0].span, span, "{input}");
            assert!(
                err[0].message.contains("order") && err[0].message.contains("integer"),
                "{input}: {:?}",
                err[0]
            );
            assert!(err[0].message.contains(offending), "{input}: {:?}", err[0]);
            assert!(err[0].hint.is_some(), "{input}");
        }
        let err = parse("taylor(sin(x), x=0, 4294967296)").unwrap_err();
        assert_eq!(err[0].span, Span::new(20, 30));
        assert!(err[0].message.contains("order"), "{:?}", err[0]);
        assert!(err[0].hint.is_some());

        let err = parse("taylor(sin(x), x=0, )").unwrap_err();
        assert_eq!(err[0].span, Span::new(20, 21));
        assert!(err[0].message.contains("order"), "{:?}", err[0]);
        assert!(err[0].hint.is_some());

        let err = parse("taylor(sin(x), x=0, 3, 4)").unwrap_err();
        assert_eq!(err[0].span, Span::new(21, 22));
        assert!(
            err[0].message.contains("too many arguments"),
            "{:?}",
            err[0]
        );
        assert!(err[0].hint.is_some());

        let err = parse("taylor(sin(x), 0)").unwrap_err();
        assert_eq!(err[0].span, Span::new(15, 16));
        assert!(err[0].message.contains("variable"), "{:?}", err[0]);
        assert!(err[0].hint.as_deref().unwrap_or("").contains("x="));

        let err = parse("taylor(sin(x), =0)").unwrap_err();
        assert_eq!(err[0].span, Span::new(15, 16));
        assert!(err[0].message.contains("variable"), "{:?}", err[0]);
        assert!(err[0].message.contains("before `=`"), "{:?}", err[0]);
        assert!(err[0].hint.is_some());

        let err = parse("taylor(sin(x), )").unwrap_err();
        assert_eq!(err[0].span, Span::new(15, 16));
        assert!(err[0].message.contains("variable"), "{:?}", err[0]);

        let err = parse("taylor(sin(x), x 0)").unwrap_err();
        assert_eq!(err[0].span, Span::new(17, 18));
        assert!(err[0].message.contains('='), "{:?}", err[0]);
        assert!(err[0].hint.as_deref().unwrap_or("").contains("x="));

        let err = parse("taylor(sin(x), x=)").unwrap_err();
        assert_eq!(err[0].span, Span::new(17, 18));
        assert!(err[0].message.contains("point"), "{:?}", err[0]);
        assert!(err[0].hint.is_some());

        let err = parse("taylor(sin(x), x=0=1)").unwrap_err();
        assert_eq!(err[0].span, Span::new(18, 19));
        assert!(err[0].message.contains("`=`"), "{:?}", err[0]);
        assert!(err[0].hint.as_deref().unwrap_or("").contains("taylor"));

        let err = parse("taylor(sin(x) = 0)").unwrap_err();
        assert_eq!(err[0].span, Span::new(14, 15));
        assert!(err[0].message.contains("`=`"), "{:?}", err[0]);
        assert!(err[0].hint.as_deref().unwrap_or("").contains("taylor"));

        for input in [
            "taylor(",
            "taylor(sin(x)",
            "taylor(sin(x), x=0",
            "taylor(sin(x), x=0, 3",
            "taylor(sin(x), x=0, 3,",
        ] {
            let err = parse(input).unwrap_err();
            assert!(!err.is_empty(), "{input} should fail");
        }
        let err = parse("taylor(sin(x), x=0, 3^2)").unwrap_err();
        assert_eq!(err[0].span, Span::new(21, 22));
        assert!(err[0].message.contains("expected `)`"), "{:?}", err[0]);

        let err = parse("taylor(sin(x), x=0, 3,)").unwrap_err();
        assert_eq!(err[0].span, Span::new(21, 22));
        assert!(
            err[0].message.contains("too many arguments"),
            "{:?}",
            err[0]
        );
    }

    #[test]
    fn parses_matrix_literals_and_their_spans() {
        for input in [
            "[[1,2],[3,4]]",
            "[[x, y], [1, phi]]",
            "[[θ, 1], [0, π]]",
            "[[x+1, 2x], [sin(x), 1/2]]",
            "[[1,2]]",
            "[[1],[2],[3]]",
            "  [ [ 1 , 2 ] , [ 3 , 4 ] ]  ",
            "[[-1, +2], [x^2, (y+1)]]",
            "[[a, b], [c, d]]",
        ] {
            let parsed = parse(input).unwrap_or_else(|err| panic!("{input}: {err:?}"));
            let Calculation::Expression(expr) = parsed else {
                panic!("{input}: expected expression");
            };
            let debug = format!("{expr:?}");
            assert!(debug.contains("Matrix"), "{input}: {debug}");
            assert!(expr.span().start < expr.span().end, "{input}");
        }
        assert_eq!(expr("[[1,2],[3,4]]").span(), Span::new(0, 13));
        assert_eq!(expr("  [[1,2],[3,4]]  ").span(), Span::new(2, 15));
        assert_eq!(expr("[[θ, 1], [phi, 2]]").span(), Span::new(0, 19));
        assert_eq!(expr("[[1,2],[3,4]]").span().start, 0);
        assert_eq!(expr("[[1,2],[3,4]]").span().end, 13);
    }

    #[test]
    fn matrix_and_equation_list_have_expected_ast_shape() {
        let input = "[[1, x+1], [sin(x), 2]]";
        let Expr::Matrix { rows, span } = expr(input) else {
            panic!("expected matrix literal");
        };
        assert_eq!(span, Span::new(0, input.len()));
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].len(), 2);
        assert_eq!(rows[1].len(), 2);
        assert!(matches!(rows[0][0], Expr::Number { ref value, .. } if value == "1"));
        assert!(matches!(
            rows[0][1],
            Expr::Binary {
                op: BinaryOp::Add,
                ..
            }
        ));
        assert!(matches!(rows[1][0], Expr::Call { ref name, .. } if name == "sin"));
        assert!(matches!(rows[1][1], Expr::Number { ref value, .. } if value == "2"));
        assert!(!is_vector_valued(&expr(input)));

        let Calculation::Expression(call) = parse("solve([x + y = 3, x - y = 1], [x, y])").unwrap()
        else {
            panic!("expected expression");
        };
        let Expr::Call { name, args, .. } = call else {
            panic!("expected solve call");
        };
        assert_eq!(name, "solve");
        assert_eq!(args.len(), 2);
        let Expr::EquationList { equations, .. } = &args[0] else {
            panic!("expected equation list");
        };
        assert_eq!(equations.len(), 2);
        assert!(equations
            .iter()
            .all(|eq| matches!(eq, Expr::Equation { .. })));
        assert!(matches!(args[1], Expr::Vector { ref items, .. } if items.len() == 2));
        assert!(!is_vector_valued(&args[0]));
    }

    #[test]
    fn matrix_literals_reject_malformed_forms_with_positioned_diagnostics() {
        for (input, span, message, hint) in [
            (
                "[[]]",
                Span::new(2, 3),
                "matrix row cannot be empty",
                "write at least one entry per row, e.g. `[[1, 2], [3, 4]]`",
            ),
            (
                "[[1,2],[3]]",
                Span::new(7, 10),
                "matrix row 2 has 1 entry, but row 1 has 2; all rows must have the same length",
                "write rows with the same number of entries, e.g. `[[1, 2], [3, 4]]`",
            ),
            (
                "[[1,2],[3,4]",
                Span::new(0, 1),
                "unclosed `[`",
                "add a matching `]`",
            ),
            (
                "[[1,2]",
                Span::new(0, 1),
                "unclosed `[`",
                "add a matching `]`",
            ),
            (
                "[[1,2],[3,4",
                Span::new(7, 8),
                "unclosed `[`",
                "add a matching `]`",
            ),
            (
                "[[",
                Span::new(1, 2),
                "unclosed `[`",
                "add a matching `]`",
            ),
            (
                "[[1,2] [3,4]]",
                Span::new(7, 8),
                "expected `,` or `]` in matrix literal, found `[`",
                "separate matrix rows with commas, e.g. `[[1, 2], [3, 4]]`",
            ),
            (
                "[[1,2],]",
                Span::new(7, 8),
                "expected matrix row after `,`, found `]`",
                "remove the trailing comma or add another row",
            ),
            (
                "[[1,2], x]",
                Span::new(8, 9),
                "matrix rows must be bracket-delimited lists such as `[1, 2]`",
                "write each row in brackets separated by commas, e.g. `[[1, 2], [3, 4]]`",
            ),
            (
                "[[1,2],[,]]",
                Span::new(8, 9),
                "expected matrix entry, found `,`",
                "write matrix entries separated by commas, e.g. `[1, 2]`",
            ),
            (
                "[[1,2],[3,,4]]",
                Span::new(10, 11),
                "expected matrix entry, found `,`",
                "write matrix entries separated by commas, e.g. `[1, 2]`",
            ),
            (
                "[[1,2],[3,4,]]",
                Span::new(12, 13),
                "expected matrix entry after `,`, found `]`",
                "remove the trailing comma or add another entry",
            ),
            (
                "[[1 2]]",
                Span::new(4, 5),
                "expected `,` or `]` in matrix row, found `2`",
                "separate matrix entries with commas, e.g. `[1, 2]`",
            ),
            (
                "[[1,2],[3 4]]",
                Span::new(10, 11),
                "expected `,` or `]` in matrix row, found `4`",
                "separate matrix entries with commas, e.g. `[1, 2]`",
            ),
            (
                "[[[1]]]",
                Span::new(2, 5),
                "matrix entries must be scalar expressions; nested vectors and matrices are not supported",
                "use scalar entries such as `[[1, 2], [3, 4]]`",
            ),
            (
                "[[1,2],[3,[4]]]",
                Span::new(10, 13),
                "matrix entries must be scalar expressions; nested vectors and matrices are not supported",
                "use scalar entries such as `[[1, 2], [3, 4]]`",
            ),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert_eq!(err[0].span, span, "{input}");
            assert_eq!(err[0].message, message, "{input}");
            assert_eq!(err[0].hint.as_deref(), Some(hint), "{input}");
        }

        let err = parse("[[1,2],[3,4]]]").unwrap_err();
        assert_eq!(err[0].span, Span::new(13, 14));
        assert!(err[0].message.contains("unexpected"), "{:?}", err[0]);
    }

    #[test]
    fn parses_matrix_composition_and_preserves_vector_shortcuts() {
        for input in [
            "det([[1,2],[3,4]])",
            "det([[1,2],[3,4]]) + 1",
            "2*[[1,2],[3,4]]",
            "[[1,2],[3,4]]*2",
            "x*[[1,2],[3,4]]",
            "[[1,2],[3,4]]*x",
            "[[1,2],[3,4]]*[x,y]",
            "[[1,2],[3,4]]*[[1,2],[3,4]]",
            "[[1,2],[3,4]] + [[1,0],[0,1]]",
            "[[1,2],[3,4]] - [[1,0],[0,1]]",
            "[[1,2],[3,4]] + [1,2]",
            "[1,2] + [[1,2],[3,4]]",
            "[[1,2],[3,4]] - [1,2]",
            "[1,2] - [[1,2],[3,4]]",
            "transpose([[1,2],[3,4]])",
            "inverse([[1,2],[3,4]])",
            "rank([[1,2],[3,4]])",
            "trace([[1,2],[3,4]])",
            "rref([[1,2],[3,4]])",
            "eigenvalues([[2,-1],[-1,2]])",
            "eigenvectors([[2,-1],[-1,2]])",
            "charpoly([[2,-1],[-1,2]])",
            "solve([x+y=3, x-y=1], [x,y])",
            "solve([x+y=3, x-y=1])",
            "solve([x+y=phi, x-y=1], [x, y]) + 1",
        ] {
            assert!(parse(input).is_ok(), "{input}: {:?}", parse(input));
        }

        // Vector literals and the vector cross shortcut remain distinct from matrices.
        assert!(parse("[[1,2],[3,4]] x [1,2]").is_err());
        assert!(matches!(
            expr("[1,2,3] x [4,5,6]"),
            Expr::Binary {
                op: BinaryOp::Cross,
                ..
            }
        ));
    }

    #[test]
    fn parses_solve_system_lists_and_preserves_existing_forms() {
        let Calculation::Expression(call) = parse("solve([x+y=3, x-y=1], [x,y])").unwrap() else {
            panic!("expected expression");
        };
        let Expr::Call { name, args, span } = call else {
            panic!("expected solve call");
        };
        assert_eq!(name, "solve");
        assert_eq!(span, Span::new(0, 28));
        assert_eq!(args.len(), 2);
        let debug = format!("{:?}", args[0]);
        assert!(debug.contains("EquationList"), "{debug}");
        assert_eq!(args[0].span(), Span::new(6, 20));
        assert!(matches!(args[1], Expr::Vector { ref items, .. } if items.len() == 2));

        let Calculation::Expression(call) = parse("solve([x+y=3, x-y=1])").unwrap() else {
            panic!("expected expression");
        };
        let Expr::Call { name, args, .. } = call else {
            panic!("expected solve call");
        };
        assert_eq!(name, "solve");
        assert_eq!(args.len(), 1);
        assert!(format!("{:?}", args[0]).contains("EquationList"));
        assert_eq!(args[0].span(), Span::new(6, 20));

        // Existing forms are unchanged.
        let Calculation::Expression(call) = parse("solve(x^2 - 5x + 6 = 0, x)").unwrap() else {
            panic!("expected expression");
        };
        assert!(matches!(
            call,
            Expr::Call { ref args, .. }
                if args.len() == 2 && matches!(args[0], Expr::Equation { .. })
        ));
        let Calculation::Expression(call) = parse("solve(x^2 = 4)").unwrap() else {
            panic!("expected expression");
        };
        assert!(matches!(
            call,
            Expr::Call { ref args, .. }
                if args.len() == 1 && matches!(args[0], Expr::Equation { .. })
        ));
    }

    #[test]
    fn solve_system_rejects_malformed_equation_lists_with_positioned_diagnostics() {
        for (input, span, message, hint) in [
            (
                "solve([], x)",
                Span::new(7, 8),
                "solve(...) equation list cannot be empty",
                "list at least one equation, e.g. solve([x + y = 3, x - y = 1], [x, y])",
            ),
            (
                "solve([x+y=3,], [x,y])",
                Span::new(13, 14),
                "expected equation after `,`, found `]`",
                "remove the trailing comma or add another equation",
            ),
            (
                "solve([x+y, x-y], [x,y])",
                Span::new(7, 10),
                "solve(...) equation list entries must be equations with `=`",
                "write each system equation with `=`, e.g. solve([x + y = 3, x - y = 1], [x, y])",
            ),
            (
                "solve([[1,2],[3,4]], [x,y])",
                Span::new(7, 12),
                "solve(...) equation list entries must be equations, not vectors or matrices",
                "write each system equation with `=`, e.g. solve([x + y = 3, x - y = 1], [x, y])",
            ),
            (
                "solve([,x], [x])",
                Span::new(7, 8),
                "expected equation, found `,`",
                "write each system equation with `=`, e.g. solve([x + y = 3, x - y = 1], [x, y])",
            ),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert_eq!(err[0].span, span, "{input}");
            assert_eq!(err[0].message, message, "{input}");
            assert_eq!(err[0].hint.as_deref(), Some(hint), "{input}");
        }

        let err = parse("solve([x+y=3, x-y=1], [x,y]").unwrap_err();
        assert!(err[0].message.contains("unclosed `(`"), "{:?}", err[0]);
        assert!(parse("solve([x+y=3, x-y=1], [x,y])").is_ok());
        assert!(parse("solve(x+y=3, x)").is_ok());
    }

    #[test]
    fn solve_single_equation_rejects_variable_lists_with_positioned_diagnostics() {
        let hint = "write solve(x + y = 3, x) or solve([x + y = 3], [x, y])";
        for (input, span, message) in [
            (
                "solve(x+y=3, [x,y])",
                Span::new(13, 18),
                "solve(equation, variable) expects a single variable for one equation; use solve([equations], [variables]) for a system",
            ),
            (
                "solve(x+y=3, [[x,y]])",
                Span::new(13, 20),
                "solve(equation, variable) expects a single variable, not a matrix",
            ),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert_eq!(err[0].span, span, "{input}");
            assert_eq!(err[0].message, message, "{input}");
            assert_eq!(err[0].hint.as_deref(), Some(hint), "{input}");
        }
        // Equation-list systems and single-variable equations remain valid.
        assert!(parse("solve([x+y=3], [x,y])").is_ok());
        assert!(parse("solve(x+y=3, x)").is_ok());
    }

    #[test]
    fn matrix_commands_report_arity_diagnostics() {
        for (name, signature) in [
            ("det", "det(M)"),
            ("transpose", "transpose(M)"),
            ("inverse", "inverse(M)"),
            ("rank", "rank(M)"),
            ("trace", "trace(M)"),
            ("rref", "rref(M)"),
            ("eigenvalues", "eigenvalues(M)"),
            ("eigenvectors", "eigenvectors(M)"),
            ("charpoly", "charpoly(M)"),
        ] {
            let expected_hint = format!("write `{signature}`");

            let empty = format!("{name}()");
            let err = parse(&empty).unwrap_err();
            assert_eq!(err.len(), 1, "{empty}");
            assert_eq!(err[0].span, Span::new(name.len() + 1, name.len() + 2));
            assert_eq!(
                err[0].message,
                format!("`{name}` expects 1 argument, found 0")
            );
            assert_eq!(err[0].hint.as_deref(), Some(expected_hint.as_str()));

            let extra = format!("{name}(1, 2)");
            let err = parse(&extra).unwrap_err();
            assert_eq!(err.len(), 1, "{extra}");
            assert_eq!(err[0].span, Span::new(name.len() + 4, name.len() + 5));
            assert_eq!(
                err[0].message,
                format!("too many arguments to `{name}`: expects 1 argument, found 2")
            );
            assert_eq!(err[0].hint.as_deref(), Some(expected_hint.as_str()));
        }
    }

    #[test]
    fn assigned_matrix_arithmetic_with_vectors_parses_for_worker_validation() {
        for input in [
            "M + [1,2]",
            "M - [1,2]",
            "2*M + [1,2]",
            "2*M - [1,2]",
            "(M) - [1,2]",
            "M + [x,y]",
        ] {
            assert!(parse(input).is_ok(), "{input}: {:?}", parse(input));
        }
        assert_eq!(
            crate::mathlang::sage::expr_to_sage(&expr("M + [1,2]")),
            "M+vector([1, 2])"
        );
        assert_eq!(
            crate::mathlang::sage::expr_to_sage(&expr("2*M + [1,2]")),
            "2*M+vector([1, 2])"
        );
        assert_eq!(
            crate::mathlang::sage::expr_to_sage(&expr("(M) - [1,2]")),
            "M-vector([1, 2])"
        );

        // Clearly syntactic vector/scalar mismatches keep their parser errors.
        for (input, span, message) in [
            (
                "[1,2,3]+1",
                Span::new(7, 8),
                "cannot add a vector and a scalar",
            ),
            (
                "1+[1,2,3]",
                Span::new(1, 2),
                "cannot add a vector and a scalar",
            ),
            (
                "[1,2,3]-1",
                Span::new(7, 8),
                "cannot subtract a scalar from a vector",
            ),
            (
                "1-[1,2,3]",
                Span::new(1, 2),
                "cannot subtract a vector from a scalar",
            ),
            (
                "[1,2,3]+x",
                Span::new(7, 8),
                "cannot add a vector and a scalar",
            ),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert_eq!(err[0].span, span, "{input}");
            assert_eq!(err[0].message, message, "{input}");
        }
    }

    #[test]
    fn matrix_valued_calls_are_rejected_as_matrix_and_vector_entries() {
        for (input, span, message, hint) in [
            (
                "[[transpose([[1,0],[0,1]]), 0]]",
                Span::new(2, 26),
                "matrix entries must be scalar expressions; nested vectors and matrices are not supported",
                "use scalar entries such as `[[1, 2], [3, 4]]`",
            ),
            (
                "[inverse([[1,0],[0,1]])]",
                Span::new(1, 23),
                "vector components must be scalar expressions; nested vectors and matrices are not supported",
                "use scalar components, e.g. `[1, 2, 3]`",
            ),
            (
                "[[rref([[1,2],[3,4]]), 0]]",
                Span::new(2, 21),
                "matrix entries must be scalar expressions; nested vectors and matrices are not supported",
                "use scalar entries such as `[[1, 2], [3, 4]]`",
            ),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert_eq!(err[0].span, span, "{input}");
            assert_eq!(err[0].message, message, "{input}");
            assert_eq!(err[0].hint.as_deref(), Some(hint), "{input}");
        }
        // Scalar-valued commands remain valid entries.
        assert!(parse("[[det([[1,2],[3,4]]), rank([[1,2],[3,4]])]]").is_ok());
    }

    #[test]
    fn reserved_names_cannot_be_assignment_targets() {
        for name in [
            "matrix",
            "det",
            "transpose",
            "SR",
            "vector",
            "solve",
            "pi",
            "N",
            "__builtins__",
            "__localcas_det__",
        ] {
            let input = format!("{name} = 5");
            let err = parse(&input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert_eq!(err[0].span, Span::new(0, name.len()), "{input}");
            assert!(
                err[0].message.contains("built-in or reserved")
                    && err[0].message.contains("assignment"),
                "{input}: {:?}",
                err[0].message
            );
            assert!(err[0].hint.is_some(), "{input}");
        }

        for input in [
            "M = [[1,2],[3,4]]",
            "vars = [x,y]",
            "v = [1,2,3]",
            "a = 5",
            "phi = const",
        ] {
            assert!(parse(input).is_ok(), "{input}: {:?}", parse(input));
        }
    }

    #[test]
    fn parses_imaginary_unit_expressions_implicit_mul_and_helpers() {
        assert_eq!(
            expr("i"),
            Expr::Ident {
                name: "i".into(),
                span: Span::new(0, 1),
            }
        );
        assert_eq!(
            expr("I"),
            Expr::Ident {
                name: "I".into(),
                span: Span::new(0, 1),
            }
        );
        assert_eq!(
            expr("2i"),
            Expr::Binary {
                op: BinaryOp::ImplicitMul,
                lhs: Box::new(Expr::Number {
                    value: "2".into(),
                    span: Span::new(0, 1),
                }),
                rhs: Box::new(Expr::Ident {
                    name: "i".into(),
                    span: Span::new(1, 2),
                }),
                span: Span::new(0, 2),
            }
        );
        assert!(matches!(
            expr("i theta"),
            Expr::Binary {
                op: BinaryOp::ImplicitMul,
                lhs,
                rhs,
                ..
            } if matches!(*lhs, Expr::Ident { ref name, .. } if name == "i")
                && matches!(*rhs, Expr::Ident { ref name, .. } if name == "theta")
        ));
        assert!(matches!(
            expr("i θ"),
            Expr::Binary {
                op: BinaryOp::ImplicitMul,
                lhs,
                rhs,
                span,
            } if matches!(*lhs, Expr::Ident { ref name, .. } if name == "i")
                && matches!(*rhs, Expr::Ident { ref name, .. } if name == "theta")
                && span == Span::new(0, 4)
        ));
        assert!(matches!(
            expr("i^2"),
            Expr::Binary {
                op: BinaryOp::Pow,
                lhs,
                ..
            } if matches!(*lhs, Expr::Ident { ref name, .. } if name == "i")
        ));

        let Expr::Binary {
            op: BinaryOp::Mul,
            lhs,
            rhs,
            span,
        } = expr("(1 + 2i) * (3 - i)")
        else {
            panic!("expected multiplication");
        };
        assert_eq!(span, Span::new(0, 18));
        assert!(matches!(
            *lhs,
            Expr::Binary {
                op: BinaryOp::Add,
                ..
            }
        ));
        assert!(matches!(
            *rhs,
            Expr::Binary {
                op: BinaryOp::Sub,
                ..
            }
        ));

        assert!(matches!(
            expr("abs(3 + 4i)"),
            Expr::Call { name, args, .. }
                if name == "abs"
                    && args.len() == 1
                    && matches!(args[0], Expr::Binary { op: BinaryOp::Add, .. })
        ));
        assert!(matches!(
            expr("exp(i*pi)"),
            Expr::Call { name, args, .. }
                if name == "exp"
                    && args.len() == 1
                    && matches!(args[0], Expr::Binary { op: BinaryOp::Mul, .. })
        ));
        assert!(matches!(
            expr("exp(i π)"),
            Expr::Call { name, args, .. }
                if name == "exp"
                    && args.len() == 1
                    && matches!(args[0], Expr::Binary { op: BinaryOp::ImplicitMul, .. })
        ));

        for (input, expected) in [
            ("arg(i)", "arg"),
            ("conjugate(3 + 4i)", "conjugate"),
            ("conj(3 + 4i)", "conj"),
            ("re(2 + 3i)", "re"),
            ("real_part(z)", "real_part"),
            ("im(3 + 4i)", "im"),
            ("imag_part(x)", "imag_part"),
        ] {
            assert!(
                matches!(
                    expr(input),
                    Expr::Call { ref name, ref args, .. }
                        if name == expected && args.len() == 1
                ),
                "{input} should parse as unary `{expected}`"
            );
        }

        for input in ["polar(2, pi/3)", "rect(2, pi/3)"] {
            let name = input.split('(').next().unwrap();
            assert!(
                matches!(
                    expr(input),
                    Expr::Call { name: ref parsed, ref args, .. }
                        if parsed == name && args.len() == 2
                ),
                "{input} should parse as binary `{name}`"
            );
        }
        assert!(matches!(
            expr("  polar ( 2 , pi / 3 )  "),
            Expr::Call { ref name, ref args, span }
                if name == "polar"
                    && args.len() == 2
                    && span == Span::new(2, 22)
        ));
        assert!(matches!(
            expr("conjugate(polar(2, theta))"),
            Expr::Call { ref name, ref args, .. }
                if name == "conjugate"
                    && matches!(args[0], Expr::Call { ref name, .. } if name == "polar")
        ));
        assert!(matches!(
            expr("int x i dx"),
            Expr::Integral { ref var, .. } if var == "x"
        ));
    }

    #[test]
    fn imaginary_unit_followed_by_parentheses_is_implicit_multiplication() {
        let Expr::Binary {
            op: BinaryOp::ImplicitMul,
            lhs,
            rhs,
            span,
        } = expr("i(theta)")
        else {
            panic!("expected implicit multiplication for `i(theta)`");
        };
        assert!(matches!(*lhs, Expr::Ident { ref name, .. } if name == "i"));
        assert!(matches!(*rhs, Expr::Ident { ref name, .. } if name == "theta"));
        assert_eq!(span, Span::new(0, 8));

        let Expr::Binary {
            op: BinaryOp::ImplicitMul,
            lhs,
            rhs,
            span,
        } = expr("I(2)")
        else {
            panic!("expected implicit multiplication for `I(2)`");
        };
        assert!(matches!(*lhs, Expr::Ident { ref name, .. } if name == "I"));
        assert!(matches!(
            *rhs,
            Expr::Number { ref value, .. } if value == "2"
        ));
        assert_eq!(span, Span::new(0, 4));

        assert!(matches!(
            expr("i(x+1)"),
            Expr::Binary {
                op: BinaryOp::ImplicitMul,
                lhs,
                rhs,
                ..
            } if matches!(*lhs, Expr::Ident { ref name, .. } if name == "i")
                && matches!(*rhs, Expr::Binary { op: BinaryOp::Add, .. })
        ));

        assert!(matches!(
            expr("exp(i(omega*t))"),
            Expr::Call { ref name, ref args, .. }
                if name == "exp"
                    && args.len() == 1
                    && matches!(
                        &args[0],
                        Expr::Binary {
                            op: BinaryOp::ImplicitMul,
                            lhs,
                            rhs,
                            ..
                        } if matches!(&**lhs, Expr::Ident { ref name, .. } if name == "i")
                            && matches!(&**rhs, Expr::Binary { op: BinaryOp::Mul, .. })
                    )
        ));

        assert!(matches!(
            expr("2i(theta)"),
            Expr::Binary {
                op: BinaryOp::ImplicitMul,
                lhs,
                rhs,
                ..
            } if matches!(*lhs, Expr::Binary { op: BinaryOp::ImplicitMul, .. })
                && matches!(*rhs, Expr::Ident { ref name, .. } if name == "theta")
        ));
    }

    #[test]
    fn ordinary_j_stays_a_variable_and_raw_sage_remains_unchanged() {
        assert!(matches!(
            expr("j^2"),
            Expr::Binary {
                op: BinaryOp::Pow,
                lhs,
                ..
            } if matches!(*lhs, Expr::Ident { ref name, .. } if name == "j")
        ));
        assert!(matches!(
            expr("2j"),
            Expr::Binary {
                op: BinaryOp::ImplicitMul,
                ..
            }
        ));
        assert!(matches!(
            parse("j = 5").unwrap(),
            Calculation::Assignment { name, .. } if name == "j"
        ));
        assert!(matches!(
            parse("j = const").unwrap(),
            Calculation::ConstantDeclaration { name, .. } if name == "j"
        ));
        assert!(parse("j(x) = 5").is_err());
        assert!(matches!(
            parse("sage: var('i')").unwrap(),
            Calculation::RawSage { code, .. } if code == "var('i')"
        ));
        assert!(matches!(
            parse("sage: i**2").unwrap(),
            Calculation::RawSage { code, .. } if code == "i**2"
        ));
    }

    #[test]
    fn rejects_imaginary_unit_assignments_and_constants_with_positioned_diagnostics() {
        for (input, span, name) in [
            ("i = 5", Span::new(0, 1), "i"),
            ("I = 5", Span::new(0, 1), "I"),
            ("i=5", Span::new(0, 1), "i"),
            ("  I = 5", Span::new(2, 3), "I"),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert_eq!(err[0].span, span, "{input}");
            assert!(
                err[0].message.contains("imaginary unit"),
                "{input}: {:?}",
                err[0].message
            );
            assert!(
                err[0].message.contains("assignment target"),
                "{input}: {:?}",
                err[0].message
            );
            assert!(
                err[0].message.contains(name),
                "{input}: {:?}",
                err[0].message
            );
            let hint = err[0].hint.as_deref().unwrap_or("");
            assert!(hint.contains("`j`"), "{input}: hint {hint:?}");
            assert!(
                hint.contains(&format!("sage: var('{name}')")),
                "{input}: hint {hint:?}"
            );
        }

        for (input, name) in [("i = const", "i"), ("I = const", "I")] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert_eq!(err[0].span, Span::new(0, input.len()), "{input}");
            assert!(
                err[0].message.contains("imaginary unit"),
                "{input}: {:?}",
                err[0].message
            );
            assert!(
                err[0].message.contains("constant"),
                "{input}: {:?}",
                err[0].message
            );
            assert!(
                err[0].message.contains(name),
                "{input}: {:?}",
                err[0].message
            );
            let hint = err[0].hint.as_deref().unwrap_or("");
            assert!(hint.contains("`phi`"), "{input}: hint {hint:?}");
            assert!(
                hint.contains(&format!("sage: var('{name}')")),
                "{input}: hint {hint:?}"
            );
        }

        // Reserving the imaginary unit must not make ordinary names reserved.
        assert!(parse("j = const").is_ok());
        assert!(parse("j = 5").is_ok());
    }

    #[test]
    fn rejects_imaginary_unit_binding_positions_with_positioned_diagnostics() {
        for (input, span, role, name) in [
            ("int x di", Span::new(6, 8), "integration variable", "i"),
            (
                "int 0..1 x di",
                Span::new(11, 13),
                "integration variable",
                "i",
            ),
            (
                "int x dx, i=0..1",
                Span::new(10, 11),
                "integration variable",
                "i",
            ),
            ("d/di x", Span::new(2, 4), "derivative variable", "i"),
            ("d/dI x", Span::new(2, 4), "derivative variable", "I"),
            ("lim i->0 x", Span::new(4, 5), "limit variable", "i"),
            ("lim I->0 x", Span::new(4, 5), "limit variable", "I"),
            (
                "sum 1/n, i=1..2",
                Span::new(9, 10),
                "summation variable",
                "i",
            ),
            ("prod n, i=1..2", Span::new(8, 9), "product variable", "i"),
            (
                "taylor(sin(x), i=0)",
                Span::new(15, 16),
                "taylor expansion variable",
                "i",
            ),
            (
                "plot(sin(x), i=0..1)",
                Span::new(13, 14),
                "plot variable",
                "i",
            ),
            ("solve(x = 1, i)", Span::new(13, 14), "solve variable", "i"),
            (
                "solve([x + y = 3], [x, i])",
                Span::new(23, 24),
                "solve variable",
                "i",
            ),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert_eq!(err[0].span, span, "{input}");
            assert!(
                err[0].message.contains("imaginary unit"),
                "{input}: {:?}",
                err[0].message
            );
            assert!(
                err[0].message.contains(role),
                "{input}: {:?}",
                err[0].message
            );
            assert!(
                err[0].message.contains(name),
                "{input}: {:?}",
                err[0].message
            );
            let hint = err[0].hint.as_deref().unwrap_or("");
            assert!(hint.contains("`j`"), "{input}: hint {hint:?}");
            assert!(
                hint.contains(&format!("sage: var('{name}')")),
                "{input}: hint {hint:?}"
            );
        }
    }

    #[test]
    fn phasor_helpers_reject_non_scalar_literal_arguments() {
        for (input, span, name, position, kind) in [
            (
                "polar([1,2], pi/3)",
                Span::new(6, 11),
                "polar",
                1,
                "a vector",
            ),
            ("polar(2, [1,2])", Span::new(9, 14), "polar", 2, "a vector"),
            (
                "polar([[1,2],[3,4]], 1)",
                Span::new(6, 19),
                "polar",
                1,
                "a matrix",
            ),
            (
                "polar(2*[1,2], pi/3)",
                Span::new(6, 13),
                "polar",
                1,
                "a vector",
            ),
            ("rect([1,2], pi/3)", Span::new(5, 10), "rect", 1, "a vector"),
            ("rect(2, [1,2])", Span::new(8, 13), "rect", 2, "a vector"),
            (
                "rect(2, [[1,2],[3,4]])",
                Span::new(8, 21),
                "rect",
                2,
                "a matrix",
            ),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert_eq!(err[0].span, span, "{input}");
            assert_eq!(
                err[0].message,
                format!("`{name}` expects scalar arguments, but argument {position} is {kind}"),
                "{input}"
            );
            assert_eq!(
                err[0].hint.as_deref(),
                Some(format!("write `{name}(r, theta)` with scalar arguments").as_str()),
                "{input}"
            );
        }

        for input in [
            "polar(2, pi/3)",
            "rect(2, pi/3)",
            "polar(r, theta)",
            "rect(phi + 1, theta)",
        ] {
            assert!(parse(input).is_ok(), "{input}: {:?}", parse(input));
        }
    }

    #[test]
    fn complex_helpers_enforce_arity_and_malformed_forms() {
        for (input, span, message, hint) in [
            (
                "polar(2)",
                Span::new(7, 8),
                "`polar` expects 2 arguments, found 1",
                "write `polar(r, theta)`",
            ),
            (
                "polar()",
                Span::new(6, 7),
                "`polar` expects 2 arguments, found 0",
                "write `polar(r, theta)`",
            ),
            (
                "polar(1, 2, 3)",
                Span::new(12, 13),
                "too many arguments to `polar`: expects 2 arguments, found 3",
                "write `polar(r, theta)`",
            ),
            (
                "rect()",
                Span::new(5, 6),
                "`rect` expects 2 arguments, found 0",
                "write `rect(r, theta)`",
            ),
            (
                "rect(2)",
                Span::new(6, 7),
                "`rect` expects 2 arguments, found 1",
                "write `rect(r, theta)`",
            ),
            (
                "rect(1, 2, 3)",
                Span::new(11, 12),
                "too many arguments to `rect`: expects 2 arguments, found 3",
                "write `rect(r, theta)`",
            ),
            (
                "conjugate()",
                Span::new(10, 11),
                "`conjugate` expects 1 argument, found 0",
                "write `conjugate(z)`",
            ),
            (
                "conjugate(1, 2)",
                Span::new(13, 14),
                "too many arguments to `conjugate`: expects 1 argument, found 2",
                "write `conjugate(z)`",
            ),
            (
                "conj()",
                Span::new(5, 6),
                "`conj` expects 1 argument, found 0",
                "write `conj(z)`",
            ),
            (
                "re()",
                Span::new(3, 4),
                "`re` expects 1 argument, found 0",
                "write `re(z)`",
            ),
            (
                "im()",
                Span::new(3, 4),
                "`im` expects 1 argument, found 0",
                "write `im(z)`",
            ),
            (
                "conj(1, 2)",
                Span::new(8, 9),
                "too many arguments to `conj`: expects 1 argument, found 2",
                "write `conj(z)`",
            ),
            (
                "re(1, 2)",
                Span::new(6, 7),
                "too many arguments to `re`: expects 1 argument, found 2",
                "write `re(z)`",
            ),
            (
                "im(1, 2)",
                Span::new(6, 7),
                "too many arguments to `im`: expects 1 argument, found 2",
                "write `im(z)`",
            ),
            (
                "real_part(1, 2)",
                Span::new(13, 14),
                "too many arguments to `real_part`: expects 1 argument, found 2",
                "write `real_part(z)`",
            ),
            (
                "imag_part(1, 2)",
                Span::new(13, 14),
                "too many arguments to `imag_part`: expects 1 argument, found 2",
                "write `imag_part(z)`",
            ),
            (
                "imag_part()",
                Span::new(10, 11),
                "`imag_part` expects 1 argument, found 0",
                "write `imag_part(z)`",
            ),
            (
                "arg()",
                Span::new(4, 5),
                "`arg` expects 1 argument, found 0",
                "write `arg(z)`",
            ),
            (
                "arg(1, 2)",
                Span::new(7, 8),
                "too many arguments to `arg`: expects 1 argument, found 2",
                "write `arg(z)`",
            ),
            (
                "abs()",
                Span::new(4, 5),
                "`abs` expects 1 argument, found 0",
                "write `abs(x)`",
            ),
            (
                "abs(1, 2)",
                Span::new(7, 8),
                "too many arguments to `abs`: expects 1 argument, found 2",
                "write `abs(x)`",
            ),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert_eq!(err[0].span, span, "{input}");
            assert_eq!(err[0].message, message, "{input}");
            assert_eq!(err[0].hint.as_deref(), Some(hint), "{input}");
        }

        let err = parse("polar(2,)").unwrap_err();
        assert_eq!(err[0].span, Span::new(8, 9));
        assert!(
            err[0].message.contains("expected expression"),
            "{:?}",
            err[0]
        );
        let err = parse("conjugate(, 1)").unwrap_err();
        assert_eq!(err[0].span, Span::new(10, 11));
        assert!(
            err[0].message.contains("expected expression"),
            "{:?}",
            err[0]
        );
    }

    #[test]
    fn parses_numerical_integration_root_finding_and_nsolve_forms() {
        let input = "nint(sin(x), x=0..pi)";
        let Expr::NInt {
            expr: integrand,
            var,
            lower,
            upper,
            span,
        } = expr(input)
        else {
            panic!("expected nint");
        };
        assert!(matches!(
            *integrand,
            Expr::Call { ref name, ref args, .. }
                if name == "sin"
                    && args.len() == 1
                    && matches!(args[0], Expr::Ident { ref name, .. } if name == "x")
        ));
        assert_eq!(var, "x");
        assert!(matches!(*lower, Expr::Number { ref value, .. } if value == "0"));
        assert!(matches!(*upper, Expr::Ident { ref name, .. } if name == "pi"));
        assert_eq!(span, Span::new(0, input.len()));

        let input = "nint(exp(-x^2), x=-inf..inf)";
        let Expr::NInt {
            expr: integrand,
            var,
            lower,
            upper,
            span,
        } = expr(input)
        else {
            panic!("expected nint");
        };
        assert!(matches!(
            *integrand,
            Expr::Call { ref name, ref args, .. }
                if name == "exp"
                    && matches!(
                        args[0],
                        Expr::Unary {
                            op: UnaryOp::Neg,
                            ..
                        }
                    )
        ));
        assert_eq!(var, "x");
        assert!(matches!(
            *lower,
            Expr::Unary {
                op: UnaryOp::Neg,
                ref expr,
                ..
            } if matches!(&**expr, Expr::Ident { ref name, .. } if name == "inf")
        ));
        assert!(matches!(*upper, Expr::Ident { ref name, .. } if name == "inf"));
        assert_eq!(span, Span::new(0, input.len()));

        let input = "find_root(cos(x) = x, x=0..1)";
        let Expr::FindRoot {
            expr: inner,
            var,
            lower,
            upper,
            span,
        } = expr(input)
        else {
            panic!("expected find_root");
        };
        assert!(matches!(
            *inner,
            Expr::Equation { ref lhs, ref rhs, .. }
                if matches!(&**lhs, Expr::Call { ref name, .. } if name == "cos")
                    && matches!(&**rhs, Expr::Ident { ref name, .. } if name == "x")
        ));
        assert_eq!(var, "x");
        assert!(matches!(*lower, Expr::Number { ref value, .. } if value == "0"));
        assert!(matches!(*upper, Expr::Number { ref value, .. } if value == "1"));
        assert_eq!(span, Span::new(0, input.len()));

        let input = "find_root(x^2 - 4, x=0..3)";
        let Expr::FindRoot {
            expr: inner,
            var,
            lower,
            upper,
            span,
        } = expr(input)
        else {
            panic!("expected find_root");
        };
        assert!(matches!(
            *inner,
            Expr::Binary {
                op: BinaryOp::Sub,
                ..
            }
        ));
        assert_eq!(var, "x");
        assert!(matches!(*lower, Expr::Number { ref value, .. } if value == "0"));
        assert!(matches!(*upper, Expr::Number { ref value, .. } if value == "3"));
        assert_eq!(span, Span::new(0, input.len()));

        let input = "nsolve(cos(x) = x, x=0.7)";
        let Expr::NSolve {
            equation,
            var,
            guess,
            span,
        } = expr(input)
        else {
            panic!("expected nsolve");
        };
        assert!(matches!(
            *equation,
            Expr::Equation { ref lhs, ref rhs, .. }
                if matches!(&**lhs, Expr::Call { ref name, .. } if name == "cos")
                    && matches!(&**rhs, Expr::Ident { ref name, .. } if name == "x")
        ));
        assert_eq!(var, "x");
        assert!(matches!(*guess, Expr::Number { ref value, .. } if value == "0.7"));
        assert_eq!(span, Span::new(0, input.len()));

        let Expr::NSolve {
            equation,
            var,
            guess,
            ..
        } = expr("nsolve(x^2 = 4, x=2)")
        else {
            panic!("expected nsolve");
        };
        assert!(matches!(
            *equation,
            Expr::Equation { ref lhs, .. }
                if matches!(&**lhs, Expr::Binary { op: BinaryOp::Pow, .. })
        ));
        assert_eq!(var, "x");
        assert!(matches!(*guess, Expr::Number { ref value, .. } if value == "2"));
    }

    #[test]
    fn numerical_methods_are_whitespace_insensitive_and_compose() {
        let input = "  nint ( sin ( x ) , x = 0 .. pi ) ";
        let Expr::NInt {
            var,
            lower,
            upper,
            span,
            ..
        } = expr(input)
        else {
            panic!("expected nint");
        };
        assert_eq!(var, "x");
        assert!(matches!(*lower, Expr::Number { ref value, .. } if value == "0"));
        assert!(matches!(*upper, Expr::Ident { ref name, .. } if name == "pi"));
        assert_eq!(span, Span::new(2, input.trim_end().len()));

        let Expr::Binary {
            op: BinaryOp::Add,
            lhs,
            rhs,
            ..
        } = expr("1 + nint(sin(x), x=0..pi)")
        else {
            panic!("expected addition");
        };
        assert!(matches!(*lhs, Expr::Number { ref value, .. } if value == "1"));
        assert!(matches!(*rhs, Expr::NInt { .. }));

        let Expr::Binary {
            op: BinaryOp::Mul,
            lhs,
            rhs,
            ..
        } = expr("2 * nint(sin(x), x=0..pi)")
        else {
            panic!("expected multiplication");
        };
        assert!(matches!(*lhs, Expr::Number { ref value, .. } if value == "2"));
        assert!(matches!(*rhs, Expr::NInt { .. }));

        let Expr::Binary {
            op: BinaryOp::Pow,
            lhs,
            ..
        } = expr("nint(sin(x), x=0..pi)^2")
        else {
            panic!("expected power");
        };
        assert!(matches!(*lhs, Expr::NInt { .. }));

        let Expr::Binary {
            op: BinaryOp::Add,
            lhs,
            rhs,
            ..
        } = expr("nsolve(cos(x) = x, x=0.7) + 0")
        else {
            panic!("expected addition");
        };
        assert!(matches!(*lhs, Expr::NSolve { .. }));
        assert!(matches!(*rhs, Expr::Number { ref value, .. } if value == "0"));

        let Expr::Binary {
            op: BinaryOp::Add,
            lhs,
            rhs,
            ..
        } = expr("find_root(x^2 - 4, x=0..3) + nsolve(cos(x) = x, x=0.7)")
        else {
            panic!("expected addition");
        };
        assert!(matches!(*lhs, Expr::FindRoot { .. }));
        assert!(matches!(*rhs, Expr::NSolve { .. }));

        // Greek names normalize in bindings and bounds.
        let Expr::NInt {
            expr: integrand,
            var,
            upper,
            ..
        } = expr("nint(sin(θ), θ=0..π)")
        else {
            panic!("expected nint");
        };
        assert_eq!(var, "theta");
        assert!(matches!(
            *integrand,
            Expr::Call { ref args, .. }
                if matches!(args[0], Expr::Ident { ref name, .. } if name == "theta")
        ));
        assert!(matches!(*upper, Expr::Ident { ref name, .. } if name == "pi"));

        let Expr::NInt { var, .. } = expr("nint(sin(φ), φ=0..pi)") else {
            panic!("expected nint");
        };
        assert_eq!(var, "phi");

        let Expr::FindRoot { var, .. } = expr("find_root(cos(θ) = θ, θ=0..1)") else {
            panic!("expected find_root");
        };
        assert_eq!(var, "theta");

        let Expr::NSolve { equation, var, .. } = expr("nsolve(cos(θ) = θ, θ=0.7)") else {
            panic!("expected nsolve");
        };
        assert_eq!(var, "theta");
        assert!(matches!(*equation, Expr::Equation { .. }));

        // Nested constructs keep their precedence and inner structure.
        let Expr::NInt {
            expr: integrand, ..
        } = expr("nint((int sin(x) dx), x=0..pi)")
        else {
            panic!("expected nint");
        };
        assert!(matches!(*integrand, Expr::Integral { .. }));

        let Expr::NInt {
            expr: integrand, ..
        } = expr("nint(taylor(sin(x), x=0, 3), x=0..1)")
        else {
            panic!("expected nint");
        };
        assert!(matches!(*integrand, Expr::Taylor { .. }));

        let Expr::FindRoot { expr: inner, .. } = expr("find_root(taylor(x^2 - 4), x=0..3)") else {
            panic!("expected find_root");
        };
        assert!(matches!(*inner, Expr::Taylor { .. }));

        let Expr::Taylor { expr: expanded, .. } = expr("taylor(nsolve(cos(x) = x, x=0.7))") else {
            panic!("expected taylor");
        };
        assert!(matches!(*expanded, Expr::NSolve { .. }));

        let Expr::Integral { integrand, .. } = expr("int nint(sin(x), x=0..pi) dx") else {
            panic!("expected integral");
        };
        assert!(matches!(*integrand, Expr::NInt { .. }));

        let Expr::NInt { upper, .. } = expr("nint(sin(x), x=0..pi/2)") else {
            panic!("expected nint");
        };
        assert!(matches!(
            *upper,
            Expr::Binary {
                op: BinaryOp::Div,
                ..
            }
        ));
    }

    #[test]
    fn parses_prefix_nint_shorthand_and_infers_variable() {
        let input = "nint x^2 0..4";
        let Expr::NInt {
            expr: integrand,
            var,
            lower,
            upper,
            span,
        } = expr(input)
        else {
            panic!("expected prefix nint");
        };
        assert_eq!(var, "x");
        assert!(matches!(
            *integrand,
            Expr::Binary {
                op: BinaryOp::Pow,
                ..
            }
        ));
        assert!(matches!(*lower, Expr::Number { ref value, .. } if value == "0"));
        assert!(matches!(*upper, Expr::Number { ref value, .. } if value == "4"));
        assert_eq!(span, Span::new(0, input.len()));

        let input = "nint sin(x) 0..pi";
        let Expr::NInt {
            expr: integrand,
            var,
            lower,
            upper,
            span,
        } = expr(input)
        else {
            panic!("expected prefix nint");
        };
        assert_eq!(var, "x");
        assert!(matches!(
            *integrand,
            Expr::Call { ref name, .. } if name == "sin"
        ));
        assert!(matches!(*lower, Expr::Number { ref value, .. } if value == "0"));
        assert!(matches!(*upper, Expr::Ident { ref name, .. } if name == "pi"));
        assert_eq!(span, Span::new(0, input.len()));

        // Parentheses and whitespace are accepted around the integrand and bounds.
        let input = "  nint ( x^2 + 1 ) 0 .. 2  ";
        let Expr::NInt {
            expr: integrand,
            var,
            lower,
            upper,
            span,
        } = expr(input)
        else {
            panic!("expected prefix nint");
        };
        assert_eq!(var, "x");
        assert!(matches!(
            *integrand,
            Expr::Binary {
                op: BinaryOp::Add,
                ..
            }
        ));
        assert!(matches!(*lower, Expr::Number { ref value, .. } if value == "0"));
        assert!(matches!(*upper, Expr::Number { ref value, .. } if value == "2"));
        assert_eq!(span, Span::new(2, input.trim_end().len()));

        // Nested calls and parenthesized arithmetic bounds.
        let Expr::NInt {
            expr: integrand,
            var,
            upper,
            ..
        } = expr("nint sin(x^2) 0..(pi/2)")
        else {
            panic!("expected prefix nint");
        };
        assert_eq!(var, "x");
        assert!(matches!(
            *integrand,
            Expr::Call { ref name, .. } if name == "sin"
        ));
        assert!(matches!(
            *upper,
            Expr::Binary {
                op: BinaryOp::Div,
                ..
            }
        ));

        // Greek names normalize before inference.
        let Expr::NInt {
            expr: integrand,
            var,
            lower,
            upper,
            ..
        } = expr("nint sin(θ) 0..π")
        else {
            panic!("expected prefix nint");
        };
        assert_eq!(var, "theta");
        assert!(matches!(
            *integrand,
            Expr::Call { ref args, .. }
                if matches!(args[0], Expr::Ident { ref name, .. } if name == "theta")
        ));
        assert!(matches!(*lower, Expr::Number { ref value, .. } if value == "0"));
        assert!(matches!(*upper, Expr::Ident { ref name, .. } if name == "pi"));

        // Symbolic and infinite bounds.
        let Expr::NInt {
            var, lower, upper, ..
        } = expr("nint x^2 a..b")
        else {
            panic!("expected prefix nint");
        };
        assert_eq!(var, "x");
        assert!(matches!(*lower, Expr::Ident { ref name, .. } if name == "a"));
        assert!(matches!(*upper, Expr::Ident { ref name, .. } if name == "b"));

        let Expr::NInt {
            var, lower, upper, ..
        } = expr("nint exp(-x^2) -inf..inf")
        else {
            panic!("expected prefix nint");
        };
        assert_eq!(var, "x");
        assert!(matches!(
            *lower,
            Expr::Unary {
                op: UnaryOp::Neg,
                ref expr,
                ..
            } if matches!(&**expr, Expr::Ident { ref name, .. } if name == "inf")
        ));
        assert!(matches!(*upper, Expr::Ident { ref name, .. } if name == "inf"));

        // Explicit calls and symbolic int forms still parse as before.
        assert!(matches!(expr("nint(sin(x), x=0..pi)"), Expr::NInt { .. }));
        assert!(matches!(expr("int x^2 dx"), Expr::Integral { .. }));
        assert!(matches!(expr("int 0..2 x^2 dx"), Expr::Integral { .. }));
    }

    #[test]
    fn prefix_nint_rejects_malformed_ranges_and_ambiguous_integrands() {
        for (input, span, needles) in [
            (
                "nint",
                Span::new(4, 4),
                &["nint", "integrand", "range", "nint(x^2, x=0..4)"][..],
            ),
            (
                "nint x^2",
                Span::new(8, 8),
                &["nint", "missing range", "nint(x^2, x=0..4)"][..],
            ),
            (
                "nint x^2 0",
                Span::new(10, 10),
                &["nint", "missing range", "nint(x^2, x=0..4)"][..],
            ),
            (
                "nint x^2 ..4",
                Span::new(9, 11),
                &["nint", "range", "lower bound"][..],
            ),
            (
                "nint x^2 0..",
                Span::new(12, 12),
                &["nint", "upper bound", "0..4"][..],
            ),
            (
                "nint 0..4",
                Span::new(5, 6),
                &["nint", "integrand", "range"][..],
            ),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}: {err:?}");
            assert_eq!(err[0].span, span, "{input}: {err:?}");
            let message = err[0].message.to_lowercase();
            for needle in needles {
                assert!(
                    message.contains(&needle.to_lowercase())
                        || err[0]
                            .hint
                            .as_deref()
                            .unwrap_or("")
                            .to_lowercase()
                            .contains(&needle.to_lowercase()),
                    "{input}: missing {needle:?} in {:?} / {:?}",
                    err[0].message,
                    err[0].hint
                );
            }
        }

        let err = parse("nint x^2 0..1..2").unwrap_err();
        assert_eq!(err.len(), 1);
        let second_dots = "nint x^2 0..1..2".rfind("..").unwrap();
        assert_eq!(
            err[0].span,
            Span::new(second_dots, second_dots + 2),
            "{:?}",
            err[0]
        );
        assert!(err[0].message.contains("unexpected"));

        for (input, span, needles) in [
            (
                "nint x*y 0..1",
                Span::new(5, 8),
                &["exactly one free variable", "x, y", "nint(expr, x=a..b)"][..],
            ),
            (
                "nint 1 0..1",
                Span::new(5, 6),
                &["no free variables", "nint(expr, x=a..b)"][..],
            ),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}: {err:?}");
            assert_eq!(err[0].span, span, "{input}: {err:?}");
            let message = err[0].message.to_lowercase();
            for needle in needles {
                assert!(
                    message.contains(&needle.to_lowercase())
                        || err[0]
                            .hint
                            .as_deref()
                            .unwrap_or("")
                            .to_lowercase()
                            .contains(&needle.to_lowercase()),
                    "{input}: missing {needle:?} in {:?} / {:?}",
                    err[0].message,
                    err[0].hint
                );
            }
            assert!(
                err[0]
                    .hint
                    .as_deref()
                    .unwrap_or("")
                    .contains("nint(expr, x=a..b)"),
                "{input}: hint {:?}",
                err[0].hint
            );
        }

        for (input, span, name) in [
            ("nint i 0..1", Span::new(5, 6), "i"),
            ("nint I 0..1", Span::new(5, 6), "I"),
            ("nint sin(i) 0..1", Span::new(9, 10), "i"),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}: {err:?}");
            assert_eq!(err[0].span, span, "{input}: {err:?}");
            assert!(
                err[0].message.contains("imaginary unit")
                    && err[0].message.contains("numerical integration variable")
                    && err[0].message.contains(name),
                "{input}: {:?}",
                err[0].message
            );
            let hint = err[0].hint.as_deref().unwrap_or("");
            assert!(hint.contains("`j`"), "{input}: hint {hint:?}");
            assert!(
                hint.contains(&format!("sage: var('{name}')")),
                "{input}: hint {hint:?}"
            );
        }
    }

    #[test]
    fn numerical_methods_require_ranges_and_validate_bindings() {
        for (input, expected) in [
            (
                "nint(sin(x))",
                "`nint(...)` requires a range, e.g. `nint(expr, x=a..b)`",
            ),
            (
                "find_root(x^2 - 4)",
                "`find_root(...)` requires a range, e.g. `find_root(expr, x=a..b)`",
            ),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            let close = input.rfind(')').expect("closing paren");
            assert_eq!(err[0].span, Span::new(close, close + 1), "{input}");
            assert_eq!(err[0].message, expected, "{input}");
            let hint = err[0].hint.as_deref().unwrap_or("");
            assert!(
                hint.contains("range") && hint.contains("x=0..pi"),
                "{input}: {hint:?}"
            );
        }

        for (input, span, message) in [
            (
                "nint(sin(x), x=0)",
                Span::new(16, 17),
                "expected `..` between bounds in `nint(...)`, found `)`",
            ),
            (
                "nint(sin(x), x=0..)",
                Span::new(18, 19),
                "expected upper bound expression after `..` in `nint(...)`, found `)`",
            ),
            (
                "nint(sin(x), x=..1)",
                Span::new(15, 17),
                "expected lower bound expression after `=` in `nint(...)`, found `..`",
            ),
            (
                "nint(sin(x), x=)",
                Span::new(15, 16),
                "expected lower bound expression after `=` in `nint(...)`, found `)`",
            ),
            (
                "nint(sin(x), x 0..1)",
                Span::new(15, 16),
                "expected `=` after range variable `x`, found `0`",
            ),
            (
                "nint(sin(x), x..1)",
                Span::new(14, 16),
                "expected `=` after range variable `x`, found `..`",
            ),
            (
                "nint(sin(x), x=0=1)",
                Span::new(16, 17),
                "expected `..` between bounds in `nint(...)`, found `=`",
            ),
            (
                "nint(sin(x), 0..1)",
                Span::new(13, 14),
                "expected range variable in `nint(...)`, found `0`",
            ),
            (
                "nint(sin(x), =0..1)",
                Span::new(13, 14),
                "expected range variable before `=`, found `=`",
            ),
            (
                "find_root(x^2 - 4, y=0)",
                Span::new(22, 23),
                "expected `..` between bounds in `find_root(...)`, found `)`",
            ),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert_eq!(err[0].span, span, "{input}");
            assert_eq!(err[0].message, message, "{input}");
            let hint = err[0].hint.as_deref().unwrap_or("");
            assert!(
                hint.contains("a..b") || hint.contains("range"),
                "{input}: {hint:?}"
            );
        }

        for (input, expected_span, message) in [
            (
                "nint(sin(x), x=0..1, 2)",
                Span::new(19, 20),
                "too many arguments to `nint(...)`; expected `nint(expr, x=a..b)`",
            ),
            (
                "find_root(x^2 - 4, x=0..3, y)",
                Span::new(25, 26),
                "too many arguments to `find_root(...)`; expected `find_root(expr, x=a..b)`",
            ),
            (
                "nint(sin(x), x=0..1 = 2)",
                Span::new(20, 21),
                "unexpected `=` in `nint(...)`: expected `,` or `)`",
            ),
            (
                "nint(sin(x), x=0..1 -> 2)",
                Span::new(20, 22),
                "expected `,` or `)` in call to `nint`, found `->`",
            ),
            (
                "nint(sin(x), x=0..1..2)",
                Span::new(19, 21),
                "unexpected `..` in `nint(...)`: expected `,` or `)`",
            ),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert_eq!(err[0].span, expected_span, "{input}");
            assert_eq!(err[0].message, message, "{input}");
            assert!(err[0].hint.is_some(), "{input}");
        }

        let err = parse("nint(x = 2, x=0..1)").unwrap_err();
        assert_eq!(err[0].span, Span::new(7, 8));
        assert_eq!(
            err[0].message,
            "`nint(...)` expects an expression, not an equation; write `=` only in the range bounds"
        );
        assert!(err[0].hint.as_deref().unwrap_or("").contains("find_root"));

        let err = parse("find_root(x = 2 = 3, x=0..1)").unwrap_err();
        assert_eq!(err[0].span, Span::new(16, 17));
        assert_eq!(
            err[0].message,
            "unexpected `=` in `find_root(...)`: expected `,` or `)`"
        );
        assert!(err[0]
            .hint
            .as_deref()
            .unwrap_or("")
            .contains("find_root(expr, x=a..b)"));

        for (input, span) in [("nint(", Span::new(4, 5)), ("find_root(", Span::new(9, 10))] {
            let err = parse(input).unwrap_err();
            assert_eq!(err[0].span, span, "{input}");
            assert_eq!(err[0].message, "unclosed `(`", "{input}");
        }
        for (input, span) in [
            ("nint(sin(x), x=0..1", Span::new(4, 5)),
            ("find_root(x^2 - 4, x=0..3", Span::new(9, 10)),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err[0].span, span, "{input}");
            assert_eq!(err[0].message, "unclosed `(`", "{input}");
        }
        for input in [
            "nint()",
            "find_root()",
            "nint(sin(x), x=0..1, y=2)",
            "find_root(x^2 - 4, x=0..3, y=0..1)",
            "nint(sin(x), x=0..1,",
            "find_root(x^2 - 4, x=0..3,",
        ] {
            assert!(!parse(input).unwrap_err().is_empty(), "{input}");
        }
    }

    #[test]
    fn numerical_methods_reject_non_scalar_literals_and_reserved_bindings() {
        for (input, span, needles) in [
            (
                "nint([1,2], x=0..1)",
                Span::new(5, 10),
                &["nint", "scalar", "vector"][..],
            ),
            (
                "nint(sin(x), x=[0]..1)",
                Span::new(15, 18),
                &["nint", "scalar", "lower", "vector"][..],
            ),
            (
                "find_root([1,2], x=0..1)",
                Span::new(10, 15),
                &["find_root", "vector"][..],
            ),
            (
                "find_root(x^2 - 4, x=0..[1])",
                Span::new(24, 27),
                &["find_root", "scalar", "upper", "vector"][..],
            ),
            (
                "nsolve(cos(x) = x, x=[1,2])",
                Span::new(21, 26),
                &["nsolve", "scalar", "guess", "vector"][..],
            ),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert_eq!(err[0].span, span, "{input}");
            let message = err[0].message.to_lowercase();
            for needle in needles {
                assert!(message.contains(needle), "{input}: {:?}", err[0].message);
            }
            assert!(err[0].hint.is_some(), "{input}");
        }

        for (input, role) in [
            ("nint(sin(x), pi=0..1)", "numerical integration variable"),
            ("nint(sin(x), e=0..1)", "numerical integration variable"),
            ("nint(sin(x), inf=0..1)", "numerical integration variable"),
            ("nint(sin(x), sin=0..1)", "numerical integration variable"),
            ("nint(sin(x), int=0..1)", "numerical integration variable"),
            ("nint(sin(x), nint=0..1)", "numerical integration variable"),
            (
                "nint(sin(x), find_root=0..1)",
                "numerical integration variable",
            ),
            (
                "nint(sin(x), nsolve=0..1)",
                "numerical integration variable",
            ),
            ("nint(sin(x), __x=0..1)", "numerical integration variable"),
            ("find_root(x^2 - 4, pi=0..3)", "root-finding variable"),
            ("find_root(x^2 - 4, sin=0..3)", "root-finding variable"),
            ("find_root(x^2 - 4, __x=0..3)", "root-finding variable"),
            ("nsolve(x^2 = 4, pi=2)", "nsolve variable"),
            ("nsolve(x^2 = 4, int=2)", "nsolve variable"),
            ("nsolve(x^2 = 4, __x=2)", "nsolve variable"),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            let message = err[0].message.to_lowercase();
            assert!(
                message.contains("reserved") || message.contains("built-in"),
                "{input}: {:?}",
                err[0].message
            );
            assert!(message.contains(role), "{input}: {:?}", err[0].message);
            assert!(err[0].hint.is_some(), "{input}");
        }
        let err = parse("nint(sin(x), const=0..1)").unwrap_err();
        assert!(err[0].message.contains("`const`"), "{:?}", err[0].message);
        assert!(err[0].hint.is_some());
        for (input, span, role, name) in [
            (
                "nint(sin(x), i=0..1)",
                Span::new(13, 14),
                "numerical integration variable",
                "i",
            ),
            (
                "nint(sin(x), I=0..1)",
                Span::new(13, 14),
                "numerical integration variable",
                "I",
            ),
            (
                "find_root(x^2 - 4, i=0..3)",
                Span::new(19, 20),
                "root-finding variable",
                "i",
            ),
            (
                "nsolve(cos(x) = x, i=0.7)",
                Span::new(19, 20),
                "nsolve variable",
                "i",
            ),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert_eq!(err[0].span, span, "{input}");
            assert!(
                err[0].message.contains("imaginary unit"),
                "{input}: {:?}",
                err[0].message
            );
            assert!(
                err[0].message.contains(role) && err[0].message.contains(name),
                "{input}: {:?}",
                err[0].message
            );
            let hint = err[0].hint.as_deref().unwrap_or("");
            assert!(hint.contains("`j`"), "{input}: hint {hint:?}");
            assert!(
                hint.contains(&format!("sage: var('{name}')")),
                "{input}: hint {hint:?}"
            );
        }
    }

    #[test]
    fn nsolve_requires_equation_and_guess_with_positioned_diagnostics() {
        let err = parse("nsolve(cos(x), x=0.7)").unwrap_err();
        assert_eq!(err.len(), 1);
        assert_eq!(err[0].span, Span::new(7, 13));
        assert_eq!(
            err[0].message,
            "`nsolve(...)` expects an equation with `=` as the first argument"
        );
        assert_eq!(
            err[0].hint.as_deref(),
            Some("write `nsolve(cos(x) = x, x=0.7)`")
        );

        let err = parse("nsolve([1,2], x=0.7)").unwrap_err();
        assert_eq!(err[0].span, Span::new(7, 12));
        assert_eq!(
            err[0].message,
            "`nsolve(...)` expects an equation with `=` as the first argument, not a vector"
        );
        assert!(err[0].hint.is_some());

        let err = parse("nsolve(x^2 = 4)").unwrap_err();
        assert_eq!(err[0].span, Span::new(14, 15));
        assert_eq!(
            err[0].message,
            "`nsolve(...)` requires a starting guess, e.g. `nsolve(cos(x) = x, x=0.7)`"
        );
        assert_eq!(
            err[0].hint.as_deref(),
            Some("add `, x=guess`, e.g. `x=0.7`")
        );

        for (input, span, message) in [
            (
                "nsolve(x^2 = 4, 2)",
                Span::new(16, 17),
                "expected nsolve variable in `nsolve(...)`, found `2`",
            ),
            (
                "nsolve(x^2 = 4, =2)",
                Span::new(16, 17),
                "expected nsolve variable before `=`, found `=`",
            ),
            (
                "nsolve(x^2 = 4, x 2)",
                Span::new(18, 19),
                "expected `=` after nsolve variable `x`, found `2`",
            ),
            (
                "nsolve(x^2 = 4, x..2)",
                Span::new(17, 19),
                "expected `=` after nsolve variable `x`, found `..`",
            ),
            (
                "nsolve(x^2 = 4, x=)",
                Span::new(18, 19),
                "expected guess expression after `=` in `nsolve(...)`, found `)`",
            ),
            (
                "nsolve(x^2 = 4, x=0..1)",
                Span::new(19, 21),
                "`nsolve(...)` expects a starting guess after `=`, not a range with `..`",
            ),
            (
                "nsolve(x^2 = 4, x=0.7, 1)",
                Span::new(21, 22),
                "too many arguments to `nsolve(...)`; expected `nsolve(equation, x=guess)`",
            ),
            (
                "nsolve(x^2 = 4, x=0.7 = 1)",
                Span::new(22, 23),
                "unexpected `=` in `nsolve(...)`: expected `,` or `)`",
            ),
            (
                "nsolve(x^2 = 4 = 0, x=0.7)",
                Span::new(15, 16),
                "unexpected `=` in `nsolve(...)`: expected `,` or `)`",
            ),
            (
                "nsolve(x^2 = 4, x=0.7 -> 1)",
                Span::new(22, 24),
                "expected `,` or `)` in call to `nsolve`, found `->`",
            ),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert_eq!(err[0].span, span, "{input}");
            assert_eq!(err[0].message, message, "{input}");
            assert!(err[0].hint.is_some(), "{input}");
        }

        for (input, span) in [
            ("nsolve()", Span::new(7, 8)),
            ("nsolve(", Span::new(6, 7)),
            ("nsolve(x^2 = 4, x=0.7", Span::new(6, 7)),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err[0].span, span, "{input}");
            if input == "nsolve()" {
                assert_eq!(err[0].message, "expected expression, found `)`");
            } else {
                assert_eq!(err[0].message, "unclosed `(`", "{input}");
            }
        }
        assert!(!parse("nsolve(x^2 = 4, x=0.7,").unwrap_err().is_empty());
    }

    fn parse_error(input: &str) -> (Span, String, Option<String>) {
        let errs = parse(input).unwrap_err();
        assert_eq!(errs.len(), 1, "{input}: {errs:?}");
        (errs[0].span, errs[0].message.clone(), errs[0].hint.clone())
    }

    fn assert_error(input: &str, span: Span, message: &str, hint_contains: Option<&str>) {
        let (actual_span, actual_message, hint) = parse_error(input);
        assert_eq!(actual_span, span, "{input}");
        assert_eq!(actual_message, message, "{input}");
        if let Some(needle) = hint_contains {
            let hint = hint.unwrap_or_else(|| panic!("{input}: expected a hint"));
            assert!(hint.contains(needle), "{input}: hint {hint:?}");
        }
    }

    #[test]
    fn parses_ode_prime_shorthand_families_and_initial_conditions() {
        let input = "y' == k*y";
        let Expr::Ode {
            equation,
            dependent,
            independent,
            initial_conditions,
            order,
            span,
        } = expr(input)
        else {
            panic!("expected ODE expression");
        };
        assert_eq!(dependent, "y");
        assert_eq!(independent, "x");
        assert_eq!(order, 1);
        assert!(initial_conditions.is_empty());
        assert_eq!(span, Span::new(0, input.len()));
        let Expr::Equation { lhs, rhs, .. } = *equation else {
            panic!("expected equation");
        };
        assert!(matches!(
            *lhs,
            Expr::Prime {
                ref name,
                order: 1,
                arg: None,
                ..
            } if name == "y"
        ));
        assert!(matches!(
            *rhs,
            Expr::Binary {
                op: BinaryOp::Mul,
                ..
            }
        ));

        let input = "y'(t) == -lambda*y(t)";
        let Expr::Ode {
            equation,
            dependent,
            independent,
            order,
            span,
            ..
        } = expr(input)
        else {
            panic!("expected ODE expression");
        };
        assert_eq!(
            (dependent.as_str(), independent.as_str(), order),
            ("y", "t", 1)
        );
        assert_eq!(span, Span::new(0, input.len()));
        let Expr::Equation { lhs, rhs, .. } = *equation else {
            panic!("expected equation");
        };
        assert!(matches!(
            *lhs,
            Expr::Prime {
                ref name,
                order: 1,
                arg: Some(ref arg),
                ..
            } if name == "y"
                && matches!(&**arg, Expr::Ident { ref name, .. } if name == "t")
        ));
        // -lambda*y(t) parses as (* (- lambda) (y t)).
        let Expr::Binary {
            op: BinaryOp::Mul,
            lhs: rhs_lhs,
            rhs: rhs_rhs,
            ..
        } = *rhs
        else {
            panic!("expected multiplication on RHS");
        };
        assert!(matches!(
            *rhs_lhs,
            Expr::Unary {
                op: UnaryOp::Neg,
                ref expr,
                ..
            } if matches!(&**expr, Expr::Ident { ref name, .. } if name == "lambda")
        ));
        assert!(matches!(
            *rhs_rhs,
            Expr::Call { ref name, ref args, .. }
                if name == "y"
                    && args.len() == 1
                    && matches!(args[0], Expr::Ident { ref name, .. } if name == "t")
        ));

        let input = "y'' + omega^2 y == 0";
        let Expr::Ode {
            equation,
            dependent,
            independent,
            order,
            initial_conditions,
            ..
        } = expr(input)
        else {
            panic!("expected ODE expression");
        };
        assert_eq!(
            (dependent.as_str(), independent.as_str(), order),
            ("y", "x", 2)
        );
        assert!(initial_conditions.is_empty());
        let Expr::Equation { lhs, .. } = *equation else {
            panic!("expected equation");
        };
        let Expr::Binary {
            op: BinaryOp::Add,
            lhs: lhs_lhs,
            rhs: lhs_rhs,
            ..
        } = *lhs
        else {
            panic!("expected sum");
        };
        assert!(matches!(
            *lhs_lhs,
            Expr::Prime {
                ref name,
                order: 2,
                arg: None,
                ..
            } if name == "y"
        ));
        assert!(matches!(
            *lhs_rhs,
            Expr::Binary {
                op: BinaryOp::ImplicitMul,
                ..
            }
        ));

        let input = "y' == k*y, y(0) == 1";
        let Expr::Ode {
            initial_conditions,
            span,
            ..
        } = expr(input)
        else {
            panic!("expected ODE expression");
        };
        assert_eq!(span, Span::new(0, input.len()));
        assert_eq!(initial_conditions.len(), 1);
        assert_eq!(initial_conditions[0].derivative_order, 0);
        assert!(matches!(
            initial_conditions[0].point,
            Expr::Number { ref value, .. } if value == "0"
        ));
        assert!(matches!(
            initial_conditions[0].value,
            Expr::Number { ref value, .. } if value == "1"
        ));
        assert_eq!(initial_conditions[0].span, Span::new(11, 20));

        let input = "y'' + omega^2 y == 0, y(0) == 1, y'(0) == 0";
        let Expr::Ode {
            initial_conditions,
            order,
            ..
        } = expr(input)
        else {
            panic!("expected ODE expression");
        };
        assert_eq!(order, 2);
        assert_eq!(initial_conditions.len(), 2);
        assert_eq!(
            (
                initial_conditions[0].derivative_order,
                initial_conditions[1].derivative_order
            ),
            (0, 1)
        );
        assert!(matches!(
            initial_conditions[1].point,
            Expr::Number { ref value, .. } if value == "0"
        ));
        assert!(matches!(
            initial_conditions[1].value,
            Expr::Number { ref value, .. } if value == "0"
        ));

        // Reversed derivative order is accepted.
        let input = "y'' + omega^2 y == 0, y'(0) == 1, y(0) == 0";
        let Expr::Ode {
            initial_conditions, ..
        } = expr(input)
        else {
            panic!("expected ODE expression");
        };
        assert_eq!(
            (
                initial_conditions[0].derivative_order,
                initial_conditions[1].derivative_order
            ),
            (1, 0)
        );
    }

    #[test]
    fn parses_explicit_ode_forms_greek_and_whitespace() {
        for (input, expected_code_parts) in [
            ("ode(y' = k*y, y, x)", ("y", "x", 1, 0usize)),
            ("ode(y' == k*y, y, x)", ("y", "x", 1, 0)),
            ("ode(y' = k*y, y, t)", ("y", "t", 1, 0)),
            ("ode(y' = k*y, y, x, y(0) = 1)", ("y", "x", 1, 1)),
            ("ode(y' == k*y, y, x, y(0) == 1)", ("y", "x", 1, 1)),
        ] {
            let Expr::Ode {
                dependent,
                independent,
                order,
                initial_conditions,
                span,
                ..
            } = expr(input)
            else {
                panic!("expected Ode for {input}");
            };
            assert_eq!(
                (
                    dependent.as_str(),
                    independent.as_str(),
                    order,
                    initial_conditions.len()
                ),
                expected_code_parts,
                "{input}"
            );
            assert_eq!(span, Span::new(0, input.len()), "{input}");
        }

        let input = "  y'' + ω^2 y == 0  ";
        let Expr::Ode {
            dependent,
            independent,
            order,
            span,
            ..
        } = expr(input)
        else {
            panic!("expected Ode");
        };
        assert_eq!(
            (dependent.as_str(), independent.as_str(), order),
            ("y", "x", 2)
        );
        assert_eq!(span, Span::new(2, input.trim_end().len()));

        let input = "y'(τ) == -λ y(τ)";
        let Expr::Ode {
            dependent,
            independent,
            order,
            ..
        } = expr(input)
        else {
            panic!("expected Ode");
        };
        assert_eq!(
            (dependent.as_str(), independent.as_str(), order),
            ("y", "tau", 1)
        );

        let input = "y'' + ω^2 y == 0, y(0) == 1, y'(0) == φ";
        let Expr::Ode {
            initial_conditions, ..
        } = expr(input)
        else {
            panic!("expected Ode");
        };
        assert_eq!(initial_conditions.len(), 2);
        assert!(matches!(
            initial_conditions[1].value,
            Expr::Ident { ref name, .. } if name == "phi"
        ));

        let input = "a = ode(y' = k*y, y, x)";
        assert!(matches!(
            parse(input).unwrap(),
            Calculation::Assignment { name, value: Expr::Ode { .. }, .. } if name == "a"
        ));

        // Whitespace around the prime is tolerated.
        let input = "y ' == k * y";
        assert!(matches!(expr(input), Expr::Ode { order: 1, .. }));
    }

    #[test]
    fn rejects_malformed_prime_and_ode_syntax_with_positioned_diagnostics() {
        assert_error(
            "y''' == 0",
            Span::new(0, 4),
            "ODE order 3 is not supported; only first- and second-order ODEs are supported",
            Some("first-order"),
        );
        assert_error(
            "' == y",
            Span::new(0, 1),
            "malformed prime: `'` must follow a variable name, e.g. `y'`",
            Some("derivative"),
        );
        assert_error(
            "y + '",
            Span::new(4, 5),
            "malformed prime: `'` must follow a variable name, e.g. `y'`",
            Some("derivative"),
        );
        assert_error(
            "2' == 0",
            Span::new(1, 2),
            "malformed prime: `'` must follow a variable name, e.g. `y'`",
            Some("derivative"),
        );
        assert_error(
            "(y)' == 0",
            Span::new(3, 4),
            "malformed prime: `'` must follow a variable name, e.g. `y'`",
            Some("derivative"),
        );
        assert_error(
            "y' == k*y,",
            Span::new(9, 10),
            "expected initial condition after `,`, found end of input",
            Some("y(0) == 1"),
        );
        assert_error(
            "y' == k*y, , y(0) == 1",
            Span::new(11, 12),
            "expected initial condition, found `,`",
            Some("single comma"),
        );
        assert_error(
            "ode()",
            Span::new(4, 5),
            "expected expression, found `)`",
            Some("matching `)`"),
        );
        assert_error(
            "ode(y' = k*y, y, x",
            Span::new(3, 4),
            "unclosed `(`",
            Some("matching `)`"),
        );
        assert_error(
            "y'(t",
            Span::new(2, 3),
            "unclosed `(`",
            Some("matching `)`"),
        );
        assert_error(
            "ode(y' = k*y, y, x,)",
            Span::new(18, 19),
            "expected initial condition after `,`, found `)`",
            Some("trailing comma"),
        );
        assert_error(
            "ode(y' = k*y, y, x, y(0) = 1,)",
            Span::new(28, 29),
            "expected initial condition after `,`, found `)`",
            Some("trailing comma"),
        );
        assert_error(
            "y' == k*y, y(0) = 1",
            Span::new(16, 17),
            "do not mix `=` and `==`: use `==` for initial conditions in the shorthand",
            Some("ode("),
        );
        assert_error(
            "y' = k*y",
            Span::new(3, 4),
            "ODE shorthand requires `==`, e.g. `y' == k*y`",
            Some("ode("),
        );
        assert_error(
            "ode(y' = k*y, y, x, y(0) == 1)",
            Span::new(25, 27),
            "do not mix `=` and `==` in ode(...); use the same equality operator for the equation and initial conditions",
            Some("same operator"),
        );
        assert_error(
            "ode(y' == k*y, y, x, y(0) = 1)",
            Span::new(26, 27),
            "do not mix `=` and `==` in ode(...); use the same equality operator for the equation and initial conditions",
            Some("same operator"),
        );
        assert_error(
            "y' + 1",
            Span::new(0, 6),
            "prime notation is only valid in an ODE equation with `==`, e.g. `y' == k*y`",
            Some("ode("),
        );
        assert_error(
            "y' == k*y = 1",
            Span::new(10, 11),
            "unexpected `=`: equations are only allowed inside solve(...), nsolve(...), find_root(...), and ode(...)",
            Some("ode(equation, y, x)"),
        );
        assert_error(
            "a = y'",
            Span::new(4, 6),
            "prime notation is only valid in an ODE equation, e.g. `y' == k*y`",
            Some("d/dx"),
        );
        let ode = expr("y' == k*y, y(0) == 1!");
        assert!(
            matches!(
                ode,
                Expr::Ode { ref initial_conditions, .. }
                    if matches!(initial_conditions[0].value, Expr::Factorial { .. })
            ),
            "{ode:?}"
        );
    }

    #[test]
    fn rejects_ode_variable_order_and_initial_condition_errors() {
        assert_error(
            "y'(t) + y(x) == 0",
            Span::new(10, 11),
            "conflicting independent variables `t` and `x`; use one independent variable throughout the ODE",
            Some("same variable"),
        );
        assert_error(
            "ode(y' = k*y, 2, x)",
            Span::new(14, 15),
            "expected dependent variable identifier in `ode(...)`, found `2`",
            Some("variable name"),
        );
        assert_error(
            "ode(y' = k*y, y, 2)",
            Span::new(17, 18),
            "expected independent variable identifier in `ode(...)`, found `2`",
            Some("variable name"),
        );
        assert_error(
            "i' == k*i",
            Span::new(0, 2),
            "`i` is the imaginary unit and cannot be used as an ODE dependent variable",
            Some("another variable"),
        );
        assert_error(
            "y'(i) == 0",
            Span::new(3, 4),
            "`i` is the imaginary unit and cannot be used as an ODE independent variable",
            Some("another variable"),
        );
        assert_error(
            "ode(y' = k*y, i, x)",
            Span::new(14, 15),
            "`i` is the imaginary unit and cannot be used as an ODE dependent variable",
            Some("another variable"),
        );
        assert_error(
            "ode(y' = k*y, y, I)",
            Span::new(17, 18),
            "`I` is the imaginary unit and cannot be used as an ODE independent variable",
            Some("another variable"),
        );
        assert_error(
            "ode(y' = k*y, sin, x)",
            Span::new(14, 17),
            "`sin` is a built-in or reserved name and cannot be used as an ODE dependent variable",
            Some("variable name"),
        );
        assert_error(
            "y' == k*y, y'(0) == 1",
            Span::new(11, 21),
            "a first-order ODE initial condition must have the form y(point) = value, not a derivative",
            Some("y(0)"),
        );
        assert_error(
            "y' == k*y, y''(0) == 1",
            Span::new(11, 22),
            "initial condition derivative order 2 must be lower than the ODE order 1",
            Some("y(0)"),
        );
        assert_error(
            "y'' + omega^2 y == 0, y(0) == 1",
            Span::new(22, 31),
            "missing initial condition: a second-order ODE needs 2 initial conditions, found 1",
            Some("add the missing initial condition"),
        );
        assert_error(
            "y' == k*y, y(0) == 1, y(0) == 2",
            Span::new(22, 31),
            "too many initial conditions: a first-order ODE expects at most 1 initial condition, found 2",
            Some("extra initial condition"),
        );
        assert_error(
            "y'' + omega^2 y == 0, y(0) == 1, y(0) == 2",
            Span::new(33, 42),
            "initial condition for `y` is repeated; a second-order ODE needs both `y(point)` and `y'(point)`",
            Some("y'(0)"),
        );
    }

    #[test]
    fn rejects_ode_equation_shape_and_dependent_usage_errors() {
        assert_error(
            "ode(y', y, x)",
            Span::new(4, 6),
            "`ode(...)` expects an equation as the first argument, e.g. `ode(y' = k*y, y, x)`",
            Some("`=` or `==`"),
        );
        assert_error(
            "ode(5, y, x)",
            Span::new(4, 5),
            "`ode(...)` expects an equation as the first argument, e.g. `ode(y' = k*y, y, x)`",
            Some("`=` or `==`"),
        );
        assert_error(
            "ode(y = k*y, y, x)",
            Span::new(4, 11),
            "`ode(...)` needs a derivative of the dependent function `y`, e.g. `y' = ...`",
            Some("ode(y' ="),
        );
        assert_error(
            "x + 1 == 2",
            Span::new(0, 10),
            "ODE solving needs a derivative of a dependent function, e.g. `y'`; algebraic equations with `==` are not supported yet (use solve(...))",
            Some("solve("),
        );
        assert_error(
            "y' + z' == 0",
            Span::new(5, 7),
            "systems of ODEs are not supported; use a single dependent function such as `y`",
            Some("one ODE"),
        );
        assert_error(
            "ode(y' = k*y, z, x)",
            Span::new(4, 6),
            "derivative of `y` does not match the declared dependent variable `z`",
            Some("z'"),
        );
        assert_error(
            "ode(y'(t) = -lambda*y(t), y, x)",
            Span::new(7, 8),
            "independent variable mismatch: `ode(...)` declares `x` but the equation uses `t`",
            Some("declare `t`"),
        );
        assert_error(
            "y' == y(0)",
            Span::new(6, 10),
            "dependent function `y(...)` in an ODE equation must be applied to the independent variable, e.g. `y(x)`",
            Some("independent variable"),
        );
        assert_error(
            "y' == k*y, z(0) == 1",
            Span::new(11, 15),
            "initial condition must have the form `y(point) = value` or `y'(point) = value`",
            Some("initial condition"),
        );
        assert_error(
            "y' == k*y, y(0) + 1 == 2",
            Span::new(11, 19),
            "initial condition must have the form `y(point) = value` or `y'(point) = value`",
            Some("initial condition"),
        );
        assert_error(
            "y' == k*y, y == 1",
            Span::new(11, 12),
            "initial condition must have the form `y(point) = value` or `y'(point) = value`",
            Some("initial condition"),
        );
        assert_error(
            "y' == k*y, y(0) == y",
            Span::new(19, 20),
            "initial condition value must not contain the dependent function `y` or its derivatives",
            Some("initial condition value"),
        );
    }

    #[test]
    fn rejects_internal_identifiers_in_ode_expressions_and_conditions() {
        assert_error(
            "y' == __localcas_ode_y0__",
            Span::new(6, 25),
            "`__localcas_ode_y0__` is a built-in or reserved name and cannot be used in an ODE equation or initial condition",
            Some("`__` are reserved"),
        );
        assert_error(
            "y' == __localcas_ode__*y",
            Span::new(6, 22),
            "`__localcas_ode__` is a built-in or reserved name and cannot be used in an ODE equation or initial condition",
            Some("`__` are reserved"),
        );
        assert_error(
            "ode(y' = __localcas_ode_y0__*y, y, x)",
            Span::new(9, 28),
            "`__localcas_ode_y0__` is a built-in or reserved name and cannot be used in an ODE equation or initial condition",
            Some("`__` are reserved"),
        );
        assert_error(
            "y' == k*y, y(0) == __localcas_ode_y0__",
            Span::new(19, 38),
            "`__localcas_ode_y0__` is a built-in or reserved name and cannot be used in an ODE equation or initial condition",
            Some("`__` are reserved"),
        );
        assert_error(
            "y' == k*y, y(__point) == 1",
            Span::new(13, 20),
            "`__point` is a built-in or reserved name and cannot be used in an ODE equation or initial condition",
            Some("`__` are reserved"),
        );
    }

    #[test]
    fn parses_pde_suffix_shorthand_and_infers_canonical_variables() {
        let input = "u_t + c*u_x == 0";
        let Expr::Pde {
            equation,
            dependent,
            independent,
            order,
            span,
        } = expr(input)
        else {
            panic!("expected PDE expression");
        };
        assert_eq!(dependent, "u");
        assert_eq!(independent, vec!["x", "t"]);
        assert_eq!(order, 1);
        assert_eq!(span, Span::new(0, input.len()));
        let Expr::Equation {
            lhs,
            rhs,
            span: eq_span,
            ..
        } = *equation
        else {
            panic!("expected equation");
        };
        assert_eq!(eq_span, Span::new(0, input.len()));
        assert!(matches!(
            *lhs,
            Expr::Binary {
                op: BinaryOp::Add,
                ..
            }
        ));
        assert!(matches!(*rhs, Expr::Number { ref value, .. } if value == "0"));

        // Bare base refers to the dependent function and is preserved.
        let Expr::Pde {
            equation,
            dependent,
            independent,
            order,
            ..
        } = expr("u_t + u == 0")
        else {
            panic!("expected PDE expression");
        };
        assert_eq!(
            (dependent.as_str(), independent.clone(), order),
            ("u", vec!["x".to_string(), "t".to_string()], 1)
        );
        let Expr::Equation { lhs, .. } = *equation else {
            panic!("expected equation");
        };
        assert!(matches!(
            *lhs,
            Expr::Binary { rhs, .. }
                if matches!(&*rhs, Expr::Ident { ref name, .. } if name == "u")
        ));

        // Canonical variable order is x, y, z, t regardless of suffix order.
        for (input, variables, op_order) in [
            ("u_t == a*u_x", vec!["x", "t"], 1),
            ("u_x + u_y == 0", vec!["x", "y"], 1),
            ("u_y + u_x == 0", vec!["x", "y"], 1),
            ("u_t == 0", vec!["x", "t"], 1),
            ("u_y + u_z + u_t == 0", vec!["y", "z", "t"], 1),
            ("u_x + u_y + u_z + u_t == 0", vec!["x", "y", "z", "t"], 1),
            ("u_tt == c^2*u_xx", vec!["x", "t"], 2),
            ("u_xx + u_yy == 0", vec!["x", "y"], 2),
            ("u_xy == 0", vec!["x", "y"], 2),
            ("u_tx == 0", vec!["x", "t"], 2),
            ("u_yx == 0", vec!["x", "y"], 2),
            ("u_t == alpha*u_xx", vec!["x", "t"], 2),
            ("u_t + u_x + u_xx == 0", vec!["x", "t"], 2),
        ] {
            let Expr::Pde {
                independent,
                order,
                span,
                ..
            } = expr(input)
            else {
                panic!("expected PDE for {input}");
            };
            assert_eq!(independent, variables, "{input}");
            assert_eq!(order, op_order, "{input}");
            assert_eq!(span, Span::new(0, input.len()), "{input}");
        }

        // A lone time derivative keeps the standard companion spatial variable
        // so `u_t == 0` is `u(x, t) = F(x)`.
        let Expr::Pde {
            independent, order, ..
        } = expr("u_tt == 0")
        else {
            panic!("expected PDE");
        };
        assert_eq!(independent, vec!["x", "t"]);
        assert_eq!(order, 2);
    }

    #[test]
    fn parses_pde_whitespace_greek_unicode_and_bare_parameters() {
        let input = "  u_t  +  c * u_x  ==  0  ";
        let trimmed_end = input.trim_end().len();
        let Expr::Pde {
            dependent,
            independent,
            order,
            span,
            ..
        } = expr(input)
        else {
            panic!("expected PDE");
        };
        assert_eq!(
            (dependent.as_str(), independent, order),
            ("u", vec!["x".to_string(), "t".to_string()], 1)
        );
        assert_eq!(span, Span::new(2, trimmed_end));

        // Unicode whitespace and Greek base/parameter names normalize cleanly.
        let input = "φ_t\u{00a0}+\u{00a0}α*φ_x == 0";
        let Expr::Pde {
            dependent,
            independent,
            order,
            span,
            ..
        } = expr(input)
        else {
            panic!("expected PDE with Greek names");
        };
        assert_eq!(dependent, "phi");
        assert_eq!(independent, vec!["x".to_string(), "t".to_string()]);
        assert_eq!(order, 1);
        assert_eq!(span, Span::new(0, input.len()));

        let Expr::Pde { dependent, .. } = expr("ω_xx == 0") else {
            panic!("expected PDE");
        };
        assert_eq!(dependent, "omega");

        // Greek lambda normalizes to the Python keyword `lambda`; PDE parsing
        // still accepts it as a dependent field name.
        let Expr::Pde {
            dependent,
            independent,
            order,
            span,
            ..
        } = expr("λ_t == 0")
        else {
            panic!("expected PDE with Greek lambda");
        };
        assert_eq!(dependent, "lambda");
        assert_eq!(independent, vec!["x".to_string(), "t".to_string()]);
        assert_eq!(order, 1);
        assert_eq!(span, Span::new(0, "λ_t == 0".len()));

        // Ordinary underscore identifiers in the same PDE stay parameters.
        let Expr::Pde {
            dependent,
            independent,
            ..
        } = expr("u_t == v_0*T_1*x_max + a_b + u")
        else {
            panic!("expected PDE");
        };
        assert_eq!(dependent, "u");
        assert_eq!(independent, vec!["x", "t"]);
    }

    #[test]
    fn pde_interpretation_is_contextual_to_top_level_double_equals() {
        // Ordinary identifiers and algebra `==` keep their existing behavior.
        for input in ["v_0 == 0", "T_1 == 0", "x_max == 0", "a_b == 0"] {
            let errs = parse(input).unwrap_err();
            assert!(
                errs[0].message.contains("ODE solving needs a derivative"),
                "{input}: {:?}",
                errs[0].message
            );
        }

        // Expressions without a top-level `==` are ordinary expressions.
        assert!(matches!(expr("u_t"), Expr::Ident { ref name, .. } if name == "u_t"));
        assert!(matches!(
            expr("u_t + c*u_x"),
            Expr::Binary {
                op: BinaryOp::Add,
                ..
            }
        ));
        assert!(matches!(
            expr("solve(u_t = 0, x)"),
            Expr::Call { ref name, .. } if name == "solve"
        ));

        // Assignments keep their meaning, including underscore targets.
        let Calculation::Assignment { name, value, .. } = parse("u_t = 5").unwrap() else {
            panic!("expected assignment");
        };
        assert_eq!(name, "u_t");
        assert!(matches!(value, Expr::Number { ref value, .. } if value == "5"));
        let Calculation::Assignment { name, value, .. } = parse("a = u_t + u_x").unwrap() else {
            panic!("expected assignment");
        };
        assert_eq!(name, "a");
        assert!(matches!(value, Expr::Binary { .. }));

        // Raw Sage and ODE prime shorthand are unchanged.
        assert!(matches!(
            parse("sage: u_t == 0").unwrap(),
            Calculation::RawSage { .. }
        ));
        assert!(matches!(
            expr("y' == k*y"),
            Expr::Ode {
                order: 1,
                ref dependent,
                ..
            } if dependent == "y"
        ));
        assert!(matches!(
            expr("y' == k*y, y(0) == 1"),
            Expr::Ode { ref initial_conditions, .. } if initial_conditions.len() == 1
        ));
        assert!(matches!(expr("ode(y' = k*y, y, x)"), Expr::Ode { .. }));
        // A suffix identifier alongside a top-level prime stays ODE syntax.
        assert!(matches!(expr("y' == u_t"), Expr::Ode { .. }));
    }

    #[test]
    fn rejects_pde_reserved_bases_imaginary_names_and_malformed_suffixes() {
        assert_error(
            "i_t == 0",
            Span::new(0, 3),
            "`i` is the imaginary unit and cannot be used as a PDE dependent variable",
            Some("another variable"),
        );
        assert_error(
            "I_x + I_y == 0",
            Span::new(0, 3),
            "`I` is the imaginary unit and cannot be used as a PDE dependent variable",
            Some("another variable"),
        );
        assert_error(
            "sin_t == 0",
            Span::new(0, 5),
            "`sin` is a built-in or reserved name and cannot be used as a PDE dependent variable",
            Some("variable name"),
        );
        assert_error(
            "pi_t == 0",
            Span::new(0, 4),
            "`pi` is a built-in or reserved name and cannot be used as a PDE dependent variable",
            Some("variable name"),
        );
        assert_error(
            "u_t == v_x",
            Span::new(7, 10),
            "multiple dependent fields `u` and `v` in one PDE equation; use a single dependent function such as `u`",
            Some("one dependent function"),
        );
        assert_error(
            "u_t == u_a",
            Span::new(7, 10),
            "malformed PDE suffix `a` on `u_a`; suffixes may use only letters x, y, z, t",
            Some("u_t"),
        );
        assert_error(
            "u_t == u_ts",
            Span::new(7, 11),
            "malformed PDE suffix `ts` on `u_ts`; suffixes may use only letters x, y, z, t",
            Some("u_xx"),
        );
        assert_error(
            "u_t == u_0",
            Span::new(7, 10),
            "malformed PDE suffix `0` on `u_0`; suffixes may use only letters x, y, z, t",
            Some("u_t"),
        );
        assert_error(
            "u_a + u_t == 0",
            Span::new(0, 3),
            "malformed PDE suffix `a` on `u_a`; suffixes may use only letters x, y, z, t",
            Some("u_t"),
        );
        assert_error(
            "u_t == u_τ",
            Span::new(7, 11),
            "malformed PDE suffix `tau` on `u_tau`; suffixes may use only letters x, y, z, t",
            Some("u_t"),
        );
        assert_error(
            "u_t + i_x == 0",
            Span::new(6, 9),
            "`i` is the imaginary unit and cannot be used as a PDE dependent variable",
            Some("another variable"),
        );
        let (span, message, hint) = parse_error("u_t == u_");
        assert_eq!(span, Span::new(7, 9));
        assert!(
            message.contains("empty PDE suffix") && message.contains("u_"),
            "{message:?}"
        );
        assert!(hint.unwrap_or_default().contains("u_t"));

        assert_error(
            "u_t == u(x, t)",
            Span::new(7, 14),
            "PDE shorthand does not use explicit function calls like `u(...)`; write bare `u` for the function value or suffix partials such as `u_t`",
            Some("u_t + c*u_x == 0"),
        );
        assert_error(
            "u_t == u_x(t)",
            Span::new(7, 13),
            "`u_x` is a PDE derivative term and cannot be used as a function call",
            Some("u_x"),
        );
    }

    #[test]
    fn rejects_pde_leftover_tokens_conditions_and_internal_names() {
        assert_error(
            "u_t == alpha*u_xx, u(x,0) == f(x)",
            Span::new(17, 18),
            "initial and boundary conditions are not supported for PDEs yet",
            Some("raw `sage:`"),
        );
        assert_error(
            "u_t == 0, u(0,x) == 1",
            Span::new(8, 9),
            "initial and boundary conditions are not supported for PDEs yet",
            Some("boundary conditions"),
        );
        assert_error(
            "u_t == 0 == 1",
            Span::new(9, 11),
            "unexpected `==` in PDE equation",
            Some("one PDE equation"),
        );
        assert_error(
            "u_t + c*u_x = 0",
            Span::new(12, 13),
            "PDE shorthand requires `==`, e.g. `u_t + c*u_x == 0`",
            Some("raw `sage:`"),
        );
        assert_error(
            "u_t == __localcas_pde_u_t__",
            Span::new(7, 27),
            "`__localcas_pde_u_t__` is a built-in or reserved name and cannot be used in a PDE equation",
            Some("`__` are reserved"),
        );
    }

    #[test]
    fn parses_transforms_with_expected_ast_fields_spans_and_composition() {
        // Valid call forms and AST fields.
        for (input, expected_kind, source, target) in [
            ("laplace(exp(-a*t), t, s)", TransformKind::Laplace, "t", "s"),
            (
                "inverse_laplace(1/(s + a), s, t)",
                TransformKind::InverseLaplace,
                "s",
                "t",
            ),
            ("fourier(exp(-x^2), x, k)", TransformKind::Fourier, "x", "k"),
            (
                "inverse_fourier(sqrt(pi)*exp(-k^2/4), k, x)",
                TransformKind::InverseFourier,
                "k",
                "x",
            ),
            ("laplace(1, t, s)", TransformKind::Laplace, "t", "s"),
        ] {
            let Expr::Transform {
                kind,
                expr: inner,
                source: actual_source,
                target: actual_target,
                span,
            } = expr(input)
            else {
                panic!("expected transform for {input}");
            };
            assert_eq!(kind, expected_kind, "{input}");
            assert_eq!(actual_source, source, "{input}");
            assert_eq!(actual_target, target, "{input}");
            assert_eq!(span, Span::new(0, input.len()), "{input}");
            assert!(!matches!(*inner, Expr::Transform { .. }), "{input}");
        }

        // Whitespace, newlines, Greek normalization and Unicode aliases.
        for input in [
            "  laplace ( exp( -a * t ) , t , s )  ",
            "laplace(exp(-a*t),\tt,\n s)",
            "fourier(exp(-θ*x^2), x, ω)",
            "inverse_fourier(exp(-σ^2/4), σ, κ)",
        ] {
            let parsed = expr(input);
            assert!(
                format!("{parsed:?}").contains("Transform"),
                "{input}: {parsed:?}"
            );
        }
        let greek = format!("{:?}", expr("fourier(exp(-θ*x^2), x, ω)"));
        assert!(greek.contains("source: \"x\""), "{greek}");
        assert!(greek.contains("target: \"omega\""), "{greek}");
        let sigma = format!("{:?}", expr("inverse_fourier(exp(-σ^2/4), σ, κ)"));
        assert!(sigma.contains("source: \"sigma\""), "{sigma}");
        assert!(sigma.contains("target: \"kappa\""), "{sigma}");

        // Precedence and composition with arithmetic and other calls.
        let sum = expr("1 + laplace(exp(-a*t), t, s)");
        assert!(
            matches!(
                sum,
                Expr::Binary {
                    op: BinaryOp::Add,
                    ref rhs,
                    ..
                } if format!("{rhs:?}").contains("Transform")
            ),
            "{sum:?}"
        );
        let product = expr("2 * inverse_fourier(F, k, x)");
        assert!(
            matches!(
                product,
                Expr::Binary {
                    op: BinaryOp::Mul,
                    ref rhs,
                    ..
                } if format!("{rhs:?}").contains("InverseFourier")
            ),
            "{product:?}"
        );
        let nested = expr("inverse_laplace(laplace(exp(-a*t), t, s), s, t)");
        assert!(
            format!("{nested:?}").contains("InverseLaplace"),
            "{nested:?}"
        );
        let call_arg = expr("simplify(laplace(1, t, s))");
        assert!(
            format!("{call_arg:?}").contains("Transform"),
            "{call_arg:?}"
        );
        let assigned = match parse("F = laplace(exp(-a*t), t, s)").unwrap() {
            Calculation::Assignment { name, value, .. } => (name, Some(value)),
            other => panic!("expected assignment, got {other:?}"),
        };
        assert_eq!(assigned.0, "F");
        assert!(format!("{:?}", assigned.1.unwrap()).contains("Transform"));

        // Raw Sage remains untouched.
        let raw = parse("sage: laplace(exp(-a*t), t, s)").unwrap();
        assert_eq!(
            raw,
            Calculation::RawSage {
                code: "laplace(exp(-a*t), t, s)".into(),
                span: Span::new(0, "sage: laplace(exp(-a*t), t, s)".len()),
            }
        );
    }

    #[test]
    fn rejects_malformed_transforms_with_positioned_diagnostics() {
        // Arity: missing, zero, and extra arguments.
        assert_error(
            "laplace()",
            Span::new(8, 9),
            "`laplace(...)` expects 3 arguments (expr, source, target), found 0",
            Some("laplace(expr, source, target)"),
        );
        assert_error(
            "laplace(t)",
            Span::new(9, 10),
            "`laplace(...)` expects 3 arguments (expr, source, target), found 1",
            Some("laplace(expr, source, target)"),
        );
        assert_error(
            "laplace(t, s)",
            Span::new(12, 13),
            "`laplace(...)` expects 3 arguments (expr, source, target), found 2",
            Some("laplace(expr, source, target)"),
        );
        assert_error(
            "fourier(1,)",
            Span::new(10, 11),
            "`fourier(...)` expects 3 arguments (expr, source, target), found 1",
            Some("fourier(expr, source, target)"),
        );
        assert_error(
            "laplace(1, t,)",
            Span::new(13, 14),
            "`laplace(...)` expects 3 arguments (expr, source, target), found 2",
            Some("laplace(expr, source, target)"),
        );
        assert_error(
            "laplace(1, t, s, u)",
            Span::new(15, 16),
            "too many arguments to `laplace(...)`: expects 3 arguments (expr, source, target)",
            Some("remove the extra argument"),
        );
        assert_error(
            "inverse_fourier(F, k, x, y)",
            Span::new(23, 24),
            "too many arguments to `inverse_fourier(...)`: expects 3 arguments (expr, source, target)",
            Some("remove the extra argument"),
        );
        assert_error(
            "laplace(1, t, s",
            Span::new(7, 8),
            "unclosed `(`",
            Some("matching `)`"),
        );

        // Malformed separators and non-identifier variable arguments.
        assert_error(
            "laplace(1,, s)",
            Span::new(10, 11),
            "expected a source variable identifier in `laplace(...)`, found `,`",
            Some("laplace(expr, t, s)"),
        );
        assert_error(
            "laplace(1, t s)",
            Span::new(13, 14),
            "expected `,` or `)` in call to `laplace`, found `s`",
            Some("laplace(expr, source, target)"),
        );
        assert_error(
            "laplace(x, 2*t, s)",
            Span::new(11, 12),
            "expected a source variable identifier in `laplace(...)`, found `2`",
            Some("laplace(expr, t, s)"),
        );
        assert_error(
            "laplace(x, t, 2*s)",
            Span::new(14, 15),
            "expected a target variable identifier in `laplace(...)`, found `2`",
            Some("laplace(expr, t, s)"),
        );
        assert_error(
            "laplace(x, t+1, s)",
            Span::new(12, 13),
            "expected `,` or `)` in call to `laplace`, found `+`",
            Some("laplace(expr, source, target)"),
        );
        assert_error(
            "laplace(x, [t], s)",
            Span::new(11, 12),
            "expected a source variable identifier in `laplace(...)`, found `[`",
            Some("laplace(expr, t, s)"),
        );
        assert_error(
            "fourier(x, x, k+1)",
            Span::new(15, 16),
            "expected `)` in call to `fourier`, found `+`",
            Some("fourier(expr, source, target)"),
        );

        // Duplicate / reversed variable bindings.
        assert_error(
            "laplace(x, t, t)",
            Span::new(14, 15),
            "`laplace(...)` source and target variables must be distinct, found `t` for both",
            Some("different variable names"),
        );
        assert_error(
            "inverse_laplace(F, s, s)",
            Span::new(22, 23),
            "`inverse_laplace(...)` source and target variables must be distinct, found `s` for both",
            Some("different variable names"),
        );
        assert_error(
            "fourier(x, k, k)",
            Span::new(14, 15),
            "`fourier(...)` source and target variables must be distinct, found `k` for both",
            Some("different variable names"),
        );
        assert_error(
            "inverse_fourier(F, x, x)",
            Span::new(22, 23),
            "`inverse_fourier(...)` source and target variables must be distinct, found `x` for both",
            Some("different variable names"),
        );

        // Reserved and imaginary-unit bindings.
        assert_error(
            "laplace(x, sin, s)",
            Span::new(11, 14),
            "`sin` is a built-in or reserved name and cannot be used as the `laplace` source variable",
            Some("another variable name"),
        );
        assert_error(
            "laplace(x, t, pi)",
            Span::new(14, 16),
            "`pi` is a built-in or reserved name and cannot be used as the `laplace` target variable",
            Some("another variable name"),
        );
        assert_error(
            "fourier(x, e, k)",
            Span::new(11, 12),
            "`e` is a built-in or reserved name and cannot be used as the `fourier` source variable",
            Some("another variable name"),
        );
        assert_error(
            "inverse_fourier(F, k, __x__)",
            Span::new(22, 27),
            "`__x__` is a built-in or reserved name and cannot be used as the `inverse_fourier` target variable",
            Some("`__` are reserved"),
        );
        for (input, span, name, command, role) in [
            (
                "laplace(x, i, s)",
                Span::new(11, 12),
                "i",
                "laplace",
                "source",
            ),
            (
                "inverse_laplace(F, s, I)",
                Span::new(22, 23),
                "I",
                "inverse_laplace",
                "target",
            ),
            (
                "fourier(x, i, k)",
                Span::new(11, 12),
                "i",
                "fourier",
                "source",
            ),
            (
                "inverse_fourier(F, k, I)",
                Span::new(22, 23),
                "I",
                "inverse_fourier",
                "target",
            ),
        ] {
            assert_error(
                input,
                span,
                &format!(
                    "`{name}` is the imaginary unit and cannot be used as the `{command}` {role} variable"
                ),
                Some("another variable name"),
            );
        }

        // Target must be fresh: it cannot appear free in the input expression.
        assert_error(
            "laplace(t*s, t, s)",
            Span::new(16, 17),
            "`laplace(...)` target variable `s` must be fresh; it appears in the input expression",
            Some("target variable"),
        );
        assert_error(
            "fourier(x + k, x, k)",
            Span::new(18, 19),
            "`fourier(...)` target variable `k` must be fresh; it appears in the input expression",
            Some("target variable"),
        );
        assert_error(
            "inverse_fourier(F + x, k, x)",
            Span::new(26, 27),
            "`inverse_fourier(...)` target variable `x` must be fresh; it appears in the input expression",
            Some("target variable"),
        );

        // Structural non-scalar first arguments: equations, vectors, matrices.
        assert_error(
            "laplace(x = 1, t, s)",
            Span::new(8, 13),
            "`laplace(...)` expects a scalar expression as its first argument, not an equation",
            Some("scalar expression"),
        );
        assert_error(
            "inverse_laplace(x = F, s, t)",
            Span::new(16, 21),
            "`inverse_laplace(...)` expects a scalar expression as its first argument, not an equation",
            Some("scalar expression"),
        );
        assert_error(
            "fourier(x == 1, x, k)",
            Span::new(10, 12),
            "`fourier(...)` expects a scalar expression as its first argument, not an equation",
            Some("scalar expression"),
        );
        assert_error(
            "laplace([1, 2], t, s)",
            Span::new(8, 14),
            "`laplace(...)` expects a scalar expression as its first argument, not a vector",
            Some("scalar expression"),
        );
        assert_error(
            "fourier([x, y], x, k)",
            Span::new(8, 14),
            "`fourier(...)` expects a scalar expression as its first argument, not a vector",
            Some("scalar expression"),
        );
        assert_error(
            "laplace([[1,2],[3,4]], t, s)",
            Span::new(8, 21),
            "`laplace(...)` expects a scalar expression as its first argument, not a matrix",
            Some("scalar expression"),
        );
    }

    #[test]
    fn parses_postfix_factorial_with_precedence_spans_and_nesting() {
        assert_eq!(
            expr("n!"),
            Expr::Factorial {
                expr: Box::new(Expr::Ident {
                    name: "n".into(),
                    span: Span::new(0, 1),
                }),
                span: Span::new(0, 2),
            }
        );
        assert_eq!(
            expr("n !"),
            Expr::Factorial {
                expr: Box::new(Expr::Ident {
                    name: "n".into(),
                    span: Span::new(0, 1),
                }),
                span: Span::new(0, 3),
            }
        );
        assert_eq!(
            expr("5!"),
            Expr::Factorial {
                expr: Box::new(Expr::Number {
                    value: "5".into(),
                    span: Span::new(0, 1),
                }),
                span: Span::new(0, 2),
            }
        );

        // -n! is -(n!), 2n! is 2*(n!), and n!^2 is (n!)^2.
        let Expr::Unary {
            op,
            expr: inner,
            span,
        } = expr("-n!")
        else {
            panic!("expected unary minus of factorial");
        };
        assert_eq!(op, UnaryOp::Neg);
        assert_eq!(span, Span::new(0, 3));
        assert!(matches!(
            *inner,
            Expr::Factorial { expr, span }
                if matches!(*expr, Expr::Ident { ref name, .. } if name == "n")
                    && span == Span::new(1, 3)
        ));

        let Expr::Binary { op, lhs, rhs, span } = expr("2n!") else {
            panic!("expected implicit multiplication");
        };
        assert_eq!(op, BinaryOp::ImplicitMul);
        assert_eq!(span, Span::new(0, 3));
        assert!(matches!(*lhs, Expr::Number { ref value, .. } if value == "2"));
        assert!(matches!(
            *rhs,
            Expr::Factorial { span, .. } if span == Span::new(1, 3)
        ));

        let Expr::Binary { op, lhs, rhs, span } = expr("n!^2") else {
            panic!("expected power of factorial");
        };
        assert_eq!(op, BinaryOp::Pow);
        assert_eq!(span, Span::new(0, 4));
        assert!(matches!(
            *lhs,
            Expr::Factorial { span, .. } if span == Span::new(0, 2)
        ));
        assert!(matches!(*rhs, Expr::Number { ref value, .. } if value == "2"));

        let Expr::Factorial {
            expr: outer_inner,
            span: outer_span,
        } = expr("(n!)!")
        else {
            panic!("expected iterated factorial");
        };
        assert_eq!(outer_span, Span::new(0, 5));
        assert!(matches!(
            *outer_inner,
            Expr::Factorial { ref expr, span }
                if span == Span::new(0, 4)
                    && matches!(**expr, Expr::Ident { ref name, .. } if name == "n")
        ));

        assert!(matches!(
            expr("factorial(n)"),
            Expr::Call { ref name, ref args, span }
                if name == "factorial" && args.len() == 1 && span == Span::new(0, 12)
        ));
        assert!(matches!(
            expr("(n; k)!"),
            Expr::Factorial { ref expr, span }
                if span == Span::new(0, 7)
                    && matches!(**expr, Expr::Call { ref name, .. } if name == "binom")
        ));
    }

    #[test]
    fn rejects_factorial_prefix_lone_double_and_non_scalar_operands() {
        assert_error(
            "!x",
            Span::new(0, 1),
            "`!` is a postfix factorial operator and cannot be used as a prefix",
            Some("`5!`"),
        );
        assert_error(
            "!",
            Span::new(0, 1),
            "`!` is a postfix factorial operator and cannot be used as a prefix",
            Some("`n!`"),
        );
        assert_error(
            "n!!",
            Span::new(0, 3),
            "double factorial `!!` is not supported",
            Some("factorial(n)*factorial(n-1)"),
        );
        for (input, kind) in [
            ("[1,2]!", "a vector"),
            ("[[1,2],[3,4]]!", "a matrix"),
            ("cross([1,2,3],[4,5,6])!", "a vector"),
        ] {
            let err = parse(input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert_eq!(err[0].span, Span::new(0, input.len()), "{input}");
            assert_eq!(
                err[0].message,
                format!("factorial expects a scalar expression, but the operand is {kind}"),
                "{input}"
            );
            assert!(
                err[0]
                    .hint
                    .as_deref()
                    .unwrap_or("")
                    .contains("scalar expression"),
                "{input}: {:?}",
                err[0].hint
            );
        }
        let cross_input = "[1,2,3] x [4,5,6]!";
        let start = cross_input.find("[4,5,6]").unwrap();
        assert_error(
            cross_input,
            Span::new(start, cross_input.len()),
            "factorial expects a scalar expression, but the operand is a vector",
            Some("scalar expression"),
        );
        let equation = Expr::Equation {
            lhs: Box::new(Expr::Ident {
                name: "x".into(),
                span: Span::new(0, 1),
            }),
            rhs: Box::new(Expr::Number {
                value: "1".into(),
                span: Span::new(2, 3),
            }),
            span: Span::new(0, 3),
        };
        assert_eq!(non_scalar_argument_kind(&equation), Some("an equation"));
        let diagnostic = factorial_operand_diagnostic(&equation, Span::new(0, 4))
            .expect("equations are rejected as factorial operands");
        assert!(diagnostic.message.contains("an equation"));
        let list = Expr::EquationList {
            equations: vec![equation],
            span: Span::new(0, 5),
        };
        assert!(factorial_operand_diagnostic(&list, Span::new(0, 6)).is_some());
    }

    #[test]
    fn parses_binomial_semicolon_shortcut_and_spans() {
        let Expr::Call { name, args, span } = expr("(n; k)") else {
            panic!("expected binom call");
        };
        assert_eq!(name, "binom");
        assert_eq!(span, Span::new(0, 6));
        assert_eq!(
            args,
            vec![
                Expr::Ident {
                    name: "n".into(),
                    span: Span::new(1, 2),
                },
                Expr::Ident {
                    name: "k".into(),
                    span: Span::new(4, 5),
                },
            ]
        );

        let Expr::Call { name, args, span } = expr("  ( n ; k )  ") else {
            panic!("expected binom call");
        };
        assert_eq!(name, "binom");
        assert_eq!(span, Span::new(2, 11));
        assert!(
            matches!(&args[0], Expr::Ident { name, span } if name == "n" && *span == Span::new(4, 5))
        );
        assert!(
            matches!(&args[1], Expr::Ident { name, span } if name == "k" && *span == Span::new(8, 9))
        );

        for input in [
            "(n + 1; 2)",
            "(5; 2 + 1)",
            "((1+2); 3)",
            "(binom(5, 2); 2)",
            "([1, 2]; 3)",
            "(x^2; y - 1)",
        ] {
            let parsed = parse(input);
            if input == "([1, 2]; 3)" {
                let err = parsed.unwrap_err();
                assert_eq!(err[0].span, Span::new(1, 7), "{input}");
                assert_eq!(
                    err[0].message, "`binom` expects scalar arguments, but argument 1 is a vector",
                    "{input}"
                );
                assert_eq!(
                    err[0].hint.as_deref(),
                    Some("write `binom(n, k)` with scalar arguments"),
                    "{input}"
                );
            } else {
                assert!(
                    matches!(
                        parsed,
                        Ok(Calculation::Expression(Expr::Call { ref name, ref args, .. }))
                            if name == "binom" && args.len() == 2
                    ),
                    "{input}: {parsed:?}"
                );
            }
        }
        let Expr::Call { args, .. } = expr("((1+2); 3)") else {
            panic!("expected binom call");
        };
        assert!(matches!(
            args[0],
            Expr::Binary {
                op: BinaryOp::Add,
                ..
            }
        ));
        assert!(matches!(args[1], Expr::Number { ref value, .. } if value == "3"));

        // Ordinary parentheses remain unchanged.
        assert!(matches!(
            expr("(n + 1)"),
            Expr::Binary { op: BinaryOp::Add, span, .. } if span == Span::new(0, 7)
        ));
        assert!(matches!(
            expr("(n)"),
            Expr::Ident { ref name, span } if name == "n" && span == Span::new(0, 3)
        ));
    }

    #[test]
    fn rejects_malformed_binomial_semicolon_forms() {
        assert_error(
            "(;2)",
            Span::new(1, 2),
            "binomial shortcut `(n; k)` requires an expression before `;`",
            Some("binom(n, k)"),
        );
        assert_error(
            "(;)",
            Span::new(1, 2),
            "binomial shortcut `(n; k)` requires an expression before `;`",
            Some("binom(n, k)"),
        );
        assert_error(
            "(1;)",
            Span::new(2, 3),
            "binomial shortcut `(n; k)` requires an expression after `;`",
            Some("binom(n, k)"),
        );
        assert_error(
            "(1;2;3)",
            Span::new(4, 5),
            "binomial shortcut `(n; k)` accepts exactly two parts separated by `;`",
            Some("one semicolon"),
        );
        assert_error(
            "(1,2;3)",
            Span::new(2, 3),
            "binomial shortcut `(n; k)` requires comma-free sides",
            Some("comma"),
        );
        assert_error(
            "(1;2,3)",
            Span::new(4, 5),
            "binomial shortcut `(n; k)` requires comma-free sides",
            Some("comma"),
        );
        assert_error(
            "1;2",
            Span::new(1, 2),
            "unexpected `;`: semicolons are only allowed inside a binomial coefficient `(n; k)`",
            Some("(5; 2)"),
        );
        assert_error(
            "binom(1;2)",
            Span::new(7, 8),
            "unexpected `;`: semicolons are only allowed inside a binomial coefficient `(n; k)`",
            Some("binom(n, k)"),
        );
        assert_error(
            "(1;2",
            Span::new(0, 1),
            "unclosed `(`",
            Some("matching `)`"),
        );
        assert_error("(1;", Span::new(0, 1), "unclosed `(`", Some("matching `)`"));
    }

    #[test]
    fn combinatorics_call_arities_and_non_scalar_arguments() {
        for (input, span, message, hint) in [
            (
                "binom(5)",
                Span::new(7, 8),
                "`binom` expects 2 arguments, found 1",
                "write `binom(n, k)`",
            ),
            (
                "binom(5, 2, 1)",
                Span::new(12, 13),
                "too many arguments to `binom`: expects 2 arguments, found 3",
                "write `binom(n, k)`",
            ),
            (
                "choose(5)",
                Span::new(8, 9),
                "`choose` expects 2 arguments, found 1",
                "write `choose(n, k)`",
            ),
            (
                "factorial()",
                Span::new(10, 11),
                "`factorial` expects 1 argument, found 0",
                "write `factorial(n)`",
            ),
            (
                "factorial(1, 2)",
                Span::new(13, 14),
                "too many arguments to `factorial`: expects 1 argument, found 2",
                "write `factorial(n)`",
            ),
            (
                "multinomial()",
                Span::new(12, 13),
                "`multinomial` expects at least 2 arguments, found 0",
                "write `multinomial(k1, k2, ...)`",
            ),
            (
                "multinomial(5)",
                Span::new(13, 14),
                "`multinomial` expects at least 2 arguments, found 1",
                "write `multinomial(k1, k2, ...)`",
            ),
            (
                "perm(5)",
                Span::new(6, 7),
                "`perm` expects 2 arguments, found 1",
                "write `perm(n, k)`",
            ),
            (
                "arrangements(5)",
                Span::new(14, 15),
                "`arrangements` expects 2 arguments, found 1",
                "write `arrangements(n, k)`",
            ),
            (
                "falling_factorial(5)",
                Span::new(19, 20),
                "`falling_factorial` expects 2 arguments, found 1",
                "write `falling_factorial(n, k)`",
            ),
            (
                "rising_factorial(5)",
                Span::new(18, 19),
                "`rising_factorial` expects 2 arguments, found 1",
                "write `rising_factorial(n, k)`",
            ),
            (
                "gamma()",
                Span::new(6, 7),
                "`gamma` expects 1 argument, found 0",
                "write `gamma(x)`",
            ),
            (
                "gamma(1, 2)",
                Span::new(9, 10),
                "too many arguments to `gamma`: expects 1 argument, found 2",
                "write `gamma(x)`",
            ),
        ] {
            assert_error(input, span, message, Some(hint));
        }

        for (input, span, name, position, kind, signature) in [
            (
                "binom([1,2], 2)",
                Span::new(6, 11),
                "binom",
                1,
                "a vector",
                "binom(n, k)",
            ),
            (
                "choose(5, [[1,2],[3,4]])",
                Span::new(10, 23),
                "choose",
                2,
                "a matrix",
                "choose(n, k)",
            ),
            (
                "factorial([1,2])",
                Span::new(10, 15),
                "factorial",
                1,
                "a vector",
                "factorial(n)",
            ),
            (
                "multinomial(3, [1,2])",
                Span::new(15, 20),
                "multinomial",
                2,
                "a vector",
                "multinomial(k1, k2, ...)",
            ),
            (
                "perm([1,2], 2)",
                Span::new(5, 10),
                "perm",
                1,
                "a vector",
                "perm(n, k)",
            ),
            (
                "arrangements(5, [[1,2],[3,4]])",
                Span::new(16, 29),
                "arrangements",
                2,
                "a matrix",
                "arrangements(n, k)",
            ),
            (
                "falling_factorial([1,2], 2)",
                Span::new(18, 23),
                "falling_factorial",
                1,
                "a vector",
                "falling_factorial(n, k)",
            ),
            (
                "rising_factorial(5, [1,2])",
                Span::new(20, 25),
                "rising_factorial",
                2,
                "a vector",
                "rising_factorial(n, k)",
            ),
            (
                "gamma([1,2])",
                Span::new(6, 11),
                "gamma",
                1,
                "a vector",
                "gamma(x)",
            ),
        ] {
            assert_error(
                input,
                span,
                &format!("`{name}` expects scalar arguments, but argument {position} is {kind}"),
                Some(&format!("write `{signature}` with scalar arguments")),
            );
        }
        let non_scalar = parse("binom(cross([1,2,3],[4,5,6]), 2)").unwrap_err();
        assert_eq!(non_scalar[0].span, Span::new(6, 28));
        assert!(non_scalar[0].message.contains("a vector"));
    }

    #[test]
    fn combinatorics_free_variables_and_gamma_stays_an_ordinary_variable() {
        let variables = expression_free_variables(&expr("n! + (a; b)"));
        assert_eq!(
            variables,
            vec![
                ("a".to_string(), Span::new(6, 7)),
                ("b".to_string(), Span::new(9, 10)),
                ("n".to_string(), Span::new(0, 1)),
            ]
        );
        let variables = expression_free_variables(&expr("gamma*x"));
        assert_eq!(
            variables,
            vec![
                ("gamma".to_string(), Span::new(0, 5)),
                ("x".to_string(), Span::new(6, 7)),
            ]
        );

        let Calculation::Assignment { name, value, span } = parse("γ = 2").unwrap() else {
            panic!("expected Greek assignment");
        };
        assert_eq!(name, "gamma");
        assert_eq!(span, Span::new(0, 6));
        assert!(matches!(value, Expr::Number { ref value, .. } if value == "2"));

        let Calculation::ConstantDeclaration { name, .. } = parse("gamma = const").unwrap() else {
            panic!("gamma must stay usable as a constant name");
        };
        assert_eq!(name, "gamma");
        assert!(matches!(
            expr("gamma"),
            Expr::Ident { ref name, .. } if name == "gamma"
        ));
        assert!(matches!(
            expr("γ"),
            Expr::Ident { ref name, .. } if name == "gamma"
        ));
        assert!(matches!(
            expr("gamma(5)"),
            Expr::Call { ref name, ref args, .. } if name == "gamma" && args.len() == 1
        ));
        assert!(matches!(
            expr("gamma*x"),
            Expr::Binary {
                op: BinaryOp::Mul,
                ..
            }
        ));
        assert!(matches!(
            expr("gamma x"),
            Expr::Binary {
                op: BinaryOp::ImplicitMul,
                ..
            }
        ));

        for name in [
            "binom",
            "choose",
            "factorial",
            "multinomial",
            "perm",
            "arrangements",
            "falling_factorial",
            "rising_factorial",
            "binomial",
        ] {
            for input in [format!("{name} = 5"), format!("{name} = const")] {
                let err = parse(&input).unwrap_err();
                assert_eq!(err.len(), 1, "{input}");
                assert!(
                    err[0].message.contains("built-in or reserved"),
                    "{input}: {:?}",
                    err[0].message
                );
            }
        }
    }
}
