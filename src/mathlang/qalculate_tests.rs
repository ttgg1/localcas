use super::*;
use crate::cas::BackendFeature;
use crate::mathlang::ast::{BinaryOp, Calculation, ConversionTarget, Expr};
use crate::mathlang::diagnostics::Span;
use crate::mathlang::parser::parse;
use crate::mathlang::units::{UnitExponent, UnitExpr, UnitFactor};
use crate::mathlang::CalculationKind;

fn qalc(input: &str) -> String {
    let Calculation::Expression(expr) = parse(input).unwrap() else {
        panic!("{input}: expected expression");
    };
    expr_to_qalculate(&expr).unwrap_or_else(|diag| panic!("{input}: {diag:?}"))
}

fn unsupported(input: &str) -> Diagnostic {
    let calculation =
        parse(input).unwrap_or_else(|diags| panic!("{input}: parse failed: {diags:?}"));
    calculation_to_qalculate(&calculation).expect_err(&format!("{input}: should be unsupported"))
}

fn span_of(calculation: &Calculation) -> Span {
    match calculation {
        Calculation::Expression(expr) => expr.span(),
        Calculation::Assignment { span, .. }
        | Calculation::ConstantDeclaration { span, .. }
        | Calculation::RawSage { span, .. } => *span,
    }
}

fn number(value: &str) -> Expr {
    Expr::Number {
        value: value.to_string(),
        span: Span::new(0, 1),
    }
}

fn ident(name: &str) -> Expr {
    Expr::Ident {
        name: name.to_string(),
        span: Span::new(0, 1),
    }
}

fn manual_call(name: &str, args: Vec<Expr>) -> Expr {
    Expr::Call {
        name: name.to_string(),
        args,
        span: Span::new(0, 1),
    }
}

fn unit_expr(factors: &[(&str, i64)]) -> UnitExpr {
    UnitExpr::from_factors(
        factors
            .iter()
            .map(|(id, exponent)| UnitFactor::new(*id, UnitExponent::from_int(*exponent))),
    )
    .expect("valid unit expression")
}

fn assert_unsupported_diagnostic(input: &str, diagnostic: &Diagnostic, feature_phrase: &str) {
    assert!(
        diagnostic
            .message
            .starts_with("unsupported by Qalculate! backend:"),
        "{input}: {}",
        diagnostic.message
    );
    assert!(
        diagnostic.message.contains(feature_phrase),
        "{input}: {}",
        diagnostic.message
    );
    assert!(
        diagnostic.message.contains("Qalculate!")
            && diagnostic.message.contains("SageMath")
            && diagnostic.message.contains("Settings"),
        "{input}: {}",
        diagnostic.message
    );
    let hint = diagnostic.hint.as_deref().unwrap_or("");
    assert!(
        hint.contains("SageMath") && hint.contains("Settings"),
        "{input}: {hint}"
    );
}

#[test]
fn qalculate_operators_precedence_numbers_and_constants() {
    for (input, expected) in [
        ("2 * x", "2*x"),
        ("2x", "2*x"),
        ("2(x+1)", "2*(x+1)"),
        ("x/(x+1)", "x/(x+1)"),
        ("(x+1)(x-1)", "(x+1)*(x-1)"),
        ("x/(x*2)", "x/(x*2)"),
        ("-(x + 1)", "-(x+1)"),
        ("(x + 1)^2", "(x+1)^2"),
        ("(1/x)^2", "(1/x)^2"),
        ("(x^2)^3", "(x^2)^3"),
        ("2^3^2", "2^3^2"),
        ("-x^2", "-x^2"),
        ("1 - (2 - 3)", "1-(2-3)"),
        ("pi + e + inf", "pi+e+infinity"),
        ("i^2", "i^2"),
        ("2i", "2*i"),
        ("I + oo + infinity", "i+infinity+infinity"),
        ("golden_ratio", "golden"),
        ("catalan", "catalan"),
        ("05 + .5e2", "5+0.5e2"),
        ("007", "7"),
        (".5", "0.5"),
        ("1.50", "1.50"),
        ("j*x", "j*x"),
    ] {
        assert_eq!(qalc(input), expected, "{input}");
    }
}

#[test]
fn qalculate_normalizes_number_literals() {
    for (value, expected) in [
        ("0", "0"),
        ("05", "5"),
        (".5", "0.5"),
        ("00.25", "0.25"),
        ("2e3", "2e3"),
        ("001e-2", "1e-2"),
    ] {
        assert_eq!(normalize_number_literal(value), expected, "{value}");
    }
}

