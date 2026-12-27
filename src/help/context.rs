use std::collections::HashSet;

use super::{registry, Completion, CompletionKind};
use crate::mathlang::ast::Calculation;
use crate::mathlang::lexer::{lex, Token, TokenKind};
use crate::mathlang::parser::parse;
use crate::mathlang::units::canonicalize_unit_spelling;

/// Resolve which help entry best matches the input and cursor position.
///
/// The cursor is a byte offset. Out-of-range or inside-character offsets are
/// clamped forward to a character boundary so slicing/scanning never panics.
pub fn context_key(input: &str, cursor_byte: usize) -> &'static str {
    if input.trim_start().starts_with("sage:") {
        return "raw_sage";
    }
    if top_level_constant_declaration(input).is_some() {
        return "constants";
    }

    let cursor = clamp_cursor(input, cursor_byte);
    let scan = scan_input(input);
    let assignment = top_level_assignment(input);

    if let Some(hit) = scan
        .constructs
        .iter()
        .find(|hit| hit.start <= cursor && cursor < hit.end)
    {
        return hit.key;
    }
    if let Some((start, end)) = assignment {
        if start <= cursor && cursor < end {
            return "assignment";
        }
    }
    if scan
        .functions
        .iter()
        .any(|&(start, end)| start <= cursor && cursor < end)
    {
        return "functions";
    }
    if let Some(hit) = scan.constructs.first() {
        return hit.key;
    }
    if assignment.is_some() {
        return "assignment";
    }
    if has_top_level_double_equals(input) {
        return "solve";
    }
    "quick_start"
}

fn has_top_level_double_equals(input: &str) -> bool {
    let Ok(tokens) = lex(input) else {
        return false;
    };
    let mut depth = 0usize;
    for token in &tokens {
        match token.kind {
            TokenKind::LParen | TokenKind::LBracket => depth += 1,
            TokenKind::RParen | TokenKind::RBracket => depth = depth.saturating_sub(1),
            TokenKind::DoubleEquals if depth == 0 => return true,
            _ => {}
        }
    }
    false
}

pub fn completions(prefix: &str, session_vars: &[String]) -> Vec<Completion> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    for &(text, detail) in registry::COMMANDS {
        if text.starts_with(prefix) && seen.insert(text.to_string()) {
            let (signature, description, example) = completion_metadata(text, detail);
            out.push(Completion {
                text: text.to_string(),
                detail,
                kind: CompletionKind::Command,
                signature,
                description,
                example,
            });
        }
    }
    for &(text, detail) in registry::FUNCTIONS {
        if text.starts_with(prefix) && seen.insert(text.to_string()) {
            let (signature, description, example) = completion_metadata(text, detail);
            out.push(Completion {
                text: text.to_string(),
                detail,
                kind: CompletionKind::Function,
                signature,
                description,
                example,
            });
        }
    }
    for &(text, detail) in registry::UNIT_KEYWORDS {
        if session_vars.iter().any(|var| var == text) {
            continue;
        }
        if text.starts_with(prefix) && seen.insert(text.to_string()) {
            let (signature, description, example) = completion_metadata(text, detail);
            out.push(Completion {
                text: text.to_string(),
                detail,
                kind: CompletionKind::Unit,
                signature,
                description,
                example,
            });
        }
    }
    for var in session_vars {
        if !var.is_empty() && var.starts_with(prefix) && seen.insert(var.clone()) {
            out.push(Completion {
                text: var.clone(),
                detail: "Session variable",
                kind: CompletionKind::Variable,
                signature: var.clone(),
                description: "Session variable",
                example: var.clone(),
            });
        }
    }

    out
}

struct CompletionMeta {
    text: &'static str,
    signature: &'static str,
    description: &'static str,
    example: &'static str,
}

/// Resolve completion signature/description/example for one vocabulary entry.
///
/// Commands and functions use the explicit metadata table below; unit keywords
/// use the shared registry detail plus their unit insertion example, with
/// `to`/`base` spelled as complete valid conversion inputs.
fn completion_metadata(text: &str, detail: &'static str) -> (String, &'static str, String) {
    if let Some(meta) = COMPLETION_METADATA.iter().find(|meta| meta.text == text) {
        return (
            meta.signature.to_string(),
            meta.description,
            meta.example.to_string(),
        );
    }
    if let Some(&(name, unit_detail)) = registry::UNIT_KEYWORDS
        .iter()
        .find(|(name, _)| *name == text)
    {
        let (signature, example) = match name {
            "to" => ("to <unit>", "5 m to ft".to_string()),
            "base" => ("to base", "5 m to base".to_string()),
            _ => (name, format!("5 {name}")),
        };
        return (signature.to_string(), unit_detail, example);
    }
    (text.to_string(), detail, String::new())
}

