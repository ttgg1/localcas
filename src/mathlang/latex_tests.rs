use super::*;
use crate::mathlang::parser::parse;

fn tex(s: &str) -> String {
    calculation_to_latex(&parse(s).unwrap()).unwrap()
}

#[test]
fn latex_acceptance_examples() {
    assert_eq!(
        tex("int x^2 sin(x) dx"),
        r"\int x^{2} \sin\left(x\right)\,dx"
    );
    assert_eq!(
        tex("int x^2 sin(x) dx, x=0..pi"),
        r"\int_{0}^{\pi} x^{2} \sin\left(x\right)\,dx"
    );
    assert_eq!(
        tex("d/dx (x^3 e^x)"),
        r"\frac{d}{dx}\left(x^{3} e^{x}\right)"
    );
    assert_eq!(
        tex("lim x->0 sin(x)/x"),
        r"\lim_{x \to 0} \frac{\sin\left(x\right)}{x}"
    );
    assert_eq!(
        tex("sum 1/n^2, n=1..inf"),
        r"\sum_{n=1}^{\infty} \frac{1}{n^{2}}"
    );
    assert_eq!(
        tex("solve(x^2 - 5x + 6 = 0, x)"),
        r"\operatorname{solve}\left(x^{2} - 5 x + 6 = 0,\ x\right)"
    );
    assert_eq!(
        tex("x^2 == -1"),
        r"\operatorname{solve}\left(x^{2} = -1\right)"
    );
    assert_eq!(
        tex("x^2 - 5x + 6 == 0"),
        r"\operatorname{solve}\left(x^{2} - 5 x + 6 = 0\right)"
    );
    assert_eq!(tex("a = 5"), "a = 5");
    assert_eq!(
        tex("plot(sin(x), x=-5..5)"),
        r"\operatorname{plot}\left(\sin\left(x\right),\ x = -5 \ldots 5\right)"
    );
    assert_eq!(
        tex("plot x^2 0 2"),
        r"\operatorname{plot}\left(x^{2},\ x = 0 \ldots 2\right)"
    );
    assert_eq!(
        tex("plot x^2 0..2"),
        r"\operatorname{plot}\left(x^{2},\ x = 0 \ldots 2\right)"
    );
    assert_eq!(
        tex("plot sin(t)^2 -pi pi"),
        r"\operatorname{plot}\left(\sin\left(t\right)^{2},\ t = -\pi \ldots \pi\right)"
    );
    assert_eq!(
        calculation_to_latex(&parse("sage: factor(x^2 - 1)").unwrap()),
        None
    );
}

#[test]
fn latex_renders_integration_steps_previews() {
    assert_eq!(
        tex("steps(int x^2 dx)"),
        r"\operatorname{steps}\left(\int x^{2}\,dx\right)"
    );
    assert_eq!(
        tex("steps(int 0..1 x^2 dx)"),
        r"\operatorname{steps}\left(\int_{0}^{1} x^{2}\,dx\right)"
    );
    assert_eq!(
        tex("steps(int x^2 dx, x=0..pi)"),
        r"\operatorname{steps}\left(\int_{0}^{\pi} x^{2}\,dx\right)"
    );
    assert_eq!(
        tex("steps(int θ dθ)"),
        r"\operatorname{steps}\left(\int \theta\,d\theta\right)"
    );
}

#[test]
fn latex_symbols_functions_and_precedence() {
    assert_eq!(tex("2 * x"), r"2 \cdot x");
    assert_eq!(tex("2x"), "2 x");
    assert_eq!(tex("x/(x+1)"), r"\frac{x}{x + 1}");
    assert_eq!(tex("(x+1)(x-1)"), r"\left(x + 1\right) \left(x - 1\right)");
    assert_eq!(
        tex("ln(pi) + sqrt(v_0)"),
        r"\ln\left(\pi\right) + \sqrt{v_{0}}"
    );
}

#[test]
fn latex_calculus_and_greek() {
    assert_eq!(
        tex("int 0..pi x^2 sin(x) dx"),
        r"\int_{0}^{\pi} x^{2} \sin\left(x\right)\,dx"
    );
    assert_eq!(
        tex("d/dθ sin(θ)"),
        r"\frac{d}{d\theta}\left(\sin\left(\theta\right)\right)"
    );
    assert_eq!(tex("lim x->-inf 1/x"), r"\lim_{x \to -\infty} \frac{1}{x}");
    assert_eq!(
        tex("prod 1/n^2, n=1..inf"),
        r"\prod_{n=1}^{\infty} \frac{1}{n^{2}}"
    );
    assert_eq!(
        tex("sum 1/n^2, n=1..10"),
        r"\sum_{n=1}^{10} \frac{1}{n^{2}}"
    );
}

#[test]
fn latex_compiles_constants() {
    assert_eq!(tex("phi = const"), r"\phi = \mathrm{const}");
    assert_eq!(tex("θ = const"), r"\theta = \mathrm{const}");
    assert_eq!(tex("phi_1 = const"), r"\phi_{1} = \mathrm{const}");
    assert!(calculation_to_latex(&parse("sage: factor(x^2 - 1)").unwrap()).is_none());
}

