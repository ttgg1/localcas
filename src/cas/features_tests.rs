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

#[test]
fn pari_gp_required_features_cover_supported_calls_and_reject_disabled_families() {
    let pari_gp = BackendCapabilities::pari_gp();
    for input in [
        "1/2",
        "x^2 + 1",
        "sin(pi/2)",
        "sqrt(4)",
        "round(2.5)",
        "floor(2.5)",
        "ceil(2.5)",
        "sgn(-3)",
        "asinh(1)",
        "acosh(2)",
        "atanh(1/2)",
        "simplify((x^2 - 1)/(x - 1))",
        "expand((x + 1)^2)",
        "factor(x^2 - 1)",
        "gcd(12, 18)",
        "lcm(4, 6)",
        "mod(17, 5)",
        "isprime(97)",
        "nextprime(10)",
        "precprime(100)",
        "prime(10)",
        "primepi(100)",
        "eulerphi(36)",
        "numdiv(36)",
        "moebius(30)",
        "valuation(360, 2)",
        "polresultant(x^2 - 1, x - 1)",
        "poldegree(x^3 + 1)",
        "polcoeff(x^3 + 2*x + 1, 1)",
        "pollead(x^3 + 1)",
        "subst(x^2 + 1, x, 3)",
        "polroots(x^2 - 1)",
        "det([[1,2],[3,4]])",
        "transpose([[1,2],[3,4]])",
        "inverse([[1,2],[3,4]])",
        "rank([[1,2],[3,4]])",
        "trace([[1,2],[3,4]])",
        "charpoly([[2,-1],[-1,2]])",
        "eigenvalues([[1,2],[3,4]])",
        "conjugate(3 + 4i)",
        "polar(2, pi/3)",
        "rect(2, pi/3)",
        "binom(5,2)",
        "n!",
        "x = 4",
    ] {
        let required = required_features_for_backend(input, BackendId::PariGp)
            .unwrap_or_else(|diags| panic!("{input}: {diags:?}"));
        let missing = missing_features(&pari_gp, &required);
        assert!(
            missing.is_empty(),
            "{input}: PARI/GP capabilities reject supported input {missing:?}"
        );
    }

    for (input, expected) in [
        ("int x dx", BackendFeature::Calculus),
        ("d/dx sin(x)", BackendFeature::Calculus),
        ("solve(x^2 = 4, x)", BackendFeature::Solve),
        ("y' == k*y", BackendFeature::Odes),
        ("u_t + c*u_x == 0", BackendFeature::Pdes),
        ("[1,2,3]", BackendFeature::Vectors),
        ("norm([1, 2])", BackendFeature::Vectors),
        ("normal(0, 1, x)", BackendFeature::Distributions),
        ("mean([1, 2])", BackendFeature::Statistics),
        ("laplace(1, t, s)", BackendFeature::Transforms),
        ("5 m", BackendFeature::UnitsConversions),
        ("#c", BackendFeature::PhysicalConstants),
        ("plot x^2 0 2", BackendFeature::Plots),
        ("sage: 1 + 1", BackendFeature::RawCode),
        ("boltzmann(E, T)", BackendFeature::AdvancedHelpers),
        ("steps(int x^2 dx)", BackendFeature::AdvancedHelpers),
        ("foo(x)", BackendFeature::AdvancedHelpers),
        ("nsolve(cos(x) = x, x=0.7)", BackendFeature::AdvancedHelpers),
    ] {
        let required = required_features_for_backend(input, BackendId::PariGp)
            .unwrap_or_else(|diags| panic!("{input}: {diags:?}"));
        assert!(
            required.contains(&expected),
            "{input}: expected {expected:?} in {required:?}"
        );
        let missing = missing_features(&pari_gp, &required);
        assert!(
            missing.contains(&expected),
            "{input}: expected missing {expected:?} in {missing:?}"
        );
        assert!(!pari_gp.supports(expected));
        let message = pari_gp.unsupported_message(expected);
        assert!(message.contains("PARI/GP"), "{message}");
        assert!(message.contains("SageMath"), "{message}");
        assert!(message.contains("Settings"), "{message}");
    }

    // Backend-aware PARI/GP annotation leaves neutral and other backend
    // classifications unchanged.
    let neutral = features("gcd(x, y)");
    assert!(neutral.contains(&BackendFeature::AdvancedHelpers));
    assert!(!neutral.contains(&BackendFeature::ExactRationals));
    let sage = required_features_for_backend("gcd(x, y)", BackendId::Sage).unwrap();
    assert!(missing_features(&BackendCapabilities::sage(), &sage).is_empty());
    let sympy_gcd = required_features_for_backend("gcd(x, y)", BackendId::SymPy).unwrap();
    assert!(sympy_gcd.contains(&BackendFeature::AdvancedHelpers));
    let pari_gcd = required_features_for_backend("gcd(x, y)", BackendId::PariGp).unwrap();
    assert!(pari_gcd.contains(&BackendFeature::ExactRationals));
    assert!(!pari_gcd.contains(&BackendFeature::AdvancedHelpers));
    let pari_nsolve =
        required_features_for_backend("nsolve(cos(x) = x, x=0.7)", BackendId::PariGp).unwrap();
    assert!(pari_nsolve.contains(&BackendFeature::AdvancedHelpers));
    let sage_nsolve =
        required_features_for_backend("nsolve(cos(x) = x, x=0.7)", BackendId::Sage).unwrap();
    assert!(sage_nsolve.contains(&BackendFeature::Solve));
    assert!(!sage_nsolve.contains(&BackendFeature::AdvancedHelpers));
}

