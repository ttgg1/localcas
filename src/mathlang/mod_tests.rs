use super::*;
use crate::mathlang::diagnostics::Span;

fn code(s: &str) -> CompiledCalculation {
    compile(s).unwrap()
}

#[test]
fn sage_lowering_acceptance_examples() {
    assert_eq!(
        code("int x^2 sin(x) dx").sage_code,
        "integrate(x**2*sin(x), x)"
    );
    assert_eq!(
        code("int 0..pi x^2 sin(x) dx").sage_code,
        "integrate(x**2*sin(x), (x, 0, pi))"
    );
    assert_eq!(
        code("int 1/(1+x^2) dx, x=-inf..inf").sage_code,
        "integrate(1/(1+x**2), (x, -oo, oo))"
    );
    assert_eq!(code("d/dx (x^3 e^x)").sage_code, "diff(x**3*e**x, x)");
    assert_eq!(code("lim x->0 sin(x)/x").sage_code, "limit(sin(x)/x, x=0)");
    assert_eq!(
        code("sum 1/n^2, n=1..inf").sage_code,
        "sum(1/n**2, n, 1, oo)"
    );
    assert_eq!(code("prod n, n=1..5").sage_code, "product(n, n, 1, 5)");
    assert_eq!(
        code("solve(x^2 - 5x + 6 = 0, x)").sage_code,
        "__localcas_solve_one__(x**2-5*x+6==0, x)"
    );
    assert_eq!(code("approx(pi, 10)").sage_code, "N(pi, digits=10)");
    assert_eq!(code("ln(x)").sage_code, "log(x)");
    assert_eq!(code("asin(x)").sage_code, "arcsin(x)");
}

#[test]
fn plot_assignment_and_raw_shapes() {
    let p = code("plot(sin(x), x=-5..5)");
    assert_eq!(
        (p.sage_code.as_str(), p.kind),
        (
            r#"plot(sin(x), (x, -5, 5), legend_label="sin(x)")"#,
            CalculationKind::Plot
        )
    );
    assert_eq!(
        code("plot(sin(x))").sage_code,
        r#"plot(sin(x), (x, -5, 5), legend_label="sin(x)")"#
    );

    let prefix = code("plot x^2 0 2");
    assert_eq!(prefix.input, "plot x^2 0 2");
    assert_eq!(
        prefix.sage_code,
        r#"plot(x**2, (x, 0, 2), legend_label="x^2")"#
    );
    assert_eq!(
        prefix.sage_display,
        r#"plot(x**2, (x, 0, 2), legend_label="x^2")"#
    );
    assert_eq!(
        prefix.latex.as_deref(),
        Some(r"\operatorname{plot}\left(x^{2},\ x = 0 \ldots 2\right)")
    );
    assert_eq!(prefix.kind, CalculationKind::Plot);
    let prefix_range = code("plot x^2 0..2");
    assert_eq!(
        prefix_range.sage_code,
        r#"plot(x**2, (x, 0, 2), legend_label="x^2")"#
    );
    assert_eq!(prefix_range.kind, CalculationKind::Plot);
    let inferred = code("plot sin(t)^2 -pi pi");
    assert_eq!(
        inferred.sage_code,
        r#"plot(sin(t)**2, (t, -pi, pi), legend_label="sin(t)^2")"#
    );
    assert_eq!(inferred.kind, CalculationKind::Plot);
    assert!(compile("plot x*y 0 2").unwrap_err()[0]
        .hint
        .as_deref()
        .unwrap_or("")
        .contains("plot(expr, x=lower..upper)"));
    let a = code("a = 5");
    assert_eq!(
        (
            a.sage_code.as_str(),
            a.sage_display.as_str(),
            a.kind.clone()
        ),
        (
            "5",
            "a = 5",
            CalculationKind::Assignment { name: "a".into() }
        )
    );
    let r = code("sage: factor(x^2 - 1)");
    assert_eq!(
        (
            r.sage_code.as_str(),
            r.sage_display.as_str(),
            r.latex,
            r.kind
        ),
        (
            "factor(x^2 - 1)",
            "factor(x^2 - 1)",
            None,
            CalculationKind::RawSage
        )
    );
}

#[test]
fn compile_diagnostics_for_bad_input() {
    assert!(!compile("").unwrap_err().is_empty());
    assert!(!compile("   ").unwrap_err().is_empty());
    assert!(compile("sage:   ").unwrap_err()[0]
        .message
        .contains("Sage code"));
    let err = compile("x^2 = 4").unwrap_err();
    assert!(err[0].hint.as_deref().unwrap_or("").contains("solve"));
}

#[test]
fn compile_keeps_latex_kinds_and_trims_input() {
    let e = code("  sin(x)  ");
    assert_eq!(e.input, "sin(x)");
    assert_eq!(e.latex.as_deref(), Some(r"\sin\left(x\right)"));
    assert_eq!(e.sage_code, e.sage_display);
    assert_eq!(e.kind, CalculationKind::Expression);

    let a = code("a = v_0 + 1");
    assert_eq!(a.input, "a = v_0 + 1");
    assert_eq!(a.latex.as_deref(), Some("a = v_{0} + 1"));
    assert_eq!(a.sage_code, "v_0+1");
    assert_eq!(a.sage_display, "a = v_0+1");
    assert_eq!(a.kind, CalculationKind::Assignment { name: "a".into() });

    let p = code("plot(sin(x))");
    assert_eq!(
        p.latex.as_deref(),
        Some(r"\operatorname{plot}\left(\sin\left(x\right)\right)")
    );
    assert_eq!(p.kind, CalculationKind::Plot);
}

