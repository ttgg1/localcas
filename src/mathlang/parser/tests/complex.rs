use super::*;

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