#[test]
fn ode_initial_conditions_contribute_classified_features() {
    let required = features("y' == k*y, y(0.5) == 1");
    assert!(required.contains(&BackendFeature::Odes));
    assert!(required.contains(&BackendFeature::Solve));
    assert!(required.contains(&BackendFeature::NumericEvaluation));
    assert!(required.contains(&BackendFeature::ExactRationals));
}

#[test]
fn capability_aware_classification_matches_numeric_only_manifest_rules() {
    let manifest = crate::cas::load_manifest(crate::cas::OCTAVE_MANIFEST_TOML)
        .expect("octave manifest validates");
    let id = BackendId::custom("octave").expect("octave id");
    let caps = manifest.capabilities.to_backend_capabilities(id);

    let numeric_expression =
        required_features_for_capabilities("x + 1", &caps).expect("expression parses");
    assert!(numeric_expression.contains(&BackendFeature::NumericEvaluation));
    assert!(!numeric_expression.contains(&BackendFeature::SymbolicEvaluation));
    assert!(!numeric_expression.contains(&BackendFeature::ExactRationals));

    let division = required_features_for_capabilities("1/2", &caps).expect("division parses");
    assert!(division.contains(&BackendFeature::NumericEvaluation));
    assert!(!division.contains(&BackendFeature::ExactRationals));

    let assignment = required_features_for_capabilities("x = 4", &caps).expect("assignment parses");
    assert!(assignment.contains(&BackendFeature::NumericEvaluation));
    assert!(assignment.contains(&BackendFeature::SessionAssignments));
    assert!(assignment.contains(&BackendFeature::Replay));
    assert!(!assignment.contains(&BackendFeature::SymbolicEvaluation));

    for input in [
        "1 + 2*3",
        "3/4",
        "1.5",
        "x = 4",
        "2x + 1",
        "pi",
        "sin(pi/2)",
        "round(2.5)",
        "floor(2.5)",
        "ceil(2.5)",
        "sign(-2)",
        "sgn(-2)",
        "erf(1)",
        "asinh(1)",
        "acosh(2)",
        "atanh(1/2)",
        "conjugate(3 + 4i)",
        "[1, 2, 3]",
        "[[1, 2], [3, 4]]",
        "det([[1, 2], [3, 4]])",
        "inverse([[1, 2], [3, 4]])",
        "eigenvalues([[1, 2], [3, 4]])",
        "dot([1, 2, 3], [4, 5, 6])",
        "cross([1, 2, 3], [4, 5, 6])",
        "norm([3, 4])",
    ] {
        let required = required_features_for_capabilities(input, &caps)
            .unwrap_or_else(|diags| panic!("{input}: {diags:?}"));
        let missing = missing_features(&caps, &required);
        assert!(missing.is_empty(), "{input}: {missing:?} ({required:?})");
    }

    for (input, expected) in [
        ("phi = const", BackendFeature::SymbolicEvaluation),
        ("int x dx", BackendFeature::Calculus),
        ("solve(x^2 = 4, x)", BackendFeature::Solve),
        ("y' == k*y", BackendFeature::Odes),
        ("u_t + c*u_x == 0", BackendFeature::Pdes),
        ("5 m", BackendFeature::UnitsConversions),
        ("#c", BackendFeature::PhysicalConstants),
        ("plot x^2 0 2", BackendFeature::Plots),
        ("sage: 1 + 1", BackendFeature::RawCode),
        ("5!", BackendFeature::Combinatorics),
    ] {
        let required = required_features_for_capabilities(input, &caps)
            .unwrap_or_else(|diags| panic!("{input}: {diags:?}"));
        let missing = missing_features(&caps, &required);
        assert!(
            missing.contains(&expected),
            "{input}: expected missing {expected:?} in {missing:?} ({required:?})"
        );
        let message = caps.unsupported_message_with_backend_name(expected, "GNU Octave");
        assert!(message.contains("GNU Octave"), "{message}");
        assert!(message.contains("SageMath"), "{message}");
        assert!(message.contains("Settings"), "{message}");
    }

    // The intrinsic (backend-neutral) classifier keeps its existing
    // symbolic/exact defaults, and PARI/GP exact-function annotations stay
    // unchanged. Numeric primitives outside the old generic list must not be
    // claimed as supported by existing symbolic backends.
    let neutral = features("x + 1");
    assert!(neutral.contains(&BackendFeature::SymbolicEvaluation));
    assert!(!neutral.contains(&BackendFeature::NumericEvaluation));
    let neutral_div = features("1/2");
    assert!(neutral_div.contains(&BackendFeature::ExactRationals));
    assert!(!neutral_div.contains(&BackendFeature::NumericEvaluation));
    let neutral_round = features("round(2.5)");
    assert!(neutral_round.contains(&BackendFeature::AdvancedHelpers));

    for input in [
        "round(2.5)",
        "floor(2.5)",
        "ceil(2.5)",
        "sgn(-2)",
        "asinh(1)",
        "acosh(2)",
        "atanh(1/2)",
    ] {
        let required = required_features_for_backend(input, BackendId::PariGp)
            .unwrap_or_else(|diags| panic!("{input}: {diags:?}"));
        assert!(
            required.contains(&BackendFeature::ExactRationals),
            "{input}: PARI/GP classification must stay exact: {required:?}"
        );
        assert!(
            !required.contains(&BackendFeature::AdvancedHelpers),
            "{input}: PARI/GP classification must not add advanced helpers: {required:?}"
        );
    }
    let pari_erf =
        required_features_for_backend("erf(1)", BackendId::PariGp).expect("PARI/GP erf parses");
    assert!(pari_erf.contains(&BackendFeature::AdvancedHelpers));

    for backend in [BackendId::SymPy, BackendId::Maxima] {
        for input in [
            "round(2.5)",
            "floor(2.5)",
            "ceil(2.5)",
            "sign(-2)",
            "sgn(-2)",
            "erf(1)",
            "asinh(1)",
            "acosh(2)",
            "atanh(1/2)",
        ] {
            let required = required_features_for_backend(input, backend)
                .unwrap_or_else(|diags| panic!("{backend:?} {input}: {diags:?}"));
            assert!(
                required.contains(&BackendFeature::AdvancedHelpers),
                "{backend:?} {input}: classification must stay advanced: {required:?}"
            );
        }
    }
    let sympy_caps = BackendCapabilities::sympy();
    let sympy_round =
        required_features_for_backend("round(2.5)", BackendId::SymPy).expect("SymPy round parses");
    assert!(
        missing_features(&sympy_caps, &sympy_round).contains(&BackendFeature::AdvancedHelpers),
        "SymPy must not claim round support"
    );
    let maxima_caps = BackendCapabilities::maxima();
    let maxima_asinh =
        required_features_for_backend("asinh(1)", BackendId::Maxima).expect("Maxima asinh parses");
    assert!(
        missing_features(&maxima_caps, &maxima_asinh).contains(&BackendFeature::AdvancedHelpers),
        "Maxima must not claim asinh support"
    );
}

