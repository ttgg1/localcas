use super::*;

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
        "`nsolve(...)` expects an equation with `=` or `==` as the first argument"
    );
    assert_eq!(
        err[0].hint.as_deref(),
        Some("write `nsolve(cos(x) = x, x=0.7)`")
    );

    let err = parse("nsolve([1,2], x=0.7)").unwrap_err();
    assert_eq!(err[0].span, Span::new(7, 12));
    assert_eq!(
        err[0].message,
        "`nsolve(...)` expects an equation with `=` or `==` as the first argument, not a vector"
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
