use super::*;

#[test]
fn parses_ode_prime_shorthand_families_and_initial_conditions() {
    let input = "y' == k*y";
    let Expr::Ode {
        equation,
        dependent,
        independent,
        initial_conditions,
        order,
        span,
    } = expr(input)
    else {
        panic!("expected ODE expression");
    };
    assert_eq!(dependent, "y");
    assert_eq!(independent, "x");
    assert_eq!(order, 1);
    assert!(initial_conditions.is_empty());
    assert_eq!(span, Span::new(0, input.len()));
    let Expr::Equation { lhs, rhs, .. } = *equation else {
        panic!("expected equation");
    };
    assert!(matches!(
        *lhs,
        Expr::Prime {
            ref name,
            order: 1,
            arg: None,
            ..
        } if name == "y"
    ));
    assert!(matches!(
        *rhs,
        Expr::Binary {
            op: BinaryOp::Mul,
            ..
        }
    ));

    let input = "y'(t) == -lambda*y(t)";
    let Expr::Ode {
        equation,
        dependent,
        independent,
        order,
        span,
        ..
    } = expr(input)
    else {
        panic!("expected ODE expression");
    };
    assert_eq!(
        (dependent.as_str(), independent.as_str(), order),
        ("y", "t", 1)
    );
    assert_eq!(span, Span::new(0, input.len()));
    let Expr::Equation { lhs, rhs, .. } = *equation else {
        panic!("expected equation");
    };
    assert!(matches!(
        *lhs,
        Expr::Prime {
            ref name,
            order: 1,
            arg: Some(ref arg),
            ..
        } if name == "y"
            && matches!(&**arg, Expr::Ident { ref name, .. } if name == "t")
    ));
    // -lambda*y(t) parses as (* (- lambda) (y t)).
    let Expr::Binary {
        op: BinaryOp::Mul,
        lhs: rhs_lhs,
        rhs: rhs_rhs,
        ..
    } = *rhs
    else {
        panic!("expected multiplication on RHS");
    };
    assert!(matches!(
        *rhs_lhs,
        Expr::Unary {
            op: UnaryOp::Neg,
            ref expr,
            ..
        } if matches!(&**expr, Expr::Ident { ref name, .. } if name == "lambda")
    ));
    assert!(matches!(
        *rhs_rhs,
        Expr::Call { ref name, ref args, .. }
            if name == "y"
                && args.len() == 1
                && matches!(args[0], Expr::Ident { ref name, .. } if name == "t")
    ));

    let input = "y'' + omega^2 y == 0";
    let Expr::Ode {
        equation,
        dependent,
        independent,
        order,
        initial_conditions,
        ..
    } = expr(input)
    else {
        panic!("expected ODE expression");
    };
    assert_eq!(
        (dependent.as_str(), independent.as_str(), order),
        ("y", "x", 2)
    );
    assert!(initial_conditions.is_empty());
    let Expr::Equation { lhs, .. } = *equation else {
        panic!("expected equation");
    };
    let Expr::Binary {
        op: BinaryOp::Add,
        lhs: lhs_lhs,
        rhs: lhs_rhs,
        ..
    } = *lhs
    else {
        panic!("expected sum");
    };
    assert!(matches!(
        *lhs_lhs,
        Expr::Prime {
            ref name,
            order: 2,
            arg: None,
            ..
        } if name == "y"
    ));
    assert!(matches!(
        *lhs_rhs,
        Expr::Binary {
            op: BinaryOp::ImplicitMul,
            ..
        }
    ));

    let input = "y' == k*y, y(0) == 1";
    let Expr::Ode {
        initial_conditions,
        span,
        ..
    } = expr(input)
    else {
        panic!("expected ODE expression");
    };
    assert_eq!(span, Span::new(0, input.len()));
    assert_eq!(initial_conditions.len(), 1);
    assert_eq!(initial_conditions[0].derivative_order, 0);
    assert!(matches!(
        initial_conditions[0].point,
        Expr::Number { ref value, .. } if value == "0"
    ));
    assert!(matches!(
        initial_conditions[0].value,
        Expr::Number { ref value, .. } if value == "1"
    ));
    assert_eq!(initial_conditions[0].span, Span::new(11, 20));

    let input = "y'' + omega^2 y == 0, y(0) == 1, y'(0) == 0";
    let Expr::Ode {
        initial_conditions,
        order,
        ..
    } = expr(input)
    else {
        panic!("expected ODE expression");
    };
    assert_eq!(order, 2);
    assert_eq!(initial_conditions.len(), 2);
    assert_eq!(
        (
            initial_conditions[0].derivative_order,
            initial_conditions[1].derivative_order
        ),
        (0, 1)
    );
    assert!(matches!(
        initial_conditions[1].point,
        Expr::Number { ref value, .. } if value == "0"
    ));
    assert!(matches!(
        initial_conditions[1].value,
        Expr::Number { ref value, .. } if value == "0"
    ));

    // Reversed derivative order is accepted.
    let input = "y'' + omega^2 y == 0, y'(0) == 1, y(0) == 0";
    let Expr::Ode {
        initial_conditions, ..
    } = expr(input)
    else {
        panic!("expected ODE expression");
    };
    assert_eq!(
        (
            initial_conditions[0].derivative_order,
            initial_conditions[1].derivative_order
        ),
        (1, 0)
    );
}

