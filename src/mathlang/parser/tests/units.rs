use super::*;
use crate::mathlang::ast::ConversionTarget;
use crate::mathlang::units::{UnitExponent, UnitExpr, UnitFactor};

fn exp(numerator: i64, denominator: i64) -> UnitExponent {
    UnitExponent::new(numerator, denominator).expect("non-zero denominator")
}

fn unit_expr(id: &str) -> UnitExpr {
    UnitExpr::single(id, exp(1, 1))
}

fn make_unit(factors: &[(&str, i64, i64)]) -> UnitExpr {
    UnitExpr::from_factors(
        factors.iter().map(|(id, numerator, denominator)| {
            UnitFactor::new(*id, exp(*numerator, *denominator))
        }),
    )
    .expect("valid unit exponents")
}

#[test]
fn accepts_unit_quantities_units_and_conversions() {
    for input in [
        "5 m",
        "5m",
        "9.81 m/s^2",
        "100 km/h",
        "sin(90 deg)",
        "5 ft + 2 in to m",
        "5 m to ft",
        "50 mph -> km/h",
        "5 m to base",
        "5 m to s",
        "unit(m)",
        "unit(m/s)",
        "unit(kg m/s^2)",
        "unit((m/s)^2)",
        "unit(J/(kg K))",
        "unit(kg * m / s^2)",
        "unit( m / s )",
        "unit(((m/s)))",
        "unit(m/s*s)",
        "1 m / s ^ 2",
        "phi * unit(m)",
        "2 * unit(m)",
        "2 pi unit(m)",
        "#hbar * #c to eV nm",
        "#k_B * 300 K to eV",
        "25 °C to °F",
        "1 µm",
        "1 μm",
        "1 um",
        "1 Ω",
        "1 Å",
        "1 °",
        "1 °C",
        "1 °F",
        "1 celsius",
        "1 fahrenheit",
        "1 m2",
        "1 s-1",
        "1 m^-1",
        "1 m^(1/2)",
        "1 m^(-3/2)",
        "1 m ^ 2",
        "1 m/s ^ 2",
        "1 J/(kg K)",
        "1 m/(kg s)",
        "1 m * (kg s)",
        "1 m * s",
        "1 m/s * kg",
        "1 m s",
        "1 ms",
        "1 mmHg",
        "1 mol",
        "1 dam",
        "1 dm",
        "1 Mm",
        "1 meters",
        "1 kilometers",
        "1 millimeters",
        "1 micrometers",
        "1 microseconds",
        "1 nanoseconds",
        "1 feet",
        "1 seconds",
        "1 minutes",
        "1 hours",
        "1 liters",
        "1 MeV",
        "1 GeV",
        "1 kPa",
        "1 ns",
        "1 kWh",
        "1 kcal",
        "1 mbar",
        "1 μm2",
        "1 Ω2",
        "d = 5 m to ft",
        "5 m to (kg m/s^2)",
        "(30 deg to rad)",
        "((5 m) to ft)",
        "to = 5",
        "to + 1",
        "to(2)",
        "to = const",
        "2 * to",
        "2 to",
        "5*m",
        "5 * m",
        "5 x",
        "5 phi",
        "5 m * 3 s",
        "2 kg * 3 m",
        "(5 m) * s",
        "(5 m)^2",
    ] {
        assert!(parse(input).is_ok(), "expected `{input}` to parse");
    }
}

