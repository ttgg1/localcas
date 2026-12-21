use super::*;

fn span_of(input: &str, needle: &str) -> Span {
    let start = input
        .find(needle)
        .unwrap_or_else(|| panic!("{needle:?} not in {input:?}"));
    Span::new(start, start + needle.len())
}

fn last_span_of(input: &str, needle: &str) -> Span {
    let start = input
        .rfind(needle)
        .unwrap_or_else(|| panic!("{needle:?} not in {input:?}"));
    Span::new(start, start + needle.len())
}

fn nth_span_of(input: &str, needle: &str, n: usize) -> Span {
    let start = input
        .match_indices(needle)
        .nth(n)
        .unwrap_or_else(|| panic!("occurrence {n} of {needle:?} not in {input:?}"))
        .0;
    Span::new(start, start + needle.len())
}

#[test]
fn parses_top_level_double_equals_as_single_argument_solve_call() {
    let input = "  x^2 - 5x + 6 == 0  ";
    let expected_span = Span::new(input.find('x').expect("x"), input.trim_end().len());
    let Calculation::Expression(expr) = parse(input).unwrap() else {
        panic!("expected expression");
    };
    let Expr::Call { name, args, span } = expr else {
        panic!("expected solve call");
    };
    assert_eq!(name, "solve");
    assert_eq!(span, expected_span);
    assert_eq!(args.len(), 1);
    let Expr::Equation {
        lhs,
        rhs,
        span: equation_span,
    } = &args[0]
    else {
        panic!("expected equation argument");
    };
    assert_eq!(*equation_span, expected_span);
    assert!(matches!(**lhs, Expr::Binary { .. }));
    assert!(matches!(**rhs, Expr::Number { ref value, .. } if value == "0"));

    // A bare complex equation uses the same canonical AST and full span.
    let input = "x^2 == -1";
    let Calculation::Expression(expr) = parse(input).unwrap() else {
        panic!("expected expression");
    };
    let Expr::Call { name, args, span } = expr else {
        panic!("expected solve call");
    };
    assert_eq!(name, "solve");
    assert_eq!(span, Span::new(0, input.len()));
    assert_eq!(args.len(), 1);
    let Expr::Equation {
        lhs,
        rhs,
        span: equation_span,
    } = &args[0]
    else {
        panic!("expected equation argument");
    };
    assert_eq!(*equation_span, Span::new(0, input.len()));
    assert!(matches!(
        **lhs,
        Expr::Binary {
            op: BinaryOp::Pow,
            ..
        }
    ));
    assert!(matches!(
        **rhs,
        Expr::Unary {
            op: UnaryOp::Neg,
            ..
        }
    ));
}

#[test]
fn equation_arguments_accept_double_equals_in_solve_numerics_and_lists() {
    // solve(...) accepts both `=` and `==` for single equations.
    for input in ["solve(x^2 == -1)", "solve(x^2 == -1, x)"] {
        let Calculation::Expression(call) = parse(input).unwrap() else {
            panic!("expected expression for {input}");
        };
        let Expr::Call { name, args, span } = call else {
            panic!("expected solve call for {input}");
        };
        assert_eq!(name, "solve", "{input}");
        assert_eq!(span, Span::new(0, input.len()), "{input}");
        assert!(matches!(args[0], Expr::Equation { .. }), "{input}");
    }
    assert!(matches!(
        parse("solve(x^2 = -1, x)").unwrap(),
        Calculation::Expression(Expr::Call { ref args, .. })
            if matches!(args[0], Expr::Equation { .. })
    ));

    // Equation lists accept either operator, including mixed lists.
    for input in [
        "solve([x + y == 3, x - y == 1], [x, y])",
        "solve([x + y == 3, x - y = 1], [x, y])",
    ] {
        let Calculation::Expression(call) = parse(input).unwrap() else {
            panic!("expected expression for {input}");
        };
        let Expr::Call { name, args, .. } = call else {
            panic!("expected solve call for {input}");
        };
        assert_eq!(name, "solve", "{input}");
        let Expr::EquationList { equations, .. } = &args[0] else {
            panic!("expected equation list for {input}: {:?}", args[0]);
        };
        assert_eq!(equations.len(), 2, "{input}");
        assert!(equations
            .iter()
            .all(|eq| matches!(eq, Expr::Equation { .. })));

        let one_arg = input.replacen(", [x, y])", ")", 1);
        let Calculation::Expression(call) = parse(one_arg.as_str()).unwrap() else {
            panic!("expected one-argument system expression for {input}");
        };
        assert!(matches!(
            call,
            Expr::Call { ref args, .. }
                if matches!(args[0], Expr::EquationList { .. })
        ));
    }

    // Numerics and transforms accept both equation operators too.
    let Calculation::Expression(nsolve) = parse("nsolve(cos(x) == x, x=0.7)").unwrap() else {
        panic!("expected nsolve expression");
    };
    assert!(matches!(
        nsolve,
        Expr::NSolve { equation, var, .. }
            if matches!(*equation, Expr::Equation { .. }) && var == "x"
    ));
    let Calculation::Expression(find_root) = parse("find_root(x^2 == 4, x=0..3)").unwrap() else {
        panic!("expected find_root expression");
    };
    assert!(matches!(
        find_root,
        Expr::FindRoot { expr, var, .. }
            if matches!(*expr, Expr::Equation { .. }) && var == "x"
    ));
}

