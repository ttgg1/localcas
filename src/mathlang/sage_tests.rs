use super::*;
use crate::mathlang::ast::{BinaryOp, Calculation, Expr};
use crate::mathlang::diagnostics::Span;
use crate::mathlang::parser::parse;

fn sage(s: &str) -> String {
    match parse(s).unwrap() {
        Calculation::Expression(expr) => expr_to_sage(&expr),
        other => panic!("expected expression, got {other:?}"),
    }
}

#[test]
fn sage_operators_precedence_and_constants() {
    assert_eq!(sage("2 * x"), "2*x");
    assert_eq!(sage("2x"), "2*x");
    assert_eq!(sage("x/(x+1)"), "x/(x+1)");
    assert_eq!(sage("(x+1)(x-1)"), "(x+1)*(x-1)");
    assert_eq!(sage("x/(x*2)"), "x/(x*2)");
    assert_eq!(sage("-(x + 1)"), "-(x+1)");
    assert_eq!(sage("(x + 1)^2"), "(x+1)**2");
    assert_eq!(sage("(1/x)^2"), "(1/x)**2");
    assert_eq!(sage("(x^2)^3"), "(x**2)**3");
    assert_eq!(sage("2^3^2"), "2**3**2");
    assert_eq!(sage("-x^2"), "-x**2");
    assert_eq!(sage("1 - (2 - 3)"), "1-(2-3)");
    assert_eq!(sage("pi + e + inf"), "pi+e+oo");
    assert_eq!(sage("lim x->-inf 1/x"), "limit(1/x, x=-oo)");
}

#[test]
fn sage_function_mappings() {
    assert_eq!(sage("ln(x)"), "log(x)");
    assert_eq!(sage("log(x)"), "log(x)");
    assert_eq!(sage("asin(x)"), "arcsin(x)");
    assert_eq!(sage("arcsin(x)"), "arcsin(x)");
    assert_eq!(sage("acos(x)"), "arccos(x)");
    assert_eq!(sage("arccos(x)"), "arccos(x)");
    assert_eq!(sage("atan(x)"), "arctan(x)");
    assert_eq!(sage("arctan(x)"), "arctan(x)");
    assert_eq!(sage("approx(pi)"), "N(pi)");
    assert_eq!(sage("approx(pi, 10)"), "N(pi, digits=10)");
    assert_eq!(sage("solve(x^2 = 4)"), "__localcas_solve_auto__(x**2==4)");
    assert_eq!(
        sage("solve(x^2 = 4, x)"),
        "__localcas_solve_one__(x**2==4, x)"
    );
    assert_eq!(sage("simplify(x + x)"), "simplify(x+x)");
    assert_eq!(sage("factor(x^2 - 1)"), "factor(x**2-1)");
    assert_eq!(sage("expand((x+1)^2)"), "expand((x+1)**2)");
    assert_eq!(sage("sqrt(x + 1)"), "sqrt(x+1)");
    assert_eq!(sage("abs(x - 1)"), "abs(x-1)");
    assert_eq!(sage("f(x, y)"), "f(x, y)");
}

#[test]
fn sage_calculus_and_constructs() {
    assert_eq!(sage("int x dx"), "integrate(x, x)");
    assert_eq!(
        sage("steps(int x^2 dx)"),
        "__localcas_integration_steps__(x**2, 'x', None, None)"
    );
    assert_eq!(
        sage("steps(int x^2 sin(x) dx, x=0..pi)"),
        "__localcas_integration_steps__(x**2*sin(x), 'x', 0, pi)"
    );
    assert_eq!(
        sage("steps(int 0..pi sin(x) dx)"),
        "__localcas_integration_steps__(sin(x), 'x', 0, pi)"
    );
    assert_eq!(
        sage("steps(int x^2 dx, x=1+1..2*pi)"),
        "__localcas_integration_steps__(x**2, 'x', 1+1, 2*pi)"
    );
    assert_eq!(
        sage("steps(int θ dθ)"),
        "__localcas_integration_steps__(theta, 'theta', None, None)"
    );
    assert_eq!(sage("d/dθ sin(θ)"), "diff(sin(theta), theta)");
    assert_eq!(sage("sum 1/n^2, n=-inf..inf"), "sum(1/n**2, n, -oo, oo)");
    assert_eq!(sage("Σ 1/n^2, n=1..10"), "sum(1/n**2, n, 1, 10)");
    assert_eq!(sage("∏ 1/n^2, n=1..10"), "product(1/n**2, n, 1, 10)");
    assert_eq!(
        sage("plot(x^2, y=-1..2)"),
        r#"plot(x**2, (y, -1, 2), legend_label="x^2")"#
    );
}

#[test]
fn sage_lowers_plot_vector_literal_as_labelled_series() {
    assert_eq!(
        sage("plot([sin(x), cos(x)], x=-5..5)"),
        r#"plot([sin(x), cos(x)], (x, -5, 5), legend_label=["sin(x)", "cos(x)"])"#
    );
    assert_eq!(
        sage("plot([x^2, x^3], x=-1..1)"),
        r#"plot([x**2, x**3], (x, -1, 1), legend_label=["x^2", "x^3"])"#
    );
}

#[test]
fn sage_lowers_single_plot_with_friendly_legend_label() {
    assert_eq!(
        sage("plot(x^2, x=-5..5)"),
        r#"plot(x**2, (x, -5, 5), legend_label="x^2")"#
    );
    assert_eq!(
        sage("plot([1/(x*2), 1/(x/2)], x=-5..5)"),
        r#"plot([1/(x*2), 1/(x/2)], (x, -5, 5), legend_label=["1/(x*2)", "1/(x/2)"])"#
    );
}

#[test]
fn sage_lowers_prefix_plot_shorthand_bounds() {
    assert_eq!(
        sage("plot x^2 0 2"),
        r#"plot(x**2, (x, 0, 2), legend_label="x^2")"#
    );
    assert_eq!(
        sage("plot x^2 0..2"),
        r#"plot(x**2, (x, 0, 2), legend_label="x^2")"#
    );
    assert_eq!(
        sage("plot sin(t)^2 -pi pi"),
        r#"plot(sin(t)**2, (t, -pi, pi), legend_label="sin(t)^2")"#
    );
    assert_eq!(
        sage("plot exp(-t^2) -3 3"),
        r#"plot(exp(-t**2), (t, -3, 3), legend_label="exp(-t^2)")"#
    );
    assert_eq!(
        sage("plot x^2 (-1/2) (2*pi)"),
        r#"plot(x**2, (x, -1/2, 2*pi), legend_label="x^2")"#
    );
    assert_eq!(
        sage("plot x^2 0..(2*pi)"),
        r#"plot(x**2, (x, 0, 2*pi), legend_label="x^2")"#
    );
}

#[test]
fn friendly_source_preserves_precedence_and_associativity() {
    fn friendly(s: &str) -> String {
        match parse(s).unwrap() {
            Calculation::Expression(expr) => expr_to_friendly_source(&expr),
            other => panic!("expected expression, got {other:?}"),
        }
    }

    assert_eq!(friendly("x^2"), "x^2");
    assert_eq!(friendly("1/(x*2)"), "1/(x*2)");
    assert_eq!(friendly("1/(x/2)"), "1/(x/2)");
    assert_eq!(friendly("(1/x)/2"), "1/x/2");
    assert_eq!(friendly("a/(b*c/d)"), "a/(b*c/d)");
    assert_eq!(friendly("a*(b/c)"), "a*(b/c)");
    assert_eq!(friendly("1 - (2 - 3)"), "1 - (2 - 3)");
    assert_eq!(friendly("-x^2"), "-x^2");
    assert_eq!(friendly("(-x)^2"), "(-x)^2");
    assert_eq!(friendly("-(x + 1)"), "-(x + 1)");
    assert_eq!(friendly("-(-x)"), "-(-x)");
    assert_eq!(friendly("2^3^2"), "2^3^2");
    assert_eq!(friendly("(x^2)^3"), "(x^2)^3");
    assert_eq!(friendly("x^(-2)"), "x^(-2)");
    assert_eq!(friendly("(x^2)!"), "(x^2)!");
    assert_eq!(friendly("(x!)!"), "(x!)!");
    assert_eq!(friendly("x!^2"), "x!^2");
    assert_eq!(friendly("x^(y!)"), "x^y!");
    assert_eq!(friendly("taylor(sin(x))"), "taylor(sin(x))");
    assert_eq!(friendly("taylor(exp(x), x=0, 5)"), "taylor(exp(x), x=0, 5)");
}

