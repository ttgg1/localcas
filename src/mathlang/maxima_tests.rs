use super::*;
use crate::cas::BackendFeature;
use crate::mathlang::ast::{BinaryOp, Calculation, Expr};
use crate::mathlang::diagnostics::Span;
use crate::mathlang::parser::parse;
use crate::mathlang::CalculationKind;

fn maxima(input: &str) -> String {
    let Calculation::Expression(expr) = parse(input).unwrap() else {
        panic!("{input}: expected expression");
    };
    expr_to_maxima(&expr).unwrap_or_else(|diag| panic!("{input}: {diag:?}"))
}

fn unsupported(input: &str) -> Diagnostic {
    let calculation =
        parse(input).unwrap_or_else(|diags| panic!("{input}: parse failed: {diags:?}"));
    calculation_to_maxima(&calculation).expect_err(&format!("{input}: should be unsupported"))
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

#[test]
fn maxima_operators_precedence_numbers_and_constants() {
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
        ("pi + e + inf", "%pi+%e+inf"),
        ("i^2", "%i^2"),
        ("2i", "2*%i"),
        ("I + oo + infinity", "%i+inf+inf"),
        ("05 + .5e2", "5+0.5e2"),
        ("007", "7"),
        (".5", "0.5"),
        ("1.50", "1.50"),
        ("j*x", "j*x"),
        ("θ + α", "theta+alpha"),
    ] {
        assert_eq!(maxima(input), expected, "{input}");
    }
}

#[test]
fn maxima_normalizes_number_literals() {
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
fn maxima_function_mappings_and_numeric_approx() {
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
        ("ln(x)", "log(x)"),
        ("log(x)", "log(x)"),
        ("exp(x)", "exp(x)"),
        ("sqrt(x + 1)", "sqrt(x+1)"),
        ("abs(x - 1)", "abs(x-1)"),
        ("approx(pi)", "float(%pi)"),
        ("approx(pi, 10)", "block([fpprec: 10], bfloat(%pi))"),
        ("simplify(x + x)", "lc_simplify(x+x)"),
        ("factor(x^2 - 1)", "factor(x^2-1)"),
        ("expand((x+1)^2)", "expand((x+1)^2)"),
        ("gamma(5)", "gamma(5)"),
    ] {
        assert_eq!(maxima(input), expected, "{input}");
    }
}

#[test]
fn maxima_lowers_complex_and_combinatorics_calls() {
    for (input, expected) in [
        ("conjugate(3 + 4i)", "conjugate(3+4*%i)"),
        ("conj(3 + 4i)", "conjugate(3+4*%i)"),
        ("re(z + 1)", "realpart(z+1)"),
        ("real_part(3 + 4i)", "realpart(3+4*%i)"),
        ("im(3 + 4i)", "imagpart(3+4*%i)"),
        ("imag_part(x)", "imagpart(x)"),
        ("arg(i)", "carg(%i)"),
        ("polar(2, pi/3)", "polarform(2*%e^(%i*(%pi/3)))"),
        ("rect(2, pi/3)", "rectform(2*%e^(%i*(%pi/3)))"),
        ("binom(n,k)", "binomial(n, k)"),
        ("choose(n, k)", "binomial(n, k)"),
        ("factorial(n)", "factorial(n)"),
        ("Factorial(n)", "factorial(n)"),
        ("n!", "factorial(n)"),
        ("(5; 2)", "binomial(5, 2)"),
        ("perm(5,2)", "lc_falling(5, 2)"),
        ("arrangements(5,2)", "lc_falling(5, 2)"),
        ("falling_factorial(5,2)", "lc_falling(5, 2)"),
        ("rising_factorial(5,2)", "lc_rising(5, 2)"),
        ("multinomial(3,1,2)", "lc_multinomial(3, 1, 2)"),
    ] {
        assert_eq!(maxima(input), expected, "{input}");
    }
}

