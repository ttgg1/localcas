use crate::mathlang::diagnostics::{Diagnostic, Span};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Number(String),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Cross,
    Comma,
    Semicolon,
    Bang,
    DotDot,
    Arrow,
    Equals,
    DoubleEquals,
    Prime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub lexeme: String,
    pub span: Span,
}

pub fn lex(input: &str) -> Result<Vec<Token>, Vec<Diagnostic>> {
    let chars: Vec<(usize, char)> = input.char_indices().collect();
    let mut tokens = Vec::new();
    let mut diagnostics = Vec::new();
    let mut i = 0;

    while i < chars.len() {
        let (start, ch) = chars[i];

        if ch.is_whitespace() {
            i += 1;
            continue;
        }

        if ch == '-' && char_at(&chars, i + 1) == Some('>') {
            let end = byte_end(&chars, input, i + 2);
            tokens.push(Token {
                kind: TokenKind::Arrow,
                lexeme: "->".to_string(),
                span: Span::new(start, end),
            });
            i += 2;
            continue;
        }

        if ch == '=' && char_at(&chars, i + 1) == Some('=') {
            let end = byte_end(&chars, input, i + 2);
            tokens.push(Token {
                kind: TokenKind::DoubleEquals,
                lexeme: "==".to_string(),
                span: Span::new(start, end),
            });
            i += 2;
            continue;
        }

        if ch == '.' {
            if char_at(&chars, i + 1) == Some('.') {
                let end = byte_end(&chars, input, i + 2);
                tokens.push(Token {
                    kind: TokenKind::DotDot,
                    lexeme: "..".to_string(),
                    span: Span::new(start, end),
                });
                i += 2;
                continue;
            }
            if char_at(&chars, i + 1).is_some_and(|c| c.is_ascii_digit()) {
                let (next_i, lexeme) = scan_number(input, &chars, i);
                tokens.push(Token {
                    kind: TokenKind::Number(lexeme.to_string()),
                    lexeme: lexeme.to_string(),
                    span: Span::new(start, byte_end(&chars, input, next_i)),
                });
                i = next_i;
                continue;
            }
        }

        let kind = match ch {
            '+' => Some(TokenKind::Plus),
            '-' => Some(TokenKind::Minus),
            '*' => Some(TokenKind::Star),
            '/' => Some(TokenKind::Slash),
            '^' => Some(TokenKind::Caret),
            '(' => Some(TokenKind::LParen),
            ')' => Some(TokenKind::RParen),
            '[' => Some(TokenKind::LBracket),
            ']' => Some(TokenKind::RBracket),
            '×' => Some(TokenKind::Cross),
            ',' => Some(TokenKind::Comma),
            ';' => Some(TokenKind::Semicolon),
            '!' => Some(TokenKind::Bang),
            '=' => Some(TokenKind::Equals),
            '\'' => Some(TokenKind::Prime),
            c if c.is_ascii_digit() => {
                let (next_i, lexeme) = scan_number(input, &chars, i);
                tokens.push(Token {
                    kind: TokenKind::Number(lexeme.to_string()),
                    lexeme: lexeme.to_string(),
                    span: Span::new(start, byte_end(&chars, input, next_i)),
                });
                i = next_i;
                continue;
            }
            c if is_ident_start(c) => {
                let mut normalized = String::new();
                while i < chars.len() && is_ident_continue(chars[i].1) {
                    let c = chars[i].1;
                    match normalize_greek(c) {
                        Some(name) => normalized.push_str(name),
                        None => normalized.push(c),
                    }
                    i += 1;
                }
                let end = byte_end(&chars, input, i);
                tokens.push(Token {
                    kind: TokenKind::Ident(normalized),
                    lexeme: input[start..end].to_string(),
                    span: Span::new(start, end),
                });
                continue;
            }
            _ => None,
        };

        match kind {
            Some(kind) => {
                let end = start + ch.len_utf8();
                tokens.push(Token {
                    kind,
                    lexeme: ch.to_string(),
                    span: Span::new(start, end),
                });
                i += 1;
            }
            None => {
                let end = start + ch.len_utf8();
                diagnostics.push(Diagnostic {
                    span: Span::new(start, end),
                    message: format!("unexpected character `{ch}`"),
                    hint: None,
                });
                i += 1;
            }
        }
    }

    if diagnostics.is_empty() {
        Ok(tokens)
    } else {
        Err(diagnostics)
    }
}

