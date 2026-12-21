use super::*;

#[test]
fn precedence_and_associativity() {
    assert!(matches!(
        expr("2x + 3"),
        Expr::Binary {
            op: BinaryOp::Add,
            ..
        }
    ));
    assert!(matches!(
        expr("-x^2"),
        Expr::Unary {
            op: UnaryOp::Neg,
            ..
        }
    ));
    // -x^2 = -(x^2); 2^3^2 = 2^(3^2); 1/2x = (1/2)*x
    assert!(
        matches!(expr("2^3^2"), Expr::Binary { op: BinaryOp::Pow, rhs, .. } if matches!(*rhs, Expr::Binary { op: BinaryOp::Pow, .. }))
    );
    assert!(
        matches!(expr("1/2x"), Expr::Binary { op: BinaryOp::ImplicitMul, lhs, .. } if matches!(*lhs, Expr::Binary { op: BinaryOp::Div, .. }))
    );
}

#[test]
fn implicit_multiplication_and_calls() {
    assert!(matches!(
        expr("(x+1)(x-1)"),
        Expr::Binary {
            op: BinaryOp::ImplicitMul,
            ..
        }
    ));
    assert!(
        matches!(expr("sin(x)"), Expr::Call { name, args, .. } if name == "sin" && args.len() == 1)
    );
}

#[test]
fn reports_positioned_errors() {
    let e1 = parse("x +").unwrap_err();
    assert!(!e1.is_empty());
    let e2 = parse("(x+1").unwrap_err();
    assert_eq!(e2[0].span.start, 0);
    assert!(parse("2 @ 3").is_err());
}

#[test]
fn unary_minus_binds_looser_than_power() {
    let Expr::Unary {
        op,
        expr: inner,
        span,
    } = expr("-x^2")
    else {
        panic!("expected unary");
    };
    assert_eq!(op, UnaryOp::Neg);
    assert_eq!(span, Span::new(0, 4));
    assert!(matches!(
        *inner,
        Expr::Binary {
            op: BinaryOp::Pow,
            ..
        }
    ));
    assert!(matches!(
        expr("+x"),
        Expr::Unary {
            op: UnaryOp::Pos,
            ..
        }
    ));
    assert!(matches!(
        expr("2^-1"),
        Expr::Binary {
            op: BinaryOp::Pow,
            rhs,
            ..
        } if matches!(*rhs, Expr::Unary { op: UnaryOp::Neg, .. })
    ));
}

#[test]
fn left_associative_operators() {
    assert!(matches!(
        expr("1 - 2 - 3"),
        Expr::Binary {
            op: BinaryOp::Sub,
            lhs,
            ..
        } if matches!(*lhs, Expr::Binary { op: BinaryOp::Sub, .. })
    ));
    assert!(matches!(
        expr("2 * 3 / 4"),
        Expr::Binary {
            op: BinaryOp::Div,
            lhs,
            ..
        } if matches!(*lhs, Expr::Binary { op: BinaryOp::Mul, .. })
    ));
    assert!(matches!(
        expr("2x + 3"),
        Expr::Binary {
            op: BinaryOp::Add,
            lhs,
            rhs,
            span,
        } if matches!(*lhs, Expr::Binary { op: BinaryOp::ImplicitMul, .. })
            && matches!(*rhs, Expr::Number { .. })
            && span == Span::new(0, 6)
    ));
}

#[test]
fn spans_and_literals() {
    assert_eq!(
        expr(" 1.5e-3 "),
        Expr::Number {
            value: "1.5e-3".into(),
            span: Span::new(1, 7),
        }
    );
    assert_eq!(expr("(x+1)").span(), Span::new(0, 5));
    assert_eq!(expr("2x + 3").span(), Span::new(0, 6));
    assert_eq!(expr("  x  ").span(), Span::new(2, 3));
}

#[test]
fn calls_with_multiple_arguments_and_nesting() {
    assert!(matches!(
        expr("max(1, x + 2, sin(y))"),
        Expr::Call { name, args, span }
            if name == "max"
                && args.len() == 3
                && span == Span::new(0, 21)
                && matches!(args[0], Expr::Number { .. })
                && matches!(args[2], Expr::Call { ref name, .. } if name == "sin")
    ));
    assert!(matches!(
        expr("sin(x)^2"),
        Expr::Binary {
            op: BinaryOp::Pow,
            lhs,
            ..
        } if matches!(*lhs, Expr::Call { .. })
    ));
}

