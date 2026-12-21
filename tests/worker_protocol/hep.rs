use crate::support::*;
use localcas::sage::protocol::EvalKind;

#[test]
fn hep_worked_examples_evaluate_to_expected_numbers_in_worker() {
    use std::f64::consts::PI;

    let mut worker = Worker::spawn();
    let example = |id: &str| {
        localcas::help::examples::all_examples()
            .iter()
            .find(|entry| entry.id == id)
            .unwrap_or_else(|| panic!("missing example {id}"))
    };
    let evaluate_numeric = |worker: &mut Worker, id: u64, input: &str| -> f64 {
        let compiled = localcas::mathlang::compile(input)
            .unwrap_or_else(|diags| panic!("example `{input}` failed to compile: {diags:?}"));
        let code = format!("N({}, digits=30)", compiled.sage_code);
        let r = expect_result(worker.eval(id, EvalKind::Expression, &code));
        assert!(r.ok, "evaluating `{input}` failed: {:?}", r.error);
        let text = r.text.expect("numeric result text");
        text.trim()
            .parse::<f64>()
            .unwrap_or_else(|err| panic!("could not parse numeric result {text:?}: {err}"))
    };

    let momentum_example = example("hep-two-body-momentum");
    let momentum = evaluate_numeric(&mut worker, 9001, momentum_example.input);
    let expected_momentum = ((100.0_f64 - 9.0) * (100.0 - 1.0)).sqrt() / 20.0;
    assert!(
        (momentum - expected_momentum).abs() < 1e-9,
        "two-body momentum example evaluated to {momentum}, expected {expected_momentum}"
    );
    assert!(
        (momentum - 4.745_787_605_866_912).abs() < 1e-6,
        "two-body momentum should be about 4.746 GeV, got {momentum}"
    );

    let width_example = example("hep-two-body-width");
    let width = evaluate_numeric(&mut worker, 9002, width_example.input);
    let expected_width = 1.5 * 12.0 / (8.0 * PI * 25.0);
    assert!(
        (width - expected_width).abs() < 1e-12,
        "two-body width example evaluated to {width}, expected {expected_width}"
    );
    assert!(
        (width - 0.028_647_889_756_541_16).abs() < 1e-9,
        "two-body width should be about 0.02865 GeV, got {width}"
    );
    let stale_wrong_width = 12.0 * (2.5_f64.powi(2) - 1.0).sqrt() / (8.0 * PI * 25.0);
    assert!(
        (width - stale_wrong_width).abs() > 1e-4,
        "sanity: stale wrong p=sqrt(2.5^2-1^2) value {stale_wrong_width} must not match"
    );
}

#[test]
fn curated_builtin_constant_examples_evaluate_with_coherent_units() {
    use std::f64::consts::PI;

    let mut worker = Worker::spawn();
    let cases = [
        ("physics-kinematics", 0.5 * 9.80665 * 9.0, 1e-9, "m"),
        (
            "physics-pendulum",
            2.0 * PI * (2.0_f64 / 9.80665).sqrt(),
            1e-9,
            "s",
        ),
        (
            "hep-higgs-vev",
            1.0 / (2.0_f64.sqrt() * 1.1663787e-5).sqrt(),
            1e-9,
            "GeV",
        ),
        (
            "hep-rydberg-transition",
            13.60569312299 * (1.0 / 4.0 - 1.0 / 9.0),
            1e-12,
            "eV",
        ),
    ];
    for (index, (id, expected, tolerance, unit)) in cases.into_iter().enumerate() {
        let entry = localcas::help::examples::all_examples()
            .iter()
            .find(|entry| entry.id == id)
            .unwrap_or_else(|| panic!("missing curated example {id}"));
        let compiled = localcas::mathlang::compile(entry.input)
            .unwrap_or_else(|diags| panic!("curated example {id} failed to compile: {diags:?}"));
        let outcome = expect_result(worker.eval(
            index as u64 + 9_100,
            EvalKind::Expression,
            &format!("N({}, digits=30)", compiled.sage_code),
        ));
        assert_unit_quantity(&outcome, entry.input, expected, tolerance, unit);
    }
}