#[test]
fn sage_lowers_quantities_units_and_conversions() {
    assert_eq!(sage("5 m"), "__localcas_quantity__(5, 'm')");
    assert_eq!(sage("5m"), "__localcas_quantity__(5, 'm')");
    assert_eq!(sage("9.81 m/s^2"), "__localcas_quantity__(9.81, 'm/s^2')");
    assert_eq!(sage("100 km/h"), "__localcas_quantity__(100, 'km/h')");
    assert_eq!(
        sage("5 kg m^2/s^2"),
        "__localcas_quantity__(5, 'kg m^2/s^2')"
    );
    assert_eq!(sage("unit(m)"), "__localcas_unit__('m')");
    assert_eq!(sage("phi * unit(m)"), "phi*__localcas_unit__('m')");
    assert_eq!(sage("2 * unit(m)"), "2*__localcas_unit__('m')");
    assert_eq!(sage("2 pi unit(m)"), "2*pi*__localcas_unit__('m')");
    assert_eq!(
        sage("5 m to ft"),
        "__localcas_convert__(__localcas_quantity__(5, 'm'), 'ft')"
    );
    assert_eq!(
        sage("5 m -> ft"),
        "__localcas_convert__(__localcas_quantity__(5, 'm'), 'ft')"
    );
    assert_eq!(
        sage("5 ft + 2 in to m"),
        "__localcas_convert__(__localcas_quantity__(5, 'ft')+__localcas_quantity__(2, 'in'), 'm')"
    );
    assert_eq!(
        sage("50 mph -> km/h"),
        "__localcas_convert__(__localcas_quantity__(50, 'mph'), 'km/h')"
    );
    assert_eq!(
        sage("100 km/h -> m/s"),
        "__localcas_convert__(__localcas_quantity__(100, 'km/h'), 'm/s')"
    );
    assert_eq!(
        sage("25 °C to °F"),
        "__localcas_convert__(__localcas_quantity__(25, 'degC'), 'degF')"
    );
    assert_eq!(
        sage("#hbar * #c to eV nm"),
        "__localcas_convert__(__localcas_physical_constant__('hbar')*__localcas_physical_constant__('c'), 'eV nm')"
    );
    assert_eq!(
        sage("5 m to base"),
        "__localcas_convert__(__localcas_quantity__(5, 'm'), 'base')"
    );
    assert_eq!(sage("1 µm"), "__localcas_quantity__(1, 'um')");
    assert_eq!(sage("1 μm"), "__localcas_quantity__(1, 'um')");
    assert_eq!(sage("1 um"), "__localcas_quantity__(1, 'um')");
    assert_eq!(sage("1 Ω"), "__localcas_quantity__(1, 'ohm')");
    assert_eq!(sage("1 Å"), "__localcas_quantity__(1, 'angstrom')");
    assert_eq!(sage("1 °"), "__localcas_quantity__(1, 'deg')");
    assert_eq!(sage("1 J/(kg K)"), "__localcas_quantity__(1, 'J/(kg K)')");
    assert_eq!(sage("1 m s"), "__localcas_quantity__(1, 'm s')");
    assert_eq!(sage("1 ms"), "__localcas_quantity__(1, 'ms')");
    assert_eq!(sage("1 s-1"), "__localcas_quantity__(1, 's^-1')");
    assert_eq!(sage("1 m2"), "__localcas_quantity__(1, 'm^2')");
    assert_eq!(sage("5 m * s"), "__localcas_quantity__(5, 'm s')");
    assert_eq!(
        sage("2 kg * 3 m"),
        "__localcas_quantity__(2, 'kg')*__localcas_quantity__(3, 'm')"
    );
    assert_eq!(sage("(5 m) * s"), "__localcas_quantity__(5, 'm')*s");
    assert_eq!(sage("5*m"), "5*m");
    assert_eq!(sage("5 m^2"), "__localcas_quantity__(5, 'm^2')");
    assert_eq!(sage("5 meters"), "__localcas_quantity__(5, 'm')");
    assert_eq!(sage("5 feet"), "__localcas_quantity__(5, 'ft')");
    assert_eq!(sage("5 inches"), "__localcas_quantity__(5, 'in')");
    assert_eq!(sage("5 seconds"), "__localcas_quantity__(5, 's')");
    assert_eq!(sage("5 minutes"), "__localcas_quantity__(5, 'min')");
    assert_eq!(sage("1 MeV"), "__localcas_quantity__(1, 'MeV')");
    assert_eq!(sage("1 GeV"), "__localcas_quantity__(1, 'GeV')");
    assert_eq!(sage("1 kPa"), "__localcas_quantity__(1, 'kPa')");
    assert_eq!(sage("1 ns"), "__localcas_quantity__(1, 'ns')");
    assert_eq!(sage("1 kWh"), "__localcas_quantity__(1, 'kWh')");
    assert_eq!(sage("1 kcal"), "__localcas_quantity__(1, 'kcal')");
    let Calculation::Assignment { name, value, .. } = parse("M = 5 m to ft").unwrap() else {
        panic!("expected assignment");
    };
    assert_eq!(name, "M");
    assert_eq!(
        expr_to_sage(&value),
        "__localcas_convert__(__localcas_quantity__(5, 'm'), 'ft')"
    );
}

#[test]
fn sage_unit_arguments_escape_unexpected_quotes_and_backslashes() {
    use crate::mathlang::units::{UnitExponent, UnitExpr, UnitFactor};
    let unit = UnitExpr::from_factors([UnitFactor::new("m'); x='", UnitExponent::from_int(1))])
        .expect("valid unit exponent");
    let expr = Expr::Quantity {
        value: Box::new(Expr::Number {
            value: "5".into(),
            span: Span::new(0, 1),
        }),
        unit,
        span: Span::new(0, 3),
    };
    assert_eq!(
        expr_to_sage(&expr),
        "__localcas_quantity__(5, 'm\\'); x=\\'')"
    );
}

