use super::*;

#[test]
fn parses_vector_literals_and_their_spans() {
    for input in [
        "[1,2,3]",
        "[x, y, z]",
        "[phi, 0, 1]",
        "[θ, 1]",
        "[x+1, 2x, sin(x)]",
        "  [ 1 , 2 , 3 ]  ",
    ] {
        let parsed = expr(input);
        assert!(parsed.span().start < parsed.span().end, "{input}");
    }
    assert_eq!(expr("[1,2,3]").span(), Span::new(0, 7));
    assert_eq!(expr("  [1, 2, 3]  ").span(), Span::new(2, 11));
    assert_eq!(expr("[θ, 1]").span(), Span::new(0, 7));
}

#[test]
fn vector_literals_reject_malformed_forms_with_positioned_diagnostics() {
    let err = parse("[]").unwrap_err();
    assert_eq!(err.len(), 1);
    assert_eq!(err[0].span, Span::new(1, 2));
    assert_eq!(err[0].message, "vector literal cannot be empty");
    assert_eq!(
        err[0].hint.as_deref(),
        Some("write at least one component, e.g. `[1, 2, 3]`")
    );

    for (input, span, message, hint) in [
        (
            "[1,2,]",
            Span::new(5, 6),
            "expected vector component after `,`, found `]`",
            "remove the trailing comma or add another component",
        ),
        (
            "[1,,2]",
            Span::new(3, 4),
            "expected vector component, found `,`",
            "separate components with a single comma, e.g. `[1, 2, 3]`",
        ),
        (
            "[,1]",
            Span::new(1, 2),
            "expected vector component, found `,`",
            "separate components with a single comma, e.g. `[1, 2, 3]`",
        ),
        (
            "[1 2]",
            Span::new(3, 4),
            "expected `,` or `]` in vector literal, found `2`",
            "separate vector components with commas, e.g. `[1, 2, 3]`",
        ),
        (
            "[1,2",
            Span::new(0, 1),
            "unclosed `[`",
            "add a matching `]`",
        ),
        ("[", Span::new(0, 1), "unclosed `[`", "add a matching `]`"),
        (
            "[1,2,",
            Span::new(0, 1),
            "unclosed `[`",
            "add a matching `]`",
        ),
    ] {
        let err = parse(input).unwrap_err();
        assert_eq!(err.len(), 1, "{input}");
        assert_eq!(err[0].span, span, "{input}");
        assert_eq!(err[0].message, message, "{input}");
        assert_eq!(err[0].hint.as_deref(), Some(hint), "{input}");
    }

    // Malformed component expression keeps its positioned diagnostic.
    let err = parse("[1 + , 2]").unwrap_err();
    assert_eq!(err[0].span, Span::new(5, 6));
    assert!(
        err[0].message.contains("expected expression"),
        "{:?}",
        err[0]
    );

    // Unmatched closing bracket is reported as leftover input.
    let err = parse("[1,2]]").unwrap_err();
    assert_eq!(err[0].span, Span::new(5, 6));
    assert!(err[0].message.contains("unexpected"), "{:?}", err[0]);
}

#[test]
fn rejects_nested_vector_literals_with_positioned_diagnostics() {
    for (input, span) in [
        ("[1, [2,3]]", Span::new(4, 9)),
        ("[2*[1,2], 3]", Span::new(1, 8)),
    ] {
        let err = parse(input).unwrap_err();
        assert_eq!(err.len(), 1, "{input}");
        assert_eq!(err[0].span, span, "{input}");
        assert!(
            err[0].message.contains("vector") && err[0].message.contains("scalar"),
            "{input}: {:?}",
            err[0].message
        );
        assert!(err[0].hint.is_some(), "{input}");
    }
}