static COMPLETION_METADATA: &[CompletionMeta] = &[
    // Commands
    CompletionMeta {
        text: "int",
        signature: "int <integrand> d<var>",
        description: "Integrate an expression, optionally over bounds.",
        example: "int x^2 dx",
    },
    CompletionMeta {
        text: "d/dx",
        signature: "d/dx <expr>",
        description: "Differentiate an expression.",
        example: "d/dx sin(x)",
    },
    CompletionMeta {
        text: "lim",
        signature: "lim <var>-><target> <expr>",
        description: "Take the limit of an expression.",
        example: "lim x->0 sin(x)/x",
    },
    CompletionMeta {
        text: "sum",
        signature: "sum <expr>, <var>=<a>..<b>",
        description: "Sum a term over a range.",
        example: "sum n, n=1..10",
    },
    CompletionMeta {
        text: "prod",
        signature: "prod <expr>, <var>=<a>..<b>",
        description: "Multiply a term over a range.",
        example: "prod n, n=1..5",
    },
    CompletionMeta {
        text: "taylor",
        signature: "taylor(expr, x=a, n)",
        description: "Expand a truncated Taylor polynomial.",
        example: "taylor(sin(x))",
    },
    CompletionMeta {
        text: "solve",
        signature: "solve(equation, var)",
        description: "Solve an equation or linear system.",
        example: "solve(x^2 = 4, x)",
    },
    CompletionMeta {
        text: "simplify",
        signature: "simplify(expr)",
        description: "Simplify an algebraic or trigonometric expression.",
        example: "simplify(x + x)",
    },
    CompletionMeta {
        text: "factor",
        signature: "factor(expr)",
        description: "Factor a polynomial over the rationals.",
        example: "factor(x^2 - 1)",
    },
    CompletionMeta {
        text: "expand",
        signature: "expand(expr)",
        description: "Expand products and powers.",
        example: "expand((x+1)^2)",
    },
    CompletionMeta {
        text: "approx",
        signature: "approx(expr, digits?)",
        description: "Numerically approximate an expression.",
        example: "approx(pi)",
    },
    CompletionMeta {
        text: "nint",
        signature: "nint(expr, x=a..b)",
        description: "Numerically integrate a definite integral.",
        example: "nint(sin(x), x=0..pi)",
    },
    CompletionMeta {
        text: "find_root",
        signature: "find_root(expr, x=a..b)",
        description: "Find a bracketed root numerically.",
        example: "find_root(x^2 = 4, x=0..3)",
    },
    CompletionMeta {
        text: "nsolve",
        signature: "nsolve(equation, x=guess)",
        description: "Solve an equation from a starting guess.",
        example: "nsolve(cos(x) = x, x=0.7)",
    },
    CompletionMeta {
        text: "ode",
        signature: "ode(equation, y, x, ics...)",
        description: "Solve a supported ordinary differential equation.",
        example: "ode(y' = k*y, y, x)",
    },
    CompletionMeta {
        text: "pde",
        signature: "u_t + c*u_x == 0",
        description: "Solve first-order PDEs with suffix shorthand.",
        example: "u_t + c*u_x == 0",
    },
    CompletionMeta {
        text: "laplace",
        signature: "laplace(expr, t, s)",
        description: "Compute a Laplace transform.",
        example: "laplace(1, t, s)",
    },
    CompletionMeta {
        text: "inverse_laplace",
        signature: "inverse_laplace(expr, s, t)",
        description: "Compute an inverse Laplace transform.",
        example: "inverse_laplace(1/(s + a), s, t)",
    },
    CompletionMeta {
        text: "fourier",
        signature: "fourier(expr, x, k)",
        description: "Compute a Fourier transform.",
        example: "fourier(exp(-x^2), x, k)",
    },
    CompletionMeta {
        text: "inverse_fourier",
        signature: "inverse_fourier(expr, k, x)",
        description: "Compute an inverse Fourier transform.",
        example: "inverse_fourier(sqrt(pi)*exp(-k^2/4), k, x)",
    },
    CompletionMeta {
        text: "plot",
        signature: "plot(expr, x=a..b)",
        description: "Plot an expression over a variable range.",
        example: "plot(sin(x))",
    },
    CompletionMeta {
        text: "dot",
        signature: "dot(u, v)",
        description: "Vector dot product.",
        example: "dot([1,2,3], [x,y,z])",
    },
    CompletionMeta {
        text: "cross",
        signature: "cross(u, v)",
        description: "Vector cross product.",
        example: "cross([x,y,z], [1,2,3])",
    },
    CompletionMeta {
        text: "norm",
        signature: "norm(u)",
        description: "Euclidean norm of a vector.",
        example: "norm([1,2,3])",
    },
    CompletionMeta {
        text: "grad",
        signature: "grad(f, coords?)",
        description: "Gradient of a scalar field.",
        example: "grad(x^2*y + z^3, [x,y,z])",
    },
    CompletionMeta {
        text: "div",
        signature: "div(F, coords?)",
        description: "Divergence of a vector field.",
        example: "div([x^2*y, y*z, z^2], [x,y,z])",
    },
    CompletionMeta {
        text: "curl",
        signature: "curl(F, coords?)",
        description: "Curl of a vector field.",
        example: "curl([x^2*y, y*z, z^2], [x,y,z])",
    },
    CompletionMeta {
        text: "laplacian",
        signature: "laplacian(f, coords?)",
        description: "Laplacian of a scalar field.",
        example: "laplacian(x^2*y + z^3, [x,y,z])",
    },
    CompletionMeta {
        text: "det",
        signature: "det(M)",
        description: "Determinant of a square matrix.",
        example: "det([1, 2; 3, 4])",
    },
    CompletionMeta {
        text: "transpose",
        signature: "transpose(M)",
        description: "Matrix transpose.",
        example: "transpose([[1, 2], [3, 4]])",
    },
    CompletionMeta {
        text: "inverse",
        signature: "inverse(M)",
        description: "Inverse of a square matrix.",
        example: "inverse([[1, 2], [3, 4]])",
    },
    CompletionMeta {
        text: "rank",
        signature: "rank(M)",
        description: "Matrix rank.",
        example: "rank([[1, 2], [3, 4]])",
    },
    CompletionMeta {
        text: "trace",
        signature: "trace(M)",
        description: "Matrix trace.",
        example: "trace([[1, 2], [3, 4]])",
    },
    CompletionMeta {
        text: "rref",
        signature: "rref(M)",
        description: "Reduced row echelon form of a matrix.",
        example: "rref([[1, 2], [3, 4]])",
    },
    CompletionMeta {
        text: "eigenvalues",
        signature: "eigenvalues(M)",
        description: "Eigenvalues of a square matrix.",
        example: "eigenvalues([[2, -1], [-1, 2]])",
    },
    CompletionMeta {
        text: "eigenvectors",
        signature: "eigenvectors(M)",
        description: "Eigenvectors of a square matrix.",
        example: "eigenvectors([[2, -1], [-1, 2]])",
    },
    CompletionMeta {
        text: "charpoly",
        signature: "charpoly(M)",
        description: "Characteristic polynomial of a square matrix.",
        example: "charpoly([[2, -1], [-1, 2]])",
    },
    CompletionMeta {
        text: "sage:",
        signature: "sage: <Sage code>",
        description: "Send raw Sage code directly.",
        example: "sage: factor(x^2 - 1)",
    },
    // Functions and built-in constants
    CompletionMeta {
        text: "sin",
        signature: "sin(x)",
        description: "Sine.",
        example: "sin(x)",
    },
    CompletionMeta {
        text: "cos",
        signature: "cos(x)",
        description: "Cosine.",
        example: "cos(x)",
    },
    CompletionMeta {
        text: "tan",
        signature: "tan(x)",
        description: "Tangent.",
        example: "tan(x)",
    },
    CompletionMeta {
        text: "cot",
        signature: "cot(x)",
        description: "Cotangent.",
        example: "cot(x)",
    },
    CompletionMeta {
        text: "sec",
        signature: "sec(x)",
        description: "Secant.",
        example: "sec(x)",
    },
    CompletionMeta {
        text: "csc",
        signature: "csc(x)",
        description: "Cosecant.",
        example: "csc(x)",
    },
    CompletionMeta {
        text: "asin",
        signature: "asin(x)",
        description: "Inverse sine (Sage arcsin).",
        example: "asin(0.5)",
    },
    CompletionMeta {
        text: "arcsin",
        signature: "arcsin(x)",
        description: "Alias of asin.",
        example: "arcsin(0.5)",
    },
    CompletionMeta {
        text: "acos",
        signature: "acos(x)",
        description: "Inverse cosine (Sage arccos).",
        example: "acos(0.5)",
    },
    CompletionMeta {
        text: "arccos",
        signature: "arccos(x)",
        description: "Alias of acos.",
        example: "arccos(0.5)",
    },
    CompletionMeta {
        text: "atan",
        signature: "atan(x)",
        description: "Inverse tangent (Sage arctan).",
        example: "atan(1)",
    },
    CompletionMeta {
        text: "arctan",
        signature: "arctan(x)",
        description: "Alias of atan.",
        example: "arctan(1)",
    },
    CompletionMeta {
        text: "sinh",
        signature: "sinh(x)",
        description: "Hyperbolic sine.",
        example: "sinh(x)",
    },
    CompletionMeta {
        text: "cosh",
        signature: "cosh(x)",
        description: "Hyperbolic cosine.",
        example: "cosh(x)",
    },
    CompletionMeta {
        text: "tanh",
        signature: "tanh(x)",
        description: "Hyperbolic tangent.",
        example: "tanh(x)",
    },
    CompletionMeta {
        text: "ln",
        signature: "ln(x)",
        description: "Natural logarithm (Sage log).",
        example: "ln(e)",
    },
    CompletionMeta {
        text: "log",
        signature: "log(x)",
        description: "Natural logarithm.",
        example: "log(x)",
    },
    CompletionMeta {
        text: "exp",
        signature: "exp(x)",
        description: "Exponential function.",
        example: "exp(x)",
    },
    CompletionMeta {
        text: "sqrt",
        signature: "sqrt(x)",
        description: "Square root.",
        example: "sqrt(x^2 + 1)",
    },
    CompletionMeta {
        text: "abs",
        signature: "abs(x)",
        description: "Absolute value.",
        example: "abs(-3)",
    },
    CompletionMeta {
        text: "conjugate",
        signature: "conjugate(z)",
        description: "Complex conjugate.",
        example: "conjugate(3 + 4i)",
    },
    CompletionMeta {
        text: "conj",
        signature: "conj(z)",
        description: "Alias of conjugate.",
        example: "conj(3 + 4i)",
    },
    CompletionMeta {
        text: "real_part",
        signature: "real_part(z)",
        description: "Real part of a complex number.",
        example: "real_part(3 + 4i)",
    },
    CompletionMeta {
        text: "re",
        signature: "re(z)",
        description: "Alias of real_part.",
        example: "re(3 + 4i)",
    },
    CompletionMeta {
        text: "imag_part",
        signature: "imag_part(z)",
        description: "Imaginary part of a complex number.",
        example: "imag_part(3 + 4i)",
    },
    CompletionMeta {
        text: "im",
        signature: "im(z)",
        description: "Alias of imag_part.",
        example: "im(3 + 4i)",
    },
    CompletionMeta {
        text: "arg",
        signature: "arg(z)",
        description: "Argument of a complex number.",
        example: "arg(i)",
    },
    CompletionMeta {
        text: "polar",
        signature: "polar(r, theta)",
        description: "Polar phasor r e^{i theta}.",
        example: "polar(2, pi/3)",
    },
    CompletionMeta {
        text: "rect",
        signature: "rect(r, theta)",
        description: "Rectangular phasor r cos(theta) + i r sin(theta).",
        example: "rect(2, pi/3)",
    },
    CompletionMeta {
        text: "binom",
        signature: "binom(n, k)",
        description: "Binomial coefficient.",
        example: "binom(5, 2)",
    },
    CompletionMeta {
        text: "choose",
        signature: "choose(n, k)",
        description: "Alias of binom.",
        example: "choose(5, 2)",
    },
    CompletionMeta {
        text: "factorial",
        signature: "factorial(n)",
        description: "Factorial (also written n!).",
        example: "factorial(5)",
    },
    CompletionMeta {
        text: "multinomial",
        signature: "multinomial(k1, k2, ...)",
        description: "Multinomial coefficient.",
        example: "multinomial(3, 1, 2)",
    },
    CompletionMeta {
        text: "perm",
        signature: "perm(n, k)",
        description: "Falling factorial alias.",
        example: "perm(5, 2)",
    },
    CompletionMeta {
        text: "arrangements",
        signature: "arrangements(n, k)",
        description: "Alias of perm.",
        example: "arrangements(5, 2)",
    },
    CompletionMeta {
        text: "falling_factorial",
        signature: "falling_factorial(n, k)",
        description: "Falling factorial.",
        example: "falling_factorial(5, 2)",
    },
    CompletionMeta {
        text: "rising_factorial",
        signature: "rising_factorial(n, k)",
        description: "Rising factorial.",
        example: "rising_factorial(5, 2)",
    },
    CompletionMeta {
        text: "gamma",
        signature: "gamma(x)",
        description: "Gamma function (Greek γ stays a variable).",
        example: "gamma(5)",
    },
    CompletionMeta {
        text: "steps",
        signature: "steps(int <integrand> d<var>)",
        description: "Step-by-step integration walkthrough.",
        example: "steps(int x^2 dx)",
    },
    CompletionMeta {
        text: "normal",
        signature: "normal(mu, sigma, x)",
        description: "Normal probability density.",
        example: "normal(0, 1, x)",
    },
    CompletionMeta {
        text: "gaussian",
        signature: "gaussian(mu, sigma, x)",
        description: "Alias of normal probability density.",
        example: "gaussian(0, 1, 0)",
    },
    CompletionMeta {
        text: "normal_cdf",
        signature: "normal_cdf(mu, sigma, x)",
        description: "Normal cumulative distribution.",
        example: "normal_cdf(0, 1, 0)",
    },
    CompletionMeta {
        text: "normal_mean",
        signature: "normal_mean(mu, sigma)",
        description: "Mean of a normal distribution.",
        example: "normal_mean(0, 1)",
    },
    CompletionMeta {
        text: "normal_variance",
        signature: "normal_variance(mu, sigma)",
        description: "Variance of a normal distribution.",
        example: "normal_variance(0, 1)",
    },
    CompletionMeta {
        text: "normal_stddev",
        signature: "normal_stddev(mu, sigma)",
        description: "Standard deviation of a normal distribution.",
        example: "normal_stddev(0, 1)",
    },
    CompletionMeta {
        text: "binomial",
        signature: "binomial(n, p, k)",
        description: "Binomial probability mass.",
        example: "binomial(10, 1/2, 5)",
    },
    CompletionMeta {
        text: "binomial_cdf",
        signature: "binomial_cdf(n, p, k)",
        description: "Cumulative binomial probability.",
        example: "binomial_cdf(10, 1/2, 5)",
    },
    CompletionMeta {
        text: "binomial_mean",
        signature: "binomial_mean(n, p)",
        description: "Mean of a binomial distribution.",
        example: "binomial_mean(10, 1/2)",
    },
    CompletionMeta {
        text: "binomial_variance",
        signature: "binomial_variance(n, p)",
        description: "Variance of a binomial distribution.",
        example: "binomial_variance(10, 1/2)",
    },
    CompletionMeta {
        text: "binomial_stddev",
        signature: "binomial_stddev(n, p)",
        description: "Standard deviation of a binomial distribution.",
        example: "binomial_stddev(10, 1/2)",
    },
    CompletionMeta {
        text: "poisson",
        signature: "poisson(lambda, k)",
        description: "Poisson probability mass.",
        example: "poisson(2, 3)",
    },
    CompletionMeta {
        text: "poisson_cdf",
        signature: "poisson_cdf(lambda, k)",
        description: "Cumulative Poisson probability.",
        example: "poisson_cdf(2, 3)",
    },
    CompletionMeta {
        text: "poisson_mean",
        signature: "poisson_mean(lambda)",
        description: "Mean of a Poisson distribution.",
        example: "poisson_mean(2)",
    },
    CompletionMeta {
        text: "poisson_variance",
        signature: "poisson_variance(lambda)",
        description: "Variance of a Poisson distribution.",
        example: "poisson_variance(2)",
    },
    CompletionMeta {
        text: "poisson_stddev",
        signature: "poisson_stddev(lambda)",
        description: "Standard deviation of a Poisson distribution.",
        example: "poisson_stddev(2)",
    },
    CompletionMeta {
        text: "exponential",
        signature: "exponential(lambda, x)",
        description: "Exponential probability density.",
        example: "exponential(2, x)",
    },
    CompletionMeta {
        text: "exponential_cdf",
        signature: "exponential_cdf(lambda, x)",
        description: "Cumulative exponential probability.",
        example: "exponential_cdf(2, 1)",
    },
    CompletionMeta {
        text: "exponential_mean",
        signature: "exponential_mean(lambda)",
        description: "Mean of an exponential distribution.",
        example: "exponential_mean(2)",
    },
    CompletionMeta {
        text: "exponential_variance",
        signature: "exponential_variance(lambda)",
        description: "Variance of an exponential distribution.",
        example: "exponential_variance(2)",
    },
    CompletionMeta {
        text: "exponential_stddev",
        signature: "exponential_stddev(lambda)",
        description: "Standard deviation of an exponential distribution.",
        example: "exponential_stddev(2)",
    },
    CompletionMeta {
        text: "uniform",
        signature: "uniform(a, b, x)",
        description: "Uniform probability density.",
        example: "uniform(0, 2, 1)",
    },
    CompletionMeta {
        text: "uniform_cdf",
        signature: "uniform_cdf(a, b, x)",
        description: "Cumulative uniform probability.",
        example: "uniform_cdf(0, 2, 1)",
    },
    CompletionMeta {
        text: "uniform_mean",
        signature: "uniform_mean(a, b)",
        description: "Mean of a uniform distribution.",
        example: "uniform_mean(0, 2)",
    },
    CompletionMeta {
        text: "uniform_variance",
        signature: "uniform_variance(a, b)",
        description: "Variance of a uniform distribution.",
        example: "uniform_variance(0, 2)",
    },
    CompletionMeta {
        text: "uniform_stddev",
        signature: "uniform_stddev(a, b)",
        description: "Standard deviation of a uniform distribution.",
        example: "uniform_stddev(0, 2)",
    },
    CompletionMeta {
        text: "geometric",
        signature: "geometric(p, k)",
        description: "Geometric probability mass.",
        example: "geometric(1/2, 3)",
    },
    CompletionMeta {
        text: "geometric_cdf",
        signature: "geometric_cdf(p, k)",
        description: "Cumulative geometric probability.",
        example: "geometric_cdf(1/2, 3)",
    },
    CompletionMeta {
        text: "geometric_mean",
        signature: "geometric_mean(p)",
        description: "Mean of a geometric distribution.",
        example: "geometric_mean(1/2)",
    },
    CompletionMeta {
        text: "geometric_variance",
        signature: "geometric_variance(p)",
        description: "Variance of a geometric distribution.",
        example: "geometric_variance(1/2)",
    },
    CompletionMeta {
        text: "geometric_stddev",
        signature: "geometric_stddev(p)",
        description: "Standard deviation of a geometric distribution.",
        example: "geometric_stddev(1/2)",
    },
    CompletionMeta {
        text: "mean",
        signature: "mean(v)",
        description: "Arithmetic mean of a list.",
        example: "mean([1, 2, 3, 4])",
    },
    CompletionMeta {
        text: "variance",
        signature: "variance(v)",
        description: "Population variance (1/n).",
        example: "variance([1, 2, 3, 4])",
    },
    CompletionMeta {
        text: "stddev",
        signature: "stddev(v)",
        description: "Population standard deviation (1/n).",
        example: "stddev([1, 2, 3, 4])",
    },
    CompletionMeta {
        text: "boltzmann",
        signature: "boltzmann(E, T)",
        description: "Boltzmann factor exp(-E/T).",
        example: "boltzmann(1, 2)",
    },
    CompletionMeta {
        text: "fermi_dirac",
        signature: "fermi_dirac(E, mu, T)",
        description: "Fermi-Dirac distribution.",
        example: "fermi_dirac(0, 0, 1)",
    },
    CompletionMeta {
        text: "bose_einstein",
        signature: "bose_einstein(E, mu, T)",
        description: "Bose-Einstein distribution.",
        example: "bose_einstein(2, 0, 1)",
    },
    CompletionMeta {
        text: "maxwell_boltzmann",
        signature: "maxwell_boltzmann(m, T, v)",
        description: "Maxwell-Boltzmann speed density.",
        example: "maxwell_boltzmann(1, 2, 3)",
    },
    CompletionMeta {
        text: "partition",
        signature: "partition(levels, T)",
        description: "Particle partition function.",
        example: "partition([[0, 1], [1, 3]], 2)",
    },
    CompletionMeta {
        text: "unit",
        signature: "unit(m)",
        description: "Explicit unit quantity, e.g. unit(m) is 1 m.",
        example: "unit(m)",
    },
    CompletionMeta {
        text: "pi",
        signature: "pi",
        description: "Constant pi (ratio of circumference to diameter).",
        example: "pi",
    },
    CompletionMeta {
        text: "e",
        signature: "e",
        description: "Euler's number, the base of the natural logarithm.",
        example: "e",
    },
    CompletionMeta {
        text: "inf",
        signature: "inf",
        description: "Positive infinity (Sage oo).",
        example: "inf",
    },
    CompletionMeta {
        text: "oo",
        signature: "oo",
        description: "Positive infinity alias.",
        example: "oo",
    },
    CompletionMeta {
        text: "infinity",
        signature: "infinity",
        description: "Positive infinity alias.",
        example: "infinity",
    },
    CompletionMeta {
        text: "golden_ratio",
        signature: "golden_ratio",
        description: "Golden ratio phi = (1 + sqrt(5))/2.",
        example: "golden_ratio",
    },
    CompletionMeta {
        text: "euler_gamma",
        signature: "euler_gamma",
        description: "Euler-Mascheroni constant gamma_E.",
        example: "euler_gamma",
    },
    CompletionMeta {
        text: "catalan",
        signature: "catalan",
        description: "Catalan's constant G.",
        example: "catalan",
    },
    CompletionMeta {
        text: "log2",
        signature: "log2",
        description: "Natural logarithm of 2.",
        example: "log2",
    },
    CompletionMeta {
        text: "khinchin",
        signature: "khinchin",
        description: "Khinchin's constant K_0.",
        example: "khinchin",
    },
    CompletionMeta {
        text: "glaisher",
        signature: "glaisher",
        description: "Glaisher-Kinkelin constant A.",
        example: "glaisher",
    },
    CompletionMeta {
        text: "twinprime",
        signature: "twinprime",
        description: "Twin prime constant C_2.",
        example: "twinprime",
    },
    CompletionMeta {
        text: "mertens",
        signature: "mertens",
        description: "Meissel-Mertens constant B_1.",
        example: "mertens",
    },
    CompletionMeta {
        text: "i",
        signature: "i",
        description: "Imaginary unit i with i^2 = -1.",
        example: "i",
    },
    CompletionMeta {
        text: "I",
        signature: "I",
        description: "Imaginary unit alias of i.",
        example: "I",
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ConstructHit {
    start: usize,
    end: usize,
    key: &'static str,
}

/// Shared unit-context classification for completion ranking and popups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitContextKind {
    /// Inside an unclosed `unit(` argument.
    UnitCall,
    /// Quantity suffix after a numeric literal or unit continuation.
    QuantitySuffix,
    /// Conversion target after `to ` / `-> ` with trailing whitespace.
    ConversionTarget,
}

/// Detailed unit trigger span and query captured from the input prefix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitContext {
    pub kind: UnitContextKind,
    /// Byte offset where the selected unit replacement begins.
    pub replace_start: usize,
    /// Partial unit query before the cursor.
    pub query: String,
    /// Left-hand conversion expression text when `kind` is `ConversionTarget`.
    pub left_expression: Option<String>,
}