#[test]
fn maxima_calculus_forms_lower_to_explicit_calls() {
    for (input, expected) in [
        ("int x dx", "block([x], integrate(x, x))"),
        ("int 0..1 x^2 dx", "block([x], integrate(x^2, x, 0, 1))"),
        (
            "int 0..pi sin(x) dx",
            "block([x], integrate(sin(x), x, 0, %pi))",
        ),
        ("d/dx sin(x)", "block([x], diff(sin(x), x))"),
        ("lim x->0 sin(x)/x", "block([x], limit(sin(x)/x, x, 0))"),
        ("sum 1/n^2, n=1..inf", "block([n], sum(1/n^2, n, 1, inf))"),
        ("prod 1/n, n=1..5", "block([n], product(1/n, n, 1, 5))"),
        ("taylor(ln(x), x=1)", "block([x], taylor(log(x), x, 1, 3))"),
        (
            "taylor(exp(x), x=0, 5)",
            "block([x], taylor(exp(x), x, 0, 5))",
        ),
        (
            "nint(sin(x), x=0..pi)",
            "block([x], lc_nint(sin(x), x, 0, %pi))",
        ),
        (
            "find_root(x^2 - 4, x=0..3)",
            "block([x], find_root(x^2-4, x, 0, 3))",
        ),
        ("integrate(sin(x), x)", "block([x], integrate(sin(x), x))"),
        (
            "integrate(sin(x), x, 0, pi)",
            "block([x], integrate(sin(x), x, 0, %pi))",
        ),
        ("diff(sin(x), x)", "block([x], diff(sin(x), x))"),
        ("diff(x^3, x, 2)", "block([x], diff(x^3, x, 2))"),
        ("limit(sin(x)/x, x, 0)", "block([x], limit(sin(x)/x, x, 0))"),
    ] {
        assert_eq!(maxima(input), expected, "{input}");
    }

    assert_eq!(
        expr_to_maxima(&manual_call(
            "sum",
            vec![ident("k"), ident("k"), number("1"), number("5")]
        ))
        .unwrap(),
        "block([k], sum(k, k, 1, 5))"
    );
    assert_eq!(
        expr_to_maxima(&manual_call(
            "product",
            vec![ident("k"), ident("k"), number("1"), number("5")]
        ))
        .unwrap(),
        "block([k], product(k, k, 1, 5))"
    );
    assert_eq!(
        expr_to_maxima(&manual_call(
            "taylor",
            vec![ident("x"), ident("x"), number("0"), number("4")]
        ))
        .unwrap(),
        "block([x], taylor(x, x, 0, 4))"
    );
    assert_eq!(
        expr_to_maxima(&manual_call(
            "nint",
            vec![ident("x"), ident("x"), number("0"), number("1")]
        ))
        .unwrap(),
        "block([x], lc_nint(x, x, 0, 1))"
    );
    assert_eq!(
        expr_to_maxima(&manual_call(
            "find_root",
            vec![ident("x"), ident("x"), number("0"), number("1")]
        ))
        .unwrap(),
        "block([x], find_root(x, x, 0, 1))"
    );
}

#[test]
fn maxima_localizes_binding_variables_against_session_assignments() {
    // With a persistent session assignment like `x:5`, Maxima evaluates a bare
    // `x` before the binding construct runs. Every construct that binds a
    // variable must shadow it with `block([x], ...)` so the bound symbol stays
    // symbolic while other session assignments still evaluate normally.
    for (input, expected_prefix) in [
        ("integrate(x^2, x, 0, 1)", "block([x], integrate("),
        ("int 0..1 x^2 dx", "block([x], integrate("),
        ("diff(x^3, x)", "block([x], diff("),
        ("d/dx x^3", "block([x], diff("),
        ("limit(sin(x)/x, x, 0)", "block([x], limit("),
        ("lim x->0 sin(x)/x", "block([x], limit("),
        ("sum 1/n^2, n=1..inf", "block([n], sum("),
        ("prod 1/n, n=1..5", "block([n], product("),
        ("taylor(exp(x), x=0, 3)", "block([x], taylor("),
        ("nint(exp(-x^2), x=-inf..inf)", "block([x], lc_nint("),
        ("find_root(x^2 - 4, x=0..3)", "block([x], find_root("),
        ("solve(x^2 = 4, x)", "block([x], solve("),
        ("solve([x+y=3, x-y=1], [x,y])", "block([x, y], solve("),
    ] {
        let code = maxima(input);
        assert!(
            code.starts_with(expected_prefix),
            "{input}: {code} does not start with {expected_prefix:?}"
        );
    }

    let integral = Expr::Integral {
        integrand: Box::new(ident("x")),
        var: "x".to_string(),
        lower: Some(Box::new(number("0"))),
        upper: Some(Box::new(number("1"))),
        span: Span::new(0, 1),
    };
    assert_eq!(
        expr_to_maxima(&integral).unwrap(),
        "block([x], integrate(x, x, 0, 1))"
    );

    let charpoly = manual_call(
        "charpoly",
        vec![
            Expr::Matrix {
                rows: vec![
                    vec![number("2"), number("-1")],
                    vec![number("-1"), number("2")],
                ],
                span: Span::new(0, 1),
            },
            ident("x"),
        ],
    );
    assert_eq!(
        expr_to_maxima(&charpoly).unwrap(),
        "block([x], charpoly(matrix([2, -1], [-1, 2]), x))"
    );

    let sum = manual_call(
        "sum",
        vec![ident("k"), ident("k"), number("1"), number("5")],
    );
    assert_eq!(expr_to_maxima(&sum).unwrap(), "block([k], sum(k, k, 1, 5))");
    let product = manual_call(
        "product",
        vec![ident("k"), ident("k"), number("1"), number("5")],
    );
    assert_eq!(
        expr_to_maxima(&product).unwrap(),
        "block([k], product(k, k, 1, 5))"
    );
}

