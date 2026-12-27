use super::*;
use crate::cas::{BackendCapabilities, BackendFeature, BackendId};

fn features(input: &str) -> Vec<BackendFeature> {
    required_features(input).unwrap_or_else(|diags| panic!("{input}: {diags:?}"))
}

#[test]
fn required_features_covers_every_feature_family() {
    let cases = [
        (BackendFeature::SymbolicEvaluation, "x + 1"),
        (BackendFeature::NumericEvaluation, "approx(pi, 5)"),
        (BackendFeature::ExactRationals, "1/2"),
        (BackendFeature::Calculus, "int x dx"),
        (BackendFeature::Matrices, "det([[1,2],[3,4]])"),
        (BackendFeature::Solve, "solve(x^2 = 4, x)"),
        (BackendFeature::Odes, "y' == k*y"),
        (BackendFeature::Pdes, "u_t + c*u_x == 0"),
        (BackendFeature::Vectors, "[1,2,3]"),
        (BackendFeature::Complex, "i^2"),
        (BackendFeature::Combinatorics, "binom(5,2)"),
        (BackendFeature::Distributions, "normal(0, 1, x)"),
        (BackendFeature::Statistics, "mean([1, 2])"),
        (BackendFeature::Transforms, "laplace(1, t, s)"),
        (BackendFeature::UnitsConversions, "5 m"),
        (BackendFeature::PhysicalConstants, "#c"),
        (BackendFeature::Plots, "plot x^2 0 2"),
        (BackendFeature::RawCode, "sage: 1 + 1"),
        (BackendFeature::SessionAssignments, "x = 4"),
        (BackendFeature::Replay, "x = 4"),
        (BackendFeature::AdvancedHelpers, "steps(int x^2 dx)"),
    ];

    for (expected, input) in cases {
        let required = features(input);
        assert!(
            required.contains(&expected),
            "{input}: missing {expected:?} in {required:?}"
        );
        for feature in &required {
            assert!(
                BackendCapabilities::sage().supports(*feature),
                "{input}: Sage must support {feature:?}"
            );
        }
    }
}

#[test]
fn sympy_required_features_have_no_false_positive_claims() {
    let sympy = BackendCapabilities::sympy();
    for input in [
        "1/2",
        "x^2 + 1",
        "approx(pi, 8)",
        "sin(x)",
        "int 0..1 x^2 dx",
        "d/dx sin(x)",
        "lim x->0 sin(x)/x",
        "sum 1/n^2, n=1..inf",
        "taylor(exp(x), x=0, 3)",
        "nint(sin(x), x=0..pi)",
        "find_root(x^2 - 2, x=0..2)",
        "nsolve(cos(x) = x, x=0.7)",
        "solve(x^2 = 4, x)",
        "solve([x+y=3, x-y=1], [x,y])",
        "det([[1,2],[3,4]])",
        "inverse([[1,2],[3,4]])",
        "[[1,2],[3,4]]",
        "[1,2,3]",
        "dot([1,2,3], [4,5,6])",
        "grad(x^2*y, [x,y])",
        "conjugate(3 + 4i)",
        "polar(2, pi/3)",
        "binom(5,2)",
        "n!",
        "#c",
        "x = 4",
        "phi = const",
    ] {
        let required = features(input);
        let missing = missing_features(&sympy, &required);
        assert!(
            missing.is_empty(),
            "{input}: SymPy capabilities reject supported input {missing:?}"
        );
    }
}

#[test]
fn sympy_required_features_reject_disabled_families_without_claiming_support() {
    let sympy = BackendCapabilities::sympy();
    for (input, expected) in [
        ("5 m", BackendFeature::UnitsConversions),
        ("plot x^2 0 2", BackendFeature::Plots),
        ("sage: 1 + 1", BackendFeature::RawCode),
        ("y' == k*y", BackendFeature::Odes),
        ("u_t + c*u_x == 0", BackendFeature::Pdes),
        ("laplace(1, t, s)", BackendFeature::Transforms),
        ("normal(0, 1, x)", BackendFeature::Distributions),
        ("binomial(10, 1/2, 5)", BackendFeature::Distributions),
        ("mean([1, 2])", BackendFeature::Statistics),
        ("boltzmann(E, T)", BackendFeature::AdvancedHelpers),
        ("steps(int x^2 dx)", BackendFeature::AdvancedHelpers),
        ("foo(x)", BackendFeature::AdvancedHelpers),
    ] {
        let required = features(input);
        assert!(
            required.contains(&expected),
            "{input}: expected {expected:?} in {required:?}"
        );
        let missing = missing_features(&sympy, &required);
        assert!(
            missing.contains(&expected),
            "{input}: expected missing {expected:?} in {missing:?}"
        );
        assert!(
            !sympy.supports(expected),
            "SymPy must not claim support for {expected:?}"
        );
        let message = sympy.unsupported_message(expected);
        assert!(message.contains("SymPy"));
        assert!(message.contains("SageMath"));
        assert!(message.contains("Settings"));
    }
}