#[test]
fn qalculate_function_mappings_and_arity_checks() {
    for (input, expected) in [
        ("sin(x)", "sin(x)"),
        ("cos(x)", "cos(x)"),
        ("tan(x)", "tan(x)"),
        ("cot(x)", "cot(x)"),
        ("sec(x)", "sec(x)"),
        ("csc(x)", "csc(x)"),
        ("asin(x)", "asin(x)"),
        ("arcsin(x)", "asin(x)"),
        ("acos(x)", "acos(x)"),
        ("arccos(x)", "acos(x)"),
        ("atan(x)", "atan(x)"),
        ("arctan(x)", "atan(x)"),
        ("sinh(x)", "sinh(x)"),
        ("cosh(x)", "cosh(x)"),
        ("tanh(x)", "tanh(x)"),
        ("asinh(x)", "asinh(x)"),
        ("acosh(x)", "acosh(x)"),
        ("atanh(x)", "atanh(x)"),
        ("ln(x)", "ln(x)"),
        ("log(x)", "ln(x)"),
        ("log(x, 2)", "ln(x)/ln(2)"),
        ("exp(x)", "exp(x)"),
        ("sqrt(x + 1)", "sqrt(x+1)"),
        ("abs(x - 1)", "abs(x-1)"),
        ("round(2.6)", "round(2.6)"),
        ("floor(2.6)", "floor(2.6)"),
        ("ceil(2.1)", "ceil(2.1)"),
        ("sgn(-2)", "sgn(-2)"),
        ("gcd(12, 18)", "gcd(12, 18)"),
        ("lcm(4, 6)", "lcm(4, 6)"),
        ("mod(10, 3)", "mod(10, 3)"),
        ("gamma(5)", "gamma(5)"),
        ("erf(1)", "erf(1)"),
        ("simplify(x + x)", "x+x"),
        ("expand((x+1)^2)", "(x+1)^2"),
    ] {
        assert_eq!(qalc(input), expected, "{input}");
    }

    for (name, expected_text) in [
        ("sin", "1 argument"),
        ("log", "1 or 2 arguments"),
        ("gcd", "at least 2 arguments"),
        ("mod", "2 arguments"),
        ("simplify", "1 argument"),
        ("expand", "1 argument"),
    ] {
        let expr = match name {
            "gcd" => manual_call("gcd", vec![number("2")]),
            "mod" => manual_call("mod", vec![number("2")]),
            "log" => manual_call("log", vec![]),
            "simplify" | "expand" => manual_call(name, vec![]),
            _ => manual_call(name, vec![number("1"), number("2")]),
        };
        let diagnostic = expr_to_qalculate(&expr).unwrap_err();
        assert!(
            diagnostic.message.contains(expected_text),
            "{name}: {}",
            diagnostic.message
        );
        assert!(
            diagnostic.message.contains(name)
                && diagnostic.message.contains("Qalculate!")
                && diagnostic.message.contains("SageMath")
                && diagnostic.message.contains("Settings"),
            "{name}: {}",
            diagnostic.message
        );
    }
}

#[test]
fn qalculate_lowers_complex_and_combinatorics_calls() {
    for (input, expected) in [
        ("conjugate(3 + 4i)", "conj(3+4*i)"),
        ("conj(3 + 4i)", "conj(3+4*i)"),
        ("re(z + 1)", "re(z+1)"),
        ("real_part(3 + 4i)", "re(3+4*i)"),
        ("im(3 + 4i)", "im(3+4*i)"),
        ("imag_part(x)", "im(x)"),
        ("arg(i)", "arg(i)"),
        ("polar(2, pi/3)", "2*exp(i*pi/3)"),
        ("rect(2, pi/3)", "2*cos(pi/3)+i*2*sin(pi/3)"),
        ("2*polar(2, pi/3)", "2*2*exp(i*pi/3)"),
        ("2*rect(2, pi/3)", "2*(2*cos(pi/3)+i*2*sin(pi/3))"),
        ("binom(n,j)", "comb(n, j)"),
        ("choose(n, j)", "comb(n, j)"),
        ("factorial(n)", "factorial(n)"),
        ("Factorial(n)", "factorial(n)"),
        ("n!", "factorial(n)"),
        ("(5; 2)", "comb(5, 2)"),
        ("perm(5,2)", "perm(5, 2)"),
        ("arrangements(5,2)", "perm(5, 2)"),
        ("falling_factorial(n,j)", "factorial(n)/factorial(n-j)"),
        ("rising_factorial(n,j)", "gamma(n+j)/gamma(n)"),
        (
            "multinomial(3,1,2)",
            "factorial(3+1+2)/(factorial(3)*factorial(1)*factorial(2))",
        ),
    ] {
        assert_eq!(qalc(input), expected, "{input}");
    }
}

