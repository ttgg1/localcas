use super::helpers::*;
use super::ParseResult;
use super::Parser;
use crate::mathlang::ast::*;
use crate::mathlang::diagnostics::{Diagnostic, Span};
use crate::mathlang::lexer::{Token, TokenKind};

impl Parser {
    pub(super) fn parse_bracket_literal(&mut self, open: Token) -> ParseResult<Expr> {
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
            Some(_) if self.bracket_has_top_level_semicolon() => self.parse_semicolon_matrix(open),
            Some(_) => self.parse_vector(open),
        }
    }

    pub(super) fn bracket_has_top_level_semicolon(&self) -> bool {
        let mut depth = 0usize;
        for token in &self.tokens[self.pos..] {
            match token.kind {
                TokenKind::LParen | TokenKind::LBracket => depth += 1,
                TokenKind::RParen => depth = depth.saturating_sub(1),
                TokenKind::RBracket => {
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

    pub(super) fn parse_semicolon_matrix(&mut self, open: Token) -> ParseResult<Expr> {
        let previous_guard = self.stop_adjacent_numbers;
        self.stop_adjacent_numbers = true;
        let result = self.parse_semicolon_matrix_inner(open);
        self.stop_adjacent_numbers = previous_guard;
        result
    }

    pub(super) fn parse_semicolon_matrix_inner(&mut self, open: Token) -> ParseResult<Expr> {
        let mut rows: Vec<Vec<Expr>> = Vec::new();
        loop {
            let (row, row_span) = self.parse_semicolon_row(&open)?;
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
                            "write rows with the same number of entries, e.g. `[1, 2; 3, 4]`"
                                .to_string(),
                        ),
                    });
                }
            }
            rows.push(row);

            match self.peek() {
                None => return Err(self.unclosed_bracket(open.span)),
                Some(token) if matches!(token.kind, TokenKind::RBracket) => {
                    let end = token.span.end;
                    self.advance();
                    return Ok(Expr::Matrix {
                        rows,
                        span: Span::new(open.span.start, end),
                    });
                }
                Some(token) if matches!(token.kind, TokenKind::Semicolon) => {
                    let semicolon_span = token.span;
                    self.advance();
                    match self.peek() {
                        None => return Err(self.unclosed_bracket(open.span)),
                        Some(token) if matches!(token.kind, TokenKind::RBracket) => {
                            return Err(Diagnostic {
                                span: semicolon_span,
                                message: "expected matrix row after `;`, found `]`".to_string(),
                                hint: Some(
                                    "remove the trailing semicolon or add another row".to_string(),
                                ),
                            });
                        }
                        Some(_) => {}
                    }
                }
                Some(_) => unreachable!("semicolon row parser stops only at `;` or `]`"),
            }
        }
    }

    pub(super) fn parse_semicolon_row(&mut self, open: &Token) -> ParseResult<(Vec<Expr>, Span)> {
        let empty_row_hint = "write at least one entry per row, e.g. `[1, 2; 3, 4]`";
        match self.peek() {
            None => return Err(self.unclosed_bracket(open.span)),
            Some(token) if matches!(token.kind, TokenKind::Semicolon | TokenKind::RBracket) => {
                return Err(Diagnostic {
                    span: token.span,
                    message: "matrix row cannot be empty".to_string(),
                    hint: Some(empty_row_hint.to_string()),
                });
            }
            Some(token) if matches!(token.kind, TokenKind::Comma) => {
                return Err(Diagnostic {
                    span: token.span,
                    message: "expected matrix entry, found `,`".to_string(),
                    hint: Some(
                        "write matrix entries separated by commas, e.g. `[1, 2; 3, 4]`".to_string(),
                    ),
                });
            }
            Some(_) => {}
        }

        let row_start = self
            .peek()
            .expect("checked row starts with a token")
            .span
            .start;
        let mut items = Vec::new();
        loop {
            let item = self.parse_expr()?;
            if is_vector_valued(&item) || is_matrix_shaped(&item) {
                return Err(Diagnostic {
                    span: item.span(),
                    message: "matrix entries must be scalar expressions; nested vectors and matrices are not supported"
                        .to_string(),
                    hint: Some("use scalar entries such as `[1, 2; 3, 4]`".to_string()),
                });
            }
            items.push(item);

            match self.peek() {
                None => return Err(self.unclosed_bracket(open.span)),
                Some(token) if matches!(token.kind, TokenKind::Comma) => {
                    self.advance();
                    match self.peek() {
                        None => return Err(self.unclosed_bracket(open.span)),
                        Some(token) if matches!(token.kind, TokenKind::Comma) => {
                            return Err(Diagnostic {
                                span: token.span,
                                message: "expected matrix entry, found `,`".to_string(),
                                hint: Some(
                                    "write matrix entries separated by commas, e.g. `[1, 2; 3, 4]`"
                                        .to_string(),
                                ),
                            });
                        }
                        Some(token)
                            if matches!(token.kind, TokenKind::Semicolon | TokenKind::RBracket) =>
                        {
                            return Err(Diagnostic {
                                span: token.span,
                                message: format!(
                                    "expected matrix entry after `,`, found `{}`",
                                    token.lexeme
                                ),
                                hint: Some(
                                    "remove the trailing comma or add another entry".to_string(),
                                ),
                            });
                        }
                        Some(_) => {}
                    }
                }
                Some(token) if matches!(token.kind, TokenKind::Semicolon | TokenKind::RBracket) => {
                    let end = items.last().expect("row has at least one entry").span().end;
                    return Ok((items, Span::new(row_start, end)));
                }
                Some(token) => {
                    return Err(Diagnostic {
                        span: token.span,
                        message: format!(
                            "expected `,`, `;`, or `]` in matrix row, found `{}`",
                            token.lexeme
                        ),
                        hint: Some(
                            "separate entries with commas and rows with semicolons, e.g. `[1, 2; 3, 4]`"
                                .to_string(),
                        ),
                    });
                }
            }
        }
    }

    pub(super) fn parse_matrix_literal(&mut self, open: Token) -> ParseResult<Expr> {
        let previous_guard = self.stop_adjacent_numbers;
        self.stop_adjacent_numbers = true;
        let result = self.parse_matrix_inner(open);
        self.stop_adjacent_numbers = previous_guard;
        result
    }

    pub(super) fn parse_matrix_inner(&mut self, open: Token) -> ParseResult<Expr> {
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
                        Some(token) if matches!(token.kind, TokenKind::Semicolon) => {
                            return Err(nested_matrix_semicolon_diagnostic(token.span));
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

    pub(super) fn parse_matrix_row(&mut self, open: Token) -> ParseResult<(Vec<Expr>, Span)> {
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
                Some(token) if matches!(token.kind, TokenKind::Semicolon) => {
                    return Err(nested_matrix_semicolon_diagnostic(token.span));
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

    pub(super) fn parse_vector(&mut self, open: Token) -> ParseResult<Expr> {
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
}
