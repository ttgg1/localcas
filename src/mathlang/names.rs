//! Shared vocabulary of friendly and worker/lowering names.
//!
//! This is the single source of truth for names that must not be declared as
//! symbolic constants because they are friendly functions/commands/constants,
//! worker-injected names, or Sage targets emitted by friendly lowering. Tests
//! in this module and in `help`/`sage` check that the worker, help registry,
//! and lowering target lists stay within this vocabulary.

/// Friendly function names (canonical names and accepted aliases).
pub const FRIENDLY_FUNCTIONS: &[&str] = &[
    "sin", "cos", "tan", "cot", "sec", "csc", "asin", "arcsin", "acos", "arccos", "atan", "arctan",
    "sinh", "cosh", "tanh", "ln", "log", "exp", "sqrt", "abs",
];

/// Friendly constant names, plus the Sage/worker name `oo` for infinity.
pub const FRIENDLY_CONSTANTS: &[&str] = &["pi", "e", "inf", "oo"];

/// Friendly construct/command names.
pub const FRIENDLY_COMMANDS: &[&str] = &[
    "int", "lim", "sum", "prod", "solve", "simplify", "factor", "expand", "approx", "plot",
    "taylor",
];

/// Sage/worker targets emitted by friendly lowering or injected by the worker.
pub const WORKER_TARGETS: &[&str] = &["var", "N", "diff", "integrate", "limit", "product"];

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
        let start = source
            .find("_FRIENDLY_SAGE_NAMES = frozenset(")
            .expect("worker must define _FRIENDLY_SAGE_NAMES");
        let rest = &source[start..];
        let end = rest
            .find("\n)")
            .expect("worker _FRIENDLY_SAGE_NAMES must close with `)`");
        let block = &rest[..end];
        let mut names = Vec::new();
        for line in block.lines() {
            let line = line.trim();
            if let Some(name) = line
                .strip_prefix('"')
                .and_then(|line| line.strip_suffix("\","))
            {
                names.push(name);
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
        ] {
            assert!(
                names.contains(&expected),
                "worker friendly names unexpectedly lost `{expected}`"
            );
        }
        assert!(is_reserved_constant_name("__localcas_solve_auto__"));
        assert!(is_reserved_constant_name("__localcas_taylor_auto__"));
    }
}
