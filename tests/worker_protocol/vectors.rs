use crate::support::*;
use localcas::sage::protocol::{EvalKind, Request};

#[test]
fn vectors_and_vector_calculus_acceptance_examples() {
    let mut worker = Worker::spawn();

    let mut next_id = 200;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        let response = worker.eval(id, EvalKind::Expression, &friendly_code(input));
        expect_result(response)
    };

    // Dot shortcut `*` and cross shortcut `x`.
    let r = eval(&mut worker, "[1,2,3]*[1,2,3]");
    assert!(r.ok, "[1,2,3]*[1,2,3] failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("14"));
    assert_eq!(r.text.as_deref(), Some("14"));

    let r = eval(&mut worker, "[1,2,3] x [1,2,3]");
    assert!(r.ok, "[1,2,3] x [1,2,3] failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(r"\begin{pmatrix} 0 \\ 0 \\ 0 \end{pmatrix}")
    );
    assert_eq!(r.text.as_deref(), Some("(0, 0, 0)"));

    let r = eval(&mut worker, "[1,2,3]*[x,y,z]");
    assert!(r.ok, "[1,2,3]*[x,y,z] failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"x + 2 \, y + 3 \, z"));
    assert_eq!(r.text.as_deref(), Some("x + 2*y + 3*z"));

    let r = eval(&mut worker, "[x,y,z] x [1,2,3]");
    assert!(r.ok, "[x,y,z] x [1,2,3] failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(r"\begin{pmatrix} 3 \, y - 2 \, z \\ -3 \, x + z \\ 2 \, x - y \end{pmatrix}")
    );
    assert_eq!(r.text.as_deref(), Some("(3*y - 2*z, -3*x + z, 2*x - y)"));

    // Scalar scaling on either side.
    for input in ["2*[1,2,3]", "[1,2,3]*2"] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(
            r.latex.as_deref(),
            Some(r"\begin{pmatrix} 2 \\ 4 \\ 6 \end{pmatrix}"),
            "{input}"
        );
        assert_eq!(r.text.as_deref(), Some("(2, 4, 6)"), "{input}");
    }
    for input in ["x*[1,2,3]", "[1,2,3]*x"] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(
            r.latex.as_deref(),
            Some(r"\begin{pmatrix} x \\ 2 \, x \\ 3 \, x \end{pmatrix}"),
            "{input}"
        );
        assert_eq!(r.text.as_deref(), Some("(x, 2*x, 3*x)"), "{input}");
    }

    // Explicit dot/cross/norm calls.
    let r = eval(&mut worker, "dot([1,2,3], [x,y,z])");
    assert!(r.ok, "dot failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"x + 2 \, y + 3 \, z"));

    let r = eval(&mut worker, "cross([x,y,z], [1,2,3])");
    assert!(r.ok, "cross failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(r"\begin{pmatrix} 3 \, y - 2 \, z \\ -3 \, x + z \\ 2 \, x - y \end{pmatrix}")
    );

    let r = eval(&mut worker, "norm([1,2,3])");
    assert!(r.ok, "norm failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"\sqrt{14}"));

    // Vector calculus with explicit coordinates.
    let r = eval(&mut worker, "grad(x^2*y + z^3, [x,y,z])");
    assert!(r.ok, "grad failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(r"\begin{pmatrix} 2 \, x y \\ x^{2} \\ 3 \, z^{2} \end{pmatrix}")
    );
    assert_eq!(r.text.as_deref(), Some("(2*x*y, x^2, 3*z^2)"));

    let r = eval(&mut worker, "div([x^2*y, y*z, z^2], [x,y,z])");
    assert!(r.ok, "div failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"2 \, x y + 3 \, z"));
    assert_eq!(r.text.as_deref(), Some("2*x*y + 3*z"));

    let r = eval(&mut worker, "curl([x^2*y, y*z, z^2], [x,y,z])");
    assert!(r.ok, "curl failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(r"\begin{pmatrix} -y \\ 0 \\ -x^{2} \end{pmatrix}")
    );
    assert_eq!(r.text.as_deref(), Some("(-y, 0, -x^2)"));

    let r = eval(&mut worker, "laplacian(x^2*y + z^3, [x,y,z])");
    assert!(r.ok, "laplacian failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"2 \, y + 6 \, z"));
    assert_eq!(r.text.as_deref(), Some("2*y + 6*z"));

    // Composition with vector arithmetic.
    let r = eval(&mut worker, "[x,y,z] x [1,2,3] + [1,0,0]");
    assert!(r.ok, "cross + vector failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(r"\begin{pmatrix} 3 \, y - 2 \, z + 1 \\ -3 \, x + z \\ 2 \, x - y \end{pmatrix}")
    );

    let r = eval(&mut worker, "norm([1,2,3] x [4,5,6])");
    assert!(r.ok, "norm(cross) failed: {:?}", r.error);
    assert!(r.latex.is_some());
}

#[test]
fn vectors_symbolic_constants_coordinate_inference_and_friendly_errors() {
    let mut worker = Worker::spawn();

    let compiled = localcas::mathlang::compile("phi = const").unwrap();
    let response = worker.send(&Request::Eval {
        id: 250,
        kind: EvalKind::Assignment,
        code: compiled.sage_code,
        name: Some("phi".into()),
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: false,
    });
    let r = expect_result(response);
    assert!(r.ok, "constant declaration failed: {:?}", r.error);

    let r = expect_result(worker.eval(251, EvalKind::Expression, &friendly_code("[phi, 0, 1]")));
    assert!(r.ok, "[phi, 0, 1] failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(r"\begin{pmatrix} \phi \\ 0 \\ 1 \end{pmatrix}")
    );
    assert_eq!(r.text.as_deref(), Some("(phi, 0, 1)"));

    let r = expect_result(worker.eval(
        252,
        EvalKind::Expression,
        &friendly_code("grad(phi*x^2, [x])"),
    ));
    assert!(r.ok, "grad with phi failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(r"\begin{pmatrix} 2 \, \phi x \end{pmatrix}")
    );
    assert_eq!(r.text.as_deref(), Some("(2*phi*x)"));
    assert!(r.latex.as_deref().unwrap().contains(r"\phi"));

    let r = expect_result(worker.eval(
        253,
        EvalKind::Expression,
        &friendly_code("div([phi, 0, 1], [x,y,z])"),
    ));
    assert!(r.ok, "div with phi failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("0"));

    // Single-free-variable coordinate inference.
    let r = expect_result(worker.eval(254, EvalKind::Expression, &friendly_code("grad(x^2)")));
    assert!(r.ok, "grad(x^2) failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(r"\begin{pmatrix} 2 \, x \end{pmatrix}")
    );
    assert_eq!(r.text.as_deref(), Some("(2*x)"));

    let r = expect_result(worker.eval(255, EvalKind::Expression, &friendly_code("laplacian(x^3)")));
    assert!(r.ok, "laplacian(x^3) failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"6 \, x"));
    assert_eq!(r.text.as_deref(), Some("6*x"));

    // Multiple or zero free variables without coordinates are friendly errors.
    for (id, input) in [
        (256, "grad(x^2*y + z^3)"),
        (257, "grad(2)"),
        (258, "div([x^2*y, y*z, z^2])"),
        (259, "curl([x*y, 0, 0])"),
        (260, "laplacian(x*y + z)"),
    ] {
        let r = expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)));
        assert!(!r.ok, "{input} should fail with friendly error");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        assert!(
            err.message.contains("free variable"),
            "{input}: {}",
            err.message
        );
        assert!(
            err.message.contains("coordinates") && err.message.contains("explicitly"),
            "{input}: {}",
            err.message
        );
    }

    // A vector field with one free variable but more than one component still
    // needs explicit coordinates matching its dimension.
    let r = expect_result(worker.eval(
        261,
        EvalKind::Expression,
        &friendly_code("div([x^2, 0, 0])"),
    ));
    assert!(!r.ok, "div([x^2, 0, 0]) should fail with friendly error");
    let err = r.error.expect("missing error");
    assert_eq!(err.kind, "ValueError");
    assert!(
        err.message.contains("coordinates") && err.message.contains("3"),
        "{}",
        err.message
    );

    // Wrong operand types produce friendly ValueErrors, not raw tracebacks.
    for (id, input, needles) in [
        (262, "cross(2, [1,2,3])", &["cross", "vector"][..]),
        (263, "dot([1,2,3], 2)", &["dot", "vector"][..]),
        (264, "norm(2)", &["norm", "vector"][..]),
        (265, "grad([x,y,z], [x,y,z])", &["grad", "scalar"][..]),
        (266, "div(x^2, [x])", &["div", "vector"][..]),
        (267, "curl(2, [x,y,z])", &["curl", "vector"][..]),
        (268, "laplacian([x,y], [x,y])", &["laplacian", "scalar"][..]),
        (269, "grad(x^2*y, x)", &["grad", "coordinates"][..]),
        (270, "grad(x^2*y, [1,2])", &["grad", "coordinates"][..]),
        (271, "dot([1,2], [1,2,3])", &["dot", "same length"][..]),
        (272, "cross([1,2], [1,2])", &["cross", "3-dimensional"][..]),
    ] {
        let r = expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)));
        assert!(!r.ok, "{input} should fail");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        for needle in needles {
            assert!(
                err.message.to_lowercase().contains(&needle.to_lowercase()),
                "{input}: expected {needle:?} in {:?}",
                err.message
            );
        }
    }

    // Malformed input is rejected before reaching the worker, and the worker
    // remains healthy after all friendly errors.
    assert!(localcas::mathlang::compile("[1,2,").is_err());
    let r = expect_result(worker.eval(273, EvalKind::Expression, "2+2"));
    assert!(r.ok, "worker should remain usable: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));
}

