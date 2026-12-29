use crate::support::*;
use localcas::sage::protocol::{EvalKind, Request};

#[test]
fn ode_assignment_replays_in_strict_mode() {
    let code = friendly_code("a = ode(y' = k*y, y, x)");

    let mut normal_worker = Worker::spawn();
    let expected = expect_result(normal_worker.send(&Request::Eval {
        id: 87,
        kind: EvalKind::Assignment,
        code: code.clone(),
        name: Some("a".into()),
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: false,
    }));
    assert!(
        expected.ok,
        "normal ODE assignment failed: {:?}",
        expected.error
    );
    assert_eq!(
        expected.text.as_deref(),
        Some("y(x) = C1*e^(k*x)"),
        "unexpected normal ODE text"
    );

    // Strict replay starts from a fresh worker with autovars disabled; ODE
    // markers and symbolic parameters must still resolve to the same solution.
    let mut replay_worker = Worker::spawn();
    let replayed = expect_result(replay_worker.send(&Request::Eval {
        id: 88,
        kind: EvalKind::Assignment,
        code,
        name: Some("a".into()),
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: true,
    }));
    assert!(
        replayed.ok,
        "strict replay of ODE assignment failed: {:?}",
        replayed.error
    );
    assert_eq!(replayed.text, expected.text);
    assert_eq!(replayed.latex, expected.latex);

    let r = expect_result(replay_worker.eval(89, EvalKind::Expression, "a"));
    assert!(r.ok, "replayed ODE assignment missing: {:?}", r.error);
    assert_eq!(r.text, expected.text);
    assert_eq!(r.latex, expected.latex);

    // Replay remains strict for ordinary assignments.
    let r = expect_result(replay_worker.send(&Request::Eval {
        id: 90,
        kind: EvalKind::Assignment,
        code: "ghost_ode_name + 1".into(),
        name: Some("bad".into()),
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: true,
    }));
    assert!(!r.ok, "strict replay must reject unknown non-ODE names");
    let err = r.error.expect("replay failure must include error");
    assert_eq!(err.kind, "NameError");
    assert!(err.message.contains("ghost_ode_name"));
}

