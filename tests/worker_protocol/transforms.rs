use crate::support::*;
use localcas::sage::protocol::{EvalKind, Request};

#[test]
fn laplace_and_fourier_transforms_acceptance_examples() {
    let mut worker = Worker::spawn();
    let mut next_id = 2000u64;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    for (input, text, latex) in [
        ("laplace(1, t, s)", "1/s", r"\frac{1}{s}"),
        ("laplace(exp(-a*t), t, s)", "1/(a + s)", r"\frac{1}{a + s}"),
        ("laplace(t^2, t, s)", "2/s^3", r"\frac{2}{s^{3}}"),
        (
            "laplace(sin(omega*t), t, s)",
            "omega/(omega^2 + s^2)",
            r"\frac{\omega}{\omega^{2} + s^{2}}",
        ),
        (
            "laplace(cos(omega*t), t, s)",
            "s/(omega^2 + s^2)",
            r"\frac{s}{\omega^{2} + s^{2}}",
        ),
        (
            "inverse_laplace(1/(s + a), s, t)",
            "e^(-a*t)",
            r"e^{\left(-a t\right)}",
        ),
        ("inverse_laplace(1/s, s, t)", "1", "1"),
        (
            "inverse_laplace(1/(s^2 + 1), s, t)",
            "sin(t)",
            r"\sin\left(t\right)",
        ),
        (
            "inverse_laplace(s/(s^2 + omega^2), s, t)",
            "cos(omega*t)",
            r"\cos\left(\omega t\right)",
        ),
        (
            "inverse_laplace(1/(s*(s + 1)), s, t)",
            "-e^(-t) + 1",
            r"-e^{\left(-t\right)} + 1",
        ),
        (
            "fourier(exp(-x^2), x, k)",
            "sqrt(pi)*e^(-1/4*k^2)",
            r"\sqrt{\pi} e^{\left(-\frac{1}{4} \, k^{2}\right)}",
        ),
        (
            "inverse_fourier(sqrt(pi)*exp(-k^2/4), k, x)",
            "e^(-x^2)",
            r"e^{\left(-x^{2}\right)}",
        ),
    ] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(r.text.as_deref(), Some(text), "{input}");
        assert_eq!(r.latex.as_deref(), Some(latex), "{input}");
        if input.contains("inverse_laplace") {
            assert!(
                !r.text.as_deref().unwrap_or("").contains("Heaviside"),
                "{input}: causal Heaviside should be stripped"
            );
            assert!(
                !r.latex.as_deref().unwrap_or("").contains("Heaviside"),
                "{input}: causal Heaviside should be stripped"
            );
        }
    }

    // Arithmetic composition, Greek normalization, and nested inverse round-trips.
    for (input, text, latex) in [
        ("2 * laplace(1, t, s)", "2/s", r"\frac{2}{s}"),
        (
            "1 + laplace(exp(-a*t), t, s)",
            "1/(a + s) + 1",
            r"\frac{1}{a + s} + 1",
        ),
        (
            "inverse_laplace(laplace(exp(-a*t), t, s), s, t)",
            "e^(-a*t)",
            r"e^{\left(-a t\right)}",
        ),
        (
            "inverse_fourier(fourier(exp(-x^2), x, k), k, x)",
            "e^(-x^2)",
            r"e^{\left(-x^{2}\right)}",
        ),
        (
            "laplace(exp(-alpha*t), t, s)",
            "1/(alpha + s)",
            r"\frac{1}{\alpha + s}",
        ),
    ] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(r.text.as_deref(), Some(text), "{input}");
        assert_eq!(r.latex.as_deref(), Some(latex), "{input}");
    }

    // Declared symbolic constants stay symbolic parameters.
    let r = assign_friendly(&mut worker, 2030, "a = const", "a");
    assert!(r.ok, "declaring a failed: {:?}", r.error);
    let r = eval(&mut worker, "laplace(exp(-a*t), t, s)");
    assert!(
        r.ok,
        "laplace with declared constant a failed: {:?}",
        r.error
    );
    assert_eq!(r.text.as_deref(), Some("1/(a + s)"));
    assert_eq!(r.latex.as_deref(), Some(r"\frac{1}{a + s}"));

    let r = assign_friendly(&mut worker, 2031, "a = const", "a");
    assert!(r.ok);
    let r = eval(&mut worker, "fourier(a*exp(-x^2), x, k)");
    assert!(
        r.ok,
        "fourier with declared constant a failed: {:?}",
        r.error
    );
    assert_eq!(r.text.as_deref(), Some("sqrt(pi)*a*e^(-1/4*k^2)"));
    assert_eq!(
        r.latex.as_deref(),
        Some(r"\sqrt{\pi} a e^{\left(-\frac{1}{4} \, k^{2}\right)}")
    );

    let r = eval(
        &mut worker,
        "inverse_laplace(laplace(exp(-a*t), t, s), s, t)",
    );
    assert!(r.ok, "nested round-trip failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("e^(-a*t)"));
}

