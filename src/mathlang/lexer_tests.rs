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
fn lexes_unicode_unit_symbols_without_breaking_greek_normalization() {
    let toks = lex("Ω Å °C °F ° µm μm μ").unwrap();
    assert_eq!(toks[0].kind, TokenKind::Ident("ohm".into()));
    assert_eq!(toks[0].lexeme, "Ω");
    assert_eq!(toks[1].kind, TokenKind::Ident("angstrom".into()));
    assert_eq!(toks[1].lexeme, "Å");
    assert_eq!(toks[2].kind, TokenKind::Ident("degC".into()));
    assert_eq!(toks[2].lexeme, "°C");
    assert_eq!(toks[3].kind, TokenKind::Ident("degF".into()));
    assert_eq!(toks[3].lexeme, "°F");
    assert_eq!(toks[4].kind, TokenKind::Ident("deg".into()));
    assert_eq!(toks[4].lexeme, "°");
    assert_eq!(toks[5].kind, TokenKind::Ident("mum".into()));
    assert_eq!(toks[5].lexeme, "µm");
    assert_eq!(toks[6].kind, TokenKind::Ident("mum".into()));
    assert_eq!(toks[6].lexeme, "μm");
    // Greek μ normalization is preserved for ordinary variables.
    assert_eq!(toks[7].kind, TokenKind::Ident("mu".into()));
    assert_eq!(toks[7].lexeme, "μ");
    assert_eq!(toks[7].span.start, "Ω Å °C °F ° µm μm ".len());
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

#[test]
fn lexes_hash_tokens_for_physical_constants() {
    let toks = lex("#c + #m_e * #Planck").unwrap();
    let kinds: Vec<_> = toks.iter().map(|t| t.kind.clone()).collect();
    assert_eq!(
        kinds,
        vec![
            TokenKind::Hash,
            TokenKind::Ident("c".into()),
            TokenKind::Plus,
            TokenKind::Hash,
            TokenKind::Ident("m_e".into()),
            TokenKind::Star,
            TokenKind::Hash,
            TokenKind::Ident("Planck".into()),
        ]
    );
    assert_eq!(toks[0].lexeme, "#");
    assert_eq!(toks[0].span, Span::new(0, 1));
    assert_eq!(toks[1].span, Span::new(1, 2));
    assert_eq!(toks[3].span, Span::new(5, 6));
    assert_eq!(toks[4].span, Span::new(6, 9));

    // `#` is not a comment or general operator; whitespace/double hashes are
    // still tokenized so the parser can produce positioned diagnostics.
    let toks = lex("# c ##").unwrap();
    assert_eq!(
        toks.iter().map(|t| t.kind.clone()).collect::<Vec<_>>(),
        vec![
            TokenKind::Hash,
            TokenKind::Ident("c".into()),
            TokenKind::Hash,
            TokenKind::Hash,
        ]
    );
}