/// Classify whether `cursor_byte` is in a shared unit context.
pub fn unit_context_at(input: &str, cursor_byte: usize) -> Option<UnitContextKind> {
    unit_context_details(input, cursor_byte).map(|context| context.kind)
}

/// Return the active unit trigger span, query, and conversion left expression.
pub fn unit_context_details(input: &str, cursor_byte: usize) -> Option<UnitContext> {
    let cursor = clamp_cursor_down(input, cursor_byte);
    let prefix = &input[..cursor];
    if let Some(context) = conversion_unit_context(prefix) {
        return Some(context);
    }
    if let Some(context) = unit_call_context(prefix) {
        return Some(context);
    }
    if let Some(context) = quantity_unit_context(prefix, cursor) {
        return Some(context);
    }
    numeric_literal_unit_context(prefix, cursor)
}

fn clamp_cursor_down(input: &str, cursor_byte: usize) -> usize {
    let mut cursor = cursor_byte.min(input.len());
    while cursor > 0 && !input.is_char_boundary(cursor) {
        cursor -= 1;
    }
    cursor
}

fn conversion_unit_context(prefix: &str) -> Option<UnitContext> {
    let tokens = lex(prefix).ok()?;
    for token in tokens.iter().rev() {
        let is_to = matches!(&token.kind, TokenKind::Ident(name) if name == "to");
        let is_arrow = matches!(token.kind, TokenKind::Arrow);
        if !is_to && !is_arrow {
            continue;
        }
        let tail = &prefix[token.span.end..];
        let first = tail.chars().next()?;
        if !first.is_whitespace() {
            continue;
        }
        let leading_whitespace = tail.len() - tail.trim_start().len();
        let partial = &tail[leading_whitespace..];
        if partial.chars().any(char::is_whitespace) {
            continue;
        }
        if let Some(ch) = partial.chars().next() {
            if !is_unit_partial_start(ch) {
                continue;
            }
        }
        if partial
            .chars()
            .any(|ch| matches!(ch, '#' | '=' | ',' | ';' | '!' | '[' | ']'))
        {
            continue;
        }
        let left = prefix[..token.span.start].trim();
        if left.is_empty() {
            continue;
        }
        if !matches!(parse(left), Ok(Calculation::Expression(_))) {
            continue;
        }
        let replace_start = token.span.end + leading_whitespace;
        return Some(UnitContext {
            kind: UnitContextKind::ConversionTarget,
            replace_start,
            query: partial.to_string(),
            left_expression: Some(left.to_string()),
        });
    }
    None
}