#[test]
fn compiles_semicolon_matrix_literals_for_preview_and_copy_sage() {
    let column = code("[1;2;3]");
    assert_eq!(column.input, "[1;2;3]");
    assert_eq!(column.sage_code, "matrix(SR, [[1], [2], [3]])");
    assert_eq!(column.sage_display, "matrix(SR, [[1], [2], [3]])");
    assert_eq!(
        column.latex.as_deref(),
        Some(r"\begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix}")
    );
    assert_eq!(column.kind, CalculationKind::Expression);

    let product = code("[1,0;0,1] * [x; y]");
    assert_eq!(
        product.sage_code,
        "matrix(SR, [[1, 0], [0, 1]])*matrix(SR, [[x], [y]])"
    );
    assert_eq!(product.sage_display, product.sage_code);
    assert_eq!(
        product.latex.as_deref(),
        Some(
            r"\begin{pmatrix} 1 & 0 \\ 0 & 1 \end{pmatrix} \cdot \begin{pmatrix} x \\ y \end{pmatrix}"
        )
    );

    let identity = code("[1,0,0;0,1,0;0,0,1]");
    assert_eq!(
        identity.sage_code,
        "matrix(SR, [[1, 0, 0], [0, 1, 0], [0, 0, 1]])"
    );
    assert_eq!(
        identity.latex.as_deref(),
        Some(r"\begin{pmatrix} 1 & 0 & 0 \\ 0 & 1 & 0 \\ 0 & 0 & 1 \end{pmatrix}")
    );

    let err = compile("[1,2;3]").unwrap_err();
    assert_eq!(err[0].span, Span::new(5, 6));
    assert!(err[0].message.contains("matrix row 2"));
    assert!(err[0].message.contains("same length"));
}

#[test]
fn compiles_symbolic_constants() {
    let c = code("phi = const");
    assert_eq!(c.input, "phi = const");
    assert_eq!(c.sage_code, "var('phi')");
    assert_eq!(c.sage_display, "phi = var('phi')");
    assert_eq!(c.latex.as_deref(), Some(r"\phi = \mathrm{const}"));
    assert_eq!(c.kind, CalculationKind::Constant { name: "phi".into() });

    let trimmed = code("  θ = const  ");
    assert_eq!(trimmed.input, "θ = const");
    assert_eq!(trimmed.sage_code, "var('theta')");
    assert_eq!(trimmed.sage_display, "theta = var('theta')");
    assert_eq!(trimmed.latex.as_deref(), Some(r"\theta = \mathrm{const}"));
    assert_eq!(
        trimmed.kind,
        CalculationKind::Constant {
            name: "theta".into()
        }
    );
}

#[test]
fn reserved_constant_declarations_do_not_compile() {
    for input in [
        "var = const",
        "N = const",
        "diff = const",
        "integrate = const",
        "limit = const",
        "product = const",
        "oo = const",
        "pi = const",
        "sin = const",
        "int = const",
        "taylor = const",
        "vector = const",
        "dot = const",
        "cross = const",
        "norm = const",
        "grad = const",
        "div = const",
        "curl = const",
        "laplacian = const",
        "__builtins__ = const",
        "__localcas_solve_auto__ = const",
        "__localcas_taylor_auto__ = const",
        "__localcas_dot__ = const",
        "__localcas_cross__ = const",
        "__localcas_norm__ = const",
        "__localcas_grad__ = const",
        "__localcas_div__ = const",
        "__localcas_curl__ = const",
        "__localcas_laplacian__ = const",
        "matrix = const",
        "SR = const",
        "det = const",
        "transpose = const",
        "inverse = const",
        "rank = const",
        "trace = const",
        "rref = const",
        "eigenvalues = const",
        "eigenvectors = const",
        "charpoly = const",
        "__localcas_det__ = const",
        "__localcas_transpose__ = const",
        "__localcas_inverse__ = const",
        "__localcas_rank__ = const",
        "__localcas_trace__ = const",
        "__localcas_rref__ = const",
        "__localcas_eigenvalues__ = const",
        "__localcas_eigenvectors__ = const",
        "__localcas_charpoly__ = const",
        "__localcas_solve_system__ = const",
        "nint = const",
        "find_root = const",
        "nsolve = const",
        "__localcas_nint__ = const",
        "__localcas_find_root__ = const",
        "__localcas_nsolve__ = const",
        "ode = const",
        "__localcas_ode__ = const",
        "__localcas_ode_y0__ = const",
        "__localcas_ode_y1__ = const",
        "__localcas_ode_y2__ = const",
        "pde = const",
        "__localcas_pde__ = const",
        "laplace = const",
        "inverse_laplace = const",
        "fourier = const",
        "inverse_fourier = const",
        "__localcas_laplace__ = const",
        "__localcas_inverse_laplace__ = const",
        "__localcas_fourier__ = const",
        "__localcas_inverse_fourier__ = const",
        "golden_ratio = const",
        "euler_gamma = const",
        "catalan = const",
        "log2 = const",
        "khinchin = const",
        "glaisher = const",
        "twinprime = const",
        "mertens = const",
        "infinity = const",
        "__localcas_physical_constant__ = const",
        "unit = const",
        "unit = 5",
        "__localcas_quantity__ = const",
        "__localcas_unit__ = const",
        "__localcas_convert__ = const",
    ] {
        let err = compile(input).unwrap_err();
        assert!(!err.is_empty(), "{input} should not compile");
        assert!(
            err[0].message.contains("built-in or reserved"),
            "{input}: {:?}",
            err[0].message
        );
    }
    assert!(compile("phi = const").is_ok());
}

