use super::*;

#[test]
fn parses_pde_suffix_shorthand_and_infers_canonical_variables() {
    let input = "u_t + c*u_x == 0";
    let Expr::Pde {
        equation,
        dependent,
        independent,
        order,
        span,
    } = expr(input)
    else {
        panic!("expected PDE expression");
    };
    assert_eq!(dependent, "u");
    assert_eq!(independent, vec!["x", "t"]);
    assert_eq!(order, 1);
    assert_eq!(span, Span::new(0, input.len()));
    let Expr::Equation {
        lhs,
        rhs,
        span: eq_span,
        ..
    } = *equation
    else {
        panic!("expected equation");
    };
    assert_eq!(eq_span, Span::new(0, input.len()));
    assert!(matches!(
        *lhs,
        Expr::Binary {
            op: BinaryOp::Add,
            ..
        }
    ));
    assert!(matches!(*rhs, Expr::Number { ref value, .. } if value == "0"));

    // Bare base refers to the dependent function and is preserved.
    let Expr::Pde {
        equation,
        dependent,
        independent,
        order,
        ..
    } = expr("u_t + u == 0")
    else {
        panic!("expected PDE expression");
    };
    assert_eq!(
        (dependent.as_str(), independent.clone(), order),
        ("u", vec!["x".to_string(), "t".to_string()], 1)
    );
    let Expr::Equation { lhs, .. } = *equation else {
        panic!("expected equation");
    };
    assert!(matches!(
        *lhs,
        Expr::Binary { rhs, .. }
            if matches!(&*rhs, Expr::Ident { ref name, .. } if name == "u")
    ));

    // Canonical variable order is x, y, z, t regardless of suffix order.
    for (input, variables, op_order) in [
        ("u_t == a*u_x", vec!["x", "t"], 1),
        ("u_x + u_y == 0", vec!["x", "y"], 1),
        ("u_y + u_x == 0", vec!["x", "y"], 1),
        ("u_t == 0", vec!["x", "t"], 1),
        ("u_y + u_z + u_t == 0", vec!["y", "z", "t"], 1),
        ("u_x + u_y + u_z + u_t == 0", vec!["x", "y", "z", "t"], 1),
        ("u_tt == c^2*u_xx", vec!["x", "t"], 2),
        ("u_xx + u_yy == 0", vec!["x", "y"], 2),
        ("u_xy == 0", vec!["x", "y"], 2),
        ("u_tx == 0", vec!["x", "t"], 2),
        ("u_yx == 0", vec!["x", "y"], 2),
        ("u_t == alpha*u_xx", vec!["x", "t"], 2),
        ("u_t + u_x + u_xx == 0", vec!["x", "t"], 2),
    ] {
        let Expr::Pde {
            independent,
            order,
            span,
            ..
        } = expr(input)
        else {
            panic!("expected PDE for {input}");
        };
        assert_eq!(independent, variables, "{input}");
        assert_eq!(order, op_order, "{input}");
        assert_eq!(span, Span::new(0, input.len()), "{input}");
    }

    // A lone time derivative keeps the standard companion spatial variable
    // so `u_t == 0` is `u(x, t) = F(x)`.
    let Expr::Pde {
        independent, order, ..
    } = expr("u_tt == 0")
    else {
        panic!("expected PDE");
    };
    assert_eq!(independent, vec!["x", "t"]);
    assert_eq!(order, 2);
}

