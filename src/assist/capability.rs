//! Pure capability filtering for completion suggestions.
//!
//! Completion entries are classified into existing [`BackendFeature`] families
//! using the same loose classifier as lowering plus a small explicit table for
//! commands/constants the call classifier does not cover. Unknown entries stay
//! visible; only confidently unsupported entries are filtered.

use crate::assist::AssistKind;
use crate::cas::features::{call_feature_family_for_capabilities, missing_features};
use crate::cas::{BackendCapabilities, BackendFeature};

/// Symbolic-only algebraic commands whose call classifier is generic.
const SYMBOLIC_COMMANDS: &[&str] = &["simplify", "factor", "expand"];

/// Symbolic-only mathematical constants that numeric-only manifests omit.
const SYMBOLIC_CONSTANTS: &[&str] = &[
    "golden_ratio",
    "euler_gamma",
    "catalan",
    "log2",
    "khinchin",
    "glaisher",
    "twinprime",
    "mertens",
];

/// Explicit feature requirements for a completion entry, or `None` when the
/// entry is unknown/unclassified and must stay visible.
pub fn completion_required_features(
    kind: AssistKind,
    text: &str,
    capabilities: &BackendCapabilities,
) -> Option<Vec<BackendFeature>> {
    let name = text.trim();
    match kind {
        AssistKind::Variable => Some(Vec::new()),
        AssistKind::Unit => Some(vec![BackendFeature::UnitsConversions]),
        AssistKind::Constant => Some(vec![BackendFeature::PhysicalConstants]),
        AssistKind::Command => command_required_features(name, capabilities),
        AssistKind::Function => function_required_features(name, capabilities),
    }
}

/// Missing capability families for a completion entry. Unknown entries have no
/// requirements and therefore no missing families.
pub fn completion_missing_features(
    kind: AssistKind,
    text: &str,
    capabilities: &BackendCapabilities,
) -> Vec<BackendFeature> {
    completion_required_features(kind, text, capabilities)
        .map(|required| missing_features(capabilities, &required))
        .unwrap_or_default()
}

/// True when `capabilities` can support the completion entry, or when the
/// entry is unknown and must not be hidden.
pub fn completion_is_supported(
    kind: AssistKind,
    text: &str,
    capabilities: &BackendCapabilities,
) -> bool {
    completion_missing_features(kind, text, capabilities).is_empty()
}

fn command_required_features(
    name: &str,
    capabilities: &BackendCapabilities,
) -> Option<Vec<BackendFeature>> {
    match name {
        "int" | "integrate" | "d/dx" | "diff" | "lim" | "limit" | "sum" | "prod" | "product"
        | "taylor" => Some(vec![BackendFeature::Calculus]),
        _ if SYMBOLIC_COMMANDS.contains(&name) => Some(vec![BackendFeature::SymbolicEvaluation]),
        "ode" => Some(vec![BackendFeature::Odes]),
        "pde" => Some(vec![BackendFeature::Pdes]),
        "sage:" => Some(vec![BackendFeature::RawCode]),
        _ => call_feature_family_for_capabilities(name, capabilities),
    }
}

