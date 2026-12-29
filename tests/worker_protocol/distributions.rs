use crate::support::*;
use localcas::sage::protocol::{EvalKind, Request};

#[test]
fn distributions_acceptance_closed_forms_symbolic_approx_plot_and_replay() {
    let mut worker = Worker::spawn();
    let mut next_id = 6000u64;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    for (input, latex, text) in [
        (
            "normal(0, 1, 0)",
            r"\frac{\sqrt{2}}{2 \, \sqrt{\pi}}",
            "1/2*sqrt(2)/sqrt(pi)",
        ),
        ("normal_cdf(0, 1, 0)", r"\frac{1}{2}", "1/2"),
        ("binomial(10, 1/2, 5)", r"\frac{63}{256}", "63/256"),
        ("binomial_cdf(10, 1/2, 5)", r"\frac{319}{512}", "319/512"),
        (
            "poisson(2, 3)",
            r"\frac{4}{3} \, e^{\left(-2\right)}",
            "4/3*e^(-2)",
        ),
        (
            "poisson_cdf(2, 3)",
            r"\frac{19}{3} \, e^{\left(-2\right)}",
            "19/3*e^(-2)",
        ),
        (
            "exponential(2, 1)",
            "2 \\, e^{\\left(-2\\right)}",
            "2*e^(-2)",
        ),
        (
            "exponential_cdf(2, 1)",
            r"-e^{\left(-2\right)} + 1",
            "-e^(-2) + 1",
        ),
        ("uniform(0, 2, 1)", r"\frac{1}{2}", "1/2"),
        ("uniform_cdf(0, 2, 1)", r"\frac{1}{2}", "1/2"),
        ("geometric(1/2, 3)", r"\frac{1}{8}", "1/8"),
        ("geometric_cdf(1/2, 3)", r"\frac{7}{8}", "7/8"),
    ] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(r.latex.as_deref(), Some(latex), "{input}");
        assert_eq!(r.text.as_deref(), Some(text), "{input}");
    }

    for (input, text) in [
        ("normal_mean(0, 2)", "0"),
        ("normal_variance(0, 2)", "4"),
        ("normal_stddev(0, 2)", "2"),
        ("binomial_mean(10, 1/2)", "5"),
        ("binomial_variance(10, 1/2)", "5/2"),
        ("binomial_stddev(10, 1/2)", "sqrt(5/2)"),
        ("poisson_mean(2)", "2"),
        ("poisson_variance(2)", "2"),
        ("poisson_stddev(2)", "sqrt(2)"),
        ("exponential_mean(2)", "1/2"),
        ("exponential_variance(2)", "1/4"),
        ("exponential_stddev(2)", "1/2"),
        ("uniform_mean(0, 2)", "1"),
        ("uniform_variance(0, 2)", "1/3"),
        ("uniform_stddev(0, 2)", "1/3*sqrt(3)"),
        ("geometric_mean(1/2)", "2"),
        ("geometric_variance(1/2)", "2"),
        ("geometric_stddev(1/2)", "2*sqrt(1/2)"),
    ] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(r.text.as_deref(), Some(text), "{input}");
        assert!(r.latex.is_some(), "{input} missing latex");
    }

    // normal(0, sigma, 0) is symbolically equal to 1/(sqrt(2*pi)*sigma) and
    // stays an exact symbolic expression (Sage canonical display allowed).
    for input in ["normal(0, sigma, 0)", "gaussian(0, sigma, 0)"] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(
            r.text.as_deref(),
            Some("1/2*sqrt(2)/(sqrt(pi)*sigma)"),
            "{input}"
        );
        let latex = r.latex.as_deref().unwrap_or("");
        assert!(latex.contains(r"\sqrt{2}"), "{input}: {latex:?}");
        assert!(latex.contains(r"\sqrt{\pi}"), "{input}: {latex:?}");
        assert!(latex.contains(r"\sigma"), "{input}: {latex:?}");
        assert!(
            !r.text.as_deref().unwrap_or("").contains('.'),
            "{input} should stay exact: {:?}",
            r.text
        );
    }
    let r = eval(
        &mut worker,
        "simplify(normal(0, sigma, 0) - 1/(sqrt(2*pi)*sigma))",
    );
    assert!(r.ok, "normal symbolic difference failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("0"));

    // Symbolic parameters, including lambda / Greek λ, remain symbolic.
    let r = eval(&mut worker, "poisson(lambda, k)");
    assert!(r.ok, "poisson(lambda, k) failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("lambda^k*e^(-lambda)/factorial(k)"));
    assert!(r.latex.as_deref().unwrap_or("").contains(r"\lambda"));
    for input in ["poisson(λ, k)", "poisson(lambda, k)"] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(
            r.text.as_deref(),
            Some("lambda^k*e^(-lambda)/factorial(k)"),
            "{input}"
        );
    }
    let r = eval(&mut worker, "exponential(λ, x)");
    assert!(r.ok, "exponential(λ, x) failed: {:?}", r.error);
    assert!(r.text.as_deref().unwrap_or("").contains("lambda"));
    assert!(r.latex.as_deref().unwrap_or("").contains(r"\lambda"));

    let r = eval(&mut worker, "binomial(10, p, 3)");
    assert!(r.ok, "symbolic binomial failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("-120*(p - 1)^7*p^3"));
    assert!(
        eval(&mut worker, "binomial(n, p, k)").ok,
        "fully symbolic binomial PMF should evaluate"
    );

    let r = eval(&mut worker, "geometric(p, k)");
    assert!(r.ok, "symbolic geometric failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("p*(-p + 1)^(k - 1)"));

    for input in [
        "normal_mean(mu, sigma)",
        "normal_variance(mu, sigma)",
        "normal_stddev(mu, sigma)",
        "binomial_mean(n, p)",
        "binomial_variance(n, p)",
        "binomial_stddev(n, p)",
        "poisson_mean(lambda)",
        "poisson_variance(lambda)",
        "poisson_stddev(lambda)",
        "exponential_mean(lambda)",
        "exponential_variance(lambda)",
        "exponential_stddev(lambda)",
        "uniform_mean(a, b)",
        "uniform_variance(a, b)",
        "uniform_stddev(a, b)",
        "geometric_mean(p)",
        "geometric_variance(p)",
        "geometric_stddev(p)",
    ] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert!(r.latex.is_some(), "{input} missing latex");
    }

    // Symbolic discrete CDFs fall back to a symbolic Sage sum.
    for (input, needle) in [
        ("binomial_cdf(10, p, k)", "sum("),
        ("poisson_cdf(lambda, k)", "sum("),
        ("binomial_cdf(n, p, k)", "sum("),
    ] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert!(
            r.text.as_deref().unwrap_or("").contains(needle),
            "{input}: expected {needle:?} in {:?}",
            r.text
        );
    }

    // approx / N works on returned expressions.
    let r = eval(&mut worker, "approx(normal(0, 1, 0))");
    assert!(r.ok, "approx(normal) failed: {:?}", r.error);
    assert_numeric(
        r.text.as_deref(),
        1.0 / (2.0 * std::f64::consts::PI).sqrt(),
        1e-9,
        "approx normal",
    );
    let r = eval(&mut worker, "approx(poisson(2, 3))");
    assert!(r.ok, "approx(poisson) failed: {:?}", r.error);
    assert_numeric(
        r.text.as_deref(),
        4.0 / 3.0 * (-2.0_f64).exp(),
        1e-9,
        "approx poisson",
    );

    // plot works on a returned distribution expression.
    let dir =
        std::env::temp_dir().join(format!("localcas-distribution-plot-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let plot_path = dir.join("normal.png");
    let _ = std::fs::remove_file(&plot_path);
    let response = worker.send(&Request::Eval {
        id: 6100,
        kind: EvalKind::Plot,
        code: friendly_code("plot(normal(0, 1, x), x=-3..3)"),
        name: None,
        plot_path: Some(plot_path.to_string_lossy().into_owned()),
        plot_style: None,
        plot_params: None,
        replay: false,
    });
    let r = expect_result(response);
    assert!(r.ok, "distribution plot failed: {:?}", r.error);
    assert_eq!(
        r.image_path.as_deref(),
        Some(plot_path.to_string_lossy().as_ref())
    );
    assert!(plot_path.is_file(), "plot image was not written");
    let _ = std::fs::remove_dir_all(&dir);

    // Assignments and strict replay keep distribution helpers working.
    let r = assign_friendly(&mut worker, 6200, "a = binomial(10, 1/2, 5)", "a");
    assert!(r.ok, "assign a failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("63/256"));
    let r = expect_result(worker.eval(6201, EvalKind::Expression, &friendly_code("a")));
    assert!(r.ok, "a failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("63/256"));
    let replayed = expect_result(worker.send(&Request::Eval {
        id: 6202,
        kind: EvalKind::Expression,
        code: friendly_code("a * 2"),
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
    assert_eq!(replayed.text.as_deref(), Some("63/128"));
    let replayed_assign = expect_result(worker.send(&Request::Eval {
        id: 6203,
        kind: EvalKind::Assignment,
        code: friendly_code("b = poisson(2, 3)"),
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
    let r = expect_result(worker.eval(6204, EvalKind::Expression, &friendly_code("b")));
    assert!(r.ok, "b failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("4/3*e^(-2)"));
}

#[test]
fn distributions_errors_helpers_greek_lambda_and_worker_survival() {
    let mut worker = Worker::spawn();
    let mut next_id = 6300u64;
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

    // Concrete invalid discrete CDF bounds give friendly ValueErrors.
    for (input, helper) in [
        ("binomial_cdf(10, 1/2, -1)", "binomial_cdf"),
        ("binomial_cdf(10, 1/2, 1/2)", "binomial_cdf"),
        ("binomial_cdf(10, 1/2, 2.5)", "binomial_cdf"),
        ("poisson_cdf(2, -1)", "poisson_cdf"),
        ("poisson_cdf(2, 3/2)", "poisson_cdf"),
        ("poisson_cdf(2, 2.5)", "poisson_cdf"),
    ] {
        let r = eval_input(&mut worker, input, true);
        assert!(!r.ok, "{input} should fail");
        let err = r.error.expect("missing CDF bound error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        let message = err.message.to_lowercase();
        for needle in [helper, "k", "nonnegative integer"] {
            assert!(
                message.contains(needle),
                "{input}: expected {needle:?} in {:?}",
                err.message
            );
        }
    }

    // Assign runtime non-scalar values and verify friendly worker errors.
    let r = assign_friendly(&mut worker, 6400, "v = [1, 2]", "v");
    assert!(r.ok, "assign v failed: {:?}", r.error);
    let r = assign_friendly(&mut worker, 6401, "M = [[1, 2], [3, 4]]", "M");
    assert!(r.ok, "assign M failed: {:?}", r.error);
    for (input, helper, kind) in [
        ("normal(v, 1, 0)", "normal", "vector"),
        // gaussian lowers to the canonical normal helper, so errors name normal.
        ("gaussian(0, 1, v)", "normal", "vector"),
        ("binomial(10, 1/2, v)", "binomial", "vector"),
        ("binomial_cdf(10, 1/2, M)", "binomial_cdf", "matrix"),
        ("poisson(2, v)", "poisson", "vector"),
        ("poisson_cdf(M, 2)", "poisson_cdf", "matrix"),
        ("exponential_mean(v)", "exponential_mean", "vector"),
        ("uniform(0, 2, v)", "uniform", "vector"),
        ("geometric(1/2, M)", "geometric", "matrix"),
    ] {
        let r = eval_input(&mut worker, input, true);
        assert!(!r.ok, "{input} should fail with a friendly error");
        let err = r.error.expect("missing non-scalar error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        let message = err.message.to_lowercase();
        for needle in [helper, "scalar", kind] {
            assert!(
                message.contains(needle),
                "{input}: expected {needle:?} in {:?}",
                err.message
            );
        }
    }

    // Direct internal helper calls also validate arity and scalar/list kinds.
    for (code, needles) in [
        (
            "__localcas_dist_normal__(0, 1)",
            &["normal", "3 arguments"][..],
        ),
        (
            "__localcas_dist_poisson_stddev__()",
            &["poisson_stddev", "1 argument"][..],
        ),
        (
            "__localcas_dist_uniform__(0, 2, [1, 2])",
            &["uniform", "scalar", "list"][..],
        ),
        (
            "__localcas_dist_geometric__([1, 2], 3)",
            &["geometric", "scalar", "list"][..],
        ),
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

    // Worker survives all friendly errors and Greek lambda still works.
    let r = eval_input(&mut worker, "2+2", false);
    assert!(r.ok, "worker should survive: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));
    let r = eval_input(&mut worker, "exponential(λ, 0)", true);
    assert!(r.ok, "Greek lambda exponential failed: {:?}", r.error);
    assert!(r.latex.as_deref().unwrap_or("").contains(r"\lambda"));
    let r = eval_input(&mut worker, "poisson_cdf(λ, 2)", true);
    assert!(r.ok, "Greek lambda poisson cdf failed: {:?}", r.error);
    assert!(r.latex.as_deref().unwrap_or("").contains(r"\lambda"));
}

#[test]
fn distributions_symbolic_cdfs_pick_fresh_dummy_and_wrap_backend_errors() {
    let mut worker = Worker::spawn();
    let mut next_id = 6500u64;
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

    // A symbolic upper bound named j must not collide with the summation dummy.
    let r = eval_input(&mut worker, "binomial_cdf(10, 1/2, j)", true);
    assert!(r.ok, "binomial_cdf(..., j) failed: {:?}", r.error);
    assert_eq!(
        r.text.as_deref(),
        Some("1/1024*sum(binomial(10, j0), j0, 0, j)")
    );
    let latex = r.latex.as_deref().unwrap_or("");
    assert!(latex.contains(r"\sum_{j_{0}=0}^{j}"), "{latex:?}");
    assert!(latex.contains(r"\binom{10}{j_{0}}"), "{latex:?}");

    // A rate parameter named j must not be captured by the summation dummy.
    let r = eval_input(&mut worker, "poisson_cdf(j, k)", true);
    assert!(r.ok, "poisson_cdf(j, k) failed: {:?}", r.error);
    assert_eq!(
        r.text.as_deref(),
        Some("e^(-j)*sum(j^j0/factorial(j0), j0, 0, k)")
    );
    let latex = r.latex.as_deref().unwrap_or("");
    assert!(latex.contains(r"\sum_{j_{0}=0}^{k}"), "{latex:?}");
    assert!(latex.contains(r"j^{j_{0}}"), "{latex:?}");

    // Skip both j and j0 when both appear in the arguments.
    let r = eval_input(&mut worker, "poisson_cdf(j0, j)", true);
    assert!(r.ok, "poisson_cdf(j0, j) failed: {:?}", r.error);
    assert_eq!(
        r.text.as_deref(),
        Some("e^(-j0)*sum(j0^j1/factorial(j1), j1, 0, j)")
    );

    // With no j collision, the preferred dummy j is still used as before.
    let r = eval_input(&mut worker, "binomial_cdf(10, p, k)", true);
    assert!(r.ok, "binomial_cdf(10, p, k) failed: {:?}", r.error);
    assert!(
        r.text.as_deref().unwrap_or("").contains(", j, 0, k)"),
        "{:?}",
        r.text
    );
    let r = eval_input(&mut worker, "poisson_cdf(lambda, k)", true);
    assert!(r.ok, "poisson_cdf(lambda, k) failed: {:?}", r.error);
    assert_eq!(
        r.text.as_deref(),
        Some("e^(-lambda)*sum(lambda^j/factorial(j), j, 0, k)")
    );

    // Intentional validation messages stay friendly (not wrapped).
    let r = eval_input(&mut worker, "poisson_cdf(2, -1)", true);
    assert!(!r.ok, "poisson_cdf(2, -1) should fail");
    let err = r.error.expect("missing CDF bound error");
    assert_eq!(err.kind, "ValueError", "{err:?}");
    assert!(err.message.contains("poisson_cdf"), "{:?}", err.message);
    assert!(
        err.message.contains("nonnegative integer"),
        "{:?}",
        err.message
    );
    assert!(
        !err.message.contains("could not evaluate"),
        "validation error should not be wrapped: {:?}",
        err.message
    );

    // Unexpected backend ValueErrors are wrapped with the helper name.
    let r = eval_input(&mut worker, "poisson(2, -1)", true);
    assert!(!r.ok, "poisson(2, -1) should fail");
    let err = r.error.expect("missing poisson backend error");
    assert_eq!(err.kind, "ValueError", "{err:?}");
    let message = err.message.to_lowercase();
    assert!(message.contains("poisson"), "{:?}", err.message);
    assert!(
        message.contains("could not evaluate these arguments"),
        "{:?}",
        err.message
    );
    assert!(message.contains("factorial"), "{:?}", err.message);

    // Worker survives both kinds of errors.
    let r = eval_input(&mut worker, "2+2", false);
    assert!(r.ok, "worker should survive: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));
}
