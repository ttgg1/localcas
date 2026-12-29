use crate::mathlang::ast::Calculation;
use crate::mathlang::diagnostics::{Diagnostic, Span};
use crate::mathlang::lexer::{lex, Token, TokenKind};
use crate::mathlang::names::{is_imaginary_unit_name, is_reserved_constant_name};

use self::helpers::{
    imaginary_unit_assignment_diagnostic, imaginary_unit_constant_diagnostic, leftover_diagnostic,
    physical_constant_binding_diagnostic, reserved_binding_diagnostic,
};
use self::ode::has_top_level_ode_syntax;
use self::pde::{has_top_level_pde_equation, single_equals_pde_diagnostic};
use self::plot_prefix::is_prefix_plot_input;
use crate::mathlang::names::{is_physical_constant_alias, is_physical_constant_slug};

mod calculus;
mod core;
mod helpers;
pub(crate) use helpers::expression_free_variables;
mod literals;
mod numerics;
mod ode;
mod pde;
mod plot_prefix;
mod transforms;
mod units;

#[cfg(test)]
mod tests;

/// Parse one strict friendly unit expression (for example `m/s^2` or
/// `J/(kg K)`) into its canonical factor representation.
pub fn parse_unit(input: &str) -> Result<crate::mathlang::units::UnitExpr, Vec<Diagnostic>> {
    let tokens = lex(input)?;
    if tokens.is_empty() {
        return Err(vec![Diagnostic {
            span: Span::new(0, input.len()),
            message: "empty unit expression".to_string(),
            hint: Some("write a unit such as `m` or `kg m/s^2`".to_string()),
        }]);
    }
    let mut parser = Parser::for_slice(tokens, input.len());
    let (unit, _span) = parser
        .parse_unit_expression(units::UnitParseMode::Strict)
        .map_err(|diagnostic| vec![diagnostic])?;
    if let Some(token) = parser.peek() {
        return Err(vec![leftover_diagnostic(token)]);
    }
    Ok(unit)
}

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

    if let Some((label, span, next_index)) = leading_physical_constant_target(&tokens) {
        if matches!(
            tokens.get(next_index).map(|token| &token.kind),
            Some(TokenKind::Equals)
        ) {
            let is_constant_declaration = tokens.len() == next_index + 2
                && matches!(
                    tokens.get(next_index + 1).map(|token| &token.kind),
                    Some(TokenKind::Ident(name)) if name == "const"
                );
            if is_constant_declaration {
                return Err(vec![Diagnostic {
                    span,
                    message: format!(
                        "physical constant expression `{label}` cannot be declared as a constant"
                    ),
                    hint: Some("choose another constant name, e.g. `phi = const`".to_string()),
                }]);
            }
            return Err(vec![Diagnostic {
                span,
                message: format!(
                    "physical constant expression `{label}` cannot be used as an assignment target"
                ),
                hint: Some(format!(
                    "assign to a plain variable name, or use `{label}` directly in an expression"
                )),
            }]);
        }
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

    let mut parser = Parser::for_slice(tokens, input.len());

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
        let value = parser
            .parse_expr_with_conversion()
            .map_err(|diagnostic| vec![diagnostic])?;
        if let Some(token) = parser.peek() {
            return Err(vec![leftover_diagnostic(token)]);
        }
        let span = Span::new(name_token.span.start, value.span().end);
        return Ok(Calculation::Assignment { name, value, span });
    }

    if !assignment && is_prefix_plot_input(&parser.tokens) {
        let expr = parser
            .parse_plot_prefix()
            .map_err(|diagnostic| vec![diagnostic])?;
        return Ok(Calculation::Expression(expr));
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

    if !assignment && has_top_level_double_equals(&parser.tokens) {
        let expr = parser
            .parse_equation_auto_solve()
            .map_err(|diagnostic| vec![diagnostic])?;
        return Ok(Calculation::Expression(expr));
    }

    let expr = parser
        .parse_expr_with_conversion()
        .map_err(|diagnostic| vec![diagnostic])?;

    if let Some(token) = parser.peek() {
        return Err(vec![leftover_diagnostic(token)]);
    }

    Ok(Calculation::Expression(expr))
}

pub(super) struct Parser {
    pub(super) tokens: Vec<Token>,
    pub(super) pos: usize,
    pub(super) input_len: usize,
    pub(super) stop_at_differential: bool,
    pub(super) stop_adjacent_numbers: bool,
    pub(super) allow_prime: bool,
}

pub(super) type ParseResult<T> = Result<T, Diagnostic>;