#[test]
fn parenthesized_implicit_multiplication_and_numbers() {
    assert!(matches!(
        expr("2(x + 1)"),
        Expr::Binary {
            op: BinaryOp::ImplicitMul,
            rhs,
            ..
        } if matches!(*rhs, Expr::Binary { op: BinaryOp::Add, .. })
    ));
    assert!(matches!(
        expr("2 pi x"),
        Expr::Binary {
            op: BinaryOp::ImplicitMul,
            lhs,
            rhs,
            ..
        } if matches!(*lhs, Expr::Binary { op: BinaryOp::ImplicitMul, .. })
            && matches!(*rhs, Expr::Ident { ref name, .. } if name == "x")
    ));
}

#[test]
fn reports_errors_with_useful_spans() {
    let err = parse("x +").unwrap_err();
    assert_eq!(err[0].span, Span::new(3, 3));

    let err = parse("x + )").unwrap_err();
    assert_eq!(err[0].span, Span::new(4, 5));

    let err = parse("(x+1))").unwrap_err();
    assert_eq!(err[0].span, Span::new(5, 6));

    let err = parse("2 = 3").unwrap_err();
    assert_eq!(err[0].span, Span::new(2, 3));

    let err = parse("").unwrap_err();
    assert!(!err.is_empty());

    let err = parse("sin()").unwrap_err();
    assert_eq!(err[0].span, Span::new(4, 5));

    let err = parse("f(1,").unwrap_err();
    assert!(!err.is_empty());
}

#[test]
fn calculation_is_expression_for_bare_input() {
    assert!(matches!(
        parse("2+2").unwrap(),
        Calculation::Expression(Expr::Binary {
            op: BinaryOp::Add,
            ..
        })
    ));
}

#[test]
fn raw_sage_detection_and_empty_input() {
    assert!(
        matches!(parse("  sage: factor(x^2 - 1)").unwrap(), Calculation::RawSage { code, .. } if code == "factor(x^2 - 1)")
    );
    assert!(parse("sage:   ").is_err());
    assert!(parse("   ").is_err());
}

#[test]
fn parses_symbolic_constant_declarations() {
    let Calculation::ConstantDeclaration { name, span } = parse("phi = const").unwrap() else {
        panic!()
    };
    assert_eq!(name, "phi");
    assert_eq!(span, Span::new(0, 11));
    let Calculation::ConstantDeclaration { name, span } = parse("φ = const").unwrap() else {
        panic!()
    };
    assert_eq!(name, "phi");
    assert_eq!(span, Span::new(0, 10));
    // ordinary assignment still wins when RHS is not const
    assert!(matches!(
        parse("phi = 2").unwrap(),
        Calculation::Assignment { .. }
    ));
    for bad in [
        "pi = const",
        "e = const",
        "inf = const",
        "oo = const",
        "sin = const",
        "int = const",
        "solve = const",
        "const = 3",
        "x = const + 1",
        "const",
    ] {
        let err = parse(bad).unwrap_err();
        assert!(!err.is_empty(), "{bad} should fail");
    }
    let err = parse("pi = const").unwrap_err();
    assert!(err[0].message.contains("built-in"));
    let err = parse("sin = const").unwrap_err();
    assert!(err[0].message.contains("built-in"));
    let err = parse("const = 3").unwrap_err();
    assert!(err[0].message.contains("name = const"));
    let err = parse("x = const + 1").unwrap_err();
    assert!(err[0].message.contains("name = const"));
    let err = parse("const").unwrap_err();
    assert!(err[0].message.contains("name = const"));
}

