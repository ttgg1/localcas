use super::*;

fn plot_error(input: &str, span: Span, needles: &[&str]) -> (String, Option<String>) {
    let err = parse(input).unwrap_err();
    assert_eq!(err.len(), 1, "{input}: {err:?}");
    assert_eq!(err[0].span, span, "{input}: {err:?}");
    let message = err[0].message.clone();
    let hint = err[0].hint.clone();
    for needle in needles {
        assert!(
            message.contains(needle) || hint.as_deref().is_some_and(|hint| hint.contains(needle)),
            "{input}: missing {needle:?} in {message:?} / {hint:?}"
        );
    }
    (message, hint)
}

#[test]
fn parses_prefix_plot_space_and_range_forms() {
    let input = "plot x^2 0 2";
    let Expr::Plot {
        expr: inner,
        var,
        lower,
        upper,
        span,
    } = expr(input)
    else {
        panic!("expected plot");
    };
    assert_eq!(var, "x");
    assert_eq!(inner.span(), Span::new(5, 8));
    assert!(
        matches!(
            *inner,
            Expr::Binary {
                op: BinaryOp::Pow,
                ..
            }
        ),
        "{inner:?}"
    );
    assert!(matches!(
        lower.as_deref(),
        Some(Expr::Number { value, span }) if value == "0" && *span == Span::new(9, 10)
    ));
    assert!(matches!(
        upper.as_deref(),
        Some(Expr::Number { value, span }) if value == "2" && *span == Span::new(11, 12)
    ));
    assert_eq!(span, Span::new(0, input.len()));

    let input = "plot x^2 0..2";
    let Expr::Plot {
        expr: inner,
        var,
        lower,
        upper,
        span,
    } = expr(input)
    else {
        panic!("expected plot");
    };
    assert_eq!(var, "x");
    assert_eq!(inner.span(), Span::new(5, 8));
    assert!(matches!(
        lower.as_deref(),
        Some(Expr::Number { value, span }) if value == "0" && *span == Span::new(9, 10)
    ));
    assert!(matches!(
        upper.as_deref(),
        Some(Expr::Number { value, span }) if value == "2" && *span == Span::new(12, 13)
    ));
    assert_eq!(span, Span::new(0, input.len()));

    // Prefix bounds must not be swallowed by implicit multiplication.
    let Calculation::Expression(parsed) = parse("plot x^2 0 2").unwrap() else {
        panic!("expected expression");
    };
    assert!(matches!(parsed, Expr::Plot { .. }));
}

#[test]
fn infers_plot_variable_excluding_builtin_constants() {
    let input = "plot sin(t)^2 -pi pi";
    let Expr::Plot {
        expr: inner,
        var,
        lower,
        upper,
        span,
    } = expr(input)
    else {
        panic!("expected plot");
    };
    assert_eq!(var, "t");
    assert_eq!(inner.span(), Span::new(5, 13));
    assert!(matches!(
        *inner,
        Expr::Binary {
            op: BinaryOp::Pow,
            ..
        }
    ));
    assert!(matches!(
        lower.as_deref(),
        Some(Expr::Unary {
            op: UnaryOp::Neg,
            expr,
            span,
        }) if *span == Span::new(14, 17)
            && matches!(&**expr, Expr::Ident { name, .. } if name == "pi")
    ));
    assert!(matches!(
        upper.as_deref(),
        Some(Expr::Ident { name, span }) if name == "pi" && *span == Span::new(18, 20)
    ));
    assert_eq!(span, Span::new(0, input.len()));

    let input = "plot sin(θ)^2 0..π";
    let Expr::Plot {
        var,
        lower,
        upper,
        span,
        ..
    } = expr(input)
    else {
        panic!("expected plot");
    };
    assert_eq!(var, "theta");
    assert!(matches!(
        lower.as_deref(),
        Some(Expr::Number { value, .. }) if value == "0"
    ));
    assert!(matches!(
        upper.as_deref(),
        Some(Expr::Ident { name, .. }) if name == "pi"
    ));
    assert_eq!(span, Span::new(0, input.len()));

    let input = "plot exp(-t^2) -3 3";
    let Expr::Plot {
        var, lower, upper, ..
    } = expr(input)
    else {
        panic!("expected plot");
    };
    assert_eq!(var, "t");
    assert!(matches!(
        lower.as_deref(),
        Some(Expr::Unary {
            op: UnaryOp::Neg,
            ..
        })
    ));
    assert!(matches!(
        upper.as_deref(),
        Some(Expr::Number { value, .. }) if value == "3"
    ));

    for (input, expected_var) in [
        ("plot pi*x 0 1", "x"),
        ("plot e*theta 0 1", "theta"),
        ("plot golden_ratio*t 0 1", "t"),
        ("plot #c*x 0 1", "x"),
    ] {
        let Expr::Plot { var, .. } = expr(input) else {
            panic!("expected plot for {input}");
        };
        assert_eq!(var, expected_var, "{input}");
    }
    // Unit quantities and unit atoms do not contribute free variables.
    for input in [
        "plot unit(m)*x 0 2",
        "plot 5 m * x 0 2",
        "plot 5 m^2 * x 0 2",
    ] {
        let parsed = parse(input).unwrap_or_else(|err| panic!("{input}: {err:?}"));
        let Calculation::Expression(parsed) = parsed else {
            panic!("expected expression for {input}");
        };
        let Expr::Plot { var, .. } = parsed else {
            panic!("expected plot for {input}: {parsed:?}");
        };
        assert_eq!(var, "x", "{input}");
    }
    let Expr::Plot { var, .. } = expr("plot #220_lattice_spacing_of_silicon*x 0 1") else {
        panic!("expected plot");
    };
    assert_eq!(var, "x");
}