#[test]
fn keeps_assignment_constants_and_ode_pde_shorthand_routing_intact() {
    assert!(matches!(
        parse("a = 5").unwrap(),
        Calculation::Assignment { ref name, .. } if name == "a"
    ));
    assert!(matches!(
        parse("a = const").unwrap(),
        Calculation::ConstantDeclaration { ref name, .. } if name == "a"
    ));
    assert!(matches!(
        parse("a == 5").unwrap(),
        Calculation::Expression(Expr::Call { ref name, ref args, .. })
            if name == "solve"
                && matches!(&args[0], Expr::Equation { lhs, .. }
                    if matches!(&**lhs, Expr::Ident { name, .. } if name == "a"))
    ));

    // Prime-bearing ODE shorthand and suffix PDE shorthand keep priority.
    assert!(matches!(
        parse("y' == k*y").unwrap(),
        Calculation::Expression(Expr::Ode {
            order: 1,
            ref dependent,
            ..
        }) if dependent == "y"
    ));
    assert!(matches!(
        parse("u_t + c*u_x == 0").unwrap(),
        Calculation::Expression(Expr::Pde { ref dependent, .. }) if dependent == "u"
    ));

    // Non-PDE, non-ODE top-level equations now auto-solve instead of routing to ODE.
    for input in ["x + 1 == 2", "v_0 == 0", "T_1 == 0"] {
        let Calculation::Expression(expr) = parse(input).unwrap() else {
            panic!("expected expression for {input}");
        };
        let Expr::Call { name, args, span } = expr else {
            panic!("expected solve call for {input}: {expr:?}");
        };
        assert_eq!(name, "solve", "{input}");
        assert_eq!(args.len(), 1, "{input}");
        assert!(matches!(args[0], Expr::Equation { .. }), "{input}");
        assert_eq!(span, Span::new(0, input.len()), "{input}");
    }
}

#[test]
fn rejects_malformed_mixed_extra_and_leftover_equation_operators() {
    assert_error(
        "x^2 = 4",
        span_of("x^2 = 4", "="),
        "unexpected `=`: a leading `name = ...` is an assignment; write a top-level equation with `==` or use solve(...) / ode(...)",
        Some("lhs == rhs"),
    );
    assert_error(
        "x^2 == 4 = 5",
        last_span_of("x^2 == 4 = 5", "="),
        "unexpected `=` in equation: use a single `=` or `==` operator (do not mix or repeat equation operators)",
        Some("solve(equation, variable)"),
    );
    assert_error(
        "x^2 == 4 == 5",
        last_span_of("x^2 == 4 == 5", "=="),
        "unexpected `==` in equation: use a single `=` or `==` operator (do not mix or repeat equation operators)",
        Some("solve(equation, variable)"),
    );
    assert_error(
        "x^2 = 1 == 2",
        last_span_of("x^2 = 1 == 2", "=="),
        "unexpected `==` in equation: use a single `=` or `==` operator (do not mix or repeat equation operators)",
        Some("solve(equation, variable)"),
    );
    assert_error(
        "x^2 == == 4",
        nth_span_of("x^2 == == 4", "==", 1),
        "unexpected `==` after `==` in equation: use one equation operator (`=` or `==`)",
        Some("both sides"),
    );
    assert_error(
        "x^2 ==",
        Span::new(6, 6),
        "expected expression after `==` in equation, found end of input",
        Some("both sides"),
    );
    assert_error(
        "== 4",
        Span::new(0, 2),
        "expected expression before `==`",
        Some("solve("),
    );
    assert_error(
        "x^2 == 1, y == 2",
        span_of("x^2 == 1, y == 2", ","),
        "top-level `==` auto-solve accepts one equation; use solve([equations], [variables]) for a system",
        Some("solve(["),
    );
    assert_error(
        "x = 1 == 2",
        last_span_of("x = 1 == 2", "=="),
        "unexpected `==`: top-level equation shorthand accepts one equation such as `x^2 == 4`",
        Some("solve(equation, variable)"),
    );
    assert_error(
        "solve(x^2 == 1 == 2, x)",
        last_span_of("solve(x^2 == 1 == 2, x)", "=="),
        "unexpected `==` in equation: use a single `=` or `==` operator (do not mix or repeat equation operators)",
        Some("solve(equation, variable)"),
    );
    assert_error(
        "solve(x^2 = 1 = 2, x)",
        last_span_of("solve(x^2 = 1 = 2, x)", "="),
        "unexpected `=` in equation: use a single `=` or `==` operator (do not mix or repeat equation operators)",
        Some("solve(equation, variable)"),
    );
    assert_error(
        "solve([x = 1 = 2], [x])",
        last_span_of("solve([x = 1 = 2], [x])", "="),
        "unexpected `=` in equation: use a single `=` or `==` operator (do not mix or repeat equation operators)",
        Some("solve(equation, variable)"),
    );
}