#[test]
fn latex_renders_statistics_and_statmech_previews() {
    assert_eq!(
        tex("mean([1, 2, 3, 4])"),
        r"\operatorname{mean}\left(\begin{pmatrix} 1 \\ 2 \\ 3 \\ 4 \end{pmatrix}\right)"
    );
    assert_eq!(
        tex("variance([x, y])"),
        r"\operatorname{variance}\left(\begin{pmatrix} x \\ y \end{pmatrix}\right)"
    );
    assert_eq!(
        tex("stddev([φ, 1])"),
        r"\operatorname{stddev}\left(\begin{pmatrix} \phi \\ 1 \end{pmatrix}\right)"
    );
    assert_eq!(
        tex("boltzmann(E, T)"),
        r"\operatorname{boltzmann}\left(E,\ T\right)"
    );
    assert_eq!(
        tex("fermi_dirac(0, 0, T)"),
        r"\operatorname{fermi_dirac}\left(0,\ 0,\ T\right)"
    );
    assert_eq!(
        tex("bose_einstein(ε, μ, τ)"),
        r"\operatorname{bose_einstein}\left(\epsilon,\ \mu,\ \tau\right)"
    );
    assert_eq!(
        tex("maxwell_boltzmann(m, T, v)"),
        r"\operatorname{maxwell_boltzmann}\left(m,\ T,\ v\right)"
    );
    assert_eq!(
        tex("partition([[0, 1], [1, 3]], T)"),
        r"\operatorname{partition}\left(\begin{pmatrix} 0 & 1 \\ 1 & 3 \end{pmatrix},\ T\right)"
    );
}

#[test]
fn latex_misc_functions_and_precedence() {
    assert_eq!(tex("abs(x - 1)"), r"\left|x - 1\right|");
    assert_eq!(tex("asin(x)"), r"\arcsin\left(x\right)");
    assert_eq!(tex("arcsin(x)"), r"\arcsin\left(x\right)");
    assert_eq!(tex("log(x)"), r"\log\left(x\right)");
    assert_eq!(tex("exp(x)"), r"\exp\left(x\right)");
    assert_eq!(tex("sqrt(x + 1)"), r"\sqrt{x + 1}");
    assert_eq!(tex("f(x, y)"), r"\operatorname{f}\left(x,\ y\right)");
    assert_eq!(tex("-(x + 1)"), r"-\left(x + 1\right)");
    assert_eq!(tex("(x + 1)^2"), r"\left(x + 1\right)^{2}");
    assert_eq!(tex("(1/x)^2"), r"\left(\frac{1}{x}\right)^{2}");
    assert_eq!(tex("1 - (2 - 3)"), r"1 - \left(2 - 3\right)");
    assert_eq!(
        tex("plot(cos(x))"),
        r"\operatorname{plot}\left(\cos\left(x\right)\right)"
    );
    assert_eq!(tex("v_0 + θ_1"), r"v_{0} + \theta_{1}");
    assert_eq!(
        tex("solve(x = 2, x)"),
        r"\operatorname{solve}\left(x = 2,\ x\right)"
    );
    assert_eq!(tex("a = v_0 + 1"), r"a = v_{0} + 1");
}

#[test]
fn latex_renders_taylor_previews() {
    assert_eq!(
        tex("taylor(sin(x))"),
        r"\operatorname{taylor}\left(\sin\left(x\right)\right)"
    );
    assert_eq!(
        tex("taylor(ln(x), x=1)"),
        r"\operatorname{taylor}\left(\ln\left(x\right),\ x = 1\right)"
    );
    assert_eq!(
        tex("taylor(exp(x), x=0, 5)"),
        r"\operatorname{taylor}\left(\exp\left(x\right),\ x = 0,\ 5\right)"
    );
    assert_eq!(
        tex("taylor(sin(phi*x), x=0, 3)"),
        r"\operatorname{taylor}\left(\sin\left(\phi \cdot x\right),\ x = 0,\ 3\right)"
    );
    assert_eq!(
        tex("taylor(sin(θ), θ=0, 2)"),
        r"\operatorname{taylor}\left(\sin\left(\theta\right),\ \theta = 0,\ 2\right)"
    );
    assert_eq!(
        tex("taylor(ln(x), x=pi/2)"),
        r"\operatorname{taylor}\left(\ln\left(x\right),\ x = \frac{\pi}{2}\right)"
    );
    assert_eq!(
        tex("taylor(sin(x)) + 1"),
        r"\operatorname{taylor}\left(\sin\left(x\right)\right) + 1"
    );
    assert_eq!(
        tex("2*taylor(exp(x), x=0, 2)"),
        r"2 \cdot \operatorname{taylor}\left(\exp\left(x\right),\ x = 0,\ 2\right)"
    );
    assert_eq!(
        tex("taylor(sin(x))^2"),
        r"\operatorname{taylor}\left(\sin\left(x\right)\right)^{2}"
    );
}