#[test]
fn maxima_lowers_matrices_and_helpers() {
    for (input, expected) in [
        ("[[1,2],[3,4]]", "matrix([1, 2], [3, 4])"),
        ("[1;2;3]", "matrix([1], [2], [3])"),
        ("det([[1,2],[3,4]])", "determinant(matrix([1, 2], [3, 4]))"),
        ("inverse([[1,2],[3,4]])", "invert(matrix([1, 2], [3, 4]))"),
        (
            "transpose([[1,2],[3,4]])",
            "transpose(matrix([1, 2], [3, 4]))",
        ),
        ("rank([[1,2],[3,4]])", "rank(matrix([1, 2], [3, 4]))"),
        ("trace([[1,2],[3,4]])", "lc_trace(matrix([1, 2], [3, 4]))"),
        ("rref([[1,2],[3,4]])", "lc_rref(matrix([1, 2], [3, 4]))"),
        (
            "eigenvalues([[2,-1],[-1,2]])",
            "eigenvalues(matrix([2, -1], [-1, 2]))",
        ),
        (
            "eigenvectors([[2,-1],[-1,2]])",
            "eigenvectors(matrix([2, -1], [-1, 2]))",
        ),
        (
            "charpoly([[2,-1],[-1,2]])",
            "lc_charpoly(matrix([2, -1], [-1, 2]))",
        ),
    ] {
        assert_eq!(maxima(input), expected, "{input}");
    }
}

#[test]
fn maxima_lowers_solve_and_equation_lists() {
    for (input, expected) in [
        ("solve(x^2 = 4)", "solve(x^2 = 4)"),
        ("solve(x^2 == 4)", "solve(x^2 = 4)"),
        ("x^2 == 4", "solve(x^2 = 4)"),
        ("solve(x^2 = 4, x)", "block([x], solve(x^2 = 4, x))"),
        ("solve(x^2 == 4, x)", "block([x], solve(x^2 = 4, x))"),
        (
            "solve([x+y=3, x-y=1], [x,y])",
            "block([x, y], solve([x+y = 3, x-y = 1], [x, y]))",
        ),
        ("solve([x+y=3, x-y=1])", "solve([x+y = 3, x-y = 1])"),
    ] {
        assert_eq!(maxima(input), expected, "{input}");
    }

    let equation_list = Expr::EquationList {
        equations: vec![
            Expr::Equation {
                lhs: Box::new(number("1")),
                rhs: Box::new(ident("x")),
                span: Span::new(0, 1),
            },
            Expr::Equation {
                lhs: Box::new(number("2")),
                rhs: Box::new(ident("y")),
                span: Span::new(0, 1),
            },
        ],
        span: Span::new(0, 1),
    };
    assert_eq!(expr_to_maxima(&equation_list).unwrap(), "[1 = x, 2 = y]");
}

#[test]
fn maxima_lowers_assignments_and_constant_declarations() {
    let assignment = parse("a = 5!").unwrap();
    let (display, code, kind) = calculation_to_maxima(&assignment).unwrap();
    assert_eq!(display, "a = factorial(5)");
    assert_eq!(code, "factorial(5)");
    assert_eq!(kind, CalculationKind::Assignment { name: "a".into() });

    let constant = parse("phi = const").unwrap();
    let (display, code, kind) = calculation_to_maxima(&constant).unwrap();
    assert_eq!(constant_declaration_code("phi"), "'phi");
    assert_eq!(display, "phi = 'phi");
    assert_eq!(code, "'phi");
    assert_eq!(kind, CalculationKind::Constant { name: "phi".into() });
}