#[test]
fn parses_parenthesized_signed_and_constant_prefix_bounds() {
    let input = "plot x^2 0..(2*pi)";
    let Expr::Plot { lower, upper, .. } = expr(input) else {
        panic!("expected plot");
    };
    assert!(matches!(
        lower.as_deref(),
        Some(Expr::Number { value, .. }) if value == "0"
    ));
    assert!(matches!(
        *upper.as_deref().unwrap(),
        Expr::Binary {
            op: BinaryOp::Mul,
            ..
        }
    ));

    let Expr::Plot { lower, upper, .. } = expr("plot x^2 -inf inf") else {
        panic!("expected plot");
    };
    assert!(matches!(
        lower.as_deref(),
        Some(Expr::Unary {
            op: UnaryOp::Neg,
            ..
        })
    ));
    assert!(matches!(
        upper.as_deref(),
        Some(Expr::Ident { name, .. }) if name == "inf"
    ));

    let Expr::Plot { lower, upper, .. } = expr("plot x^2 +pi #c") else {
        panic!("expected plot");
    };
    assert!(matches!(
        lower.as_deref(),
        Some(Expr::Unary {
            op: UnaryOp::Pos,
            ..
        })
    ));
    assert!(matches!(
        upper.as_deref(),
        Some(Expr::PhysicalConstant { name, .. }) if name == "c"
    ));

    let Expr::Plot { lower, upper, .. } = expr("plot x^2 0 -2") else {
        panic!("expected plot");
    };
    assert!(matches!(
        lower.as_deref(),
        Some(Expr::Number { value, .. }) if value == "0"
    ));
    assert!(matches!(
        upper.as_deref(),
        Some(Expr::Unary {
            op: UnaryOp::Neg,
            ..
        })
    ));

    let Expr::Plot { lower, upper, .. } = expr("plot x^2 -1..1") else {
        panic!("expected plot");
    };
    assert!(matches!(
        lower.as_deref(),
        Some(Expr::Unary {
            op: UnaryOp::Neg,
            ..
        })
    ));
    assert!(matches!(
        upper.as_deref(),
        Some(Expr::Number { value, .. }) if value == "1"
    ));

    let input = "plot x^2 (-1/2) (2*pi)";
    let Expr::Plot {
        lower, upper, span, ..
    } = expr(input)
    else {
        panic!("expected plot");
    };
    assert!(matches!(
        lower.as_deref(),
        Some(Expr::Binary {
            op: BinaryOp::Div,
            ..
        })
    ));
    assert!(matches!(
        upper.as_deref(),
        Some(Expr::Binary {
            op: BinaryOp::Mul,
            ..
        })
    ));
    assert_eq!(span, Span::new(0, input.len()));

    let input = "  plot x^2 0..2  ";
    let Expr::Plot { span, .. } = expr(input) else {
        panic!("expected plot");
    };
    assert_eq!(span, Span::new(2, input.trim_end().len()));

    let Expr::Plot {
        expr: inner, var, ..
    } = expr("plot x^2+1 0 2")
    else {
        panic!("expected plot");
    };
    assert_eq!(var, "x");
    assert!(matches!(
        *inner,
        Expr::Binary {
            op: BinaryOp::Add,
            ..
        }
    ));
    let Expr::Plot { expr: inner, .. } = expr("plot 2x^2 0 2") else {
        panic!("expected plot");
    };
    assert!(matches!(
        *inner,
        Expr::Binary {
            op: BinaryOp::ImplicitMul,
            ..
        }
    ));

    // Function-call plot forms and their defaults are unchanged.
    assert!(matches!(
        expr("plot(sin(x))"),
        Expr::Plot {
            lower: None,
            upper: None,
            ..
        }
    ));
    assert!(matches!(
        expr("plot(x^2, y=0..2)"),
        Expr::Plot { var, lower: Some(_), upper: Some(_), .. } if var == "y"
    ));
}