#[test]
fn sage_lowering_targets_stay_within_shared_reserved_names() {
    use crate::mathlang::names::is_reserved_constant_name;

    for target in [
        "N",
        "diff",
        "integrate",
        "limit",
        "sum",
        "product",
        "solve",
        "simplify",
        "factor",
        "expand",
        "plot",
        "log",
        "arcsin",
        "arccos",
        "arctan",
        "var",
        "oo",
        "pi",
        "e",
        "vector",
        "dot",
        "cross",
        "norm",
        "grad",
        "div",
        "curl",
        "laplacian",
        "matrix",
        "SR",
        "Integer",
        "RealNumber",
        "det",
        "transpose",
        "inverse",
        "rank",
        "trace",
        "rref",
        "eigenvalues",
        "eigenvectors",
        "charpoly",
        "__localcas_det__",
        "__localcas_transpose__",
        "__localcas_inverse__",
        "__localcas_rank__",
        "__localcas_trace__",
        "__localcas_rref__",
        "__localcas_eigenvalues__",
        "__localcas_eigenvectors__",
        "__localcas_charpoly__",
        "__localcas_solve_system__",
        "__localcas_solve_one__",
        "__localcas_add__",
        "__localcas_sub__",
        "__localcas_dot__",
        "__localcas_cross__",
        "__localcas_norm__",
        "__localcas_grad__",
        "__localcas_div__",
        "__localcas_curl__",
        "__localcas_laplacian__",
        "__localcas_polar__",
        "__localcas_rect__",
        "__localcas_multinomial__",
        "__localcas_gamma__",
        "__localcas_dist_normal__",
        "__localcas_dist_normal_cdf__",
        "__localcas_dist_normal_mean__",
        "__localcas_dist_normal_variance__",
        "__localcas_dist_normal_stddev__",
        "__localcas_dist_binomial__",
        "__localcas_dist_binomial_cdf__",
        "__localcas_dist_binomial_mean__",
        "__localcas_dist_binomial_variance__",
        "__localcas_dist_binomial_stddev__",
        "__localcas_dist_poisson__",
        "__localcas_dist_poisson_cdf__",
        "__localcas_dist_poisson_mean__",
        "__localcas_dist_poisson_variance__",
        "__localcas_dist_poisson_stddev__",
        "__localcas_dist_exponential__",
        "__localcas_dist_exponential_cdf__",
        "__localcas_dist_exponential_mean__",
        "__localcas_dist_exponential_variance__",
        "__localcas_dist_exponential_stddev__",
        "__localcas_dist_uniform__",
        "__localcas_dist_uniform_cdf__",
        "__localcas_dist_uniform_mean__",
        "__localcas_dist_uniform_variance__",
        "__localcas_dist_uniform_stddev__",
        "__localcas_dist_geometric__",
        "__localcas_dist_geometric_cdf__",
        "__localcas_dist_geometric_mean__",
        "__localcas_dist_geometric_variance__",
        "__localcas_dist_geometric_stddev__",
        "__localcas_stats_mean__",
        "__localcas_stats_variance__",
        "__localcas_stats_stddev__",
        "__localcas_statmech_boltzmann__",
        "__localcas_statmech_fermi_dirac__",
        "__localcas_statmech_bose_einstein__",
        "__localcas_statmech_maxwell_boltzmann__",
        "__localcas_statmech_partition__",
        "binomial",
        "factorial",
        "falling_factorial",
        "rising_factorial",
        "__localcas_nint__",
        "__localcas_find_root__",
        "__localcas_nsolve__",
        "__localcas_ode__",
        "__localcas_ode_y0__",
        "__localcas_ode_y1__",
        "__localcas_ode_y2__",
        "__localcas_pde__",
        "__localcas_laplace__",
        "__localcas_inverse_laplace__",
        "__localcas_fourier__",
        "__localcas_inverse_fourier__",
        "__localcas_integration_steps__",
        "steps",
        "nint",
        "find_root",
        "nsolve",
        "ode",
        "pde",
        "laplace",
        "inverse_laplace",
        "fourier",
        "inverse_fourier",
        "golden_ratio",
        "euler_gamma",
        "catalan",
        "log2",
        "khinchin",
        "glaisher",
        "twinprime",
        "mertens",
        "infinity",
        "oo",
        "__localcas_physical_constant__",
        "__localcas_quantity__",
        "__localcas_unit__",
        "__localcas_convert__",
        "unit",
    ] {
        assert!(
            is_reserved_constant_name(target),
            "lowering target `{target}` is missing from the reserved vocabulary"
        );
    }
}

#[test]
fn sage_lowering_direct_ast_equation_and_plot_defaults() {
    assert_eq!(
        expr_to_sage(&Expr::Equation {
            lhs: Box::new(Expr::Ident {
                name: "x".into(),
                span: Span::new(0, 1),
            }),
            rhs: Box::new(Expr::Number {
                value: "2".into(),
                span: Span::new(2, 3),
            }),
            span: Span::new(0, 3),
        }),
        "x==2"
    );
    assert_eq!(
        expr_to_sage(&Expr::Binary {
            op: BinaryOp::Mul,
            lhs: Box::new(Expr::Number {
                value: "2".into(),
                span: Span::new(0, 1),
            }),
            rhs: Box::new(Expr::Ident {
                name: "inf".into(),
                span: Span::new(1, 4),
            }),
            span: Span::new(0, 4),
        }),
        "2*oo"
    );
}

#[test]
fn sage_lowers_taylor_forms() {
    assert_eq!(sage("taylor(sin(x))"), "__localcas_taylor_auto__(sin(x))");
    assert_eq!(sage("taylor(ln(x), x=1)"), "(log(x)).taylor(x, 1, 3)");
    assert_eq!(sage("taylor(exp(x), x=0, 5)"), "(exp(x)).taylor(x, 0, 5)");
    assert_eq!(
        sage("taylor(sin(phi*x), x=0, 3)"),
        "(sin(phi*x)).taylor(x, 0, 3)"
    );
    assert_eq!(
        sage("taylor(sin(θ), θ=0, 2)"),
        "(sin(theta)).taylor(theta, 0, 2)"
    );
    assert_eq!(
        sage("taylor(sin(x), x=pi/2)"),
        "(sin(x)).taylor(x, pi/2, 3)"
    );
    assert_eq!(sage("taylor(sin(x), x=0, 0)"), "(sin(x)).taylor(x, 0, 0)");
    assert_eq!(
        sage("taylor(sin(x)) + 1"),
        "__localcas_taylor_auto__(sin(x))+1"
    );
    assert_eq!(
        sage("2*taylor(exp(x), x=0, 2)"),
        "2*(exp(x)).taylor(x, 0, 2)"
    );
}

#[test]
fn sage_lowers_vector_literals_and_arithmetic() {
    assert_eq!(sage("[1,2,3]"), "vector([1, 2, 3])");
    assert_eq!(sage("[x, y, z]"), "vector([x, y, z])");
    assert_eq!(sage("[phi, 0, 1]"), "vector([phi, 0, 1])");
    assert_eq!(sage("[θ, 1]"), "vector([theta, 1])");
    assert_eq!(sage("[x+1, 2x, sin(x)]"), "vector([x+1, 2*x, sin(x)])");
    assert_eq!(
        sage("[1,2,3]*[1,2,3]"),
        "vector([1, 2, 3])*vector([1, 2, 3])"
    );
    assert_eq!(
        sage("[1,2,3]*[x,y,z]"),
        "vector([1, 2, 3])*vector([x, y, z])"
    );
    assert_eq!(sage("2*[1,2,3]"), "2*vector([1, 2, 3])");
    assert_eq!(sage("[1,2,3]*2"), "vector([1, 2, 3])*2");
    assert_eq!(sage("x*[1,2,3]"), "x*vector([1, 2, 3])");
    assert_eq!(sage("[1,2,3]*x"), "vector([1, 2, 3])*x");
    assert_eq!(
        sage("[1,2,3] + [4,5,6] - [1,0,0]"),
        "vector([1, 2, 3])+vector([4, 5, 6])-vector([1, 0, 0])"
    );
}

