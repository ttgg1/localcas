use super::*;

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