#[test]
fn sage_has_no_missing_features_for_any_friendly_input() {
    let sage = BackendCapabilities::sage();
    for input in [
        "x + 1",
        "approx(pi, 8)",
        "5 m to ft",
        "plot x^2 0 2",
        "sage: 1 + 1",
        "y' == k*y",
        "u_t + c*u_x == 0",
        "laplace(1, t, s)",
        "normal(0, 1, x)",
        "mean([1, 2])",
        "boltzmann(E, T)",
        "steps(int x^2 dx)",
        "x = 4",
        "phi = const",
        "#c",
    ] {
        let required = features(input);
        assert!(missing_features(&sage, &required).is_empty(), "{input}");
    }
}

#[test]
fn required_features_propagates_parse_diagnostics_and_reports_solve_system_without_vector_claim() {
    let diagnostics = required_features("x +").expect_err("invalid input should fail");
    assert!(!diagnostics.is_empty());

    let required = features("solve([x+y=3, x-y=1], [x,y])");
    assert!(required.contains(&BackendFeature::Solve));
    assert!(
        !required.contains(&BackendFeature::Vectors),
        "solve variable list is syntax, not vector arithmetic: {required:?}"
    );
}

#[test]
fn maxima_required_features_match_capability_table_and_reject_disabled_families() {
    let maxima = BackendCapabilities::maxima();
    for input in [
        "1/2",
        "x^2 + 1",
        "approx(pi, 8)",
        "sin(x)",
        "int 0..1 x^2 dx",
        "d/dx sin(x)",
        "lim x->0 sin(x)/x",
        "sum 1/n^2, n=1..inf",
        "taylor(exp(x), x=0, 3)",
        "nint(sin(x), x=0..pi)",
        "find_root(x^2 - 2, x=0..2)",
        "solve(x^2 = 4, x)",
        "solve([x+y=3, x-y=1], [x,y])",
        "det([[1,2],[3,4]])",
        "inverse([[1,2],[3,4]])",
        "trace([[1,2],[3,4]])",
        "charpoly([[2,-1],[-1,2]])",
        "conjugate(3 + 4i)",
        "polar(2, pi/3)",
        "rect(2, pi/3)",
        "binom(5,2)",
        "n!",
        "x = 4",
        "phi = const",
    ] {
        let required = required_features_for_backend(input, BackendId::Maxima)
            .unwrap_or_else(|diags| panic!("{input}: {diags:?}"));
        let missing = missing_features(&maxima, &required);
        assert!(
            missing.is_empty(),
            "{input}: Maxima capabilities reject supported input {missing:?}"
        );
    }

    for (input, expected) in [
        ("5 m", BackendFeature::UnitsConversions),
        ("5 m to ft", BackendFeature::UnitsConversions),
        ("plot x^2 0 2", BackendFeature::Plots),
        ("sage: 1 + 1", BackendFeature::RawCode),
        ("y' == k*y", BackendFeature::Odes),
        ("u_t + c*u_x == 0", BackendFeature::Pdes),
        ("[1,2,3]", BackendFeature::Vectors),
        ("normal(0, 1, x)", BackendFeature::Distributions),
        ("mean([1, 2])", BackendFeature::Statistics),
        ("laplace(1, t, s)", BackendFeature::Transforms),
        ("#c", BackendFeature::PhysicalConstants),
        ("boltzmann(E, T)", BackendFeature::AdvancedHelpers),
        ("steps(int x^2 dx)", BackendFeature::AdvancedHelpers),
        ("foo(x)", BackendFeature::AdvancedHelpers),
        ("nsolve(cos(x) = x, x=0.7)", BackendFeature::AdvancedHelpers),
    ] {
        let required = required_features_for_backend(input, BackendId::Maxima)
            .unwrap_or_else(|diags| panic!("{input}: {diags:?}"));
        assert!(
            required.contains(&expected),
            "{input}: expected {expected:?} in {required:?}"
        );
        let missing = missing_features(&maxima, &required);
        assert!(
            missing.contains(&expected),
            "{input}: expected missing {expected:?} in {missing:?}"
        );
        assert!(!maxima.supports(expected));
        let message = maxima.unsupported_message(expected);
        assert!(message.contains("Maxima"), "{message}");
        assert!(message.contains("SageMath"), "{message}");
        assert!(message.contains("Settings"), "{message}");
    }

    // Backend-specific nsolve annotation leaves neutral/Sage/SymPy
    // classification and capabilities intact.
    let neutral = features("nsolve(cos(x) = x, x=0.7)");
    assert!(neutral.contains(&BackendFeature::Solve));
    assert!(neutral.contains(&BackendFeature::NumericEvaluation));
    assert!(!neutral.contains(&BackendFeature::AdvancedHelpers));
    let sympy_required =
        required_features_for_backend("nsolve(cos(x) = x, x=0.7)", BackendId::SymPy).unwrap();
    assert!(missing_features(&BackendCapabilities::sympy(), &sympy_required).is_empty());
    let maxima_required =
        required_features_for_backend("nsolve(cos(x) = x, x=0.7)", BackendId::Maxima).unwrap();
    assert!(maxima_required.contains(&BackendFeature::AdvancedHelpers));
}

