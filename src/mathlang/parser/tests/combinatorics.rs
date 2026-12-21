use super::*;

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
        "unexpected `;`: semicolons separate matrix rows inside `[...]` and delimit the binomial shortcut `(n; k)`",
        Some("`[1, 2; 3, 4]`"),
    );
    assert_error(
        "binom(1;2)",
        Span::new(7, 8),
        "unexpected `;`: semicolons separate matrix rows inside `[...]` and delimit the binomial shortcut `(n; k)`",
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