#[test]
fn compiles_unit_quantities_conversions_and_latex_previews() {
    let q = code("5 m");
    assert_eq!(q.sage_code, "__localcas_quantity__(5, 'm')");
    assert_eq!(q.sage_display, "__localcas_quantity__(5, 'm')");
    assert_eq!(q.latex.as_deref(), Some(r"5\,\mathrm{m}"));
    assert_eq!(q.kind, CalculationKind::Expression);

    let c = code("5 m to ft");
    assert_eq!(
        c.sage_code,
        "__localcas_convert__(__localcas_quantity__(5, 'm'), 'ft')"
    );
    assert_eq!(c.latex.as_deref(), Some(r"5\,\mathrm{m} \to \mathrm{ft}"));

    let a = code("d = 5 m to ft");
    assert_eq!(
        a.sage_code,
        "__localcas_convert__(__localcas_quantity__(5, 'm'), 'ft')"
    );
    assert_eq!(
        a.sage_display,
        "d = __localcas_convert__(__localcas_quantity__(5, 'm'), 'ft')"
    );
    assert_eq!(
        a.latex.as_deref(),
        Some(r"d = 5\,\mathrm{m} \to \mathrm{ft}")
    );
    assert_eq!(a.kind, CalculationKind::Assignment { name: "d".into() });

    let u = code("phi * unit(m)");
    assert_eq!(u.sage_code, "phi*__localcas_unit__('m')");
    assert_eq!(u.latex.as_deref(), Some(r"\phi \cdot \mathrm{m}"));

    let m = code("#hbar * #c to eV nm");
    assert_eq!(
        m.sage_code,
        "__localcas_convert__(__localcas_physical_constant__('hbar')*__localcas_physical_constant__('c'), 'eV nm')"
    );
    assert_eq!(
        m.latex.as_deref(),
        Some(r"\hbar \cdot c \to \mathrm{eV}\,\mathrm{nm}")
    );

    // `to` remains an ordinary variable name outside conversion context.
    let to_var = code("to = 5");
    assert_eq!(to_var.sage_code, "5");
    assert_eq!(
        to_var.kind,
        CalculationKind::Assignment { name: "to".into() }
    );
    assert_eq!(code("to + 1").sage_code, "to+1");
    assert_eq!(code("to(2)").sage_code, "to(2)");
    assert_eq!(code("to = const").sage_code, "var('to')");

    // Collision rule: explicit `*` keeps `m` a variable.
    assert_eq!(code("5*m").sage_code, "5*m");
    assert_eq!(code("5*m").latex.as_deref(), Some(r"5 \cdot m"));
}

#[test]
fn calculation_kind_serde_roundtrip() {
    let kinds = [
        CalculationKind::Expression,
        CalculationKind::Assignment { name: "a".into() },
        CalculationKind::Constant { name: "phi".into() },
        CalculationKind::Plot,
        CalculationKind::RawSage,
    ];
    for kind in kinds {
        let json = serde_json::to_string(&kind).unwrap();
        let roundtrip: CalculationKind = serde_json::from_str(&json).unwrap();
        assert_eq!(roundtrip, kind);
    }
}

#[test]
fn compiles_taylor_and_cross_command_interactions() {
    let t = code("taylor(sin(x))");
    assert_eq!(t.input, "taylor(sin(x))");
    assert_eq!(
        t.latex.as_deref(),
        Some(r"\operatorname{taylor}\left(\sin\left(x\right)\right)")
    );
    assert_eq!(t.sage_code, "__localcas_taylor_auto__(sin(x))");
    assert_eq!(t.sage_display, t.sage_code);
    assert_eq!(t.kind, CalculationKind::Expression);

    let t = code("  taylor(ln(x), x=1)  ");
    assert_eq!(t.input, "taylor(ln(x), x=1)");
    assert_eq!(
        t.latex.as_deref(),
        Some(r"\operatorname{taylor}\left(\ln\left(x\right),\ x = 1\right)")
    );
    assert_eq!(t.sage_code, "(log(x)).taylor(x, 1, 3)");
    assert_eq!(t.kind, CalculationKind::Expression);

    let a = code("a = taylor(sin(x))");
    assert_eq!(a.sage_code, "__localcas_taylor_auto__(sin(x))");
    assert_eq!(a.sage_display, "a = __localcas_taylor_auto__(sin(x))");
    assert_eq!(a.kind, CalculationKind::Assignment { name: "a".into() });

    let s = code("solve(taylor(sin(x)) = 0, x)");
    assert_eq!(
        s.sage_code,
        "__localcas_solve_one__(__localcas_taylor_auto__(sin(x))==0, x)"
    );
    assert_eq!(s.kind, CalculationKind::Expression);

    let p = code("plot(taylor(sin(x)))");
    assert_eq!(
        p.sage_code,
        r#"plot(__localcas_taylor_auto__(sin(x)), (x, -5, 5), legend_label="taylor(sin(x))")"#
    );
    assert_eq!(p.kind, CalculationKind::Plot);

    let i = code("int taylor(x, x=0, 2) dx");
    assert_eq!(i.sage_code, "integrate((x).taylor(x, 0, 2), x)");
}

#[test]
fn compiles_vectors_and_vector_calculus() {
    let v = code("[1,2,3]");
    assert_eq!(
        v.latex.as_deref(),
        Some(r"\begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix}")
    );
    assert_eq!(v.sage_code, "vector([1, 2, 3])");
    assert_eq!(v.sage_display, v.sage_code);
    assert_eq!(v.kind, CalculationKind::Expression);

    let a = code("v = [x, y, z]");
    assert_eq!(a.sage_code, "vector([x, y, z])");
    assert_eq!(a.sage_display, "v = vector([x, y, z])");
    assert_eq!(
        a.latex.as_deref(),
        Some(r"v = \begin{pmatrix} x \\ y \\ z \end{pmatrix}")
    );
    assert_eq!(a.kind, CalculationKind::Assignment { name: "v".into() });

    let dot = code("[1,2,3]*[x,y,z]");
    assert_eq!(dot.sage_code, "vector([1, 2, 3])*vector([x, y, z])");
    let cross = code("[x,y,z] x [1,2,3]");
    assert_eq!(
        cross.sage_code,
        "__localcas_cross__(vector([x, y, z]), vector([1, 2, 3]))"
    );
    let g = code("grad(x^2*y + z^3, [x,y,z])");
    assert_eq!(
        g.sage_code,
        "__localcas_grad__(x**2*y+z**3, vector([x, y, z]))"
    );
    assert_eq!(
        g.latex.as_deref(),
        Some(
            r"\operatorname{grad}\left(x^{2} \cdot y + z^{3},\ \begin{pmatrix} x \\ y \\ z \end{pmatrix}\right)"
        )
    );
}