#[test]
fn qalculate_lowers_calculus_forms_and_validates_bound_variables() {
    for (input, expected) in [
        ("int x dx", "integrate(x)"),
        ("int 0..1 x^2 dx", "integrate(x^2, 0, 1, x)"),
        ("int 0..pi sin(x) dx", "integrate(sin(x), 0, pi, x)"),
        ("d/dx sin(x)", "diff(sin(x), x)"),
        ("sum 1/n^2, n=1..inf", "sum(1/n^2, 1, infinity, n)"),
        ("prod 1/n, n=1..5", "product(1/n, 1, 5, n)"),
        ("integrate(sin(x), x)", "integrate(sin(x))"),
        ("integrate(sin(x), x, 0, pi)", "integrate(sin(x), 0, pi, x)"),
        ("integrate(sin(x), 0, 1, x)", "integrate(sin(x), 0, 1, x)"),
        ("integrate(x, x, a, b)", "integrate(x, a, b, x)"),
        ("integrate(x, a, b, x)", "integrate(x, a, b, x)"),
        ("product(x, n, a, b)", "product(x, a, b, n)"),
        ("product(x, a, b, n)", "product(x, a, b, n)"),
        ("diff(x^3, x)", "diff(x^3, x)"),
        ("product(x, x, 1, 5)", "product(x, 1, 5, x)"),
    ] {
        assert_eq!(qalc(input), expected, "{input}");
    }

    let manual_sum_friendly =
        manual_call("sum", vec![ident("x"), ident("n"), ident("a"), ident("b")]);
    assert_eq!(
        expr_to_qalculate(&manual_sum_friendly).unwrap(),
        "sum(x, a, b, n)"
    );
    let manual_sum_qalc_order =
        manual_call("sum", vec![ident("x"), ident("a"), ident("b"), ident("n")]);
    assert_eq!(
        expr_to_qalculate(&manual_sum_qalc_order).unwrap(),
        "sum(x, a, b, n)"
    );

    for (input, call_name) in [
        ("integrate(x, y, z, x)", "integrate"),
        ("integrate(x, x, 0, n)", "integrate"),
        ("product(x, n, a, n)", "product"),
    ] {
        let diagnostic = unsupported(input);
        assert!(
            diagnostic.message.contains(call_name)
                && diagnostic.message.contains("ambiguous")
                && diagnostic.message.contains("bound variables"),
            "{input}: {}",
            diagnostic.message
        );
        assert_unsupported_diagnostic(input, &diagnostic, "ambiguous");
    }

    for (arg2, arg4) in [("n", "x"), ("y", "z")] {
        let manual = manual_call(
            "sum",
            vec![ident("x"), ident(arg2), ident("a"), ident(arg4)],
        );
        let diagnostic = expr_to_qalculate(&manual).unwrap_err();
        assert!(
            diagnostic.message.contains("sum")
                && diagnostic.message.contains("ambiguous")
                && diagnostic.message.contains("bound variables"),
            "sum({arg2}, {arg4}): {}",
            diagnostic.message
        );
        assert_unsupported_diagnostic("sum", &diagnostic, "ambiguous");
    }

    let manual_sum = manual_call(
        "sum",
        vec![ident("x"), ident("x"), number("1"), number("5")],
    );
    assert_eq!(expr_to_qalculate(&manual_sum).unwrap(), "sum(x, 1, 5, x)");
    let manual_sum_qalc_order = manual_call(
        "sum",
        vec![ident("x"), number("1"), number("5"), ident("x")],
    );
    assert_eq!(
        expr_to_qalculate(&manual_sum_qalc_order).unwrap(),
        "sum(x, 1, 5, x)"
    );

    for (input, call_name) in [
        ("int x dt", "integrate"),
        ("d/dt sin(t)", "diff"),
        ("sum 1/k, k=1..5", "sum"),
        ("prod k, k=1..5", "product"),
        ("diff(x^2, theta)", "diff"),
    ] {
        let diagnostic = unsupported(input);
        assert_call_form_or_bound_diagnostic(input, call_name, &diagnostic);
    }

    for (input, call_name) in [
        ("integrate(x, 0)", "integrate"),
        ("integrate(x, x, 0)", "integrate"),
        ("diff(x^2)", "diff"),
        ("product(x, 1, 2)", "product"),
    ] {
        let diagnostic = unsupported(input);
        assert_call_form_or_bound_diagnostic(input, call_name, &diagnostic);
    }

    let manual = Expr::Integral {
        integrand: Box::new(ident("x")),
        var: "x".to_string(),
        lower: Some(Box::new(number("0"))),
        upper: None,
        span: Span::new(3, 9),
    };
    let diagnostic = expr_to_qalculate(&manual).unwrap_err();
    assert_eq!(diagnostic.span, Span::new(3, 9));
    assert!(diagnostic.message.contains("integrate"));

    let manual = manual_call(
        "sum",
        vec![ident("y"), ident("y"), number("1"), number("5")],
    );
    assert_eq!(expr_to_qalculate(&manual).unwrap(), "sum(y, 1, 5, y)");
}

fn assert_call_form_or_bound_diagnostic(input: &str, call_name: &str, diagnostic: &Diagnostic) {
    assert!(
        diagnostic
            .message
            .starts_with("unsupported by Qalculate! backend:"),
        "{input}: {}",
        diagnostic.message
    );
    assert!(
        diagnostic.message.contains(call_name) || diagnostic.message.contains("bound variable"),
        "{input}: {}",
        diagnostic.message
    );
    assert!(
        diagnostic.message.contains("Qalculate!")
            && diagnostic.message.contains("SageMath")
            && diagnostic.message.contains("Settings"),
        "{input}: {}",
        diagnostic.message
    );
}

#[test]
fn qalculate_lowers_solve_equation_lists_and_rejects_systems() {
    for (input, expected) in [
        ("solve(x^2 = 4)", "solve(x^2 = 4)"),
        ("solve(x^2 == 4)", "solve(x^2 = 4)"),
        ("solve(x^2 = 4, x)", "solve(x^2 = 4, x)"),
        ("solve(x^2 = 4, y)", "solve(x^2 = 4, y)"),
        ("solve(x^2 + y^2 = 4, x)", "solve(x^2+y^2 = 4, x)"),
        ("solve(i*x = 1)", "solve(i*x = 1)"),
        ("x^2 == 4", "solve(x^2 = 4)"),
    ] {
        assert_eq!(qalc(input), expected, "{input}");
    }

    for input in [
        "solve(x^2 = 4 + y)",
        "solve(4 = 4)",
        "solve([x+y=3, x-y=1], [x,y])",
        "solve([x+y=3, x-y=1])",
        "solve([x+y=3], [x,y])",
    ] {
        let diagnostic = unsupported(input);
        assert_eq!(diagnostic.span, span_of(&parse(input).unwrap()), "{input}");
        assert!(
            diagnostic.message.contains("solve") || diagnostic.message.contains("equation list"),
            "{input}: {}",
            diagnostic.message
        );
        assert!(
            diagnostic.message.contains("Qalculate!")
                && diagnostic.message.contains("SageMath")
                && diagnostic.message.contains("Settings"),
            "{input}: {}",
            diagnostic.message
        );
    }

    let equation_list = Expr::EquationList {
        equations: vec![
            Expr::Equation {
                lhs: Box::new(ident("x")),
                rhs: Box::new(number("1")),
                span: Span::new(0, 1),
            },
            Expr::Equation {
                lhs: Box::new(ident("y")),
                rhs: Box::new(number("2")),
                span: Span::new(0, 1),
            },
        ],
        span: Span::new(0, 1),
    };
    let diagnostic = expr_to_qalculate(&equation_list).unwrap_err();
    assert!(diagnostic.message.contains("equation lists"));
    assert!(diagnostic.message.contains("Qalculate!"));

    let diagnostic = unsupported("solve(x^2 = 4, theta)");
    assert!(diagnostic.message.contains("theta"));
    assert!(diagnostic.message.contains("bound variable"));

    for (input, count) in [("solve(x^2 = 4 + y)", 2), ("solve(4 = 4)", 0)] {
        let diagnostic = unsupported(input);
        assert!(
            diagnostic.message.contains(&format!("found {count}")),
            "{input}: {}",
            diagnostic.message
        );
    }
}

