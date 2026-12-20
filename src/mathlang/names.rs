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
mod tests {
    use super::*;

    #[test]
    fn reserved_vocabulary_is_complete_and_allows_ordinary_names() {
        for name in FRIENDLY_FUNCTIONS
            .iter()
            .chain(FRIENDLY_CONSTANTS)
            .chain(FRIENDLY_COMMANDS)
            .chain(WORKER_TARGETS)
        {
            assert!(is_reserved_constant_name(name), "`{name}` must be reserved");
        }
        assert!(is_reserved_constant_name("const"));
        assert!(is_reserved_constant_name("taylor"));
        assert!(is_reserved_constant_name("__builtins__"));
        assert!(is_reserved_constant_name("__localcas_solve_auto__"));
        assert!(is_reserved_constant_name("__localcas_taylor_auto__"));
        assert!(is_reserved_constant_name("__localcas_solve_one__"));
        assert!(is_reserved_constant_name("__localcas_add__"));
        assert!(is_reserved_constant_name("__localcas_sub__"));
        assert!(is_reserved_constant_name("__localcas_dot__"));
        assert!(is_reserved_constant_name("__localcas_cross__"));
        assert!(is_reserved_constant_name("__localcas_norm__"));
        assert!(is_reserved_constant_name("__localcas_grad__"));
        assert!(is_reserved_constant_name("__localcas_div__"));
        assert!(is_reserved_constant_name("__localcas_curl__"));
        assert!(is_reserved_constant_name("__localcas_laplacian__"));
        assert!(is_reserved_constant_name("__localcas_det__"));
        assert!(is_reserved_constant_name("__localcas_transpose__"));
        assert!(is_reserved_constant_name("__localcas_inverse__"));
        assert!(is_reserved_constant_name("__localcas_rank__"));
        assert!(is_reserved_constant_name("__localcas_trace__"));
        assert!(is_reserved_constant_name("__localcas_rref__"));
        assert!(is_reserved_constant_name("__localcas_eigenvalues__"));
        assert!(is_reserved_constant_name("__localcas_eigenvectors__"));
        assert!(is_reserved_constant_name("__localcas_charpoly__"));
        assert!(is_reserved_constant_name("__localcas_solve_system__"));
        assert!(is_reserved_constant_name("__localcas_solve_one__"));
        assert!(is_reserved_constant_name("__localcas_polar__"));
        assert!(is_reserved_constant_name("__localcas_rect__"));
        for name in [
            "binom",
            "choose",
            "factorial",
            "multinomial",
            "perm",
            "arrangements",
            "falling_factorial",
            "rising_factorial",
            "binomial",
            "__localcas_multinomial__",
            "__localcas_gamma__",
        ] {
            assert!(is_reserved_constant_name(name), "`{name}` must be reserved");
        }
        assert!(
            !is_reserved_constant_name("gamma"),
            "`gamma` must stay usable as an ordinary Greek variable"
        );
        assert!(is_reserved_constant_name("nint"));
        assert!(is_reserved_constant_name("find_root"));
        assert!(is_reserved_constant_name("nsolve"));
        assert!(is_reserved_constant_name("__localcas_nint__"));
        assert!(is_reserved_constant_name("__localcas_find_root__"));
        assert!(is_reserved_constant_name("__localcas_nsolve__"));
        assert!(is_reserved_constant_name("ode"));
        assert!(is_reserved_constant_name("pde"));
        assert!(is_reserved_constant_name("laplace"));
        assert!(is_reserved_constant_name("inverse_laplace"));
        assert!(is_reserved_constant_name("fourier"));
        assert!(is_reserved_constant_name("inverse_fourier"));
        assert!(is_reserved_constant_name("__localcas_laplace__"));
        assert!(is_reserved_constant_name("__localcas_inverse_laplace__"));
        assert!(is_reserved_constant_name("__localcas_fourier__"));
        assert!(is_reserved_constant_name("__localcas_inverse_fourier__"));
        assert!(is_reserved_constant_name("__localcas_pde__"));
        assert!(is_reserved_constant_name("__localcas_pde_u_t__"));
        assert!(is_reserved_constant_name("__localcas_ode__"));
        assert!(is_reserved_constant_name("__localcas_ode_y0__"));
        assert!(is_reserved_constant_name("__localcas_ode_y1__"));
        assert!(is_reserved_constant_name("__localcas_ode_y2__"));
        assert!(is_imaginary_unit_name("i"));
        assert!(is_imaginary_unit_name("I"));
        assert!(is_reserved_constant_name("i"));
        assert!(is_reserved_constant_name("I"));
        assert!(is_reserved_constant_name("conjugate"));
        assert!(is_reserved_constant_name("conj"));
        assert!(is_reserved_constant_name("real_part"));
        assert!(is_reserved_constant_name("re"));
        assert!(is_reserved_constant_name("imag_part"));
        assert!(is_reserved_constant_name("im"));
        assert!(is_reserved_constant_name("arg"));
        assert!(is_reserved_constant_name("polar"));
        assert!(is_reserved_constant_name("rect"));
        assert!(!is_imaginary_unit_name("j"));
        assert!(!is_reserved_constant_name("j"));
        assert!(is_reserved_constant_name("__localcas_add__"));
        assert!(is_reserved_constant_name("__localcas_sub__"));
        assert!(is_reserved_constant_name("Integer"));
        assert!(is_reserved_constant_name("RealNumber"));
        assert!(is_reserved_constant_name("matrix"));
        assert!(is_reserved_constant_name("SR"));
        assert!(is_reserved_constant_name("vector"));
        assert!(is_reserved_constant_name("dot"));
        assert!(is_reserved_constant_name("cross"));
        assert!(is_reserved_constant_name("norm"));
        assert!(is_reserved_constant_name("grad"));
        assert!(is_reserved_constant_name("div"));
        assert!(is_reserved_constant_name("curl"));
        assert!(is_reserved_constant_name("laplacian"));
        assert!(is_reserved_constant_name("det"));
        assert!(is_reserved_constant_name("transpose"));
        assert!(is_reserved_constant_name("inverse"));
        assert!(is_reserved_constant_name("rank"));
        assert!(is_reserved_constant_name("trace"));
        assert!(is_reserved_constant_name("rref"));
        assert!(is_reserved_constant_name("eigenvalues"));
        assert!(is_reserved_constant_name("eigenvectors"));
        assert!(is_reserved_constant_name("charpoly"));
        assert!(is_reserved_constant_name("__anything"));
        for name in ["phi", "x", "alpha", "_phi", "my_var"] {
            assert!(
                !is_reserved_constant_name(name),
                "`{name}` should be a usable constant name"
            );
        }
    }