#[test]
fn rejects_unsupported_vector_operators_with_positioned_diagnostics() {
    for (input, span) in [
        ("[1,2,3]^2", Span::new(7, 8)),
        ("(2*[1,2,3])^2", Span::new(11, 12)),
        ("[1,2,3]+1", Span::new(7, 8)),
        ("1+[1,2,3]", Span::new(1, 2)),
        ("[1,2,3]-1", Span::new(7, 8)),
        ("1-[1,2,3]", Span::new(1, 2)),
        ("[1,2,3]+x", Span::new(7, 8)),
    ] {
        let err = parse(input).unwrap_err();
        assert_eq!(err.len(), 1, "{input}");
        assert_eq!(err[0].span, span, "{input}");
        assert!(
            err[0].message.contains("vector"),
            "{input}: {:?}",
            err[0].message
        );
        assert!(err[0].hint.is_some(), "{input}");
    }

    // Supported vector combinations stay valid.
    for input in [
        "[1,2,3]+[4,5,6]",
        "2*[1,2,3] + [4,5,6]",
        "[1,2,3]*[1,2,3] + 1",
        "[1,2,3] x [4,5,6] + [1,0,0]",
        "[1,2,3]*2",
    ] {
        assert!(parse(input).is_ok(), "{input}: {:?}", parse(input));
    }
}

#[test]
fn parses_cross_shortcut_and_preserves_ordinary_x() {
    for input in [
        "[1,2,3] x [1,2,3]",
        "[1,2,3]x[1,2,3]",
        "[1,2,3] x [x,y,z]",
        "[x,y,z] x [1,2,3]",
        "[1,2,3] × [1,2,3]",
        "[x, y] x [1, 2]",
        "([1,2,3]) x [4,5,6]",
        "2*[1,2,3] x [1,0,0]",
        "[1,2,3] x [1,2,3] + [1,0,0]",
        "[1,2,3] x [1,2,3] * 2",
    ] {
        assert!(
            parse(input).is_ok(),
            "{input} should parse: {:?}",
            parse(input)
        );
    }
    assert_eq!(expr("[1,2,3] x [1,2,3]").span(), Span::new(0, 17));

    // `x` remains an ordinary variable outside the vector-literal cross pattern.
    assert!(matches!(
        expr("x^2"),
        Expr::Binary {
            op: BinaryOp::Pow,
            ..
        }
    ));
    assert!(matches!(expr("x"), Expr::Ident { ref name, .. } if name == "x"));
    assert!(matches!(
        expr("2x"),
        Expr::Binary {
            op: BinaryOp::ImplicitMul,
            ..
        }
    ));
    assert!(matches!(
        expr("[1,2,3]*x"),
        Expr::Binary {
            op: BinaryOp::Mul,
            ..
        }
    ));
    assert!(matches!(
        expr("2*[1,2,3]"),
        Expr::Binary {
            op: BinaryOp::Mul,
            ..
        }
    ));
    assert_eq!(
        crate::mathlang::sage::expr_to_sage(&expr("[x,y] x [1,2]")),
        "__localcas_cross__(vector([x, y]), vector([1, 2]))"
    );
    assert_eq!(
        crate::mathlang::sage::expr_to_sage(&expr("[1,2,3] × [1,2,3]")),
        "__localcas_cross__(vector([1, 2, 3]), vector([1, 2, 3]))"
    );

    // `x` followed by an identifier, call, or parenthesis is ordinary
    // implicit multiplication, not a rejected cross candidate.
    assert!(matches!(
        expr("[1,2,3] x y"),
        Expr::Binary {
            op: BinaryOp::ImplicitMul,
            ..
        }
    ));
    assert_eq!(
        crate::mathlang::sage::expr_to_sage(&expr("[1,2,3] x y")),
        "vector([1, 2, 3])*x*y"
    );
    assert_eq!(
        crate::mathlang::sage::expr_to_sage(&expr("[1,2,3] x sin(x)")),
        "vector([1, 2, 3])*x*sin(x)"
    );
    assert!(matches!(
        expr("[1,2,3] x(x+1)"),
        Expr::Binary {
            op: BinaryOp::ImplicitMul,
            ..
        }
    ));
    assert!(matches!(
        expr("int [x,y,z] x dx"),
        Expr::Integral { ref var, ref integrand, .. }
            if var == "x"
                && matches!(**integrand, Expr::Binary {
                    op: BinaryOp::ImplicitMul,
                    ..
                })
    ));
    assert_eq!(
        crate::mathlang::sage::expr_to_sage(&expr("int [x,y,z] x dx")),
        "integrate(vector([x, y, z])*x, x)"
    );

    // Structural vector-valued tracking: dot products are scalars, while
    // scaled vectors and parenthesized cross products remain vectors.
    assert_eq!(
        crate::mathlang::sage::expr_to_sage(&expr("(2*[1,2,3]) x [4,5,6]")),
        "__localcas_cross__(2*vector([1, 2, 3]), vector([4, 5, 6]))"
    );
    assert_eq!(
        crate::mathlang::sage::expr_to_sage(&expr("([1,2,3] x [4,5,6]) x [7,8,9]")),
        "__localcas_cross__(__localcas_cross__(vector([1, 2, 3]), vector([4, 5, 6])), vector([7, 8, 9]))"
    );
    assert_eq!(
        crate::mathlang::sage::expr_to_sage(&expr("([1,2,3]+[4,5,6]) x [7,8,9]")),
        "__localcas_cross__(vector([1, 2, 3])+vector([4, 5, 6]), vector([7, 8, 9]))"
    );
}

