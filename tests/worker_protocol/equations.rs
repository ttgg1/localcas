use crate::support::*;
use localcas::sage::protocol::{EvalKind, Request};

#[test]
fn top_level_equation_autosolve_acceptance_and_equations_with_double_equals() {
    let mut worker = Worker::spawn();
    let mut next_id = 14000u64;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    // Complex roots from a top-level `==` equation.
    let r = eval(&mut worker, "x^2 == -1");
    assert!(r.ok, "x^2 == -1 failed: {:?}", r.error);
    let text = r.text.as_deref().unwrap_or("");
    assert!(
        text.contains("x == -I") && text.contains("x == I"),
        "complex roots text: {text:?}"
    );
    let latex = r.latex.as_deref().unwrap_or("");
    assert_eq!(latex, r"\left[x = \left(-i\right), x = i\right]");

    // Results match existing solve(equation, variable) formatting/text.
    let explicit = eval(&mut worker, "solve(x^2 == -1, x)");
    assert!(
        explicit.ok,
        "solve(x^2 == -1, x) failed: {:?}",
        explicit.error
    );
    assert_eq!(explicit.text, r.text);
    assert_eq!(explicit.latex, r.latex);

    // Quadratic roots.
    let r = eval(&mut worker, "x^2 - 5x + 6 == 0");
    assert!(r.ok, "x^2 - 5x + 6 == 0 failed: {:?}", r.error);
    let text = r.text.as_deref().unwrap_or("");
    assert!(
        text.contains("x == 2") && text.contains("x == 3"),
        "quadratic roots text: {text:?}"
    );
    let latex = r.latex.as_deref().unwrap_or("");
    assert_eq!(latex, r"\left[x = 3, x = 2\right]");

    // Explicit solve, systems, numeric methods, and transforms accept `==`.
    let r = eval(&mut worker, "solve(x^2 == -1, x)");
    assert!(r.ok, "explicit solve == failed: {:?}", r.error);
    let r = eval(&mut worker, "solve([x + y == 3, x - y == 1], [x, y])");
    assert!(r.ok, "system solve == failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("x = 2, y = 1"));
    assert_eq!(r.latex.as_deref(), Some(r"x = 2,\ y = 1"));
    let r = eval(&mut worker, "find_root(x^2 == 4, x=0..3)");
    assert!(r.ok, "find_root == failed: {:?}", r.error);
    assert_numeric(r.latex.as_deref(), 2.0, 1e-9, "find_root == result");
    let r = eval(&mut worker, "nsolve(cos(x) == x, x=0.7)");
    assert!(r.ok, "nsolve == failed: {:?}", r.error);
    assert_numeric(
        r.latex.as_deref(),
        0.739085133215161,
        1e-9,
        "nsolve == result",
    );
}

#[test]
fn top_level_equation_autosolve_excludes_declared_constants_and_keeps_assignment() {
    let mut worker = Worker::spawn();

    // `a = 5` remains an ordinary assignment.
    let r = assign_friendly(&mut worker, 14100, "a = 5", "a");
    assert!(r.ok, "assignment a = 5 failed: {:?}", r.error);
    let r = expect_result(worker.eval(14101, EvalKind::Expression, &friendly_code("x^2 == a")));
    assert!(r.ok, "x^2 == a after a=5 failed: {:?}", r.error);
    assert!(
        r.latex.as_deref().unwrap_or("").contains(r"\sqrt{5}"),
        "expected numeric coefficient roots: {:?}",
        r.latex
    );

    // `a = const` declares a symbolic constant; `x^2 == a` still solves for x.
    let r = assign_friendly(&mut worker, 14102, "a = const", "a");
    assert!(r.ok, "constant declaration failed: {:?}", r.error);
    let r = expect_result(worker.eval(14103, EvalKind::Expression, &friendly_code("x^2 == a")));
    assert!(
        r.ok,
        "x^2 == a with symbolic constant failed: {:?}",
        r.error
    );
    let text = r.text.as_deref().unwrap_or("");
    assert!(
        text.contains("sqrt(a)") && text.contains("x =="),
        "symbolic roots text: {text:?}"
    );
    let latex = r.latex.as_deref().unwrap_or("");
    assert_eq!(latex, r"\left[x = -\sqrt{a}, x = \sqrt{a}\right]");

    // Only-symbolic-constant equation now has zero unknowns.
    let r = expect_result(worker.eval(14104, EvalKind::Expression, &friendly_code("a^2 == 1")));
    assert!(!r.ok, "declared constant must be excluded from unknowns");
    let err = r.error.expect("missing zero-unknown error");
    assert_eq!(err.kind, "ValueError");
    assert!(
        err.message.contains("found no free variables")
            && err.message.contains("solve(equation, x)")
            && err.message.contains("solve([equations], [variables])"),
        "unexpected zero-unknown diagnostic: {}",
        err.message
    );
}

#[test]
fn top_level_equation_autosolve_rejects_zero_or_multiple_unknowns_and_survives() {
    let mut worker = Worker::spawn();

    let r = expect_result(worker.eval(14200, EvalKind::Expression, &friendly_code("x + y == 1")));
    assert!(
        !r.ok,
        "multivariate == equation must fail with friendly diagnostic"
    );
    let err = r.error.expect("missing multivariate error");
    assert_eq!(err.kind, "ValueError");
    assert!(
        err.message.contains("found 2 free variables")
            && err.message.contains("x")
            && err.message.contains("y")
            && err.message.contains("solve(equation, x)")
            && err.message.contains("solve([equations], [variables])"),
        "unexpected multivariate diagnostic: {}",
        err.message
    );

    let r = expect_result(worker.eval(14201, EvalKind::Expression, &friendly_code("1 == 2")));
    assert!(
        !r.ok,
        "constant == equation must fail with friendly diagnostic"
    );
    let err = r.error.expect("missing zero-free-variable error");
    assert_eq!(err.kind, "ValueError");
    assert!(
        err.message.contains("found no free variables")
            && err.message.contains("solve(equation, x)")
            && err.message.contains("solve([equations], [variables])"),
        "unexpected zero-free-variable diagnostic: {}",
        err.message
    );

    // Worker remains usable and explicit solve still handles the same equation.
    let r = expect_result(worker.eval(14202, EvalKind::Expression, "2 + 2"));
    assert!(r.ok, "worker should remain usable: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("4"));
    let r = expect_result(worker.eval(
        14203,
        EvalKind::Expression,
        &friendly_code("solve(x + y == 1, x)"),
    ));
    assert!(r.ok, "explicit multivariate solve == failed: {:?}", r.error);
}

#[test]
fn top_level_equation_autosolve_replays_with_declared_constants() {
    let mut worker = Worker::spawn();

    // Create a plain non-constant symbol x for strict replay.
    let r = expect_result(worker.send(&Request::Eval {
        id: 14300,
        kind: EvalKind::Raw,
        code: "x = SR.symbol('x')".into(),
        name: None,
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: true,
    }));
    assert!(r.ok, "raw symbol replay failed: {:?}", r.error);

    let constant = localcas::mathlang::compile("a = const").unwrap();
    let r = expect_result(worker.send(&Request::Eval {
        id: 14301,
        kind: EvalKind::Assignment,
        code: constant.sage_code,
        name: Some("a".into()),
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: true,
    }));
    assert!(r.ok, "replayed constant declaration failed: {:?}", r.error);

    let compiled = localcas::mathlang::compile("x^2 == a").unwrap();
    let r = expect_result(worker.send(&Request::Eval {
        id: 14302,
        kind: EvalKind::Expression,
        code: compiled.sage_code,
        name: None,
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: true,
    }));
    assert!(
        r.ok,
        "strict replay of top-level == equation with constant failed: {:?}",
        r.error
    );
    let latex = r.latex.as_deref().unwrap_or("");
    assert!(
        latex.contains(r"\sqrt{a}"),
        "replayed roots should keep constant symbolic: {latex:?}"
    );
}