#[test]
fn parses_explicit_ode_forms_greek_and_whitespace() {
    for (input, expected_code_parts) in [
        ("ode(y' = k*y, y, x)", ("y", "x", 1, 0usize)),
        ("ode(y' == k*y, y, x)", ("y", "x", 1, 0)),
        ("ode(y' = k*y, y, t)", ("y", "t", 1, 0)),
        ("ode(y' = k*y, y, x, y(0) = 1)", ("y", "x", 1, 1)),
        ("ode(y' == k*y, y, x, y(0) == 1)", ("y", "x", 1, 1)),
    ] {
        let Expr::Ode {
            dependent,
            independent,
            order,
            initial_conditions,
            span,
            ..
        } = expr(input)
        else {
            panic!("expected Ode for {input}");
        };
        assert_eq!(
            (
                dependent.as_str(),
                independent.as_str(),
                order,
                initial_conditions.len()
            ),
            expected_code_parts,
            "{input}"
        );
        assert_eq!(span, Span::new(0, input.len()), "{input}");
    }

    let input = "  y'' + ω^2 y == 0  ";
    let Expr::Ode {
        dependent,
        independent,
        order,
        span,
        ..
    } = expr(input)
    else {
        panic!("expected Ode");
    };
    assert_eq!(
        (dependent.as_str(), independent.as_str(), order),
        ("y", "x", 2)
    );
    assert_eq!(span, Span::new(2, input.trim_end().len()));

    let input = "y'(τ) == -λ y(τ)";
    let Expr::Ode {
        dependent,
        independent,
        order,
        ..
    } = expr(input)
    else {
        panic!("expected Ode");
    };
    assert_eq!(
        (dependent.as_str(), independent.as_str(), order),
        ("y", "tau", 1)
    );

    let input = "y'' + ω^2 y == 0, y(0) == 1, y'(0) == φ";
    let Expr::Ode {
        initial_conditions, ..
    } = expr(input)
    else {
        panic!("expected Ode");
    };
    assert_eq!(initial_conditions.len(), 2);
    assert!(matches!(
        initial_conditions[1].value,
        Expr::Ident { ref name, .. } if name == "phi"
    ));

    let input = "a = ode(y' = k*y, y, x)";
    assert!(matches!(
        parse(input).unwrap(),
        Calculation::Assignment { name, value: Expr::Ode { .. }, .. } if name == "a"
    ));

    // Whitespace around the prime is tolerated.
    let input = "y ' == k * y";
    assert!(matches!(expr(input), Expr::Ode { order: 1, .. }));
}