#[test]
fn rejects_cross_shortcut_misuse_and_malformed_vector_calls() {
    for (input, span) in [
        ("2 x [1,2,3]", Span::new(2, 3)),
        ("[1,2,3] x 2", Span::new(8, 9)),
        ("[1,2,3] x -2", Span::new(8, 9)),
        ("[1,2,3] x +2", Span::new(8, 9)),
        ("[1,2,3]*[1,2,3] x [1,0,0]", Span::new(16, 17)),
        ("2 × [1,2,3]", Span::new(2, 4)),
        ("[1,2,3] × 2", Span::new(8, 10)),
    ] {
        let err = parse(input).unwrap_err();
        assert_eq!(err.len(), 1, "{input}");
        assert_eq!(err[0].span, span, "{input}");
        assert!(
            err[0].message.contains("cross-product shortcut"),
            "{input}: {:?}",
            err[0].message
        );
        assert!(
            err[0].message.contains("vector"),
            "{input}: {:?}",
            err[0].message
        );
        assert!(
            err[0].message.contains("cross(u, v)"),
            "{input}: {:?}",
            err[0].message
        );
        assert!(err[0].hint.is_some(), "{input}");
    }

    for (input, span, name) in [
        ("dot([1,2,3])", Span::new(11, 12), "dot"),
        ("cross([1,2,3])", Span::new(13, 14), "cross"),
        ("norm()", Span::new(5, 6), "norm"),
        ("grad()", Span::new(5, 6), "grad"),
        ("div()", Span::new(4, 5), "div"),
        ("curl()", Span::new(5, 6), "curl"),
        ("laplacian()", Span::new(10, 11), "laplacian"),
        ("dot([1,2,3], [4,5,6], 7)", Span::new(22, 23), "dot"),
        ("norm([1,2,3], 2)", Span::new(14, 15), "norm"),
        ("grad(x, [x], y)", Span::new(13, 14), "grad"),
    ] {
        let err = parse(input).unwrap_err();
        assert_eq!(err.len(), 1, "{input}");
        assert_eq!(err[0].span, span, "{input}");
        assert!(err[0].message.contains(name), "{input}: {:?}", err[0]);
        assert!(err[0].message.contains("argument"), "{input}: {:?}", err[0]);
        assert!(err[0].hint.is_some(), "{input}");
    }
}