#[test]
fn latex_renders_vectors_and_vector_shortcuts() {
    assert_eq!(tex("[1,2,3]"), r"\begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix}");
    assert_eq!(
        tex("[x, y, z]"),
        r"\begin{pmatrix} x \\ y \\ z \end{pmatrix}"
    );
    assert_eq!(
        tex("[phi, 0, 1]"),
        r"\begin{pmatrix} \phi \\ 0 \\ 1 \end{pmatrix}"
    );
    assert_eq!(tex("[θ, 1]"), r"\begin{pmatrix} \theta \\ 1 \end{pmatrix}");
    assert_eq!(
        tex("[x+1, 2x, sin(x)]"),
        r"\begin{pmatrix} x + 1 \\ 2 x \\ \sin\left(x\right) \end{pmatrix}"
    );
    assert_eq!(
        tex("[1,2,3]*[x,y,z]"),
        r"\begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix} \cdot \begin{pmatrix} x \\ y \\ z \end{pmatrix}"
    );
    assert_eq!(
        tex("[1,2,3] x [x,y,z]"),
        r"\begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix} \times \begin{pmatrix} x \\ y \\ z \end{pmatrix}"
    );
    assert_eq!(
        tex("[1,2,3] × [1,2,3]"),
        r"\begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix} \times \begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix}"
    );
    assert_eq!(
        tex("2*[1,2,3]"),
        r"2 \cdot \begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix}"
    );
    assert_eq!(
        tex("[x,y,z] x [1,2,3] + [1,0,0]"),
        r"\begin{pmatrix} x \\ y \\ z \end{pmatrix} \times \begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix} + \begin{pmatrix} 1 \\ 0 \\ 0 \end{pmatrix}"
    );
}

#[test]
fn latex_renders_vector_calculus_calls() {
    assert_eq!(
        tex("dot([1,2,3], [x,y,z])"),
        r"\operatorname{dot}\left(\begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix},\ \begin{pmatrix} x \\ y \\ z \end{pmatrix}\right)"
    );
    assert_eq!(
        tex("cross([x,y,z], [1,2,3])"),
        r"\operatorname{cross}\left(\begin{pmatrix} x \\ y \\ z \end{pmatrix},\ \begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix}\right)"
    );
    assert_eq!(
        tex("norm([1,2,3])"),
        r"\operatorname{norm}\left(\begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix}\right)"
    );
    assert_eq!(
        tex("grad(x^2*y + z^3, [x,y,z])"),
        r"\operatorname{grad}\left(x^{2} \cdot y + z^{3},\ \begin{pmatrix} x \\ y \\ z \end{pmatrix}\right)"
    );
    assert_eq!(tex("grad(x^2)"), r"\operatorname{grad}\left(x^{2}\right)");
    assert_eq!(
        tex("div([x^2*y, y*z, z^2], [x,y,z])"),
        r"\operatorname{div}\left(\begin{pmatrix} x^{2} \cdot y \\ y \cdot z \\ z^{2} \end{pmatrix},\ \begin{pmatrix} x \\ y \\ z \end{pmatrix}\right)"
    );
    assert_eq!(
        tex("curl([x^2*y, y*z, z^2], [x,y,z])"),
        r"\operatorname{curl}\left(\begin{pmatrix} x^{2} \cdot y \\ y \cdot z \\ z^{2} \end{pmatrix},\ \begin{pmatrix} x \\ y \\ z \end{pmatrix}\right)"
    );
    assert_eq!(
        tex("laplacian(x^2*y + z^3, [x,y,z])"),
        r"\operatorname{laplacian}\left(x^{2} \cdot y + z^{3},\ \begin{pmatrix} x \\ y \\ z \end{pmatrix}\right)"
    );
}

#[test]
fn latex_renders_matrix_literals_and_commands() {
    assert_eq!(
        tex("[[1,2],[3,4]]"),
        r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}"
    );
    assert_eq!(
        tex("[[x, y], [1, phi]]"),
        r"\begin{pmatrix} x & y \\ 1 & \phi \end{pmatrix}"
    );
    assert_eq!(
        tex("[[θ, 1], [0, π]]"),
        r"\begin{pmatrix} \theta & 1 \\ 0 & \pi \end{pmatrix}"
    );
    assert_eq!(
        tex("[[x+1, 2x], [sin(x), 1/2]]"),
        r"\begin{pmatrix} x + 1 & 2 x \\ \sin\left(x\right) & \frac{1}{2} \end{pmatrix}"
    );
    assert_eq!(
        tex("[[1,2],[3,4]]*[x,y]"),
        r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix} \cdot \begin{pmatrix} x \\ y \end{pmatrix}"
    );
    assert_eq!(
        tex("2*[[1,2],[3,4]]"),
        r"2 \cdot \begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}"
    );
    assert_eq!(
        tex("[[1,2],[3,4]] + [[1,0],[0,1]]"),
        r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix} + \begin{pmatrix} 1 & 0 \\ 0 & 1 \end{pmatrix}"
    );
    assert_eq!(
        tex("det([[1,2],[3,4]])"),
        r"\operatorname{det}\left(\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}\right)"
    );
    assert_eq!(
        tex("det([[1,2],[3,4]]) + 1"),
        r"\operatorname{det}\left(\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}\right) + 1"
    );
    assert_eq!(
        tex("transpose([[1,2],[3,4]])"),
        r"\operatorname{transpose}\left(\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}\right)"
    );
    assert_eq!(
        tex("inverse([[1,2],[3,4]])"),
        r"\operatorname{inverse}\left(\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}\right)"
    );
    assert_eq!(
        tex("eigenvalues([[2,-1],[-1,2]])"),
        r"\operatorname{eigenvalues}\left(\begin{pmatrix} 2 & -1 \\ -1 & 2 \end{pmatrix}\right)"
    );
    assert_eq!(
        tex("solve([x+y=3, x-y=1], [x,y])"),
        r"\operatorname{solve}\left(\left[x + y = 3,\ x - y = 1\right],\ \begin{pmatrix} x \\ y \end{pmatrix}\right)"
    );
    assert_eq!(
        calculation_to_latex(&parse("M = [[1,2],[3,4]]").unwrap()).unwrap(),
        r"M = \begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}"
    );
}

