use super::*;
use crate::cas::BackendFeature;
use crate::mathlang::ast::{BinaryOp, Calculation, Expr};
use crate::mathlang::diagnostics::Span;
use crate::mathlang::parser::parse;
use crate::mathlang::CalculationKind;

fn pari_gp(input: &str) -> String {
    let Calculation::Expression(expr) = parse(input).unwrap() else {
        panic!("{input}: expected expression");
    };
    expr_to_pari_gp(&expr).unwrap_or_else(|diag| panic!("{input}: {diag:?}"))
}

fn unsupported(input: &str) -> Diagnostic {
    let calculation =
        parse(input).unwrap_or_else(|diags| panic!("{input}: parse failed: {diags:?}"));
    calculation_to_pari_gp(&calculation).expect_err(&format!("{input}: should be unsupported"))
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

fn assert_unsupported_diagnostic(input: &str, diagnostic: &Diagnostic, feature_phrase: &str) {
    assert!(
        diagnostic
            .message
            .starts_with("unsupported by PARI/GP backend:"),
        "{input}: {}",
        diagnostic.message
    );
    assert!(
        diagnostic.message.contains(feature_phrase),
        "{input}: {}",
        diagnostic.message
    );
    assert!(
        diagnostic.message.contains("PARI/GP")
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

fn assert_call_diagnostic(input: &str, diagnostic: &Diagnostic, expected_phrase: &str) {
    assert!(
        diagnostic
            .message
            .starts_with("unsupported by PARI/GP backend:"),
        "{input}: {}",
        diagnostic.message
    );
    assert!(
        diagnostic.message.contains(expected_phrase),
        "{input}: {}",
        diagnostic.message
    );
    assert!(
        diagnostic.message.contains("PARI/GP")
            && diagnostic.message.contains("SageMath")
            && diagnostic.message.contains("Settings"),
        "{input}: {}",
        diagnostic.message
    );
}

#[test]
fn pari_gp_operators_precedence_numbers_and_constants() {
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
        ("pi + e + inf", "Pi+exp(1)+oo"),
        ("i^2", "I^2"),
        ("2i", "2*I"),
        ("I + oo + infinity", "I+oo+oo"),
        ("-inf", "-oo"),
        ("π + ∞", "Pi+oo"),
        ("05 + .5e2", "5+0.5e2"),
        ("007", "7"),
        (".5", "0.5"),
        ("1.50", "1.50"),
        ("j*x", "j*x"),
        ("θ + α", "theta+alpha"),
    ] {
        assert_eq!(pari_gp(input), expected, "{input}");
    }

    let equation = Expr::Equation {
        lhs: Box::new(ident("x")),
        rhs: Box::new(number("2")),
        span: Span::new(0, 5),
    };
    assert_eq!(expr_to_pari_gp(&equation).unwrap(), "x == 2");

    // GP equality uses `==`; `=` is assignment. Parsed equations lower with
    // valid GP equality syntax while assignments keep `=` for the target name.
    let Calculation::Expression(Expr::Call { args, .. }) = parse("solve(x = 2)").unwrap() else {
        panic!("expected solve call");
    };
    assert_eq!(expr_to_pari_gp(&args[0]).unwrap(), "x == 2");
    let assignment = parse("x = 2").unwrap();
    let (assignment_display, assignment_code, _) = calculation_to_pari_gp(&assignment).unwrap();
    assert_eq!(assignment_display, "x = 2");
    assert_eq!(assignment_code, "2");
}

#[test]
fn pari_gp_normalizes_number_literals() {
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
fn pari_gp_rejects_sage_named_constants() {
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
                .starts_with("unsupported by PARI/GP backend:"),
            "{name}: {}",
            diagnostic.message
        );
        assert!(
            diagnostic.message.contains(name),
            "{name}: {}",
            diagnostic.message
        );
        assert!(
            diagnostic.message.contains("SageMath") && diagnostic.message.contains("Settings"),
            "{name}: {}",
            diagnostic.message
        );
    }
}

#[test]
fn pari_gp_lowers_function_mappings() {
    for (input, expected) in [
        ("abs(x - 1)", "abs(x-1)"),
        ("sin(pi/2)", "sin(Pi/2)"),
        ("cos(0)", "cos(0)"),
        ("tan(1)", "tan(1)"),
        ("asin(1)", "asin(1)"),
        ("arcsin(1)", "asin(1)"),
        ("acos(1)", "acos(1)"),
        ("arccos(1)", "acos(1)"),
        ("atan(1)", "atan(1)"),
        ("arctan(1)", "atan(1)"),
        ("sinh(1)", "sinh(1)"),
        ("cosh(1)", "cosh(1)"),
        ("tanh(1)", "tanh(1)"),
        ("asinh(1)", "asinh(1)"),
        ("acosh(2)", "acosh(2)"),
        ("atanh(1/2)", "atanh(1/2)"),
        ("ln(e)", "log(exp(1))"),
        ("log(8)", "log(8)"),
        ("log(8, 2)", "log(8)/log(2)"),
        ("exp(1)", "exp(1)"),
        ("sqrt(4)", "sqrt(4)"),
        ("round(2.5)", "round(2.5)"),
        ("floor(2.5)", "floor(2.5)"),
        ("ceil(2.5)", "ceil(2.5)"),
        ("sgn(-3)", "sign(-3)"),
        ("gamma(5)", "gamma(5)"),
        ("simplify((x^2 - 1)/(x - 1))", "simplify((x^2-1)/(x-1))"),
        ("expand((x+1)^2)", "((x+1)^2)"),
        ("2 * expand(x + 1)", "2*(x+1)"),
        ("factor(x^2 - 1)", "factor(x^2-1)"),
        ("gcd(12, 18)", "gcd(12, 18)"),
        ("gcd(12, 18, 24)", "gcd(12, gcd(18, 24))"),
        ("lcm(4, 6, 8)", "lcm(4, lcm(6, 8))"),
        ("mod(17, 5)", "lift(Mod(17, 5))"),
        ("isprime(97)", "isprime(97)"),
        ("nextprime(10)", "nextprime(10)"),
        ("precprime(100)", "precprime(100)"),
        ("prime(10)", "prime(10)"),
        ("primepi(100)", "primepi(100)"),
        ("eulerphi(36)", "eulerphi(36)"),
        ("numdiv(36)", "numdiv(36)"),
        ("moebius(30)", "moebius(30)"),
        ("valuation(360, 2)", "valuation(360, 2)"),
        ("polresultant(x^2 - 1, x - 1)", "polresultant(x^2-1, x-1)"),
        (
            "polresultant(x^2 - 1, x - 1, x)",
            "polresultant(x^2-1, x-1, x)",
        ),
        ("poldegree(x^3 + 1)", "poldegree(x^3+1)"),
        ("polcoeff(x^3 + 2x + 1, 1)", "polcoeff(x^3+2*x+1, 1)"),
        ("pollead(x^3 + 1)", "pollead(x^3+1)"),
        ("subst(x^2 + 1, x, 3)", "subst(x^2+1, x, 3)"),
        ("polroots(x^2 - 1)", "polroots(x^2-1)"),
    ] {
        assert_eq!(pari_gp(input), expected, "{input}");
    }
}

#[test]
fn pari_gp_rejects_numeric_only_symbolic_transcendentals() {
    for input in [
        "sin(x)",
        "cos(x + 1)",
        "tan(y)",
        "asin(x)",
        "sinh(x)",
        "ln(x)",
        "log(x)",
        "log(8, x)",
        "exp(x)",
        "sqrt(x + 1)",
        "gamma(x)",
        "polar(x, 1)",
        "rect(1, x)",
    ] {
        let diagnostic = unsupported(input);
        assert!(
            diagnostic
                .message
                .starts_with("unsupported by PARI/GP backend:"),
            "{input}: {}",
            diagnostic.message
        );
        assert!(
            diagnostic.message.contains("numeric")
                || diagnostic.message.contains("symbolic transcendent"),
            "{input}: {}",
            diagnostic.message
        );
        assert!(
            diagnostic.message.contains("PARI/GP")
                && diagnostic.message.contains("SageMath")
                && diagnostic.message.contains("Settings"),
            "{input}: {}",
            diagnostic.message
        );
    }
}

#[test]
fn pari_gp_rejects_unavailable_functions_and_arity_errors() {
    for name in ["cot", "sec", "csc", "erf"] {
        let input = format!("{name}(1)");
        let diagnostic = unsupported(&input);
        assert_call_diagnostic(&input, &diagnostic, name);
        assert!(
            diagnostic.message.contains("not available"),
            "{input}: {}",
            diagnostic.message
        );
    }

    for (name, argument_count) in [
        ("gcd", 1),
        ("lcm", 0),
        ("mod", 1),
        ("mod", 3),
        ("log", 0),
        ("log", 3),
        ("valuation", 1),
        ("polresultant", 1),
        ("polresultant", 4),
        ("polcoeff", 4),
        ("subst", 1),
        ("binom", 1),
        ("factorial", 2),
        ("perm", 1),
        ("rising_factorial", 1),
        ("multinomial", 1),
        ("polar", 1),
        ("rect", 3),
        ("det", 2),
        ("transpose", 2),
        ("inverse", 0),
        ("rank", 2),
        ("trace", 2),
        ("charpoly", 2),
        ("eigenvalues", 0),
    ] {
        let args = vec![number("1"); argument_count];
        let diagnostic = expr_to_pari_gp(&manual_call(name, args)).unwrap_err();
        assert_call_diagnostic(name, &diagnostic, name);
        assert!(
            diagnostic.message.contains("expects"),
            "{name}: {}",
            diagnostic.message
        );
    }
}

#[test]
fn pari_gp_lowers_matrices_and_rejects_unimplemented_forms() {
    for (input, expected) in [
        ("[[1, 2], [3, 4]]", "[1, 2; 3, 4]"),
        ("[1, 2; 3, 4]", "[1, 2; 3, 4]"),
        ("det([1, 2; 3, 4])", "matdet([1, 2; 3, 4])"),
        ("transpose([1, 2; 3, 4])", "mattranspose([1, 2; 3, 4])"),
        ("inverse([1, 2; 3, 4])", "([1, 2; 3, 4])^-1"),
        ("inverse([1, 2; 3, 4])^2", "(([1, 2; 3, 4])^-1)^2"),
        ("inverse(M)^2", "((M)^-1)^2"),
        ("inverse(M)^-1", "((M)^-1)^-1"),
        ("rank([1, 2; 3, 4])", "matrank([1, 2; 3, 4])"),
        ("trace([1, 2; 3, 4])", "trace([1, 2; 3, 4])"),
        ("charpoly([1, 2; 3, 4])", "charpoly([1, 2; 3, 4])"),
        (
            "eigenvalues([1, 2; 3, 4])",
            "polroots(charpoly([1, 2; 3, 4]))",
        ),
    ] {
        assert_eq!(pari_gp(input), expected, "{input}");
    }

    for name in ["rref", "eigenvectors"] {
        let input = format!("{name}([1, 2; 3, 4])");
        let diagnostic = unsupported(&input);
        assert!(
            diagnostic.message.contains("not implemented"),
            "{input}: {}",
            diagnostic.message
        );
        assert!(
            diagnostic.message.contains("PARI/GP")
                && diagnostic.message.contains("SageMath")
                && diagnostic.message.contains("Settings")
                && diagnostic.message.contains(name),
            "{input}: {}",
            diagnostic.message
        );
    }

    for input in ["[1, 2, 3]", "norm([1, 2])"] {
        let diagnostic = unsupported(input);
        assert_unsupported_diagnostic(input, &diagnostic, "vectors");
    }

    let cross = Expr::Binary {
        op: BinaryOp::Cross,
        lhs: Box::new(ident("u")),
        rhs: Box::new(ident("v")),
        span: Span::new(0, 3),
    };
    let diagnostic = expr_to_pari_gp(&cross).unwrap_err();
    assert_eq!(diagnostic.span, Span::new(0, 3));
    assert_unsupported_diagnostic("u cross v", &diagnostic, "vectors");
}

#[test]
fn pari_gp_lowers_complex_and_combinatorics_calls() {
    for (input, expected) in [
        ("conjugate(3 + 4i)", "conj(3+4*I)"),
        ("conj(3 + 4i)", "conj(3+4*I)"),
        ("real_part(3 + 4i)", "real(3+4*I)"),
        ("re(z + 1)", "real(z+1)"),
        ("imag_part(3 + 4i)", "imag(3+4*I)"),
        ("im(x)", "imag(x)"),
        ("arg(i)", "arg(I)"),
        ("abs(3 + 4i)", "abs(3+4*I)"),
        ("polar(2, pi/3)", "2*exp(I*(Pi/3))"),
        ("rect(2, pi/3)", "2*cos(Pi/3)+I*2*sin(Pi/3)"),
        ("2 * polar(2, pi/3)", "2*2*exp(I*(Pi/3))"),
        ("2 * rect(2, pi/3)", "2*(2*cos(Pi/3)+I*2*sin(Pi/3))"),
        ("norm(1 + 2i)", "vectors"),
        ("binom(10, 3)", "binomial(10, 3)"),
        ("choose(n, k)", "binomial(n, k)"),
        ("factorial(5)", "(5)!"),
        ("Factorial(5)", "(5)!"),
        ("5!", "(5)!"),
        ("(n + 1)!", "(n+1)!"),
        ("perm(5, 2)", "prod(j=0, 1, 5-j)"),
        ("arrangements(5, 2)", "prod(j=0, 1, 5-j)"),
        ("falling_factorial(5, 2)", "prod(j=0, 1, 5-j)"),
        ("perm(5, 0)", "1"),
        ("perm(5, -2)", "5!/(5-(-2))!"),
        ("rising_factorial(5, 2)", "prod(j=0, 1, 5+j)"),
        ("rising_factorial(5, 0)", "1"),
        ("rising_factorial(5, -2)", "(5+(-2)-1)!/(5-1)!"),
        ("multinomial(3, 1, 2)", "(3+1+2)!/(3!*1!*2!)"),
    ] {
        if expected == "vectors" {
            let diagnostic = unsupported(input);
            assert_unsupported_diagnostic(input, &diagnostic, "vectors");
        } else {
            assert_eq!(pari_gp(input), expected, "{input}");
        }
    }
}

#[test]
fn pari_gp_combinatoric_products_are_domain_safe_at_boundaries() {
    for (input, expected) in [
        ("rising_factorial(0, 0)", "1"),
        ("rising_factorial(0, 1)", "prod(j=0, 0, 0+j)"),
        ("rising_factorial(0, 2)", "prod(j=0, 1, 0+j)"),
        ("falling_factorial(0, 0)", "1"),
        ("falling_factorial(0, 1)", "prod(j=0, 0, 0-j)"),
        ("perm(0, 1)", "prod(j=0, 0, 0-j)"),
        ("perm(5, 6)", "prod(j=0, 5, 5-j)"),
        ("perm(n, 2)", "prod(j=0, 1, n-j)"),
        ("perm(j, 2)", "prod(j0=0, 1, j-j0)"),
        ("perm(j + j0, 1)", "prod(j1=0, 0, (j+j0)-j1)"),
        ("rising_factorial(j, 3)", "prod(j0=0, 2, j+j0)"),
    ] {
        assert_eq!(pari_gp(input), expected, "{input}");
    }

    for input in [
        "rising_factorial(0, 0)",
        "falling_factorial(0, 1)",
        "perm(5, 6)",
    ] {
        let code = pari_gp(input);
        assert!(
            !code.contains("(-1)!") && !code.contains("-1)!"),
            "{input}: invalid negative factorial in {code}"
        );
    }

    let unknown = unsupported("perm(foo(x), 0)");
    assert_eq!(unknown.span, Span::new(5, 11));
    assert_call_diagnostic("perm(foo(x), 0)", &unknown, "unknown function `foo`");

    let vector = manual_call(
        "rising_factorial",
        vec![
            Expr::Vector {
                items: vec![number("1"), number("2")],
                span: Span::new(0, 1),
            },
            number("0"),
        ],
    );
    let diagnostic = expr_to_pari_gp(&vector).unwrap_err();
    assert_unsupported_diagnostic("rising_factorial([1, 2], 0)", &diagnostic, "vectors");

    let vector_perm = manual_call(
        "falling_factorial",
        vec![
            Expr::Vector {
                items: vec![number("1"), number("2")],
                span: Span::new(0, 1),
            },
            number("0"),
        ],
    );
    let diagnostic = expr_to_pari_gp(&vector_perm).unwrap_err();
    assert_unsupported_diagnostic("falling_factorial([1, 2], 0)", &diagnostic, "vectors");
}

#[test]
fn pari_gp_avoid_adjacent_increment_and_decrement_sign_tokens() {
    for (input, expected) in [
        ("x - (-y)", "x-(-y)"),
        ("1 - -2", "1-(-2)"),
        ("-(-x)", "-(-x)"),
        ("x + (+y)", "x+(+y)"),
        ("x - (+y)", "x-(+y)"),
        ("-(-2)", "-(-2)"),
        ("1 + (+2)", "1+(+2)"),
        ("multinomial(1, +2)", "(1+(+2))!/(1!*(+2)!)"),
        ("rising_factorial(x, +2)", "(x+(+2)-1)!/(x-1)!"),
        ("x - polar(-2, pi/3)", "x-(-2*exp(I*(Pi/3)))"),
        ("x + polar(-2, pi/3)", "x+(-2*exp(I*(Pi/3)))"),
        ("x - rect(-2, pi/3)", "x-(-2*cos(Pi/3)+I*-2*sin(Pi/3))"),
        ("(-x) - (-y)", "-x-(-y)"),
        ("perm(-5, 2)", "prod(j=0, 1, (-5)-j)"),
        ("rising_factorial(-5, 2)", "prod(j=0, 1, (-5)+j)"),
    ] {
        let code = pari_gp(input);
        assert_eq!(code, expected, "{input}");
        assert!(!code.contains("++"), "{input}: adjacent ++ in {code}");
        assert!(!code.contains("--"), "{input}: adjacent -- in {code}");
    }
}

#[test]
fn pari_gp_rejects_calculus_solve_plots_and_other_unsupported_families() {
    for (input, feature) in [
        ("int x dx", "calculus"),
        ("int 0..1 x^2 dx", "calculus"),
        ("d/dx x^2", "calculus"),
        ("lim x->0 x", "calculus"),
        ("sum 1/n^2, n=1..inf", "calculus"),
        ("prod 1/n, n=1..5", "calculus"),
        ("taylor(ln(x), x=1)", "calculus"),
        ("nint(x^2, x=0..1)", "calculus"),
        ("find_root(x^2 - 2, x=1..2)", "calculus"),
        ("diff(x^2, x)", "calculus"),
        ("integrate(x^2, x)", "calculus"),
        ("limit(sin(x), x, 0)", "calculus"),
        ("solve(x^2 = 4, x)", "solving equations"),
        ("nsolve(x^2 = 2, x=1)", "solving equations"),
        ("x == 4", "solving equations"),
        ("plot(sin(x), x=0..1)", "plots"),
        ("5 m", "units and conversions"),
        ("unit(m)", "units and conversions"),
        ("5 m to cm", "units and conversions"),
        ("#c", "physical constants catalog"),
        ("physical_constant(c)", "physical constants catalog"),
        ("norm(1 + 2i)", "vectors"),
        ("dot(1, 2)", "vectors"),
        ("cross(1, 2)", "vectors"),
        ("grad(1)", "vectors"),
        ("div(1)", "vectors"),
        ("curl(1)", "vectors"),
        ("laplacian(1)", "vectors"),
        ("normal(0, 1, 2)", "probability distributions"),
        ("mean(1)", "statistics"),
        ("laplace(x^2, x, s)", "integral transforms"),
        ("boltzmann(1, 2)", "advanced Sage-only helpers"),
        ("approx(pi)", "numeric approximation"),
    ] {
        let diagnostic = unsupported(input);
        assert_unsupported_diagnostic(input, &diagnostic, feature);
    }

    for (name, feature) in [
        ("diff", "calculus"),
        ("integrate", "calculus"),
        ("limit", "calculus"),
        ("sum", "calculus"),
        ("prod", "calculus"),
        ("product", "calculus"),
        ("nint", "calculus"),
        ("find_root", "calculus"),
        ("solve", "solving equations"),
        ("nsolve", "solving equations"),
        ("dot", "vectors"),
        ("cross", "vectors"),
        ("norm", "vectors"),
        ("grad", "vectors"),
        ("div", "vectors"),
        ("curl", "vectors"),
        ("laplacian", "vectors"),
        ("vector", "vectors"),
        ("physical_constant", "physical constants catalog"),
        ("normal", "probability distributions"),
        ("mean", "statistics"),
        ("laplace", "integral transforms"),
        ("boltzmann", "advanced Sage-only helpers"),
        ("steps", "advanced Sage-only helpers"),
    ] {
        let expr = manual_call(name, vec![number("1")]);
        let diagnostic = expr_to_pari_gp(&expr).unwrap_err();
        assert_unsupported_diagnostic(name, &diagnostic, feature);
    }

    let equation_list = Expr::EquationList {
        equations: vec![Expr::Equation {
            lhs: Box::new(ident("x")),
            rhs: Box::new(number("1")),
            span: Span::new(0, 5),
        }],
        span: Span::new(0, 5),
    };
    let diagnostic = expr_to_pari_gp(&equation_list).unwrap_err();
    assert_eq!(diagnostic.span, Span::new(0, 5));
    assert_unsupported_diagnostic("equation list", &diagnostic, "solving equations");
}

#[test]
fn pari_gp_lowers_assignments_and_rejects_constant_declarations_and_raw() {
    let assignment = parse("a = 5!").unwrap();
    let (display, code, kind) = calculation_to_pari_gp(&assignment).unwrap();
    assert_eq!(display, "a = (5)!");
    assert_eq!(code, "(5)!");
    assert_eq!(kind, CalculationKind::Assignment { name: "a".into() });

    let manual_constant_assignment = Calculation::Assignment {
        name: "phi".to_string(),
        value: ident("const"),
        span: Span::new(0, 10),
    };
    let diagnostic = calculation_to_pari_gp(&manual_constant_assignment).unwrap_err();
    assert_eq!(diagnostic.span, Span::new(0, 10));
    assert_unsupported_diagnostic("phi = const", &diagnostic, "constant declaration");

    let constant = parse("phi = const").unwrap();
    let diagnostic = calculation_to_pari_gp(&constant).unwrap_err();
    assert_eq!(diagnostic.span, span_of(&constant));
    assert_unsupported_diagnostic("phi = const", &diagnostic, "constant declaration");

    let raw = parse("sage: 1 + 1").unwrap();
    let diagnostic = calculation_to_pari_gp(&raw).unwrap_err();
    assert_eq!(diagnostic.span, span_of(&raw));
    assert_unsupported_diagnostic("sage: 1 + 1", &diagnostic, "raw backend code");

    let manual_raw = Calculation::RawSage {
        code: "1+1".to_string(),
        span: Span::new(4, 9),
    };
    let diagnostic = calculation_to_pari_gp(&manual_raw).unwrap_err();
    assert_eq!(diagnostic.span, Span::new(4, 9));
}

#[test]
fn pari_gp_rejects_dangerous_identifiers_and_assignment_names() {
    for name in [
        "lc_helper",
        "system",
        "extern",
        "install",
        "default",
        "read",
        "write",
        "trap",
        "break",
        "return",
        "quit",
        "kill",
        "if",
        "for",
        "while",
        "my",
        "print",
        "printf",
        "error",
        "alarm",
        "getenv",
        "fileopen",
        "sin",
        "Pi",
    ] {
        let expr = Expr::Ident {
            name: name.to_string(),
            span: Span::new(3, 11),
        };
        let diagnostic = expr_to_pari_gp(&expr).unwrap_err();
        assert_eq!(diagnostic.span, Span::new(3, 11), "{name}");
        assert!(
            diagnostic
                .message
                .starts_with("unsupported by PARI/GP backend:"),
            "{name}: {}",
            diagnostic.message
        );
        assert!(
            diagnostic.message.contains(name),
            "{name}: {}",
            diagnostic.message
        );
        assert!(
            diagnostic.message.contains("PARI/GP")
                && diagnostic.message.contains("SageMath")
                && diagnostic.message.contains("Settings"),
            "{name}: {}",
            diagnostic.message
        );
    }

    for name in ["bad name", "x; kill(all)", "9x", "x\ny", ""] {
        let expr = Expr::Ident {
            name: name.to_string(),
            span: Span::new(3, 11),
        };
        let diagnostic = expr_to_pari_gp(&expr).unwrap_err();
        assert_eq!(diagnostic.span, Span::new(3, 11), "{name:?}");
        assert!(
            diagnostic
                .message
                .starts_with("unsupported by PARI/GP backend:"),
            "{name:?}: {}",
            diagnostic.message
        );
        assert!(
            diagnostic.message.contains("PARI/GP")
                && diagnostic.message.contains("SageMath")
                && diagnostic.message.contains("Settings"),
            "{name:?}: {}",
            diagnostic.message
        );
    }

    for reserved in [
        "sin",
        "pi",
        "const",
        "golden_ratio",
        "system",
        "kill",
        "lc_helper",
        "print",
        "Pi",
    ] {
        let assignment = Calculation::Assignment {
            name: reserved.to_string(),
            value: number("1"),
            span: Span::new(5, 15),
        };
        let diagnostic = calculation_to_pari_gp(&assignment)
            .expect_err(&format!("reserved assignment `{reserved}` must fail"));
        assert_eq!(diagnostic.span, Span::new(5, 15), "{reserved}");
        assert!(
            diagnostic.message.contains(reserved)
                && diagnostic.message.contains("PARI/GP")
                && diagnostic.message.contains("SageMath")
                && diagnostic.message.contains("Settings"),
            "{reserved}: {}",
            diagnostic.message
        );
    }

    let assignment = Calculation::Assignment {
        name: "bad name".to_string(),
        value: number("1"),
        span: Span::new(5, 15),
    };
    let diagnostic = calculation_to_pari_gp(&assignment).unwrap_err();
    assert_eq!(diagnostic.span, Span::new(5, 15));
}

#[test]
fn pari_gp_rejects_reserved_function_calls_and_unknown_calls() {
    for name in ["system", "read", "kill", "lc_helper", "print", "eval"] {
        let input = format!("{name}(1)");
        let diagnostic = unsupported(&input);
        assert_call_diagnostic(&input, &diagnostic, name);
        assert!(
            diagnostic.message.contains("reserved or dangerous")
                || diagnostic.message.contains("unknown function"),
            "{input}: {}",
            diagnostic.message
        );
    }

    let diagnostic = unsupported("foo(x)");
    assert_eq!(diagnostic.span, Span::new(0, 6));
    assert_call_diagnostic("foo(x)", &diagnostic, "unknown function `foo`");
}

#[test]
fn pari_gp_preserves_diagnostic_spans_for_nested_errors() {
    let diagnostic = unsupported("1 + golden_ratio");
    assert_eq!(diagnostic.span, Span::new(4, 16));
    assert!(diagnostic.message.contains("golden_ratio"));

    let diagnostic = unsupported("2 + foo(x)");
    assert_eq!(diagnostic.span, Span::new(4, 10));
    assert!(diagnostic.message.contains("unknown function `foo`"));

    let diagnostic = unsupported("x + 5 m");
    assert_eq!(diagnostic.span, Span::new(4, 7));
    assert!(diagnostic.message.contains("units and conversions"));

    let diagnostic = unsupported("sin(x)");
    assert_eq!(diagnostic.span, Span::new(0, 6));

    let diagnostic = unsupported("rref(M)");
    assert_eq!(diagnostic.span, Span::new(0, 7));
    assert!(diagnostic.message.contains("not implemented"));

    let diagnostic = unsupported("int x dx");
    assert_eq!(diagnostic.span, span_of(&parse("int x dx").unwrap()));

    let diagnostic = unsupported("x == 4");
    assert_eq!(diagnostic.span, span_of(&parse("x == 4").unwrap()));

    let diagnostic = unsupported("plot(sin(x), x=0..1)");
    assert_eq!(
        diagnostic.span,
        span_of(&parse("plot(sin(x), x=0..1)").unwrap())
    );

    let plan = unsupported("phi = const");
    assert_eq!(plan.span, span_of(&parse("phi = const").unwrap()));
}

#[test]
fn pari_gp_source_checks_supported_feature_labels() {
    for (feature, phrase) in [
        (BackendFeature::Calculus, "calculus"),
        (BackendFeature::Solve, "solving equations"),
        (BackendFeature::Vectors, "vectors"),
        (BackendFeature::UnitsConversions, "units and conversions"),
        (
            BackendFeature::PhysicalConstants,
            "physical constants catalog",
        ),
        (BackendFeature::Plots, "plots"),
        (BackendFeature::RawCode, "raw backend code"),
        (BackendFeature::Odes, "ODE solving"),
        (BackendFeature::Pdes, "PDE solving"),
        (BackendFeature::Distributions, "probability distributions"),
        (BackendFeature::Statistics, "statistics"),
        (BackendFeature::Transforms, "integral transforms"),
        (
            BackendFeature::AdvancedHelpers,
            "advanced Sage-only helpers",
        ),
    ] {
        let diagnostic = unsupported_diagnostic(feature, Span::new(1, 2));
        assert_eq!(diagnostic.span, Span::new(1, 2));
        assert_unsupported_diagnostic(feature.label(), &diagnostic, phrase);
    }
}

fn python_string_set(source: &str, name: &str) -> Vec<String> {
    let marker = format!("{name} = {{");
    let start = source
        .find(&marker)
        .unwrap_or_else(|| panic!("worker script missing {name}"))
        + marker.len();
    let end = source[start..]
        .find('}')
        .map(|offset| start + offset)
        .unwrap_or_else(|| panic!("worker script has unterminated {name}"));
    let mut values = Vec::new();
    for line in source[start..end].lines() {
        let Some(first_quote) = line.find('"') else {
            continue;
        };
        let rest = &line[first_quote + 1..];
        let Some(second_quote) = rest.find('"') else {
            continue;
        };
        values.push(rest[..second_quote].to_string());
    }
    values.sort();
    values
}

#[test]
fn pari_gp_worker_reserved_and_function_tables_match_lowering() {
    let script = crate::cas::pari_gp::WORKER_SCRIPT;
    for (rust_name, script_name, rust_values) in [
        (
            "NAMED_SAGE_CONSTANTS",
            "_NAMED_SAGE_CONSTANTS",
            NAMED_SAGE_CONSTANTS,
        ),
        (
            "GP_RESERVED_KEYWORDS",
            "_GP_RESERVED_KEYWORDS",
            GP_RESERVED_KEYWORDS,
        ),
        ("GP_FUNCTION_NAMES", "_GP_FUNCTION_NAMES", GP_FUNCTION_NAMES),
    ] {
        let mut expected: Vec<String> = rust_values.iter().map(|value| value.to_string()).collect();
        expected.sort();
        assert_eq!(
            python_string_set(script, script_name),
            expected,
            "{script_name} drifted from {rust_name}"
        );
    }
}
