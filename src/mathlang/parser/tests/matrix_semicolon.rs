use super::*;

#[test]
fn parses_semicolon_matrix_literals_and_column_vectors() {
    let Expr::Matrix { rows, span } = expr("[1;2;3]") else {
        panic!("expected column matrix");
    };
    assert_eq!(span, Span::new(0, 7));
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|row| row.len() == 1));
    assert_eq!(
        rows.iter().map(|row| row[0].clone()).collect::<Vec<_>>(),
        vec![
            Expr::Number {
                value: "1".into(),
                span: Span::new(1, 2),
            },
            Expr::Number {
                value: "2".into(),
                span: Span::new(3, 4),
            },
            Expr::Number {
                value: "3".into(),
                span: Span::new(5, 6),
            },
        ]
    );

    let Expr::Matrix { rows, span } = expr("[1,2;3,4]") else {
        panic!("expected 2x2 matrix");
    };
    assert_eq!(span, Span::new(0, 9));
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row.len() == 2));

    let Expr::Matrix { rows, span } = expr("[1,0,0;0,1,0;0,0,1]") else {
        panic!("expected identity matrix");
    };
    assert_eq!(span, Span::new(0, 19));
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|row| row.len() == 3));
    for (row_index, row) in rows.iter().enumerate() {
        for (column_index, entry) in row.iter().enumerate() {
            let expected = if row_index == column_index { "1" } else { "0" };
            assert!(
                matches!(entry, Expr::Number { value, .. } if value == expected),
                "entry [{row_index}][{column_index}] = {entry:?}"
            );
        }
    }

    let parsed = expr("  [ 1 ; 2 ]  ");
    let Expr::Matrix { rows, span } = &parsed else {
        panic!("expected matrix");
    };
    assert_eq!(*span, Span::new(2, 11));
    assert_eq!(rows.len(), 2);

    for input in [
        "[x+1, 2x; sin(x), 1/2]",
        "[θ, 1; 0, π]",
        "[1, 2, 3; 4, 5, 6]",
        "[1, (5; 2); 3, 4]",
    ] {
        let parsed = parse(input).unwrap_or_else(|err| panic!("{input}: {err:?}"));
        let Calculation::Expression(expr) = parsed else {
            panic!("{input}: expected expression");
        };
        assert!(matches!(expr, Expr::Matrix { .. }), "{input}: {expr:?}");
        assert!(expr.span().start < expr.span().end, "{input}");
    }

    // Semicolon rows inside parentheses remain the binomial shortcut, and
    // vector literals without a top-level semicolon stay vectors.
    for input in ["[1, (5; 2)]", "[1, 2, 3]", "[(1; 2)]"] {
        let parsed = expr(input);
        assert!(matches!(parsed, Expr::Vector { .. }), "{input}: {parsed:?}");
    }
    let Expr::Vector { items, .. } = expr("[1, (5; 2)]") else {
        panic!("expected vector");
    };
    assert!(matches!(
        &items[1],
        Expr::Call { name, args, .. } if name == "binom" && args.len() == 2
    ));

    let Expr::Matrix { rows, .. } = expr("[1; (5; 2)]") else {
        panic!("expected 2x1 matrix");
    };
    assert_eq!(rows.len(), 2);
    assert!(matches!(
        &rows[1][0],
        Expr::Call { name, args, .. } if name == "binom" && args.len() == 2
    ));

    // Existing vector and nested matrix literals keep their AST shapes.
    assert!(matches!(expr("[1,2,3]"), Expr::Vector { .. }));
    assert!(matches!(expr("[[1,2],[3,4]]"), Expr::Matrix { .. }));

    // The new matrices compose with existing matrix operations.
    for input in [
        "[1,0;0,1] * [x; y]",
        "[1,2;3,4] * [5; 6]",
        "det([1,2;3,4])",
        "inverse([1,2;3,4])",
        "transpose([1;2;3])",
        "eigenvalues([2,-1;-1,2])",
        "solve([x+y=3, x-y=1], [x,y])",
    ] {
        assert!(parse(input).is_ok(), "{input}: {:?}", parse(input));
    }
    assert!(matches!(
        expr("[1,2;3,4] * [5; 6]"),
        Expr::Binary {
            op: BinaryOp::Mul,
            ..
        }
    ));
}