#[test]
fn sage_lowers_cross_shortcut_and_vector_calculus_calls() {
    assert_eq!(
        sage("[1,2,3] x [1,2,3]"),
        "__localcas_cross__(vector([1, 2, 3]), vector([1, 2, 3]))"
    );
    assert_eq!(
        sage("[1,2,3]x[x,y,z]"),
        "__localcas_cross__(vector([1, 2, 3]), vector([x, y, z]))"
    );
    assert_eq!(
        sage("[1,2,3] × [1,2,3]"),
        "__localcas_cross__(vector([1, 2, 3]), vector([1, 2, 3]))"
    );
    assert_eq!(
        sage("[x,y,z] x [1,2,3] + [1,0,0]"),
        "__localcas_cross__(vector([x, y, z]), vector([1, 2, 3]))+vector([1, 0, 0])"
    );
    assert_eq!(
        sage("dot([1,2,3], [x,y,z])"),
        "__localcas_dot__(vector([1, 2, 3]), vector([x, y, z]))"
    );
    assert_eq!(
        sage("cross([x,y,z], [1,2,3])"),
        "__localcas_cross__(vector([x, y, z]), vector([1, 2, 3]))"
    );
    assert_eq!(
        sage("norm([1,2,3])"),
        "__localcas_norm__(vector([1, 2, 3]))"
    );
    assert_eq!(
        sage("grad(x^2*y + z^3, [x,y,z])"),
        "__localcas_grad__(x**2*y+z**3, vector([x, y, z]))"
    );
    assert_eq!(sage("grad(x^2)"), "__localcas_grad__(x**2)");
    assert_eq!(
        sage("div([x^2*y, y*z, z^2], [x,y,z])"),
        "__localcas_div__(vector([x**2*y, y*z, z**2]), vector([x, y, z]))"
    );
    assert_eq!(
        sage("curl([x^2*y, y*z, z^2], [x,y,z])"),
        "__localcas_curl__(vector([x**2*y, y*z, z**2]), vector([x, y, z]))"
    );
    assert_eq!(
        sage("laplacian(x^2*y + z^3, [x,y,z])"),
        "__localcas_laplacian__(x**2*y+z**3, vector([x, y, z]))"
    );
    assert_eq!(
        sage("laplacian(phi*x^2, [x])"),
        "__localcas_laplacian__(phi*x**2, vector([x]))"
    );
    assert_eq!(
        sage("norm([1,2,3] x [4,5,6])"),
        "__localcas_norm__(__localcas_cross__(vector([1, 2, 3]), vector([4, 5, 6])))"
    );
}

#[test]
fn sage_lowers_matrix_literals_arithmetic_and_commands() {
    assert_eq!(sage("[[1,2],[3,4]]"), "matrix(SR, [[1, 2], [3, 4]])");
    assert_eq!(sage("[[x, y], [1, phi]]"), "matrix(SR, [[x, y], [1, phi]])");
    assert_eq!(
        sage("[[θ, 1], [0, π]]"),
        "matrix(SR, [[theta, 1], [0, pi]])"
    );
    assert_eq!(
        sage("[[x+1, 2x], [sin(x), 1/2]]"),
        "matrix(SR, [[x+1, 2*x], [sin(x), 1/2]])"
    );
    assert_eq!(
        sage("[[1,2],[3,4]]*[x,y]"),
        "matrix(SR, [[1, 2], [3, 4]])*vector([x, y])"
    );
    assert_eq!(
        sage("[[1,2],[3,4]]*[[1,2],[3,4]]"),
        "matrix(SR, [[1, 2], [3, 4]])*matrix(SR, [[1, 2], [3, 4]])"
    );
    assert_eq!(sage("2*[[1,2],[3,4]]"), "2*matrix(SR, [[1, 2], [3, 4]])");
    assert_eq!(sage("[[1,2],[3,4]]*2"), "matrix(SR, [[1, 2], [3, 4]])*2");
    assert_eq!(sage("x*[[1,2],[3,4]]"), "x*matrix(SR, [[1, 2], [3, 4]])");
    assert_eq!(sage("[[1,2],[3,4]]*x"), "matrix(SR, [[1, 2], [3, 4]])*x");
    assert_eq!(
        sage("[[1,2],[3,4]] + [[1,0],[0,1]]"),
        "matrix(SR, [[1, 2], [3, 4]])+matrix(SR, [[1, 0], [0, 1]])"
    );
    assert_eq!(
        sage("[[1,2],[3,4]] - [[1,0],[0,1]]"),
        "matrix(SR, [[1, 2], [3, 4]])-matrix(SR, [[1, 0], [0, 1]])"
    );
    assert_eq!(
        sage("[[1,2],[3,4]] + [1,2]"),
        "matrix(SR, [[1, 2], [3, 4]])+vector([1, 2])"
    );
    assert_eq!(
        sage("[1,2] + [[1,2],[3,4]]"),
        "vector([1, 2])+matrix(SR, [[1, 2], [3, 4]])"
    );
    assert_eq!(
        sage("[[1,2],[3,4]] - [1,2]"),
        "matrix(SR, [[1, 2], [3, 4]])-vector([1, 2])"
    );
    assert_eq!(
        sage("[1,2] - [[1,2],[3,4]]"),
        "vector([1, 2])-matrix(SR, [[1, 2], [3, 4]])"
    );
    assert_eq!(sage("M + [1,2]"), "M+vector([1, 2])");
    assert_eq!(sage("2*M + [1,2]"), "2*M+vector([1, 2])");
    assert_eq!(sage("(M) - [1,2]"), "M-vector([1, 2])");
    assert_eq!(
        sage("det([[1,2],[3,4]])"),
        "__localcas_det__(matrix(SR, [[1, 2], [3, 4]]))"
    );
    assert_eq!(
        sage("det([[1,2],[3,4]]) + 1"),
        "__localcas_det__(matrix(SR, [[1, 2], [3, 4]]))+1"
    );
    assert_eq!(
        sage("transpose([[1,2],[3,4]])"),
        "__localcas_transpose__(matrix(SR, [[1, 2], [3, 4]]))"
    );
    assert_eq!(
        sage("inverse([[1,2],[3,4]])"),
        "__localcas_inverse__(matrix(SR, [[1, 2], [3, 4]]))"
    );
    assert_eq!(
        sage("rank([[1,2],[3,4]])"),
        "__localcas_rank__(matrix(SR, [[1, 2], [3, 4]]))"
    );
    assert_eq!(
        sage("trace([[1,2],[3,4]])"),
        "__localcas_trace__(matrix(SR, [[1, 2], [3, 4]]))"
    );
    assert_eq!(
        sage("rref([[1,2],[3,4]])"),
        "__localcas_rref__(matrix(SR, [[1, 2], [3, 4]]))"
    );
    assert_eq!(
        sage("eigenvalues([[2,-1],[-1,2]])"),
        "__localcas_eigenvalues__(matrix(SR, [[2, -1], [-1, 2]]))"
    );
    assert_eq!(
        sage("eigenvectors([[2,-1],[-1,2]])"),
        "__localcas_eigenvectors__(matrix(SR, [[2, -1], [-1, 2]]))"
    );
    assert_eq!(
        sage("charpoly([[2,-1],[-1,2]])"),
        "__localcas_charpoly__(matrix(SR, [[2, -1], [-1, 2]]))"
    );
}

#[test]
fn sage_lowers_semicolon_matrix_literals_and_column_vectors() {
    assert_eq!(sage("[1;2;3]"), "matrix(SR, [[1], [2], [3]])");
    assert_eq!(sage("[1,2;3,4]"), "matrix(SR, [[1, 2], [3, 4]])");
    assert_eq!(
        sage("[1,0,0;0,1,0;0,0,1]"),
        "matrix(SR, [[1, 0, 0], [0, 1, 0], [0, 0, 1]])"
    );
    assert_eq!(
        sage("[1,0;0,1] * [x; y]"),
        "matrix(SR, [[1, 0], [0, 1]])*matrix(SR, [[x], [y]])"
    );
    assert_eq!(
        sage("det([1,2;3,4])"),
        "__localcas_det__(matrix(SR, [[1, 2], [3, 4]]))"
    );
    assert_eq!(
        sage("inverse([1,2;3,4])"),
        "__localcas_inverse__(matrix(SR, [[1, 2], [3, 4]]))"
    );
    assert_eq!(
        sage("transpose([1;2;3])"),
        "__localcas_transpose__(matrix(SR, [[1], [2], [3]]))"
    );
    assert_eq!(
        sage("eigenvalues([2,-1;-1,2])"),
        "__localcas_eigenvalues__(matrix(SR, [[2, -1], [-1, 2]]))"
    );
    assert_eq!(sage("[1; (5; 2)]"), "matrix(SR, [[1], [binomial(5, 2)]])");
    // Existing vector, nested matrix, and binomial lowering is unchanged.
    assert_eq!(sage("[1,2,3]"), "vector([1, 2, 3])");
    assert_eq!(sage("[[1,2],[3,4]]"), "matrix(SR, [[1, 2], [3, 4]])");
    assert_eq!(sage("(5; 2)"), "binomial(5, 2)");
}