#[test]
fn vector_literals_and_cross_have_expected_ast_shape() {
    let Expr::Vector { items, span } = expr("[1, x+1, sin(x)]") else {
        panic!("expected vector literal");
    };
    assert_eq!(span, Span::new(0, 16));
    assert_eq!(items.len(), 3);
    assert!(matches!(items[0], Expr::Number { ref value, .. } if value == "1"));
    assert!(matches!(
        items[1],
        Expr::Binary {
            op: BinaryOp::Add,
            ..
        }
    ));
    assert!(matches!(items[2], Expr::Call { ref name, .. } if name == "sin"));

    let Expr::Binary { op, lhs, rhs, span } = expr("[1,2,3] x [x,y,z]") else {
        panic!("expected cross binary");
    };
    assert_eq!(op, BinaryOp::Cross);
    assert_eq!(span, Span::new(0, 17));
    assert!(matches!(*lhs, Expr::Vector { .. }));
    assert!(matches!(*rhs, Expr::Vector { .. }));

    // Cross is left-associative with other multiplicative operators.
    let Expr::Binary {
        op: BinaryOp::Mul,
        lhs,
        rhs,
        ..
    } = expr("[1,2,3] x [1,2,3] * 2")
    else {
        panic!("expected multiplication");
    };
    assert!(matches!(
        *lhs,
        Expr::Binary {
            op: BinaryOp::Cross,
            ..
        }
    ));
    assert!(matches!(*rhs, Expr::Number { .. }));

    let Expr::Binary {
        op: BinaryOp::Add,
        lhs,
        rhs,
        ..
    } = expr("[x,y,z] x [1,2,3] + [1,0,0]")
    else {
        panic!("expected addition");
    };
    assert!(matches!(
        *lhs,
        Expr::Binary {
            op: BinaryOp::Cross,
            ..
        }
    ));
    assert!(matches!(*rhs, Expr::Vector { .. }));
}

#[test]
fn vector_cross_precedence_and_composition() {
    assert_eq!(
        crate::mathlang::sage::expr_to_sage(&expr("[1,2,3] x [1,2,3] + [1,0,0]")),
        "__localcas_cross__(vector([1, 2, 3]), vector([1, 2, 3]))+vector([1, 0, 0])"
    );
    assert_eq!(
        crate::mathlang::sage::expr_to_sage(&expr("[1,2,3] x [1,2,3] * 2")),
        "__localcas_cross__(vector([1, 2, 3]), vector([1, 2, 3]))*2"
    );
    assert_eq!(
        crate::mathlang::sage::expr_to_sage(&expr("2 * [1,2,3] x [1,0,0]")),
        "__localcas_cross__(2*vector([1, 2, 3]), vector([1, 0, 0]))"
    );
    assert_eq!(
        crate::mathlang::sage::expr_to_sage(&expr("norm([1,2,3] x [4,5,6])")),
        "__localcas_norm__(__localcas_cross__(vector([1, 2, 3]), vector([4, 5, 6])))"
    );
    assert_eq!(
        crate::mathlang::sage::expr_to_sage(&expr("int [1,2,3]*[x,y,z] dx")),
        "integrate(vector([1, 2, 3])*vector([x, y, z]), x)"
    );
    assert_eq!(
        crate::mathlang::sage::expr_to_sage(&expr("dot([x,y,z] x [1,2,3], [1,0,0])")),
        "__localcas_dot__(__localcas_cross__(vector([x, y, z]), vector([1, 2, 3])), vector([1, 0, 0]))"
    );
}

#[test]
fn parses_matrix_literals_and_their_spans() {
    for input in [
        "[[1,2],[3,4]]",
        "[[x, y], [1, phi]]",
        "[[θ, 1], [0, π]]",
        "[[x+1, 2x], [sin(x), 1/2]]",
        "[[1,2]]",
        "[[1],[2],[3]]",
        "  [ [ 1 , 2 ] , [ 3 , 4 ] ]  ",
        "[[-1, +2], [x^2, (y+1)]]",
        "[[a, b], [c, d]]",
    ] {
        let parsed = parse(input).unwrap_or_else(|err| panic!("{input}: {err:?}"));
        let Calculation::Expression(expr) = parsed else {
            panic!("{input}: expected expression");
        };
        let debug = format!("{expr:?}");
        assert!(debug.contains("Matrix"), "{input}: {debug}");
        assert!(expr.span().start < expr.span().end, "{input}");
    }
    assert_eq!(expr("[[1,2],[3,4]]").span(), Span::new(0, 13));
    assert_eq!(expr("  [[1,2],[3,4]]  ").span(), Span::new(2, 15));
    assert_eq!(expr("[[θ, 1], [phi, 2]]").span(), Span::new(0, 19));
    assert_eq!(expr("[[1,2],[3,4]]").span().start, 0);
    assert_eq!(expr("[[1,2],[3,4]]").span().end, 13);
}