#[test]
fn semicolon_matrices_reject_malformed_forms_with_positioned_diagnostics() {
    for (input, span, message, hint) in [
        (
            "[;1]",
            Span::new(1, 2),
            "matrix row cannot be empty",
            "write at least one entry per row, e.g. `[1, 2; 3, 4]`",
        ),
        (
            "[1;;2]",
            Span::new(3, 4),
            "matrix row cannot be empty",
            "write at least one entry per row, e.g. `[1, 2; 3, 4]`",
        ),
        (
            "[1;]",
            Span::new(2, 3),
            "expected matrix row after `;`, found `]`",
            "remove the trailing semicolon or add another row",
        ),
        (
            "[1;2;]",
            Span::new(4, 5),
            "expected matrix row after `;`, found `]`",
            "remove the trailing semicolon or add another row",
        ),
        (
            "[,1;2,3]",
            Span::new(1, 2),
            "expected matrix entry, found `,`",
            "write matrix entries separated by commas, e.g. `[1, 2; 3, 4]`",
        ),
        (
            "[1,2;3,,4]",
            Span::new(7, 8),
            "expected matrix entry, found `,`",
            "write matrix entries separated by commas, e.g. `[1, 2; 3, 4]`",
        ),
        (
            "[1,;2]",
            Span::new(3, 4),
            "expected matrix entry after `,`, found `;`",
            "remove the trailing comma or add another entry",
        ),
        (
            "[1,2,;3]",
            Span::new(5, 6),
            "expected matrix entry after `,`, found `;`",
            "remove the trailing comma or add another entry",
        ),
        (
            "[1,2;3,]",
            Span::new(7, 8),
            "expected matrix entry after `,`, found `]`",
            "remove the trailing comma or add another entry",
        ),
        (
            "[1,2;3]",
            Span::new(5, 6),
            "matrix row 2 has 1 entry, but row 1 has 2; all rows must have the same length",
            "write rows with the same number of entries, e.g. `[1, 2; 3, 4]`",
        ),
        (
            "[1;2,3]",
            Span::new(3, 6),
            "matrix row 2 has 2 entries, but row 1 has 1; all rows must have the same length",
            "write rows with the same number of entries, e.g. `[1, 2; 3, 4]`",
        ),
        (
            "[1, [2,3]; 4, 5]",
            Span::new(4, 9),
            "matrix entries must be scalar expressions; nested vectors and matrices are not supported",
            "use scalar entries such as `[1, 2; 3, 4]`",
        ),
        (
            "[transpose([1,0;0,1]); 2]",
            Span::new(1, 21),
            "matrix entries must be scalar expressions; nested vectors and matrices are not supported",
            "use scalar entries such as `[1, 2; 3, 4]`",
        ),
        (
            "[1 2; 3 4]",
            Span::new(3, 4),
            "expected `,`, `;`, or `]` in matrix row, found `2`",
            "separate entries with commas and rows with semicolons, e.g. `[1, 2; 3, 4]`",
        ),
        (
            "[1;2",
            Span::new(0, 1),
            "unclosed `[`",
            "add a matching `]`",
        ),
        (
            "[1;2;",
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

    // Empty entries in plain vector literals keep their existing diagnostics.
    let err = parse("[1,,2]").unwrap_err();
    assert_eq!(err.len(), 1);
    assert_eq!(err[0].span, Span::new(3, 4));
    assert_eq!(err[0].message, "expected vector component, found `,`");

    // Mixing nested rows with semicolons is rejected without changing the
    // existing nested matrix literal syntax.
    for (input, span) in [
        ("[[1,2]; [3,4]]", Span::new(6, 7)),
        ("[[1,2], [3,4;5,6]]", Span::new(12, 13)),
    ] {
        let err = parse(input).unwrap_err();
        assert_eq!(err.len(), 1, "{input}");
        assert_eq!(err[0].span, span, "{input}");
        assert!(
            err[0].message.contains("semicolon") && err[0].message.contains("`[[...]]`"),
            "{input}: {:?}",
            err[0].message
        );
        assert!(err[0].hint.is_some(), "{input}");
    }
}