#[test]
fn sage_lowers_solve_system_lists_and_preserves_existing_solve_forms() {
    assert_eq!(
        sage("solve([x+y=3, x-y=1], [x,y])"),
        "__localcas_solve_system__([x+y==3, x-y==1], vector([x, y]))"
    );
    assert_eq!(
        sage("solve([x+y=3, x-y=1])"),
        "__localcas_solve_system__([x+y==3, x-y==1])"
    );
    assert_eq!(
        sage("solve([x+y=phi, x-y=1], [x, y])"),
        "__localcas_solve_system__([x+y==phi, x-y==1], vector([x, y]))"
    );
    assert_eq!(sage("solve(x^2 = 4)"), "__localcas_solve_auto__(x**2==4)");
    assert_eq!(
        sage("solve(x^2 = 4, x)"),
        "__localcas_solve_one__(x**2==4, x)"
    );
    assert_eq!(
        sage("solve(x = 1, vars)"),
        "__localcas_solve_one__(x==1, vars)"
    );
}

#[test]
fn sage_lowers_top_level_equation_autosolve_shorthand() {
    assert_eq!(sage("x^2 == -1"), "__localcas_solve_auto__(x**2==-1)");
    assert_eq!(
        sage("  x^2 - 5x + 6 == 0  "),
        "__localcas_solve_auto__(x**2-5*x+6==0)"
    );
    // Explicit equation calls accept both `=` and `==`.
    assert_eq!(
        sage("solve(x^2 == -1, x)"),
        "__localcas_solve_one__(x**2==-1, x)"
    );
    assert_eq!(
        sage("solve([x+y == 3, x-y == 1], [x, y])"),
        "__localcas_solve_system__([x+y==3, x-y==1], vector([x, y]))"
    );
    assert_eq!(
        sage("nsolve(cos(x) == x, x=0.7)"),
        "__localcas_nsolve__(cos(x)==x, 'x', 0.7)"
    );
    assert_eq!(
        sage("find_root(x^2 == 4, x=0..3)"),
        "__localcas_find_root__(x**2==4, 'x', 0, 3)"
    );
}

#[test]
fn sage_lowers_imaginary_unit_and_complex_helpers() {
    assert_eq!(sage("i"), "I");
    assert_eq!(sage("I"), "I");
    assert_eq!(sage("2i"), "2*I");
    assert_eq!(sage("i theta"), "I*theta");
    assert_eq!(sage("i^2"), "I**2");
    assert_eq!(sage("(1 + 2i) * (3 - i)"), "(1+2*I)*(3-I)");
    assert_eq!(sage("abs(3 + 4i)"), "abs(3+4*I)");
    assert_eq!(sage("exp(i*pi)"), "exp(I*pi)");
    assert_eq!(sage("exp(i*theta)"), "exp(I*theta)");
    assert_eq!(sage("exp(i*φ)"), "exp(I*phi)");
    assert_eq!(sage("arg(i)"), "arg(I)");
    assert_eq!(sage("arg(x + I)"), "arg(x+I)");
    assert_eq!(sage("conjugate(3 + 4i)"), "conjugate(3+4*I)");
    assert_eq!(sage("conj(3 + 4i)"), "conjugate(3+4*I)");
    assert_eq!(sage("re(z + 1)"), "real_part(z+1)");
    assert_eq!(sage("real_part(3 + 4i)"), "real_part(3+4*I)");
    assert_eq!(sage("im(3 + 4i)"), "imag_part(3+4*I)");
    assert_eq!(sage("imag_part(x)"), "imag_part(x)");
    assert_eq!(sage("j^2"), "j**2");
    assert_eq!(sage("i(theta)"), "I*theta");
    assert_eq!(sage("I(2)"), "I*2");
    assert_eq!(sage("i(x+1)"), "I*(x+1)");
    assert_eq!(sage("exp(i(theta))"), "exp(I*theta)");
    assert_eq!(sage("exp(i(omega*t))"), "exp(I*omega*t)");
}

#[test]
fn sage_lowers_phasor_helpers_for_precedence() {
    assert_eq!(sage("polar(2, pi/3)"), "__localcas_polar__(2, pi/3)");
    assert_eq!(sage("polar(r, theta)"), "__localcas_polar__(r, theta)");
    assert_eq!(sage("rect(2, pi/3)"), "__localcas_rect__(2, pi/3)");
    assert_eq!(sage("rect(r, theta)"), "__localcas_rect__(r, theta)");
    assert_eq!(sage("polar(2, pi/3)^2"), "__localcas_polar__(2, pi/3)**2");
    assert_eq!(sage("rect(2, pi/3)^2"), "__localcas_rect__(2, pi/3)**2");
    assert_eq!(sage("1 / polar(2, pi/3)"), "1/__localcas_polar__(2, pi/3)");
    assert_eq!(sage("x / polar(2, pi/3)"), "x/__localcas_polar__(2, pi/3)");
    assert_eq!(sage("2 * rect(2, pi/3)"), "2*__localcas_rect__(2, pi/3)");
    assert_eq!(sage("-polar(2, pi/3)"), "-__localcas_polar__(2, pi/3)");
    assert_eq!(
        sage("polar(x + 1, theta)"),
        "__localcas_polar__(x+1, theta)"
    );
    assert_eq!(sage("polar(2, x + 1)"), "__localcas_polar__(2, x+1)");
    assert_eq!(sage("rect(x + 1, theta)"), "__localcas_rect__(x+1, theta)");
    assert_eq!(sage("polar(2, pi/3) + 1"), "__localcas_polar__(2, pi/3)+1");
    assert_eq!(sage("polar(2, pi/3) * x"), "__localcas_polar__(2, pi/3)*x");
    assert_eq!(sage("2 * polar(2, pi/3)"), "2*__localcas_polar__(2, pi/3)");
}