fn is_unit_partial_start(ch: char) -> bool {
    ch.is_alphabetic() || matches!(ch, '_' | '°' | 'µ' | 'Ω' | 'Å')
}

fn unit_call_context(prefix: &str) -> Option<UnitContext> {
    let tokens = lex(prefix).ok()?;
    let mut found_open = None;
    for index in 0..tokens.len() {
        if !matches!(&tokens[index].kind, TokenKind::Ident(name) if name == "unit") {
            continue;
        }
        let Some(open) = tokens.get(index + 1) else {
            continue;
        };
        if !matches!(open.kind, TokenKind::LParen) {
            continue;
        }
        let mut depth = 0usize;
        let mut closed = false;
        for token in &tokens[index + 1..] {
            match token.kind {
                TokenKind::LParen => depth += 1,
                TokenKind::RParen => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        closed = true;
                        break;
                    }
                }
                _ => {}
            }
        }
        if !closed {
            found_open = Some(open.span.end);
        }
    }
    let open_end = found_open?;
    let argument = &prefix[open_end..];
    let leading_whitespace = argument.len() - argument.trim_start().len();
    let query = argument.trim().to_string();
    Some(UnitContext {
        kind: UnitContextKind::UnitCall,
        replace_start: open_end + leading_whitespace,
        query,
        left_expression: None,
    })
}