#[test]
fn qalculate_lowers_units_conversions_and_rejects_dimension_mismatches() {
    for (input, expected) in [
        ("5 m", "5 m"),
        ("25 °C", "25 celsius"),
        ("77 degF", "77 fahrenheit"),
        ("5 G", "5 gauss"),
        ("5 m to ft", "5 m to ft"),
        ("5 m to base", "5 m to base"),
        ("100 km/h to m/s", "100 km/h to m/s"),
        ("unit(m)", "1 m"),
        ("unit(kg m/s^2)", "1 kg*m/s^2"),
        ("unit(J/(kg K))", "1 J/(kg*K)"),
        ("5 m/s^2", "5 m/s^2"),
        ("5 m + 2 ft", "5 m+2 ft"),
        ("x + 5 m", "x+5 m"),
        ("5 s^-1", "5 s^-1"),
        ("5 m*s", "5 m*s"),
    ] {
        assert_eq!(qalc(input), expected, "{input}");
    }

    let reciprocal = Expr::Quantity {
        value: Box::new(number("5")),
        unit: UnitExpr::single("s", UnitExponent::from_int(-1)),
        span: Span::new(0, 1),
    };
    assert_eq!(expr_to_qalculate(&reciprocal).unwrap(), "5 s^-1");

    // The symmetric prod/sum AST forms cover the same call lowering.
    let manual_prod = manual_call(
        "product",
        vec![ident("x"), ident("x"), number("1"), number("5")],
    );
    assert_eq!(
        expr_to_qalculate(&manual_prod).unwrap(),
        "product(x, 1, 5, x)"
    );

    let rational = Expr::Quantity {
        value: Box::new(number("4")),
        unit: UnitExpr::single("m", UnitExponent::new(1, 2).unwrap()),
        span: Span::new(0, 1),
    };
    assert_eq!(expr_to_qalculate(&rational).unwrap(), "4 m^(1/2)");

    let multi_denominator = Expr::Quantity {
        value: Box::new(number("1")),
        unit: unit_expr(&[("m", 1), ("kg", -1), ("s", -1)]),
        span: Span::new(0, 1),
    };
    assert_eq!(expr_to_qalculate(&multi_denominator).unwrap(), "1 m/(kg*s)");

    let parenthesized_value = Expr::Quantity {
        value: Box::new(manual_call(
            "simplify",
            vec![Expr::Binary {
                op: BinaryOp::Div,
                lhs: Box::new(number("1")),
                rhs: Box::new(number("2")),
                span: Span::new(0, 1),
            }],
        )),
        unit: unit_expr(&[("m", 1)]),
        span: Span::new(0, 1),
    };
    assert_eq!(expr_to_qalculate(&parenthesized_value).unwrap(), "(1/2) m");

    for (input, expected) in [
        ("(5 m)^2", "(5 m)^2"),
        ("x/(5 m)", "x/(5 m)"),
        ("x^(5 m)", "x^(5 m)"),
        ("2/(unit(m))", "2/(1 m)"),
        ("x*(5 m)", "x*(5 m)"),
        ("(5 m)*x", "(5 m)*x"),
        ("5 m to ft", "5 m to ft"),
        ("5 m + 2 ft", "5 m+2 ft"),
        ("5 m/s^2", "5 m/s^2"),
    ] {
        assert_eq!(qalc(input), expected, "{input}");
    }

    for input in ["(x m)^2", "x m to ft"] {
        let diagnostic = unsupported(input);
        assert!(
            diagnostic.message.contains("`m`")
                && diagnostic.message.contains("reserved as a Qalculate! unit"),
            "{input}: {}",
            diagnostic.message
        );
        assert_unsupported_diagnostic(input, &diagnostic, "reserved as");
    }

    let huge_negative_unit = Expr::Quantity {
        value: Box::new(number("1")),
        unit: UnitExpr::from_factors([
            UnitFactor::new("m", UnitExponent::from_int(1)),
            UnitFactor::new("s", UnitExponent::from_int(i64::MIN)),
        ])
        .expect("valid unit expression"),
        span: Span::new(0, 1),
    };
    assert_eq!(
        expr_to_qalculate(&huge_negative_unit).unwrap(),
        "1 m/s^9223372036854775808"
    );

    for input in ["5 m to s", "5 m + 2 s"] {
        let diagnostic = unsupported(input);
        assert_eq!(diagnostic.span, span_of(&parse(input).unwrap()), "{input}");
        assert!(
            diagnostic.message.contains("incompatible units"),
            "{input}: {}",
            diagnostic.message
        );
        assert_unsupported_diagnostic(input, &diagnostic, "incompatible units");
    }

    let symbolic_conversion = Expr::Conversion {
        expr: Box::new(Expr::Quantity {
            value: Box::new(ident("x")),
            unit: unit_expr(&[("m", 1)]),
            span: Span::new(0, 1),
        }),
        target: ConversionTarget::Units(unit_expr(&[("ft", 1)])),
        span: Span::new(0, 1),
    };
    assert_eq!(
        expr_to_qalculate(&symbolic_conversion).unwrap(),
        "x m to ft"
    );
}