#[test]
fn rejects_malformed_prime_and_ode_syntax_with_positioned_diagnostics() {
    assert_error(
        "y''' == 0",
        Span::new(0, 4),
        "ODE order 3 is not supported; only first- and second-order ODEs are supported",
        Some("first-order"),
    );
    assert_error(
        "' == y",
        Span::new(0, 1),
        "malformed prime: `'` must follow a variable name, e.g. `y'`",
        Some("derivative"),
    );
    assert_error(
        "y + '",
        Span::new(4, 5),
        "malformed prime: `'` must follow a variable name, e.g. `y'`",
        Some("derivative"),
    );
    assert_error(
        "2' == 0",
        Span::new(1, 2),
        "malformed prime: `'` must follow a variable name, e.g. `y'`",
        Some("derivative"),
    );
    assert_error(
        "(y)' == 0",
        Span::new(3, 4),
        "malformed prime: `'` must follow a variable name, e.g. `y'`",
        Some("derivative"),
    );
    assert_error(
        "y' == k*y,",
        Span::new(9, 10),
        "expected initial condition after `,`, found end of input",
        Some("y(0) == 1"),
    );
    assert_error(
        "y' == k*y, , y(0) == 1",
        Span::new(11, 12),
        "expected initial condition, found `,`",
        Some("single comma"),
    );
    assert_error(
        "ode()",
        Span::new(4, 5),
        "expected expression, found `)`",
        Some("matching `)`"),
    );
    assert_error(
        "ode(y' = k*y, y, x",
        Span::new(3, 4),
        "unclosed `(`",
        Some("matching `)`"),
    );
    assert_error(
        "y'(t",
        Span::new(2, 3),
        "unclosed `(`",
        Some("matching `)`"),
    );
    assert_error(
        "ode(y' = k*y, y, x,)",
        Span::new(18, 19),
        "expected initial condition after `,`, found `)`",
        Some("trailing comma"),
    );
    assert_error(
        "ode(y' = k*y, y, x, y(0) = 1,)",
        Span::new(28, 29),
        "expected initial condition after `,`, found `)`",
        Some("trailing comma"),
    );
    assert_error(
        "y' == k*y, y(0) = 1",
        Span::new(16, 17),
        "do not mix `=` and `==`: use `==` for initial conditions in the shorthand",
        Some("ode("),
    );
    assert_error(
        "y' = k*y",
        Span::new(3, 4),
        "ODE shorthand requires `==`, e.g. `y' == k*y`",
        Some("ode("),
    );
    assert_error(
        "ode(y' = k*y, y, x, y(0) == 1)",
        Span::new(25, 27),
        "do not mix `=` and `==` in ode(...); use the same equality operator for the equation and initial conditions",
        Some("same operator"),
    );
    assert_error(
        "ode(y' == k*y, y, x, y(0) = 1)",
        Span::new(26, 27),
        "do not mix `=` and `==` in ode(...); use the same equality operator for the equation and initial conditions",
        Some("same operator"),
    );
    assert_error(
        "y' + 1",
        Span::new(0, 6),
        "prime notation is only valid in an ODE equation with `==`, e.g. `y' == k*y`",
        Some("ode("),
    );
    assert_error(
        "y' == k*y = 1",
        Span::new(10, 11),
        "unexpected `=`: equations are only allowed inside solve(...), nsolve(...), find_root(...), and ode(...)",
        Some("ode(equation, y, x)"),
    );
    assert_error(
        "a = y'",
        Span::new(4, 6),
        "prime notation is only valid in an ODE equation, e.g. `y' == k*y`",
        Some("d/dx"),
    );
    let ode = expr("y' == k*y, y(0) == 1!");
    assert!(
        matches!(
            ode,
            Expr::Ode { ref initial_conditions, .. }
                if matches!(initial_conditions[0].value, Expr::Factorial { .. })
        ),
        "{ode:?}"
    );
}

#[test]
fn rejects_ode_variable_order_and_initial_condition_errors() {
    assert_error(
        "y'(t) + y(x) == 0",
        Span::new(10, 11),
        "conflicting independent variables `t` and `x`; use one independent variable throughout the ODE",
        Some("same variable"),
    );
    assert_error(
        "ode(y' = k*y, 2, x)",
        Span::new(14, 15),
        "expected dependent variable identifier in `ode(...)`, found `2`",
        Some("variable name"),
    );
    assert_error(
        "ode(y' = k*y, y, 2)",
        Span::new(17, 18),
        "expected independent variable identifier in `ode(...)`, found `2`",
        Some("variable name"),
    );
    assert_error(
        "i' == k*i",
        Span::new(0, 2),
        "`i` is the imaginary unit and cannot be used as an ODE dependent variable",
        Some("another variable"),
    );
    assert_error(
        "y'(i) == 0",
        Span::new(3, 4),
        "`i` is the imaginary unit and cannot be used as an ODE independent variable",
        Some("another variable"),
    );
    assert_error(
        "ode(y' = k*y, i, x)",
        Span::new(14, 15),
        "`i` is the imaginary unit and cannot be used as an ODE dependent variable",
        Some("another variable"),
    );
    assert_error(
        "ode(y' = k*y, y, I)",
        Span::new(17, 18),
        "`I` is the imaginary unit and cannot be used as an ODE independent variable",
        Some("another variable"),
    );
    assert_error(
        "ode(y' = k*y, sin, x)",
        Span::new(14, 17),
        "`sin` is a built-in or reserved name and cannot be used as an ODE dependent variable",
        Some("variable name"),
    );
    assert_error(
        "y' == k*y, y'(0) == 1",
        Span::new(11, 21),
        "a first-order ODE initial condition must have the form y(point) = value, not a derivative",
        Some("y(0)"),
    );
    assert_error(
        "y' == k*y, y''(0) == 1",
        Span::new(11, 22),
        "initial condition derivative order 2 must be lower than the ODE order 1",
        Some("y(0)"),
    );
    assert_error(
        "y'' + omega^2 y == 0, y(0) == 1",
        Span::new(22, 31),
        "missing initial condition: a second-order ODE needs 2 initial conditions, found 1",
        Some("add the missing initial condition"),
    );
    assert_error(
        "y' == k*y, y(0) == 1, y(0) == 2",
        Span::new(22, 31),
        "too many initial conditions: a first-order ODE expects at most 1 initial condition, found 2",
        Some("extra initial condition"),
    );
    assert_error(
        "y'' + omega^2 y == 0, y(0) == 1, y(0) == 2",
        Span::new(33, 42),
        "initial condition for `y` is repeated; a second-order ODE needs both `y(point)` and `y'(point)`",
        Some("y'(0)"),
    );
}

