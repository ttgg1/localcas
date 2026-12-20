use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExampleCategory {
    GettingStarted,
    Calculus,
    Algebra,
    Physics,
    Plotting,
    Advanced,
}

impl ExampleCategory {
    pub const ALL: &'static [ExampleCategory] = &[
        ExampleCategory::GettingStarted,
        ExampleCategory::Calculus,
        ExampleCategory::Algebra,
        ExampleCategory::Physics,
        ExampleCategory::Plotting,
        ExampleCategory::Advanced,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ExampleCategory::GettingStarted => "Getting started",
            ExampleCategory::Calculus => "Calculus",
            ExampleCategory::Algebra => "Algebra",
            ExampleCategory::Physics => "Physics",
            ExampleCategory::Plotting => "Plotting",
            ExampleCategory::Advanced => "Advanced",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExampleEntry {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub input: &'static str,
    pub category: ExampleCategory,
    pub tags: Vec<String>,
}

fn ex(
    id: &'static str,
    title: &'static str,
    description: &'static str,
    input: &'static str,
    category: ExampleCategory,
    tags: &[&str],
) -> ExampleEntry {
    ExampleEntry {
        id,
        title,
        description,
        input,
        category,
        tags: tags.iter().map(|tag| tag.to_string()).collect(),
    }
}

use ExampleCategory::*;

static EXAMPLES: LazyLock<Vec<ExampleEntry>> = LazyLock::new(|| {
    vec![
        // Getting started
        ex(
            "arith-order",
            "Arithmetic and operator precedence",
            "Evaluate a mixed arithmetic expression using standard precedence.",
            "2 + 3*4",
            GettingStarted,
            &["arithmetic", "precedence"],
        ),
        ex(
            "implicit-mult",
            "Implicit multiplication",
            "Juxtaposition multiplies expressions, e.g. 2x means 2*x.",
            "2x + 3",
            GettingStarted,
            &["arithmetic", "implicit multiplication"],
        ),
        ex(
            "powers-signs",
            "Powers, roots, and unary minus",
            "Powers bind tighter than unary minus; -x^2 means -(x^2).",
            "-x^2 + 2^3^2",
            GettingStarted,
            &["powers", "precedence", "unary minus"],
        ),
        ex(
            "functions-constants",
            "Functions and built-in constants",
            "Use friendly functions and constants like sin, sqrt, pi, e, and inf.",
            "sin(pi/2) + ln(e)",
            GettingStarted,
            &["functions", "constants"],
        ),
        ex(
            "greek-variables",
            "Greek variable names",
            "Greek letters are accepted as variable names and normalize for Sage.",
            "d/dθ sin(θ)^2",
            GettingStarted,
            &["greek", "derivative"],
        ),
        ex(
            "assignment-basic",
            "Assign a session variable",
            "Bind a name to a value so later inputs can refer to it.",
            "a = 5",
            GettingStarted,
            &["assignment", "session"],
        ),
        ex(
            "vector-literal",
            "Vector literal",
            "Bracketed scalar components form a vector.",
            "[1, 2, 3]",
            GettingStarted,
            &["vector", "literal"],
        ),
        ex(
            "matrix-literal",
            "Matrix literal",
            "Nested brackets form a matrix row by row.",
            "[[1, 2], [3, 4]]",
            GettingStarted,
            &["matrix", "literal"],
        ),
        // Calculus
        ex(
            "integral-indefinite",
            "Indefinite integral",
            "Integrate x^2 with respect to x.",
            "int x^2 dx",
            Calculus,
            &["integral", "calculus"],
        ),
        ex(
            "integral-definite",
            "Definite integral with comma bounds",
            "Integrate x^2 sin(x) over the interval 0 to pi.",
            "int x^2 sin(x) dx, x=0..pi",
            Calculus,
            &["integral", "definite", "calculus"],
        ),
        ex(
            "integral-arctan",
            "Indefinite arctangent integral",
            "Integrate 1/(1+x^2) to obtain arctan(x).",
            "int 1/(1+x^2) dx",
            Calculus,
            &["integral", "indefinite", "calculus"],
        ),
        ex(
            "integral-improper",
            "Improper integral over the real line",
            "Compute the classic arctangent integral from -inf to inf.",
            "int 1/(1+x^2) dx, x=-inf..inf",
            Calculus,
            &["integral", "definite", "improper"],
        ),
        ex(
            "integral-leading-bounds",
            "Leading integral bounds",
            "Bounds may also be written before the integrand.",
            "int 0..pi sin(x) dx",
            Calculus,
            &["integral", "definite", "bounds"],
        ),
        ex(
            "derivative-product",
            "Derivative of a product",
            "Differentiate x^3 e^x with respect to x.",
            "d/dx (x^3 e^x)",
            Calculus,
            &["derivative", "calculus"],
        ),
        ex(
            "limit-classic",
            "Limit as x approaches zero",
            "Evaluate the indeterminate sinc limit.",
            "lim x->0 sin(x)/x",
            Calculus,
            &["limit", "calculus"],
        ),
        ex(
            "series-sum",
            "Infinite series sum",
            "Sum 1/n^2 from n=1 to infinity.",
            "sum 1/n^2, n=1..inf",
            Calculus,
            &["sum", "series", "calculus"],
        ),
        ex(
            "finite-product",
            "Finite product",
            "Multiply the integers 1 through 5.",
            "prod n, n=1..5",
            Calculus,
            &["product", "calculus"],
        ),
        ex(
            "taylor-maclaurin",
            "Taylor expansion at zero",
            "Expand sin(x) as a truncated Maclaurin polynomial.",
            "taylor(sin(x))",
            Calculus,
            &["taylor", "series", "calculus"],
        ),
        ex(
            "taylor-centered",
            "Taylor expansion about x = 1",
            "Expand ln(x) about x = 1 through degree 4.",
            "taylor(ln(x), x=1, 4)",
            Calculus,
            &["taylor", "series", "calculus"],
        ),
        ex(
            "nint-call",
            "Numerical integration",
            "Numerically integrate sin(x) from 0 to pi.",
            "nint(sin(x), x=0..pi)",
            Calculus,
            &["nint", "numerical", "integral"],
        ),
        ex(
            "nint-shorthand",
            "Numerical integration prefix shorthand",
            "Infer the integration variable and use shorthand bounds.",
            "nint x^2 0..4",
            Calculus,
            &["nint", "numerical", "shorthand"],
        ),
        ex(
            "find-root-bracket",
            "Bracketed root finding",
            "Find a root of x^2 = 4 in the bracket 0..3.",
            "find_root(x^2 = 4, x=0..3)",
            Calculus,
            &["find_root", "numerical", "root"],
        ),
        ex(
            "nsolve-newton",
            "Newton-style numerical solve",
            "Solve cos(x) = x from the starting guess 0.7.",
            "nsolve(cos(x) = x, x=0.7)",
            Calculus,
            &["nsolve", "numerical", "root"],
        ),
        ex(
            "ode-exponential",
            "First-order ODE",
            "Solve y' = k y with prime shorthand and double equals.",
            "y' == k*y",
            Calculus,
            &["ode", "differential equation"],
        ),
        ex(
            "ode-harmonic-ivp",
            "Second-order ODE with initial conditions",
            "Solve the harmonic oscillator with initial displacement 1 and zero velocity.",
            "y'' + omega^2 y == 0, y(0) == 1, y'(0) == 0",
            Calculus,
            &["ode", "initial conditions", "oscillator"],
        ),
        ex(
            "ode-explicit",
            "Explicit ode(...) form",
            "Use the explicit command form with = inside the equation.",
            "ode(y' = k*y, y, x, y(0) = 1)",
            Calculus,
            &["ode", "differential equation"],
        ),
        ex(
            "pde-advection",
            "First-order PDE with suffix shorthand",
            "Solve the advection equation u_t + c u_x = 0.",
            "u_t + c*u_x == 0",
            Calculus,
            &["pde", "partial differential equation", "advection"],
        ),
        ex(
            "pde-higher-order",
            "Higher-order PDE limit",
            "The heat equation parses and previews; solving reports the first-order-only limit.",
            "u_t == alpha*u_xx",
            Calculus,
            &["pde", "heat equation", "caveat"],
        ),
        ex(
            "laplace-decaying",
            "Laplace transform",
            "Compute the Laplace transform of exp(-a t) with respect to t.",
            "laplace(exp(-a*t), t, s)",
            Calculus,
            &["laplace", "transform"],
        ),
        ex(
            "inverse-laplace",
            "Inverse Laplace transform",
            "Invert 1/(s + a) back to the time domain under the causal convention.",
            "inverse_laplace(1/(s + a), s, t)",
            Calculus,
            &["laplace", "inverse", "transform"],
        ),
        ex(
            "fourier-gaussian",
            "Fourier transform of a Gaussian",
            "Compute the angular-frequency Fourier transform of exp(-x^2).",
            "fourier(exp(-x^2), x, k)",
            Calculus,
            &["fourier", "transform"],
        ),
        ex(
            "inverse-fourier",
            "Inverse Fourier transform",
            "Transform sqrt(pi) exp(-k^2/4) back to x.",
            "inverse_fourier(sqrt(pi)*exp(-k^2/4), k, x)",
            Calculus,
            &["fourier", "inverse", "transform"],
        ),
        // Algebra
        ex(
            "simplify-identity",
            "Simplify a trigonometric expression",
            "Use the Pythagorean identity to simplify sin^2 + cos^2.",
            "simplify(sin(x)^2 + cos(x)^2)",
            Algebra,
            &["simplify", "trigonometry"],
        ),
        ex(
            "factor-quadratic",
            "Factor a quadratic",
            "Factor x^2 - 5x + 6 over the rationals.",
            "factor(x^2 - 5x + 6)",
            Algebra,
            &["factor", "polynomial"],
        ),
        ex(
            "expand-square",
            "Expand a product",
            "Expand the square of x + 1.",
            "expand((x+1)^2)",
            Algebra,
            &["expand", "polynomial"],
        ),
        ex(
            "approx-pi",
            "Approximate pi to ten digits",
            "Get a decimal approximation with ten significant digits.",
            "approx(pi, 10)",
            Algebra,
            &["approx", "numeric"],
        ),
        ex(
            "solve-quadratic",
            "Solve a quadratic equation",
            "Solve x^2 - 5x + 6 = 0 for x.",
            "solve(x^2 - 5x + 6 = 0, x)",
            Algebra,
            &["solve", "equation"],
        ),
        ex(
            "solve-system",
            "Solve a linear system",
            "Solve x + y = 3 and x - y = 1 as a system.",
            "solve([x + y = 3, x - y = 1], [x, y])",
            Algebra,
            &["solve", "system", "linear algebra"],
        ),
        ex(
            "symbolic-constant",
            "Declare a symbolic constant",
            "Keep phi symbolic in subsequent calculations.",
            "phi = const",
            Algebra,
            &["constant", "symbolic"],
        ),
        ex(
            "complex-product",
            "Complex number arithmetic",
            "Multiply complex numbers using the imaginary unit i.",
            "(1 + 2i)*(3 - i)",
            Algebra,
            &["complex", "imaginary unit"],
        ),
        ex(
            "complex-abs",
            "Modulus of a complex number",
            "Compute |3 + 4i|.",
            "abs(3 + 4i)",
            Algebra,
            &["complex", "modulus"],
        ),
        ex(
            "phasor-polar",
            "Polar phasor",
            "Build a phasor from magnitude and angle via polar(r, theta).",
            "polar(2, pi/3)",
            Algebra,
            &["complex", "phasor", "polar"],
        ),
        ex(
            "phasor-rect",
            "Rectangular phasor",
            "Convert a polar phasor into rectangular components via rect(r, theta).",
            "rect(2, pi/3)",
            Algebra,
            &["complex", "phasor", "rect"],
        ),
        ex(
            "matrix-det",
            "Determinant of a 2x2 matrix",
            "Compute the determinant of [[1,2],[3,4]].",
            "det([[1, 2], [3, 4]])",
            Algebra,
            &["matrix", "determinant"],
        ),
        ex(
            "matrix-inverse",
            "Matrix inverse",
            "Invert the matrix [[1,2],[3,4]].",
            "inverse([[1, 2], [3, 4]])",
            Algebra,
            &["matrix", "inverse"],
        ),
        ex(
            "matrix-eigenvalues",
            "Eigenvalues of a symmetric matrix",
            "Find the eigenvalues of [[2,-1],[-1,2]].",
            "eigenvalues([[2, -1], [-1, 2]])",
            Algebra,
            &["matrix", "eigenvalues", "linear algebra"],
        ),
        ex(
            "matrix-charpoly",
            "Characteristic polynomial",
            "Compute the characteristic polynomial of [[2,-1],[-1,2]].",
            "charpoly([[2, -1], [-1, 2]])",
            Algebra,
            &["matrix", "charpoly"],
        ),
        ex(
            "binomial-coefficient",
            "Binomial coefficient",
            "Compute 5 choose 2 with binom(n, k).",
            "binom(5, 2)",
            Algebra,
            &["combinatorics", "binomial", "binomial coefficient"],
        ),
        ex(
            "binomial-shortcut",
            "Binomial coefficient shortcut",
            "Use the (n; k) shortcut for binomial coefficients.",
            "(5; 2)",
            Algebra,
            &["combinatorics", "binomial", "shorthand"],
        ),
        ex(
            "factorial-postfix",
            "Factorial",
            "Compute 5! with postfix factorial.",
            "5!",
            Algebra,
            &["combinatorics", "factorial"],
        ),
        ex(
            "multinomial-parts",
            "Multinomial coefficient",
            "Count arrangements of 3, 1, and 2 objects.",
            "multinomial(3, 1, 2)",
            Algebra,
            &["combinatorics", "multinomial"],
        ),
        ex(
            "falling-factorial",
            "Falling factorial",
            "Compute the falling factorial 5*4 via perm(5, 2).",
            "perm(5, 2)",
            Algebra,
            &["combinatorics", "falling factorial", "permutation"],
        ),
        ex(
            "gamma-function",
            "Gamma function",
            "Evaluate the gamma function at 5 (4! = 24).",
            "gamma(5)",
            Algebra,
            &["combinatorics", "gamma", "special function"],
        ),
        // Physics (including graduate particle/HEP worked examples)
        ex(
            "physics-kinematics",
            "Kinematics under gravity",
            "Distance fallen from rest in 3 s near Earth's surface.",
            "1/2*9.81*3^2",
            Physics,
            &["physics", "kinematics", "mechanics"],
        ),
        ex(
            "physics-pendulum",
            "Period of a simple pendulum",
            "Small-amplitude period for a 2 m pendulum under g = 9.81 m/s^2.",
            "2*pi*sqrt(2/9.81)",
            Physics,
            &["physics", "oscillation", "mechanics"],
        ),
        ex(
            "physics-hbar-constant",
            "Declare a physics symbolic constant",
            "Keep hbar symbolic for later algebraic expressions.",
            "hbar = const",
            Physics,
            &["physics", "constant", "quantum"],
        ),
        ex(
            "physics-dot",
            "Vector dot product",
            "Dot product of two 3-vectors.",
            "dot([1, 2, 3], [4, 5, 6])",
            Physics,
            &["physics", "vector", "dot product"],
        ),
        ex(
            "physics-cross",
            "Vector cross product",
            "Cross product of two Cartesian basis vectors.",
            "cross([1, 0, 0], [0, 1, 0])",
            Physics,
            &["physics", "vector", "cross product"],
        ),
        ex(
            "physics-grad",
            "Gradient of a scalar field",
            "Compute grad(x^2 y + z^3) in Cartesian coordinates.",
            "grad(x^2*y + z^3, [x, y, z])",
            Physics,
            &["physics", "vector calculus", "gradient"],
        ),
        ex(
            "physics-div",
            "Divergence of a vector field",
            "Compute div([x^2 y, y z, z^2]).",
            "div([x^2*y, y*z, z^2], [x, y, z])",
            Physics,
            &["physics", "vector calculus", "divergence"],
        ),
        ex(
            "physics-curl",
            "Curl of a vector field",
            "Compute curl([x^2 y, y z, z^2]).",
            "curl([x^2*y, y*z, z^2], [x, y, z])",
            Physics,
            &["physics", "vector calculus", "curl"],
        ),
        ex(
            "physics-laplacian",
            "Laplacian of a scalar field",
            "Compute laplacian(x^2 y + z^3).",
            "laplacian(x^2*y + z^3, [x, y, z])",
            Physics,
            &["physics", "vector calculus", "laplacian"],
        ),
        ex(
            "physics-laplace-circuits",
            "Laplace transform for an RC response",
            "Transform 1 - exp(-t) into the Laplace domain.",
            "laplace(1 - exp(-t), t, s)",
            Physics,
            &["physics", "laplace", "circuits"],
        ),
        ex(
            "hep-relativistic-gamma",
            "Relativistic Lorentz factor",
            "Lorentz factor gamma = 1/sqrt(1 - beta^2) for beta = 0.8.",
            "1/sqrt(1 - 0.8^2)",
            Physics,
            &["physics", "relativity", "graduate", "particle physics"],
        ),
        ex(
            "hep-relativistic-energy",
            "Relativistic electron energy",
            "Total energy gamma m c^2 of an electron at beta = 0.6 using SI constants.",
            "9.1093837*10^(-31)*299792458^2/sqrt(1 - 0.6^2)",
            Physics,
            &["physics", "relativity", "graduate", "particle physics", "hep"],
        ),
        ex(
            "hep-invariant-mass",
            "Invariant mass of a decay product pair",
            "Compute M = sqrt(E^2 - p^2) for E = 10 GeV and p = 6 GeV in natural units.",
            "sqrt(10^2 - 6^2)",
            Physics,
            &["physics", "kinematics", "graduate", "hep", "invariant mass"],
        ),
        ex(
            "hep-two-body-momentum",
            "Two-body decay momentum",
            "Final-state momentum p = sqrt(lambda(s,m1^2,m2^2))/(2 sqrt(s)) = sqrt((s-(m1+m2)^2)(s-(m1-m2)^2))/(2 sqrt(s)) for sqrt(s)=10, m1=1, m2=2; the denominator uses sqrt(s)=10 and evaluates to about 4.746 GeV.",
            "sqrt((10^2 - (1 + 2)^2)*(10^2 - (1 - 2)^2))/(2*10)",
            Physics,
            &[
                "physics",
                "particle physics",
                "graduate",
                "hep",
                "decay kinematics",
            ],
        ),
        ex(
            "hep-two-body-width",
            "Two-body decay width arithmetic",
            "Evaluate Gamma = |p| |M|^2/(8 pi M^2) with |p|=1.5 GeV, M=5 GeV, |M|^2=12 in natural units; evaluates to about 0.02865 GeV.",
            "1.5/(8*pi*5^2)*12",
            Physics,
            &[
                "physics",
                "particle physics",
                "graduate",
                "qft",
                "decay width",
            ],
        ),
        ex(
            "hep-mandelstam-sum",
            "Mandelstam sum for equal masses",
            "Solve s + t + u = 4 m^2 for s with symbolic variables in mathlang syntax.",
            "solve(s + t + u = 4*m^2, s)",
            Physics,
            &["physics", "particle physics", "graduate", "qft", "mandelstam"],
        ),
        ex(
            "hep-luminosity-rate",
            "Collider event rate from luminosity",
            "Rate L sigma for L = 2e33 cm^-2 s^-1 and sigma = 100 pb = 100e-36 cm^2 (0.2 Hz).",
            "2*10^33*100*10^(-36)",
            Physics,
            &["physics", "accelerator", "collider", "graduate", "hep", "luminosity"],
        ),
        ex(
            "hep-higgs-vev",
            "Electroweak vacuum expectation value",
            "Evaluate v = 1/sqrt(sqrt(2) G_F) using G_F = 1.1663787e-5 GeV^-2.",
            "1/sqrt(sqrt(2)*1.1663787*10^(-5))",
            Physics,
            &["physics", "standard model", "electroweak", "graduate", "particle physics"],
        ),
        ex(
            "hep-pauli-trace",
            "Pauli matrix trace identity",
            "Compute Tr(sigma_z^2) by matrix multiplication and trace; sigma_z = [[1,0],[0,-1]].",
            "trace([[1, 0], [0, -1]]*[[1, 0], [0, -1]])",
            Physics,
            &["physics", "particle physics", "graduate", "qft", "trace", "matrix"],
        ),
        ex(
            "hep-qcd-running",
            "One-loop running of alpha_s",
            "Evaluate alpha_s(Q^2) = 12 pi / ((33 - 2 n_f) ln(Q^2/Lambda^2)) at Q=91.2 GeV, n_f=5, Lambda=0.2 GeV.",
            "12*pi/((33 - 2*5)*ln(91.2^2/0.2^2))",
            Physics,
            &["physics", "qcd", "graduate", "particle physics", "running coupling"],
        ),
        ex(
            "hep-compton-shift",
            "Compton wavelength shift at 60 degrees",
            "Compute (h/(m_e c))(1 - cos pi/3) in SI units.",
            "6.62607015*10^(-34)/(9.1093837*10^(-31)*299792458)*(1 - cos(pi/3))",
            Physics,
            &["physics", "compton", "graduate", "particle physics", "qed"],
        ),
        ex(
            "hep-rydberg-transition",
            "Hydrogen 3 to 2 transition energy",
            "Energy difference 13.6 eV * (1/2^2 - 1/3^2) in eV.",
            "13.6*(1/2^2 - 1/3^2)",
            Physics,
            &["physics", "atomic", "graduate", "bohr", "quantum"],
        ),
        ex(
            "hep-relativistic-redshift",
            "Relativistic Doppler factor",
            "Compute sqrt((1+beta)/(1-beta)) for beta = 0.5.",
            "sqrt((1 + 0.5)/(1 - 0.5))",
            Physics,
            &["physics", "relativity", "graduate", "doppler"],
        ),
        // Plotting
        ex(
            "plot-sine",
            "Plot sin(x) over the default range",
            "Default x range is -5 to 5.",
            "plot(sin(x))",
            Plotting,
            &["plot", "trigonometry"],
        ),
        ex(
            "plot-parabola",
            "Plot a parabola with explicit bounds",
            "Plot x^2 from -5 to 5.",
            "plot(x^2, x=-5..5)",
            Plotting,
            &["plot", "polynomial"],
        ),
        ex(
            "plot-gaussian",
            "Plot a Gaussian",
            "Plot exp(-x^2) from -3 to 3.",
            "plot(exp(-x^2), x=-3..3)",
            Plotting,
            &["plot", "gaussian"],
        ),
        ex(
            "plot-damped-cosine",
            "Plot a damped oscillation",
            "Plot exp(-x/5) cos(x) from 0 to 20.",
            "plot(exp(-x/5)*cos(x), x=0..20)",
            Plotting,
            &["plot", "oscillation", "physics"],
        ),
        // Advanced
        ex(
            "raw-sage-factor",
            "Raw Sage: factor a polynomial",
            "Bypass friendly parsing and send Sage code directly.",
            "sage: factor(x^2 - 1)",
            Advanced,
            &["raw sage", "factor", "advanced"],
        ),
        ex(
            "raw-sage-matrix",
            "Raw Sage: matrix determinant",
            "Send a Sage matrix expression as raw input.",
            "sage: matrix([[1,2],[3,4]]).det()",
            Advanced,
            &["raw sage", "matrix", "advanced"],
        ),
        ex(
            "advanced-approx-e",
            "High-precision approximation",
            "Approximate e to thirty significant digits.",
            "approx(e, 30)",
            Advanced,
            &["approx", "precision", "advanced"],
        ),
        ex(
            "advanced-complex-exponential",
            "Euler's identity",
            "Compute exp(i pi) with the imaginary unit.",
            "exp(i*pi)",
            Advanced,
            &["complex", "euler", "advanced"],
        ),
    ]
});

pub fn all_examples() -> &'static [ExampleEntry] {
    &EXAMPLES
}