#[test]
fn matrix_and_equation_list_have_expected_ast_shape() {
    let input = "[[1, x+1], [sin(x), 2]]";
    let Expr::Matrix { rows, span } = expr(input) else {
        panic!("expected matrix literal");
    };
    assert_eq!(span, Span::new(0, input.len()));
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].len(), 2);
    assert_eq!(rows[1].len(), 2);
    assert!(matches!(rows[0][0], Expr::Number { ref value, .. } if value == "1"));
    assert!(matches!(
        rows[0][1],
        Expr::Binary {
            op: BinaryOp::Add,
            ..
        }
    ));
    assert!(matches!(rows[1][0], Expr::Call { ref name, .. } if name == "sin"));
    assert!(matches!(rows[1][1], Expr::Number { ref value, .. } if value == "2"));
    assert!(!is_vector_valued(&expr(input)));

    let Calculation::Expression(call) = parse("solve([x + y = 3, x - y = 1], [x, y])").unwrap()
    else {
        panic!("expected expression");
    };
    let Expr::Call { name, args, .. } = call else {
        panic!("expected solve call");
    };
    assert_eq!(name, "solve");
    assert_eq!(args.len(), 2);
    let Expr::EquationList { equations, .. } = &args[0] else {
        panic!("expected equation list");
    };
    assert_eq!(equations.len(), 2);
    assert!(equations
        .iter()
        .all(|eq| matches!(eq, Expr::Equation { .. })));
    assert!(matches!(args[1], Expr::Vector { ref items, .. } if items.len() == 2));
    assert!(!is_vector_valued(&args[0]));
}

#[test]
fn matrix_literals_reject_malformed_forms_with_positioned_diagnostics() {
    for (input, span, message, hint) in [
        (
            "[[]]",
            Span::new(2, 3),
            "matrix row cannot be empty",
            "write at least one entry per row, e.g. `[[1, 2], [3, 4]]`",
        ),
        (
            "[[1,2],[3]]",
            Span::new(7, 10),
            "matrix row 2 has 1 entry, but row 1 has 2; all rows must have the same length",
            "write rows with the same number of entries, e.g. `[[1, 2], [3, 4]]`",
        ),
        (
            "[[1,2],[3,4]",
            Span::new(0, 1),
            "unclosed `[`",
            "add a matching `]`",
        ),
        (
            "[[1,2]",
            Span::new(0, 1),
            "unclosed `[`",
            "add a matching `]`",
        ),
        (
            "[[1,2],[3,4",
            Span::new(7, 8),
            "unclosed `[`",
            "add a matching `]`",
        ),
        (
            "[[",
            Span::new(1, 2),
            "unclosed `[`",
            "add a matching `]`",
        ),
        (
            "[[1,2] [3,4]]",
            Span::new(7, 8),
            "expected `,` or `]` in matrix literal, found `[`",
            "separate matrix rows with commas, e.g. `[[1, 2], [3, 4]]`",
        ),
        (
            "[[1,2],]",
            Span::new(7, 8),
            "expected matrix row after `,`, found `]`",
            "remove the trailing comma or add another row",
        ),
        (
            "[[1,2], x]",
            Span::new(8, 9),
            "matrix rows must be bracket-delimited lists such as `[1, 2]`",
            "write each row in brackets separated by commas, e.g. `[[1, 2], [3, 4]]`",
        ),
        (
            "[[1,2],[,]]",
            Span::new(8, 9),
            "expected matrix entry, found `,`",
            "write matrix entries separated by commas, e.g. `[1, 2]`",
        ),
        (
            "[[1,2],[3,,4]]",
            Span::new(10, 11),
            "expected matrix entry, found `,`",
            "write matrix entries separated by commas, e.g. `[1, 2]`",
        ),
        (
            "[[1,2],[3,4,]]",
            Span::new(12, 13),
            "expected matrix entry after `,`, found `]`",
            "remove the trailing comma or add another entry",
        ),
        (
            "[[1 2]]",
            Span::new(4, 5),
            "expected `,` or `]` in matrix row, found `2`",
            "separate matrix entries with commas, e.g. `[1, 2]`",
        ),
        (
            "[[1,2],[3 4]]",
            Span::new(10, 11),
            "expected `,` or `]` in matrix row, found `4`",
            "separate matrix entries with commas, e.g. `[1, 2]`",
        ),
        (
            "[[[1]]]",
            Span::new(2, 5),
            "matrix entries must be scalar expressions; nested vectors and matrices are not supported",
            "use scalar entries such as `[[1, 2], [3, 4]]`",
        ),
        (
            "[[1,2],[3,[4]]]",
            Span::new(10, 13),
            "matrix entries must be scalar expressions; nested vectors and matrices are not supported",
            "use scalar entries such as `[[1, 2], [3, 4]]`",
        ),
    ] {
        let err = parse(input).unwrap_err();
        assert_eq!(err.len(), 1, "{input}");
        assert_eq!(err[0].span, span, "{input}");
        assert_eq!(err[0].message, message, "{input}");
        assert_eq!(err[0].hint.as_deref(), Some(hint), "{input}");
    }

    let err = parse("[[1,2],[3,4]]]").unwrap_err();
    assert_eq!(err[0].span, Span::new(13, 14));
    assert!(err[0].message.contains("unexpected"), "{:?}", err[0]);
}

