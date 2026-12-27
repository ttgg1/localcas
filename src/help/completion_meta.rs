//! Completion metadata derived from Help registry entries.
//!
//! Command and function completions reuse the matching [`HelpEntry`] summary,
//! syntax line, and example. Small popup-specific overrides cover entries whose
//! specific command/function has no matching Help example (shared help entries)
//! and unit keywords, which are not a Help entry of their own.

use super::{registry, CompletionKind, HelpEntry};

/// Resolve signature/description/example for one completion vocabulary entry.
pub(super) fn completion_metadata(
    text: &str,
    detail: &'static str,
) -> (String, &'static str, String) {
    if let Some(entry) = help_key(text).and_then(registry::entry) {
        let kind = if registry::COMMANDS.iter().any(|&(name, _)| name == text) {
            CompletionKind::Command
        } else {
            CompletionKind::Function
        };
        let signature = signature_for(entry, text, kind, detail);
        let description = entry.summary;
        let example = example_for(entry, text, detail);
        return (signature, description, example);
    }
    unit_keyword_metadata(text, detail)
}

/// Map every command/function completion name to its Help registry entry key.
fn help_key(text: &str) -> Option<&'static str> {
    match text {
        // Commands
        "int" => Some("int"),
        "d/dx" => Some("derivative"),
        "lim" => Some("limit"),
        "sum" => Some("sum"),
        "prod" => Some("prod"),
        "taylor" => Some("taylor"),
        "solve" => Some("solve"),
        "simplify" => Some("simplify"),
        "factor" => Some("factor"),
        "expand" => Some("expand"),
        "approx" => Some("approx"),
        "nint" | "find_root" | "nsolve" => Some("numerics"),
        "ode" => Some("ode"),
        "pde" => Some("pde"),
        "laplace" | "inverse_laplace" | "fourier" | "inverse_fourier" => Some("transforms"),
        "plot" => Some("plot"),
        "dot" | "cross" | "norm" | "grad" | "div" | "curl" | "laplacian" => Some("vectors"),
        "det" | "transpose" | "inverse" | "rank" | "trace" | "rref" | "eigenvalues"
        | "eigenvectors" | "charpoly" => Some("matrices"),
        "sage:" => Some("raw_sage"),

        // Functions
        "sin" | "cos" | "tan" | "cot" | "sec" | "csc" | "asin" | "arcsin" | "acos" | "arccos"
        | "atan" | "arctan" | "sinh" | "cosh" | "tanh" | "ln" | "log" | "exp" | "sqrt" | "abs" => {
            Some("functions")
        }
        "conjugate" | "conj" | "real_part" | "re" | "imag_part" | "im" | "arg" | "polar"
        | "rect" => Some("complex"),
        "binom" | "choose" | "factorial" | "multinomial" | "perm" | "arrangements"
        | "falling_factorial" | "rising_factorial" | "gamma" => Some("combinatorics"),
        "steps" => Some("int"),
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
        "unit" => Some("units"),
        "pi" | "e" | "inf" | "oo" | "infinity" | "golden_ratio" | "euler_gamma" | "catalan"
        | "log2" | "khinchin" | "glaisher" | "twinprime" | "mertens" | "i" | "I" => {
            Some("constants")
        }
        _ => None,
    }
}

/// Popup-specific examples for commands/functions whose shared Help entry has
/// no example input mentioning that exact name. All entries compile.
const EXAMPLE_OVERRIDES: &[(&str, &str)] = &[
    ("pde", "u_t + c*u_x == 0"),
    // Matrices
    ("transpose", "transpose([[1, 2], [3, 4]])"),
    ("rank", "rank([[1, 2], [3, 4]])"),
    ("trace", "trace([[1, 2], [3, 4]])"),
    ("rref", "rref([[1, 2], [3, 4]])"),
    ("eigenvectors", "eigenvectors([[2, -1], [-1, 2]])"),
    ("charpoly", "charpoly([[2, -1], [-1, 2]])"),
    // Combinatorics
    ("choose", "choose(5, 2)"),
    ("factorial", "factorial(5)"),
    ("arrangements", "arrangements(5, 2)"),
    ("falling_factorial", "falling_factorial(5, 2)"),
    ("rising_factorial", "rising_factorial(5, 2)"),
    ("gamma", "gamma(5)"),
    // Distribution companions not covered by the shared Help examples
    ("binomial_mean", "binomial_mean(10, 1/2)"),
    ("binomial_variance", "binomial_variance(10, 1/2)"),
    ("binomial_stddev", "binomial_stddev(10, 1/2)"),
    ("poisson_cdf", "poisson_cdf(2, 3)"),
    ("poisson_mean", "poisson_mean(2)"),
    ("poisson_variance", "poisson_variance(2)"),
    ("poisson_stddev", "poisson_stddev(2)"),
    ("exponential_cdf", "exponential_cdf(2, 1)"),
    ("exponential_mean", "exponential_mean(2)"),
    ("exponential_variance", "exponential_variance(2)"),
    ("exponential_stddev", "exponential_stddev(2)"),
    ("uniform_cdf", "uniform_cdf(0, 2, 1)"),
    ("uniform_mean", "uniform_mean(0, 2)"),
    ("uniform_variance", "uniform_variance(0, 2)"),
    ("uniform_stddev", "uniform_stddev(0, 2)"),
    ("geometric_cdf", "geometric_cdf(1/2, 3)"),
    ("geometric_mean", "geometric_mean(1/2)"),
    ("geometric_variance", "geometric_variance(1/2)"),
    ("geometric_stddev", "geometric_stddev(1/2)"),
];

