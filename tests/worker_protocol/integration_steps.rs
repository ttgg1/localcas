use crate::support::*;
use localcas::sage::protocol::{EvalKind, Request};

fn assert_aligned_latex(latex: &str, input: &str) {
    assert!(
        latex.starts_with("\\begin{aligned}"),
        "{input}: LaTeX must start with aligned environment: {latex:?}"
    );
    assert!(
        latex.ends_with("\\end{aligned}"),
        "{input}: LaTeX must end with aligned environment: {latex:?}"
    );
    assert!(
        latex.contains("\\\\"),
        "{input}: aligned LaTeX needs row breaks: {latex:?}"
    );
    assert!(
        latex.contains("\\text{Step 1:"),
        "{input}: aligned LaTeX missing step label row: {latex:?}"
    );
}

#[test]
fn integration_steps_covers_rule_families_and_rendering() {
    let mut worker = Worker::spawn();
    let mut next_id = 3000u64;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    for (input, labels, text_needles, latex_needles) in [
        (
            "steps(int x^2 dx)",
            &["Power rule"][..],
            &[
                "Integrand: x^2",
                "Antiderivative: x^3/3",
                "Result: x^3/3 + C",
            ][..],
            &["\\int", "x^{2}", "\\frac{1}{3} \\, x^{3}", "C"][..],
        ),
        (
            "steps(int sin(x) dx)",
            &["Sine rule"][..],
            &["Antiderivative: -cos(x)", "Result: -cos(x) + C"][..],
            &["\\sin", "\\cos\\left(x\\right)", "C"][..],
        ),
        (
            "steps(int 1/x dx)",
            &["Reciprocal rule"][..],
            &["Antiderivative: log(x)", "Result: log(x) + C"][..],
            &["\\log\\left(x\\right)", "C"][..],
        ),
        (
            "steps(int x*exp(x) dx)",
            &["Integration by parts", "u = x", "dv = exp(x)"][..],
            &["x*exp(x)", "Result:", "+ C"][..],
            &["Integration by parts", "e^{x}", "C"][..],
        ),
        (
            "steps(int exp(2*x + 1) dx)",
            &["Substitution", "u = 1 + 2*x"][..],
            &["Result: exp(1 + 2*x)/2 + C"][..],
            &["Substitution", "e^{", "C"][..],
        ),
        (
            "steps(int tan(x) dx)",
            &["Rewrite", "sin(x)/cos(x)"][..],
            &["Antiderivative: -log(cos(x))", "Result: -log(cos(x)) + C"][..],
            &["Rewrite", "\\log", "C"][..],
        ),
        (
            "steps(int exp(x)*sin(x) dx)",
            &["Integration by parts", "cyclic"][..],
            &["exp(x)*sin(x)/2", "Result:", "+ C"][..],
            &["\\sin", "\\cos", "C"][..],
        ),
        (
            "steps(int 1/(1+x^2) dx)",
            &["Arctan rule"][..],
            &["Antiderivative: arctan(x)", "Result: arctan(x) + C"][..],
            &["\\arctan", "C"][..],
        ),
        (
            "steps(int exp(-x^2) dx)",
            &["Error function rule"][..],
            &[
                "Antiderivative: sqrt(pi)*erf(x)/2",
                "Result: sqrt(pi)*erf(x)/2 + C",
            ][..],
            &["\\operatorname{erf}", "C"][..],
        ),
    ] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        let text = r
            .text
            .as_deref()
            .unwrap_or_else(|| panic!("{input}: missing text"));
        let latex = r
            .latex
            .as_deref()
            .unwrap_or_else(|| panic!("{input}: missing latex"));
        assert!(
            text.lines().count() >= 4,
            "{input}: expected multi-line text, got {text:?}"
        );
        for needle in ["Step 1:", "Integrand:", "Antiderivative:", "Result:"] {
            assert!(
                text.contains(needle),
                "{input}: text missing {needle:?}: {text:?}"
            );
        }
        for needle in labels.iter().chain(text_needles.iter()) {
            assert!(
                text.contains(needle),
                "{input}: text missing {needle:?}: {text:?}"
            );
        }
        assert!(
            !text.contains("_u"),
            "{input}: internal _u symbol leaked into text: {text:?}"
        );
        assert_aligned_latex(latex, input);
        for needle in latex_needles {
            assert!(
                latex.contains(needle),
                "{input}: latex missing {needle:?}: {latex:?}"
            );
        }
    }
}