#[test]
fn compiles_matrices_and_linear_systems() {
    let m = code("[[1,2],[3,4]]");
    assert_eq!(
        m.latex.as_deref(),
        Some(r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}")
    );
    assert_eq!(m.sage_code, "matrix(SR, [[1, 2], [3, 4]])");
    assert_eq!(m.sage_display, m.sage_code);
    assert_eq!(m.kind, CalculationKind::Expression);

    let d = code("det([[1,2],[3,4]])");
    assert_eq!(
        d.sage_code,
        "__localcas_det__(matrix(SR, [[1, 2], [3, 4]]))"
    );

    let fit = code("M = [[x, y], [1, phi]]");
    assert_eq!(
        fit.latex.as_deref(),
        Some(r"M = \begin{pmatrix} x & y \\ 1 & \phi \end{pmatrix}")
    );
    assert_eq!(fit.sage_code, "matrix(SR, [[x, y], [1, phi]])");
    assert_eq!(fit.sage_display, "M = matrix(SR, [[x, y], [1, phi]])");
    assert_eq!(fit.kind, CalculationKind::Assignment { name: "M".into() });

    let sys = code("solve([x+y=3, x-y=1], [x,y])");
    assert_eq!(
        sys.latex.as_deref(),
        Some(
            r"\operatorname{solve}\left(\left[x + y = 3,\ x - y = 1\right],\ \begin{pmatrix} x \\ y \end{pmatrix}\right)"
        )
    );
    assert_eq!(
        sys.sage_code,
        "__localcas_solve_system__([x+y==3, x-y==1], vector([x, y]))"
    );
    assert_eq!(sys.kind, CalculationKind::Expression);
}

#[test]
fn compiles_top_level_equation_autosolve_shorthand() {
    let c = code("  x^2 - 5x + 6 == 0  ");
    assert_eq!(c.input, "x^2 - 5x + 6 == 0");
    assert_eq!(
        c.latex.as_deref(),
        Some(r"\operatorname{solve}\left(x^{2} - 5 x + 6 = 0\right)")
    );
    assert_eq!(c.sage_code, "__localcas_solve_auto__(x**2-5*x+6==0)");
    assert_eq!(c.sage_display, c.sage_code);
    assert_eq!(c.kind, CalculationKind::Expression);

    let negative = code("x^2 == -1");
    assert_eq!(negative.input, "x^2 == -1");
    assert_eq!(negative.sage_code, "__localcas_solve_auto__(x**2==-1)");
    assert_eq!(
        negative.latex.as_deref(),
        Some(r"\operatorname{solve}\left(x^{2} = -1\right)")
    );

    // Single `=` remains assignment and `name = const` remains a declaration.
    assert_eq!(
        code("a = 5").kind,
        CalculationKind::Assignment { name: "a".into() }
    );
    assert_eq!(
        code("a = const").kind,
        CalculationKind::Constant { name: "a".into() }
    );
}

#[test]
fn compiles_complex_numbers_and_phasors() {
    let c = code("  (1 + 2i) * (3 - i)  ");
    assert_eq!(c.input, "(1 + 2i) * (3 - i)");
    assert_eq!(
        c.latex.as_deref(),
        Some(r"\left(1 + 2\mathrm{i}\right) \cdot \left(3 - \mathrm{i}\right)")
    );
    assert_eq!(c.sage_code, "(1+2*I)*(3-I)");
    assert_eq!(c.sage_display, c.sage_code);
    assert_eq!(c.kind, CalculationKind::Expression);

    for (input, sage_code) in [
        ("abs(3 + 4i)", "abs(3+4*I)"),
        ("exp(i*pi)", "exp(I*pi)"),
        ("arg(i)", "arg(I)"),
        ("conjugate(3 + 4i)", "conjugate(3+4*I)"),
        ("conj(3 + 4i)", "conjugate(3+4*I)"),
        ("re(3 + 4i)", "real_part(3+4*I)"),
        ("im(3 + 4i)", "imag_part(3+4*I)"),
        ("polar(2, pi/3)", "__localcas_polar__(2, pi/3)"),
        ("rect(2, pi/3)", "__localcas_rect__(2, pi/3)"),
    ] {
        let compiled = code(input);
        assert_eq!(compiled.sage_code, sage_code, "{input}");
        assert!(compiled.latex.is_some(), "{input}");
    }

    for input in [
        "i = 5",
        "I = 5",
        "i = const",
        "I = const",
        "polar(2)",
        "polar([1,2], pi/3)",
        "rect(2, [1,2])",
    ] {
        let err = compile(input).unwrap_err();
        assert!(!err.is_empty(), "{input}");
        assert!(err[0].span.end > err[0].span.start, "{input}");
    }
    for input in ["i = const", "I = const"] {
        assert!(
            compile(input).unwrap_err()[0]
                .message
                .contains("imaginary unit"),
            "{input}"
        );
    }
    assert!(matches!(
        compile("j = 5").unwrap().kind,
        CalculationKind::Assignment { ref name } if name == "j"
    ));
    assert!(matches!(
        compile("j = const").unwrap().kind,
        CalculationKind::Constant { ref name } if name == "j"
    ));
    assert!(matches!(
        compile("sage: var('i')").unwrap().kind,
        CalculationKind::RawSage
    ));
}

#[test]
fn complex_helpers_keep_symbolic_constants_symbolic() {
    let phi = code("phi = const");
    assert_eq!(phi.sage_code, "var('phi')");
    assert_eq!(phi.latex.as_deref(), Some(r"\phi = \mathrm{const}"));
    assert_eq!(code("exp(i*phi)").sage_code, "exp(I*phi)");
    assert_eq!(
        code("polar(2, phi)").sage_code,
        "__localcas_polar__(2, phi)"
    );
    assert_eq!(
        code("rect(phi, theta)").sage_code,
        "__localcas_rect__(phi, theta)"
    );
    assert_eq!(code("conjugate(phi + i)").sage_code, "conjugate(phi+I)");
    assert_eq!(
        code("d/dx (exp(i*phi*x))").sage_code,
        "diff(exp(I*phi*x), x)"
    );
}