#[test]
fn sage_lowers_numerical_methods() {
    assert_eq!(
        sage("nint(sin(x), x=0..pi)"),
        "__localcas_nint__(sin(x), 'x', 0, pi)"
    );
    assert_eq!(
        sage("nint(exp(-x^2), x=-inf..inf)"),
        "__localcas_nint__(exp(-x**2), 'x', -oo, oo)"
    );
    assert_eq!(
        sage("nint(sin(θ), θ=0..π)"),
        "__localcas_nint__(sin(theta), 'theta', 0, pi)"
    );
    assert_eq!(sage("nint x^2 0..4"), "__localcas_nint__(x**2, 'x', 0, 4)");
    assert_eq!(
        sage("nint sin(x) 0..pi"),
        "__localcas_nint__(sin(x), 'x', 0, pi)"
    );
    assert_eq!(
        sage("nint sin(θ) 0..π"),
        "__localcas_nint__(sin(theta), 'theta', 0, pi)"
    );
    assert_eq!(
        sage("nint exp(-x^2) -inf..inf"),
        "__localcas_nint__(exp(-x**2), 'x', -oo, oo)"
    );
    assert_eq!(
        sage("nint(sin(φ), φ=0..pi)"),
        "__localcas_nint__(sin(phi), 'phi', 0, pi)"
    );
    assert_eq!(sage("nint(x, x=0..1)"), "__localcas_nint__(x, 'x', 0, 1)");
    assert_eq!(sage("nint(x, t=0..2)"), "__localcas_nint__(x, 't', 0, 2)");
    assert_eq!(
        sage("find_root(x^2 - 4, t=0..3)"),
        "__localcas_find_root__(x**2-4, 't', 0, 3)"
    );
    assert_eq!(
        sage("nint(sin(x), x=0..pi/2)"),
        "__localcas_nint__(sin(x), 'x', 0, pi/2)"
    );
    assert_eq!(
        sage("nint(sin(x), x=-pi/2..pi/2)"),
        "__localcas_nint__(sin(x), 'x', -pi/2, pi/2)"
    );
    assert_eq!(
        sage("find_root(cos(x) = x, x=0..1)"),
        "__localcas_find_root__(cos(x)==x, 'x', 0, 1)"
    );
    assert_eq!(
        sage("find_root(x^2 - 4, x=0..3)"),
        "__localcas_find_root__(x**2-4, 'x', 0, 3)"
    );
    assert_eq!(
        sage("find_root(x^2 = 4, x=0..3)"),
        "__localcas_find_root__(x**2==4, 'x', 0, 3)"
    );
    assert_eq!(
        sage("find_root(cos(θ) = θ, θ=0..1)"),
        "__localcas_find_root__(cos(theta)==theta, 'theta', 0, 1)"
    );
    assert_eq!(
        sage("nsolve(cos(x) = x, x=0.7)"),
        "__localcas_nsolve__(cos(x)==x, 'x', 0.7)"
    );
    assert_eq!(
        sage("nsolve(x^2 = 4, x=2)"),
        "__localcas_nsolve__(x**2==4, 'x', 2)"
    );
    assert_eq!(
        sage("nsolve(cos(θ) = θ, θ=0.7)"),
        "__localcas_nsolve__(cos(theta)==theta, 'theta', 0.7)"
    );
    assert_eq!(
        sage("nsolve(cos(φ) = φ, φ=0.7)"),
        "__localcas_nsolve__(cos(phi)==phi, 'phi', 0.7)"
    );
    assert_eq!(
        sage("1 + nint(sin(x), x=0..pi)"),
        "1+__localcas_nint__(sin(x), 'x', 0, pi)"
    );
    assert_eq!(
        sage("2 * nint(sin(x), x=0..pi)"),
        "2*__localcas_nint__(sin(x), 'x', 0, pi)"
    );
    assert_eq!(
        sage("nint(sin(x), x=0..pi)^2"),
        "__localcas_nint__(sin(x), 'x', 0, pi)**2"
    );
    assert_eq!(
        sage("nsolve(cos(x) = x, x=0.7) + 0"),
        "__localcas_nsolve__(cos(x)==x, 'x', 0.7)+0"
    );
    assert_eq!(
        sage("nint((int sin(x) dx), x=0..pi)"),
        "__localcas_nint__(integrate(sin(x), x), 'x', 0, pi)"
    );
    assert_eq!(
        sage("find_root(taylor(x^2 - 4), x=0..3)"),
        "__localcas_find_root__(__localcas_taylor_auto__(x**2-4), 'x', 0, 3)"
    );
}

#[test]
fn sage_lowers_ode_shorthand_and_explicit_forms() {
    for (input, expected) in [
        (
            "y' == k*y",
            "__localcas_ode__(__localcas_ode_y1__, k*__localcas_ode_y0__, 'y', 'x', 1, [])",
        ),
        (
            "y'(t) == -lambda*y(t)",
            "__localcas_ode__(__localcas_ode_y1__, -SR.symbol('lambda')*__localcas_ode_y0__, 'y', 't', 1, [])",
        ),
        (
            "y'' + omega^2 y == 0",
            "__localcas_ode__(__localcas_ode_y2__+omega**2*__localcas_ode_y0__, 0, 'y', 'x', 2, [])",
        ),
        (
            "y' == k*y, y(0) == 1",
            "__localcas_ode__(__localcas_ode_y1__, k*__localcas_ode_y0__, 'y', 'x', 1, [[0, 0, 1]])",
        ),
        (
            "y'' + omega^2 y == 0, y(0) == 1, y'(0) == 0",
            "__localcas_ode__(__localcas_ode_y2__+omega**2*__localcas_ode_y0__, 0, 'y', 'x', 2, [[0, 0, 1], [1, 0, 0]])",
        ),
        (
            "ode(y' = k*y, y, x)",
            "__localcas_ode__(__localcas_ode_y1__, k*__localcas_ode_y0__, 'y', 'x', 1, [])",
        ),
        (
            "ode(y' = k*y, y, x, y(0) = 1)",
            "__localcas_ode__(__localcas_ode_y1__, k*__localcas_ode_y0__, 'y', 'x', 1, [[0, 0, 1]])",
        ),
        (
            "ode(y' = k*y, y, t)",
            "__localcas_ode__(__localcas_ode_y1__, k*__localcas_ode_y0__, 'y', 't', 1, [])",
        ),
        (
            "y' == k*y, y(0) == y0",
            "__localcas_ode__(__localcas_ode_y1__, k*__localcas_ode_y0__, 'y', 'x', 1, [[0, 0, y0]])",
        ),
        (
            "y' == k*y, y(pi/2) == 1",
            "__localcas_ode__(__localcas_ode_y1__, k*__localcas_ode_y0__, 'y', 'x', 1, [[0, pi/2, 1]])",
        ),
        (
            "y' == phi y",
            "__localcas_ode__(__localcas_ode_y1__, phi*__localcas_ode_y0__, 'y', 'x', 1, [])",
        ),
        (
            "y'(τ) == -λ y(τ)",
            "__localcas_ode__(__localcas_ode_y1__, -SR.symbol('lambda')*__localcas_ode_y0__, 'y', 'tau', 1, [])",
        ),
    ] {
        assert_eq!(sage(input), expected, "{input}");
    }
}

#[test]
fn sage_lowers_pde_suffix_shorthand_and_keeps_context() {
    for (input, expected) in [
        (
            "u_t + c*u_x == 0",
            "__localcas_pde__(__localcas_pde_u_t__+c*__localcas_pde_u_x__, 0, 'u', ['x', 't'], 1)",
        ),
        (
            "u_t == a*u_x",
            "__localcas_pde__(__localcas_pde_u_t__, a*__localcas_pde_u_x__, 'u', ['x', 't'], 1)",
        ),
        (
            "u_x + u_y == 0",
            "__localcas_pde__(__localcas_pde_u_x__+__localcas_pde_u_y__, 0, 'u', ['x', 'y'], 1)",
        ),
        (
            "u_t == 0",
            "__localcas_pde__(__localcas_pde_u_t__, 0, 'u', ['x', 't'], 1)",
        ),
        (
            "u_t + u == 0",
            "__localcas_pde__(__localcas_pde_u_t__+__localcas_pde_u__, 0, 'u', ['x', 't'], 1)",
        ),
        (
            "u_t == alpha*u_xx",
            "__localcas_pde__(__localcas_pde_u_t__, alpha*__localcas_pde_u_xx__, 'u', ['x', 't'], 2)",
        ),
        (
            "u_tt == c^2*u_xx",
            "__localcas_pde__(__localcas_pde_u_tt__, c**2*__localcas_pde_u_xx__, 'u', ['x', 't'], 2)",
        ),
        (
            "u_xx + u_yy == 0",
            "__localcas_pde__(__localcas_pde_u_xx__+__localcas_pde_u_yy__, 0, 'u', ['x', 'y'], 2)",
        ),
        (
            "φ_t + α*φ_x == 0",
            "__localcas_pde__(__localcas_pde_phi_t__+alpha*__localcas_pde_phi_x__, 0, 'phi', ['x', 't'], 1)",
        ),
        (
            "u_t == λ*u_x",
            "__localcas_pde__(__localcas_pde_u_t__, SR.symbol('lambda')*__localcas_pde_u_x__, 'u', ['x', 't'], 1)",
        ),
        (
            "u_t == x",
            "__localcas_pde__(__localcas_pde_u_t__, x, 'u', ['x', 't'], 1)",
        ),
        (
            "λ_t == 0",
            "__localcas_pde__(__localcas_pde_lambda_t__, 0, 'lambda', ['x', 't'], 1)",
        ),
    ] {
        assert_eq!(sage(input), expected, "{input}");
    }

    // Outside PDE equations underscore identifiers lower unchanged.
    assert_eq!(sage("u_t + c*u_x"), "u_t+c*u_x");
    assert_eq!(
        sage("solve(u_t = 0, x)"),
        "__localcas_solve_one__(u_t==0, x)"
    );
}