fn function_required_features(
    name: &str,
    capabilities: &BackendCapabilities,
) -> Option<Vec<BackendFeature>> {
    match name {
        "integrate" | "diff" | "limit" | "sum" | "product" | "taylor" => {
            Some(vec![BackendFeature::Calculus])
        }
        _ if SYMBOLIC_COMMANDS.contains(&name) => Some(vec![BackendFeature::SymbolicEvaluation]),
        "i" | "I" => Some(vec![BackendFeature::Complex]),
        _ if SYMBOLIC_CONSTANTS.contains(&name) => Some(vec![BackendFeature::SymbolicEvaluation]),
        // Basic mathematical constants (`pi`, `e`, `inf`, ...) are expressed by
        // every built-in backend and carry no single feature requirement.
        "pi" | "e" | "inf" | "oo" | "infinity" => Some(Vec::new()),
        _ => call_feature_family_for_capabilities(name, capabilities),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assist::AssistKind;
    use crate::cas::{BackendCapabilities, BackendFeature, BackendId};

    fn assert_missing(
        kind: AssistKind,
        text: &str,
        caps: &BackendCapabilities,
        expected: BackendFeature,
    ) {
        assert!(
            !completion_is_supported(kind, text, caps),
            "{text} should be filtered for {:?}",
            caps.backend
        );
        let missing = completion_missing_features(kind, text, caps);
        assert!(
            missing.contains(&expected),
            "{text}: expected missing {expected:?} in {missing:?}"
        );
    }

    fn assert_supported(kind: AssistKind, text: &str, caps: &BackendCapabilities) {
        assert!(
            completion_is_supported(kind, text, caps),
            "{text} should be visible for {:?}: missing {:?}",
            caps.backend,
            completion_missing_features(kind, text, caps)
        );
    }

    #[test]
    fn explicit_and_classified_requirements_map_to_feature_families() {
        let sage = BackendCapabilities::sage();
        for (kind, text, expected) in [
            (AssistKind::Command, "int", BackendFeature::Calculus),
            (AssistKind::Command, "d/dx", BackendFeature::Calculus),
            (AssistKind::Command, "solve", BackendFeature::Solve),
            (
                AssistKind::Command,
                "simplify",
                BackendFeature::SymbolicEvaluation,
            ),
            (AssistKind::Command, "plot", BackendFeature::Plots),
            (AssistKind::Command, "det", BackendFeature::Matrices),
            (AssistKind::Command, "dot", BackendFeature::Vectors),
            (AssistKind::Command, "laplace", BackendFeature::Transforms),
            (AssistKind::Command, "ode", BackendFeature::Odes),
            (AssistKind::Command, "pde", BackendFeature::Pdes),
            (AssistKind::Command, "sage:", BackendFeature::RawCode),
            (AssistKind::Function, "integrate", BackendFeature::Calculus),
            (
                AssistKind::Function,
                "normal",
                BackendFeature::Distributions,
            ),
            (AssistKind::Function, "mean", BackendFeature::Statistics),
            (AssistKind::Function, "conjugate", BackendFeature::Complex),
            (AssistKind::Function, "binom", BackendFeature::Combinatorics),
            (
                AssistKind::Function,
                "steps",
                BackendFeature::AdvancedHelpers,
            ),
            (
                AssistKind::Function,
                "unit",
                BackendFeature::UnitsConversions,
            ),
            (AssistKind::Unit, "m", BackendFeature::UnitsConversions),
            (
                AssistKind::Constant,
                "#c",
                BackendFeature::PhysicalConstants,
            ),
        ] {
            let required = completion_required_features(kind, text, &sage)
                .unwrap_or_else(|| panic!("{text} should be classified"));
            assert!(
                required.contains(&expected),
                "{text}: expected {expected:?} in {required:?}"
            );
        }

        assert_eq!(
            completion_required_features(AssistKind::Variable, "alpha", &sage),
            Some(Vec::new())
        );
        assert_eq!(
            completion_required_features(AssistKind::Command, "mystery_command", &sage),
            None
        );
        assert_eq!(
            completion_required_features(AssistKind::Function, "mystery_function", &sage),
            None
        );
    }

    #[test]
    fn unknown_entries_are_never_hidden() {
        let custom = BackendCapabilities::custom(BackendId::custom("empty_custom").unwrap());
        assert!(completion_is_supported(
            AssistKind::Command,
            "mystery_command",
            &custom
        ));
        assert!(completion_is_supported(
            AssistKind::Function,
            "mystery_function",
            &custom
        ));
        assert!(
            completion_missing_features(AssistKind::Function, "mystery_function", &custom)
                .is_empty()
        );
        // Generic primitives have no advanced feature family requirement.
        assert!(completion_is_supported(
            AssistKind::Function,
            "sin",
            &custom
        ));
    }

    #[test]
    fn sage_supports_every_builtin_completion() {
        let sage = BackendCapabilities::sage();
        for (kind, text) in [
            (AssistKind::Command, "int"),
            (AssistKind::Command, "solve"),
            (AssistKind::Command, "simplify"),
            (AssistKind::Command, "plot"),
            (AssistKind::Command, "sage:"),
            (AssistKind::Function, "normal"),
            (AssistKind::Function, "mean"),
            (AssistKind::Function, "laplace"),
            (AssistKind::Function, "steps"),
            (AssistKind::Function, "unit"),
            (AssistKind::Function, "sin"),
            (AssistKind::Function, "pi"),
            (AssistKind::Unit, "m"),
        ] {
            assert_supported(kind, text, &sage);
            assert!(
                completion_missing_features(kind, text, &sage).is_empty(),
                "{text}"
            );
        }
    }

    #[test]
    fn sympy_capabilities_filter_plots_units_and_sage_helpers() {
        let sympy = BackendCapabilities::sympy();
        for (kind, text) in [
            (AssistKind::Command, "int"),
            (AssistKind::Command, "solve"),
            (AssistKind::Command, "simplify"),
            (AssistKind::Function, "sin"),
            (AssistKind::Command, "det"),
        ] {
            assert_supported(kind, text, &sympy);
        }
        assert_missing(AssistKind::Command, "plot", &sympy, BackendFeature::Plots);
        assert_missing(
            AssistKind::Command,
            "sage:",
            &sympy,
            BackendFeature::RawCode,
        );
        assert_missing(
            AssistKind::Function,
            "laplace",
            &sympy,
            BackendFeature::Transforms,
        );
        assert_missing(
            AssistKind::Function,
            "steps",
            &sympy,
            BackendFeature::AdvancedHelpers,
        );
        assert_missing(
            AssistKind::Unit,
            "m",
            &sympy,
            BackendFeature::UnitsConversions,
        );
        assert_missing(
            AssistKind::Function,
            "normal",
            &sympy,
            BackendFeature::Distributions,
        );
        assert_missing(
            AssistKind::Function,
            "mean",
            &sympy,
            BackendFeature::Statistics,
        );
    }

    #[test]
    fn maxima_capabilities_filter_vectors_units_and_plots() {
        let maxima = BackendCapabilities::maxima();
        for (kind, text) in [
            (AssistKind::Command, "int"),
            (AssistKind::Command, "solve"),
            (AssistKind::Command, "simplify"),
            (AssistKind::Function, "det"),
            (AssistKind::Function, "sin"),
            (AssistKind::Function, "pi"),
        ] {
            assert_supported(kind, text, &maxima);
        }
        assert_missing(AssistKind::Command, "plot", &maxima, BackendFeature::Plots);
        assert_missing(AssistKind::Command, "dot", &maxima, BackendFeature::Vectors);
        assert_missing(
            AssistKind::Unit,
            "m",
            &maxima,
            BackendFeature::UnitsConversions,
        );
        assert_supported(AssistKind::Function, "conjugate", &maxima);
    }

    #[test]
    fn qalculate_capabilities_keep_calculus_units_and_filter_matrices() {
        let qalculate = BackendCapabilities::qalculate();
        for (kind, text) in [
            (AssistKind::Command, "int"),
            (AssistKind::Command, "d/dx"),
            (AssistKind::Command, "solve"),
            (AssistKind::Command, "simplify"),
            (AssistKind::Function, "sin"),
            (AssistKind::Function, "conjugate"),
            (AssistKind::Unit, "m"),
        ] {
            assert_supported(kind, text, &qalculate);
        }
        assert_missing(
            AssistKind::Command,
            "det",
            &qalculate,
            BackendFeature::Matrices,
        );
        assert_missing(
            AssistKind::Command,
            "dot",
            &qalculate,
            BackendFeature::Vectors,
        );
        assert_missing(
            AssistKind::Command,
            "plot",
            &qalculate,
            BackendFeature::Plots,
        );
        assert_missing(
            AssistKind::Function,
            "normal",
            &qalculate,
            BackendFeature::Distributions,
        );
        assert_missing(
            AssistKind::Function,
            "mean",
            &qalculate,
            BackendFeature::Statistics,
        );
    }

    #[test]
    fn pari_gp_capabilities_keep_algebra_matrices_complex_and_filter_calculus() {
        let pari = BackendCapabilities::pari_gp();
        for (kind, text) in [
            (AssistKind::Command, "simplify"),
            (AssistKind::Command, "det"),
            (AssistKind::Function, "sin"),
            (AssistKind::Function, "conjugate"),
            (AssistKind::Function, "factorial"),
            (AssistKind::Function, "pi"),
        ] {
            assert_supported(kind, text, &pari);
        }
        assert_missing(AssistKind::Command, "int", &pari, BackendFeature::Calculus);
        assert_missing(AssistKind::Command, "d/dx", &pari, BackendFeature::Calculus);
        assert_missing(AssistKind::Command, "solve", &pari, BackendFeature::Solve);
        assert_missing(AssistKind::Command, "plot", &pari, BackendFeature::Plots);
        assert_missing(AssistKind::Command, "dot", &pari, BackendFeature::Vectors);
        assert_missing(
            AssistKind::Unit,
            "m",
            &pari,
            BackendFeature::UnitsConversions,
        );
        assert_missing(AssistKind::Command, "sage:", &pari, BackendFeature::RawCode);
    }

    #[test]
    fn octave_capabilities_keep_numeric_matrices_vectors_and_filter_symbolic_commands() {
        let octave = BackendCapabilities::custom(BackendId::custom("octave").unwrap());
        let octave = BackendCapabilities {
            numeric_evaluation: true,
            matrices: true,
            vectors: true,
            complex: true,
            session_assignments: true,
            replay: true,
            ..octave
        };
        for (kind, text) in [
            (AssistKind::Command, "det"),
            (AssistKind::Command, "dot"),
            (AssistKind::Function, "sin"),
            (AssistKind::Function, "conjugate"),
            (AssistKind::Function, "pi"),
            (AssistKind::Variable, "alpha"),
        ] {
            assert_supported(kind, text, &octave);
        }
        assert_missing(
            AssistKind::Command,
            "int",
            &octave,
            BackendFeature::Calculus,
        );
        assert_missing(
            AssistKind::Command,
            "d/dx",
            &octave,
            BackendFeature::Calculus,
        );
        assert_missing(AssistKind::Command, "solve", &octave, BackendFeature::Solve);
        assert_missing(
            AssistKind::Command,
            "simplify",
            &octave,
            BackendFeature::SymbolicEvaluation,
        );
        assert_missing(AssistKind::Command, "plot", &octave, BackendFeature::Plots);
        assert_missing(
            AssistKind::Function,
            "mean",
            &octave,
            BackendFeature::Statistics,
        );
        assert_missing(
            AssistKind::Function,
            "factorial",
            &octave,
            BackendFeature::Combinatorics,
        );
        assert_missing(
            AssistKind::Function,
            "golden_ratio",
            &octave,
            BackendFeature::SymbolicEvaluation,
        );
        assert_missing(
            AssistKind::Unit,
            "m",
            &octave,
            BackendFeature::UnitsConversions,
        );
        assert_missing(
            AssistKind::Command,
            "sage:",
            &octave,
            BackendFeature::RawCode,
        );
    }

    #[test]
    fn julia_capabilities_keep_numeric_matrices_vectors_complex_combinatorics() {
        let julia = BackendCapabilities::custom(BackendId::custom("julia").unwrap());
        let julia = BackendCapabilities {
            numeric_evaluation: true,
            exact_rationals: true,
            matrices: true,
            vectors: true,
            complex: true,
            combinatorics: true,
            session_assignments: true,
            replay: true,
            ..julia
        };
        for (kind, text) in [
            (AssistKind::Command, "det"),
            (AssistKind::Command, "dot"),
            (AssistKind::Function, "sin"),
            (AssistKind::Function, "conjugate"),
            (AssistKind::Function, "factorial"),
            (AssistKind::Function, "binom"),
        ] {
            assert_supported(kind, text, &julia);
        }
        assert_missing(AssistKind::Command, "int", &julia, BackendFeature::Calculus);
        assert_missing(AssistKind::Command, "solve", &julia, BackendFeature::Solve);
        assert_missing(
            AssistKind::Command,
            "simplify",
            &julia,
            BackendFeature::SymbolicEvaluation,
        );
        assert_missing(
            AssistKind::Function,
            "mean",
            &julia,
            BackendFeature::Statistics,
        );
        assert_missing(
            AssistKind::Function,
            "normal",
            &julia,
            BackendFeature::Distributions,
        );
        assert_missing(
            AssistKind::Function,
            "laplace",
            &julia,
            BackendFeature::Transforms,
        );
        assert_missing(AssistKind::Command, "plot", &julia, BackendFeature::Plots);
        assert_missing(
            AssistKind::Unit,
            "m",
            &julia,
            BackendFeature::UnitsConversions,
        );
        assert_missing(
            AssistKind::Command,
            "sage:",
            &julia,
            BackendFeature::RawCode,
        );
    }

    #[test]
    fn custom_fake_backend_uses_declared_capabilities_and_keeps_unknowns() {
        let id = BackendId::custom("fake_backend").unwrap();
        let caps = BackendCapabilities {
            backend: id,
            symbolic_evaluation: true,
            solve: true,
            complex: true,
            units_conversions: true,
            ..BackendCapabilities::custom(id)
        };
        for (kind, text) in [
            (AssistKind::Command, "solve"),
            (AssistKind::Command, "simplify"),
            (AssistKind::Function, "conjugate"),
            (AssistKind::Unit, "m"),
            (AssistKind::Variable, "x"),
            (AssistKind::Command, "my_custom_command"),
            (AssistKind::Function, "my_custom_fn"),
        ] {
            assert_supported(kind, text, &caps);
        }
        assert_missing(AssistKind::Command, "int", &caps, BackendFeature::Calculus);
        assert_missing(AssistKind::Command, "det", &caps, BackendFeature::Matrices);
        assert_missing(AssistKind::Command, "plot", &caps, BackendFeature::Plots);
        assert_missing(
            AssistKind::Function,
            "normal",
            &caps,
            BackendFeature::Distributions,
        );
        assert_missing(
            AssistKind::Function,
            "mean",
            &caps,
            BackendFeature::Statistics,
        );
        assert_missing(
            AssistKind::Function,
            "binom",
            &caps,
            BackendFeature::Combinatorics,
        );
        assert_missing(AssistKind::Command, "sage:", &caps, BackendFeature::RawCode);
        assert_missing(
            AssistKind::Constant,
            "#c",
            &caps,
            BackendFeature::PhysicalConstants,
        );

        // Conservative custom fallback supports nothing classified.
        let empty_id = BackendId::custom("empty_fake").unwrap();
        let empty = BackendCapabilities::custom(empty_id);
        assert_missing(
            AssistKind::Unit,
            "m",
            &empty,
            BackendFeature::UnitsConversions,
        );
        assert_missing(AssistKind::Command, "solve", &empty, BackendFeature::Solve);
        assert_supported(AssistKind::Function, "sin", &empty);
    }
}