fn quantity_unit_context(prefix: &str, cursor: usize) -> Option<UnitContext> {
    let spans = quantity_suffix_spans(prefix);
    for (start, end) in spans {
        if start >= cursor || end > cursor {
            continue;
        }
        let tail = &prefix[end..cursor];
        if !tail
            .chars()
            .all(|ch| ch.is_whitespace() || matches!(ch, '/' | '*' | '^' | '·' | '('))
        {
            continue;
        }
        let (query, replace_start) = trailing_partial(prefix, end, cursor);
        return Some(UnitContext {
            kind: UnitContextKind::QuantitySuffix,
            replace_start,
            query,
            left_expression: None,
        });
    }
    None
}

fn trailing_partial(prefix: &str, start: usize, cursor: usize) -> (String, usize) {
    let tail = &prefix[start..cursor];
    let trimmed = tail.trim_end();
    let partial_start = trimmed
        .rfind(|ch: char| ch.is_whitespace() || matches!(ch, '/' | '*' | '^' | '·' | '('))
        .map(|index| index + 1)
        .unwrap_or(0);
    let partial = trimmed[partial_start..].to_string();
    let replace_start = if partial.is_empty() {
        cursor
    } else {
        start + partial_start
    };
    (partial, replace_start)
}

fn numeric_literal_unit_context(prefix: &str, cursor: usize) -> Option<UnitContext> {
    let tokens = lex(prefix).ok()?;
    for token in tokens.iter().rev() {
        if !matches!(token.kind, TokenKind::Number(_)) {
            continue;
        }
        let tail = &prefix[token.span.end..cursor];
        if tail.is_empty() {
            return Some(UnitContext {
                kind: UnitContextKind::QuantitySuffix,
                replace_start: cursor,
                query: String::new(),
                left_expression: None,
            });
        }
        if !tail.chars().next().is_some_and(char::is_whitespace) {
            continue;
        }
        let leading_whitespace = tail.len() - tail.trim_start().len();
        let partial = &tail[leading_whitespace..];
        if partial.chars().any(char::is_whitespace) {
            continue;
        }
        if let Some(ch) = partial.chars().next() {
            if !is_unit_partial_start(ch) {
                continue;
            }
        }
        if partial
            .chars()
            .any(|ch| matches!(ch, '#' | '=' | ',' | ';' | '!' | '[' | ']'))
        {
            continue;
        }
        return Some(UnitContext {
            kind: UnitContextKind::QuantitySuffix,
            replace_start: token.span.end + leading_whitespace,
            query: partial.to_string(),
            left_expression: None,
        });
    }
    None
}