#[test]
fn sage_lowers_transform_calls() {
    for (input, expected) in [
        ("laplace(1, t, s)", "__localcas_laplace__(1, 't', 's')"),
        (
            "laplace(exp(-a*t), t, s)",
            "__localcas_laplace__(exp(-a*t), 't', 's')",
        ),
        ("laplace(t^2, t, s)", "__localcas_laplace__(t**2, 't', 's')"),
        (
            "laplace(sin(omega*t), t, s)",
            "__localcas_laplace__(sin(omega*t), 't', 's')",
        ),
        (
            "inverse_laplace(1/(s + a), s, t)",
            "__localcas_inverse_laplace__(1/(s+a), 's', 't')",
        ),
        (
            "inverse_laplace(s/(s^2 + omega^2), s, t)",
            "__localcas_inverse_laplace__(s/(s**2+omega**2), 's', 't')",
        ),
        (
            "fourier(exp(-x^2), x, k)",
            "__localcas_fourier__(exp(-x**2), 'x', 'k')",
        ),
        (
            "inverse_fourier(sqrt(pi)*exp(-k^2/4), k, x)",
            "__localcas_inverse_fourier__(sqrt(pi)*exp(-k**2/4), 'k', 'x')",
        ),
        (
            "  laplace ( exp(-a*t) , t , s )  ",
            "__localcas_laplace__(exp(-a*t), 't', 's')",
        ),
        (
            "fourier(exp(-θ*x^2), x, ω)",
            "__localcas_fourier__(exp(-theta*x**2), 'x', 'omega')",
        ),
        (
            "inverse_fourier(exp(-σ^2/4), σ, κ)",
            "__localcas_inverse_fourier__(exp(-sigma**2/4), 'sigma', 'kappa')",
        ),
        (
            "1 + laplace(exp(-a*t), t, s)",
            "1+__localcas_laplace__(exp(-a*t), 't', 's')",
        ),
        (
            "2 * inverse_fourier(F, k, x)",
            "2*__localcas_inverse_fourier__(F, 'k', 'x')",
        ),
        (
            "inverse_laplace(laplace(exp(-a*t), t, s), s, t)",
            "__localcas_inverse_laplace__(__localcas_laplace__(exp(-a*t), 't', 's'), 's', 't')",
        ),
    ] {
        assert_eq!(sage(input), expected, "{input}");
    }
}

#[test]
fn sage_lowers_combinatorics_and_factorial_forms() {
    for (input, expected) in [
        ("binom(n,k)", "binomial(n, k)"),
        ("choose(n, k)", "binomial(n, k)"),
        ("(n;k)", "binomial(n, k)"),
        ("(5; 2 + 1)", "binomial(5, 2+1)"),
        ("binom(-1/2,k)", "binomial(-1/2, k)"),
        ("choose(n + 1, k - 1)", "binomial(n+1, k-1)"),
        ("factorial(n)", "factorial(n)"),
        ("n!", "factorial(n)"),
        ("n !", "factorial(n)"),
        ("(n+1)!", "factorial(n+1)"),
        ("(n + 1)!", "factorial(n+1)"),
        ("(-n)!", "factorial(-n)"),
        ("(n!)!", "factorial(factorial(n))"),
        ("n!^2", "factorial(n)**2"),
        ("2n!", "2*factorial(n)"),
        ("-n!", "-factorial(n)"),
        ("perm(5,2)", "falling_factorial(5, 2)"),
        ("arrangements(5,2)", "falling_factorial(5, 2)"),
        ("falling_factorial(5,2)", "falling_factorial(5, 2)"),
        ("rising_factorial(5,2)", "rising_factorial(5, 2)"),
        ("multinomial(3,1,2)", "__localcas_multinomial__(3, 1, 2)"),
        ("gamma(5)", "__localcas_gamma__(5)"),
        ("gamma(1/2)", "__localcas_gamma__(1/2)"),
        ("1 + 2*binom(5,2)", "1+2*binomial(5, 2)"),
        ("gamma*x", "gamma*x"),
    ] {
        assert_eq!(sage(input), expected, "{input}");
    }
    for (input, expected) in [("a = 5!", "factorial(5)"), ("a = (5; 2)", "binomial(5, 2)")] {
        let Calculation::Assignment { value, .. } = parse(input).unwrap() else {
            panic!("{input}: expected assignment");
        };
        assert_eq!(expr_to_sage(&value), expected, "{input}");
    }
}

#[test]
fn sage_lowers_statistics_and_statmech_helpers() {
    for (input, expected) in [
        (
            "mean([1, 2, 3, 4])",
            "__localcas_stats_mean__(vector([1, 2, 3, 4]))",
        ),
        (
            "variance([x, y])",
            "__localcas_stats_variance__(vector([x, y]))",
        ),
        (
            "stddev([φ, 1])",
            "__localcas_stats_stddev__(vector([phi, 1]))",
        ),
        ("boltzmann(E, T)", "__localcas_statmech_boltzmann__(E, T)"),
        (
            "fermi_dirac(0, 0, T)",
            "__localcas_statmech_fermi_dirac__(0, 0, T)",
        ),
        (
            "bose_einstein(ε, μ, τ)",
            "__localcas_statmech_bose_einstein__(epsilon, mu, tau)",
        ),
        (
            "maxwell_boltzmann(m, T, v)",
            "__localcas_statmech_maxwell_boltzmann__(m, T, v)",
        ),
        (
            "partition([[0, 1], [1, 3]], T)",
            "__localcas_statmech_partition__(matrix(SR, [[0, 1], [1, 3]]), T)",
        ),
        (
            "partition([[φ, 1]], τ)",
            "__localcas_statmech_partition__(matrix(SR, [[phi, 1]]), tau)",
        ),
        (
            "boltzmann(λ, λ)",
            "__localcas_statmech_boltzmann__(SR.symbol('lambda'), SR.symbol('lambda'))",
        ),
        (
            "mean([1, 2]) + boltzmann(E, T)",
            "__localcas_stats_mean__(vector([1, 2]))+__localcas_statmech_boltzmann__(E, T)",
        ),
        (
            "poisson(λ, k)",
            "__localcas_dist_poisson__(SR.symbol('lambda'), k)",
        ),
    ] {
        assert_eq!(sage(input), expected, "{input}");
    }
}