fn char_at(chars: &[(usize, char)], index: usize) -> Option<char> {
    chars.get(index).map(|&(_, ch)| ch)
}

fn byte_end(chars: &[(usize, char)], input: &str, next_index: usize) -> usize {
    chars
        .get(next_index)
        .map(|&(byte_index, _)| byte_index)
        .unwrap_or(input.len())
}

fn scan_number<'a>(
    input: &'a str,
    chars: &[(usize, char)],
    start_index: usize,
) -> (usize, &'a str) {
    let mut i = start_index;
    let mut has_dot = false;

    if chars[i].1 == '.' {
        has_dot = true;
        i += 1;
    }

    while i < chars.len() && chars[i].1.is_ascii_digit() {
        i += 1;
    }

    if !has_dot
        && char_at(chars, i) == Some('.')
        && char_at(chars, i + 1).is_some_and(|c| c.is_ascii_digit())
    {
        i += 1;
        while i < chars.len() && chars[i].1.is_ascii_digit() {
            i += 1;
        }
    }

    if matches!(char_at(chars, i), Some('e' | 'E')) {
        let mut j = i + 1;
        if matches!(char_at(chars, j), Some('+' | '-')) {
            j += 1;
        }
        if char_at(chars, j).is_some_and(|c| c.is_ascii_digit()) {
            i = j + 1;
            while i < chars.len() && chars[i].1.is_ascii_digit() {
                i += 1;
            }
        }
    }

    let start = chars[start_index].0;
    let end = byte_end(chars, input, i);
    (i, &input[start..end])
}

fn is_ident_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_' || normalize_greek(ch).is_some()
}

fn is_ident_continue(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || normalize_greek(ch).is_some()
}