#[test]
fn maxima_rejects_sage_named_constants() {
    for name in [
        "golden_ratio",
        "euler_gamma",
        "catalan",
        "log2",
        "khinchin",
        "glaisher",
        "twinprime",
        "mertens",
    ] {
        let diagnostic = unsupported(name);
        assert!(
            diagnostic
                .message
                .starts_with("unsupported by Maxima backend:"),
            "{name}: {}",
            diagnostic.message
        );
        assert!(
            diagnostic.message.contains(name),
            "{name}: {}",
            diagnostic.message
        );
        assert!(
            diagnostic.message.contains("Maxima")
                && diagnostic.message.contains("SageMath")
                && diagnostic.message.contains("Settings"),
            "{name}: {}",
            diagnostic.message
        );
        assert_eq!(diagnostic.span, Span::new(0, name.len()), "{name}");
    }
}

#[test]
fn maxima_rejects_taylor_without_expansion_variable() {
    let input = "taylor(sin(x))";
    let diagnostic = unsupported(input);
    assert_eq!(diagnostic.span, Span::new(0, input.len()));
    assert!(
        diagnostic
            .message
            .starts_with("unsupported by Maxima backend:"),
        "{}",
        diagnostic.message
    );
    assert!(
        diagnostic.message.contains("taylor")
            && diagnostic.message.contains("Maxima")
            && diagnostic.message.contains("SageMath")
            && diagnostic.message.contains("Settings"),
        "{}",
        diagnostic.message
    );
}

