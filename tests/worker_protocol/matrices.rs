use crate::support::*;
use localcas::sage::protocol::{EvalKind, Request};

#[test]
fn matrices_and_linear_systems_acceptance_examples() {
    let mut worker = Worker::spawn();
    let mut next_id = 350;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    let r = eval(&mut worker, "[[1,2],[3,4]]");
    assert!(r.ok, "matrix literal failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}")
    );
    assert_eq!(r.text.as_deref(), Some("[[1, 2], [3, 4]]"));

    let r = eval(&mut worker, "det([[1,2],[3,4]])");
    assert!(r.ok, "det failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("-2"));
    assert_eq!(r.text.as_deref(), Some("-2"));

    let r = eval(&mut worker, "det([[1,2],[3,4]]) + 1");
    assert!(r.ok, "det + 1 failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("-1"));

    // Exact rational entries stay exact.
    let r = eval(&mut worker, "det([[1/2, 1/3], [1/4, 1/5]])");
    assert!(r.ok, "rational det failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"\frac{1}{60}"));
    assert_eq!(r.text.as_deref(), Some("1/60"));

    let r = eval(&mut worker, "inverse([[1,2],[3,4]])");
    assert!(r.ok, "inverse failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(r"\begin{pmatrix} -2 & 1 \\ \frac{3}{2} & -\frac{1}{2} \end{pmatrix}")
    );
    assert_eq!(r.text.as_deref(), Some("[[-2, 1], [3/2, -1/2]]"));

    let r = eval(&mut worker, "transpose([[1,2],[3,4]])");
    assert!(r.ok, "transpose failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(r"\begin{pmatrix} 1 & 3 \\ 2 & 4 \end{pmatrix}")
    );
    assert_eq!(r.text.as_deref(), Some("[[1, 3], [2, 4]]"));

    // Rectangular matrices are accepted by transpose, rank, and rref.
    let r = eval(&mut worker, "transpose([[1,2,3],[4,5,6]])");
    assert!(r.ok, "rectangular transpose failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(r"\begin{pmatrix} 1 & 4 \\ 2 & 5 \\ 3 & 6 \end{pmatrix}")
    );
    assert_eq!(r.text.as_deref(), Some("[[1, 4], [2, 5], [3, 6]]"));

    for (input, expected) in [
        ("rank([[1,2],[3,4]])", "2"),
        ("rank([[1,2],[2,4]])", "1"),
        ("rank([[1,2,3],[4,5,6]])", "2"),
        ("trace([[1,2],[3,4]])", "5"),
    ] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(r.latex.as_deref(), Some(expected), "{input}");
        assert_eq!(r.text.as_deref(), Some(expected), "{input}");
    }

    let r = eval(&mut worker, "rref([[1,2],[3,4]])");
    assert!(r.ok, "rref failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(r"\begin{pmatrix} 1 & 0 \\ 0 & 1 \end{pmatrix}")
    );
    assert_eq!(r.text.as_deref(), Some("[[1, 0], [0, 1]]"));

    let r = eval(&mut worker, "rref([[1,2,3],[4,5,6]])");
    assert!(r.ok, "rectangular rref failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(r"\begin{pmatrix} 1 & 0 & -1 \\ 0 & 1 & 2 \end{pmatrix}")
    );
    assert_eq!(r.text.as_deref(), Some("[[1, 0, -1], [0, 1, 2]]"));

    let r = eval(&mut worker, "eigenvalues([[2,-1],[-1,2]])");
    assert!(r.ok, "eigenvalues failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"\left\{1, 3\right\}"));
    assert_eq!(r.text.as_deref(), Some("{1, 3}"));

    let r = eval(&mut worker, "eigenvectors([[2,-1],[-1,2]])");
    assert!(r.ok, "eigenvectors failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(
            r"\left\{ \lambda = 1:\ \left[\begin{pmatrix} 1 \\ 1 \end{pmatrix}\right];\ \lambda = 3:\ \left[\begin{pmatrix} 1 \\ -1 \end{pmatrix}\right] \right\}"
        )
    );
    assert_eq!(
        r.text.as_deref(),
        Some("lambda = 1: [(1, 1)]; lambda = 3: [(1, -1)]")
    );

    // Repeated eigenvalue with a one-dimensional eigenspace: show the
    // algebraic multiplicity unambiguously.
    let r = eval(&mut worker, "eigenvectors([[2,1],[0,2]])");
    assert!(
        r.ok,
        "repeated-eigenvalue eigenvectors failed: {:?}",
        r.error
    );
    assert_eq!(
        r.latex.as_deref(),
        Some(
            r"\left\{ \lambda = 2:\ \left[\begin{pmatrix} 1 \\ 0 \end{pmatrix}\right]\ (\text{algebraic multiplicity } 2) \right\}"
        )
    );
    assert_eq!(
        r.text.as_deref(),
        Some("lambda = 2: [(1, 0)] (algebraic multiplicity 2)")
    );

    let r = eval(&mut worker, "charpoly([[2,-1],[-1,2]])");
    assert!(r.ok, "charpoly failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"x^{2} - 4 x + 3"));
    assert_eq!(r.text.as_deref(), Some("x^2 - 4*x + 3"));

    // Matrix arithmetic: shape-aware multiplication, scaling, addition.
    let r = eval(&mut worker, "[[1,2],[3,4]]*[x,y]");
    assert!(r.ok, "matrix * vector failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(r"\begin{pmatrix} x + 2 \, y \\ 3 \, x + 4 \, y \end{pmatrix}")
    );
    assert_eq!(r.text.as_deref(), Some("(x + 2*y, 3*x + 4*y)"));

    let r = eval(&mut worker, "[[1,2],[3,4]]*[[1,2],[3,4]]");
    assert!(r.ok, "matrix * matrix failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(r"\begin{pmatrix} 7 & 10 \\ 15 & 22 \end{pmatrix}")
    );
    assert_eq!(r.text.as_deref(), Some("[[7, 10], [15, 22]]"));

    for input in ["2*[[1,2],[3,4]]", "[[1,2],[3,4]]*2"] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(
            r.latex.as_deref(),
            Some(r"\begin{pmatrix} 2 & 4 \\ 6 & 8 \end{pmatrix}"),
            "{input}"
        );
        assert_eq!(r.text.as_deref(), Some("[[2, 4], [6, 8]]"), "{input}");
    }
    for input in ["x*[[1,2],[3,4]]", "[[1,2],[3,4]]*x"] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(
            r.latex.as_deref(),
            Some(r"\begin{pmatrix} x & 2 \, x \\ 3 \, x & 4 \, x \end{pmatrix}"),
            "{input}"
        );
        assert_eq!(r.text.as_deref(), Some("[[x, 2*x], [3*x, 4*x]]"), "{input}");
    }
    let r = eval(&mut worker, "[[1,2],[3,4]] + [[1,0],[0,1]]");
    assert!(r.ok, "matrix + matrix failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(r"\begin{pmatrix} 2 & 2 \\ 3 & 5 \end{pmatrix}")
    );
    let r = eval(&mut worker, "[[1,2],[3,4]] - [[1,0],[0,1]]");
    assert!(r.ok, "matrix - matrix failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(r"\begin{pmatrix} 0 & 2 \\ 3 & 3 \end{pmatrix}")
    );

    // Linear systems.
    let r = eval(&mut worker, "solve([x+y=3, x-y=1], [x,y])");
    assert!(r.ok, "system solve failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"x = 2,\ y = 1"));
    assert_eq!(r.text.as_deref(), Some("x = 2, y = 1"));

    let r = eval(&mut worker, "solve([x+y=3, x-y=1])");
    assert!(r.ok, "inferred system solve failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"x = 2,\ y = 1"));
    assert_eq!(r.text.as_deref(), Some("x = 2, y = 1"));

    // Consistent redundant overdetermined systems are accepted.
    let r = eval(&mut worker, "solve([x+y=3, x-y=1, x+y=3], [x,y])");
    assert!(r.ok, "redundant consistent system failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"x = 2,\ y = 1"));
    assert_eq!(r.text.as_deref(), Some("x = 2, y = 1"));
}

#[test]
fn matrices_symbolic_constants_and_friendly_errors() {
    let mut worker = Worker::spawn();
    let compiled = localcas::mathlang::compile("phi = const").unwrap();
    let response = worker.send(&Request::Eval {
        id: 400,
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

    let r = expect_result(worker.eval(
        401,
        EvalKind::Expression,
        &friendly_code("[[x, y], [1, phi]]"),
    ));
    assert!(r.ok, "symbolic matrix failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(r"\begin{pmatrix} x & y \\ 1 & \phi \end{pmatrix}")
    );
    assert_eq!(r.text.as_deref(), Some("[[x, y], [1, phi]]"));

    let r = expect_result(worker.eval(
        402,
        EvalKind::Expression,
        &friendly_code("det([[x, y], [1, phi]])"),
    ));
    assert!(r.ok, "symbolic det failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"\phi x - y"));
    assert_eq!(r.text.as_deref(), Some("phi*x - y"));

    let r = expect_result(worker.eval(
        403,
        EvalKind::Expression,
        &friendly_code("solve([x+y=phi, x-y=1], [x,y])"),
    ));
    assert!(r.ok, "symbolic system failed: {:?}", r.error);
    assert!(
        r.latex.as_deref().unwrap().contains(r"\phi"),
        "symbolic system latex: {:?}",
        r.latex
    );
    assert!(
        r.text.as_deref().unwrap().contains("phi"),
        "symbolic system text: {:?}",
        r.text
    );

    for (index, (input, needles)) in [
        ("det([[1,2,3],[4,5,6]])", &["det", "square", "2 x 3"][..]),
        (
            "inverse([[1,2,3],[4,5,6]])",
            &["inverse", "square", "2 x 3"][..],
        ),
        (
            "trace([[1,2,3],[4,5,6]])",
            &["trace", "square", "2 x 3"][..],
        ),
        (
            "eigenvalues([[1,2,3],[4,5,6]])",
            &["eigenvalues", "square", "2 x 3"][..],
        ),
        (
            "eigenvectors([[1,2,3],[4,5,6]])",
            &["eigenvectors", "square", "2 x 3"][..],
        ),
        (
            "charpoly([[1,2,3],[4,5,6]])",
            &["charpoly", "square", "2 x 3"][..],
        ),
        ("det([1,2])", &["det", "matrix", "vector"][..]),
        ("transpose(2)", &["transpose", "matrix"][..]),
        ("rank([1,2])", &["rank", "matrix", "vector"][..]),
        (
            "inverse([[1,2],[2,4]])",
            &["inverse", "nonsingular", "singular"][..],
        ),
        (
            "[[1,2],[3,4]]*[x,y,z]",
            &["matrix", "shape", "compatible"][..],
        ),
        (
            "[[1,2],[3,4]]*[[1,2],[3,4],[5,6]]",
            &["matrix", "shape", "compatible"][..],
        ),
        ("[[1,2],[3,4]] + [[1,2,3]]", &["matrix", "same shape"][..]),
        ("[[1,2],[3,4]] + [1,2]", &["matrix", "same shape"][..]),
        ("[1,2] + [[1,2],[3,4]]", &["matrix", "same shape"][..]),
        ("[[1,2],[3,4]] - [1,2]", &["matrix", "same shape"][..]),
        ("[1,2] - [[1,2],[3,4]]", &["matrix", "same shape"][..]),
        ("solve([x+y=3, x-y=1], [1,2])", &["solve", "variable"][..]),
        (
            "solve([x+y=3, x-y=1], [[x,y]])",
            &["solve", "variables", "list"][..],
        ),
        ("solve([x+y=3, x-y=1], [x,x])", &["solve", "distinct"][..]),
        (
            "solve([x+y=3, x-y=1], [x,z])",
            &["solve", "does not appear"][..],
        ),
        ("solve([x+y=3], [x,y])", &["solve", "underdetermined"][..]),
        (
            "solve([x+y=3, x+y=4], [x,y])",
            &["solve", "no solution"][..],
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let id = 410 + index as u64;
        let response = worker.eval(id, EvalKind::Expression, &friendly_code(input));
        let r = expect_result(response);
        assert!(!r.ok, "{input} should fail with a friendly error");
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

    // Helper arity validation is friendly even when bypassing the parser.
    for (id, raw_code, needles) in [
        (440, "__localcas_det__()", &["det", "argument"][..]),
        (
            441,
            "__localcas_inverse__(2, 3)",
            &["inverse", "argument"][..],
        ),
        (
            442,
            "__localcas_solve_system__()",
            &["solve", "argument"][..],
        ),
    ] {
        let r = expect_result(worker.eval(id, EvalKind::Expression, raw_code));
        assert!(!r.ok, "{raw_code} should fail with a friendly error");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{raw_code}: {err:?}");
        for needle in needles {
            assert!(
                err.message.to_lowercase().contains(needle),
                "{raw_code}: expected {needle:?} in {:?}",
                err.message
            );
        }
    }

    // Malformed literals are rejected before reaching the worker, and the
    // worker stays healthy after all friendly errors.
    assert!(localcas::mathlang::compile("[[1,2],[3]]").is_err());
    assert!(localcas::mathlang::compile("solve([x+y], [x,y])").is_err());
    assert!(localcas::mathlang::compile("solve(x+y=3, [x,y])").is_err());
    let r = expect_result(worker.eval(450, EvalKind::Expression, "2+2"));
    assert!(r.ok, "worker should remain usable: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));
}

#[test]
fn matrices_reject_non_matrix_addition_and_subtraction() {
    let mut worker = Worker::spawn();
    let r = assign_friendly(&mut worker, 500, "M = [[1,2],[3,4]]", "M");
    assert!(r.ok, "assign M failed: {:?}", r.error);

    let mut next_id = 501;
    for input in [
        "[[1,2],[3,4]] + 1",
        "[[1,2],[3,4]] - 1",
        "1 - [[1,2],[3,4]]",
        "[[1,2],[3,4]] + x",
        "x + [[1,2],[3,4]]",
        "x - [[1,2],[3,4]]",
        "[[1,2],[3,4]] + 1/2",
        "M + 1",
        "M - 1",
        "1 - M",
        "1 + M",
        "M + x",
        "x + M",
        "x - M",
        "M - x",
        "M + 1/2",
        "1/2 - M",
        "2*M + 1",
        "(M + M) + 1",
        "M + [1,2]",
        "M - [1,2]",
        "2*M + [1,2]",
        "(M) - [1,2]",
    ] {
        let id = next_id;
        next_id += 1;
        let r = expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)));
        assert!(!r.ok, "{input} should fail with a friendly error");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        let message = err.message.to_lowercase();
        assert!(
            message.contains("matrix") && message.contains("same shape"),
            "{input}: {:?}",
            err.message
        );
        assert!(message.contains("scalar"), "{input}: {:?}", err.message);
    }

    for (input, latex, text) in [
        (
            "[[1,2],[3,4]] + [[1,0],[0,1]]",
            r"\begin{pmatrix} 2 & 2 \\ 3 & 5 \end{pmatrix}",
            "[[2, 2], [3, 5]]",
        ),
        (
            "[[1,2],[3,4]] - [[1,0],[0,1]]",
            r"\begin{pmatrix} 0 & 2 \\ 3 & 3 \end{pmatrix}",
            "[[0, 2], [3, 3]]",
        ),
        (
            "M + M",
            r"\begin{pmatrix} 2 & 4 \\ 6 & 8 \end{pmatrix}",
            "[[2, 4], [6, 8]]",
        ),
    ] {
        let id = next_id;
        next_id += 1;
        let r = expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)));
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(r.latex.as_deref(), Some(latex), "{input}");
        assert_eq!(r.text.as_deref(), Some(text), "{input}");
    }

    for (input, needles) in [
        ("M + [[1,2,3]]", &["matrix", "same shape"][..]),
        ("M - [[1,2,3]]", &["matrix", "same shape"][..]),
    ] {
        let r = expect_result(worker.eval(next_id, EvalKind::Expression, &friendly_code(input)));
        next_id += 1;
        assert!(!r.ok, "{input} should fail");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        for needle in needles {
            assert!(
                err.message.to_lowercase().contains(needle),
                "{input}: expected {needle:?} in {:?}",
                err.message
            );
        }
    }

    let r = expect_result(worker.eval(next_id, EvalKind::Expression, "2+2"));
    assert!(r.ok, "worker should remain usable: {:?}", r.error);
}

#[test]
fn rational_arithmetic_stays_exact_in_scalars_matrices_and_systems() {
    let mut worker = Worker::spawn();
    let mut next_id = 600;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    for (input, latex, text) in [
        ("1/2 + 1/3", r"\frac{5}{6}", "5/6"),
        (
            "[[x + 1/2, 0], [0, 1]]",
            r"\begin{pmatrix} x + \frac{1}{2} & 0 \\ 0 & 1 \end{pmatrix}",
            "[[x + 1/2, 0], [0, 1]]",
        ),
        (
            "[[1/2 + 1/3, 0], [0, 1]]",
            r"\begin{pmatrix} \frac{5}{6} & 0 \\ 0 & 1 \end{pmatrix}",
            "[[5/6, 0], [0, 1]]",
        ),
        ("det([[x + 1/2, 0], [0, 1]])", r"x + \frac{1}{2}", "x + 1/2"),
        ("det([[1/2 + 1/3, 0], [0, 1]])", r"\frac{5}{6}", "5/6"),
        (
            "inverse([[1, 1/2], [0, 1]])",
            r"\begin{pmatrix} 1 & -\frac{1}{2} \\ 0 & 1 \end{pmatrix}",
            "[[1, -1/2], [0, 1]]",
        ),
        (
            "inverse([[1/2, 1/3], [1/4, 1/5]])",
            r"\begin{pmatrix} 12 & -20 \\ -15 & 30 \end{pmatrix}",
            "[[12, -20], [-15, 30]]",
        ),
        (
            "solve([x/2 = 1/3, y = 1/2], [x,y])",
            r"x = \frac{2}{3},\ y = \frac{1}{2}",
            "x = 2/3, y = 1/2",
        ),
    ] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(r.latex.as_deref(), Some(latex), "{input}");
        assert_eq!(r.text.as_deref(), Some(text), "{input}");
    }

    // Values assigned from exact rational expressions keep exact division too.
    let r = assign_friendly(&mut worker, 650, "half = 1/2", "half");
    assert!(r.ok, "assign half failed: {:?}", r.error);
    let r = eval(&mut worker, "[[x + half, 0], [0, 1]]");
    assert!(r.ok, "matrix with half failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("[[x + 1/2, 0], [0, 1]]"));

    // Intentional decimal approximations remain approximate, and approx works.
    let r = eval(&mut worker, "approx(1/3)");
    assert!(r.ok, "approx(1/3) failed: {:?}", r.error);
    assert!(
        r.latex.as_deref().unwrap_or("").contains("0.333333"),
        "approx(1/3) latex: {:?}",
        r.latex
    );
    let r = eval(&mut worker, "[[1.5, 0], [0, 1]]");
    assert!(r.ok, "decimal matrix failed: {:?}", r.error);
    assert!(
        r.text.as_deref().unwrap_or("").contains("1.50000000000000"),
        "decimal matrix text: {:?}",
        r.text
    );
    assert!(
        !r.text.as_deref().unwrap_or("").contains("3/2"),
        "decimal literal must stay approximate, not exact: {:?}",
        r.text
    );
}

#[test]
fn semicolon_matrix_literals_work_with_shape_aware_operations() {
    let mut worker = Worker::spawn();
    let mut next_id = 700u64;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    for (input, latex, text) in [
        (
            "[1;2;3]",
            r"\begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix}",
            "[[1], [2], [3]]",
        ),
        (
            "[1,2;3,4]",
            r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}",
            "[[1, 2], [3, 4]]",
        ),
        (
            "[1,0,0;0,1,0;0,0,1]",
            r"\begin{pmatrix} 1 & 0 & 0 \\ 0 & 1 & 0 \\ 0 & 0 & 1 \end{pmatrix}",
            "[[1, 0, 0], [0, 1, 0], [0, 0, 1]]",
        ),
        (
            "[1,0;0,1] * [x; y]",
            r"\begin{pmatrix} x \\ y \end{pmatrix}",
            "[[x], [y]]",
        ),
        (
            "[1,2;3,4]*[x;y]",
            r"\begin{pmatrix} x + 2 \, y \\ 3 \, x + 4 \, y \end{pmatrix}",
            "[[x + 2*y], [3*x + 4*y]]",
        ),
        (
            "transpose([1;2;3])",
            r"\begin{pmatrix} 1 & 2 & 3 \end{pmatrix}",
            "[[1, 2, 3]]",
        ),
        ("det([1,2;3,4])", "-2", "-2"),
        (
            "inverse([1,2;3,4])",
            r"\begin{pmatrix} -2 & 1 \\ \frac{3}{2} & -\frac{1}{2} \end{pmatrix}",
            "[[-2, 1], [3/2, -1/2]]",
        ),
        ("eigenvalues([2,-1;-1,2])", r"\left\{1, 3\right\}", "{1, 3}"),
        (
            "inverse([2,1;1,3]) * [5; 10]",
            r"\begin{pmatrix} 1 \\ 3 \end{pmatrix}",
            "[[1], [3]]",
        ),
        (
            "[1; (5; 2)]",
            r"\begin{pmatrix} 1 \\ 10 \end{pmatrix}",
            "[[1], [10]]",
        ),
        ("(5; 2)", "10", "10"),
    ] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(r.latex.as_deref(), Some(latex), "{input}");
        assert_eq!(r.text.as_deref(), Some(text), "{input}");
    }

    // Column matrices are 3x1 (not row vectors) in shape checks.
    let r = eval(&mut worker, "[1,2;3,4] * [1;2;3]");
    assert!(!r.ok, "incompatible matrix shapes should fail");
    let err = r.error.expect("missing error");
    assert_eq!(err.kind, "ValueError");
    let message = err.message.to_lowercase();
    assert!(
        message.contains("matrix") && message.contains("shape"),
        "shape error: {:?}",
        err.message
    );

    // Worker stays healthy and systems keep working beside semicolon literals.
    let r = eval(&mut worker, "solve([2*x + y = 5, x + 3*y = 10], [x, y])");
    assert!(r.ok, "system solve failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"x = 1,\ y = 3"));
    assert_eq!(r.text.as_deref(), Some("x = 1, y = 3"));

    let r = expect_result(worker.eval(next_id, EvalKind::Expression, "2+2"));
    assert!(r.ok, "worker should remain usable: {:?}", r.error);
}