fn quantity_suffix_spans(input: &str) -> Vec<(usize, usize)> {
    let Ok(tokens) = lex(input) else {
        return Vec::new();
    };
    let mut spans = Vec::new();
    for index in 0..tokens.len().saturating_sub(1) {
        if !matches!(tokens[index].kind, TokenKind::Number(_)) {
            continue;
        }
        let unit_token = &tokens[index + 1];
        if !matches!(unit_token.kind, TokenKind::Ident(_))
            || !unit_lexeme_canonicalizes(&unit_token.lexeme)
        {
            continue;
        }
        if matches!(
            tokens.get(index + 2).map(|next| &next.kind),
            Some(TokenKind::LParen)
        ) {
            continue;
        }
        spans.push((tokens[index].span.start, unit_token.span.end));
    }
    spans
}

#[derive(Debug, Default)]
pub(super) struct ScanResult {
    constructs: Vec<ConstructHit>,
    functions: Vec<(usize, usize)>,
}

pub(super) fn clamp_cursor(input: &str, cursor_byte: usize) -> usize {
    let mut cursor = cursor_byte.min(input.len());
    while cursor < input.len() && !input.is_char_boundary(cursor) {
        cursor += 1;
    }
    cursor
}

pub(super) fn scan_input(input: &str) -> ScanResult {
    let mut constructs = scan_vector_literals(input);
    if let Some(hit) = pde_equation_hit(input) {
        constructs.push(hit);
    }
    let mut result = ScanResult {
        constructs,
        functions: Vec::new(),
    };
    let mut i = 0;

    while i < input.len() {
        let ch = input[i..].chars().next().expect("index is within input");
        if ch == '#' {
            let start = i;
            let mut end = i + 1;
            while end < input.len() {
                let next = input[end..].chars().next().expect("index is within input");
                if next.is_ascii_alphanumeric() || next == '_' {
                    end += next.len_utf8();
                } else {
                    break;
                }
            }
            if end > start + 1 {
                result.constructs.push(ConstructHit {
                    start,
                    end,
                    key: "constants",
                });
                i = end;
            } else {
                i += 1;
            }
            continue;
        }
        if !is_ident_start(ch) {
            i += ch.len_utf8();
            continue;
        }

        if let Some(end) = match_derivative(input, i) {
            result.constructs.push(ConstructHit {
                start: i,
                end,
                key: "derivative",
            });
            i = end;
            continue;
        }

        let start = i;
        let mut end = i + ch.len_utf8();
        while end < input.len() {
            let next = input[end..].chars().next().expect("index is within input");
            if is_ident_continue(next) {
                end += next.len_utf8();
            } else {
                break;
            }
        }

        let normalized = normalize_word(&input[start..end]);
        let mut prime_end = end;
        while input[prime_end..].starts_with('\'') {
            prime_end += 1;
        }
        if prime_end > end {
            result.constructs.push(ConstructHit {
                start,
                end: prime_end,
                key: "ode",
            });
            i = prime_end;
            continue;
        }
        if normalized == "solve" {
            if let Some(system_end) = system_solve_end(input, end) {
                result.constructs.push(ConstructHit {
                    start,
                    end: system_end,
                    key: "matrices",
                });
                i = end;
                continue;
            }
        }
        if let Some(key) = construct_key(&normalized) {
            result.constructs.push(ConstructHit { start, end, key });
        } else if is_function_word(&normalized) {
            result.functions.push((start, end));
        }

        i = end;
    }

    result.constructs.extend(scan_unit_constructs(input));
    result.constructs.sort_by_key(|hit| (hit.start, hit.end));
    result
}

/// Detect explicit unit contexts without misclassifying bare identifiers:
/// `unit(...)` calls, quantity suffixes after numeric literals, and `to`/`->`
/// conversions whose target is a unit expression, `base`, or `optimal`.
fn scan_unit_constructs(input: &str) -> Vec<ConstructHit> {
    let Ok(tokens) = lex(input) else {
        return Vec::new();
    };
    if tokens.is_empty() {
        return Vec::new();
    }

    let mut hits = Vec::new();

    // `unit(...)` call spans (through the matching close paren, or EOF while
    // the call is still being typed).
    for (index, token) in tokens.iter().enumerate() {
        if matches!(&token.kind, TokenKind::Ident(name) if name == "unit")
            && matches!(
                tokens.get(index + 1).map(|next| &next.kind),
                Some(TokenKind::LParen)
            )
        {
            hits.push(ConstructHit {
                start: token.span.start,
                end: unit_call_end(&tokens, index + 1, input),
                key: "units",
            });
        }
    }

    // Quantity suffixes: a numeric literal immediately followed by a known
    // unit atom (excluding function-call lookahead such as `2 sec(x)`).
    for index in 0..tokens.len().saturating_sub(1) {
        if !matches!(tokens[index].kind, TokenKind::Number(_)) {
            continue;
        }
        let unit_token = &tokens[index + 1];
        if !matches!(unit_token.kind, TokenKind::Ident(_))
            || !unit_lexeme_canonicalizes(&unit_token.lexeme)
        {
            continue;
        }
        if matches!(
            tokens.get(index + 2).map(|next| &next.kind),
            Some(TokenKind::LParen)
        ) {
            continue;
        }
        hits.push(ConstructHit {
            start: tokens[index].span.start,
            end: unit_token.span.end,
            key: "units",
        });
    }

    let starts_with_lim = tokens
        .first()
        .is_some_and(|token| matches!(&token.kind, TokenKind::Ident(name) if name == "lim"));
    for (index, token) in tokens.iter().enumerate() {
        let is_to = matches!(&token.kind, TokenKind::Ident(name) if name == "to");
        let is_arrow = matches!(token.kind, TokenKind::Arrow);
        if (!is_to && !is_arrow) || (is_arrow && starts_with_lim) {
            continue;
        }
        if conversion_target_after(&tokens, index) {
            hits.push(ConstructHit {
                start: token.span.start,
                end: input.len().saturating_add(1),
                key: "units",
            });
        }
    }

    hits
}