#[test]
fn integration_steps_evaluates_definite_bounds_and_symbolic_bounds() {
    let mut worker = Worker::spawn();
    let mut next_id = 3100u64;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    for (input, text_needles, latex_needles) in [
        (
            "steps(int 0..1 x^2 dx)",
            &["Evaluate", "Result: 1/3"][..],
            &["\\frac{1}{3}", "Evaluate"][..],
        ),
        (
            "steps(int sin(x) dx, x=0..pi)",
            &["Result: 2"][..],
            &["2"][..],
        ),
        ("steps(int 0..2 x dx)", &["Result: 2"][..], &["2"][..]),
        (
            "steps(int x^2 dx, x=1..2)",
            &["Result: 7/3"][..],
            &["\\frac{7}{3}"][..],
        ),
        (
            "steps(int a..b x^2 dx)",
            &["b^3", "a^3", "Result:"][..],
            &["b^{3}", "a^{3}"][..],
        ),
    ] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        let text = r
            .text
            .as_deref()
            .unwrap_or_else(|| panic!("{input}: missing text"));
        let latex = r
            .latex
            .as_deref()
            .unwrap_or_else(|| panic!("{input}: missing latex"));
        for needle in text_needles {
            assert!(
                text.contains(needle),
                "{input}: text missing {needle:?}: {text:?}"
            );
        }
        assert_aligned_latex(latex, input);
        for needle in latex_needles {
            assert!(
                latex.contains(needle),
                "{input}: latex missing {needle:?}: {latex:?}"
            );
        }
    }
}