#[test]
fn parses_quantities_with_canonical_unit_expressions_and_spans() {
    for (input, expected_value, expected_unit, span_end) in [
        ("5 m", "5", unit_expr("m"), 3),
        ("5m", "5", unit_expr("m"), 2),
        (
            "5 m2",
            "5",
            unit_expr("m").pow(exp(2, 1)).expect("valid unit power"),
            4,
        ),
        (
            "5 m^2",
            "5",
            unit_expr("m").pow(exp(2, 1)).expect("valid unit power"),
            5,
        ),
        (
            "5 m ^ 2",
            "5",
            unit_expr("m").pow(exp(2, 1)).expect("valid unit power"),
            7,
        ),
        (
            "5 s-1",
            "5",
            unit_expr("s").pow(exp(-1, 1)).expect("valid unit power"),
            5,
        ),
        (
            "5 m^-1",
            "5",
            unit_expr("m").pow(exp(-1, 1)).expect("valid unit power"),
            6,
        ),
        (
            "5 m^(1/2)",
            "5",
            unit_expr("m").pow(exp(1, 2)).expect("valid unit power"),
            9,
        ),
        (
            "5 m^(-3/2)",
            "5",
            unit_expr("m").pow(exp(-3, 2)).expect("valid unit power"),
            10,
        ),
        (
            "9.81 m/s^2",
            "9.81",
            make_unit(&[("m", 1, 1), ("s", -2, 1)]),
            10,
        ),
        (
            "100 km/h",
            "100",
            make_unit(&[("km", 1, 1), ("h", -1, 1)]),
            8,
        ),
        (
            "1 J/(kg K)",
            "1",
            make_unit(&[("J", 1, 1), ("kg", -1, 1), ("K", -1, 1)]),
            10,
        ),
        (
            "1 m/(kg s)",
            "1",
            make_unit(&[("m", 1, 1), ("kg", -1, 1), ("s", -1, 1)]),
            10,
        ),
        ("1 m s", "1", make_unit(&[("m", 1, 1), ("s", 1, 1)]), 5),
        ("1 ms", "1", unit_expr("ms"), 4),
        ("1 µm", "1", unit_expr("um"), 5),
        ("1 μm", "1", unit_expr("um"), 5),
        ("1 um", "1", unit_expr("um"), 4),
        ("1 Ω", "1", unit_expr("ohm"), 4),
        ("1 Å", "1", unit_expr("angstrom"), 4),
        ("1 °", "1", unit_expr("deg"), 4),
        ("1 °C", "1", unit_expr("degC"), 5),
        ("1 °F", "1", unit_expr("degF"), 5),
        ("1 °C", "1", unit_expr("degC"), 5),
        ("1 meters", "1", unit_expr("m"), 8),
        ("1 feet", "1", unit_expr("ft"), 6),
        ("1 kilometers", "1", unit_expr("km"), 12),
        ("1 MeV", "1", unit_expr("MeV"), 5),
        ("1 kWh", "1", unit_expr("kWh"), 5),
        ("1 mmHg", "1", unit_expr("mmHg"), 6),
        ("1 mol", "1", unit_expr("mol"), 5),
        ("1 μs", "1", unit_expr("us"), 5),
    ] {
        let parsed = expr(input);
        let Expr::Quantity {
            value,
            unit: actual_unit,
            span,
        } = parsed
        else {
            panic!("{input}: expected quantity, got {parsed:?}");
        };
        assert!(
            matches!(&*value, Expr::Number { value: actual, .. } if actual == expected_value),
            "{input}: value {value:?}"
        );
        assert_eq!(actual_unit, expected_unit, "{input}");
        assert_eq!(span, Span::new(0, span_end), "{input}");
    }

    let Expr::Call { name, args, span } = expr("sin(90 deg)") else {
        panic!("expected call");
    };
    assert_eq!(name, "sin");
    assert_eq!(span, Span::new(0, 11));
    assert!(matches!(
        &args[0],
        Expr::Quantity { unit, span, .. }
            if *unit == unit_expr("deg") && *span == Span::new(4, 10)
    ));
}