#[test]
fn latex_renders_semicolon_matrix_literals_and_column_vectors() {
    assert_eq!(tex("[1;2;3]"), r"\begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix}");
    assert_eq!(
        tex("[1,2;3,4]"),
        r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}"
    );
    assert_eq!(
        tex("[1,0,0;0,1,0;0,0,1]"),
        r"\begin{pmatrix} 1 & 0 & 0 \\ 0 & 1 & 0 \\ 0 & 0 & 1 \end{pmatrix}"
    );
    assert_eq!(
        tex("[1,0;0,1] * [x; y]"),
        r"\begin{pmatrix} 1 & 0 \\ 0 & 1 \end{pmatrix} \cdot \begin{pmatrix} x \\ y \end{pmatrix}"
    );
    assert_eq!(
        tex("det([1,2;3,4])"),
        r"\operatorname{det}\left(\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}\right)"
    );
    assert_eq!(
        tex("inverse([1,2;3,4])"),
        r"\operatorname{inverse}\left(\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}\right)"
    );
    assert_eq!(
        tex("transpose([1;2;3])"),
        r"\operatorname{transpose}\left(\begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix}\right)"
    );
    assert_eq!(
        tex("eigenvalues([2,-1;-1,2])"),
        r"\operatorname{eigenvalues}\left(\begin{pmatrix} 2 & -1 \\ -1 & 2 \end{pmatrix}\right)"
    );
    assert_eq!(
        tex("[1; (5; 2)]"),
        r"\begin{pmatrix} 1 \\ \binom{5}{2} \end{pmatrix}"
    );
    // Vector and nested matrix previews are unchanged.
    assert_eq!(tex("[1,2,3]"), r"\begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix}");
    assert_eq!(
        tex("[[1,2],[3,4]]"),
        r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}"
    );
    assert_eq!(tex("(5; 2)"), r"\binom{5}{2}");
}

#[test]
fn latex_renders_quantities_units_and_conversions() {
    assert_eq!(tex("5 m"), r"5\,\mathrm{m}");
    assert_eq!(tex("5m"), r"5\,\mathrm{m}");
    assert_eq!(tex("9.81 m/s^2"), r"9.81\,\mathrm{m}/\mathrm{s}^{2}");
    assert_eq!(tex("100 km/h"), r"100\,\mathrm{km}/\mathrm{h}");
    assert_eq!(
        tex("5 kg m^2/s^2"),
        r"5\,\mathrm{kg}\,\mathrm{m}^{2}/\mathrm{s}^{2}"
    );
    assert_eq!(tex("unit(m)"), r"\mathrm{m}");
    assert_eq!(
        tex("unit(kg m/s^2)"),
        r"\mathrm{kg}\,\mathrm{m}/\mathrm{s}^{2}"
    );
    assert_eq!(
        tex("unit(J/(kg K))"),
        r"\mathrm{J}/\left(\mathrm{kg}\,\mathrm{K}\right)"
    );
    assert_eq!(tex("5 m to ft"), r"5\,\mathrm{m} \to \mathrm{ft}");
    assert_eq!(
        tex("100 km/h -> m/s"),
        r"100\,\mathrm{km}/\mathrm{h} \to \mathrm{m}/\mathrm{s}"
    );
    assert_eq!(tex("5 m to base"), r"5\,\mathrm{m} \to \mathrm{base}");
    assert_eq!(
        tex("#hbar * #c to eV nm"),
        r"\hbar \cdot c \to \mathrm{eV}\,\mathrm{nm}"
    );
    assert_eq!(
        tex("25 °C to °F"),
        r"25\,{}^\circ\mathrm{C} \to {}^\circ\mathrm{F}"
    );
    assert_eq!(tex("1 Ω"), r"1\,\Omega");
    assert_eq!(tex("1 ohm"), r"1\,\Omega");
    assert_eq!(tex("1 µm"), r"1\,\mu\mathrm{m}");
    assert_eq!(tex("1 μm"), r"1\,\mu\mathrm{m}");
    assert_eq!(tex("1 um"), r"1\,\mu\mathrm{m}");
    assert_eq!(tex("1 Å"), r"1\,\mathring{\mathrm{A}}");
    assert_eq!(tex("1 angstrom"), r"1\,\mathring{\mathrm{A}}");
    assert_eq!(tex("1 °"), r"1\,{}^\circ");
    assert_eq!(tex("1 deg"), r"1\,{}^\circ");
    assert_eq!(tex("1 s^-1"), r"1\,\mathrm{s}^{-1}");
    assert_eq!(tex("1 m^(1/2)"), r"1\,\mathrm{m}^{1/2}");
    assert_eq!(tex("(5 m)^2"), r"\left(5\,\mathrm{m}\right)^{2}");
    assert_eq!(tex("5*m"), r"5 \cdot m");
    assert_eq!(tex("phi * unit(m)"), r"\phi \cdot \mathrm{m}");
    assert_eq!(
        calculation_to_latex(&parse("d = 5 m to ft").unwrap()).unwrap(),
        r"d = 5\,\mathrm{m} \to \mathrm{ft}"
    );
}

