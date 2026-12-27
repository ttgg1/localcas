use super::*;
use crate::mathlang::ast::{Calculation, Expr};
use crate::mathlang::parser::parse;
use crate::mathlang::CalculationKind;

fn sympy(input: &str) -> String {
    let Calculation::Expression(expr) = parse(input).unwrap() else {
        panic!("{input}: expected expression");
    };
    expr_to_sympy(&expr).unwrap_or_else(|diag| panic!("{input}: {diag:?}"))
}

fn unsupported(input: &str) -> Diagnostic {
    let calculation =
        parse(input).unwrap_or_else(|diags| panic!("{input}: parse failed: {diags:?}"));
    calculation_to_sympy(&calculation).expect_err(&format!("{input}: should be unsupported"))
}

#[test]
fn sympy_operators_precedence_numbers_and_constants() {
    for (input, expected) in [
        ("2 * x", "2*x"),
        ("2x", "2*x"),
        ("x/(x+1)", "x/(x+1)"),
        ("(x+1)(x-1)", "(x+1)*(x-1)"),
        ("x/(x*2)", "x/(x*2)"),
        ("-(x + 1)", "-(x+1)"),
        ("(x + 1)^2", "(x+1)**2"),
        ("(1/x)^2", "(1/x)**2"),
        ("(x^2)^3", "(x**2)**3"),
        ("2^3^2", "2**3**2"),
        ("-x^2", "-x**2"),
        ("1 - (2 - 3)", "1-(2-3)"),
        ("pi + e + inf", "pi+e+oo"),
        ("i^2", "I**2"),
        ("2i", "2*I"),
        ("05 + .5e2", "5+0.5e2"),
        ("lambda*x", "var('lambda')*x"),
    ] {
        assert_eq!(sympy(input), expected, "{input}");
    }
}

#[test]
fn sympy_function_mappings_and_numeric_approx() {
    for (input, expected) in [
        ("ln(x)", "log(x)"),
        ("log(x)", "log(x)"),
        ("asin(x)", "asin(x)"),
        ("arcsin(x)", "asin(x)"),
        ("acos(x)", "acos(x)"),
        ("arccos(x)", "acos(x)"),
        ("atan(x)", "atan(x)"),
        ("arctan(x)", "atan(x)"),
        ("sinh(x)", "sinh(x)"),
        ("cosh(x)", "cosh(x)"),
        ("tanh(x)", "tanh(x)"),
        ("cot(x)", "cot(x)"),
        ("sec(x)", "sec(x)"),
        ("csc(x)", "csc(x)"),
        ("sqrt(x + 1)", "sqrt(x+1)"),
        ("abs(x - 1)", "abs(x-1)"),
        ("approx(pi)", "N(pi)"),
        ("approx(pi, 10)", "N(pi, 10)"),
        ("simplify(x + x)", "simplify(x+x)"),
        ("factor(x^2 - 1)", "factor(x**2-1)"),
        ("expand((x+1)^2)", "expand((x+1)**2)"),
        ("gamma(5)", "__localcas_gamma__(5)"),
    ] {
        assert_eq!(sympy(input), expected, "{input}");
    }
}

#[test]
fn sympy_calculus_forms_lower_to_explicit_calls() {
    for (input, expected) in [
        ("int x dx", "integrate(x, var('x'))"),
        ("int 0..1 x^2 dx", "integrate(x**2, var('x'), 0, 1)"),
        ("int 0..pi sin(x) dx", "integrate(sin(x), var('x'), 0, pi)"),
        ("d/dx sin(x)", "diff(sin(x), var('x'))"),
        ("lim x->0 sin(x)/x", "limit(sin(x)/x, var('x'), 0)"),
        ("sum 1/n^2, n=1..inf", "sum(1/n**2, var('n'), 1, oo)"),
        ("prod 1/n, n=1..5", "product(1/n, var('n'), 1, 5)"),
        ("taylor(sin(x))", "__localcas_taylor_auto__(sin(x))"),
        (
            "taylor(ln(x), x=1)",
            "__localcas_taylor__(log(x), var('x'), 1, 3)",
        ),
        (
            "taylor(exp(x), x=0, 5)",
            "__localcas_taylor__(exp(x), var('x'), 0, 5)",
        ),
        (
            "nint(sin(x), x=0..pi)",
            "__localcas_nint__(sin(x), var('x'), 0, pi)",
        ),
        (
            "find_root(x^2 - 4, x=0..3)",
            "__localcas_find_root__(x**2-4, var('x'), 0, 3)",
        ),
        (
            "nsolve(cos(x) = x, x=0.7)",
            "__localcas_nsolve__(__localcas_eq__(cos(x), x), var('x'), 0.7)",
        ),
        ("integrate(sin(x), x)", "integrate(sin(x), var('x'))"),
        ("diff(sin(x), x)", "diff(sin(x), var('x'))"),
        ("limit(sin(x)/x, x, 0)", "limit(sin(x)/x, var('x'), 0)"),
    ] {
        assert_eq!(sympy(input), expected, "{input}");
    }
}