#[test]
fn transforms_validate_targets_declared_constants_types_and_helpers() {
    let mut worker = Worker::spawn();
    let mut next_id = 2100u64;
    let mut eval_code = |worker: &mut Worker, code: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, code))
    };

    // Target/source cannot be declared symbolic constants.
    let r = assign_friendly(&mut worker, 2110, "s = const", "s");
    assert!(r.ok);
    let r = eval_code(&mut worker, &friendly_code("laplace(1, t, s)"));
    assert!(!r.ok, "declared constant target should fail");
    let err = r.error.expect("missing error");
    assert_eq!(err.kind, "ValueError", "{err:?}");
    for needle in ["laplace", "declared symbolic constant", "target", "`s`"] {
        assert!(
            err.message.contains(needle),
            "expected {needle:?} in {:?}",
            err.message
        );
    }
    assert!(!err.message.contains("Traceback"), "{}", err.message);

    let r = assign_friendly(&mut worker, 2111, "t = const", "t");
    assert!(r.ok);
    let r = eval_code(&mut worker, &friendly_code("laplace(exp(-a*t), t, u)"));
    assert!(!r.ok, "declared constant source should fail");
    let err = r.error.expect("missing error");
    assert_eq!(err.kind, "ValueError", "{err:?}");
    for needle in ["laplace", "declared symbolic constant", "source", "`t`"] {
        assert!(
            err.message.contains(needle),
            "expected {needle:?} in {:?}",
            err.message
        );
    }
    assert!(!err.message.contains("Traceback"), "{}", err.message);

    // Direct helper validation on a clean worker: arity, names, conflicts,
    // freshness, and scalar types.
    let mut helper_worker = Worker::spawn();
    for (code, needles) in [
        ("__localcas_laplace__()", &["laplace", "3"][..]),
        (
            "__localcas_laplace__(1, 't')",
            &["laplace", "3", "got 2"][..],
        ),
        (
            "__localcas_laplace__(1, 't', 't')",
            &["laplace", "distinct", "`t`"][..],
        ),
        (
            "__localcas_laplace__(1, 'i', 's')",
            &["laplace", "imaginary unit", "`i`"][..],
        ),
        (
            "__localcas_laplace__(1, 't', 'I')",
            &["laplace", "imaginary unit", "`I`"][..],
        ),
        (
            "__localcas_laplace__(1, 'sin', 's')",
            &["laplace", "reserved", "`sin`"][..],
        ),
        (
            "__localcas_laplace__(1, 'bad name', 's')",
            &["laplace", "identifier", "bad name"][..],
        ),
        (
            "__localcas_laplace__(t*s, 't', 's')",
            &["laplace", "target", "fresh", "`s`"][..],
        ),
        (
            "__localcas_fourier__([1, 2], 'x', 'k')",
            &["fourier", "scalar", "list"][..],
        ),
        (
            "__localcas_inverse_fourier__(1, 'k', 3)",
            &["inverse_fourier", "string"][..],
        ),
        (
            "__localcas_laplace__('not a scalar', 't', 's')",
            &["laplace", "could not convert"][..],
        ),
    ] {
        let r = eval_code(&mut helper_worker, code);
        assert!(!r.ok, "{code} should fail");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{code}: {err:?}");
        for needle in needles {
            assert!(
                err.message.contains(needle),
                "{code}: expected {needle:?} in {:?}",
                err.message
            );
        }
        assert!(
            !err.message.contains("Traceback"),
            "{code}: {}",
            err.message
        );
    }

    // Runtime non-scalars from assigned session values.
    let mut worker2 = Worker::spawn();
    let r = assign_friendly(&mut worker2, 2130, "v = [1, 2, 3]", "v");
    assert!(r.ok, "vector assignment failed: {:?}", r.error);
    let r = expect_result(worker2.eval(
        2131,
        EvalKind::Expression,
        &friendly_code("laplace(v, t, s)"),
    ));
    assert!(!r.ok, "vector transform input should fail");
    let err = r.error.expect("missing error");
    assert_eq!(err.kind, "ValueError", "{err:?}");
    for needle in ["laplace", "scalar", "vector"] {
        assert!(
            err.message.contains(needle),
            "expected {needle:?} in {:?}",
            err.message
        );
    }
    let r = expect_result(worker2.eval(2132, EvalKind::Expression, "2+2"));
    assert!(
        r.ok,
        "worker should survive transform type errors: {:?}",
        r.error
    );
    assert_eq!(r.latex.as_deref(), Some("4"));

    // Both workers survive their friendly validation errors.
    let r = eval_code(&mut helper_worker, "2+2");
    assert!(
        r.ok,
        "helper worker should survive transform errors: {:?}",
        r.error
    );
    assert_eq!(r.latex.as_deref(), Some("4"));
    let r = eval_code(&mut worker, "2+2");
    assert!(
        r.ok,
        "worker should survive transform errors: {:?}",
        r.error
    );
    assert_eq!(r.latex.as_deref(), Some("4"));
}