#[test]
fn ode_solving_acceptance_examples_and_symbolic_parameters() {
    let mut worker = Worker::spawn();
    let mut next_id = 1600u64;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    // Exponential family with default independent variable x.
    let r = eval(&mut worker, "y' == k*y");
    assert!(r.ok, "y' == k*y failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("y(x) = C1*e^(k*x)"));
    assert_eq!(
        r.latex.as_deref(),
        Some(r"y\left(x\right) = C_{1} e^{\left(k x\right)}")
    );

    // First-order decay with symbolic initial value y0.
    let r = eval(&mut worker, "y' == k*y, y(0) == y0");
    assert!(r.ok, "decay IC failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("y(x) = y0*e^(k*x)"));
    assert_eq!(
        r.latex.as_deref(),
        Some(r"y\left(x\right) = y_{0} e^{\left(k x\right)}")
    );

    // Literal initial value 1.
    let r = eval(&mut worker, "y' == k*y, y(0) == 1");
    assert!(r.ok, "decay y(0)=1 failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("y(x) = e^(k*x)"));
    assert_eq!(
        r.latex.as_deref(),
        Some(r"y\left(x\right) = e^{\left(k x\right)}")
    );

    // Explicit independent variable t and symbolic parameter lambda.
    let r = eval(&mut worker, "y'(t) == -lambda*y(t)");
    assert!(r.ok, "y'(t) with lambda failed: {:?}", r.error);
    let text = r.text.as_deref().unwrap_or("");
    assert!(text.starts_with("y(t) = "), "text: {text:?}");
    assert!(text.contains("C1"), "text: {text:?}");
    assert!(text.contains("lambda"), "text: {text:?}");
    assert!(text.contains("t"), "text: {text:?}");
    let latex = r.latex.as_deref().unwrap_or("");
    assert!(latex.starts_with(r"y\left(t\right) = "), "latex: {latex:?}");
    assert!(latex.contains(r"\lambda"), "latex: {latex:?}");

    let r = eval(&mut worker, "y'(t) == -lambda*y(t), y(0) == 1");
    assert!(r.ok, "y'(t) with lambda IC failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("y(t) = e^(-lambda*t)"));

    // Harmonic family and harmonic initial conditions.
    let r = eval(&mut worker, "y'' + omega^2 y == 0");
    assert!(r.ok, "harmonic family failed: {:?}", r.error);
    let text = r.text.as_deref().unwrap_or("");
    assert!(text.starts_with("y(x) = "), "text: {text:?}");
    assert!(text.contains("C1") && text.contains("C2"), "text: {text:?}");
    assert!(text.contains("omega*x"), "text: {text:?}");
    let latex = r.latex.as_deref().unwrap_or("");
    assert!(latex.starts_with(r"y\left(x\right) = "), "latex: {latex:?}");
    assert!(latex.contains(r"\omega"), "latex: {latex:?}");

    let r = eval(&mut worker, "y'' + omega^2 y == 0, y(0) == 1, y'(0) == 0");
    assert!(r.ok, "harmonic IC cos failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("y(x) = cos(omega*x)"));
    assert_eq!(
        r.latex.as_deref(),
        Some(r"y\left(x\right) = \cos\left(\omega x\right)")
    );

    let r = eval(&mut worker, "y'' + omega^2 y == 0, y(0) == 0, y'(0) == 1");
    assert!(r.ok, "harmonic IC sin failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("y(x) = sin(omega*x)/omega"));

    // Repeated-root second order.
    let r = eval(&mut worker, "y'' + 2y' + y == 0, y(0) == 1, y'(0) == 0");
    assert!(r.ok, "repeated root failed: {:?}", r.error);
    let text = r.text.as_deref().unwrap_or("");
    assert!(text.contains("(x + 1)"), "text: {text:?}");
    assert!(text.contains("e^(-x)"), "text: {text:?}");

    // Forced second order is supported (simple forcing closed form).
    let r = eval(&mut worker, "y'' + y == sin(x)");
    assert!(r.ok, "forced harmonic ODE failed: {:?}", r.error);
    let text = r.text.as_deref().unwrap_or("");
    assert!(text.starts_with("y(x) = "), "text: {text:?}");
    assert!(text.contains("sin(x)"), "text: {text:?}");
    assert!(text.contains("cos(x)"), "text: {text:?}");

    // Explicit ode(...) forms match the shorthand.
    let r = eval(&mut worker, "ode(y' = k*y, y, x)");
    assert!(r.ok, "explicit ode failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("y(x) = C1*e^(k*x)"));

    let r = eval(&mut worker, "ode(y' = k*y, y, x, y(0) = 1)");
    assert!(r.ok, "explicit ode with IC failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("y(x) = e^(k*x)"));

    let r = eval(&mut worker, "ode(y' = k*y, y, t)");
    assert!(r.ok, "explicit ode t failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("y(t) = C1*e^(k*t)"));

    // Declared symbolic constants stay symbolic parameters.
    let r = assign_friendly(&mut worker, 1640, "phi = const", "phi");
    assert!(r.ok, "declaring phi failed: {:?}", r.error);
    let r = eval(&mut worker, "y' == phi*y, y(0) == 1");
    assert!(r.ok, "ODE with symbolic constant phi failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("y(x) = e^(phi*x)"));
}

#[test]
fn ode_error_paths_and_worker_survival() {
    let mut worker = Worker::spawn();
    let mut next_id = 1700u64;
    let eval = |worker: &mut Worker, id: u64, input: &str| {
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    // Nonlinear ODEs are rejected with a friendly ValueError.
    for input in ["y' == y^2", "y' == sin(y)"] {
        let id = next_id;
        next_id += 1;
        let r = eval(&mut worker, id, input);
        assert!(!r.ok, "{input} should fail");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        let message = err.message.to_lowercase();
        assert!(message.contains("ode"), "{input}: {:?}", err.message);
        assert!(message.contains("linear"), "{input}: {:?}", err.message);
        assert!(
            !message.contains("polynomialerror"),
            "{input} leaked SymPy detail: {:?}",
            err.message
        );
    }

    // Second-order equations with a variable coefficient are out of scope.
    let id = next_id;
    next_id += 1;
    let r = eval(&mut worker, id, "y'' + x*y == 0");
    assert!(!r.ok, "variable-coefficient second order should fail");
    let err = r.error.expect("missing error");
    assert_eq!(err.kind, "ValueError");
    let message = err.message.to_lowercase();
    assert!(message.contains("constant-coefficient"), "{}", err.message);

    // Direct helper validation: arity, order, variable names, and IC count.
    let id = next_id;
    next_id += 1;
    let r = expect_result(worker.eval(id, EvalKind::Expression, "__localcas_ode__()"));
    assert!(!r.ok, "wrong arity should fail");
    let err = r.error.expect("missing error");
    assert_eq!(err.kind, "ValueError");
    assert!(err.message.contains("6"), "{}", err.message);

    let id = next_id;
    next_id += 1;
    let r = expect_result(worker.eval(
        id,
        EvalKind::Expression,
        "__localcas_ode__(__localcas_ode_y0__, 0, 'y', 'x', 3, [])",
    ));
    assert!(!r.ok, "order 3 helper call should fail");
    let err = r.error.expect("missing error");
    assert_eq!(err.kind, "ValueError");
    let message = err.message.to_lowercase();
    assert!(message.contains("order"), "{}", err.message);
    assert!(
        message.contains("first") && message.contains("second"),
        "{}",
        err.message
    );

    let id = next_id;
    next_id += 1;
    let r = expect_result(worker.eval(
        id,
        EvalKind::Expression,
        "__localcas_ode__(__localcas_ode_y1__, 0, 'bad name', 'x', 1, [])",
    ));
    assert!(!r.ok, "bad dependent name should fail");
    let err = r.error.expect("missing error");
    assert_eq!(err.kind, "ValueError");
    let message = err.message.to_lowercase();
    assert!(message.contains("variable name"), "{}", err.message);

    let id = next_id;
    next_id += 1;
    let r = expect_result(worker.eval(
        id,
        EvalKind::Expression,
        "__localcas_ode__(__localcas_ode_y2__+__localcas_ode_y0__, 0, 'y', 'x', 2, [[0, 0, 1]])",
    ));
    assert!(!r.ok, "missing IC for order 2 should fail");
    let err = r.error.expect("missing error");
    assert_eq!(err.kind, "ValueError");
    let message = err.message.to_lowercase();
    assert!(message.contains("initial condition"), "{}", err.message);
    assert!(message.contains("2"), "{}", err.message);

    let id = next_id;
    next_id += 1;
    let r = expect_result(worker.eval(
        id,
        EvalKind::Expression,
        "__localcas_ode__(__localcas_ode_y1__, __localcas_ode_y0__, 'y', 'x', 1, [[0, 0, 1], [0, 1, 2]])",
    ));
    assert!(!r.ok, "extra IC for order 1 should fail");
    let err = r.error.expect("missing error");
    assert_eq!(err.kind, "ValueError");
    let message = err.message.to_lowercase();
    assert!(message.contains("initial condition"), "{}", err.message);

    // Malformed condition entries are friendly too.
    let id = next_id;
    next_id += 1;
    let r = expect_result(worker.eval(
        id,
        EvalKind::Expression,
        "__localcas_ode__(__localcas_ode_y1__, __localcas_ode_y0__, 'y', 'x', 1, [[0, 0]])",
    ));
    assert!(!r.ok, "malformed IC entry should fail");
    let err = r.error.expect("missing error");
    assert_eq!(err.kind, "ValueError");
    let message = err.message.to_lowercase();
    assert!(
        message.contains("ode") && message.contains("condition"),
        "{}",
        err.message
    );

    // Worker stays usable after errors.
    let id = next_id;
    let r = eval(&mut worker, id, "2 + 2");
    assert!(r.ok, "worker should survive ODE errors: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));
}