#[test]
fn parses_pde_whitespace_greek_unicode_and_bare_parameters() {
    let input = "  u_t  +  c * u_x  ==  0  ";
    let trimmed_end = input.trim_end().len();
    let Expr::Pde {
        dependent,
        independent,
        order,
        span,
        ..
    } = expr(input)
    else {
        panic!("expected PDE");
    };
    assert_eq!(
        (dependent.as_str(), independent, order),
        ("u", vec!["x".to_string(), "t".to_string()], 1)
    );
    assert_eq!(span, Span::new(2, trimmed_end));

    // Unicode whitespace and Greek base/parameter names normalize cleanly.
    let input = "φ_t\u{00a0}+\u{00a0}α*φ_x == 0";
    let Expr::Pde {
        dependent,
        independent,
        order,
        span,
        ..
    } = expr(input)
    else {
        panic!("expected PDE with Greek names");
    };
    assert_eq!(dependent, "phi");
    assert_eq!(independent, vec!["x".to_string(), "t".to_string()]);
    assert_eq!(order, 1);
    assert_eq!(span, Span::new(0, input.len()));

    let Expr::Pde { dependent, .. } = expr("ω_xx == 0") else {
        panic!("expected PDE");
    };
    assert_eq!(dependent, "omega");

    // Greek lambda normalizes to the Python keyword `lambda`; PDE parsing
    // still accepts it as a dependent field name.
    let Expr::Pde {
        dependent,
        independent,
        order,
        span,
        ..
    } = expr("λ_t == 0")
    else {
        panic!("expected PDE with Greek lambda");
    };
    assert_eq!(dependent, "lambda");
    assert_eq!(independent, vec!["x".to_string(), "t".to_string()]);
    assert_eq!(order, 1);
    assert_eq!(span, Span::new(0, "λ_t == 0".len()));

    // Ordinary underscore identifiers in the same PDE stay parameters.
    let Expr::Pde {
        dependent,
        independent,
        ..
    } = expr("u_t == v_0*T_1*x_max + a_b + u")
    else {
        panic!("expected PDE");
    };
    assert_eq!(dependent, "u");
    assert_eq!(independent, vec!["x", "t"]);
}

#[test]
fn pde_interpretation_is_contextual_to_top_level_double_equals() {
    // Ordinary algebra `==` (no PDE suffix) auto-solves instead of routing to PDE.
    for input in ["v_0 == 0", "T_1 == 0", "x_max == 0", "a_b == 0"] {
        let Calculation::Expression(expr) = parse(input).unwrap() else {
            panic!("expected auto-solve expression for {input}");
        };
        assert!(
            matches!(expr, Expr::Call { ref name, ref args, .. }
                if name == "solve"
                    && args.len() == 1
                    && matches!(args[0], Expr::Equation { .. })),
            "{input}: {expr:?}"
        );
    }

    // Expressions without a top-level `==` are ordinary expressions.
    assert!(matches!(expr("u_t"), Expr::Ident { ref name, .. } if name == "u_t"));
    assert!(matches!(
        expr("u_t + c*u_x"),
        Expr::Binary {
            op: BinaryOp::Add,
            ..
        }
    ));
    assert!(matches!(
        expr("solve(u_t = 0, x)"),
        Expr::Call { ref name, .. } if name == "solve"
    ));

    // Assignments keep their meaning, including underscore targets.
    let Calculation::Assignment { name, value, .. } = parse("u_t = 5").unwrap() else {
        panic!("expected assignment");
    };
    assert_eq!(name, "u_t");
    assert!(matches!(value, Expr::Number { ref value, .. } if value == "5"));
    let Calculation::Assignment { name, value, .. } = parse("a = u_t + u_x").unwrap() else {
        panic!("expected assignment");
    };
    assert_eq!(name, "a");
    assert!(matches!(value, Expr::Binary { .. }));

    // Raw Sage and ODE prime shorthand are unchanged.
    assert!(matches!(
        parse("sage: u_t == 0").unwrap(),
        Calculation::RawSage { .. }
    ));
    assert!(matches!(
        expr("y' == k*y"),
        Expr::Ode {
            order: 1,
            ref dependent,
            ..
        } if dependent == "y"
    ));
    assert!(matches!(
        expr("y' == k*y, y(0) == 1"),
        Expr::Ode { ref initial_conditions, .. } if initial_conditions.len() == 1
    ));
    assert!(matches!(expr("ode(y' = k*y, y, x)"), Expr::Ode { .. }));
    // A suffix identifier alongside a top-level prime stays ODE syntax.
    assert!(matches!(expr("y' == u_t"), Expr::Ode { .. }));
}

