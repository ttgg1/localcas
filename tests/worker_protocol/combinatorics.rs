use crate::support::*;
use localcas::sage::protocol::{EvalKind, Request};

#[test]
fn combinatorics_and_factorials_acceptance_examples() {
    let mut worker = Worker::spawn();
    let mut next_id = 4000u64;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    for (input, latex, text) in [
        ("binom(5,2)", "10", "10"),
        ("choose(5,2)", "10", "10"),
        ("(5; 2)", "10", "10"),
        ("binom(-3,2)", "6", "6"),
        ("binom(5,-1)", "0", "0"),
        ("binom(-1/2, 3)", r"-\frac{5}{16}", "-5/16"),
        ("factorial(5)", "120", "120"),
        ("5!", "120", "120"),
        ("0!", "1", "1"),
        ("multinomial(3,1,2)", "60", "60"),
        ("multinomial(3,2,2)", "210", "210"),
        ("perm(5,2)", "20", "20"),
        ("arrangements(5,2)", "20", "20"),
        ("falling_factorial(5,2)", "20", "20"),
        ("rising_factorial(5,2)", "30", "30"),
        ("gamma(5)", "24", "24"),
        ("gamma(1/2)", r"\sqrt{\pi}", "sqrt(pi)"),
        ("1 + 2*binom(5,2)", "21", "21"),
    ] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(r.latex.as_deref(), Some(latex), "{input}");
        assert_eq!(r.text.as_deref(), Some(text), "{input}");
    }

    for (input, latex, text) in [
        ("binom(n,k)", r"\binom{n}{k}", "binomial(n, k)"),
        (
            "binom(-1/2,k)",
            r"\binom{-\frac{1}{2}}{k}",
            "binomial(-1/2, k)",
        ),
        ("factorial(n)", "n!", "factorial(n)"),
        ("n!", "n!", "factorial(n)"),
        ("(n+1)!", r"\left(n + 1\right)!", "factorial(n + 1)"),
        ("n!^2", "n!^{2}", "factorial(n)^2"),
        (
            "falling_factorial(n,2)",
            r"{\left(n - 1\right)} n",
            "(n - 1)*n",
        ),
        (
            "rising_factorial(n,2)",
            r"{\left(n + 1\right)} n",
            "(n + 1)*n",
        ),
        ("perm(n,2)", r"{\left(n - 1\right)} n", "(n - 1)*n"),
        ("gamma(x)", r"\Gamma\left(x\right)", "gamma(x)"),
    ] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(r.latex.as_deref(), Some(latex), "{input}");
        assert_eq!(r.text.as_deref(), Some(text), "{input}");
    }

    // Generalized symbolic binomial stays exact and does not contaminate
    // with floating point values.
    let r = eval(&mut worker, "binom(-1/2,k)");
    assert!(r.ok, "exact generalized binomial failed: {:?}", r.error);
    let text = r.text.as_deref().unwrap_or("");
    assert!(
        !text.contains('.') && !text.to_lowercase().contains('e'),
        "generalized binomial should stay exact, got {text:?}"
    );

    // Assignments and strict replay keep combinatorics working.
    let r = assign_friendly(&mut worker, 4100, "a = (5; 2)", "a");
    assert!(r.ok, "assign a = (5; 2) failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("10"));
    let r = expect_result(worker.eval(4101, EvalKind::Expression, &friendly_code("a")));
    assert!(r.ok, "a after assignment failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("10"));
    let replayed = expect_result(worker.send(&Request::Eval {
        id: 4102,
        kind: EvalKind::Expression,
        code: friendly_code("a + binom(5,2)"),
        name: None,
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: true,
    }));
    assert!(
        replayed.ok,
        "strict replay expression failed: {:?}",
        replayed.error
    );
    assert_eq!(replayed.latex.as_deref(), Some("20"));
    let replayed_assign = expect_result(worker.send(&Request::Eval {
        id: 4103,
        kind: EvalKind::Assignment,
        code: friendly_code("b = 4!"),
        name: Some("b".into()),
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: true,
    }));
    assert!(
        replayed_assign.ok,
        "strict replay assignment failed: {:?}",
        replayed_assign.error
    );
    let r = expect_result(worker.eval(4104, EvalKind::Expression, &friendly_code("b")));
    assert!(r.ok, "b after replay assignment failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("24"));
}

#[test]
fn combinatorics_errors_greek_gamma_and_worker_survival() {
    let mut worker = Worker::spawn();
    let mut next_id = 4200u64;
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

    // Negative factorial gives a friendly worker error and the worker survives.
    let r = eval_input(&mut worker, "factorial(-1)", true);
    assert!(!r.ok, "factorial(-1) should fail");
    let err = r.error.expect("missing factorial error");
    assert_eq!(err.kind, "ValueError", "{err:?}");
    let message = err.message.to_lowercase();
    assert!(
        message.contains("factorial") && message.contains("nonnegative"),
        "{:?}",
        err.message
    );
    let r = eval_input(&mut worker, "2+2", false);
    assert!(r.ok, "worker should survive factorial(-1): {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));

    // Symbolic/invalid multinomial gives a friendly error suggesting numeric
    // parts or binomial.
    for (input, needles) in [
        (
            "multinomial(x, y)",
            &["multinomial", "numeric", "binomial"][..],
        ),
        (
            "multinomial(n, k)",
            &["multinomial", "numeric", "binomial"][..],
        ),
    ] {
        let r = eval_input(&mut worker, input, true);
        assert!(!r.ok, "{input} should fail");
        let err = r.error.expect("missing multinomial error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        let message = err.message.to_lowercase();
        for needle in needles {
            assert!(
                message.contains(needle),
                "{input}: expected {needle:?} in {:?}",
                err.message
            );
        }
    }

    for (code, needles) in [
        (
            "__localcas_multinomial__(3)",
            &["multinomial", "at least 2"][..],
        ),
        (
            "__localcas_multinomial__(3, [1,2])",
            &["multinomial", "list", "scalar"][..],
        ),
        (
            "__localcas_gamma__([1,2])",
            &["gamma", "list", "scalar"][..],
        ),
        ("__localcas_gamma__(1, 2)", &["gamma", "argument"][..]),
    ] {
        let r = eval_input(&mut worker, code, false);
        assert!(!r.ok, "{code} should fail");
        let err = r.error.expect("missing helper error");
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

    // Direct Sage failures and assigned runtime non-scalars get friendly
    // scalar-argument errors rather than raw tracebacks.
    let r = eval_input(&mut worker, "factorial([1,2])", false);
    assert!(!r.ok);
    let err = r.error.expect("missing direct factorial error");
    assert_eq!(err.kind, "ValueError", "{err:?}");
    let message = err.message.to_lowercase();
    assert!(
        message.contains("scalar") && message.contains("list"),
        "{:?}",
        err.message
    );

    let r = assign_friendly(&mut worker, 4250, "v = [1, 2]", "v");
    assert!(r.ok, "assign v failed: {:?}", r.error);
    let r = assign_friendly(&mut worker, 4251, "M = [[1, 2], [3, 4]]", "M");
    assert!(r.ok, "assign M failed: {:?}", r.error);

    for (input, needles) in [
        ("v!", &["scalar", "vector"][..]),
        ("binom(v, 2)", &["scalar", "vector"][..]),
        ("binom(M, 2)", &["scalar", "matrix"][..]),
        ("gamma(v)", &["gamma", "scalar", "vector"][..]),
        ("multinomial(v, 2)", &["multinomial", "vector"][..]),
        ("falling_factorial(v, 2)", &["scalar", "vector"][..]),
        ("rising_factorial(M, 2)", &["scalar", "matrix"][..]),
    ] {
        let r = eval_input(&mut worker, input, true);
        assert!(!r.ok, "{input} should fail with a friendly error");
        let err = r.error.expect("missing non-scalar error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        let message = err.message.to_lowercase();
        for needle in needles {
            assert!(
                message.contains(needle),
                "{input}: expected {needle:?} in {:?}",
                err.message
            );
        }
    }

    // Worker survives all friendly errors.
    let r = eval_input(&mut worker, "2+2", false);
    assert!(r.ok, "worker should survive: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));

    // Greek γ normalizes to `gamma`, stays an ordinary variable, and does not
    // collide with the gamma(...) helper.
    let r = assign_friendly(&mut worker, 4300, "γ = 2", "gamma");
    assert!(r.ok, "assign γ = 2 failed: {:?}", r.error);
    let r = eval_input(&mut worker, "γ^2", true);
    assert!(r.ok, "γ^2 failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));
    let r = eval_input(&mut worker, "gamma*x", true);
    assert!(r.ok, "gamma*x failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("2*x"));
    let r = eval_input(&mut worker, "gamma", true);
    assert!(r.ok, "gamma variable failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("2"));
    let r = eval_input(&mut worker, "gamma(5)", true);
    assert!(r.ok, "gamma(5) helper failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("24"));
    let r = eval_input(&mut worker, "2+2", false);
    assert!(r.ok, "worker should stay usable: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));
}