#[test]
fn parses_unit_quantities_and_conversions_with_spans() {
    for (input, expected_unit, end) in [
        ("unit(m)", unit_expr("m"), 7),
        ("unit(m/s)", make_unit(&[("m", 1, 1), ("s", -1, 1)]), 9),
        (
            "unit(kg m/s^2)",
            make_unit(&[("kg", 1, 1), ("m", 1, 1), ("s", -2, 1)]),
            14,
        ),
        ("unit((m/s)^2)", make_unit(&[("m", 2, 1), ("s", -2, 1)]), 13),
        (
            "unit(J/(kg K))",
            make_unit(&[("J", 1, 1), ("kg", -1, 1), ("K", -1, 1)]),
            14,
        ),
    ] {
        let parsed = expr(input);
        assert_eq!(
            parsed,
            Expr::UnitQuantity {
                unit: expected_unit,
                span: Span::new(0, end),
            },
            "{input}"
        );
    }

    let Expr::Binary {
        op: BinaryOp::Mul,
        lhs,
        rhs,
        span,
    } = expr("phi * unit(m)")
    else {
        panic!("expected product");
    };
    assert_eq!(span, Span::new(0, 13));
    assert!(matches!(*lhs, Expr::Ident { ref name, .. } if name == "phi"));
    assert!(matches!(
        *rhs,
        Expr::UnitQuantity { ref unit, span }
            if *unit == unit_expr("m") && span == Span::new(6, 13)
    ));

    let Expr::Conversion {
        expr: inner,
        target,
        span,
    } = expr("5 m to ft")
    else {
        panic!("expected conversion");
    };
    assert_eq!(span, Span::new(0, 9));
    assert!(matches!(
        *inner,
        Expr::Quantity { ref unit, span, .. }
            if *unit == unit_expr("m") && span == Span::new(0, 3)
    ));
    assert_eq!(target, ConversionTarget::Units(unit_expr("ft")));

    let Expr::Conversion { target, span, .. } = expr("5 m to base") else {
        panic!("expected conversion");
    };
    assert_eq!(target, ConversionTarget::Base);
    assert_eq!(span, Span::new(0, 11));

    let Expr::Conversion {
        expr: inner,
        target,
        span,
    } = expr("5 ft + 2 in to m")
    else {
        panic!("expected conversion");
    };
    assert_eq!(span, Span::new(0, 16));
    assert_eq!(target, ConversionTarget::Units(unit_expr("m")));
    assert!(matches!(
        *inner,
        Expr::Binary {
            op: BinaryOp::Add,
            ref lhs,
            ref rhs,
            ..
        } if matches!(&**lhs, Expr::Quantity { ref unit, .. } if *unit == unit_expr("ft"))
            && matches!(&**rhs, Expr::Quantity { ref unit, .. } if *unit == unit_expr("in"))
    ));

    let Expr::Conversion {
        expr: inner,
        target,
        span,
    } = expr("#hbar * #c to eV nm")
    else {
        panic!("expected conversion");
    };
    assert_eq!(span, Span::new(0, 19));
    assert_eq!(
        target,
        ConversionTarget::Units(make_unit(&[("eV", 1, 1), ("nm", 1, 1)]))
    );
    assert!(matches!(
        *inner,
        Expr::Binary {
            op: BinaryOp::Mul,
            ..
        }
    ));

    let Expr::Conversion {
        expr: inner,
        target,
        span,
    } = expr("100 km/h -> m/s")
    else {
        panic!("expected conversion");
    };
    assert_eq!(span, Span::new(0, 15));
    assert_eq!(
        target,
        ConversionTarget::Units(make_unit(&[("m", 1, 1), ("s", -1, 1)]))
    );
    assert!(matches!(
        *inner,
        Expr::Quantity { ref unit, .. } if *unit == make_unit(&[("km", 1, 1), ("h", -1, 1)])
    ));

    let Calculation::Assignment { name, value, .. } = parse("d = 5 m to ft").unwrap() else {
        panic!("expected assignment");
    };
    assert_eq!(name, "d");
    assert!(matches!(value, Expr::Conversion { .. }));
}