impl Parser {
    /// Construct a parser over a token slice, using default parser flags.
    pub(super) fn for_slice(tokens: Vec<Token>, input_len: usize) -> Self {
        Self {
            tokens,
            pos: 0,
            input_len,
            stop_at_differential: false,
            stop_adjacent_numbers: false,
            allow_prime: false,
        }
    }

    pub(super) fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    pub(super) fn peek_kind(&self) -> Option<&TokenKind> {
        self.peek().map(|token| &token.kind)
    }

    pub(super) fn peek_at(&self, offset: usize) -> Option<&Token> {
        self.tokens.get(self.pos + offset)
    }

    pub(super) fn peek_kind_at(&self, offset: usize) -> Option<&TokenKind> {
        self.peek_at(offset).map(|token| &token.kind)
    }

    pub(super) fn advance(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.pos).cloned();
        if token.is_some() {
            self.pos += 1;
        }
        token
    }

    pub(super) fn eof_span(&self) -> Span {
        Span::new(self.input_len, self.input_len)
    }

    pub(super) fn physical_constant_role_diagnostic(&self, role: &str) -> Option<Diagnostic> {
        let hash = self.peek()?;
        if !matches!(hash.kind, TokenKind::Hash) {
            return None;
        }
        let start = hash.span.start;
        let mut end = hash.span.end;
        let mut label = "#".to_string();
        if let Some(next) = self.peek_at(1) {
            if next.span.start == hash.span.end {
                if let TokenKind::Ident(name) = &next.kind {
                    label = format!("#{name}");
                    end = next.span.end;
                }
            }
        }
        Some(physical_constant_binding_diagnostic(
            &label,
            Span::new(start, end),
            role,
        ))
    }
}

fn has_top_level_double_equals(tokens: &[Token]) -> bool {
    let mut depth = 0usize;
    for token in tokens {
        match token.kind {
            TokenKind::LParen | TokenKind::LBracket => depth += 1,
            TokenKind::RParen | TokenKind::RBracket => depth = depth.saturating_sub(1),
            TokenKind::DoubleEquals if depth == 0 => return true,
            _ => {}
        }
    }
    false
}

/// Inspect a leading `#name` physical-constant atom for illegal assignment or
/// `const` declaration target diagnostics. Returns the label, atom span, and
/// the token index immediately after the atom.
fn leading_physical_constant_target(tokens: &[Token]) -> Option<(String, Span, usize)> {
    let hash = tokens.first()?;
    if !matches!(hash.kind, TokenKind::Hash) {
        return None;
    }
    let next = tokens.get(1)?;
    if next.span.start != hash.span.end {
        return None;
    }
    let (name, end, next_index) = match &next.kind {
        TokenKind::Ident(name) if next.lexeme.is_ascii() => (name.clone(), next.span.end, 2usize),
        TokenKind::Number(digits) if digits.chars().all(|ch| ch.is_ascii_digit()) => {
            let suffix = tokens.get(2)?;
            if suffix.span.start != next.span.end || !suffix.lexeme.starts_with('_') {
                return None;
            }
            let TokenKind::Ident(suffix_name) = &suffix.kind else {
                return None;
            };
            if !suffix.lexeme.is_ascii() {
                return None;
            }
            (format!("{digits}{suffix_name}"), suffix.span.end, 3usize)
        }
        _ => return None,
    };
    if !(is_physical_constant_alias(&name) || is_physical_constant_slug(&name)) {
        return None;
    }
    Some((
        format!("#{name}"),
        Span::new(hash.span.start, end),
        next_index,
    ))
}

impl Parser {
    pub(super) fn expect_binding_ident(&mut self, what: &str, role: &str) -> ParseResult<String> {
        if let Some(diagnostic) = self.physical_constant_role_diagnostic(role) {
            return Err(diagnostic);
        }
        match self.advance() {
            Some(Token {
                kind: TokenKind::Ident(name),
                span,
                ..
            }) => {
                if let Some(diagnostic) = reserved_binding_diagnostic(&name, span, role) {
                    Err(diagnostic)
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

    pub(super) fn expect_token(&mut self, kind: TokenKind, what: &str) -> ParseResult<Token> {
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

    pub(super) fn expect_after_open(&self, open: &Token) -> ParseResult<()> {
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

    pub(super) fn unclosed_paren(&self, open_span: Span) -> Diagnostic {
        Diagnostic {
            span: open_span,
            message: "unclosed `(`".to_string(),
            hint: Some("add a matching `)`".to_string()),
        }
    }

    pub(super) fn unclosed_bracket(&self, open_span: Span) -> Diagnostic {
        Diagnostic {
            span: open_span,
            message: "unclosed `[`".to_string(),
            hint: Some("add a matching `]`".to_string()),
        }
    }
}