#[test]
fn qalculate_constant_table_and_alias_mapping_are_consistent() {
    let physical = QALCULATE_CONSTANTS
        .iter()
        .filter(|constant| constant.is_physical)
        .count();
    let mathematical = QALCULATE_CONSTANTS
        .iter()
        .filter(|constant| !constant.is_physical)
        .count();
    assert_eq!(physical, 19);
    assert_eq!(mathematical, 5);
    assert_eq!(QALCULATE_CONSTANTS.len(), 24);

    for constant in QALCULATE_CONSTANTS {
        assert_eq!(qalc_constant_name(constant.slug), Some(constant.qalc_name));
        assert!(constant_token_supported(constant.slug));
        if constant.is_physical {
            assert_eq!(
                qalc_constant_name(&format!("#{}", constant.slug)),
                Some(constant.qalc_name)
            );
            assert_eq!(
                qalc_constant_name(&format!("#{}", constant.preferred_alias)),
                Some(constant.qalc_name)
            );
            assert!(constant_token_supported(&format!(
                "#{}",
                constant.preferred_alias
            )));
        } else {
            assert_eq!(
                qalc_constant_name(constant.preferred_alias),
                Some(constant.qalc_name)
            );
        }
        for alias in constant.aliases {
            assert_eq!(
                qalc_constant_name(&format!("#{alias}")),
                Some(constant.qalc_name),
                "{} #alias {alias}",
                constant.slug
            );
            if !constant.is_physical {
                assert_eq!(
                    qalc_constant_name(alias),
                    Some(constant.qalc_name),
                    "{} alias {alias}",
                    constant.slug
                );
            }
        }
        assert!(!constant.title.is_empty());
        assert!(!constant.description.is_empty());
        assert!(!constant.value.is_empty());
        assert!(!constant.latex.is_empty());
        if !constant.is_physical {
            assert!(constant.units.is_none());
        }
    }

    for token in supported_constant_tokens() {
        assert!(
            constant_token_supported(token),
            "supported token {token} must resolve"
        );
        assert!(
            constant_token_supported(&format!("#{token}")),
            "supported hashed token #{token} must resolve"
        );
    }

    for (token, expected) in [
        ("#c", "c"),
        ("#speed_of_light_in_vacuum", "c"),
        ("#speed_of_light", "c"),
        ("#h", "Planck"),
        ("#Planck", "Planck"),
        ("#hbar", "hbar"),
        ("#G", "G"),
        ("#gravitational_constant", "G"),
        ("#newtonian_constant_of_gravitation", "G"),
        ("#g", "g_0"),
        ("#e", "e_charge"),
        ("#eV", "eV"),
        ("#R", "gas_constant"),
        ("#alpha", "alpha"),
        ("#N_A", "avogadro"),
        ("#k_B", "k_B"),
        ("#k", "k_B"),
        ("#sigma", "sigma"),
        ("#Rydberg", "Rydberg"),
        ("#m_e", "m_e"),
        ("#m_p", "m_p"),
        ("#m_n", "m_n"),
        ("#u", "u"),
        ("#epsilon_0", "epsilon_0"),
        ("#mu_0", "mu_0"),
    ] {
        assert_eq!(qalc_constant_name(token), Some(expected), "{token}");
    }

    assert_eq!(qalc_constant_name("inf"), Some("infinity"));
    assert_eq!(qalc_constant_name("oo"), Some("infinity"));
    assert_eq!(qalc_constant_name("infinity"), Some("infinity"));
    assert!(constant_token_supported("inf"));
    assert!(!constant_token_supported("euler_gamma"));
    assert!(!constant_token_supported("#Wien"));
    assert_eq!(qalc_constant_name("#Wien"), None);
    assert_eq!(qalc_constant_name("not_a_constant"), None);
}