#[test]
fn quantity_suffix_precedence_and_collision_rules() {
    // `5*m` keeps `m` as a variable; `5 m` is a quantity.
    let Expr::Binary {
        op: BinaryOp::Mul,
        lhs,
        rhs,
        span,
    } = expr("5*m")
    else {
        panic!("expected explicit multiplication");
    };
    assert_eq!(span, Span::new(0, 3));
    assert!(matches!(*lhs, Expr::Number { .. }));
    assert!(matches!(*rhs, Expr::Ident { ref name, .. } if name == "m"));

    // Explicit `*` followed by a scalar ends the unit suffix.
    let Expr::Binary {
        op: BinaryOp::Mul,
        lhs,
        rhs,
        ..
    } = expr("2 kg * 3 m")
    else {
        panic!("expected two quantities multiplied");
    };
    assert!(matches!(*lhs, Expr::Quantity { ref unit, .. } if *unit == unit_expr("kg")));
    assert!(matches!(*rhs, Expr::Quantity { ref unit, .. } if *unit == unit_expr("m")));

    // `*` followed by a unit continues the unit expression.
    assert!(matches!(
        expr("5 m * s"),
        Expr::Quantity { unit, .. } if unit == make_unit(&[("m", 1, 1), ("s", 1, 1)])
    ));
    assert!(matches!(
        expr("5 m * 3 s"),
        Expr::Binary {
            op: BinaryOp::Mul,
            lhs,
            rhs,
            ..
        } if matches!(*lhs, Expr::Quantity { ref unit, .. } if *unit == unit_expr("m"))
            && matches!(*rhs, Expr::Quantity { ref unit, .. } if *unit == unit_expr("s"))
    ));

    // Parenthesized quantity ends the suffix before `* s` (variable `s`).
    let Expr::Binary {
        op: BinaryOp::Mul,
        lhs,
        rhs,
        ..
    } = expr("(5 m) * s")
    else {
        panic!("expected product");
    };
    assert!(matches!(*lhs, Expr::Quantity { ref unit, .. } if *unit == unit_expr("m")));
    assert!(matches!(*rhs, Expr::Ident { ref name, .. } if name == "s"));

    // Explicit `*` before a variable does not attach a unit suffix.
    assert!(matches!(
        expr("5*m"),
        Expr::Binary {
            op: BinaryOp::Mul,
            rhs,
            ..
        } if matches!(*rhs, Expr::Ident { ref name, .. } if name == "m")
    ));
    assert!(matches!(
        expr("5 x"),
        Expr::Binary {
            op: BinaryOp::ImplicitMul,
            ..
        }
    ));
    assert!(matches!(
        expr("5 phi"),
        Expr::Binary {
            op: BinaryOp::ImplicitMul,
            ..
        }
    ));
    // Only numeric literals start quantity suffixes; bare `x m` stays
    // implicit variable multiplication.
    let Expr::Binary {
        op: BinaryOp::ImplicitMul,
        lhs,
        rhs,
        ..
    } = expr("x m")
    else {
        panic!("expected variable multiplication");
    };
    assert!(matches!(*lhs, Expr::Ident { ref name, .. } if name == "x"));
    assert!(matches!(*rhs, Expr::Ident { ref name, .. } if name == "m"));
    assert!(matches!(
        expr("unit(m/s*s)"),
        Expr::UnitQuantity { unit, .. } if unit == unit_expr("m")
    ));
    assert!(matches!(
        expr("unit(((m/s)))"),
        Expr::UnitQuantity { unit, .. } if unit == make_unit(&[("m", 1, 1), ("s", -1, 1)])
    ));
}

#[test]
fn to_remains_usable_as_an_ordinary_variable_name() {
    assert!(matches!(expr("to"), Expr::Ident { ref name, .. } if name == "to"));
    assert!(matches!(
        expr("to + 1"),
        Expr::Binary {
            op: BinaryOp::Add,
            lhs,
            ..
        } if matches!(*lhs, Expr::Ident { ref name, .. } if name == "to")
    ));
    assert!(matches!(
        expr("to(2)"),
        Expr::Call { ref name, ref args, .. } if name == "to" && args.len() == 1
    ));
    assert!(matches!(
        expr("2 * to"),
        Expr::Binary {
            op: BinaryOp::Mul,
            rhs,
            ..
        } if matches!(*rhs, Expr::Ident { ref name, .. } if name == "to")
    ));
    assert!(matches!(
        expr("2 to"),
        Expr::Binary {
            op: BinaryOp::ImplicitMul,
            rhs,
            ..
        } if matches!(*rhs, Expr::Ident { ref name, .. } if name == "to")
    ));
    assert!(matches!(
        expr("x to y"),
        Expr::Binary {
            op: BinaryOp::ImplicitMul,
            ..
        }
    ));
    let Calculation::Assignment { name, value, .. } = parse("to = 5").unwrap() else {
        panic!("expected assignment");
    };
    assert_eq!(name, "to");
    assert!(matches!(value, Expr::Number { .. }));
    assert!(matches!(
        parse("to = const").unwrap(),
        Calculation::ConstantDeclaration { ref name, .. } if name == "to"
    ));
}

