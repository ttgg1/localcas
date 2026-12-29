use crate::support::*;
use localcas::sage::protocol::{EvalKind, Request};

#[test]
fn numerical_methods_acceptance_and_symbolic_constants() {
    let mut worker = Worker::spawn();
    let mut next_id = 1200u64;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    let r = eval(&mut worker, "nint(sin(x), x=0..pi)");
    assert!(r.ok, "nint(sin(x), x=0..pi) failed: {:?}", r.error);
    assert_numeric(r.latex.as_deref(), 2.0, 1e-9, "nint sin latex");
    assert_numeric(r.text.as_deref(), 2.0, 1e-9, "nint sin text");

    let r = eval(&mut worker, "nint(exp(-x^2), x=-inf..inf)");
    assert!(r.ok, "nint(exp(-x^2), x=-inf..inf) failed: {:?}", r.error);
    assert_numeric(r.latex.as_deref(), 1.7724538509055139, 1e-9, "gauss latex");
    assert_numeric(r.text.as_deref(), 1.7724538509055139, 1e-9, "gauss text");

    let r = eval(&mut worker, "nint(sin(θ), θ=0..π)");
    assert!(r.ok, "nint(sin(θ), θ=0..π) failed: {:?}", r.error);
    assert_numeric(r.latex.as_deref(), 2.0, 1e-9, "nint theta latex");

    // Constant integrands are valid: there is no free variable to mismatch.
    let r = eval(&mut worker, "nint(1, x=0..1)");
    assert!(r.ok, "nint(1, x=0..1) failed: {:?}", r.error);
    assert_numeric(r.text.as_deref(), 1.0, 1e-9, "nint constant text");

    let r = eval(&mut worker, "nint(5, t=0..2)");
    assert!(r.ok, "nint(5, t=0..2) failed: {:?}", r.error);
    assert_numeric(r.text.as_deref(), 10.0, 1e-9, "nint constant t text");

    let r = eval(&mut worker, "find_root(x^2 = 4, x=0..3)");
    assert!(r.ok, "find_root(x^2 = 4, x=0..3) failed: {:?}", r.error);
    assert_numeric(r.latex.as_deref(), 2.0, 1e-9, "find_root equation latex");
    assert_numeric(r.text.as_deref(), 2.0, 1e-9, "find_root equation text");

    let r = eval(&mut worker, "find_root(x^2 - 4, x=0..3)");
    assert!(r.ok, "find_root(x^2 - 4, x=0..3) failed: {:?}", r.error);
    assert_numeric(r.latex.as_deref(), 2.0, 1e-9, "find_root expr latex");
    assert_numeric(r.text.as_deref(), 2.0, 1e-9, "find_root expr text");

    let r = eval(&mut worker, "find_root(cos(x) = x, x=0..1)");
    assert!(r.ok, "find_root(cos(x) = x, x=0..1) failed: {:?}", r.error);
    assert_numeric(
        r.latex.as_deref(),
        0.7390851332151607,
        1e-9,
        "find_root cos latex",
    );
    assert_numeric(
        r.text.as_deref(),
        0.7390851332151607,
        1e-9,
        "find_root cos text",
    );

    let r = eval(&mut worker, "find_root(cos(θ) = θ, θ=0..1)");
    assert!(r.ok, "find_root(cos(θ) = θ, θ=0..1) failed: {:?}", r.error);
    assert_numeric(
        r.latex.as_deref(),
        0.7390851332151607,
        1e-9,
        "find_root theta latex",
    );

    let r = eval(&mut worker, "nsolve(cos(x) = x, x=0.7)");
    assert!(r.ok, "nsolve(cos(x) = x, x=0.7) failed: {:?}", r.error);
    assert_numeric(r.latex.as_deref(), 0.739085133215161, 1e-9, "nsolve latex");
    assert_numeric(r.text.as_deref(), 0.739085133215161, 1e-9, "nsolve text");

    let r = eval(&mut worker, "nsolve(cos(θ) = θ, θ=0.7)");
    assert!(r.ok, "nsolve(cos(θ) = θ, θ=0.7) failed: {:?}", r.error);
    assert_numeric(
        r.latex.as_deref(),
        0.739085133215161,
        1e-9,
        "nsolve theta latex",
    );

    let r = eval(&mut worker, "nsolve(exp(x) = 2, x=0)");
    assert!(r.ok, "nsolve(exp(x) = 2, x=0) failed: {:?}", r.error);
    assert_numeric(
        r.latex.as_deref(),
        std::f64::consts::LN_2,
        1e-12,
        "nsolve ln2 latex",
    );

    // Declared symbolic constants stay symbolic and remain legitimate
    // constants for bound-variable validation (not reported as mismatches),
    // but numeric methods still cannot evaluate them without a numeric value.
    let r = assign_friendly(&mut worker, 1250, "phi = const", "phi");
    assert!(r.ok, "phi = const failed: {:?}", r.error);

    for (input, call, phase) in [
        (
            "nint(phi*x, x=0..1)",
            "nint",
            "could not numerically integrate",
        ),
        (
            "find_root(phi*x - 1, x=0..3)",
            "find_root",
            "could not find a root",
        ),
        ("nsolve(phi*x = 1, x=1)", "nsolve", "could not find a root"),
    ] {
        let r = eval(&mut worker, input);
        assert!(!r.ok, "{input} should fail with phi symbolic");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        let message = err.message.to_lowercase();
        assert!(message.contains(call), "{input}: {:?}", err.message);
        assert!(message.contains(phase), "{input}: {:?}", err.message);
        assert!(
            !message.contains("does not match"),
            "{input} should not be rejected as a variable mismatch: {:?}",
            err.message
        );
    }

    // A symbolic constant can still be used as the explicit integration
    // variable; the declared binding takes precedence over constant tracking.
    let r = eval(&mut worker, "nint(cos(phi), phi=0..1)");
    assert!(r.ok, "nint(cos(phi), phi=0..1) failed: {:?}", r.error);
    assert_numeric(
        r.text.as_deref(),
        1.0_f64.sin(),
        1e-9,
        "nint declared constant as variable",
    );

    // Reassigning the constant to a value removes its symbolic-constant status.
    let r = assign_friendly(&mut worker, 1251, "phi = 2", "phi");
    assert!(r.ok, "phi = 2 failed: {:?}", r.error);
    let r = eval(&mut worker, "nint(phi*x, x=0..1)");
    assert!(
        r.ok,
        "nint(phi*x, x=0..1) after numeric phi failed: {:?}",
        r.error
    );
    assert_numeric(r.text.as_deref(), 1.0, 1e-9, "nint numeric phi text");

    let r = eval(&mut worker, "2 + 2");
    assert!(r.ok, "worker should survive errors: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));
}

#[test]
fn numerical_prefix_nint_shorthand_worker_integration() {
    let mut worker = Worker::spawn();
    let mut next_id = 1290u64;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    let compiled = localcas::mathlang::compile("nint x^2 0..4").expect("compile prefix nint");
    assert_eq!(compiled.sage_code, "__localcas_nint__(x**2, 'x', 0, 4)");
    assert_eq!(
        compiled.kind,
        localcas::mathlang::CalculationKind::Expression
    );

    let r = eval(&mut worker, "nint x^2 0..4");
    assert!(r.ok, "nint x^2 0..4 failed: {:?}", r.error);
    assert_numeric(r.text.as_deref(), 64.0 / 3.0, 1e-6, "prefix x^2 text");
    assert_numeric(r.latex.as_deref(), 64.0 / 3.0, 1e-6, "prefix x^2 latex");

    let r = eval(&mut worker, "nint sin(x) 0..pi");
    assert!(r.ok, "nint sin(x) 0..pi failed: {:?}", r.error);
    assert_numeric(r.text.as_deref(), 2.0, 1e-6, "prefix sin text");

    let r = eval(&mut worker, "nint sin(θ) 0..π");
    assert!(r.ok, "nint sin(θ) 0..π failed: {:?}", r.error);
    assert_numeric(r.text.as_deref(), 2.0, 1e-6, "prefix Greek sin text");

    let r = eval(&mut worker, "nint exp(-x^2) -inf..inf");
    assert!(r.ok, "nint exp(-x^2) -inf..inf failed: {:?}", r.error);
    assert_numeric(
        r.text.as_deref(),
        1.7724538509055139,
        1e-6,
        "prefix gauss text",
    );

    // Numeric session assignments can supply bounds.
    let r = assign_friendly(&mut worker, 1295, "a = 2", "a");
    assert!(r.ok, "a = 2 failed: {:?}", r.error);
    let r = eval(&mut worker, "nint x^2 0..a");
    assert!(r.ok, "nint x^2 0..a failed: {:?}", r.error);
    assert_numeric(
        r.text.as_deref(),
        8.0 / 3.0,
        1e-6,
        "prefix numeric bound text",
    );

    // Constant integrands cannot infer a variable in shorthand; the explicit
    // call form must be used and still accepts constants.
    let err = localcas::mathlang::compile("nint 1 0..1").unwrap_err();
    assert!(
        err[0].message.to_lowercase().contains("no free variables")
            && err[0]
                .hint
                .as_deref()
                .unwrap_or("")
                .contains("nint(expr, x=a..b)"),
        "{err:?}"
    );
    let r = eval(&mut worker, "nint(1, x=0..1)");
    assert!(r.ok, "explicit constant nint failed: {:?}", r.error);
    assert_numeric(r.text.as_deref(), 1.0, 1e-6, "explicit constant text");

    // Symbolic constants are not known to parser-side shorthand inference,
    // so shorthand with a constant is rejected with direction to the call
    // form; the explicit call form still applies the scoped worker behavior.
    let r = assign_friendly(&mut worker, 1296, "phi = const", "phi");
    assert!(r.ok, "phi = const failed: {:?}", r.error);
    let err = localcas::mathlang::compile("nint phi*x 0..1").unwrap_err();
    assert!(
        err[0].message.contains("x, phi") || err[0].message.contains("phi, x"),
        "{err:?}"
    );
    assert!(err[0].message.contains("nint(expr, x=a..b)"), "{err:?}");
    let r = eval(&mut worker, "nint(phi*x, x=0..1)");
    assert!(
        !r.ok,
        "explicit nint with phi should still fail numerically"
    );
    let err = r.error.expect("missing error");
    assert_eq!(err.kind, "ValueError", "{err:?}");
    let message = err.message.to_lowercase();
    assert!(message.contains("nint") && message.contains("could not numerically integrate"));
    assert!(!message.contains("does not match"), "{:?}", err.message);

    // Explicit-form mismatch validation still works and the worker survives.
    let r = eval(&mut worker, "nint(x, t=0..2)");
    assert!(!r.ok, "nint(x, t=0..2) should fail");
    let err = r.error.expect("missing error");
    assert_eq!(err.kind, "ValueError", "{err:?}");
    assert!(err.message.contains("does not match"), "{:?}", err.message);

    let r = eval(&mut worker, "2 + 2");
    assert!(r.ok, "worker should survive errors: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));
}

#[test]
fn numerical_methods_validate_bound_variables() {
    let mut worker = Worker::spawn();
    let mut next_id = 1280u64;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    // Mismatched or missing declared variables produce friendly errors naming
    // both the declared variable and the free variables actually found.
    for (input, call, declared, found) in [
        ("nint(x, t=0..2)", "nint", "t", "found x"),
        ("find_root(x^2 - 4, t=0..3)", "find_root", "t", "found x"),
        ("nsolve(x^2 = 4, y=2)", "nsolve", "y", "found x"),
        ("nint(sin(t), x=0..pi)", "nint", "x", "found t"),
        ("nint(sin(θ), x=0..π)", "nint", "x", "found theta"),
        ("find_root(x^2 = 4, y=0..3)", "find_root", "y", "found x"),
        ("nint(x*y, x=0..1)", "nint", "x", "found x, y"),
    ] {
        let r = eval(&mut worker, input);
        assert!(!r.ok, "{input} should fail with a variable mismatch");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        let message = err.message.to_lowercase();
        assert!(message.contains(call), "{input}: {:?}", err.message);
        assert!(
            message.contains("does not match"),
            "{input}: {:?}",
            err.message
        );
        assert!(
            message.contains(&format!("declared variable '{declared}'")),
            "{input}: {:?}",
            err.message
        );
        assert!(
            message.contains("free variable"),
            "{input}: {:?}",
            err.message
        );
        assert!(message.contains(found), "{input}: {:?}", err.message);
        assert!(
            !message.contains("subscriptable"),
            "{input} leaked a raw SymPy error: {:?}",
            err.message
        );
    }

    // find_root and nsolve require the declared variable to appear; constant
    // expressions are not silently accepted.
    for (input, call, declared) in [
        ("find_root(1, x=0..1)", "find_root", "x"),
        ("nsolve(x - x = 1, x=1)", "nsolve", "x"),
    ] {
        let r = eval(&mut worker, input);
        assert!(!r.ok, "{input} should fail without a free variable");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        let message = err.message.to_lowercase();
        assert!(message.contains(call), "{input}: {:?}", err.message);
        assert!(
            message.contains(&format!("declared variable '{declared}'")),
            "{input}: {:?}",
            err.message
        );
        assert!(
            message.contains("no free variables"),
            "{input}: {:?}",
            err.message
        );
    }

    // Matching labels (including normalized Greek names) are accepted.
    let r = eval(&mut worker, "nint(sin(θ), θ=0..π)");
    assert!(r.ok, "nint(sin(θ), θ=0..π) failed: {:?}", r.error);
    assert_numeric(r.text.as_deref(), 2.0, 1e-9, "matching Greek nint text");

    let r = eval(&mut worker, "find_root(cos(θ) = θ, θ=0..1)");
    assert!(r.ok, "find_root(cos(θ) = θ, θ=0..1) failed: {:?}", r.error);
    assert_numeric(
        r.text.as_deref(),
        0.7390851332151607,
        1e-9,
        "matching Greek find_root text",
    );

    let r = eval(&mut worker, "nint(1, x=0..1)");
    assert!(r.ok, "nint(1, x=0..1) failed: {:?}", r.error);
    assert_numeric(r.text.as_deref(), 1.0, 1e-9, "constant integrand text");

    // The worker stays alive after validation errors.
    let r = eval(&mut worker, "2 + 2");
    assert!(r.ok, "worker should survive errors: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));
}

#[test]
fn numerical_methods_error_paths_types_arity_and_replay() {
    let mut worker = Worker::spawn();
    let mut next_id = 1300u64;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    // No sign change, bad bounds, and non-convergence give friendly ValueErrors.
    for (input, call, needles) in [
        (
            "find_root(x^2 + 1, x=0..1)",
            "find_root",
            &["find_root", "could not find a root", "sign"][..],
        ),
        (
            "nint(sin(x), x=0..b)",
            "nint",
            &["nint", "could not numerically integrate"][..],
        ),
        (
            "nsolve(x^2 + 1 = 0, x=1)",
            "nsolve",
            &["nsolve", "could not find a root", "starting"][..],
        ),
        (
            "nsolve(exp(x) = 0, x=0)",
            "nsolve",
            &["nsolve", "could not find a root"][..],
        ),
    ] {
        let r = eval(&mut worker, input);
        assert!(!r.ok, "{input} should fail");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        let message = err.message.to_lowercase();
        assert!(message.contains(call), "{input}: {:?}", err.message);
        for needle in needles {
            assert!(message.contains(needle), "{input}: {:?}", err.message);
        }
    }

    // Wrong runtime types from session assignments are friendly ValueErrors.
    let r = assign_friendly(&mut worker, 1350, "v = [1, 2]", "v");
    assert!(r.ok, "assign v failed: {:?}", r.error);
    let r = assign_friendly(&mut worker, 1351, "M = [[1, 2], [3, 4]]", "M");
    assert!(r.ok, "assign M failed: {:?}", r.error);
    for (input, needles) in [
        ("nint(v, x=0..1)", &["nint", "scalar", "vector"][..]),
        (
            "nint(sin(x), x=v..1)",
            &["nint", "scalar", "lower", "vector"][..],
        ),
        (
            "find_root(v, x=0..1)",
            &["find_root", "scalar", "vector"][..],
        ),
        (
            "find_root(x^2 - 4, x=M..3)",
            &["find_root", "scalar", "lower", "matrix"][..],
        ),
        (
            "nsolve(cos(x) = x, x=v)",
            &["nsolve", "starting guess", "vector"][..],
        ),
        (
            "nsolve(cos(x) = x, x=M)",
            &["nsolve", "starting guess", "matrix"][..],
        ),
    ] {
        let r = eval(&mut worker, input);
        assert!(!r.ok, "{input} should fail");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        let message = err.message.to_lowercase();
        for needle in needles {
            assert!(message.contains(needle), "{input}: {:?}", err.message);
        }
    }

    // Direct helper calls enforce arity, variable names, and equation requirements.
    for (code, needles) in [
        ("__localcas_nint__(sin(x), 'x', 0)", &["nint", "4"][..]),
        ("__localcas_find_root__(x, 'x', 0)", &["find_root", "4"][..]),
        (
            "__localcas_nint__(sin(x), 1, 0, 1)",
            &["nint", "variable name"][..],
        ),
        (
            "__localcas_find_root__(x, None, 0, 1)",
            &["find_root", "variable name"][..],
        ),
        (
            "__localcas_nsolve__(cos(x) == x, 'x')",
            &["nsolve", "3"][..],
        ),
        (
            "__localcas_nsolve__(cos(x), 'x', 0.7)",
            &["nsolve", "equation"][..],
        ),
        (
            "__localcas_nsolve__(cos(x) == x, 'x', [1, 2])",
            &["nsolve", "guess"][..],
        ),
    ] {
        let r = expect_result(worker.eval(next_id, EvalKind::Expression, code));
        next_id += 1;
        assert!(!r.ok, "{code} should fail");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{code}: {err:?}");
        let message = err.message.to_lowercase();
        for needle in needles {
            assert!(message.contains(needle), "{code}: {:?}", err.message);
        }
    }

    let r = expect_result(worker.eval(next_id, EvalKind::Expression, "2+2"));
    assert!(r.ok, "worker should remain usable: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));

    // Replayed assignments are visible to numerical methods.
    let mut replay_worker = Worker::spawn();
    let compiled = localcas::mathlang::compile("a = 5").expect("compile assignment");
    let r = expect_result(replay_worker.send(&Request::Eval {
        id: 1400,
        kind: EvalKind::Assignment,
        code: compiled.sage_code,
        name: Some("a".into()),
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: true,
    }));
    assert!(r.ok, "replay assignment failed: {:?}", r.error);
    let r = expect_result(replay_worker.eval(
        1401,
        EvalKind::Expression,
        &friendly_code("nint(a*x, x=0..1)"),
    ));
    assert!(r.ok, "nint with replayed assignment failed: {:?}", r.error);
    assert!(
        numeric_text(r.text.as_deref()).is_some_and(|v| (v - 2.5).abs() < 1e-9),
        "text: {:?}",
        r.text
    );
}
