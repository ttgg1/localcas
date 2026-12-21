use super::*;
use crate::mathlang::ast::{BinaryOp, Expr};

#[test]
fn accepts_steps_integral_forms_with_optional_bounds() {
    for input in [
        "steps(int x^2 dx)",
        "steps(int x^2 sin(x) dx)",
        "steps(int x^2 dx, x=0..1)",
        "steps(int x^2 sin(x) dx, x=0..pi)",
        "steps(int 0..1 x^2 dx)",
        "steps(int 0..pi sin(x) dx)",
        "steps( int   x^2   dx )",
        "steps(int θ dθ)",
        "steps(int θ^2 dθ, θ=0..pi)",
        "steps(int 0..π θ dθ)",
        "steps(int 1/(1+x^2) dx)",
        "steps(int 1/(1+x^2) dx, x=-inf..inf)",
    ] {
        match expr(input) {
            Expr::Call { name, args, span } => {
                assert_eq!(name, "steps", "{input}");
                assert_eq!(args.len(), 1, "{input}");
                assert!(
                    matches!(args[0], Expr::Integral { .. }),
                    "{input}: expected integral argument, got {:?}",
                    args[0]
                );
                assert_eq!(span, Span::new(0, input.len()), "{input}");
            }
            other => panic!("{input}: expected steps call, got {other:?}"),
        }
    }

    let Expr::Call { args, .. } = expr("steps(int x^2 dx)") else {
        panic!("expected steps call");
    };
    let Expr::Integral {
        integrand,
        var,
        lower,
        upper,
        span,
    } = &args[0]
    else {
        panic!("expected integral argument");
    };
    assert_eq!(var, "x");
    assert!(lower.is_none() && upper.is_none());
    assert_eq!(*span, Span::new(6, 16));
    assert!(matches!(
        **integrand,
        Expr::Binary {
            op: BinaryOp::Pow,
            ..
        }
    ));

    let Expr::Call { args, .. } = expr("steps(int x^2 dx, x=0..1)") else {
        panic!("expected steps call");
    };
    let Expr::Integral {
        lower, upper, span, ..
    } = &args[0]
    else {
        panic!("expected integral argument");
    };
    assert!(lower.is_some() && upper.is_some());
    assert_eq!(*span, Span::new(6, 24));
    let Expr::Call { args, .. } = expr("steps(int 0..1 x^2 dx)") else {
        panic!("expected steps call");
    };
    let Expr::Integral {
        lower, upper, var, ..
    } = &args[0]
    else {
        panic!("expected integral argument");
    };
    assert_eq!(var, "x");
    assert!(lower.is_some() && upper.is_some());

    for (input, expected_var) in [
        ("steps(int θ dθ)", "theta"),
        ("steps(int θ^2 dθ, θ=0..pi)", "theta"),
        ("steps(int 0..π θ dθ)", "theta"),
    ] {
        let Expr::Call { args, .. } = expr(input) else {
            panic!("{input}: expected steps call");
        };
        let Expr::Integral { var, .. } = &args[0] else {
            panic!("{input}: expected integral argument");
        };
        assert_eq!(var, expected_var, "{input}");
    }

    // Existing int forms remain integrals rather than steps calls.
    assert!(matches!(expr("int x^2 dx"), Expr::Integral { var, .. } if var == "x"));
}

#[test]
fn rejects_malformed_steps_calls_with_positioned_diagnostics() {
    assert_error(
        "steps()",
        Span::new(6, 7),
        "`steps` expects 1 argument, found 0",
        Some("steps(int f dx)"),
    );
    assert_error(
        "steps(x, y)",
        Span::new(9, 10),
        "too many arguments to `steps`: expects 1 argument, found 2",
        Some("steps(int f dx)"),
    );
    assert_error(
        "steps(int x dx, x=0..1, y)",
        Span::new(24, 25),
        "too many arguments to `steps`: expects 1 argument, found 2",
        Some("steps(int f dx)"),
    );
    assert_error(
        "steps(x^2)",
        Span::new(6, 9),
        "`steps(...)` expects an integral argument, e.g. `steps(int x^2 dx)`",
        Some("write `steps(int <integrand> d<var>)`"),
    );
    assert_error(
        "steps(sin(x))",
        Span::new(6, 12),
        "`steps(...)` expects an integral argument, e.g. `steps(int x^2 dx)`",
        Some("write `steps(int <integrand> d<var>)`"),
    );
    assert_error(
        "steps(2)",
        Span::new(6, 7),
        "`steps(...)` expects an integral argument, e.g. `steps(int x^2 dx)`",
        Some("write `steps(int <integrand> d<var>)`"),
    );
    assert_error(
        "steps(steps(int x dx))",
        Span::new(6, 21),
        "`steps(...)` cannot be nested; pass a single integral argument",
        Some("steps(int x^2 dx)"),
    );
    assert_error(
        "steps int x dx",
        Span::new(0, 5),
        "`steps(...)` requires parentheses around an integral argument, e.g. `steps(int x^2 dx)`",
        Some("steps(int x^2 dx)"),
    );
    assert_error(
        "steps(int x dx, int y dy)",
        Span::new(16, 19),
        "`int` is a built-in or reserved name and cannot be used as an integration variable",
        Some("choose another variable name"),
    );
    assert_error(
        "steps(int x)",
        Span::new(11, 12),
        "missing differential: expected `d<variable>`",
        Some("differential such as `dx`"),
    );
    assert_error(
        "steps(int x dx",
        Span::new(5, 6),
        "unclosed `(`",
        Some("matching `)`"),
    );
    assert_error(
        "steps(int x dx,)",
        Span::new(15, 16),
        "expected integration variable after `,`",
        None,
    );
    // Bound variable mismatch inside a steps integral stays positioned.
    assert_error(
        "steps(int x dx, y=0..1)",
        Span::new(16, 17),
        "integration variable mismatch",
        Some("use `x=...` to match the differential `dx`"),
    );
}