#[test]
fn parses_matrix_composition_and_preserves_vector_shortcuts() {
    for input in [
        "det([[1,2],[3,4]])",
        "det([[1,2],[3,4]]) + 1",
        "2*[[1,2],[3,4]]",
        "[[1,2],[3,4]]*2",
        "x*[[1,2],[3,4]]",
        "[[1,2],[3,4]]*x",
        "[[1,2],[3,4]]*[x,y]",
        "[[1,2],[3,4]]*[[1,2],[3,4]]",
        "[[1,2],[3,4]] + [[1,0],[0,1]]",
        "[[1,2],[3,4]] - [[1,0],[0,1]]",
        "[[1,2],[3,4]] + [1,2]",
        "[1,2] + [[1,2],[3,4]]",
        "[[1,2],[3,4]] - [1,2]",
        "[1,2] - [[1,2],[3,4]]",
        "transpose([[1,2],[3,4]])",
        "inverse([[1,2],[3,4]])",
        "rank([[1,2],[3,4]])",
        "trace([[1,2],[3,4]])",
        "rref([[1,2],[3,4]])",
        "eigenvalues([[2,-1],[-1,2]])",
        "eigenvectors([[2,-1],[-1,2]])",
        "charpoly([[2,-1],[-1,2]])",
        "solve([x+y=3, x-y=1], [x,y])",
        "solve([x+y=3, x-y=1])",
        "solve([x+y=phi, x-y=1], [x, y]) + 1",
    ] {
        assert!(parse(input).is_ok(), "{input}: {:?}", parse(input));
    }

    // Vector literals and the vector cross shortcut remain distinct from matrices.
    assert!(parse("[[1,2],[3,4]] x [1,2]").is_err());
    assert!(matches!(
        expr("[1,2,3] x [4,5,6]"),
        Expr::Binary {
            op: BinaryOp::Cross,
            ..
        }
    ));
}