#[test]
fn qalculate_required_features_allow_units_constants_and_reject_disabled_families() {
    let qalculate = BackendCapabilities::qalculate();
    for input in [
        "1/2",
        "x^2 + 1",
        "sin(x)",
        "int 0..1 x^2 dx",
        "d/dx sin(x)",
        "sum 1/n^2, n=1..inf",
        "solve(x^2 = 4, x)",
        "conjugate(3 + 4i)",
        "polar(2, pi/3)",
        "rect(2, pi/3)",
        "binom(5,2)",
        "n!",
        "5 m",
        "5 m to ft",
        "0 degC to degF",
        "#c",
        "#speed_of_light_in_vacuum",
        "x = 4",
    ] {
        let required = required_features_for_backend(input, BackendId::Qalculate)
            .unwrap_or_else(|diags| panic!("{input}: {diags:?}"));
        let missing = missing_features(&qalculate, &required);
        assert!(
            missing.is_empty(),
            "{input}: Qalculate! capabilities reject supported input {missing:?}"
        );
    }

    for (input, expected) in [
        ("plot x^2 0 2", BackendFeature::Plots),
        ("sage: 1 + 1", BackendFeature::RawCode),
        ("y' == k*y", BackendFeature::Odes),
        ("u_t + c*u_x == 0", BackendFeature::Pdes),
        ("[1,2,3]", BackendFeature::Vectors),
        ("det([[1,2],[3,4]])", BackendFeature::Matrices),
        ("normal(0, 1, x)", BackendFeature::Distributions),
        ("mean([1, 2])", BackendFeature::Statistics),
        ("laplace(1, t, s)", BackendFeature::Transforms),
        ("boltzmann(E, T)", BackendFeature::AdvancedHelpers),
        ("steps(int x^2 dx)", BackendFeature::AdvancedHelpers),
        ("foo(x)", BackendFeature::AdvancedHelpers),
        ("nsolve(cos(x) = x, x=0.7)", BackendFeature::AdvancedHelpers),
    ] {
        let required = required_features_for_backend(input, BackendId::Qalculate)
            .unwrap_or_else(|diags| panic!("{input}: {diags:?}"));
        assert!(
            required.contains(&expected),
            "{input}: expected {expected:?} in {required:?}"
        );
        let missing = missing_features(&qalculate, &required);
        assert!(
            missing.contains(&expected),
            "{input}: expected missing {expected:?} in {missing:?}"
        );
        assert!(!qalculate.supports(expected));
        let message = qalculate.unsupported_message(expected);
        assert!(message.contains("Qalculate!"), "{message}");
        assert!(message.contains("SageMath"), "{message}");
        assert!(message.contains("Settings"), "{message}");
    }

    let qalc_required =
        required_features_for_backend("nsolve(cos(x) = x, x=0.7)", BackendId::Qalculate).unwrap();
    assert!(qalc_required.contains(&BackendFeature::AdvancedHelpers));
    let neutral = features("nsolve(cos(x) = x, x=0.7)");
    assert!(neutral.contains(&BackendFeature::Solve));
    assert!(!neutral.contains(&BackendFeature::AdvancedHelpers));
}