#[test]
fn rejects_pde_reserved_bases_imaginary_names_and_malformed_suffixes() {
    assert_error(
        "i_t == 0",
        Span::new(0, 3),
        "`i` is the imaginary unit and cannot be used as a PDE dependent variable",
        Some("another variable"),
    );
    assert_error(
        "I_x + I_y == 0",
        Span::new(0, 3),
        "`I` is the imaginary unit and cannot be used as a PDE dependent variable",
        Some("another variable"),
    );
    assert_error(
        "sin_t == 0",
        Span::new(0, 5),
        "`sin` is a built-in or reserved name and cannot be used as a PDE dependent variable",
        Some("variable name"),
    );
    assert_error(
        "pi_t == 0",
        Span::new(0, 4),
        "`pi` is a built-in or reserved name and cannot be used as a PDE dependent variable",
        Some("variable name"),
    );
    assert_error(
        "u_t == v_x",
        Span::new(7, 10),
        "multiple dependent fields `u` and `v` in one PDE equation; use a single dependent function such as `u`",
        Some("one dependent function"),
    );
    assert_error(
        "u_t == u_a",
        Span::new(7, 10),
        "malformed PDE suffix `a` on `u_a`; suffixes may use only letters x, y, z, t",
        Some("u_t"),
    );
    assert_error(
        "u_t == u_ts",
        Span::new(7, 11),
        "malformed PDE suffix `ts` on `u_ts`; suffixes may use only letters x, y, z, t",
        Some("u_xx"),
    );
    assert_error(
        "u_t == u_0",
        Span::new(7, 10),
        "malformed PDE suffix `0` on `u_0`; suffixes may use only letters x, y, z, t",
        Some("u_t"),
    );
    assert_error(
        "u_a + u_t == 0",
        Span::new(0, 3),
        "malformed PDE suffix `a` on `u_a`; suffixes may use only letters x, y, z, t",
        Some("u_t"),
    );
    assert_error(
        "u_t == u_τ",
        Span::new(7, 11),
        "malformed PDE suffix `tau` on `u_tau`; suffixes may use only letters x, y, z, t",
        Some("u_t"),
    );
    assert_error(
        "u_t + i_x == 0",
        Span::new(6, 9),
        "`i` is the imaginary unit and cannot be used as a PDE dependent variable",
        Some("another variable"),
    );
    let (span, message, hint) = parse_error("u_t == u_");
    assert_eq!(span, Span::new(7, 9));
    assert!(
        message.contains("empty PDE suffix") && message.contains("u_"),
        "{message:?}"
    );
    assert!(hint.unwrap_or_default().contains("u_t"));

    assert_error(
        "u_t == u(x, t)",
        Span::new(7, 14),
        "PDE shorthand does not use explicit function calls like `u(...)`; write bare `u` for the function value or suffix partials such as `u_t`",
        Some("u_t + c*u_x == 0"),
    );
    assert_error(
        "u_t == u_x(t)",
        Span::new(7, 13),
        "`u_x` is a PDE derivative term and cannot be used as a function call",
        Some("u_x"),
    );
}

#[test]
fn rejects_pde_leftover_tokens_conditions_and_internal_names() {
    assert_error(
        "u_t == alpha*u_xx, u(x,0) == f(x)",
        Span::new(17, 18),
        "initial and boundary conditions are not supported for PDEs yet",
        Some("raw `sage:`"),
    );
    assert_error(
        "u_t == 0, u(0,x) == 1",
        Span::new(8, 9),
        "initial and boundary conditions are not supported for PDEs yet",
        Some("boundary conditions"),
    );
    assert_error(
        "u_t == 0 == 1",
        Span::new(9, 11),
        "unexpected `==` in PDE equation",
        Some("one PDE equation"),
    );
    assert_error(
        "u_t + c*u_x = 0",
        Span::new(12, 13),
        "PDE shorthand requires `==`, e.g. `u_t + c*u_x == 0`",
        Some("raw `sage:`"),
    );
    assert_error(
        "u_t == __localcas_pde_u_t__",
        Span::new(7, 27),
        "`__localcas_pde_u_t__` is a built-in or reserved name and cannot be used in a PDE equation",
        Some("`__` are reserved"),
    );
}
