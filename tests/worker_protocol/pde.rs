use crate::support::*;
use localcas::sage::protocol::{EvalKind, Request};

#[test]
fn pde_solving_first_order_examples_and_symbolic_parameters() {
    let mut worker = Worker::spawn();
    let mut next_id = 1800u64;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    for (input, text, latex) in [
        (
            "u_t + c*u_x == 0",
            "u(x, t) = F(x - c*t)",
            r"u{\left(x,t \right)} = F{\left(x - c t \right)}",
        ),
        (
            "u_t == a*u_x",
            "u(x, t) = F(x + a*t)",
            r"u{\left(x,t \right)} = F{\left(x + a t \right)}",
        ),
        (
            "u_x + u_y == 0",
            "u(x, y) = F(x - y)",
            r"u{\left(x,y \right)} = F{\left(x - y \right)}",
        ),
        (
            "u_t == 0",
            "u(x, t) = F(x)",
            r"u{\left(x,t \right)} = F{\left(x \right)}",
        ),
    ] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(r.text.as_deref(), Some(text), "{input}");
        assert_eq!(r.latex.as_deref(), Some(latex), "{input}");
    }

    // Bare base refers to the dependent function in the same PDE equation.
    let r = eval(&mut worker, "u_t + u == 0");
    assert!(r.ok, "PDE with bare base failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("u(x, t) = F(x)*exp(-t)"));
    assert_eq!(
        r.latex.as_deref(),
        Some(r"u{\left(x,t \right)} = F{\left(x \right)} e^{- t}")
    );

    // Greek dependent field and parameters normalize to symbolic names.
    let r = eval(&mut worker, "φ_t + c*φ_x == 0");
    assert!(r.ok, "Greek PDE failed: {:?}", r.error);
    let text = r.text.as_deref().unwrap_or("");
    assert!(text.starts_with("phi(x, t) = F("), "text: {text:?}");
    assert!(text.contains("c*t"), "text: {text:?}");
    let latex = r.latex.as_deref().unwrap_or("");
    assert!(
        latex.starts_with(r"\phi{\left(x,t \right)} = F{"),
        "latex: {latex:?}"
    );

    // Greek lambda normalizes to the Python keyword `lambda`; the dependent
    // field must still parse, lower, and solve as a string-typed function name.
    let r = eval(&mut worker, "λ_t == 0");
    assert!(r.ok, "Greek lambda PDE failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("lambda(x, t) = F(x)"));
    assert_eq!(
        r.latex.as_deref(),
        Some(r"\lambda{\left(x,t \right)} = F{\left(x \right)}")
    );

    // Declared symbolic constants stay symbolic parameters.
    let r = assign_friendly(&mut worker, 1840, "c = const", "c");
    assert!(r.ok, "declaring c failed: {:?}", r.error);
    let r = eval(&mut worker, "u_t + c*u_x == 0");
    assert!(r.ok, "transport with declared c failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("u(x, t) = F(x - c*t)"));
    assert_eq!(
        r.latex.as_deref(),
        Some(r"u{\left(x,t \right)} = F{\left(x - c t \right)}")
    );

    let r = assign_friendly(&mut worker, 1841, "alpha = const", "alpha");
    assert!(r.ok, "declaring alpha failed: {:?}", r.error);
    let r = eval(&mut worker, "u_t + alpha*u_x == 0");
    assert!(r.ok, "transport with declared alpha failed: {:?}", r.error);
    let text = r.text.as_deref().unwrap_or("");
    assert!(text.starts_with("u(x, t) = F("), "text: {text:?}");
    assert!(text.contains("alpha*t"), "text: {text:?}");
    let latex = r.latex.as_deref().unwrap_or("");
    assert!(
        latex.starts_with(r"u{\left(x,t \right)} = F{"),
        "latex: {latex:?}"
    );
    assert!(latex.contains(r"\alpha t"), "latex: {latex:?}");

    // Replayed expansions resolve PDE markers and parameters in strict mode.
    let mut replay_worker = Worker::spawn();
    let code = friendly_code("u_t + c*u_x == 0");
    let replayed = expect_result(replay_worker.send(&Request::Eval {
        id: 1850,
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
        "strict replay of PDE failed: {:?}",
        replayed.error
    );
    assert_eq!(replayed.text.as_deref(), Some("u(x, t) = F(x - c*t)"));
    assert_eq!(
        replayed.latex.as_deref(),
        Some(r"u{\left(x,t \right)} = F{\left(x - c t \right)}")
    );
    let r = expect_result(replay_worker.eval(1851, EvalKind::Expression, "2+2"));
    assert!(r.ok, "replay worker should stay usable: {:?}", r.error);
}

#[test]
fn pde_higher_order_friendly_errors_and_worker_survival() {
    let mut worker = Worker::spawn();
    let mut next_id = 1900u64;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };
    let phrase = "only first-order PDEs are currently supported";
    let docs = "https://docs.sympy.org/latest/modules/solvers/pde.html";

    for input in [
        "u_t == alpha*u_xx",
        "u_tt == c^2*u_xx",
        "u_xx + u_yy == 0",
        "u_ttt == 0",
        "u_t + u*u_x == 0",
        "u_t == u^2",
    ] {
        let r = eval(&mut worker, input);
        assert!(!r.ok, "{input} should fail");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        assert!(
            err.message.contains(phrase),
            "{input}: expected first-order phrase in {:?}",
            err.message
        );
        assert!(err.message.contains(docs), "{input}: {:?}", err.message);
        assert!(err.message.contains("sage:"), "{input}: {:?}", err.message);
        for leaked in ["NotImplementedError", "Traceback", "psolve: Cannot solve"] {
            assert!(
                !err.message.contains(leaked),
                "{input} leaked {leaked:?}: {:?}",
                err.message
            );
        }
    }

    // Declared symbolic constant in a higher-order PDE still gets the
    // first-order-only diagnostic rather than a raw solver error.
    let r = assign_friendly(&mut worker, 1920, "alpha = const", "alpha");
    assert!(r.ok, "declaring alpha failed: {:?}", r.error);
    let r = eval(&mut worker, "u_t == alpha*u_xx");
    assert!(!r.ok, "heat equation should fail");
    let err = r.error.expect("missing error");
    assert_eq!(err.kind, "ValueError");
    assert!(err.message.contains(phrase), "{}", err.message);
    assert!(err.message.contains(docs), "{}", err.message);

    // Direct helper validation: arity, names, variables, markers, and order.
    for (code, needles) in [
        ("__localcas_pde__()", &["pde", "5"][..]),
        (
            "__localcas_pde__(__localcas_pde_u_t__, 0, 'bad name', ['x', 't'], 1)",
            &["pde", "dependent"][..],
        ),
        (
            "__localcas_pde__(__localcas_pde_u_t__, 0, 'u', 'xt', 1)",
            &["pde", "independent", "list"][..],
        ),
        (
            "__localcas_pde__(__localcas_pde_u_t__, 0, 'u', ['x', 'bad name'], 1)",
            &["pde", "independent", "variable"][..],
        ),
        (
            "__localcas_pde__(__localcas_pde_u_t__, 0, 'u', ['t', 'x'], 1)",
            &["pde", "independent", "canonical"][..],
        ),
        (
            "__localcas_pde__(__localcas_pde_u_y__, 0, 'u', ['x', 't'], 1)",
            &["pde", "independent", "y"][..],
        ),
        (
            "__localcas_pde__(__localcas_pde_v_t__, 0, 'u', ['x', 't'], 1)",
            &["pde", "dependent", "v_t"][..],
        ),
        (
            "__localcas_pde__(__localcas_pde_u_t__, 0, 'u', ['x', 't'], 2)",
            &["pde", "order"][..],
        ),
        (
            "__localcas_pde__(__localcas_pde_u__, 0, 'u', ['x', 't'], 1)",
            &["pde", "derivative"][..],
        ),
        (
            "__localcas_pde__(__localcas_pde_u_tt__, 0, 'u', ['x', 't'], 2)",
            &[phrase, docs][..],
        ),
    ] {
        let id = next_id;
        next_id += 1;
        let r = expect_result(worker.eval(id, EvalKind::Expression, code));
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
    }

    let r = expect_result(worker.eval(next_id, EvalKind::Expression, "2+2"));
    assert!(r.ok, "worker should survive PDE errors: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));
}