#[test]
fn maxima_rejects_disabled_capabilities_with_backend_and_settings_diagnostics() {
    for (input, feature_phrase) in [
        ("5 m", "units and conversions"),
        ("unit(m)", "units and conversions"),
        ("5 m to ft", "units and conversions"),
        ("plot x^2 0 2", "plots"),
        ("sage: 1 + 1", "raw backend code"),
        ("y' == k*y", "ODE solving"),
        ("u_t + c*u_x == 0", "PDE solving"),
        ("laplace(1, t, s)", "integral transforms"),
        ("normal(0, 1, x)", "probability distributions"),
        ("binomial(10, 1/2, 5)", "probability distributions"),
        ("mean([1, 2])", "statistics"),
        ("boltzmann(E, T)", "advanced Sage-only helpers"),
        ("steps(int x^2 dx)", "advanced Sage-only helpers"),
        ("nsolve(cos(x) = x, x=0.7)", "advanced Sage-only helpers"),
        ("#c", "physical constants catalog"),
        ("[1,2,3]", "vectors"),
        ("[1,2,3] x [4,5,6]", "vectors"),
        ("dot([1,2,3], [x,y,z])", "vectors"),
        ("cross([1,2,3], [4,5,6])", "vectors"),
        ("norm([1,2,3])", "vectors"),
        ("grad(x^2*y + z^3, [x,y,z])", "vectors"),
        ("div([x^2, y, z], [x,y,z])", "vectors"),
        ("curl([x^2, y, z], [x,y,z])", "vectors"),
        ("laplacian(x^2*y + z^3, [x,y,z])", "vectors"),
        ("foo(x)", "unknown function `foo`"),
    ] {
        let calculation =
            parse(input).unwrap_or_else(|diags| panic!("{input}: parse failed: {diags:?}"));
        let diagnostic = calculation_to_maxima(&calculation)
            .expect_err(&format!("{input}: should be unsupported"));
        assert!(
            diagnostic
                .message
                .starts_with("unsupported by Maxima backend:"),
            "{input}: {}",
            diagnostic.message
        );
        assert!(
            diagnostic.message.contains(feature_phrase),
            "{input}: {}",
            diagnostic.message
        );
        assert!(
            diagnostic.message.contains("Maxima")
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
        assert_eq!(
            diagnostic.span,
            span_of(&calculation),
            "{input}: span mismatch"
        );
    }
}

#[test]
fn maxima_rejects_unknown_solve_forms_and_checked_call_forms() {
    let span = Span::new(0, 12);
    let solve = manual_call("solve", vec![ident("x"), number("1"), number("2")]);
    let diagnostic = expr_to_maxima(&solve).unwrap_err();
    assert_eq!(diagnostic.span, Span::new(0, 1));
    assert!(
        diagnostic
            .message
            .starts_with("unsupported by Maxima backend:"),
        "{}",
        diagnostic.message
    );
    assert!(
        diagnostic.message.contains("solve")
            && diagnostic.message.contains("Maxima")
            && diagnostic.message.contains("SageMath")
            && diagnostic.message.contains("Settings"),
        "{}",
        diagnostic.message
    );

    let approx = Expr::Call {
        name: "approx".to_string(),
        args: vec![ident("x"), number("1"), number("2")],
        span,
    };
    let diagnostic = expr_to_maxima(&approx).unwrap_err();
    assert_eq!(diagnostic.span, span);
    assert!(diagnostic.message.contains("approx"));
    assert!(diagnostic.message.contains("Maxima") && diagnostic.message.contains("Settings"));

    let taylor = manual_call("taylor", vec![ident("x"), ident("x"), number("0")]);
    let diagnostic = expr_to_maxima(&taylor).unwrap_err();
    assert!(diagnostic.message.contains("taylor"));
    assert!(diagnostic.message.contains("Maxima") && diagnostic.message.contains("Settings"));
}

#[test]
fn maxima_rejects_malformed_calculus_call_forms() {
    for (input, call_name) in [
        ("integrate(x)", "integrate"),
        ("integrate(x, x, 0)", "integrate"),
        ("integrate(x, x, 0, 1, 2)", "integrate"),
        ("diff(x^2)", "diff"),
        ("diff(x^2, x, 1, 2)", "diff"),
        ("limit(x, x)", "limit"),
        ("limit(x, x, 0, 1)", "limit"),
    ] {
        let diagnostic = unsupported(input);
        assert_eq!(
            diagnostic.span,
            Span::new(0, input.len()),
            "{input}: span mismatch"
        );
        assert_call_form_diagnostic(input, call_name, &diagnostic);
    }

    for (input, call_name) in [
        ("integrate(x, 2)", "integrate"),
        ("integrate(x, pi)", "integrate"),
        ("diff(x^2, 2)", "diff"),
        ("diff(x^2, e)", "diff"),
        ("limit(x, 1)", "limit"),
        ("limit(x, pi, 0)", "limit"),
    ] {
        let diagnostic = unsupported(input);
        let span = diagnostic.span;
        assert!(span.start < span.end, "{input}: empty span {span:?}");
        assert!(
            span.end <= input.len(),
            "{input}: span out of range {span:?}"
        );
        assert_call_form_diagnostic(input, call_name, &diagnostic);
    }

    for (call_name, args) in [
        (
            "sum",
            vec![ident("x"), number("2"), number("1"), number("5")],
        ),
        (
            "sum",
            vec![ident("x"), ident("pi"), number("1"), number("5")],
        ),
        ("sum", vec![ident("x"), ident("x"), number("1")]),
        (
            "sum",
            vec![
                ident("x"),
                ident("x"),
                number("1"),
                number("5"),
                number("6"),
            ],
        ),
        (
            "product",
            vec![ident("x"), number("2"), number("1"), number("5")],
        ),
        (
            "product",
            vec![ident("x"), ident("e"), number("1"), number("5")],
        ),
        ("product", vec![ident("x"), ident("x"), number("1")]),
        (
            "product",
            vec![
                ident("x"),
                ident("x"),
                number("1"),
                number("5"),
                number("6"),
            ],
        ),
        (
            "taylor",
            vec![ident("x"), number("2"), number("0"), number("3")],
        ),
        (
            "taylor",
            vec![ident("x"), ident("pi"), number("0"), number("3")],
        ),
        ("taylor", vec![ident("x"), ident("x"), number("0")]),
        (
            "nint",
            vec![ident("x"), number("2"), number("0"), number("1")],
        ),
        (
            "find_root",
            vec![ident("x"), ident("pi"), number("0"), number("1")],
        ),
    ] {
        let expr = manual_call(call_name, args);
        let diagnostic = expr_to_maxima(&expr).unwrap_err();
        assert_call_form_diagnostic(call_name, call_name, &diagnostic);
        assert_eq!(diagnostic.span, Span::new(0, 1), "{call_name}");
    }
}

fn assert_call_form_diagnostic(input: &str, call_name: &str, diagnostic: &Diagnostic) {
    assert!(
        diagnostic
            .message
            .starts_with("unsupported by Maxima backend:"),
        "{input}: {}",
        diagnostic.message
    );
    assert!(
        diagnostic
            .message
            .contains(&format!("{call_name}(...) argument form")),
        "{input}: {}",
        diagnostic.message
    );
    assert!(
        diagnostic.message.contains("Maxima")
            && diagnostic.message.contains("SageMath")
            && diagnostic.message.contains("Settings"),
        "{input}: {}",
        diagnostic.message
    );
}

#[test]
fn maxima_preserves_diagnostic_spans_for_nested_errors_and_unsafe_identifiers() {
    let diagnostic = unsupported("1 + golden_ratio");
    assert_eq!(diagnostic.span, Span::new(4, 16));
    assert!(diagnostic.message.contains("golden_ratio"));

    let diagnostic = unsupported("2 + foo(x)");
    assert_eq!(diagnostic.span, Span::new(4, 10));
    assert!(diagnostic.message.contains("unknown function `foo`"));

    let diagnostic = unsupported("x + 5 m");
    assert_eq!(diagnostic.span, Span::new(4, 7));
    assert!(diagnostic.message.contains("units and conversions"));

    for name in ["bad name", "x; kill(all)", "9x", "x\ny", ""] {
        let expr = Expr::Ident {
            name: name.to_string(),
            span: Span::new(3, 11),
        };
        let diagnostic = expr_to_maxima(&expr).unwrap_err();
        assert_eq!(diagnostic.span, Span::new(3, 11), "{name:?}");
        assert!(
            diagnostic
                .message
                .starts_with("unsupported by Maxima backend:"),
            "{name:?}: {}",
            diagnostic.message
        );
        assert!(
            diagnostic.message.contains("Maxima") && diagnostic.message.contains("Settings"),
            "{name:?}: {}",
            diagnostic.message
        );
    }

    let assignment = Calculation::Assignment {
        name: "bad name".to_string(),
        value: number("1"),
        span: Span::new(5, 15),
    };
    let diagnostic = calculation_to_maxima(&assignment).unwrap_err();
    assert_eq!(diagnostic.span, Span::new(5, 15));

    let integral = Expr::Integral {
        integrand: Box::new(ident("x")),
        var: "bad var".to_string(),
        lower: None,
        upper: None,
        span: Span::new(2, 9),
    };
    let diagnostic = expr_to_maxima(&integral).unwrap_err();
    assert_eq!(diagnostic.span, Span::new(2, 9));
}

#[test]
fn maxima_rejects_cross_binary_and_physical_constant_calls() {
    let cross = Expr::Binary {
        op: BinaryOp::Cross,
        lhs: Box::new(ident("x")),
        rhs: Box::new(ident("y")),
        span: Span::new(7, 13),
    };
    let diagnostic = expr_to_maxima(&cross).unwrap_err();
    assert_eq!(diagnostic.span, Span::new(7, 13));
    assert!(diagnostic.message.contains("vectors"));
    assert!(diagnostic.message.contains("Maxima") && diagnostic.message.contains("Settings"));

    let constant_call = manual_call("physical_constant", vec![number("1")]);
    let diagnostic = expr_to_maxima(&constant_call).unwrap_err();
    assert!(diagnostic.message.contains("physical constants catalog"));
    assert!(diagnostic.message.contains("Maxima") && diagnostic.message.contains("Settings"));
}

#[test]
fn maxima_unsupported_diagnostic_uses_documented_message_format() {
    let diagnostic = unsupported_diagnostic(BackendFeature::Plots, Span::new(3, 9));
    assert_eq!(diagnostic.span, Span::new(3, 9));
    assert_eq!(
        diagnostic.message,
        "unsupported by Maxima backend: plots; select SageMath in Settings for plots."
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
        match calculation_to_maxima(&calculation) {
            Ok((_display, code, _kind)) => {
                assert!(!code.is_empty(), "{input}");
                assert!(!code.contains('\n'), "{input}");
                assert!(!code.contains(';'), "{input}");
                assert!(!code.contains("__import__"), "{input}");
                assert!(!code.contains("eval("), "{input}");
            }
            Err(diagnostic) => {
                assert!(
                    diagnostic
                        .message
                        .starts_with("unsupported by Maxima backend:"),
                    "{input}: {}",
                    diagnostic.message
                );
                assert!(
                    diagnostic.message.contains("Maxima")
                        && diagnostic.message.contains("SageMath")
                        && diagnostic.message.contains("Settings"),
                    "{input}: {}",
                    diagnostic.message
                );
            }
        }
    }
}