#[test]
fn rejects_ode_equation_shape_and_dependent_usage_errors() {
    assert_error(
        "ode(y', y, x)",
        Span::new(4, 6),
        "`ode(...)` expects an equation as the first argument, e.g. `ode(y' = k*y, y, x)`",
        Some("`=` or `==`"),
    );
    assert_error(
        "ode(5, y, x)",
        Span::new(4, 5),
        "`ode(...)` expects an equation as the first argument, e.g. `ode(y' = k*y, y, x)`",
        Some("`=` or `==`"),
    );
    assert_error(
        "ode(y = k*y, y, x)",
        Span::new(4, 11),
        "`ode(...)` needs a derivative of the dependent function `y`, e.g. `y' = ...`",
        Some("ode(y' ="),
    );
    assert_error(
        "x + 1 == 2",
        Span::new(0, 10),
        "ODE solving needs a derivative of a dependent function, e.g. `y'`; algebraic equations with `==` are not supported yet (use solve(...))",
        Some("solve("),
    );
    assert_error(
        "y' + z' == 0",
        Span::new(5, 7),
        "systems of ODEs are not supported; use a single dependent function such as `y`",
        Some("one ODE"),
    );
    assert_error(
        "ode(y' = k*y, z, x)",
        Span::new(4, 6),
        "derivative of `y` does not match the declared dependent variable `z`",
        Some("z'"),
    );
    assert_error(
        "ode(y'(t) = -lambda*y(t), y, x)",
        Span::new(7, 8),
        "independent variable mismatch: `ode(...)` declares `x` but the equation uses `t`",
        Some("declare `t`"),
    );
    assert_error(
        "y' == y(0)",
        Span::new(6, 10),
        "dependent function `y(...)` in an ODE equation must be applied to the independent variable, e.g. `y(x)`",
        Some("independent variable"),
    );
    assert_error(
        "y' == k*y, z(0) == 1",
        Span::new(11, 15),
        "initial condition must have the form `y(point) = value` or `y'(point) = value`",
        Some("initial condition"),
    );
    assert_error(
        "y' == k*y, y(0) + 1 == 2",
        Span::new(11, 19),
        "initial condition must have the form `y(point) = value` or `y'(point) = value`",
        Some("initial condition"),
    );
    assert_error(
        "y' == k*y, y == 1",
        Span::new(11, 12),
        "initial condition must have the form `y(point) = value` or `y'(point) = value`",
        Some("initial condition"),
    );
    assert_error(
        "y' == k*y, y(0) == y",
        Span::new(19, 20),
        "initial condition value must not contain the dependent function `y` or its derivatives",
        Some("initial condition value"),
    );
}

#[test]
fn rejects_internal_identifiers_in_ode_expressions_and_conditions() {
    assert_error(
        "y' == __localcas_ode_y0__",
        Span::new(6, 25),
        "`__localcas_ode_y0__` is a built-in or reserved name and cannot be used in an ODE equation or initial condition",
        Some("`__` are reserved"),
    );
    assert_error(
        "y' == __localcas_ode__*y",
        Span::new(6, 22),
        "`__localcas_ode__` is a built-in or reserved name and cannot be used in an ODE equation or initial condition",
        Some("`__` are reserved"),
    );
    assert_error(
        "ode(y' = __localcas_ode_y0__*y, y, x)",
        Span::new(9, 28),
        "`__localcas_ode_y0__` is a built-in or reserved name and cannot be used in an ODE equation or initial condition",
        Some("`__` are reserved"),
    );
    assert_error(
        "y' == k*y, y(0) == __localcas_ode_y0__",
        Span::new(19, 38),
        "`__localcas_ode_y0__` is a built-in or reserved name and cannot be used in an ODE equation or initial condition",
        Some("`__` are reserved"),
    );
    assert_error(
        "y' == k*y, y(__point) == 1",
        Span::new(13, 20),
        "`__point` is a built-in or reserved name and cannot be used in an ODE equation or initial condition",
        Some("`__` are reserved"),
    );
}