#[test]
fn compiles_numerical_methods() {
    let nint = code("nint(sin(x), x=0..pi)");
    assert_eq!(nint.input, "nint(sin(x), x=0..pi)");
    assert_eq!(
        nint.latex.as_deref(),
        Some(r"\operatorname{nint}\left(\sin\left(x\right),\ x = 0 \ldots \pi\right)")
    );
    assert_eq!(nint.sage_code, "__localcas_nint__(sin(x), 'x', 0, pi)");
    assert_eq!(nint.sage_display, nint.sage_code);
    assert_eq!(nint.kind, CalculationKind::Expression);

    let gauss = code("nint(exp(-x^2), x=-inf..inf)");
    assert_eq!(
        gauss.sage_code,
        "__localcas_nint__(exp(-x**2), 'x', -oo, oo)"
    );
    assert_eq!(gauss.kind, CalculationKind::Expression);

    let equation_root = code("find_root(x^2 = 4, x=0..3)");
    assert_eq!(
        equation_root.latex.as_deref(),
        Some(r"\operatorname{find\_root}\left(x^{2} = 4,\ x = 0 \ldots 3\right)")
    );
    assert_eq!(
        equation_root.sage_code,
        "__localcas_find_root__(x**2==4, 'x', 0, 3)"
    );
    assert_eq!(equation_root.kind, CalculationKind::Expression);

    let expression_root = code("find_root(x^2 - 4, x=0..3)");
    assert_eq!(
        expression_root.sage_code,
        "__localcas_find_root__(x**2-4, 'x', 0, 3)"
    );

    let nsolve = code("nsolve(cos(x) = x, x=0.7)");
    assert_eq!(nsolve.input, "nsolve(cos(x) = x, x=0.7)");
    assert_eq!(
        nsolve.latex.as_deref(),
        Some(r"\operatorname{nsolve}\left(\cos\left(x\right) = x,\ x = 0.7\right)")
    );
    assert_eq!(nsolve.sage_code, "__localcas_nsolve__(cos(x)==x, 'x', 0.7)");
    assert_eq!(nsolve.kind, CalculationKind::Expression);

    let prefix = code("nint x^2 0..4");
    assert_eq!(prefix.input, "nint x^2 0..4");
    assert_eq!(
        prefix.latex.as_deref(),
        Some(r"\operatorname{nint}\left(x^{2},\ x = 0 \ldots 4\right)")
    );
    assert_eq!(prefix.sage_code, "__localcas_nint__(x**2, 'x', 0, 4)");
    assert_eq!(prefix.sage_display, prefix.sage_code);
    assert_eq!(prefix.kind, CalculationKind::Expression);

    let prefix_sin = code("nint sin(x) 0..pi");
    assert_eq!(
        prefix_sin.sage_code,
        "__localcas_nint__(sin(x), 'x', 0, pi)"
    );

    let assigned = code("r = nint(sin(x), x=0..pi)");
    assert_eq!(assigned.sage_code, "__localcas_nint__(sin(x), 'x', 0, pi)");
    assert_eq!(
        assigned.sage_display,
        "r = __localcas_nint__(sin(x), 'x', 0, pi)"
    );
    assert_eq!(
        assigned.kind,
        CalculationKind::Assignment { name: "r".into() }
    );
}

#[test]
fn integration_steps_input_detects_bare_integrals_and_wraps_them() {
    for (input, expected_wrapped, expected_sage) in [
        (
            "int x^2 dx",
            "steps(int x^2 dx)",
            "__localcas_integration_steps__(x**2, 'x', None, None)",
        ),
        (
            "int x^2 sin(x) dx, x=0..pi",
            "steps(int x^2 sin(x) dx, x=0..pi)",
            "__localcas_integration_steps__(x**2*sin(x), 'x', 0, pi)",
        ),
        (
            "int 0..pi x^2 sin(x) dx",
            "steps(int 0..pi x^2 sin(x) dx)",
            "__localcas_integration_steps__(x**2*sin(x), 'x', 0, pi)",
        ),
        (
            "int 1/(1+x^2) dx, x=-inf..inf",
            "steps(int 1/(1+x^2) dx, x=-inf..inf)",
            "__localcas_integration_steps__(1/(1+x**2), 'x', -oo, oo)",
        ),
        (
            "int θ^2 dθ",
            "steps(int θ^2 dθ)",
            "__localcas_integration_steps__(theta**2, 'theta', None, None)",
        ),
        (
            "int(x^2) dx",
            "steps(int(x^2) dx)",
            "__localcas_integration_steps__(x**2, 'x', None, None)",
        ),
        (
            "  int 0..1 x^2 dx  ",
            "steps(int 0..1 x^2 dx)",
            "__localcas_integration_steps__(x**2, 'x', 0, 1)",
        ),
    ] {
        let wrapped = integration_steps_input(input)
            .unwrap_or_else(|| panic!("expected integral helper match for {input:?}"));
        assert_eq!(wrapped, expected_wrapped, "{input:?}");
        let compiled = compile(&wrapped).unwrap_or_else(|diags| {
            panic!("wrapped input {wrapped:?} failed to compile: {diags:?}")
        });
        assert_eq!(compiled.sage_code, expected_sage, "{input:?}");
    }

    for input in [
        "",
        "   ",
        "steps(int x^2 dx)",
        "  steps(int 0..1 x^2 dx)  ",
        "a = int x^2 dx",
        "sin(x)",
        "x^2",
        "int x^2 dx + 1",
        "2 * int x^2 dx",
        "int x^2",
        "int x^2 dx, y=0..1",
        "sage: integrate(x^2, x)",
        "#c",
    ] {
        assert_eq!(
            integration_steps_input(input),
            None,
            "expected no integration steps wrapper for {input:?}"
        );
    }
}

#[test]
fn compiles_integration_steps_walkthrough() {
    let indefinite = code("steps(int x^2 dx)");
    assert_eq!(indefinite.input, "steps(int x^2 dx)");
    assert_eq!(
        indefinite.latex.as_deref(),
        Some(r"\operatorname{steps}\left(\int x^{2}\,dx\right)")
    );
    assert_eq!(
        indefinite.sage_code,
        "__localcas_integration_steps__(x**2, 'x', None, None)"
    );
    assert_eq!(indefinite.sage_display, indefinite.sage_code);
    assert_eq!(indefinite.kind, CalculationKind::Expression);

    let definite = code("steps(int 0..1 x^2 dx)");
    assert_eq!(
        definite.latex.as_deref(),
        Some(r"\operatorname{steps}\left(\int_{0}^{1} x^{2}\,dx\right)")
    );
    assert_eq!(
        definite.sage_code,
        "__localcas_integration_steps__(x**2, 'x', 0, 1)"
    );
    assert_eq!(definite.kind, CalculationKind::Expression);

    let comma = code("steps(int sin(x) dx, x=0..pi)");
    assert_eq!(
        comma.sage_code,
        "__localcas_integration_steps__(sin(x), 'x', 0, pi)"
    );

    let assigned = code("s = steps(int x^2 dx)");
    assert_eq!(
        assigned.sage_code,
        "__localcas_integration_steps__(x**2, 'x', None, None)"
    );
    assert_eq!(
        assigned.sage_display,
        "s = __localcas_integration_steps__(x**2, 'x', None, None)"
    );
    assert_eq!(
        assigned.latex.as_deref(),
        Some(r"s = \operatorname{steps}\left(\int x^{2}\,dx\right)")
    );
    assert_eq!(
        assigned.kind,
        CalculationKind::Assignment { name: "s".into() }
    );
}