    #[test]
    fn worker_friendly_names_stay_within_shared_reserved_vocabulary() {
        let source = include_str!("../sage/worker.py");
        let mut names = Vec::new();
        for marker in [
            "_SCALAR_COMBINATORICS_SAGE_NAMES = (",
            "_FRIENDLY_SAGE_NAMES = frozenset(",
        ] {
            let start = source
                .find(marker)
                .unwrap_or_else(|| panic!("worker must define {marker}"));
            let rest = &source[start..];
            let end = rest
                .find("\n)")
                .unwrap_or_else(|| panic!("worker {marker} must close with `)`"));
            let block = &rest[..end];
            for line in block.lines() {
                let line = line.trim();
                if let Some(name) = line
                    .strip_prefix('"')
                    .and_then(|line| line.strip_suffix("\","))
                {
                    names.push(name);
                }
            }
        }
        assert!(!names.is_empty(), "failed to parse worker friendly names");
        for name in &names {
            assert!(
                is_reserved_constant_name(name),
                "worker friendly name `{name}` is missing from the shared reserved vocabulary"
            );
        }
        for expected in [
            "var",
            "N",
            "diff",
            "integrate",
            "limit",
            "product",
            "sum",
            "solve",
            "plot",
            "pi",
            "oo",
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
            "factorial",
            "falling_factorial",
            "rising_factorial",
        ] {
            assert!(
                names.contains(&expected),
                "worker friendly names unexpectedly lost `{expected}`"
            );
        }
        assert!(is_reserved_constant_name("__localcas_solve_auto__"));
        assert!(is_reserved_constant_name("__localcas_taylor_auto__"));
        assert!(is_reserved_constant_name("__localcas_solve_one__"));
        assert!(is_reserved_constant_name("__localcas_add__"));
        assert!(is_reserved_constant_name("__localcas_sub__"));
        assert!(is_reserved_constant_name("__localcas_polar__"));
        assert!(is_reserved_constant_name("__localcas_rect__"));
        assert!(is_reserved_constant_name("__localcas_multinomial__"));
        assert!(is_reserved_constant_name("__localcas_gamma__"));
        assert!(!is_reserved_constant_name("gamma"));
        assert!(is_reserved_constant_name("__localcas_ode__"));
        assert!(is_reserved_constant_name("__localcas_ode_y0__"));
        assert!(is_reserved_constant_name("ode"));
        assert!(is_reserved_constant_name("pde"));
        assert!(is_reserved_constant_name("laplace"));
        assert!(is_reserved_constant_name("inverse_laplace"));
        assert!(is_reserved_constant_name("fourier"));
        assert!(is_reserved_constant_name("inverse_fourier"));
        assert!(is_reserved_constant_name("__localcas_laplace__"));
        assert!(is_reserved_constant_name("__localcas_inverse_laplace__"));
        assert!(is_reserved_constant_name("__localcas_fourier__"));
        assert!(is_reserved_constant_name("__localcas_inverse_fourier__"));
        assert!(is_reserved_constant_name("__localcas_pde__"));
        assert_eq!(split_pde_suffix_identifier("u_t"), Some(("u", "t")));
        assert_eq!(split_pde_suffix_identifier("u_txy"), Some(("u", "txy")));
        assert_eq!(split_pde_suffix_identifier("v_0"), None);
        assert_eq!(split_pde_suffix_identifier("x_max"), None);
        assert_eq!(split_pde_suffix_identifier("a_b"), None);
        assert_eq!(split_pde_suffix_identifier("u_x_y"), None);
        assert_eq!(split_pde_suffix_identifier("_t"), None);
        assert_eq!(split_pde_suffix_identifier("u_"), None);
        assert_eq!(pde_marker_name("u", None), "__localcas_pde_u__");
        assert_eq!(pde_marker_name("u", Some("tx")), "__localcas_pde_u_tx__");
    }
}