#[test]
fn qalculate_rejects_free_identifiers_reserved_by_qalculate() {
    for (input, kind) in [
        ("s + 1", "unit"),
        ("m + 1", "unit"),
        ("km", "unit"),
        ("celsius", "unit"),
        ("fahrenheit", "unit"),
        ("gauss", "unit"),
        ("c", "constant"),
        ("G", "constant"),
        ("alpha", "constant"),
        ("eV", "constant"),
        ("h", "constant"),
        ("sin + 1", "function"),
        ("SIN + 1", "function"),
        ("simplify + 1", "function"),
    ] {
        let calculation = parse(input).unwrap_or_else(|diags| panic!("{input}: {diags:?}"));
        let diagnostic =
            calculation_to_qalculate(&calculation).expect_err(&format!("{input} must be rejected"));
        let first = input.split_whitespace().next().unwrap_or(input);
        assert_eq!(
            diagnostic.span,
            Span::new(0, first.len()),
            "{input}: {}",
            diagnostic.message
        );
        assert!(
            diagnostic.message.contains("reserved as")
                && diagnostic.message.contains(&format!("Qalculate! {kind}")),
            "{input}: {}",
            diagnostic.message
        );
        assert_unsupported_diagnostic(input, &diagnostic, "reserved as");
    }

    for input in ["x + 1", "y", "z", "n", "a + 1", "myvar"] {
        let expected = input.replace(' ', "");
        assert_eq!(qalc(input), expected, "{input}");
    }

    let assignment = parse("a = 5").unwrap();
    let (display, code, kind) = calculation_to_qalculate(&assignment).unwrap();
    assert_eq!(display, "a = 5");
    assert_eq!(code, "5");
    assert_eq!(kind, CalculationKind::Assignment { name: "a".into() });

    let assignment = parse("myvar = 7").unwrap();
    let (display, code, kind) = calculation_to_qalculate(&assignment).unwrap();
    assert_eq!(display, "myvar = 7");
    assert_eq!(code, "7");
    assert_eq!(
        kind,
        CalculationKind::Assignment {
            name: "myvar".into()
        }
    );
}

#[test]
fn qalculate_lowers_physical_and_mathematical_constants() {
    for (input, expected) in [
        ("#c", "c"),
        ("#speed_of_light_in_vacuum", "c"),
        ("#speed_of_light", "c"),
        ("#Planck", "Planck"),
        ("#h", "Planck"),
        ("#hbar", "hbar"),
        ("#G", "G"),
        ("#g", "g_0"),
        ("#e", "e_charge"),
        ("#eV", "eV"),
        ("#R", "gas_constant"),
        ("#alpha", "alpha"),
        ("#N_A", "avogadro"),
        ("#k_B", "k_B"),
        ("#sigma", "sigma"),
        ("#Rydberg", "Rydberg"),
        ("#m_e", "m_e"),
        ("#u", "u"),
        ("#epsilon_0", "epsilon_0"),
        ("#mu_0", "mu_0"),
        ("pi", "pi"),
        ("e", "e"),
        ("i", "i"),
        ("I", "i"),
        ("golden_ratio", "golden"),
        ("catalan", "catalan"),
        ("inf", "infinity"),
        ("oo", "infinity"),
        ("infinity", "infinity"),
    ] {
        assert_eq!(qalc(input), expected, "{input}");
    }

    for constant in QALCULATE_CONSTANTS {
        let expr = Expr::PhysicalConstant {
            name: constant.slug.to_string(),
            span: Span::new(0, 1),
        };
        if constant.is_physical {
            assert_eq!(
                expr_to_qalculate(&expr).unwrap(),
                constant.qalc_name,
                "{}",
                constant.slug
            );
        } else {
            assert_eq!(
                ident_to_qalculate(constant.slug, Span::new(0, 1)).unwrap(),
                constant.qalc_name,
                "{}",
                constant.slug
            );
        }
    }

    for input in ["#Wien", "#unknown_constant"] {
        let diagnostic = unsupported(input);
        assert!(
            diagnostic.message.contains("#Wien")
                || diagnostic.message.contains("#unknown_constant"),
            "{input}: {}",
            diagnostic.message
        );
        assert_unsupported_diagnostic(input, &diagnostic, "physical constant");
    }

    for name in [
        "euler_gamma",
        "log2",
        "khinchin",
        "glaisher",
        "twinprime",
        "mertens",
    ] {
        let diagnostic = unsupported(name);
        assert_eq!(diagnostic.span, Span::new(0, name.len()), "{name}");
        assert!(
            diagnostic.message.contains(name),
            "{name}: {}",
            diagnostic.message
        );
        assert_unsupported_diagnostic(name, &diagnostic, &format!("constant `{name}`"));
    }
}