#[test]
fn compiles_ode_shorthand_and_explicit_forms() {
    let decay = code("y' == k*y");
    assert_eq!(decay.input, "y' == k*y");
    assert_eq!(decay.latex.as_deref(), Some(r"y' = k \cdot y"));
    assert_eq!(
        decay.sage_code,
        "__localcas_ode__(__localcas_ode_y1__, k*__localcas_ode_y0__, 'y', 'x', 1, [])"
    );
    assert_eq!(decay.sage_display, decay.sage_code);
    assert_eq!(decay.kind, CalculationKind::Expression);

    let explicit = code("ode(y' = k*y, y, x)");
    assert_eq!(explicit.input, "ode(y' = k*y, y, x)");
    assert_eq!(explicit.sage_code, decay.sage_code);
    assert_eq!(explicit.kind, CalculationKind::Expression);

    let harmonic = code("y'' + omega^2 y == 0, y(0) == 1, y'(0) == 0");
    assert_eq!(
        harmonic.latex.as_deref(),
        Some(r"y'' + \omega^{2} y = 0,\ y\left(0\right) = 1,\ y'\left(0\right) = 0")
    );
    assert_eq!(
        harmonic.sage_code,
        "__localcas_ode__(__localcas_ode_y2__+omega**2*__localcas_ode_y0__, 0, 'y', 'x', 2, [[0, 0, 1], [1, 0, 0]])"
    );

    let assigned = code("a = ode(y' = k*y, y, x)");
    assert_eq!(
        assigned.sage_code,
        "__localcas_ode__(__localcas_ode_y1__, k*__localcas_ode_y0__, 'y', 'x', 1, [])"
    );
    assert_eq!(assigned.sage_display, format!("a = {}", assigned.sage_code));
    assert_eq!(assigned.latex.as_deref(), Some(r"a = y' = k \cdot y"));
    assert_eq!(
        assigned.kind,
        CalculationKind::Assignment { name: "a".into() }
    );
}

#[test]
fn compiles_pde_suffix_shorthand_and_keeps_context() {
    let transport = code("u_t + c*u_x == 0");
    assert_eq!(transport.input, "u_t + c*u_x == 0");
    assert_eq!(
        transport.latex.as_deref(),
        Some(r"\frac{\partial u}{\partial t} + c \cdot \frac{\partial u}{\partial x} = 0")
    );
    assert_eq!(
        transport.sage_code,
        "__localcas_pde__(__localcas_pde_u_t__+c*__localcas_pde_u_x__, 0, 'u', ['x', 't'], 1)"
    );
    assert_eq!(transport.sage_display, transport.sage_code);
    assert_eq!(transport.kind, CalculationKind::Expression);

    for (input, latex, sage_code) in [
        (
            "u_t == a*u_x",
            r"\frac{\partial u}{\partial t} = a \cdot \frac{\partial u}{\partial x}",
            "__localcas_pde__(__localcas_pde_u_t__, a*__localcas_pde_u_x__, 'u', ['x', 't'], 1)",
        ),
        (
            "u_x + u_y == 0",
            r"\frac{\partial u}{\partial x} + \frac{\partial u}{\partial y} = 0",
            "__localcas_pde__(__localcas_pde_u_x__+__localcas_pde_u_y__, 0, 'u', ['x', 'y'], 1)",
        ),
        (
            "u_t == 0",
            r"\frac{\partial u}{\partial t} = 0",
            "__localcas_pde__(__localcas_pde_u_t__, 0, 'u', ['x', 't'], 1)",
        ),
        (
            "u_t == alpha*u_xx",
            r"\frac{\partial u}{\partial t} = \alpha \cdot \frac{\partial^{2} u}{\partial x^{2}}",
            "__localcas_pde__(__localcas_pde_u_t__, alpha*__localcas_pde_u_xx__, 'u', ['x', 't'], 2)",
        ),
    ] {
        let compiled = code(input);
        assert_eq!(compiled.input, input);
        assert_eq!(compiled.latex.as_deref(), Some(latex), "{input}");
        assert_eq!(compiled.sage_code, sage_code, "{input}");
        assert_eq!(compiled.sage_display, sage_code, "{input}");
        assert_eq!(compiled.kind, CalculationKind::Expression, "{input}");
    }

    let assigned = code("u_t = 5");
    assert_eq!(assigned.sage_code, "5");
    assert_eq!(assigned.sage_display, "u_t = 5");
    assert_eq!(assigned.latex.as_deref(), Some(r"u_{t} = 5"));
    assert_eq!(
        assigned.kind,
        CalculationKind::Assignment { name: "u_t".into() }
    );

    let ordinary = code("a = u_t + u_x");
    assert_eq!(ordinary.sage_code, "u_t+u_x");
    assert_eq!(ordinary.sage_display, "a = u_t+u_x");
    assert_eq!(ordinary.latex.as_deref(), Some(r"a = u_{t} + u_{x}"));
    assert_eq!(
        ordinary.kind,
        CalculationKind::Assignment { name: "a".into() }
    );

    let solve = code("solve(u_t = 0, x)");
    assert_eq!(solve.sage_code, "__localcas_solve_one__(u_t==0, x)");
    let raw = code("sage: u_t == 0");
    assert_eq!(raw.sage_code, "u_t == 0");
    assert_eq!(raw.latex, None);
    assert_eq!(raw.kind, CalculationKind::RawSage);
}