#[test]
fn capability_aware_classification_matches_julia_manifest_rules() {
    let manifest = crate::cas::load_manifest(crate::cas::JULIA_MANIFEST_TOML)
        .expect("julia manifest validates");
    let id = BackendId::custom("julia").expect("julia id");
    let caps = manifest.capabilities.to_backend_capabilities(id);

    let expression = required_features_for_capabilities("x/2", &caps).expect("expression");
    assert!(expression.contains(&BackendFeature::NumericEvaluation));
    assert!(expression.contains(&BackendFeature::ExactRationals));
    assert!(!expression.contains(&BackendFeature::SymbolicEvaluation));

    let division = required_features_for_capabilities("1/2", &caps).expect("division");
    assert!(division.contains(&BackendFeature::ExactRationals));
    assert!(division.contains(&BackendFeature::NumericEvaluation));
    assert!(!division.contains(&BackendFeature::SymbolicEvaluation));

    let assignment = required_features_for_capabilities("x = 1/3", &caps).expect("assignment");
    assert!(assignment.contains(&BackendFeature::NumericEvaluation));
    assert!(assignment.contains(&BackendFeature::ExactRationals));
    assert!(assignment.contains(&BackendFeature::SessionAssignments));
    assert!(assignment.contains(&BackendFeature::Replay));
    assert!(!assignment.contains(&BackendFeature::SymbolicEvaluation));

    for input in [
        "1 + 2*3",
        "1/3",
        "1.5",
        "x = 4",
        "r = 1/3",
        "2x + 1",
        "pi",
        "e",
        "i^2",
        "sin(pi/2)",
        "log(x)",
        "ln(x)",
        "round(2.5)",
        "floor(2.5)",
        "ceil(2.5)",
        "sign(-2)",
        "sgn(-2)",
        "asinh(1)",
        "acosh(2)",
        "atanh(1/2)",
        "conjugate(3 + 4i)",
        "[1, 2, 3]",
        "[[1, 2], [3, 4]]",
        "det([[1, 2], [3, 4]])",
        "transpose([[1, 2], [3, 4]])",
        "inverse([[1, 2], [3, 4]])",
        "rank([[1, 2], [3, 4]])",
        "trace([[1, 2], [3, 4]])",
        "eigenvalues([[1, 2], [3, 4]])",
        "dot([1, 2, 3], [4, 5, 6])",
        "cross([1, 2, 3], [4, 5, 6])",
        "norm([3, 4])",
        "5!",
        "factorial(5)",
        "binom(5, 2)",
        "choose(5, 2)",
    ] {
        let required = required_features_for_capabilities(input, &caps)
            .unwrap_or_else(|diags| panic!("{input}: {diags:?}"));
        let missing = missing_features(&caps, &required);
        assert!(missing.is_empty(), "{input}: {missing:?} ({required:?})");
    }

    for (input, expected) in [
        ("phi = const", BackendFeature::SymbolicEvaluation),
        ("int x dx", BackendFeature::Calculus),
        ("solve(x^2 = 4, x)", BackendFeature::Solve),
        ("y' == k*y", BackendFeature::Odes),
        ("u_t + c*u_x == 0", BackendFeature::Pdes),
        ("normal(0, 1, x)", BackendFeature::Distributions),
        ("mean([1, 2])", BackendFeature::Statistics),
        ("laplace(1, t, s)", BackendFeature::Transforms),
        ("5 m", BackendFeature::UnitsConversions),
        ("5 m to ft", BackendFeature::UnitsConversions),
        ("#c", BackendFeature::PhysicalConstants),
        ("plot x^2 0 2", BackendFeature::Plots),
        ("sage: 1 + 1", BackendFeature::RawCode),
        ("foo(x)", BackendFeature::AdvancedHelpers),
        ("steps(int x^2 dx)", BackendFeature::AdvancedHelpers),
    ] {
        let required = required_features_for_capabilities(input, &caps)
            .unwrap_or_else(|diags| panic!("{input}: {diags:?}"));
        let missing = missing_features(&caps, &required);
        assert!(
            missing.contains(&expected),
            "{input}: expected missing {expected:?} in {missing:?} ({required:?})"
        );
        let message = caps.unsupported_message_with_backend_name(expected, "Julia");
        assert!(message.contains("Julia"), "{message}");
        assert!(message.contains("SageMath"), "{message}");
        assert!(message.contains("Settings"), "{message}");
    }

    // Disabling exact rationals shifts division to the numeric feature while
    // keeping the same Julia capability decision.
    let exact_off_manifest = crate::cas::load_manifest(
        &crate::cas::JULIA_MANIFEST_TOML
            .replace("exact_rationals = true", "exact_rationals = false"),
    )
    .expect("julia exact-off manifest");
    let exact_off_caps = exact_off_manifest.capabilities.to_backend_capabilities(id);
    let division = required_features_for_capabilities("1/3", &exact_off_caps).expect("division");
    assert!(division.contains(&BackendFeature::NumericEvaluation));
    assert!(!division.contains(&BackendFeature::ExactRationals));
    assert!(missing_features(&exact_off_caps, &division).is_empty());

    // Existing backends keep their previous classifications.
    let neutral = features("x + 1");
    assert!(neutral.contains(&BackendFeature::SymbolicEvaluation));
    assert!(!neutral.contains(&BackendFeature::NumericEvaluation));
    let neutral_div = features("1/2");
    assert!(neutral_div.contains(&BackendFeature::ExactRationals));
    assert!(!neutral_div.contains(&BackendFeature::NumericEvaluation));
    let sympy = BackendCapabilities::sympy();
    for input in ["1/2", "x^2 + 1", "sin(x)", "det([[1,2],[3,4]])", "n!"] {
        let required = required_features_for_capabilities(input, &sympy)
            .unwrap_or_else(|diags| panic!("{input}: {diags:?}"));
        assert!(
            missing_features(&sympy, &required).is_empty(),
            "SymPy classification changed for {input}: {required:?}"
        );
    }
}