#[test]
fn vectors_constant_numeric_fields_support_div_and_curl() {
    let mut worker = Worker::spawn();
    let mut next_id = 280;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        let response = worker.eval(id, EvalKind::Expression, &friendly_code(input));
        expect_result(response)
    };

    for input in [
        "div([1,2,3], [x,y,z])",
        "div([1,2,3]/2, [x,y,z])",
        "div([1/2, 2/3, 3/4], [x,y,z])",
    ] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(r.latex.as_deref(), Some("0"), "{input}");
        assert_eq!(r.text.as_deref(), Some("0"), "{input}");
    }

    for input in [
        "curl([1,2,3], [x,y,z])",
        "curl([1,2,3]/2, [x,y,z])",
        "curl([1/2, 2/3, 3/4], [x,y,z])",
    ] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(
            r.latex.as_deref(),
            Some(r"\begin{pmatrix} 0 \\ 0 \\ 0 \end{pmatrix}"),
            "{input}"
        );
        assert_eq!(r.text.as_deref(), Some("(0, 0, 0)"), "{input}");
    }

    let r = expect_result(worker.eval(299, EvalKind::Expression, "2+2"));
    assert!(r.ok, "worker should remain usable: {:?}", r.error);
}

#[test]
fn vectors_unsupported_operations_return_friendly_worker_errors() {
    let mut worker = Worker::spawn();
    for (id, code, needles) in [
        (300, "vector([1,2,3])**2", &["vector", "norm"][..]),
        (301, "vector([1,2,3])+1", &["vector", "scalar"][..]),
        (302, "vector([1,2,3])-1", &["vector", "scalar"][..]),
        (
            303,
            "vector([vector([1,2]), vector([3,4])])",
            &["vector", "nested"][..],
        ),
    ] {
        let r = expect_result(worker.eval(id, EvalKind::Expression, code));
        assert!(!r.ok, "{code} should fail with a friendly error");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{code}: {err:?}");
        for needle in needles {
            assert!(
                err.message.to_lowercase().contains(needle),
                "{code}: expected {needle:?} in {:?}",
                err.message
            );
        }
    }

    let r = expect_result(worker.eval(304, EvalKind::Expression, "2+2"));
    assert!(r.ok, "worker should remain usable: {:?}", r.error);
}