#[test]
fn qalculate_lowers_assignments_and_rejects_constant_declarations_and_raw() {
    let assignment = parse("a = 5!").unwrap();
    let (display, code, kind) = calculation_to_qalculate(&assignment).unwrap();
    assert_eq!(display, "a = factorial(5)");
    assert_eq!(code, "factorial(5)");
    assert_eq!(kind, CalculationKind::Assignment { name: "a".into() });

    for valid in ["x", "y", "z", "n", "a", "foo123", "x2", "_tmp"] {
        let calculation = Calculation::Assignment {
            name: valid.to_string(),
            value: number("1"),
            span: Span::new(0, 1),
        };
        let (display, code, kind) = calculation_to_qalculate(&calculation).unwrap();
        assert_eq!(display, format!("{valid} = 1"));
        assert_eq!(code, "1");
        assert_eq!(kind, CalculationKind::Assignment { name: valid.into() });
    }

    let constant = parse("phi = const").unwrap();
    let diagnostic = calculation_to_qalculate(&constant).unwrap_err();
    assert_eq!(diagnostic.span, span_of(&constant));
    assert!(
        diagnostic.message.contains("phi")
            && diagnostic.message.contains("const")
            && diagnostic.message.contains("Qalculate!")
            && diagnostic.message.contains("SageMath")
            && diagnostic.message.contains("Settings"),
        "{}",
        diagnostic.message
    );

    let assignment_with_const = Calculation::Assignment {
        name: "phi".to_string(),
        value: ident("const"),
        span: Span::new(2, 12),
    };
    let diagnostic = calculation_to_qalculate(&assignment_with_const).unwrap_err();
    assert_eq!(diagnostic.span, Span::new(2, 12));

    for invalid in ["bad name", "x; kill(all)", "9x", "x\ny", ""] {
        let assignment = Calculation::Assignment {
            name: invalid.to_string(),
            value: number("1"),
            span: Span::new(5, 15),
        };
        let diagnostic = calculation_to_qalculate(&assignment).unwrap_err();
        assert_eq!(diagnostic.span, Span::new(5, 15), "{invalid:?}");
        assert!(
            diagnostic
                .message
                .starts_with("unsupported by Qalculate! backend:"),
            "{invalid:?}: {}",
            diagnostic.message
        );
        assert!(
            diagnostic.message.contains("Qalculate!")
                && diagnostic.message.contains("SageMath")
                && diagnostic.message.contains("Settings"),
            "{invalid:?}: {}",
            diagnostic.message
        );
    }

    for reserved in [
        "sin", "pi", "const", "m", "km", "c", "G", "golden", "alpha", "eV",
    ] {
        let assignment = Calculation::Assignment {
            name: reserved.to_string(),
            value: number("1"),
            span: Span::new(0, 1),
        };
        let diagnostic = calculation_to_qalculate(&assignment)
            .expect_err(&format!("reserved assignment `{reserved}` must fail"));
        assert!(
            diagnostic.message.contains(reserved)
                && diagnostic.message.contains("Qalculate!")
                && diagnostic.message.contains("SageMath")
                && diagnostic.message.contains("Settings"),
            "{reserved}: {}",
            diagnostic.message
        );
    }

    let raw = parse("sage: 1 + 1").unwrap();
    let diagnostic = calculation_to_qalculate(&raw).unwrap_err();
    assert_eq!(diagnostic.span, span_of(&raw));
    assert_unsupported_diagnostic("sage: 1 + 1", &diagnostic, "raw backend code");

    let manual_raw = Calculation::RawSage {
        code: "1+1".to_string(),
        span: Span::new(4, 9),
    };
    let diagnostic = calculation_to_qalculate(&manual_raw).unwrap_err();
    assert_eq!(diagnostic.span, Span::new(4, 9));
}

#[test]
fn qalculate_rejects_disabled_capabilities_with_backend_and_settings_diagnostics() {
    for (input, feature_phrase) in [
        ("plot x^2 0 2", "plots"),
        ("y' == k*y", "ODE solving"),
        ("u_t + c*u_x == 0", "PDE solving"),
        ("laplace(1, t, s)", "integral transforms"),
        ("normal(0, 1, x)", "probability distributions"),
        ("binomial(10, 1/2, 5)", "probability distributions"),
        ("mean([1, 2])", "statistics"),
        ("boltzmann(E, T)", "advanced Sage-only helpers"),
        ("steps(int x^2 dx)", "advanced Sage-only helpers"),
        ("nsolve(cos(x) = x, x=0.7)", "nsolve"),
        ("[1,2,3]", "vectors"),
        ("[1,2,3] x [4,5,6]", "vectors"),
        ("dot([1,2,3], [x,y,z])", "vectors"),
        ("cross([1,2,3], [4,5,6])", "vectors"),
        ("norm([1,2,3])", "vectors"),
        ("grad(x^2*y + z^3, [x,y,z])", "vectors"),
        ("div([x^2, y, z], [x,y,z])", "vectors"),
        ("curl([x^2, y, z], [x,y,z])", "vectors"),
        ("laplacian(x^2*y + z^3, [x,y,z])", "vectors"),
        ("[[1,2],[3,4]]", "matrices"),
        ("det([[1,2],[3,4]])", "matrices"),
        ("inverse([[1,2],[3,4]])", "matrices"),
        ("transpose([[1,2],[3,4]])", "matrices"),
        ("rank([[1,2],[3,4]])", "matrices"),
        ("trace([[1,2],[3,4]])", "matrices"),
        ("rref([[1,2],[3,4]])", "matrices"),
        ("eigenvalues([[2,-1],[-1,2]])", "matrices"),
        ("eigenvectors([[2,-1],[-1,2]])", "matrices"),
        ("charpoly([[2,-1],[-1,2]])", "matrices"),
        ("foo(x)", "unknown function `foo`"),
    ] {
        let diagnostic = unsupported(input);
        assert_eq!(diagnostic.span, span_of(&parse(input).unwrap()), "{input}");
        assert_unsupported_diagnostic(input, &diagnostic, feature_phrase);
    }

    for (input, phrase, span) in [
        (
            "approx(pi)",
            "approx",
            span_of(&parse("approx(pi)").unwrap()),
        ),
        (
            "approx(pi, 8)",
            "approx",
            span_of(&parse("approx(pi, 8)").unwrap()),
        ),
        (
            "factor(x^2 - 1)",
            "factor",
            span_of(&parse("factor(x^2 - 1)").unwrap()),
        ),
        (
            "lim x->0 sin(x)/x",
            "limit",
            span_of(&parse("lim x->0 sin(x)/x").unwrap()),
        ),
        (
            "taylor(sin(x))",
            "taylor",
            span_of(&parse("taylor(sin(x))").unwrap()),
        ),
        (
            "taylor(sin(x), x=0)",
            "taylor",
            span_of(&parse("taylor(sin(x), x=0)").unwrap()),
        ),
        (
            "nint(sin(x), x=0..pi)",
            "nint",
            span_of(&parse("nint(sin(x), x=0..pi)").unwrap()),
        ),
        (
            "find_root(x^2 - 4, x=0..3)",
            "find_root",
            span_of(&parse("find_root(x^2 - 4, x=0..3)").unwrap()),
        ),
    ] {
        let diagnostic = unsupported(input);
        assert_eq!(diagnostic.span, span, "{input}");
        assert_unsupported_diagnostic(input, &diagnostic, phrase);
    }

    let cross = Expr::Binary {
        op: BinaryOp::Cross,
        lhs: Box::new(ident("x")),
        rhs: Box::new(ident("y")),
        span: Span::new(7, 13),
    };
    let diagnostic = expr_to_qalculate(&cross).unwrap_err();
    assert_eq!(diagnostic.span, Span::new(7, 13));
    assert!(diagnostic.message.contains("vectors"));

    let constant_call = manual_call("physical_constant", vec![number("1")]);
    let diagnostic = expr_to_qalculate(&constant_call).unwrap_err();
    assert!(diagnostic.message.contains("physical constants"));
}

