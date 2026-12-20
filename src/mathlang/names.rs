//! Shared vocabulary of friendly and worker/lowering names.
//!
//! This is the single source of truth for names that must not be declared as
//! symbolic constants because they are friendly functions/commands/constants,
//! worker-injected names, or Sage targets emitted by friendly lowering. Tests
//! in this module and in `help`/`sage` check that the worker, help registry,
//! and lowering target lists stay within this vocabulary.

/// Friendly function names (canonical names and accepted aliases).
pub const FRIENDLY_FUNCTIONS: &[&str] = &[
    "sin",
    "cos",
    "tan",
    "cot",
    "sec",
    "csc",
    "asin",
    "arcsin",
    "acos",
    "arccos",
    "atan",
    "arctan",
    "sinh",
    "cosh",
    "tanh",
    "ln",
    "log",
    "exp",
    "sqrt",
    "abs",
    "conjugate",
    "conj",
    "real_part",
    "re",
    "imag_part",
    "im",
    "arg",
    "polar",
    "rect",
    "binom",
    "choose",
    "factorial",
    "multinomial",
    "perm",
    "arrangements",
    "falling_factorial",
    "rising_factorial",
    "normal",
    "gaussian",
    "normal_cdf",
    "normal_mean",
    "normal_variance",
    "normal_stddev",
    "binomial",
    "binomial_cdf",
    "binomial_mean",
    "binomial_variance",
    "binomial_stddev",
    "poisson",
    "poisson_cdf",
    "poisson_mean",
    "poisson_variance",
    "poisson_stddev",
    "exponential",
    "exponential_cdf",
    "exponential_mean",
    "exponential_variance",
    "exponential_stddev",
    "uniform",
    "uniform_cdf",
    "uniform_mean",
    "uniform_variance",
    "uniform_stddev",
    "geometric",
    "geometric_cdf",
    "geometric_mean",
    "geometric_variance",
    "geometric_stddev",
    "mean",
    "variance",
    "stddev",
    "boltzmann",
    "fermi_dirac",
    "bose_einstein",
    "maxwell_boltzmann",
    "partition",
];

/// Friendly constant names, plus the Sage/worker name `oo` for infinity and the
/// imaginary unit names `i`/`I`.
pub const FRIENDLY_CONSTANTS: &[&str] = &["pi", "e", "inf", "oo", "i", "I"];

/// Whether `name` is the reserved friendly imaginary-unit name (`i` or `I`).
pub fn is_imaginary_unit_name(name: &str) -> bool {
    matches!(name, "i" | "I")
}

/// Canonical order of independent variables inferred from PDE suffixes.
pub const PDE_VARIABLES: &[&str] = &["x", "y", "z", "t"];

/// Split a PDE suffix identifier `base_suffix` into its base and suffix when
/// the base is non-empty, contains no underscore, and the suffix uses only one
/// or more letters from `{x, y, z, t}`.
pub fn split_pde_suffix_identifier(name: &str) -> Option<(&str, &str)> {
    let (base, suffix) = name.split_once('_')?;
    if base.is_empty() || base.contains('_') || suffix.is_empty() {
        return None;
    }
    if suffix.chars().all(|ch| matches!(ch, 'x' | 'y' | 'z' | 't')) {
        Some((base, suffix))
    } else {
        None
    }
}

/// Worker marker symbol name used to lower a PDE dependent base value or one
/// of its suffix partial derivatives (`suffix == None` is the bare base).
pub fn pde_marker_name(dependent: &str, suffix: Option<&str>) -> String {
    match suffix {
        None => format!("__localcas_pde_{dependent}__"),
        Some(suffix) => format!("__localcas_pde_{dependent}_{suffix}__"),
    }
}

/// Friendly construct/command names.
pub const FRIENDLY_COMMANDS: &[&str] = &[
    "int",
    "lim",
    "sum",
    "prod",
    "solve",
    "simplify",
    "factor",
    "expand",
    "approx",
    "plot",
    "taylor",
    "nint",
    "find_root",
    "nsolve",
    "ode",
    "pde",
    "laplace",
    "inverse_laplace",
    "fourier",
    "inverse_fourier",
    "dot",
    "cross",
    "norm",
    "grad",
    "div",
    "curl",
    "laplacian",
    "det",
    "transpose",
    "inverse",
    "rank",
    "trace",
    "rref",
    "eigenvalues",
    "eigenvectors",
    "charpoly",
];

/// Sage/worker targets emitted by friendly lowering or injected by the worker.
pub const WORKER_TARGETS: &[&str] = &[
    "var",
    "N",
    "diff",
    "integrate",
    "limit",
    "product",
    "vector",
    "matrix",
    "SR",
    "Integer",
    "RealNumber",
    "I",
    "conjugate",
    "real_part",
    "imag_part",
    "arg",
    "binomial",
];

/// Whether `name` is a built-in, reserved friendly construct/function, worker
/// target, or internal (`__`-prefixed) name that cannot be declared as a
/// symbolic constant.
pub fn is_reserved_constant_name(name: &str) -> bool {
    name == "const"
        || name.starts_with("__")
        || FRIENDLY_FUNCTIONS.contains(&name)
        || FRIENDLY_CONSTANTS.contains(&name)
        || FRIENDLY_COMMANDS.contains(&name)
        || WORKER_TARGETS.contains(&name)
}

#[cfg(test)]
#[path = "names_tests.rs"]
mod tests;
