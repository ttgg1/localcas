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
    "unit",
    "steps",
];

/// Friendly constant names, plus the Sage/worker names `oo`/`infinity` for
/// infinity and the imaginary unit names `i`/`I`.
pub const FRIENDLY_CONSTANTS: &[&str] = &[
    "pi",
    "e",
    "inf",
    "oo",
    "infinity",
    "golden_ratio",
    "euler_gamma",
    "catalan",
    "log2",
    "khinchin",
    "glaisher",
    "twinprime",
    "mertens",
    "i",
    "I",
];

/// Exact named SciPy `scipy.constants` attribute/alias names accepted after
/// `#`. Lowercase normalized slugs of `scipy.constants.physical_constants`
/// keys are validated separately by `is_physical_constant_slug`.
pub const PHYSICAL_CONSTANT_ALIASES: &[&str] = &[
    "c",
    "speed_of_light",
    "mu_0",
    "epsilon_0",
    "h",
    "Planck",
    "hbar",
    "G",
    "gravitational_constant",
    "g",
    "e",
    "elementary_charge",
    "eV",
    "electron_volt",
    "R",
    "gas_constant",
    "alpha",
    "fine_structure",
    "N_A",
    "Avogadro",
    "k",
    "Boltzmann",
    "k_B",
    "sigma",
    "Stefan_Boltzmann",
    "Wien",
    "Rydberg",
    "m_e",
    "electron_mass",
    "m_p",
    "proton_mass",
    "m_n",
    "neutron_mass",
    "u",
    "atomic_mass",
];

/// Whether `name` is one of the exact named SciPy physical-constant aliases.
pub fn is_physical_constant_alias(name: &str) -> bool {
    PHYSICAL_CONSTANT_ALIASES.contains(&name)
}

/// Whether `name` is a lowercase normalized SciPy `physical_constants` slug:
/// ASCII lowercase letters/digits in underscore-separated non-empty segments,
/// with at least one underscore (`[a-z0-9]+(?:_[a-z0-9]+)+`).
pub fn is_physical_constant_slug(name: &str) -> bool {
    let mut segments = name.split('_');
    let Some(first) = segments.next() else {
        return false;
    };
    if first.is_empty()
        || !first
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit())
    {
        return false;
    }
    let mut saw_separator = false;
    for segment in segments {
        saw_separator = true;
        if segment.is_empty()
            || !segment
                .chars()
                .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit())
        {
            return false;
        }
    }
    saw_separator
}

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
    "inspect",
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
    "__localcas_quantity__",
    "__localcas_unit__",
    "__localcas_convert__",
    "__localcas_integration_steps__",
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