#[test]
fn rejects_reserved_and_internal_constant_names_with_friendly_diagnostic() {
    let reserved = [
        // Friendly constants and worker/lowering constants.
        "pi",
        "e",
        "inf",
        "oo",
        "const",
        // Friendly functions and aliases.
        "sin",
        "cos",
        "tan",
        "cot",
        "sec",
        "csc",
        "asin",
        "arcsin",
        "acos",
        "arccos",
        "atan",
        "arctan",
        "sinh",
        "cosh",
        "tanh",
        "ln",
        "log",
        "exp",
        "sqrt",
        "abs",
        // Friendly commands/constructs.
        "int",
        "lim",
        "sum",
        "prod",
        "solve",
        "simplify",
        "factor",
        "expand",
        "approx",
        "plot",
        "taylor",
        "vector",
        "dot",
        "cross",
        "norm",
        "grad",
        "div",
        "curl",
        "laplacian",
        // Sage/worker targets emitted by friendly lowering or the worker.
        "var",
        "N",
        "diff",
        "integrate",
        "limit",
        "product",
        // Internal worker names / any leading double-underscore name.
        "__builtins__",
        "__localcas_solve_auto__",
        "__localcas_taylor_auto__",
        "__localcas_dot__",
        "__localcas_cross__",
        "__localcas_norm__",
        "__localcas_grad__",
        "__localcas_div__",
        "__localcas_curl__",
        "__localcas_laplacian__",
        "__custom_internal",
    ];
    for name in reserved {
        let input = format!("{name} = const");
        let err = parse(&input).unwrap_err();
        assert_eq!(err.len(), 1, "{name}");
        assert!(
            err[0].message.contains("built-in or reserved"),
            "{input}: {:?}",
            err[0].message
        );
        assert_eq!(err[0].span, Span::new(0, input.len()), "{name}");
    }

    let err = parse("__builtins__ = const").unwrap_err();
    assert!(
        err[0].hint.as_deref().unwrap_or("").contains("internal"),
        "hint: {:?}",
        err[0].hint
    );

    // Greek names normalize before reservation checks.
    assert!(parse("π = const").unwrap_err()[0]
        .message
        .contains("built-in or reserved"));

    // Ordinary names (including single leading underscore) stay allowed.
    for good in ["phi = const", "my_var = const", "_phi = const"] {
        assert!(
            matches!(
                parse(good).unwrap(),
                Calculation::ConstantDeclaration { .. }
            ),
            "{good} should be allowed"
        );
    }
}

#[test]
fn raw_sage_and_empty_input_edges() {
    assert!(matches!(
        parse("sage:factor(x - 1)").unwrap(),
        Calculation::RawSage { code, .. } if code == "factor(x - 1)"
    ));
    assert!(matches!(
        parse("  sage:   factor(x - 1)  ").unwrap(),
        Calculation::RawSage { code, .. } if code == "factor(x - 1)"
    ));
    let err = parse("sage:   ").unwrap_err();
    assert_eq!(err[0].message, "Enter Sage code after 'sage:'");
    assert!(parse("sage:").is_err());
    assert!(parse("   ").is_err());
}

#[test]
fn parses_solve_system_lists_and_preserves_existing_forms() {
    let Calculation::Expression(call) = parse("solve([x+y=3, x-y=1], [x,y])").unwrap() else {
        panic!("expected expression");
    };
    let Expr::Call { name, args, span } = call else {
        panic!("expected solve call");
    };
    assert_eq!(name, "solve");
    assert_eq!(span, Span::new(0, 28));
    assert_eq!(args.len(), 2);
    let debug = format!("{:?}", args[0]);
    assert!(debug.contains("EquationList"), "{debug}");
    assert_eq!(args[0].span(), Span::new(6, 20));
    assert!(matches!(args[1], Expr::Vector { ref items, .. } if items.len() == 2));

    let Calculation::Expression(call) = parse("solve([x+y=3, x-y=1])").unwrap() else {
        panic!("expected expression");
    };
    let Expr::Call { name, args, .. } = call else {
        panic!("expected solve call");
    };
    assert_eq!(name, "solve");
    assert_eq!(args.len(), 1);
    assert!(format!("{:?}", args[0]).contains("EquationList"));
    assert_eq!(args[0].span(), Span::new(6, 20));

    // Existing forms are unchanged.
    let Calculation::Expression(call) = parse("solve(x^2 - 5x + 6 = 0, x)").unwrap() else {
        panic!("expected expression");
    };
    assert!(matches!(
        call,
        Expr::Call { ref args, .. }
            if args.len() == 2 && matches!(args[0], Expr::Equation { .. })
    ));
    let Calculation::Expression(call) = parse("solve(x^2 = 4)").unwrap() else {
        panic!("expected expression");
    };
    assert!(matches!(
        call,
        Expr::Call { ref args, .. }
            if args.len() == 1 && matches!(args[0], Expr::Equation { .. })
    ));
}