#[test]
fn compiles_transforms_with_latex_lowering_and_kind() {
    for (input, latex, sage_code) in [
        (
            "laplace(1, t, s)",
            r"\mathcal{L}_{t \to s}\left\{1\right\}",
            "__localcas_laplace__(1, 't', 's')",
        ),
        (
            "laplace(exp(-a*t), t, s)",
            r"\mathcal{L}_{t \to s}\left\{\exp\left(-a \cdot t\right)\right\}",
            "__localcas_laplace__(exp(-a*t), 't', 's')",
        ),
        (
            "inverse_laplace(1/(s + a), s, t)",
            r"\mathcal{L}^{-1}_{s \to t}\left\{\frac{1}{s + a}\right\}",
            "__localcas_inverse_laplace__(1/(s+a), 's', 't')",
        ),
        (
            "fourier(exp(-x^2), x, k)",
            r"\widehat{\exp\left(-x^{2}\right)}_{x \to k}",
            "__localcas_fourier__(exp(-x**2), 'x', 'k')",
        ),
        (
            "inverse_fourier(sqrt(pi)*exp(-k^2/4), k, x)",
            r"\widehat{\sqrt{\pi} \cdot \exp\left(\frac{-k^{2}}{4}\right)}^{-1}_{k \to x}",
            "__localcas_inverse_fourier__(sqrt(pi)*exp(-k**2/4), 'k', 'x')",
        ),
    ] {
        let compiled = code(input);
        assert_eq!(compiled.input, input);
        assert_eq!(compiled.latex.as_deref(), Some(latex), "{input}");
        assert_eq!(compiled.sage_code, sage_code, "{input}");
        assert_eq!(compiled.sage_display, sage_code, "{input}");
        assert_eq!(compiled.kind, CalculationKind::Expression, "{input}");
    }

    let assigned = code("F = laplace(exp(-a*t), t, s)");
    assert_eq!(
        assigned.sage_code,
        "__localcas_laplace__(exp(-a*t), 't', 's')"
    );
    assert_eq!(
        assigned.sage_display,
        "F = __localcas_laplace__(exp(-a*t), 't', 's')"
    );
    assert_eq!(
        assigned.latex.as_deref(),
        Some(r"F = \mathcal{L}_{t \to s}\left\{\exp\left(-a \cdot t\right)\right\}")
    );
    assert_eq!(
        assigned.kind,
        CalculationKind::Assignment { name: "F".into() }
    );

    let combined = code("1 + laplace(exp(-a*t), t, s)");
    assert_eq!(
        combined.sage_code,
        "1+__localcas_laplace__(exp(-a*t), 't', 's')"
    );
    assert_eq!(
        combined.latex.as_deref(),
        Some(r"1 + \mathcal{L}_{t \to s}\left\{\exp\left(-a \cdot t\right)\right\}")
    );

    let greek = code("fourier(exp(-θ*x^2), x, ω)");
    assert_eq!(
        greek.sage_code,
        "__localcas_fourier__(exp(-theta*x**2), 'x', 'omega')"
    );
    assert_eq!(
        greek.latex.as_deref(),
        Some(r"\widehat{\exp\left(-\theta \cdot x^{2}\right)}_{x \to \omega}")
    );

    let raw = code("sage: laplace(exp(-a*t), t, s)");
    assert_eq!(raw.sage_code, "laplace(exp(-a*t), t, s)");
    assert_eq!(raw.latex, None);
    assert_eq!(raw.kind, CalculationKind::RawSage);

    for bad in [
        "laplace(1, t)",
        "laplace(t, t, t)",
        "laplace(x, sin, s)",
        "laplace(t*s, t, s)",
        "laplace(x = 1, t, s)",
        "laplace([1, 2], t, s)",
        "laplace([[1, 2], [3, 4]], t, s)",
    ] {
        let err = compile(bad).unwrap_err();
        assert_eq!(err.len(), 1, "{bad}: {err:?}");
        assert!(err[0].span.end > err[0].span.start, "{bad}");
    }
}

#[test]
fn compiles_combinatorics_acceptance_examples() {
    for (input, latex, sage_code) in [
        ("binom(5, 2)", r"\binom{5}{2}", "binomial(5, 2)"),
        ("choose(5, 2)", r"\binom{5}{2}", "binomial(5, 2)"),
        ("(5; 2)", r"\binom{5}{2}", "binomial(5, 2)"),
        ("binom(n, k)", r"\binom{n}{k}", "binomial(n, k)"),
        (
            "binom(-1/2, k)",
            r"\binom{-\frac{1}{2}}{k}",
            "binomial(-1/2, k)",
        ),
        ("n!", "n!", "factorial(n)"),
        ("5!", "5!", "factorial(5)"),
        ("factorial(5)", "5!", "factorial(5)"),
        ("(n + 1)!", r"\left(n + 1\right)!", "factorial(n+1)"),
        ("n!^2", r"n!^{2}", "factorial(n)**2"),
        ("(n!)!", r"\left(n!\right)!", "factorial(factorial(n))"),
        (
            "multinomial(3, 1, 2)",
            r"\operatorname{multinomial}\left(3,\ 1,\ 2\right)",
            "__localcas_multinomial__(3, 1, 2)",
        ),
        (
            "gamma(5)",
            r"\operatorname{gamma}\left(5\right)",
            "__localcas_gamma__(5)",
        ),
        (
            "gamma(1/2)",
            r"\operatorname{gamma}\left(\frac{1}{2}\right)",
            "__localcas_gamma__(1/2)",
        ),
        (
            "perm(5, 2)",
            r"\operatorname{perm}\left(5,\ 2\right)",
            "falling_factorial(5, 2)",
        ),
        (
            "arrangements(5, 2)",
            r"\operatorname{arrangements}\left(5,\ 2\right)",
            "falling_factorial(5, 2)",
        ),
        (
            "falling_factorial(5, 2)",
            r"\operatorname{falling_factorial}\left(5,\ 2\right)",
            "falling_factorial(5, 2)",
        ),
        (
            "rising_factorial(5, 2)",
            r"\operatorname{rising_factorial}\left(5,\ 2\right)",
            "rising_factorial(5, 2)",
        ),
        (
            "1 + 2*binom(5, 2)",
            r"1 + 2 \cdot \binom{5}{2}",
            "1+2*binomial(5, 2)",
        ),
    ] {
        let compiled = code(input);
        assert_eq!(compiled.input, input);
        assert_eq!(compiled.latex.as_deref(), Some(latex), "{input}");
        assert_eq!(compiled.sage_code, sage_code, "{input}");
        assert_eq!(compiled.sage_display, sage_code, "{input}");
        assert_eq!(compiled.kind, CalculationKind::Expression, "{input}");
    }

    let assigned = code("a = 5!");
    assert_eq!(assigned.latex.as_deref(), Some("a = 5!"));
    assert_eq!(assigned.sage_code, "factorial(5)");
    assert_eq!(assigned.sage_display, "a = factorial(5)");
    assert_eq!(
        assigned.kind,
        CalculationKind::Assignment { name: "a".into() }
    );

    let greek = code("γ = 2");
    assert_eq!(greek.input, "γ = 2");
    assert_eq!(greek.latex.as_deref(), Some(r"\gamma = 2"));
    assert_eq!(greek.sage_code, "2");
    assert_eq!(greek.sage_display, "gamma = 2");
    assert_eq!(
        greek.kind,
        CalculationKind::Assignment {
            name: "gamma".into()
        }
    );
    let gamma_mul = code("gamma*x");
    assert_eq!(gamma_mul.latex.as_deref(), Some(r"\gamma \cdot x"));
    assert_eq!(gamma_mul.sage_code, "gamma*x");

    for bad in [
        "!x",
        "!",
        "n!!",
        "[1,2]!",
        "[[1,2],[3,4]]!",
        "(;2)",
        "(1;)",
        "(1;2;3)",
        "(1,2;3)",
        "1;2",
        "(1;2",
        "binom(5)",
        "binom(5, 2, 1)",
        "factorial(1, 2)",
        "multinomial(5)",
        "perm(5)",
        "arrangements(5)",
        "falling_factorial(5)",
        "rising_factorial(5)",
        "gamma(1, 2)",
        "binom([1, 2], 2)",
        "factorial([1, 2])",
    ] {
        let err = compile(bad).unwrap_err();
        assert_eq!(err.len(), 1, "{bad}: {err:?}");
        assert!(err[0].span.end > err[0].span.start, "{bad}");
    }
}