#[test]
fn qalculate_rejects_wrong_arity_for_mapped_calls() {
    for (name, args, expected) in [
        ("sin", vec![], "1 argument"),
        ("cos", vec![ident("x"), ident("y")], "1 argument"),
        ("ln", vec![], "1 argument"),
        ("exp", vec![number("1"), number("2")], "1 argument"),
        ("polar", vec![number("1")], "2 arguments"),
        (
            "rect",
            vec![number("1"), number("2"), number("3")],
            "2 arguments",
        ),
        ("binom", vec![number("5")], "2 arguments"),
        ("perm", vec![number("5")], "2 arguments"),
        ("falling_factorial", vec![number("5")], "2 arguments"),
        ("rising_factorial", vec![number("5")], "2 arguments"),
        ("multinomial", vec![number("5")], "at least 2 arguments"),
        ("solve", vec![], "solve(...)"),
        ("diff", vec![ident("x")], "2 arguments"),
        ("integrate", vec![], "1, 2, or 4 arguments"),
        ("sum", vec![ident("x")], "4 arguments"),
        ("product", vec![ident("x")], "4 arguments"),
    ] {
        let expr = manual_call(name, args);
        let diagnostic = expr_to_qalculate(&expr).unwrap_err();
        assert!(
            diagnostic.message.contains(expected),
            "{name}: {}",
            diagnostic.message
        );
        assert!(
            diagnostic.message.contains("Qalculate!")
                && diagnostic.message.contains("SageMath")
                && diagnostic.message.contains("Settings"),
            "{name}: {}",
            diagnostic.message
        );
    }
}

#[test]
fn qalculate_unsupported_diagnostic_uses_documented_message_format() {
    let diagnostic = unsupported_diagnostic(BackendFeature::Plots, Span::new(3, 9));
    assert_eq!(diagnostic.span, Span::new(3, 9));
    assert_eq!(
        diagnostic.message,
        "unsupported by Qalculate! backend: plots; select SageMath in Settings for plots."
    );
    assert_eq!(
        diagnostic.hint.as_deref(),
        Some("select SageMath in Settings for plots")
    );
}

#[test]
fn every_friendly_construct_either_lowers_or_is_explicitly_unsupported() {
    for input in [
        "x + 1",
        "1/2 + 3/4",
        "approx(pi, 8)",
        "sin(x)^2 + cos(x)^2",
        "int sin(x) dx",
        "d/dx x^3",
        "lim x->0 sin(x)/x",
        "sum 1/n^2, n=1..inf",
        "prod n, n=1..5",
        "taylor(exp(x), x=0, 4)",
        "taylor(sin(x))",
        "nint(sin(x), x=0..pi)",
        "find_root(x^2 - 2, x=0..2)",
        "nsolve(cos(x) = x, x=0.7)",
        "solve(x^2 = 4, x)",
        "solve([x+y=3, x-y=1], [x,y])",
        "[[1,2],[3,4]]",
        "det([[1,2],[3,4]])",
        "[1,2,3] + [4,5,6]",
        "dot([1,2,3], [4,5,6])",
        "i + 2",
        "binom(5,2)",
        "#c * 2",
        "golden_ratio",
        "euler_gamma + x",
        "x = 4",
        "phi = const",
        "5 m",
        "5 m to ft",
        "plot x^2 0 2",
        "sage: 1+1",
        "y' == k*y",
        "u_t + c*u_x == 0",
        "laplace(1, t, s)",
        "normal(0, 1, x)",
        "mean([1, 2])",
        "boltzmann(E, T)",
        "steps(int x^2 dx)",
        "foo(x)",
    ] {
        let calculation = parse(input).unwrap_or_else(|diags| {
            panic!("{input}: friendly parser rejected baseline construct: {diags:?}")
        });
        match calculation_to_qalculate(&calculation) {
            Ok((_display, code, _kind)) => {
                assert!(!code.is_empty(), "{input}");
                assert!(!code.contains('\n'), "{input}");
                assert!(!code.contains('\r'), "{input}");
                assert!(!code.contains(';'), "{input}");
                assert!(!code.contains("__import__"), "{input}");
                assert!(!code.contains("eval("), "{input}");
            }
            Err(diagnostic) => {
                assert_unsupported_diagnostic(input, &diagnostic, "");
            }
        }
    }
}