#[test]
fn integration_steps_support_assignments_replay_and_worker_survival() {
    let mut worker = Worker::spawn();
    let mut next_id = 3200u64;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    // Session assignments feed the integrand as ordinary values.
    let r = assign_friendly(&mut worker, 3250, "a = 5", "a");
    assert!(r.ok, "assigning a failed: {:?}", r.error);
    let r = eval(&mut worker, "steps(int a*x dx)");
    assert!(r.ok, "steps with assigned scalar failed: {:?}", r.error);
    let text = r.text.as_deref().expect("steps text");
    assert!(text.contains("5*x^2/2"), "{text:?}");
    assert!(text.contains("+ C"), "{text:?}");

    // Assigning a steps result and formatting it later uses the dedicated
    // result formatter.
    let assigned = assign_friendly(&mut worker, 3251, "s = steps(int x^2 dx)", "s");
    assert!(assigned.ok, "assigning steps failed: {:?}", assigned.error);
    let baseline_text = assigned.text.clone().expect("assigned steps text");
    let baseline_latex = assigned.latex.clone().expect("assigned steps latex");
    assert!(baseline_text.contains("x^3/3 + C"), "{baseline_text:?}");
    assert_aligned_latex(&baseline_latex, "assigned steps");
    let r = eval(&mut worker, "s");
    assert!(r.ok, "evaluating assigned steps failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some(baseline_text.as_str()));
    assert_eq!(r.latex.as_deref(), Some(baseline_latex.as_str()));

    // Replaying an assignment with free symbols works on a fresh worker in
    // strict replay mode.
    let mut replay_worker = Worker::spawn();
    let response = replay_worker.send(&Request::Eval {
        id: 3260,
        kind: EvalKind::Assignment,
        code: friendly_code("s = steps(int x^2 dx)"),
        name: Some("s".into()),
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: true,
    });
    let replay = expect_result(response);
    assert!(replay.ok, "replay assignment failed: {:?}", replay.error);
    let r = expect_result(replay_worker.eval(3261, EvalKind::Expression, &friendly_code("s")));
    assert!(r.ok, "evaluating replayed steps failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some(baseline_text.as_str()));
    assert_eq!(r.latex.as_deref(), Some(baseline_latex.as_str()));

    let mut replay_expr_worker = Worker::spawn();
    let response = replay_expr_worker.send(&Request::Eval {
        id: 3262,
        kind: EvalKind::Expression,
        code: friendly_code("steps(int x^2 dx)"),
        name: None,
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: true,
    });
    let replay_expr = expect_result(response);
    assert!(
        replay_expr.ok,
        "replay expression failed: {:?}",
        replay_expr.error
    );
    assert_eq!(replay_expr.text.as_deref(), Some(baseline_text.as_str()));

    // Unsupported integrands give friendly errors without Traceback or
    // killing the worker.
    let r = eval(&mut worker, "steps(int x^x dx)");
    assert!(!r.ok, "unsupported integrand should fail");
    let err = r.error.expect("missing unsupported error");
    assert_eq!(err.kind, "ValueError", "{err:?}");
    for needle in ["steps(...) could not", "try int(...)", "simplify"] {
        assert!(
            err.message.contains(needle),
            "unsupported error missing {needle:?}: {:?}",
            err.message
        );
    }
    assert!(!err.message.contains("Traceback"), "{}", err.message);
    let r = eval(&mut worker, "steps(int x^2 dx)");
    assert!(r.ok, "worker failed after unsupported input: {:?}", r.error);

    // Non-scalar integrands and unit-bearing inputs/unit symbols are rejected
    // politely and the worker survives.
    let r = assign_friendly(&mut worker, 3252, "v = [1, 2]", "v");
    assert!(r.ok);
    let r = eval(&mut worker, "steps(int v dx)");
    assert!(!r.ok, "vector integrand should fail");
    let err = r.error.expect("missing vector error");
    assert_eq!(err.kind, "ValueError", "{err:?}");
    for needle in ["steps", "scalar", "vector"] {
        assert!(
            err.message.contains(needle),
            "vector error missing {needle:?}: {:?}",
            err.message
        );
    }
    assert!(!err.message.contains("Traceback"), "{}", err.message);

    for (input, unit_needles) in [
        ("steps(int 5 m dx)", &["steps", "unit"][..]),
        ("steps(int x * unit(m) dx)", &["steps", "unit"][..]),
        ("steps(int 1/(1+x^2) dx, x=0..2 m)", &["steps", "unit"][..]),
    ] {
        let r = eval(&mut worker, input);
        assert!(!r.ok, "{input} should reject units");
        let err = r.error.expect("missing unit error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        for needle in unit_needles {
            assert!(
                err.message.contains(needle),
                "{input}: error missing {needle:?}: {:?}",
                err.message
            );
        }
        assert!(
            !err.message.contains("Traceback"),
            "{input}: {}",
            err.message
        );
    }

    let r = eval(&mut worker, "steps(int 1/x dx, x=0..1)");
    assert!(!r.ok, "divergent bounds should fail");
    let err = r.error.expect("missing divergent error");
    assert_eq!(err.kind, "ValueError", "{err:?}");
    for needle in ["steps", "could not evaluate", "bounds", "divergent"] {
        assert!(
            err.message.contains(needle),
            "divergent error missing {needle:?}: {:?}",
            err.message
        );
    }
    assert!(!err.message.contains("Traceback"), "{}", err.message);

    let r = eval(&mut worker, "steps(int 0..1 x^2 dx)");
    assert!(r.ok, "worker failed after error paths: {:?}", r.error);
    assert!(r
        .text
        .as_deref()
        .unwrap_or_default()
        .contains("Result: 1/3"));

    // Declared symbolic constants stay symbolic in integrands.
    let r = assign_friendly(&mut worker, 3253, "phi = const", "phi");
    assert!(r.ok, "declaring phi failed: {:?}", r.error);
    let r = eval(&mut worker, "steps(int phi*x dx)");
    assert!(
        r.ok,
        "steps with declared symbolic constant failed: {:?}",
        r.error
    );
    let text = r.text.as_deref().expect("steps text");
    assert!(text.contains("phi"), "{text:?}");
    assert!(text.contains("x^2"), "{text:?}");
    assert!(text.contains("+ C"), "{text:?}");
    assert!(
        r.latex.as_deref().unwrap_or_default().contains("\\phi"),
        "{:?}",
        r.latex
    );
}