#[test]
fn solve_system_rejects_malformed_equation_lists_with_positioned_diagnostics() {
    for (input, span, message, hint) in [
        (
            "solve([], x)",
            Span::new(7, 8),
            "solve(...) equation list cannot be empty",
            "list at least one equation, e.g. solve([x + y = 3, x - y = 1], [x, y])",
        ),
        (
            "solve([x+y=3,], [x,y])",
            Span::new(13, 14),
            "expected equation after `,`, found `]`",
            "remove the trailing comma or add another equation",
        ),
        (
            "solve([x+y, x-y], [x,y])",
            Span::new(7, 10),
            "solve(...) equation list entries must be equations with `=` or `==`",
            "write each system equation with `=` or `==`, e.g. solve([x + y = 3, x - y = 1], [x, y])",
        ),
        (
            "solve([[1,2],[3,4]], [x,y])",
            Span::new(7, 12),
            "solve(...) equation list entries must be equations, not vectors or matrices",
            "write each system equation with `=` or `==`, e.g. solve([x + y = 3, x - y = 1], [x, y])",
        ),
        (
            "solve([,x], [x])",
            Span::new(7, 8),
            "expected equation, found `,`",
            "write each system equation with `=` or `==`, e.g. solve([x + y = 3, x - y = 1], [x, y])",
        ),
    ] {
        let err = parse(input).unwrap_err();
        assert_eq!(err.len(), 1, "{input}");
        assert_eq!(err[0].span, span, "{input}");
        assert_eq!(err[0].message, message, "{input}");
        assert_eq!(err[0].hint.as_deref(), Some(hint), "{input}");
    }

    let err = parse("solve([x+y=3, x-y=1], [x,y]").unwrap_err();
    assert!(err[0].message.contains("unclosed `(`"), "{:?}", err[0]);
    assert!(parse("solve([x+y=3, x-y=1], [x,y])").is_ok());
    assert!(parse("solve(x+y=3, x)").is_ok());
}

#[test]
fn solve_single_equation_rejects_variable_lists_with_positioned_diagnostics() {
    let hint = "write solve(x + y = 3, x) or solve([x + y = 3], [x, y])";
    for (input, span, message) in [
        (
            "solve(x+y=3, [x,y])",
            Span::new(13, 18),
            "solve(equation, variable) expects a single variable for one equation; use solve([equations], [variables]) for a system",
        ),
        (
            "solve(x+y=3, [[x,y]])",
            Span::new(13, 20),
            "solve(equation, variable) expects a single variable, not a matrix",
        ),
    ] {
        let err = parse(input).unwrap_err();
        assert_eq!(err.len(), 1, "{input}");
        assert_eq!(err[0].span, span, "{input}");
        assert_eq!(err[0].message, message, "{input}");
        assert_eq!(err[0].hint.as_deref(), Some(hint), "{input}");
    }
    // Equation-list systems and single-variable equations remain valid.
    assert!(parse("solve([x+y=3], [x,y])").is_ok());
    assert!(parse("solve(x+y=3, x)").is_ok());
}

#[test]
fn reserved_names_cannot_be_assignment_targets() {
    for name in [
        "matrix",
        "det",
        "transpose",
        "SR",
        "vector",
        "solve",
        "pi",
        "N",
        "__builtins__",
        "__localcas_det__",
    ] {
        let input = format!("{name} = 5");
        let err = parse(&input).unwrap_err();
        assert_eq!(err.len(), 1, "{input}");
        assert_eq!(err[0].span, Span::new(0, name.len()), "{input}");
        assert!(
            err[0].message.contains("built-in or reserved")
                && err[0].message.contains("assignment"),
            "{input}: {:?}",
            err[0].message
        );
        assert!(err[0].hint.is_some(), "{input}");
    }

    for input in [
        "M = [[1,2],[3,4]]",
        "vars = [x,y]",
        "v = [1,2,3]",
        "a = 5",
        "phi = const",
    ] {
        assert!(parse(input).is_ok(), "{input}: {:?}", parse(input));
    }
}