#[test]
fn latex_renders_imaginary_unit_and_complex_helpers() {
    assert_eq!(tex("i"), r"\mathrm{i}");
    assert_eq!(tex("I"), r"\mathrm{i}");
    assert_eq!(tex("2i"), r"2\mathrm{i}");
    assert_eq!(tex("4I"), r"4\mathrm{i}");
    assert_eq!(tex("i theta"), r"\mathrm{i}\theta");
    assert_eq!(tex("i θ"), r"\mathrm{i}\theta");
    assert_eq!(tex("θ i"), r"\theta\mathrm{i}");
    assert_eq!(
        tex("(1 + 2i) * (3 - i)"),
        r"\left(1 + 2\mathrm{i}\right) \cdot \left(3 - \mathrm{i}\right)"
    );
    assert_eq!(tex("abs(3 + 4i)"), r"\left|3 + 4\mathrm{i}\right|");
    assert_eq!(tex("exp(i*pi)"), r"\exp\left(\mathrm{i} \cdot \pi\right)");
    assert_eq!(
        tex("exp(i*theta)"),
        r"\exp\left(\mathrm{i} \cdot \theta\right)"
    );
    assert_eq!(tex("arg(i)"), r"\operatorname{arg}\left(\mathrm{i}\right)");
    assert_eq!(
        tex("conjugate(3 + 4i)"),
        r"\operatorname{conjugate}\left(3 + 4\mathrm{i}\right)"
    );
    assert_eq!(
        tex("conj(3 + 4i)"),
        r"\operatorname{conj}\left(3 + 4\mathrm{i}\right)"
    );
    assert_eq!(
        tex("re(2 + 3i)"),
        r"\operatorname{re}\left(2 + 3\mathrm{i}\right)"
    );
    assert_eq!(
        tex("real_part(3 + 4i)"),
        r"\operatorname{real_part}\left(3 + 4\mathrm{i}\right)"
    );
    assert_eq!(
        tex("im(3 + 4i)"),
        r"\operatorname{im}\left(3 + 4\mathrm{i}\right)"
    );
    assert_eq!(
        tex("imag_part(x)"),
        r"\operatorname{imag_part}\left(x\right)"
    );
    assert_eq!(
        tex("polar(2, pi/3)"),
        r"\operatorname{polar}\left(2,\ \frac{\pi}{3}\right)"
    );
    assert_eq!(
        tex("rect(2, pi/3)"),
        r"\operatorname{rect}\left(2,\ \frac{\pi}{3}\right)"
    );
    assert_eq!(tex("z = 3 + 4i"), r"z = 3 + 4\mathrm{i}");
    assert_eq!(tex("j^2"), r"j^{2}");
}

#[test]
fn latex_renders_numerical_method_previews() {
    assert_eq!(
        tex("nint(sin(x), x=0..pi)"),
        r"\operatorname{nint}\left(\sin\left(x\right),\ x = 0 \ldots \pi\right)"
    );
    assert_eq!(
        tex("nint(exp(-x^2), x=-inf..inf)"),
        r"\operatorname{nint}\left(\exp\left(-x^{2}\right),\ x = -\infty \ldots \infty\right)"
    );
    assert_eq!(
        tex("find_root(cos(x) = x, x=0..1)"),
        r"\operatorname{find\_root}\left(\cos\left(x\right) = x,\ x = 0 \ldots 1\right)"
    );
    assert_eq!(
        tex("find_root(x^2 - 4, x=0..3)"),
        r"\operatorname{find\_root}\left(x^{2} - 4,\ x = 0 \ldots 3\right)"
    );
    assert_eq!(
        tex("nsolve(cos(x) = x, x=0.7)"),
        r"\operatorname{nsolve}\left(\cos\left(x\right) = x,\ x = 0.7\right)"
    );
    assert_eq!(
        tex("nsolve(x^2 = 4, x=2)"),
        r"\operatorname{nsolve}\left(x^{2} = 4,\ x = 2\right)"
    );
    assert_eq!(
        tex("nint x^2 0..4"),
        r"\operatorname{nint}\left(x^{2},\ x = 0 \ldots 4\right)"
    );
    assert_eq!(
        tex("nint sin(x) 0..pi"),
        r"\operatorname{nint}\left(\sin\left(x\right),\ x = 0 \ldots \pi\right)"
    );
    assert_eq!(
        tex("nint exp(-x^2) -inf..inf"),
        r"\operatorname{nint}\left(\exp\left(-x^{2}\right),\ x = -\infty \ldots \infty\right)"
    );
    assert_eq!(
        tex("nint(sin(θ), θ=0..π)"),
        r"\operatorname{nint}\left(\sin\left(\theta\right),\ \theta = 0 \ldots \pi\right)"
    );
    assert_eq!(
        tex("find_root(cos(φ) = φ, φ=0..1)"),
        r"\operatorname{find\_root}\left(\cos\left(\phi\right) = \phi,\ \phi = 0 \ldots 1\right)"
    );
    assert_eq!(
        tex("nsolve(cos(θ) = θ, θ=0.7)"),
        r"\operatorname{nsolve}\left(\cos\left(\theta\right) = \theta,\ \theta = 0.7\right)"
    );
    assert_eq!(
        tex("1 + nint(sin(x), x=0..pi)"),
        r"1 + \operatorname{nint}\left(\sin\left(x\right),\ x = 0 \ldots \pi\right)"
    );
    assert_eq!(
        tex("2*nint(sin(x), x=0..pi)"),
        r"2 \cdot \operatorname{nint}\left(\sin\left(x\right),\ x = 0 \ldots \pi\right)"
    );
    assert_eq!(
        tex("nint(sin(x), x=0..pi)^2"),
        r"\operatorname{nint}\left(\sin\left(x\right),\ x = 0 \ldots \pi\right)^{2}"
    );
    assert_eq!(
        tex("nsolve(cos(x) = x, x=0.7) + 0"),
        r"\operatorname{nsolve}\left(\cos\left(x\right) = x,\ x = 0.7\right) + 0"
    );
}