fn unit_call_end(tokens: &[Token], open_index: usize, input: &str) -> usize {
    let mut depth = 0usize;
    for token in &tokens[open_index..] {
        match token.kind {
            TokenKind::LParen => depth += 1,
            TokenKind::RParen => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return token.span.end;
                }
            }
            _ => {}
        }
    }
    input.len().saturating_add(1)
}

fn unit_lexeme_canonicalizes(lexeme: &str) -> bool {
    if canonicalize_unit_spelling(lexeme).is_some() {
        return true;
    }
    let base = lexeme.trim_end_matches(|ch: char| ch.is_ascii_digit());
    base.len() < lexeme.len() && canonicalize_unit_spelling(base).is_some()
}

fn conversion_target_after(tokens: &[Token], keyword_index: usize) -> bool {
    let mut target_index = keyword_index + 1;
    while matches!(
        tokens.get(target_index).map(|token| &token.kind),
        Some(TokenKind::LParen)
    ) {
        target_index += 1;
    }
    let Some(target) = tokens.get(target_index) else {
        return false;
    };
    if !matches!(target.kind, TokenKind::Ident(_)) {
        return false;
    }
    if target.lexeme == "base" || target.lexeme == "optimal" {
        return true;
    }
    unit_lexeme_canonicalizes(&target.lexeme)
}

pub(super) fn pde_equation_hit(input: &str) -> Option<ConstructHit> {
    let leading = input.len() - input.trim_start().len();
    let mut depth = 0usize;
    let mut i = 0;
    let mut has_double_equals = false;
    let mut has_prime = false;
    while i < input.len() {
        let ch = input[i..].chars().next().expect("index is within input");
        match ch {
            '(' | '[' => {
                depth += 1;
                i += ch.len_utf8();
            }
            ')' | ']' => {
                depth = depth.saturating_sub(1);
                i += ch.len_utf8();
            }
            '\'' if depth == 0 => {
                has_prime = true;
                i += 1;
            }
            '=' if depth == 0 && input[i..].starts_with("==") => {
                has_double_equals = true;
                i += 2;
            }
            _ => i += ch.len_utf8(),
        }
    }
    if !has_double_equals || has_prime {
        return None;
    }
    let mut i = 0;
    while i < input.len() {
        let ch = input[i..].chars().next().expect("index is within input");
        if !is_ident_start(ch) {
            i += ch.len_utf8();
            continue;
        }
        let start = i;
        i += ch.len_utf8();
        while i < input.len() {
            let next = input[i..].chars().next().expect("index is within input");
            if is_ident_continue(next) {
                i += next.len_utf8();
            } else {
                break;
            }
        }
        let normalized = normalize_word(&input[start..i]);
        if let Some((base, suffix)) = normalized.split_once('_') {
            if !base.is_empty()
                && !base.contains('_')
                && !suffix.is_empty()
                && suffix
                    .chars()
                    .all(|letter| matches!(letter, 'x' | 'y' | 'z' | 't'))
            {
                return Some(ConstructHit {
                    start: leading,
                    end: input.len().saturating_add(1),
                    key: "pde",
                });
            }
        }
    }
    None
}

pub(super) fn scan_vector_literals(input: &str) -> Vec<ConstructHit> {
    let mut hits = Vec::new();
    let mut stack = Vec::new();
    for (idx, ch) in input.char_indices() {
        match ch {
            '[' => stack.push(idx),
            ']' => {
                if let Some(start) = stack.pop() {
                    let key = if bracket_is_matrix(input, start, idx) {
                        "matrices"
                    } else {
                        "vectors"
                    };
                    hits.push(ConstructHit {
                        start,
                        end: idx + ch.len_utf8(),
                        key,
                    });
                }
            }
            _ => {}
        }
    }
    // While editing, an unmatched `[` still counts as a vector/matrix literal
    // through the end of the input (inclusive of a cursor at EOF).
    let open_end = input.len().saturating_add(1);
    for start in stack {
        let rest = &input[start + 1..];
        let key = if rest.trim_start().starts_with('[') || has_top_level_semicolon(rest) {
            "matrices"
        } else {
            "vectors"
        };
        hits.push(ConstructHit {
            start,
            end: open_end,
            key,
        });
    }
    hits
}

pub(super) fn bracket_is_matrix(input: &str, start: usize, close: usize) -> bool {
    let inner = &input[start + 1..close];
    inner.trim_start().starts_with('[') || has_top_level_semicolon(inner)
}

fn has_top_level_semicolon(inner: &str) -> bool {
    let mut depth = 0usize;
    for ch in inner.chars() {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            ';' if depth == 0 => return true,
            _ => {}
        }
    }
    false
}

pub(super) fn system_solve_end(input: &str, word_end: usize) -> Option<usize> {
    let mut chars = input[word_end..].char_indices().peekable();
    while let Some(&(_, ch)) = chars.peek() {
        if ch.is_whitespace() {
            chars.next();
        } else {
            break;
        }
    }
    let (paren_offset, ch) = chars.next()?;
    if ch != '(' {
        return None;
    }
    let open_paren = word_end + paren_offset;
    let mut rest = input[open_paren + 1..].chars().peekable();
    while let Some(&ch) = rest.peek() {
        if ch.is_whitespace() {
            rest.next();
        } else {
            break;
        }
    }
    if rest.peek() != Some(&'[') {
        return None;
    }
    let mut depth = 0usize;
    for (offset, ch) in input[open_paren..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(open_paren + offset + ch.len_utf8());
                }
            }
            _ => {}
        }
    }
    Some(input.len().saturating_add(1))
}