#[test]
fn preserves_collisions_and_existing_arrow_syntax() {
    // Bare unit symbols remain ordinary variables unless in a unit context.
    for input in [
        "m", "s", "G", "C", "K", "phi", "gamma", "i", "I", "ft", "in", "mol", "min",
    ] {
        assert!(
            matches!(&expr(input), Expr::Ident { name, .. } if name == input),
            "{input}: {:?}",
            expr(input)
        );
    }
    assert!(matches!(
        expr("5*m"),
        Expr::Binary {
            op: BinaryOp::Mul,
            lhs,
            rhs,
            ..
        } if matches!(*lhs, Expr::Number { .. })
            && matches!(*rhs, Expr::Ident { ref name, .. } if name == "m")
    ));
    assert!(matches!(
        expr("lim x->0 sin(x)/x"),
        Expr::Limit { var, .. } if var == "x"
    ));
    assert!(matches!(expr("lim x->(pi/2) sin(x)"), Expr::Limit { .. }));
    assert!(matches!(expr("y' == k*y"), Expr::Ode { .. }));
}

#[test]
fn quantity_suffix_preserves_function_call_lookahead() {
    let Expr::Binary {
        op: BinaryOp::ImplicitMul,
        lhs,
        rhs,
        ..
    } = expr("2 sec(x)")
    else {
        panic!("expected `2 * sec(x)`, got {:?}", expr("2 sec(x)"));
    };
    assert!(matches!(*lhs, Expr::Number { .. }));
    assert!(matches!(
        *rhs,
        Expr::Call { ref name, ref args, .. }
            if name == "sec"
                && args.len() == 1
                && matches!(args[0], Expr::Ident { ref name, .. } if name == "x")
    ));

    let Expr::Binary {
        op: BinaryOp::ImplicitMul,
        lhs,
        rhs,
        ..
    } = expr("2 min(1, 2)")
    else {
        panic!("expected `2 * min(1, 2)`, got {:?}", expr("2 min(1, 2)"));
    };
    assert!(matches!(*lhs, Expr::Number { .. }));
    assert!(matches!(
        *rhs,
        Expr::Call { ref name, ref args, .. } if name == "min" && args.len() == 2
    ));

    let Expr::Binary {
        op: BinaryOp::Mul,
        lhs,
        rhs,
        ..
    } = expr("5 m * sec(x)")
    else {
        panic!("expected `(5 m) * sec(x)`, got {:?}", expr("5 m * sec(x)"));
    };
    assert!(matches!(*lhs, Expr::Quantity { ref unit, .. } if *unit == unit_expr("m")));
    assert!(matches!(
        *rhs,
        Expr::Call { ref name, .. } if name == "sec"
    ));
}

#[test]
fn parses_parenthesized_conversion_targets_with_symbolic_lhs() {
    for (input, expected) in [
        (
            "#hbar * #c to (eV nm)",
            make_unit(&[("eV", 1, 1), ("nm", 1, 1)]),
        ),
        (
            "#hbar * #c -> (eV nm)",
            make_unit(&[("eV", 1, 1), ("nm", 1, 1)]),
        ),
        ("x to (m/s)", make_unit(&[("m", 1, 1), ("s", -1, 1)])),
        ("phi * unit(m) to (ft)", unit_expr("ft")),
        ("x -> ((m/s))", make_unit(&[("m", 1, 1), ("s", -1, 1)])),
    ] {
        let parsed = expr(input);
        match parsed {
            Expr::Conversion { target, .. } => {
                assert_eq!(
                    target,
                    ConversionTarget::Units(expected),
                    "{input}: wrong target"
                );
            }
            other => panic!("{input}: expected conversion, got {other:?}"),
        }
    }

    assert_error(
        "d/dx (5 m) to (foo)",
        Span::new(15, 18),
        "unknown unit `foo`",
        Some("m"),
    );
}