#[test]
fn compiles_builtin_and_physical_constant_expressions() {
    for (input, latex, sage_code) in [
        ("golden_ratio", r"\phi", "golden_ratio"),
        ("euler_gamma", r"\gamma_E", "euler_gamma"),
        ("catalan", "G", "catalan"),
        ("log2", r"\log(2)", "log2"),
        ("khinchin", r"K_0", "khinchin"),
        ("glaisher", "A", "glaisher"),
        ("twinprime", r"C_2", "twinprime"),
        ("mertens", r"B_1", "mertens"),
        ("infinity", r"\infty", "oo"),
        ("-infinity", r"-\infty", "-oo"),
        (
            "approx(golden_ratio, 12)",
            r"\operatorname{approx}\left(\phi,\ 12\right)",
            "N(golden_ratio, digits=12)",
        ),
        ("#c", "c", "__localcas_physical_constant__('c')"),
        (
            "#hbar * #c",
            r"\hbar \cdot c",
            "__localcas_physical_constant__('hbar')*__localcas_physical_constant__('c')",
        ),
        (
            "#e / #m_e",
            r"\frac{e}{m_{e}}",
            "__localcas_physical_constant__('e')/__localcas_physical_constant__('m_e')",
        ),
        (
            "2 #hbar",
            r"2 \hbar",
            "2*__localcas_physical_constant__('hbar')",
        ),
        ("#c^2", r"c^{2}", "__localcas_physical_constant__('c')**2"),
        ("#k_B", "k_{B}", "__localcas_physical_constant__('k_B')"),
        (
            "#epsilon_0",
            r"\epsilon_{0}",
            "__localcas_physical_constant__('epsilon_0')",
        ),
    ] {
        let compiled = code(input);
        assert_eq!(compiled.latex.as_deref(), Some(latex), "{input}");
        assert_eq!(compiled.sage_code, sage_code, "{input}");
        assert_eq!(compiled.sage_display, sage_code, "{input}");
        assert_eq!(compiled.kind, CalculationKind::Expression, "{input}");
    }

    // `phi = const` continues to coexist with built-in `golden_ratio`.
    let phi = code("phi = const");
    assert_eq!(phi.latex.as_deref(), Some(r"\phi = \mathrm{const}"));
    assert_eq!(phi.sage_code, "var('phi')");
    let combined = code("phi + golden_ratio");
    assert_eq!(combined.sage_code, "phi+golden_ratio");
    assert_eq!(combined.latex.as_deref(), Some(r"\phi + \phi"));
    assert_eq!(code("phi = golden_ratio").sage_code, "golden_ratio");
    assert_eq!(code("gamma = 2").sage_code, "2");
}

#[test]
fn rejects_physical_constant_targets_and_reserved_constants_at_compile() {
    for (input, needles) in [
        (
            "golden_ratio = 5",
            &["built-in or reserved", "assignment"][..],
        ),
        (
            "golden_ratio = const",
            &["built-in or reserved", "constant"][..],
        ),
        ("infinity = 5", &["built-in or reserved", "assignment"][..]),
        ("#c = 5", &["#c", "assignment target"][..]),
        ("#c = const", &["#c", "declared as a constant"][..]),
        ("# c", &["#", "no whitespace"][..]),
        ("#foo", &["#foo", "unknown physical constant"][..]),
        ("#i", &["#i", "bare `i`"][..]),
    ] {
        let err = compile(input).unwrap_err();
        assert_eq!(err.len(), 1, "{input}: {err:?}");
        for needle in needles {
            assert!(
                err[0].message.contains(needle),
                "{input}: expected {needle:?} in {:?}",
                err[0].message
            );
        }
    }
    assert!(compile("phi = const").is_ok());
    assert!(compile("gamma = const").is_ok());
    assert!(compile("phi = 2").is_ok());
    let raw = compile("sage: #c").unwrap();
    assert_eq!(raw.kind, CalculationKind::RawSage);
    assert_eq!(raw.sage_code, "#c");
    assert_eq!(raw.latex, None);
}