#[test]
fn transform_unsupported_forms_friendly_errors_replay_and_survival() {
    let mut worker = Worker::spawn();
    let mut next_id = 2200u64;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    for (input, command, transform_kind) in [
        ("laplace(exp(t^2), t, s)", "laplace", "LaplaceTransform"),
        (
            "inverse_laplace(exp(s), s, t)",
            "inverse_laplace",
            "InverseLaplaceTransform",
        ),
        ("fourier(exp(x^3), x, k)", "fourier", "FourierTransform"),
        (
            "inverse_fourier(exp(k^3), k, x)",
            "inverse_fourier",
            "InverseFourierTransform",
        ),
    ] {
        let r = eval(&mut worker, input);
        assert!(!r.ok, "{input} should fail as unsupported/unevaluated");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        for needle in [
            command,
            "unsupported",
            "unevaluated",
            transform_kind,
            "sage:",
        ] {
            assert!(
                err.message.contains(needle),
                "{input}: expected {needle:?} in {:?}",
                err.message
            );
        }
        for leaked in ["Traceback", "NotImplementedError", "LaplaceTransform("] {
            assert!(
                !err.message.contains(leaked),
                "{input}: leaked {leaked:?}: {:?}",
                err.message
            );
        }
    }

    // Worker survives all unsupported/unevaluated errors.
    let r = eval(&mut worker, "2+2");
    assert!(
        r.ok,
        "worker should survive unsupported transforms: {:?}",
        r.error
    );
    assert_eq!(r.latex.as_deref(), Some("4"));

    // Strict replay resolves free symbolic parameters in lowered transform code.
    let mut replay_worker = Worker::spawn();
    let code = friendly_code("laplace(exp(-a*t), t, s)");
    let replayed = expect_result(replay_worker.send(&Request::Eval {
        id: 2250,
        kind: EvalKind::Expression,
        code,
        name: None,
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: true,
    }));
    assert!(
        replayed.ok,
        "strict replay of transform failed: {:?}",
        replayed.error
    );
    assert_eq!(replayed.text.as_deref(), Some("1/(a + s)"));
    assert_eq!(replayed.latex.as_deref(), Some(r"\frac{1}{a + s}"));
    let r = expect_result(replay_worker.eval(2251, EvalKind::Expression, "2+2"));
    assert!(r.ok, "replay worker should stay usable: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));
}