#[test]
fn sage_lowers_probability_distribution_helpers_and_preserves_binom() {
    for (input, expected) in [
        (
            "normal(0, sigma, x)",
            "__localcas_dist_normal__(0, sigma, x)",
        ),
        (
            "gaussian(0, sigma, x)",
            "__localcas_dist_normal__(0, sigma, x)",
        ),
        (
            "normal_cdf(0, 1, x)",
            "__localcas_dist_normal_cdf__(0, 1, x)",
        ),
        (
            "normal_mean(mu, sigma)",
            "__localcas_dist_normal_mean__(mu, sigma)",
        ),
        (
            "normal_variance(mu, sigma)",
            "__localcas_dist_normal_variance__(mu, sigma)",
        ),
        (
            "normal_stddev(mu, sigma)",
            "__localcas_dist_normal_stddev__(mu, sigma)",
        ),
        (
            "binomial(10, 1/2, 5)",
            "__localcas_dist_binomial__(10, 1/2, 5)",
        ),
        (
            "binomial_cdf(10, 1/2, 5)",
            "__localcas_dist_binomial_cdf__(10, 1/2, 5)",
        ),
        (
            "binomial_mean(n, p)",
            "__localcas_dist_binomial_mean__(n, p)",
        ),
        (
            "binomial_variance(n, p)",
            "__localcas_dist_binomial_variance__(n, p)",
        ),
        (
            "binomial_stddev(n, p)",
            "__localcas_dist_binomial_stddev__(n, p)",
        ),
        ("poisson(2, 3)", "__localcas_dist_poisson__(2, 3)"),
        (
            "poisson(lambda, k)",
            "__localcas_dist_poisson__(SR.symbol('lambda'), k)",
        ),
        (
            "poisson(λ, k)",
            "__localcas_dist_poisson__(SR.symbol('lambda'), k)",
        ),
        (
            "poisson_cdf(λ, k)",
            "__localcas_dist_poisson_cdf__(SR.symbol('lambda'), k)",
        ),
        (
            "poisson_mean(λ)",
            "__localcas_dist_poisson_mean__(SR.symbol('lambda'))",
        ),
        (
            "poisson_variance(lambda)",
            "__localcas_dist_poisson_variance__(SR.symbol('lambda'))",
        ),
        (
            "poisson_stddev(lambda)",
            "__localcas_dist_poisson_stddev__(SR.symbol('lambda'))",
        ),
        (
            "exponential(λ, x)",
            "__localcas_dist_exponential__(SR.symbol('lambda'), x)",
        ),
        (
            "exponential_cdf(lambda, x)",
            "__localcas_dist_exponential_cdf__(SR.symbol('lambda'), x)",
        ),
        (
            "exponential_mean(lambda)",
            "__localcas_dist_exponential_mean__(SR.symbol('lambda'))",
        ),
        (
            "exponential_variance(λ)",
            "__localcas_dist_exponential_variance__(SR.symbol('lambda'))",
        ),
        (
            "exponential_stddev(lambda)",
            "__localcas_dist_exponential_stddev__(SR.symbol('lambda'))",
        ),
        ("uniform(a, b, x)", "__localcas_dist_uniform__(a, b, x)"),
        (
            "uniform_cdf(a, b, x)",
            "__localcas_dist_uniform_cdf__(a, b, x)",
        ),
        ("uniform_mean(a, b)", "__localcas_dist_uniform_mean__(a, b)"),
        (
            "uniform_variance(a, b)",
            "__localcas_dist_uniform_variance__(a, b)",
        ),
        (
            "uniform_stddev(a, b)",
            "__localcas_dist_uniform_stddev__(a, b)",
        ),
        ("geometric(p, k)", "__localcas_dist_geometric__(p, k)"),
        (
            "geometric_cdf(p, k)",
            "__localcas_dist_geometric_cdf__(p, k)",
        ),
        ("geometric_mean(p)", "__localcas_dist_geometric_mean__(p)"),
        (
            "geometric_variance(p)",
            "__localcas_dist_geometric_variance__(p)",
        ),
        (
            "geometric_stddev(p)",
            "__localcas_dist_geometric_stddev__(p)",
        ),
        (
            "normal(0, 1, x) + binomial(10, 1/2, 5)",
            "__localcas_dist_normal__(0, 1, x)+__localcas_dist_binomial__(10, 1/2, 5)",
        ),
        ("binom(n, k)", "binomial(n, k)"),
        ("choose(n, k)", "binomial(n, k)"),
    ] {
        assert_eq!(sage(input), expected, "{input}");
    }
}

#[test]
fn sage_lowers_builtin_symbolic_constants_and_infinity() {
    for (input, expected) in [
        ("pi", "pi"),
        ("e", "e"),
        ("golden_ratio", "golden_ratio"),
        ("euler_gamma", "euler_gamma"),
        ("catalan", "catalan"),
        ("log2", "log2"),
        ("khinchin", "khinchin"),
        ("glaisher", "glaisher"),
        ("twinprime", "twinprime"),
        ("mertens", "mertens"),
        ("inf", "oo"),
        ("∞", "oo"),
        ("oo", "oo"),
        ("infinity", "oo"),
        ("-infinity", "-oo"),
        ("approx(golden_ratio, 12)", "N(golden_ratio, digits=12)"),
        ("d/dx (golden_ratio x)", "diff(golden_ratio*x, x)"),
        ("int euler_gamma dx", "integrate(euler_gamma, x)"),
        ("lim x->catalan x", "limit(x, x=catalan)"),
        ("phi", "phi"),
        ("gamma", "gamma"),
        ("GoldenRatio", "GoldenRatio"),
        ("NaN", "NaN"),
    ] {
        assert_eq!(sage(input), expected, "{input}");
    }
}

#[test]
fn sage_lowers_physical_constants_to_worker_helper() {
    for (input, expected) in [
        ("#c", "__localcas_physical_constant__('c')"),
        ("#m_e", "__localcas_physical_constant__('m_e')"),
        ("#k_B", "__localcas_physical_constant__('k_B')"),
        ("#Planck", "__localcas_physical_constant__('Planck')"),
        (
            "#hbar * #c",
            "__localcas_physical_constant__('hbar')*__localcas_physical_constant__('c')",
        ),
        ("2 #hbar", "2*__localcas_physical_constant__('hbar')"),
        ("#c^2", "__localcas_physical_constant__('c')**2"),
        (
            "#e / #m_e",
            "__localcas_physical_constant__('e')/__localcas_physical_constant__('m_e')",
        ),
        ("-#c", "-__localcas_physical_constant__('c')"),
        (
            "approx(#c, 12)",
            "N(__localcas_physical_constant__('c'), digits=12)",
        ),
        (
            "#220_lattice_spacing_of_silicon",
            "__localcas_physical_constant__('220_lattice_spacing_of_silicon')",
        ),
    ] {
        assert_eq!(sage(input), expected, "{input}");
    }

    let direct = Expr::PhysicalConstant {
        name: "epsilon_0".into(),
        span: Span::new(0, 10),
    };
    assert_eq!(
        expr_to_sage(&direct),
        "__localcas_physical_constant__('epsilon_0')"
    );
}

#[test]
fn sage_lowering_physical_constant_drift_guard_includes_new_targets() {
    use crate::mathlang::names::is_reserved_constant_name;
    for target in [
        "golden_ratio",
        "euler_gamma",
        "catalan",
        "log2",
        "khinchin",
        "glaisher",
        "twinprime",
        "mertens",
        "infinity",
        "__localcas_physical_constant__",
        "__localcas_quantity__",
        "__localcas_unit__",
        "__localcas_convert__",
        "unit",
    ] {
        assert!(is_reserved_constant_name(target), "{target}");
    }
}

#[test]
fn sage_lowers_nested_plot_vector_items_as_flat_series() {
    let span = Span::new(0, 1);
    let inner = Expr::Vector {
        items: vec![
            Expr::Ident {
                name: "x".into(),
                span,
            },
            Expr::Number {
                value: "2".into(),
                span,
            },
        ],
        span,
    };
    let plot = Expr::Plot {
        expr: Box::new(Expr::Vector {
            items: vec![
                inner,
                Expr::Ident {
                    name: "x".into(),
                    span,
                },
            ],
            span,
        }),
        var: "x".into(),
        lower: None,
        upper: None,
        span,
    };
    assert_eq!(
        expr_to_sage(&plot),
        r#"plot([x, 2, x], (x, -5, 5), legend_label=["x", "2", "x"])"#
    );
}