pub(super) fn top_level_constant_declaration(input: &str) -> Option<(usize, usize)> {
    let trimmed = input.trim_start();
    let leading = input.len() - trimmed.len();
    let trimmed_end = input.trim_end().len();

    let mut chars = trimmed.char_indices();
    let (_, first) = chars.next()?;
    if !is_ident_start(first) {
        return None;
    }

    let mut name_end = first.len_utf8();
    for (idx, ch) in chars {
        if is_ident_continue(ch) {
            name_end = idx + ch.len_utf8();
        } else {
            break;
        }
    }

    let after = trimmed[name_end..].trim_start();
    let rest = after.strip_prefix('=')?;
    if rest.trim() == "const" {
        Some((leading, trimmed_end))
    } else {
        None
    }
}

pub(super) fn top_level_assignment(input: &str) -> Option<(usize, usize)> {
    let trimmed = input.trim_start();
    let leading = input.len() - trimmed.len();

    let mut chars = trimmed.char_indices();
    let (_, first) = chars.next()?;
    if !is_ident_start(first) {
        return None;
    }

    let mut name_end = first.len_utf8();
    for (idx, ch) in chars {
        if is_ident_continue(ch) {
            name_end = idx + ch.len_utf8();
        } else {
            break;
        }
    }

    let after = trimmed[name_end..].trim_start();
    let rest = after.strip_prefix('=')?;
    if rest.starts_with('=') {
        None
    } else {
        Some((leading, leading + name_end))
    }
}

pub(super) fn match_derivative(input: &str, start: usize) -> Option<usize> {
    if input[..start]
        .chars()
        .next_back()
        .is_some_and(is_ident_continue)
    {
        return None;
    }
    let rest = input.get(start..)?;
    let after = rest.strip_prefix("d/d")?;

    match after.chars().next() {
        None => Some(start + 3),
        Some(ch) if is_differential_var_char(ch) => {
            let end = start + 3 + ch.len_utf8();
            if input[end..].chars().next().is_some_and(is_ident_continue) {
                None
            } else {
                Some(end)
            }
        }
        Some(ch) if is_ident_continue(ch) => None,
        Some(_) => Some(start + 3),
    }
}

pub(super) fn is_differential_var_char(ch: char) -> bool {
    ch.is_ascii_alphabetic() || matches!(ch, 'α'..='ω')
}

pub(super) fn construct_key(normalized: &str) -> Option<&'static str> {
    match normalized {
        "int" | "steps" => Some("int"),
        "lim" => Some("limit"),
        "sum" => Some("sum"),
        "prod" => Some("prod"),
        "taylor" => Some("taylor"),
        "solve" => Some("solve"),
        "simplify" => Some("simplify"),
        "factor" => Some("factor"),
        "expand" => Some("expand"),
        "approx" => Some("approx"),
        "plot" => Some("plot"),
        "nint" | "find_root" | "nsolve" => Some("numerics"),
        "ode" => Some("ode"),
        "pde" => Some("pde"),
        "unit" => Some("units"),
        "laplace" | "inverse_laplace" | "fourier" | "inverse_fourier" => Some("transforms"),
        "dot" | "cross" | "norm" | "grad" | "div" | "curl" | "laplacian" => Some("vectors"),
        "det" | "transpose" | "inverse" | "rank" | "trace" | "rref" | "eigenvalues"
        | "eigenvectors" | "charpoly" => Some("matrices"),
        "conjugate" | "conj" | "real_part" | "re" | "imag_part" | "im" | "arg" | "polar"
        | "rect" | "i" | "I" => Some("complex"),
        "binom" | "choose" | "factorial" | "multinomial" | "perm" | "arrangements"
        | "falling_factorial" | "rising_factorial" | "gamma" => Some("combinatorics"),
        "normal"
        | "gaussian"
        | "normal_cdf"
        | "normal_mean"
        | "normal_variance"
        | "normal_stddev"
        | "binomial"
        | "binomial_cdf"
        | "binomial_mean"
        | "binomial_variance"
        | "binomial_stddev"
        | "poisson"
        | "poisson_cdf"
        | "poisson_mean"
        | "poisson_variance"
        | "poisson_stddev"
        | "exponential"
        | "exponential_cdf"
        | "exponential_mean"
        | "exponential_variance"
        | "exponential_stddev"
        | "uniform"
        | "uniform_cdf"
        | "uniform_mean"
        | "uniform_variance"
        | "uniform_stddev"
        | "geometric"
        | "geometric_cdf"
        | "geometric_mean"
        | "geometric_variance"
        | "geometric_stddev" => Some("distributions"),
        "mean" | "variance" | "stddev" | "boltzmann" | "fermi_dirac" | "bose_einstein"
        | "maxwell_boltzmann" | "partition" => Some("statmech"),
        "pi" | "e" | "inf" | "oo" | "infinity" | "golden_ratio" | "euler_gamma" | "catalan"
        | "log2" | "khinchin" | "glaisher" | "twinprime" | "mertens" => Some("constants"),
        _ => None,
    }
}

pub(super) fn is_function_word(normalized: &str) -> bool {
    registry::FUNCTIONS
        .iter()
        .any(|(name, _)| *name == normalized)
}

pub(super) fn is_ident_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_' || is_ident_greek(ch)
}

pub(super) fn is_ident_continue(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || is_ident_greek(ch)
}

pub(super) fn is_ident_greek(ch: char) -> bool {
    matches!(ch, 'α'..='ω' | 'Σ' | '∏' | '∞')
}

pub(super) fn normalize_word(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    for ch in word.chars() {
        match ch {
            'α' => out.push_str("alpha"),
            'β' => out.push_str("beta"),
            'γ' => out.push_str("gamma"),
            'δ' => out.push_str("delta"),
            'ε' => out.push_str("epsilon"),
            'ζ' => out.push_str("zeta"),
            'η' => out.push_str("eta"),
            'θ' => out.push_str("theta"),
            'ι' => out.push_str("iota"),
            'κ' => out.push_str("kappa"),
            'λ' => out.push_str("lambda"),
            'μ' => out.push_str("mu"),
            'ν' => out.push_str("nu"),
            'ξ' => out.push_str("xi"),
            'ο' => out.push_str("omicron"),
            'π' => out.push_str("pi"),
            'ρ' => out.push_str("rho"),
            'σ' | 'ς' => out.push_str("sigma"),
            'τ' => out.push_str("tau"),
            'υ' => out.push_str("upsilon"),
            'φ' => out.push_str("phi"),
            'χ' => out.push_str("chi"),
            'ψ' => out.push_str("psi"),
            'ω' => out.push_str("omega"),
            'Σ' => out.push_str("sum"),
            '∏' => out.push_str("prod"),
            '∞' => out.push_str("inf"),
            _ => out.push(ch),
        }
    }
    out
}