#[test]
fn sympy_lowers_vectors_matrices_and_operations() {
    for (input, expected) in [
        ("[1,2,3]", "vector([1, 2, 3])"),
        ("[[1,2],[3,4]]", "matrix([[1, 2], [3, 4]])"),
        ("[1;2;3]", "matrix([[1], [2], [3]])"),
        (
            "[1,2,3] x [4,5,6]",
            "cross(vector([1, 2, 3]), vector([4, 5, 6]))",
        ),
        (
            "dot([1,2,3], [x,y,z])",
            "dot(vector([1, 2, 3]), vector([x, y, z]))",
        ),
        ("norm([1,2,3])", "norm(vector([1, 2, 3]))"),
        (
            "grad(x^2*y + z^3, [x,y,z])",
            "grad(x**2*y+z**3, vector([x, y, z]))",
        ),
        (
            "div([x^2, y, z], [x,y,z])",
            "div(vector([x**2, y, z]), vector([x, y, z]))",
        ),
        (
            "curl([x^2, y, z], [x,y,z])",
            "curl(vector([x**2, y, z]), vector([x, y, z]))",
        ),
        (
            "laplacian(x^2*y + z^3, [x,y,z])",
            "laplacian(x**2*y+z**3, vector([x, y, z]))",
        ),
        ("det([[1,2],[3,4]])", "det(matrix([[1, 2], [3, 4]]))"),
        (
            "inverse([[1,2],[3,4]])",
            "inverse(matrix([[1, 2], [3, 4]]))",
        ),
        (
            "transpose([[1,2],[3,4]])",
            "transpose(matrix([[1, 2], [3, 4]]))",
        ),
        ("rank([[1,2],[3,4]])", "rank(matrix([[1, 2], [3, 4]]))"),
        ("trace([[1,2],[3,4]])", "trace(matrix([[1, 2], [3, 4]]))"),
        ("rref([[1,2],[3,4]])", "rref(matrix([[1, 2], [3, 4]]))"),
        (
            "eigenvalues([[2,-1],[-1,2]])",
            "eigenvalues(matrix([[2, -1], [-1, 2]]))",
        ),
        (
            "eigenvectors([[2,-1],[-1,2]])",
            "eigenvectors(matrix([[2, -1], [-1, 2]]))",
        ),
        (
            "charpoly([[2,-1],[-1,2]])",
            "charpoly(matrix([[2, -1], [-1, 2]]))",
        ),
    ] {
        assert_eq!(sympy(input), expected, "{input}");
    }
}

#[test]
fn sympy_lowers_complex_combinatorics_and_physical_constants() {
    for (input, expected) in [
        ("conjugate(3 + 4i)", "conjugate(3+4*I)"),
        ("conj(3 + 4i)", "conjugate(3+4*I)"),
        ("re(z + 1)", "re(z+1)"),
        ("real_part(3 + 4i)", "re(3+4*I)"),
        ("im(3 + 4i)", "im(3+4*I)"),
        ("imag_part(x)", "im(x)"),
        ("arg(i)", "arg(I)"),
        ("polar(2, pi/3)", "polar(2, pi/3)"),
        ("rect(2, pi/3)", "rect(2, pi/3)"),
        ("binom(n,k)", "binomial(n, k)"),
        ("choose(n, k)", "binomial(n, k)"),
        ("factorial(n)", "factorial(n)"),
        ("n!", "factorial(n)"),
        ("(5; 2)", "binomial(5, 2)"),
        ("perm(5,2)", "falling_factorial(5, 2)"),
        ("falling_factorial(5,2)", "falling_factorial(5, 2)"),
        ("rising_factorial(5,2)", "rising_factorial(5, 2)"),
        ("multinomial(3,1,2)", "multinomial(3, 1, 2)"),
        ("#c", "__localcas_physical_constant__('c')"),
        (
            "#hbar * #c",
            "__localcas_physical_constant__('hbar')*__localcas_physical_constant__('c')",
        ),
        (
            "#220_lattice_spacing_of_silicon",
            "__localcas_physical_constant__('220_lattice_spacing_of_silicon')",
        ),
    ] {
        assert_eq!(sympy(input), expected, "{input}");
    }
}