#[test]
fn latex_renders_ode_primes_and_initial_conditions() {
    assert_eq!(tex("y' == k*y"), r"y' = k \cdot y");
    assert_eq!(
        tex("y'(t) == -lambda*y(t)"),
        r"y'\left(t\right) = -\lambda \cdot y\left(t\right)"
    );
    assert_eq!(tex("y'' + omega^2 y == 0"), r"y'' + \omega^{2} y = 0");
    assert_eq!(tex("y'' + ω^2 y == 0"), r"y'' + \omega^{2} y = 0");
    assert_eq!(
        tex("y' == k*y, y(0) == 1"),
        r"y' = k \cdot y,\ y\left(0\right) = 1"
    );
    assert_eq!(
        tex("y'' + omega^2 y == 0, y(0) == 1, y'(0) == 0"),
        r"y'' + \omega^{2} y = 0,\ y\left(0\right) = 1,\ y'\left(0\right) = 0"
    );
    assert_eq!(tex("ode(y' = k*y, y, x)"), r"y' = k \cdot y");
    assert_eq!(
        tex("ode(y' = k*y, y, x, y(0) = 1)"),
        r"y' = k \cdot y,\ y\left(0\right) = 1"
    );
    assert_eq!(tex("y' == phi y"), r"y' = \phi y");
    assert_eq!(
        tex("y'(τ) == -λ y(τ)"),
        r"y'\left(\tau\right) = -\lambda y\left(\tau\right)"
    );
    assert_eq!(
        tex("y' == k*y, y(a) == 1"),
        r"y' = k \cdot y,\ y\left(a\right) = 1"
    );
}

#[test]
fn latex_renders_pde_suffix_partials_and_equations() {
    assert_eq!(
        tex("u_t + c*u_x == 0"),
        r"\frac{\partial u}{\partial t} + c \cdot \frac{\partial u}{\partial x} = 0"
    );
    assert_eq!(
        tex("u_t == a*u_x"),
        r"\frac{\partial u}{\partial t} = a \cdot \frac{\partial u}{\partial x}"
    );
    assert_eq!(
        tex("u_x + u_y == 0"),
        r"\frac{\partial u}{\partial x} + \frac{\partial u}{\partial y} = 0"
    );
    assert_eq!(tex("u_t == 0"), r"\frac{\partial u}{\partial t} = 0");
    assert_eq!(tex("  u_t  ==  0  "), r"\frac{\partial u}{\partial t} = 0");
    assert_eq!(
        tex("u_t == alpha*u_xx"),
        r"\frac{\partial u}{\partial t} = \alpha \cdot \frac{\partial^{2} u}{\partial x^{2}}"
    );
    assert_eq!(
        tex("u_xy == 0"),
        r"\frac{\partial^{2} u}{\partial x \partial y} = 0"
    );
    assert_eq!(
        tex("u_tx == 0"),
        r"\frac{\partial^{2} u}{\partial x \partial t} = 0"
    );
    assert_eq!(
        tex("u_xyx == 0"),
        r"\frac{\partial^{3} u}{\partial x^{2} \partial y} = 0"
    );
    assert_eq!(
        tex("u_t + u == 0"),
        r"\frac{\partial u}{\partial t} + u = 0"
    );
    assert_eq!(
        tex("φ_t + α*φ_x == 0"),
        r"\frac{\partial \phi}{\partial t} + \alpha \cdot \frac{\partial \phi}{\partial x} = 0"
    );

    // Outside PDE context underscore identifiers keep subscript rendering.
    assert_eq!(tex("v_0 + u_t"), r"v_{0} + u_{t}");
    assert_eq!(tex("u_t + c*u_x"), r"u_{t} + c \cdot u_{x}");
    assert_eq!(tex("u_t = 5"), r"u_{t} = 5");
    assert_eq!(
        tex("solve(u_t = 0, x)"),
        r"\operatorname{solve}\left(u_{t} = 0,\ x\right)"
    );
}