#[test]
fn matrix_commands_report_arity_diagnostics() {
    for (name, signature) in [
        ("det", "det(M)"),
        ("transpose", "transpose(M)"),
        ("inverse", "inverse(M)"),
        ("rank", "rank(M)"),
        ("trace", "trace(M)"),
        ("rref", "rref(M)"),
        ("eigenvalues", "eigenvalues(M)"),
        ("eigenvectors", "eigenvectors(M)"),
        ("charpoly", "charpoly(M)"),
    ] {
        let expected_hint = format!("write `{signature}`");

        let empty = format!("{name}()");
        let err = parse(&empty).unwrap_err();
        assert_eq!(err.len(), 1, "{empty}");
        assert_eq!(err[0].span, Span::new(name.len() + 1, name.len() + 2));
        assert_eq!(
            err[0].message,
            format!("`{name}` expects 1 argument, found 0")
        );
        assert_eq!(err[0].hint.as_deref(), Some(expected_hint.as_str()));

        let extra = format!("{name}(1, 2)");
        let err = parse(&extra).unwrap_err();
        assert_eq!(err.len(), 1, "{extra}");
        assert_eq!(err[0].span, Span::new(name.len() + 4, name.len() + 5));
        assert_eq!(
            err[0].message,
            format!("too many arguments to `{name}`: expects 1 argument, found 2")
        );
        assert_eq!(err[0].hint.as_deref(), Some(expected_hint.as_str()));
    }
}

#[test]
fn assigned_matrix_arithmetic_with_vectors_parses_for_worker_validation() {
    for input in [
        "M + [1,2]",
        "M - [1,2]",
        "2*M + [1,2]",
        "2*M - [1,2]",
        "(M) - [1,2]",
        "M + [x,y]",
    ] {
        assert!(parse(input).is_ok(), "{input}: {:?}", parse(input));
    }
    assert_eq!(
        crate::mathlang::sage::expr_to_sage(&expr("M + [1,2]")),
        "M+vector([1, 2])"
    );
    assert_eq!(
        crate::mathlang::sage::expr_to_sage(&expr("2*M + [1,2]")),
        "2*M+vector([1, 2])"
    );
    assert_eq!(
        crate::mathlang::sage::expr_to_sage(&expr("(M) - [1,2]")),
        "M-vector([1, 2])"
    );

    // Clearly syntactic vector/scalar mismatches keep their parser errors.
    for (input, span, message) in [
        (
            "[1,2,3]+1",
            Span::new(7, 8),
            "cannot add a vector and a scalar",
        ),
        (
            "1+[1,2,3]",
            Span::new(1, 2),
            "cannot add a vector and a scalar",
        ),
        (
            "[1,2,3]-1",
            Span::new(7, 8),
            "cannot subtract a scalar from a vector",
        ),
        (
            "1-[1,2,3]",
            Span::new(1, 2),
            "cannot subtract a vector from a scalar",
        ),
        (
            "[1,2,3]+x",
            Span::new(7, 8),
            "cannot add a vector and a scalar",
        ),
    ] {
        let err = parse(input).unwrap_err();
        assert_eq!(err.len(), 1, "{input}");
        assert_eq!(err[0].span, span, "{input}");
        assert_eq!(err[0].message, message, "{input}");
    }
}

#[test]
fn matrix_valued_calls_are_rejected_as_matrix_and_vector_entries() {
    for (input, span, message, hint) in [
        (
            "[[transpose([[1,0],[0,1]]), 0]]",
            Span::new(2, 26),
            "matrix entries must be scalar expressions; nested vectors and matrices are not supported",
            "use scalar entries such as `[[1, 2], [3, 4]]`",
        ),
        (
            "[inverse([[1,0],[0,1]])]",
            Span::new(1, 23),
            "vector components must be scalar expressions; nested vectors and matrices are not supported",
            "use scalar components, e.g. `[1, 2, 3]`",
        ),
        (
            "[[rref([[1,2],[3,4]]), 0]]",
            Span::new(2, 21),
            "matrix entries must be scalar expressions; nested vectors and matrices are not supported",
            "use scalar entries such as `[[1, 2], [3, 4]]`",
        ),
    ] {
        let err = parse(input).unwrap_err();
        assert_eq!(err.len(), 1, "{input}");
        assert_eq!(err[0].span, span, "{input}");
        assert_eq!(err[0].message, message, "{input}");
        assert_eq!(err[0].hint.as_deref(), Some(hint), "{input}");
    }
    // Scalar-valued commands remain valid entries.
    assert!(parse("[[det([[1,2],[3,4]]), rank([[1,2],[3,4]])]]").is_ok());
}