#[test]
fn rejects_prefix_plot_non_single_free_variable_and_non_scalar_forms() {
    let (message, hint) = plot_error(
        "plot 1 0 2",
        Span::new(5, 6),
        &[
            "exactly one free variable",
            "no free variables",
            "plot(expr, x=lower..upper)",
        ],
    );
    assert!(message.contains("`plot`"), "{message}");
    assert!(
        hint.as_deref()
            .unwrap_or("")
            .contains("plot(expr, x=lower..upper)"),
        "{hint:?}"
    );

    plot_error(
        "plot x*y 0 2",
        Span::new(5, 8),
        &[
            "exactly one free variable",
            "2 free variables",
            "(x, y)",
            "plot(expr, x=lower..upper)",
        ],
    );

    for (input, span, name) in [
        ("plot sin(i) 0 1", Span::new(9, 10), "i"),
        ("plot I 0 1", Span::new(5, 6), "I"),
    ] {
        let err = parse(input).unwrap_err();
        assert_eq!(err.len(), 1, "{input}: {err:?}");
        assert_eq!(err[0].span, span, "{input}: {err:?}");
        assert!(
            err[0].message.contains("imaginary unit")
                && err[0].message.contains("plot variable")
                && err[0].message.contains(name),
            "{input}: {:?}",
            err[0].message
        );
        let hint = err[0].hint.as_deref().unwrap_or("");
        assert!(hint.contains("`j`"), "{input}: {hint:?}");
    }

    plot_error("plot [x] 0 2", Span::new(5, 8), &["scalar", "vector"]);
    plot_error("plot [1;2] 0 2", Span::new(5, 10), &["scalar", "matrix"]);
    for (input, span) in [
        ("plot x = 1 0 2", Span::new(7, 8)),
        ("plot x == 1 0 2", Span::new(7, 9)),
    ] {
        plot_error(input, span, &["scalar", "equation"]);
    }

    // Prefix shorthand is whole-input only; embedded uses point to call syntax.
    let err = parse("a = plot x^2 0 2").unwrap_err();
    assert_eq!(err.len(), 1, "{:?}", err);
    assert!(
        err[0].message.contains("top-level")
            && err[0].hint.as_deref().unwrap_or("").contains("plot("),
        "{:?}",
        err[0]
    );
}