#[test]
fn latex_renders_transform_previews() {
    assert_eq!(
        tex("laplace(1, t, s)"),
        r"\mathcal{L}_{t \to s}\left\{1\right\}"
    );
    assert_eq!(
        tex("laplace(exp(-a*t), t, s)"),
        r"\mathcal{L}_{t \to s}\left\{\exp\left(-a \cdot t\right)\right\}"
    );
    assert_eq!(
        tex("inverse_laplace(1/(s + a), s, t)"),
        r"\mathcal{L}^{-1}_{s \to t}\left\{\frac{1}{s + a}\right\}"
    );
    assert_eq!(
        tex("fourier(exp(-x^2), x, k)"),
        r"\widehat{\exp\left(-x^{2}\right)}_{x \to k}"
    );
    assert_eq!(
        tex("inverse_fourier(sqrt(pi)*exp(-k^2/4), k, x)"),
        r"\widehat{\sqrt{\pi} \cdot \exp\left(\frac{-k^{2}}{4}\right)}^{-1}_{k \to x}"
    );

    // Whitespace insensitivity, Greek variables, and composition.
    assert_eq!(
        tex("  laplace ( exp(-a*t) , t , s )  "),
        r"\mathcal{L}_{t \to s}\left\{\exp\left(-a \cdot t\right)\right\}"
    );
    assert_eq!(
        tex("fourier(exp(-θ*x^2), x, ω)"),
        r"\widehat{\exp\left(-\theta \cdot x^{2}\right)}_{x \to \omega}"
    );
    assert_eq!(
        tex("1 + laplace(t, t, s)"),
        r"1 + \mathcal{L}_{t \to s}\left\{t\right\}"
    );
    assert_eq!(
        tex("2 inverse_fourier(F, k, x)"),
        r"2 \widehat{F}^{-1}_{k \to x}"
    );
    assert_eq!(
        tex("F = laplace(exp(-a*t), t, s)"),
        r"F = \mathcal{L}_{t \to s}\left\{\exp\left(-a \cdot t\right)\right\}"
    );
}

#[test]
fn latex_renders_combinatorics_and_factorial_previews() {
    for (input, expected) in [
        ("binom(n, k)", r"\binom{n}{k}"),
        ("choose(n, k)", r"\binom{n}{k}"),
        ("(n; k)", r"\binom{n}{k}"),
        ("(n + 1; 2)", r"\binom{n + 1}{2}"),
        ("(5; 2 + 1)", r"\binom{5}{2 + 1}"),
        ("((1+2); 3)", r"\binom{1 + 2}{3}"),
        ("binom(n + 1, k - 1)", r"\binom{n + 1}{k - 1}"),
        ("binom(x^2, 2)", r"\binom{x^{2}}{2}"),
        ("binom(-1/2, k)", r"\binom{-\frac{1}{2}}{k}"),
        ("factorial(n)", "n!"),
        ("n!", "n!"),
        ("n !", "n!"),
        ("5!", "5!"),
        ("(n + 1)!", r"\left(n + 1\right)!"),
        ("factorial(n + 1)", r"\left(n + 1\right)!"),
        ("(-n)!", r"\left(-n\right)!"),
        ("factorial(-n)", r"\left(-n\right)!"),
        ("n!^2", r"n!^{2}"),
        ("(n!)!", r"\left(n!\right)!"),
        ("factorial(factorial(n))", r"\left(n!\right)!"),
        ("2n!", "2 n!"),
        ("-n!", "-n!"),
        ("(n; k)!", r"\binom{n}{k}!"),
        ("perm(5, 2)", r"\operatorname{perm}\left(5,\ 2\right)"),
        (
            "arrangements(5, 2)",
            r"\operatorname{arrangements}\left(5,\ 2\right)",
        ),
        (
            "rising_factorial(5, 2)",
            r"\operatorname{rising_factorial}\left(5,\ 2\right)",
        ),
        (
            "multinomial(3, 1, 2)",
            r"\operatorname{multinomial}\left(3,\ 1,\ 2\right)",
        ),
        ("gamma(5)", r"\operatorname{gamma}\left(5\right)"),
        ("f = 5!", "f = 5!"),
        ("a = binom(5, 2)", r"a = \binom{5}{2}"),
    ] {
        assert_eq!(tex(input), expected, "{input}");
    }
}

#[test]
fn latex_renders_probability_distribution_previews() {
    for (input, expected) in [
        (
            "normal(0, 1, x)",
            r"\operatorname{normal}\left(0,\ 1,\ x\right)",
        ),
        (
            "gaussian(mu, sigma, x)",
            r"\operatorname{gaussian}\left(\mu,\ \sigma,\ x\right)",
        ),
        (
            "normal_cdf(0, 1, x)",
            r"\operatorname{normal_cdf}\left(0,\ 1,\ x\right)",
        ),
        (
            "binomial(10, 1/2, 5)",
            r"\operatorname{binomial}\left(10,\ \frac{1}{2},\ 5\right)",
        ),
        (
            "poisson(λ, k)",
            r"\operatorname{poisson}\left(\lambda,\ k\right)",
        ),
        (
            "normal_mean(0, sigma)",
            r"\operatorname{normal_mean}\left(0,\ \sigma\right)",
        ),
        (
            "uniform(a, b, x)",
            r"\operatorname{uniform}\left(a,\ b,\ x\right)",
        ),
        (
            "geometric(p, k)",
            r"\operatorname{geometric}\left(p,\ k\right)",
        ),
    ] {
        assert_eq!(tex(input), expected, "{input}");
    }
    assert!(calculation_to_latex(&parse("normal(0, 1, x)").unwrap()).is_some());
}