fn normalize_greek(ch: char) -> Option<&'static str> {
    match ch {
        'α' => Some("alpha"),
        'β' => Some("beta"),
        'γ' => Some("gamma"),
        'δ' => Some("delta"),
        'ε' => Some("epsilon"),
        'ζ' => Some("zeta"),
        'η' => Some("eta"),
        'θ' => Some("theta"),
        'ι' => Some("iota"),
        'κ' => Some("kappa"),
        'λ' => Some("lambda"),
        'μ' => Some("mu"),
        'ν' => Some("nu"),
        'ξ' => Some("xi"),
        'ο' => Some("omicron"),
        'π' => Some("pi"),
        'ρ' => Some("rho"),
        'σ' | 'ς' => Some("sigma"),
        'τ' => Some("tau"),
        'υ' => Some("upsilon"),
        'φ' => Some("phi"),
        'χ' => Some("chi"),
        'ψ' => Some("psi"),
        'ω' => Some("omega"),
        'Σ' => Some("sum"),
        '∏' => Some("prod"),
        '∞' => Some("inf"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mathlang::diagnostics::Span;

    #[test]
    fn lexes_arithmetic_with_spans() {
        let toks = lex("2x + 3").unwrap();
        let kinds: Vec<_> = toks.iter().map(|t| t.kind.clone()).collect();
        assert_eq!(
            kinds,
            vec![
                TokenKind::Number("2".into()),
                TokenKind::Ident("x".into()),
                TokenKind::Plus,
                TokenKind::Number("3".into())
            ]
        );
        assert_eq!(toks[1].span, Span::new(1, 2));
    }

    #[test]
    fn normalizes_greek_constants_and_operators() {
        let toks = lex("π + dθ, 1..2 -> x = ∞").unwrap();
        assert_eq!(toks[0].kind, TokenKind::Ident("pi".into()));
        assert_eq!(toks[2].kind, TokenKind::Ident("dtheta".into()));
        assert_eq!(toks[2].lexeme, "dθ");
        assert!(toks.iter().any(|t| t.kind == TokenKind::DotDot));
        assert!(toks.iter().any(|t| t.kind == TokenKind::Arrow));
        assert!(toks
            .iter()
            .any(|t| t.kind == TokenKind::Ident("inf".into())));
    }

    #[test]
    fn lexes_scientific_numbers_and_rejects_unknown_chars() {
        assert_eq!(
            lex("1.5e-3").unwrap()[0].kind,
            TokenKind::Number("1.5e-3".into())
        );
        let err = lex("x @ y").unwrap_err();
        assert_eq!(err[0].span, Span::new(2, 3));
    }

    #[test]
    fn normalizes_sum_product_and_greek_identifiers() {
        let toks = lex("Σ ∏ v_0 αβγ").unwrap();
        assert_eq!(toks[0].kind, TokenKind::Ident("sum".into()));
        assert_eq!(toks[1].kind, TokenKind::Ident("prod".into()));
        assert_eq!(toks[2].kind, TokenKind::Ident("v_0".into()));
        assert_eq!(toks[3].kind, TokenKind::Ident("alphabetagamma".into()));
        assert_eq!(toks[3].lexeme, "αβγ");
    }

    #[test]
    fn lexes_brackets_and_unicode_cross() {
        let toks = lex("[1, 2] × [3]").unwrap();
        let kinds: Vec<_> = toks.iter().map(|t| t.kind.clone()).collect();
        assert_eq!(
            kinds,
            vec![
                TokenKind::LBracket,
                TokenKind::Number("1".into()),
                TokenKind::Comma,
                TokenKind::Number("2".into()),
                TokenKind::RBracket,
                TokenKind::Cross,
                TokenKind::LBracket,
                TokenKind::Number("3".into()),
                TokenKind::RBracket,
            ]
        );
        assert_eq!(toks[5].lexeme, "×");
        assert_eq!(toks[5].span, Span::new(7, 9));
    }

    #[test]
    fn lexes_prime_and_double_equals_tokens() {
        let toks = lex("y'' == k*y").unwrap();
        let kinds: Vec<_> = toks.iter().map(|t| t.kind.clone()).collect();
        assert_eq!(
            kinds,
            vec![
                TokenKind::Ident("y".into()),
                TokenKind::Prime,
                TokenKind::Prime,
                TokenKind::DoubleEquals,
                TokenKind::Ident("k".into()),
                TokenKind::Star,
                TokenKind::Ident("y".into()),
            ]
        );
        assert_eq!(toks[1].span, Span::new(1, 2));
        assert_eq!(toks[3].span, Span::new(4, 6));
        // Factorial `!` is a postfix token, not a prime token.
        let toks = lex("y!").unwrap();
        assert_eq!(
            toks.iter().map(|t| t.kind.clone()).collect::<Vec<_>>(),
            vec![TokenKind::Ident("y".into()), TokenKind::Bang]
        );
        assert_eq!(toks[1].span, Span::new(1, 2));
        assert_eq!(toks[1].lexeme, "!");
    }

    #[test]
    fn lexes_factorial_and_binomial_semicolon_tokens() {
        let toks = lex("(n; k)!").unwrap();
        assert_eq!(
            toks.iter().map(|t| t.kind.clone()).collect::<Vec<_>>(),
            vec![
                TokenKind::LParen,
                TokenKind::Ident("n".into()),
                TokenKind::Semicolon,
                TokenKind::Ident("k".into()),
                TokenKind::RParen,
                TokenKind::Bang,
            ]
        );
        let semicolon = toks
            .iter()
            .find(|t| t.kind == TokenKind::Semicolon)
            .expect("semicolon token");
        assert_eq!(semicolon.span, Span::new(2, 3));
        assert_eq!(semicolon.lexeme, ";");
        let bang = toks
            .iter()
            .find(|t| t.kind == TokenKind::Bang)
            .expect("bang token");
        assert_eq!(bang.span, Span::new(6, 7));
        assert_eq!(bang.lexeme, "!");
    }

    #[test]
    fn reports_one_diagnostic_per_unknown_character_with_byte_spans() {
        let err = lex("x @ π").unwrap_err();
        assert_eq!(err.len(), 1);
        assert_eq!(err[0].span, Span::new(2, 3));

        let err = lex("π @@@").unwrap_err();
        assert_eq!(err.len(), 3);
        assert_eq!(err[0].span, Span::new(3, 4));
        assert_eq!(err[2].span, Span::new(5, 6));
    }
}