fn signature_for(
    entry: &HelpEntry,
    text: &str,
    kind: CompletionKind,
    detail: &'static str,
) -> String {
    if let Some(line) = entry.syntax.iter().find(|line| mentions_call(line, text)) {
        return (*line).to_string();
    }
    if let Some(line) = entry.syntax.iter().find(|line| mentions_token(line, text)) {
        return (*line).to_string();
    }
    if is_static_constant(detail) {
        return text.to_string();
    }
    if entry.syntax.len() == 1 {
        return entry.syntax[0].to_string();
    }
    if let Some(signature) = signature_from_detail(detail) {
        return signature;
    }
    if kind == CompletionKind::Command {
        if let Some(line) = entry.syntax.first() {
            return (*line).to_string();
        }
    }
    format!("{text}(...)")
}

fn example_for(entry: &HelpEntry, text: &str, detail: &'static str) -> String {
    if is_static_constant(detail) {
        return text.to_string();
    }
    if let Some(example) = entry
        .examples
        .iter()
        .find(|example| mentions_token(example.input, text))
    {
        return example.input.to_string();
    }
    if let Some(&(_, example)) = EXAMPLE_OVERRIDES.iter().find(|(name, _)| *name == text) {
        return example.to_string();
    }
    // Remaining unmatched commands/functions are unary helpers (basic math and
    // complex functions); constants are handled above.
    format!("{text}(x)")
}

fn signature_from_detail(detail: &'static str) -> Option<String> {
    let rest = detail.strip_prefix("Function ")?;
    let end = rest
        .find(" (")
        .or_else(|| rest.find(" or "))
        .unwrap_or(rest.len());
    let signature = rest[..end].trim();
    if signature.is_empty() {
        None
    } else {
        Some(signature.to_string())
    }
}

fn is_static_constant(detail: &'static str) -> bool {
    detail.starts_with("Constant ")
}

fn mentions_call(haystack: &str, needle: &str) -> bool {
    let mut start = 0;
    while let Some(found) = haystack[start..].find(needle) {
        let index = start + found;
        let after = index + needle.len();
        if boundary_before(haystack, index, needle) && haystack[after..].starts_with('(') {
            return true;
        }
        start = after;
    }
    false
}

fn mentions_token(haystack: &str, needle: &str) -> bool {
    let Some(first) = needle.chars().next() else {
        return false;
    };
    let last = needle.chars().last().expect("non-empty needle");
    let first_ident = is_ident_char(first);
    let last_ident = is_ident_char(last);
    let mut start = 0;
    while let Some(found) = haystack[start..].find(needle) {
        let index = start + found;
        let after = index + needle.len();
        let before_ok = !first_ident
            || haystack[..index]
                .chars()
                .next_back()
                .is_none_or(|ch| !is_ident_char(ch));
        let after_ok = !last_ident
            || haystack[after..]
                .chars()
                .next()
                .is_none_or(|ch| !is_ident_char(ch));
        if before_ok && after_ok {
            return true;
        }
        start = after;
    }
    false
}

fn boundary_before(haystack: &str, index: usize, needle: &str) -> bool {
    let Some(first) = needle.chars().next() else {
        return false;
    };
    !is_ident_char(first)
        || haystack[..index]
            .chars()
            .next_back()
            .is_none_or(|ch| !is_ident_char(ch))
}

fn is_ident_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn unit_keyword_metadata(text: &str, detail: &'static str) -> (String, &'static str, String) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_and_function_maps_to_help_entry() {
        for &(name, _) in registry::COMMANDS.iter().chain(registry::FUNCTIONS) {
            let key = help_key(name)
                .unwrap_or_else(|| panic!("completion `{name}` has no Help entry mapping"));
            assert!(
                registry::entry(key).is_some(),
                "completion `{name}` maps to missing Help entry `{key}`"
            );
        }
    }

    #[test]
    fn metadata_reuses_help_summary_syntax_and_example() {
        let int_entry = registry::entry("int").expect("int help");
        let metadata = completion_metadata("int", "Integral");
        assert_eq!(metadata.1, int_entry.summary);
        assert_eq!(metadata.0, int_entry.syntax[0]);
        assert_eq!(
            metadata.2,
            int_entry
                .examples
                .iter()
                .find(|example| mentions_token(example.input, "int"))
                .expect("int example")
                .input
        );

        let numerics = registry::entry("numerics").expect("numerics help");
        let nint = completion_metadata("nint", "Function nint(...)");
        assert_eq!(nint.1, numerics.summary);
        assert!(numerics.syntax.contains(&nint.0.as_str()));
        assert!(numerics
            .examples
            .iter()
            .any(|example| example.input == nint.2));
    }
}
