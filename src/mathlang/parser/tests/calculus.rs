use super::*;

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
    assert!(matches!(e, Expr::Call { ref args, .. } if matches!(args[0], Expr::Equation { .. })));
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