fn tokens_match(haystack: &str, query: &str) -> bool {
    let haystack = haystack.to_lowercase();
    query
        .split_whitespace()
        .all(|token| haystack.contains(&token.to_lowercase()))
}

/// Pure search and category filter over the curated examples catalog.
///
/// Query tokens are matched case-insensitively against title, description,
/// input, id, and tags; all tokens must match.
pub fn filter_examples(
    query: &str,
    category: Option<ExampleCategory>,
) -> Vec<&'static ExampleEntry> {
    all_examples()
        .iter()
        .filter(|entry| category.is_none_or(|cat| entry.category == cat))
        .filter(|entry| {
            let mut haystack = format!(
                "{} {} {} {}",
                entry.title, entry.description, entry.input, entry.id
            );
            for tag in &entry.tags {
                haystack.push(' ');
                haystack.push_str(tag);
            }
            tokens_match(&haystack, query)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    #[test]
    fn catalog_has_unique_ids_nonempty_fields_and_all_categories() {
        let examples = all_examples();
        assert!(examples.len() >= 70, "expected a rich examples catalog");
        let mut ids = HashSet::new();
        let mut counts: HashMap<&'static str, usize> = HashMap::new();
        for entry in examples {
            assert!(ids.insert(entry.id), "duplicate example id {}", entry.id);
            assert!(!entry.id.trim().is_empty());
            assert!(!entry.title.trim().is_empty(), "{} title", entry.id);
            assert!(
                !entry.description.trim().is_empty(),
                "{} description",
                entry.id
            );
            assert!(!entry.input.trim().is_empty(), "{} input", entry.id);
            assert!(!entry.tags.is_empty(), "{} tags", entry.id);
            assert!(
                entry.tags.iter().all(|tag| !tag.trim().is_empty()),
                "{} empty tag",
                entry.id
            );
            *counts.entry(entry.category.label()).or_default() += 1;
        }
        for category in ExampleCategory::ALL {
            assert!(
                counts.get(category.label()).copied().unwrap_or(0) >= 3,
                "category {} needs at least 3 examples",
                category.label()
            );
        }
    }

    #[test]
    fn every_example_compiles_through_mathlang() {
        for entry in all_examples() {
            let compiled = crate::mathlang::compile(entry.input).unwrap_or_else(|diags| {
                panic!(
                    "example {} `{}` failed to compile: {diags:?}",
                    entry.id, entry.input
                )
            });
            assert!(
                !compiled.sage_code.trim().is_empty(),
                "example {} compiled to empty Sage",
                entry.id
            );
            if compiled.kind != crate::mathlang::CalculationKind::RawSage {
                assert!(
                    compiled.latex.is_some(),
                    "example {} has no LaTeX preview",
                    entry.id
                );
            }
        }
    }

    #[test]
    fn catalog_covers_implemented_features_and_graduate_hep_examples() {
        let inputs: Vec<&str> = all_examples().iter().map(|e| e.input).collect();
        let has = |needle: &str| inputs.iter().any(|input| input.contains(needle));
        for needle in [
            "int ",
            "d/dx",
            "lim ",
            "sum ",
            "prod ",
            "taylor(",
            "nint",
            "find_root",
            "nsolve",
            "solve(",
            "simplify(",
            "factor(",
            "expand(",
            "approx(",
            "plot(",
            "= const",
            "sage:",
            "==",
            "u_t",
            "laplace(",
            "inverse_laplace(",
            "fourier(",
            "inverse_fourier(",
            "dot(",
            "cross(",
            "grad(",
            "div(",
            "curl(",
            "laplacian(",
            "det(",
            "eigenvalues(",
            "polar(",
            "rect(",
            "x^",
            "[[",
            "[",
        ] {
            assert!(
                has(needle),
                "examples catalog missing coverage for `{needle}`"
            );
        }
        assert!(inputs.iter().any(|input| input.contains("i)")));
        assert!(inputs
            .iter()
            .any(|input| input.trim_start().starts_with("a =")));
        assert!(inputs.iter().any(|input| input.contains("sqrt(")));

        let graduate_hep: Vec<&ExampleEntry> = all_examples()
            .iter()
            .filter(|entry| entry.tags.iter().any(|tag| tag == "graduate"))
            .collect();
        assert!(
            graduate_hep.len() >= 8,
            "expected at least 8 graduate particle/HEP examples, found {}",
            graduate_hep.len()
        );
        for needle in [
            "relativity",
            "particle physics",
            "qcd",
            "qft",
            "collider",
            "luminosity",
            "standard model",
            "compton",
        ] {
            assert!(
                graduate_hep
                    .iter()
                    .any(|entry| entry.tags.iter().any(|tag| tag == needle)
                        || entry.title.to_lowercase().contains(needle)),
                "graduate examples missing HEP coverage `{needle}`"
            );
        }
    }

    #[test]
    fn catalog_covers_combinatorics_and_factorial_examples() {
        let examples = all_examples();
        for (id, input) in [
            ("binomial-coefficient", "binom(5, 2)"),
            ("binomial-shortcut", "(5; 2)"),
            ("factorial-postfix", "5!"),
            ("multinomial-parts", "multinomial(3, 1, 2)"),
            ("falling-factorial", "perm(5, 2)"),
            ("gamma-function", "gamma(5)"),
        ] {
            let entry = examples
                .iter()
                .find(|entry| entry.id == id)
                .unwrap_or_else(|| panic!("missing combinatorics example {id}"));
            assert_eq!(entry.input, input, "{id}");
            assert_eq!(entry.category, ExampleCategory::Algebra, "{id}");
            let compiled = crate::mathlang::compile(entry.input).unwrap_or_else(|diags| {
                panic!("combinatorics example {id} failed to compile: {diags:?}")
            });
            assert!(!compiled.sage_code.trim().is_empty(), "{id}");
            assert!(compiled.latex.is_some(), "{id}");
        }
        let inputs: Vec<&str> = examples.iter().map(|entry| entry.input).collect();
        for needle in ["binom(", "(5; 2)", "5!", "multinomial(", "perm(", "gamma("] {
            assert!(
                inputs.iter().any(|input| input.contains(needle)),
                "examples catalog missing combinatorics coverage for `{needle}`"
            );
        }
    }

    #[test]
    fn category_filter_and_search_are_case_insensitive_and_token_based() {
        let all = filter_examples("", None);
        assert_eq!(all.len(), all_examples().len());

        let calculus = filter_examples("", Some(ExampleCategory::Calculus));
        assert!(calculus.len() >= 10);
        assert!(calculus
            .iter()
            .all(|entry| entry.category == ExampleCategory::Calculus));

        let plots = filter_examples("PLOT", Some(ExampleCategory::Plotting));
        assert!(!plots.is_empty());
        assert!(plots
            .iter()
            .all(|entry| entry.category == ExampleCategory::Plotting));

        let integral = filter_examples("INTEGRAL definite", None);
        assert!(integral
            .iter()
            .any(|entry| entry.input.contains("int ") || entry.input.starts_with("nint")));

        let multi = filter_examples("laplace transform", None);
        assert!(!multi.is_empty());
        assert!(multi
            .iter()
            .any(|entry| entry.input.starts_with("laplace(")));

        let hep = filter_examples("graduate particle physics", None);
        assert!(hep.len() >= 8);

        assert!(filter_examples("zzzz-nothing-matches", None).is_empty());
        assert!(filter_examples("int", Some(ExampleCategory::Plotting)).is_empty());
    }

    #[test]
    fn acceptance_examples_are_present_and_clickable_inputs_compile() {
        for input in ["int 1/(1+x^2) dx", "phi = const"] {
            let matches = filter_examples(input, None);
            assert!(
                matches.iter().any(|entry| entry.input == input),
                "missing example `{input}`"
            );
        }
    }

    #[test]
    fn hep_decay_examples_match_formulas_and_numeric_expectations() {
        use std::f64::consts::PI;
        let example = |id: &str| {
            all_examples()
                .iter()
                .find(|entry| entry.id == id)
                .unwrap_or_else(|| panic!("missing example {id}"))
        };

        let momentum_entry = example("hep-two-body-momentum");
        assert_eq!(
            momentum_entry.input,
            "sqrt((10^2 - (1 + 2)^2)*(10^2 - (1 - 2)^2))/(2*10)"
        );
        assert!(
            !momentum_entry.input.contains("2*sqrt(10)"),
            "denominator must use sqrt(s)=10, not a nested square root"
        );
        let s = 10.0_f64.powi(2);
        let m1 = 1.0_f64;
        let m2 = 2.0_f64;
        let p = ((s - (m1 + m2).powi(2)) * (s - (m1 - m2).powi(2))).sqrt() / (2.0 * s.sqrt());
        assert!((p - 4.745_787_605_866_912).abs() < 1e-9, "p={p}");
        assert!(
            ((p - 4.745_787).abs() < 1e-5),
            "two-body momentum should be ~4.746 GeV, got {p}"
        );

        let width_entry = example("hep-two-body-width");
        assert_eq!(width_entry.input, "1.5/(8*pi*5^2)*12");
        let gamma = 1.5 * 12.0 / (8.0 * PI * 5.0_f64.powi(2));
        assert!(
            (gamma - 0.028_647_889_756_541_16).abs() < 1e-12,
            "width={gamma}"
        );
        assert!(
            (gamma - 0.028_647_89).abs() < 1e-8,
            "two-body width should be ~0.02865 GeV, got {gamma}"
        );
    }
}