#[test]
fn sympy_lowers_solve_and_equation_forms() {
    for (input, expected) in [
        (
            "solve(x^2 = 4)",
            "__localcas_solve_auto__(__localcas_eq__(x**2, 4))",
        ),
        (
            "solve(x^2 == 4)",
            "__localcas_solve_auto__(__localcas_eq__(x**2, 4))",
        ),
        (
            "x^2 == 4",
            "__localcas_solve_auto__(__localcas_eq__(x**2, 4))",
        ),
        (
            "solve(x^2 = 4, x)",
            "__localcas_solve_one__(__localcas_eq__(x**2, 4), var('x'))",
        ),
        (
            "solve([x+y=3, x-y=1], [x,y])",
            "__localcas_solve_system__([__localcas_eq__(x+y, 3), __localcas_eq__(x-y, 1)], [var('x'), var('y')])",
        ),
        (
            "solve([x+y=3, x-y=1])",
            "__localcas_solve_system__([__localcas_eq__(x+y, 3), __localcas_eq__(x-y, 1)])",
        ),
    ] {
        assert_eq!(sympy(input), expected, "{input}");
    }
}

#[test]
fn sympy_lowers_assignments_and_constant_declarations() {
    let assignment = parse("a = 5!").unwrap();
    let (display, code, kind) = calculation_to_sympy(&assignment).unwrap();
    assert_eq!(display, "a = factorial(5)");
    assert_eq!(code, "factorial(5)");
    assert_eq!(kind, CalculationKind::Assignment { name: "a".into() });

    let constant = parse("phi = const").unwrap();
    let (display, code, kind) = calculation_to_sympy(&constant).unwrap();
    assert_eq!(display, "phi = var('phi')");
    assert_eq!(code, "var('phi')");
    assert_eq!(kind, CalculationKind::Constant { name: "phi".into() });

    let constant_expr = Expr::PhysicalConstant {
        name: "epsilon_0".into(),
        span: crate::mathlang::diagnostics::Span::new(0, 10),
    };
    assert_eq!(
        expr_to_sympy(&constant_expr).unwrap(),
        "__localcas_physical_constant__('epsilon_0')"
    );
}

#[test]
fn sympy_rejects_disabled_capabilities_with_backend_and_settings_diagnostics() {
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
        ("foo(x)", "unknown function `foo`"),
    ] {
        let diagnostic = unsupported(input);
        assert!(
            diagnostic.message.contains("unsupported by SymPy backend"),
            "{input}: {}",
            diagnostic.message
        );
        assert!(
            diagnostic.message.contains(feature_phrase),
            "{input}: {}",
            diagnostic.message
        );
        assert!(
            diagnostic.message.contains("SageMath") && diagnostic.message.contains("Settings"),
            "{input}: {}",
            diagnostic.message
        );
        assert!(
            !diagnostic.message.contains("eval("),
            "diagnostics must not leak executable text: {}",
            diagnostic.message
        );
    }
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
        match calculation_to_sympy(&calculation) {
            Ok((_display, code, _kind)) => {
                assert!(!code.is_empty(), "{input}");
                assert!(!code.contains('\n'), "{input}");
                assert!(!code.contains("__import__"), "{input}");
                assert!(!code.contains("eval("), "{input}");
            }
            Err(diagnostic) => {
                assert!(
                    diagnostic
                        .message
                        .starts_with("unsupported by SymPy backend:"),
                    "{input}: {}",
                    diagnostic.message
                );
                assert!(
                    diagnostic.message.contains("SageMath")
                        && diagnostic.message.contains("Settings"),
                    "{input}: {}",
                    diagnostic.message
                );
            }
        }
    }
}