#[test]
fn rejects_unit_exponent_overflow_with_positioned_diagnostics() {
    assert_error(
        "5 m^9223372036854775807 m",
        Span::new(24, 25),
        "unit exponent is too large",
        Some("m^2"),
    );
    assert_error(
        "5 m9223372036854775807^2",
        Span::new(22, 24),
        "unit exponent is too large",
        Some("m^2"),
    );
    assert_error(
        "5 m^(1/4000000000) m^(1/4000000000)",
        Span::new(19, 35),
        "unit exponent is too large",
        Some("m^2"),
    );
    assert_error(
        "unit((m^9223372036854775807)^2)",
        Span::new(28, 30),
        "unit exponent is too large",
        Some("m^2"),
    );
}

#[test]
fn rejects_malformed_unit_forms_with_positioned_diagnostics() {
    assert_error(
        "5 m to",
        Span::new(6, 6),
        "expected conversion target after `to`, found end of input",
        Some("to base"),
    );
    assert_error(
        "5 m ->",
        Span::new(6, 6),
        "expected conversion target after `->`, found end of input",
        Some("-> base"),
    );
    assert_error(
        "5 m to optimal",
        Span::new(7, 14),
        "`to optimal` is not implemented yet",
        Some("to base"),
    );
    assert_error(
        "5 m -> optimal",
        Span::new(7, 14),
        "`-> optimal` is not implemented yet",
        Some("to base"),
    );
    assert_error(
        "5 m to ()",
        Span::new(8, 9),
        "expected unit expression, found `)`",
        Some("m"),
    );
    assert_error(
        "5 m to foo",
        Span::new(7, 10),
        "unknown unit `foo`",
        Some("m"),
    );
    assert_error(
        "unit()",
        Span::new(5, 6),
        "`unit(...)` expects 1 argument, found 0",
        Some("unit(m)"),
    );
    assert_error(
        "unit(m, s)",
        Span::new(8, 9),
        "`unit(...)` expects 1 argument, found 2",
        Some("unit(m)"),
    );
    assert_error(
        "unit(m, s, kg)",
        Span::new(8, 9),
        "`unit(...)` expects 1 argument, found 3",
        Some("unit(m)"),
    );
    assert_error(
        "unit(foo)",
        Span::new(5, 8),
        "unknown unit `foo`",
        Some("m"),
    );
    assert_error(
        "unit(5)",
        Span::new(5, 6),
        "expected unit expression, found `5`",
        Some("m"),
    );
    assert_error(
        "unit(m + s)",
        Span::new(7, 8),
        "unexpected `+` in unit expression",
        Some("kg m/s^2"),
    );
    assert_error(
        "unit(m /)",
        Span::new(8, 9),
        "expected unit expression, found `)`",
        Some("m"),
    );
    assert_error(
        "unit(m * )",
        Span::new(9, 10),
        "expected unit expression, found `)`",
        Some("m"),
    );
    assert_error(
        "unit(m ** s)",
        Span::new(8, 9),
        "expected unit expression, found `*`",
        Some("m"),
    );
    assert_error(
        "unit(m/s",
        Span::new(4, 5),
        "unclosed `(`",
        Some("matching `)`"),
    );
    assert_error(
        "unit(m^^2)",
        Span::new(7, 8),
        "expected a unit exponent after `^`, found `^`",
        Some("m^2"),
    );
    assert_error(
        "5 m^^2",
        Span::new(4, 5),
        "expected a unit exponent after `^`, found `^`",
        Some("m^2"),
    );
    assert_error(
        "5 m to m^^2",
        Span::new(9, 10),
        "expected a unit exponent after `^`, found `^`",
        Some("m^2"),
    );
    assert_error(
        "5 m^x",
        Span::new(4, 5),
        "expected a unit exponent after `^`, found `x`",
        Some("m^2"),
    );
    assert_error(
        "5 m^2.5",
        Span::new(4, 7),
        "unit exponent must be an integer or rational, found `2.5`",
        Some("m^(1/2)"),
    );
    assert_error(
        "5 m to m^1.5",
        Span::new(9, 12),
        "unit exponent must be an integer or rational, found `1.5`",
        Some("m^(1/2)"),
    );
    assert_error(
        "5 m to m/",
        Span::new(9, 9),
        "expected unit expression, found end of input",
        Some("m"),
    );
}