#[test]
fn latex_renders_builtin_sage_constants_with_pinned_symbols() {
    for (input, expected) in [
        ("pi", r"\pi"),
        ("π", r"\pi"),
        ("e", "e"),
        ("golden_ratio", r"\phi"),
        ("euler_gamma", r"\gamma_E"),
        ("catalan", "G"),
        ("log2", r"\log(2)"),
        ("khinchin", r"K_0"),
        ("glaisher", "A"),
        ("twinprime", r"C_2"),
        ("mertens", r"B_1"),
        ("inf", r"\infty"),
        ("∞", r"\infty"),
        ("oo", r"\infty"),
        ("infinity", r"\infty"),
        ("-infinity", r"-\infty"),
        ("i", r"\mathrm{i}"),
        ("I", r"\mathrm{i}"),
        ("phi", r"\phi"),
        ("gamma", r"\gamma"),
        ("GoldenRatio", "GoldenRatio"),
        ("NaN", "NaN"),
        ("phi = const", r"\phi = \mathrm{const}"),
    ] {
        assert_eq!(tex(input), expected, "{input}");
    }
}

#[test]
fn latex_renders_physical_constant_atoms() {
    for (input, expected) in [
        ("#c", "c"),
        ("#m_e", "m_{e}"),
        ("#epsilon_0", r"\epsilon_{0}"),
        ("#N_A", "N_{A}"),
        ("#Planck", "h"),
        ("#hbar * #c", r"\hbar \cdot c"),
        ("2 #hbar", r"2 \hbar"),
        ("#c^2", r"c^{2}"),
        ("#e / #m_e", r"\frac{e}{m_{e}}"),
        ("-#c", "-c"),
        ("sqrt(#c)", r"\sqrt{c}"),
        ("x = #c", "x = c"),
    ] {
        assert_eq!(tex(input), expected, "{input}");
    }
}

#[test]
fn physical_constant_latex_maps_aliases_and_readable_slug_fallback() {
    for (name, expected) in [
        ("c", "c"),
        ("speed_of_light", "c"),
        ("hbar", r"\hbar"),
        ("mu_0", r"\mu_{0}"),
        ("epsilon_0", r"\epsilon_{0}"),
        ("h", "h"),
        ("Planck", "h"),
        ("G", "G"),
        ("gravitational_constant", "G"),
        ("g", "g"),
        ("e", "e"),
        ("elementary_charge", "e"),
        ("eV", r"\mathrm{eV}"),
        ("electron_volt", r"\mathrm{eV}"),
        ("R", "R"),
        ("gas_constant", "R"),
        ("alpha", r"\alpha"),
        ("fine_structure", r"\alpha"),
        ("N_A", "N_{A}"),
        ("Avogadro", "N_{A}"),
        ("k", "k_{B}"),
        ("Boltzmann", "k_{B}"),
        ("k_B", "k_{B}"),
        ("sigma", r"\sigma"),
        ("Stefan_Boltzmann", r"\sigma"),
        ("m_e", "m_{e}"),
        ("electron_mass", "m_{e}"),
        ("m_p", "m_{p}"),
        ("proton_mass", "m_{p}"),
        ("m_n", "m_{n}"),
        ("neutron_mass", "m_{n}"),
        ("u", "u"),
        ("atomic_mass", "u"),
        ("Rydberg", r"R_{\infty}"),
        ("Wien", r"\mathrm{Wien}"),
        (
            "speed_of_light_in_vacuum",
            r"\mathrm{speed\_of\_light\_in\_vacuum}",
        ),
        (
            "220_lattice_spacing_of_silicon",
            r"\mathrm{220\_lattice\_spacing\_of\_silicon}",
        ),
        (
            "fine_structure_constant",
            r"\mathrm{fine\_structure\_constant}",
        ),
    ] {
        let rendered = physical_constant_latex(name);
        assert_eq!(rendered, expected, "{name}");
        assert!(!rendered.contains('#'), "{name} must not leak input sigil");
    }
    for input in [
        "#speed_of_light",
        "#mu_0",
        "#Boltzmann",
        "#Rydberg",
        "#220_lattice_spacing_of_silicon",
    ] {
        let rendered = tex(input);
        assert!(!rendered.contains('#'), "{input} rendered {rendered}");
        assert!(
            !rendered.contains("speed_of_light"),
            "{input} rendered raw slug {rendered}"
        );
    }
}

#[test]
fn multiplication_typography_separates_explicit_times_from_implicit_juxtaposition() {
    for (input, expected) in [
        ("2*x", r"2 \cdot x"),
        ("2 * x", r"2 \cdot x"),
        ("2x", "2 x"),
        ("2 * #c", r"2 \cdot c"),
        ("2 #c", "2 c"),
        ("a * b * c", r"a \cdot b \cdot c"),
        ("a b c", "a b c"),
        ("2*pi", r"2 \cdot \pi"),
        ("2 pi", r"2 \pi"),
        ("a ^ b * c", r"a^{b} \cdot c"),
    ] {
        assert_eq!(tex(input), expected, "{input}");
    }
}