#[test]
fn rejects_missing_and_malformed_prefix_plot_bounds_with_spans() {
    plot_error(
        "plot",
        Span::new(4, 4),
        &[
            "`plot`",
            "expression",
            "bounds",
            "plot x^2 0 2",
            "plot(expr, x=a..b)",
        ],
    );
    plot_error(
        "plot x^2",
        Span::new(8, 8),
        &["`plot`", "bounds", "plot x^2 0 2", "plot(expr, x=a..b)"],
    );
    plot_error(
        "plot x^2 0",
        Span::new(10, 10),
        &[
            "`plot`",
            "two bounds",
            "upper bound",
            "plot x^2 0 2",
            "plot(expr, x=0..2)",
        ],
    );
    plot_error(
        "plot x^2 0..",
        Span::new(12, 12),
        &[
            "upper bound",
            "`..`",
            "plot x^2 0..2",
            "plot(expr, x=lower..upper)",
        ],
    );
    plot_error(
        "plot x^2 ..2",
        Span::new(9, 11),
        &[
            "range",
            "lower bound",
            "`..`",
            "plot x^2 0..2",
            "plot(expr, x=lower..upper)",
        ],
    );
    plot_error(
        "plot x^2 0..2..3",
        Span::new(13, 15),
        &["unexpected", "`..`"],
    );
    plot_error(
        "plot x^2 0 2 3",
        Span::new(13, 14),
        &["unexpected", "extra", "3", "plot(expr, x=lower..upper)"],
    );
    plot_error(
        "plot x^2 0 2*pi",
        Span::new(12, 13),
        &["upper bound", "parenthesized", "(2*pi)"],
    );
    plot_error(
        "plot x^2 0..2*pi",
        Span::new(13, 14),
        &["upper bound", "parenthesized", "(2*pi)"],
    );
    for input in [
        "plot x^2 -pi 2pi",
        "plot x^2 pi 2pi",
        "plot x^2 0 2pi",
        "plot x^2 0..2pi",
    ] {
        let start = input.find("2pi").expect("2pi in input");
        plot_error(
            input,
            Span::new(start, start + "2pi".len()),
            &["malformed", "upper bound", "2pi", "parenthesized"],
        );
    }
}

#[test]
fn rejects_non_scalar_and_unit_bearing_prefix_bounds() {
    plot_error(
        "plot x^2 0 ([1])",
        Span::new(11, 16),
        &["upper bound", "scalar", "vector"],
    );
    plot_error(
        "plot x^2 ([0]) 2",
        Span::new(9, 14),
        &["lower bound", "scalar", "vector"],
    );
    plot_error(
        "plot x^2 0 [1]",
        Span::new(11, 14),
        &["upper bound", "scalar", "vector"],
    );
    plot_error(
        "plot x^2 [0]..2",
        Span::new(9, 12),
        &["lower bound", "scalar", "vector"],
    );
    plot_error(
        "plot x^2 0 (5 m)",
        Span::new(11, 16),
        &["upper bound", "dimensionless", "unit"],
    );
    plot_error(
        "plot x^2 (5 m)..2",
        Span::new(9, 14),
        &["lower bound", "dimensionless", "unit"],
    );
    plot_error(
        "plot x^2 0 (unit(m))",
        Span::new(11, 20),
        &["upper bound", "dimensionless", "unit"],
    );
    plot_error(
        "plot x^2 0 5 m",
        Span::new(11, 14),
        &["upper bound", "dimensionless", "unit"],
    );
    plot_error(
        "plot x^2 0 m 2",
        Span::new(9, 12),
        &["lower bound", "dimensionless", "unit"],
    );

    for (space_input, dotdot_input, needle) in [
        ("plot x^2 0 2m", "plot x^2 0..2m", "2m"),
        ("plot x^2 0 5 m", "plot x^2 0..5 m", "5 m"),
    ] {
        let space_start = space_input.find(needle).expect("needle in space input");
        let dotdot_start = dotdot_input.find(needle).expect("needle in dotdot input");
        let (space_message, space_hint) = plot_error(
            space_input,
            Span::new(space_start, space_start + needle.len()),
            &["upper bound", "dimensionless", "unit"],
        );
        let (dotdot_message, dotdot_hint) = plot_error(
            dotdot_input,
            Span::new(dotdot_start, dotdot_start + needle.len()),
            &["upper bound", "dimensionless", "unit"],
        );
        assert_eq!(space_message, dotdot_message, "{needle}");
        assert_eq!(space_hint, dotdot_hint, "{needle}");
    }
}

#[test]
fn prefix_plot_does_not_break_other_range_constructs() {
    assert!(matches!(expr("int 0..2 x dx"), Expr::Integral { .. }));
    assert!(matches!(expr("nint x^2 0..4"), Expr::NInt { .. }));
    assert!(matches!(
        expr("sum 1/n^2, n=1..inf"),
        Expr::SumProduct { .. }
    ));
    assert!(matches!(expr("5 m to ft"), Expr::Conversion { .. }));
    assert!(matches!(expr("5 m"), Expr::Quantity { .. }));
    assert!(matches!(
        expr("x^2"),
        Expr::Binary {
            op: BinaryOp::Pow,
            ..
        }
    ));
}
