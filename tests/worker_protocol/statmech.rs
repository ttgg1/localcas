use crate::support::*;
use localcas::sage::protocol::{EvalKind, Request};

#[test]
fn statistics_accept_exact_symbolic_approx_and_reserved_errors() {
    let mut worker = Worker::spawn();
    let mut next_id = 7000u64;
    let mut eval_input = |worker: &mut Worker, input: &str, friendly: bool| {
        let id = next_id;
        next_id += 1;
        let code = if friendly {
            friendly_code(input)
        } else {
            input.to_string()
        };
        expect_result(worker.eval(id, EvalKind::Expression, &code))
    };

    for (input, text) in [
        ("mean([1, 2, 3, 4])", "5/2"),
        ("variance([1, 2, 3, 4])", "5/4"),
        ("stddev([1, 2, 3, 4])", "1/2*sqrt(5)"),
        ("mean([1, 2])", "3/2"),
        ("variance([1, 2])", "1/4"),
        ("stddev([1, 2])", "1/2"),
        ("stddev([1, 4])", "3/2"),
        ("mean([1/2, 1/3])", "5/12"),
        ("mean([x, y])", "1/2*x + 1/2*y"),
        ("variance([x, y])", "1/4*(x - y)^2"),
    ] {
        let r = eval_input(&mut worker, input, true);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(r.text.as_deref(), Some(text), "{input}");
        assert!(r.latex.is_some(), "{input} missing latex");
    }

    // Greek names normalize to ASCII identifiers and stay symbolic.
    let r = eval_input(&mut worker, "mean([φ, 1])", true);
    assert!(r.ok, "mean([φ, 1]) failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("1/2*phi + 1/2"));
    assert!(r.latex.as_deref().unwrap_or("").contains(r"\phi"));
    let r = eval_input(&mut worker, "stddev([φ, 1])", true);
    assert!(r.ok, "stddev([φ, 1]) failed: {:?}", r.error);
    assert!(r.latex.as_deref().unwrap_or("").contains(r"\phi"));

    // Symbolic/list checks remain exact via Sage expression simplification.
    let r = eval_input(
        &mut worker,
        "simplify(variance([x, y]) - 1/4*(x - y)^2)",
        true,
    );
    assert!(r.ok, "variance identity failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("0"));

    // Assigned vectors and direct worker lists are both accepted.
    let r = assign_friendly(&mut worker, 7080, "v = [1, 2, 3, 4]", "v");
    assert!(r.ok, "assign v failed: {:?}", r.error);
    let r = eval_input(&mut worker, "mean(v)", true);
    assert!(r.ok, "mean(v) failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("5/2"));
    let r = eval_input(&mut worker, "__localcas_stats_mean__([1, 2, 3, 4])", false);
    assert!(r.ok, "direct stats helper failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("5/2"));

    // approx works on returned statistics.
    let r = eval_input(&mut worker, "approx(mean([1, 2, 3, 4]))", true);
    assert!(r.ok, "approx mean failed: {:?}", r.error);
    assert_numeric(r.text.as_deref(), 2.5, 1e-9, "approx mean");
    let r = eval_input(&mut worker, "approx(stddev([1, 2, 3, 4]))", true);
    assert!(r.ok, "approx stddev failed: {:?}", r.error);
    assert_numeric(
        r.text.as_deref(),
        5.0_f64.sqrt() / 2.0,
        1e-9,
        "approx stddev",
    );

    // Wrong runtime types, empty lists, and non-scalar entries give friendly
    // ValueErrors naming the helper and offending kind.
    let r = assign_friendly(&mut worker, 7090, "M = [[1, 2], [3, 4]]", "M");
    assert!(r.ok, "assign M failed: {:?}", r.error);
    for (input, helper, needle) in [
        ("mean(5)", "mean", "scalar"),
        ("variance(M)", "variance", "matrix"),
        ("stddev(5)", "stddev", "scalar"),
    ] {
        let r = eval_input(&mut worker, input, true);
        assert!(!r.ok, "{input} should fail");
        let err = r.error.expect("missing stats type error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        let message = err.message.to_lowercase();
        for expected in [helper, "vector or list", needle] {
            assert!(
                message.contains(expected),
                "{input}: expected {expected:?} in {:?}",
                err.message
            );
        }
    }
    for (code, needles) in [
        (
            "__localcas_stats_mean__([])",
            &["mean", "non-empty", "vector or list"][..],
        ),
        (
            "__localcas_stats_variance__(\"abc\")",
            &["variance", "vector or list", "string"][..],
        ),
        (
            "__localcas_stats_mean__([1, \"x\"])",
            &["mean", "entry 2", "string"][..],
        ),
        (
            "__localcas_stats_stddev__(M)",
            &["stddev", "vector or list", "matrix"][..],
        ),
        (
            "__localcas_stats_mean__([[1, 2]])",
            &["mean", "entry 1", "list"][..],
        ),
        (
            "__localcas_stats_mean__([M, 1])",
            &["mean", "entry 1", "matrix"][..],
        ),
    ] {
        let r = eval_input(&mut worker, code, false);
        assert!(!r.ok, "{code} should fail");
        let err = r.error.expect("missing stats runtime error");
        assert_eq!(err.kind, "ValueError", "{code}: {err:?}");
        let message = err.message.to_lowercase();
        for needle in needles {
            assert!(
                message.contains(needle),
                "{code}: expected {needle:?} in {:?}",
                err.message
            );
        }
    }

    // Direct helper calls validate arity with friendly messages.
    for (code, needles) in [
        (
            "__localcas_stats_mean__()",
            &["mean", "1 argument", "mean(v)"][..],
        ),
        (
            "__localcas_stats_variance__(1, 2)",
            &["variance", "1 argument", "variance(v)"][..],
        ),
        (
            "__localcas_stats_stddev__()",
            &["stddev", "1 argument", "stddev(v)"][..],
        ),
    ] {
        let r = eval_input(&mut worker, code, false);
        assert!(!r.ok, "{code} should fail");
        let err = r.error.expect("missing stats arity error");
        assert_eq!(err.kind, "ValueError", "{code}: {err:?}");
        let message = err.message.to_lowercase();
        for needle in needles {
            assert!(
                message.contains(needle),
                "{code}: expected {needle:?} in {:?}",
                err.message
            );
        }
    }

    // Worker survives all friendly errors.
    let r = eval_input(&mut worker, "2+2", false);
    assert!(r.ok, "worker should survive: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));
}

#[test]
fn statmech_accept_exact_symbolic_approx_plot_canonical_energy_and_constants() {
    let mut worker = Worker::spawn();
    let mut next_id = 7200u64;
    let mut eval_input = |worker: &mut Worker, input: &str, friendly: bool| {
        let id = next_id;
        next_id += 1;
        let code = if friendly {
            friendly_code(input)
        } else {
            input.to_string()
        };
        expect_result(worker.eval(id, EvalKind::Expression, &code))
    };

    for (input, text) in [
        ("boltzmann(E, T)", "e^(-E/T)"),
        ("boltzmann(1, 2)", "e^(-1/2)"),
        ("fermi_dirac(0, 0, T)", "1/2"),
        ("fermi_dirac(0, 0, 1)", "1/2"),
        ("fermi_dirac(E, mu, T)", "1/(e^((E - mu)/T) + 1)"),
        ("bose_einstein(E, mu, T)", "1/(e^((E - mu)/T) - 1)"),
        (
            "maxwell_boltzmann(m, T, v)",
            "sqrt(2)*v^2*(m/T)^(3/2)*e^(-1/2*m*v^2/T)/sqrt(pi)",
        ),
        ("partition([[0, 1], [1, 3]], T)", "3*e^(-1/T) + 1"),
        ("partition([[0, 1]], T)", "1"),
    ] {
        let r = eval_input(&mut worker, input, true);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(r.text.as_deref(), Some(text), "{input}");
        assert!(r.latex.is_some(), "{input} missing latex");
    }

    let r = eval_input(&mut worker, "partition([[0, 1], [1, 3]], T)", true);
    assert_eq!(
        r.latex.as_deref(),
        Some(r"3 \, e^{\left(-\frac{1}{T}\right)} + 1")
    );

    // Symbolic partition sums with general labels stay symbolic.
    let r = eval_input(&mut worker, "partition([[E1, 2], [E2, 1]], T)", true);
    assert!(r.ok, "symbolic partition failed: {:?}", r.error);
    assert!(r.latex.is_some());
    let r = eval_input(
        &mut worker,
        "simplify(maxwell_boltzmann(1, 1, v) - sqrt(2/pi)*v^2*exp(-v^2/2))",
        true,
    );
    assert!(r.ok, "MB identity failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("0"));

    // Canonical average energy relation U = T^2 * d/dT ln Z (kB = 1).
    let r = eval_input(
        &mut worker,
        "T^2*d/dT ln(partition([[0, 1], [1, 3]], T))",
        true,
    );
    assert!(r.ok, "canonical energy derivative failed: {:?}", r.error);
    assert!(r.latex.is_some());
    assert_eq!(r.text.as_deref(), Some("3*e^(-1/T)/(3*e^(-1/T) + 1)"));
    let r = eval_input(
        &mut worker,
        "simplify(T^2*(d/dT ln(partition([[0, 1], [1, 3]], T))) - 3*e^(-1/T)/(1 + 3*e^(-1/T)))",
        true,
    );
    assert!(r.ok, "canonical energy identity failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("0"));

    // approx works numerically for every statistical-mechanics helper.
    let r = eval_input(&mut worker, "approx(boltzmann(1, 2))", true);
    assert!(r.ok, "approx boltzmann failed: {:?}", r.error);
    assert_numeric(
        r.text.as_deref(),
        (-0.5_f64).exp(),
        1e-9,
        "approx boltzmann",
    );
    let r = eval_input(&mut worker, "approx(fermi_dirac(0, 0, 1))", true);
    assert!(r.ok, "approx fermi_dirac failed: {:?}", r.error);
    assert_numeric(r.text.as_deref(), 0.5, 1e-9, "approx fermi_dirac");
    let r = eval_input(&mut worker, "approx(bose_einstein(2, 0, 1))", true);
    assert!(r.ok, "approx bose_einstein failed: {:?}", r.error);
    assert_numeric(
        r.text.as_deref(),
        1.0 / (2.0_f64.exp() - 1.0),
        1e-9,
        "approx bose_einstein",
    );
    let expected_mb = (2.0_f64 / std::f64::consts::PI).sqrt()
        * (1.0_f64 / 2.0_f64).powf(1.5)
        * 3.0_f64.powi(2)
        * (-3.0_f64.powi(2) / (2.0 * 2.0)).exp();
    let r = eval_input(&mut worker, "approx(maxwell_boltzmann(1, 2, 3))", true);
    assert!(r.ok, "approx maxwell_boltzmann failed: {:?}", r.error);
    assert_numeric(
        r.text.as_deref(),
        expected_mb,
        1e-9,
        "approx maxwell_boltzmann",
    );
    let r = eval_input(&mut worker, "approx(partition([[0, 1], [1, 3]], 1))", true);
    assert!(r.ok, "approx partition failed: {:?}", r.error);
    assert_numeric(
        r.text.as_deref(),
        1.0 + 3.0 * (-1.0_f64).exp(),
        1e-9,
        "approx partition",
    );

    // Plot integration with the Maxwell-Boltzmann speed PDF.
    let dir = std::env::temp_dir().join(format!("localcas-statmech-plot-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let plot_path = dir.join("maxwell_boltzmann.png");
    let _ = std::fs::remove_file(&plot_path);
    let response = worker.send(&Request::Eval {
        id: 7280,
        kind: EvalKind::Plot,
        code: friendly_code("plot(maxwell_boltzmann(1, 1, v), v=0..3)"),
        name: None,
        plot_path: Some(plot_path.to_string_lossy().into_owned()),
        plot_style: None,
        plot_params: None,
        replay: false,
    });
    let r = expect_result(response);
    assert!(r.ok, "maxwell_boltzmann plot failed: {:?}", r.error);
    assert_eq!(
        r.image_path.as_deref(),
        Some(plot_path.to_string_lossy().as_ref())
    );
    assert!(plot_path.is_file(), "plot image was not written");
    let _ = std::fs::remove_dir_all(&dir);

    // Symbolic constants compose and stay symbolic.
    let r = assign_friendly(&mut worker, 7290, "phi = const", "phi");
    assert!(r.ok, "assign phi failed: {:?}", r.error);
    for (input, text) in [
        ("mean([phi, 1])", "1/2*phi + 1/2"),
        ("boltzmann(phi, T)", "e^(-phi/T)"),
        ("fermi_dirac(phi, 0, T)", "1/(e^(phi/T) + 1)"),
        ("partition([[phi, 1]], T)", "e^(-phi/T)"),
    ] {
        let r = eval_input(&mut worker, input, true);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(r.text.as_deref(), Some(text), "{input}");
        assert!(
            r.latex.as_deref().unwrap_or("").contains(r"\phi"),
            "{input}: {:?}",
            r.latex
        );
    }
    let r = eval_input(&mut worker, "maxwell_boltzmann(phi, T, v)", true);
    assert!(r.ok, "symbolic mass MB failed: {:?}", r.error);
    assert!(r.latex.as_deref().unwrap_or("").contains(r"\phi"));

    // Greek names normalize and remain symbolic.
    let r = eval_input(&mut worker, "boltzmann(ε, τ)", true);
    assert!(r.ok, "Greek boltzmann failed: {:?}", r.error);
    let latex = r.latex.as_deref().unwrap_or("");
    assert!(latex.contains(r"\epsilon"), "{latex:?}");
    assert!(latex.contains(r"\tau"), "{latex:?}");
    assert!(r.text.as_deref().unwrap_or("").contains("epsilon"));
    assert!(r.text.as_deref().unwrap_or("").contains("tau"));
    let r = eval_input(&mut worker, "fermi_dirac(ε, μ, τ)", true);
    assert!(r.ok, "Greek fermi_dirac failed: {:?}", r.error);
    assert!(r.latex.as_deref().unwrap_or("").contains(r"\mu"));
    let r = eval_input(&mut worker, "bose_einstein(ε, μ, τ)", true);
    assert!(r.ok, "Greek bose_einstein failed: {:?}", r.error);
    assert!(r.latex.as_deref().unwrap_or("").contains(r"\mu"));
    let r = eval_input(&mut worker, "partition([[φ, 1]], τ)", true);
    assert!(r.ok, "Greek partition failed: {:?}", r.error);
    let latex = r.latex.as_deref().unwrap_or("");
    assert!(latex.contains(r"\phi"), "{latex:?}");
    assert!(latex.contains(r"\tau"), "{latex:?}");

    // Assignments and strict replay keep helpers working.
    let r = assign_friendly(&mut worker, 7300, "Z = partition([[0, 1], [1, 3]], T)", "Z");
    assert!(r.ok, "assign Z failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("3*e^(-1/T) + 1"));
    let replayed = expect_result(worker.send(&Request::Eval {
        id: 7301,
        kind: EvalKind::Expression,
        code: friendly_code("2*Z"),
        name: None,
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: true,
    }));
    assert!(replayed.ok, "strict replay Z failed: {:?}", replayed.error);
    assert_eq!(replayed.text.as_deref(), Some("6*e^(-1/T) + 2"));
}

#[test]
fn statmech_errors_domain_validation_and_worker_survival() {
    let mut worker = Worker::spawn();
    let mut next_id = 7400u64;
    let mut eval_input = |worker: &mut Worker, input: &str, friendly: bool| {
        let id = next_id;
        next_id += 1;
        let code = if friendly {
            friendly_code(input)
        } else {
            input.to_string()
        };
        expect_result(worker.eval(id, EvalKind::Expression, &code))
    };

    // Concrete non-positive temperature (and MB mass) are friendly ValueError.
    for (input, helper, needles) in [
        ("boltzmann(1, 0)", "boltzmann", &["temperature", "> 0"][..]),
        ("boltzmann(1, -2)", "boltzmann", &["temperature", "> 0"][..]),
        (
            "fermi_dirac(0, 0, 0)",
            "fermi_dirac",
            &["temperature", "> 0"][..],
        ),
        (
            "bose_einstein(1, 0, -1)",
            "bose_einstein",
            &["temperature", "> 0"][..],
        ),
        (
            "maxwell_boltzmann(1, 0, 1)",
            "maxwell_boltzmann",
            &["temperature", "> 0"][..],
        ),
        (
            "maxwell_boltzmann(0, 1, 1)",
            "maxwell_boltzmann",
            &["mass", "> 0"][..],
        ),
        (
            "maxwell_boltzmann(-2, 1, 1)",
            "maxwell_boltzmann",
            &["mass", "> 0"][..],
        ),
        (
            "partition([[0, 1]], 0)",
            "partition",
            &["temperature", "> 0"][..],
        ),
        (
            "partition([[0, 1]], -1)",
            "partition",
            &["temperature", "> 0"][..],
        ),
    ] {
        let r = eval_input(&mut worker, input, true);
        assert!(!r.ok, "{input} should fail");
        let err = r.error.expect("missing statmech domain error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        let message = err.message.to_lowercase();
        for needle in std::iter::once(helper).chain(needles.iter().copied()) {
            assert!(
                message.contains(needle),
                "{input}: expected {needle:?} in {:?}",
                err.message
            );
        }
        assert!(
            message.contains("positive"),
            "{input}: expected positive wording in {:?}",
            err.message
        );
    }

    // Runtime non-scalar arguments give friendly ValueError naming argument.
    let r = assign_friendly(&mut worker, 7450, "v = [1, 2]", "v");
    assert!(r.ok, "assign v failed: {:?}", r.error);
    let r = assign_friendly(&mut worker, 7451, "M = [[1, 2], [3, 4]]", "M");
    assert!(r.ok, "assign M failed: {:?}", r.error);
    for (input, helper, arg, kind) in [
        ("boltzmann(v, 1)", "boltzmann", "e", "vector"),
        ("fermi_dirac(E, v, 1)", "fermi_dirac", "mu", "vector"),
        ("bose_einstein(E, mu, M)", "bose_einstein", "t", "matrix"),
        (
            "maxwell_boltzmann(M, 1, 1)",
            "maxwell_boltzmann",
            "m",
            "matrix",
        ),
    ] {
        let r = eval_input(&mut worker, input, true);
        assert!(!r.ok, "{input} should fail");
        let err = r.error.expect("missing statmech scalar error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        let message = err.message.to_lowercase();
        for needle in [helper, "scalar", arg, kind] {
            assert!(
                message.contains(needle),
                "{input}: expected {needle:?} in {:?}",
                err.message
            );
        }
    }

    // Partition validates runtime level shapes, including direct helper calls.
    for (code, needles) in [
        (
            "__localcas_statmech_partition__([0, 1], 1)",
            &["partition", "levels", "matrix", "list"][..],
        ),
        (
            "__localcas_statmech_partition__(vector([0, 1]), 1)",
            &["partition", "levels", "matrix", "vector"][..],
        ),
        (
            "__localcas_statmech_partition__(5, 1)",
            &["partition", "levels", "matrix", "scalar"][..],
        ),
        (
            "__localcas_statmech_partition__(matrix(SR, [[0, 1, 2]]), 1)",
            &["partition", "row 1", "3 entries", "exactly 2"][..],
        ),
        (
            "__localcas_statmech_partition__(matrix(SR, [[0], [1]]), 1)",
            &["partition", "row 1", "1 entry", "exactly 2"][..],
        ),
        (
            "__localcas_statmech_partition__(matrix(SR, [[0, 1]]), vector([1, 2]))",
            &["partition", "scalar", "t", "vector"][..],
        ),
    ] {
        let r = eval_input(&mut worker, code, false);
        assert!(!r.ok, "{code} should fail");
        let err = r.error.expect("missing partition shape error");
        assert_eq!(err.kind, "ValueError", "{code}: {err:?}");
        let message = err.message.to_lowercase();
        for needle in needles {
            assert!(
                message.contains(needle),
                "{code}: expected {needle:?} in {:?}",
                err.message
            );
        }
    }

    // Symbolic temperature and mass remain allowed (not rejected as <= 0).
    for input in [
        "boltzmann(1, T)",
        "fermi_dirac(1, 0, T)",
        "bose_einstein(1, 0, T)",
        "maxwell_boltzmann(m, T, 1)",
        "maxwell_boltzmann(1, T, 1)",
        "partition([[0, 1]], T)",
    ] {
        let r = eval_input(&mut worker, input, true);
        assert!(r.ok, "{input} should stay symbolic: {:?}", r.error);
        assert!(r.latex.is_some(), "{input} missing latex");
    }

    // Direct helper arity diagnostics stay friendly.
    for (code, needles) in [
        (
            "__localcas_statmech_boltzmann__(1)",
            &["boltzmann", "2 arguments", "boltzmann(e, t)"][..],
        ),
        (
            "__localcas_statmech_fermi_dirac__(1, 2)",
            &["fermi_dirac", "3 arguments", "fermi_dirac(e, mu, t)"][..],
        ),
        (
            "__localcas_statmech_bose_einstein__()",
            &["bose_einstein", "3 arguments", "bose_einstein(e, mu, t)"][..],
        ),
        (
            "__localcas_statmech_maxwell_boltzmann__(1, 2)",
            &[
                "maxwell_boltzmann",
                "3 arguments",
                "maxwell_boltzmann(m, t, v)",
            ][..],
        ),
        (
            "__localcas_statmech_partition__(matrix(SR, [[0, 1]]))",
            &["partition", "2 arguments", "partition(levels, t)"][..],
        ),
    ] {
        let r = eval_input(&mut worker, code, false);
        assert!(!r.ok, "{code} should fail");
        let err = r.error.expect("missing statmech arity error");
        assert_eq!(err.kind, "ValueError", "{code}: {err:?}");
        let message = err.message.to_lowercase();
        for needle in needles {
            assert!(
                message.contains(needle),
                "{code}: expected {needle:?} in {:?}",
                err.message
            );
        }
    }

    // Worker survives all friendly errors and still evaluates normally.
    let r = eval_input(&mut worker, "2+2", false);
    assert!(r.ok, "worker should survive: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));
    let r = eval_input(&mut worker, "boltzmann(1, 2)", true);
    assert!(r.ok, "worker should still evaluate: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("e^(-1/2)"));
}
