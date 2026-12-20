use crate::support::*;
use localcas::sage::protocol::EvalKind;

#[test]
fn complex_numbers_and_phasors_acceptance_examples() {
    let mut worker = Worker::spawn();
    let mut next_id = 800;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    for (input, latex, text) in [
        ("(1 + 2i) * (3 - i)", "5 i + 5", "5*I + 5"),
        ("abs(3 + 4i)", "5", "5"),
        ("exp(i*pi)", "-1", "-1"),
        ("arg(i)", r"\frac{1}{2} \, \pi", "1/2*pi"),
        (
            "arg(3 + 4i)",
            r"\arctan\left(\frac{4}{3}\right)",
            "arctan(4/3)",
        ),
        ("conjugate(3 + 4i)", "-4 i + 3", "-4*I + 3"),
        ("conj(3 + 4i)", "-4 i + 3", "-4*I + 3"),
        ("re(3 + 4i)", "3", "3"),
        ("real_part(3 + 4i)", "3", "3"),
        ("im(3 + 4i)", "4", "4"),
        ("imag_part(3 + 4i)", "4", "4"),
        ("polar(2, pi/3)", r"i \, \sqrt{3} + 1", "I*sqrt(3) + 1"),
        ("rect(2, pi/3)", r"i \, \sqrt{3} + 1", "I*sqrt(3) + 1"),
        (
            "exp(i*theta)",
            r"e^{\left(i \, \theta\right)}",
            "e^(I*theta)",
        ),
        (
            "polar(2, theta)",
            r"2 \, e^{\left(i \, \theta\right)}",
            "2*e^(I*theta)",
        ),
        (
            "rect(2, theta)",
            r"2 \, \cos\left(\theta\right) + 2 i \, \sin\left(\theta\right)",
            "2*cos(theta) + 2*I*sin(theta)",
        ),
        ("arg(x + I)", r"{\rm arg}\left(x + i\right)", "arg(x + I)"),
        ("i^2", "-1", "-1"),
        ("I^2", "-1", "-1"),
    ] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(r.latex.as_deref(), Some(latex), "{input}");
        assert_eq!(r.text.as_deref(), Some(text), "{input}");
    }

    // Friendly lowering maps lowercase i to I; direct worker code `I**2` and
    // lowercased autovar `i**2` remain distinct (the latter is covered above).
    let r = expect_result(worker.eval(830, EvalKind::Expression, "I**2"));
    assert!(r.ok, "I**2 failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("-1"));

    // Declared symbolic constants stay symbolic in complex expressions.
    let r = assign_friendly(&mut worker, 831, "phi = const", "phi");
    assert!(r.ok, "assign phi failed: {:?}", r.error);
    for (id, input, latex, text) in [
        (
            832,
            "exp(i*phi)",
            r"e^{\left(i \, \phi\right)}",
            "e^(I*phi)",
        ),
        (
            833,
            "polar(2, phi)",
            r"2 \, e^{\left(i \, \phi\right)}",
            "2*e^(I*phi)",
        ),
        (
            834,
            "rect(phi, theta)",
            r"\phi \cos\left(\theta\right) + i \, \phi \sin\left(\theta\right)",
            "phi*cos(theta) + I*phi*sin(theta)",
        ),
        (
            835,
            "conjugate(phi + i)",
            r"\overline{\phi} - i",
            "conjugate(phi) - I",
        ),
    ] {
        let r = expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)));
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(r.latex.as_deref(), Some(latex), "{input}");
        assert_eq!(r.text.as_deref(), Some(text), "{input}");
    }

    // Wrong operand types and helper arity get friendly ValueErrors, not raw
    // tracebacks, and the worker remains usable afterward.
    for (id, input, needles) in [
        (840, "arg([1,2])", &["arg", "scalar"][..]),
        (
            841,
            "real_part([[1,2],[3,4]])",
            &["real_part", "scalar"][..],
        ),
        (842, "conjugate([1,2])", &["conjugate", "scalar"][..]),
        (843, "imag_part([1,2])", &["imag_part", "scalar"][..]),
    ] {
        let r = expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)));
        assert!(!r.ok, "{input} should fail with a friendly error");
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

    // Direct friendly-worker calls bypassing parser arity still get a friendly
    // ValueError from the helper wrappers.
    let r = expect_result(worker.eval(844, EvalKind::Expression, "conjugate(1, 2)"));
    assert!(!r.ok, "conjugate(1, 2) should fail");
    let err = r.error.expect("missing error");
    assert_eq!(err.kind, "ValueError");
    assert!(
        err.message.to_lowercase().contains("conjugate")
            && err.message.to_lowercase().contains("argument"),
        "{:?}",
        err.message
    );

    // Phasor helpers validate scalar operands at runtime (e.g. values from
    // session assignments), giving friendly ValueErrors instead of raw
    // tracebacks or silent componentwise vector results.
    let r = assign_friendly(&mut worker, 846, "v = [1, 2]", "v");
    assert!(r.ok, "assign v failed: {:?}", r.error);
    let r = assign_friendly(&mut worker, 847, "M = [[1, 2], [3, 4]]", "M");
    assert!(r.ok, "assign M failed: {:?}", r.error);
    for (id, input, helper, kind) in [
        (848, "polar(v, pi/3)", "polar", "vector"),
        (849, "polar(2, v)", "polar", "vector"),
        (850, "rect(v, pi/3)", "rect", "vector"),
        (851, "rect(2, v)", "rect", "vector"),
        (852, "polar(M, 1)", "polar", "matrix"),
        (853, "rect(1, M)", "rect", "matrix"),
    ] {
        let r = expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)));
        assert!(!r.ok, "{input} should fail with a friendly error");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        let message = err.message.to_lowercase();
        assert!(
            message.contains(helper) && message.contains("scalar") && message.contains(kind),
            "{input}: {:?}",
            err.message
        );
    }

    // List and equation operands are rejected too; direct helper calls cover
    // runtime values whose friendly syntax is not a bare literal.
    for (id, input, helper, kind) in [
        (854, "__localcas_polar__([1,2], 1)", "polar", "list"),
        (855, "__localcas_rect__(1, [1,2])", "rect", "list"),
        (856, "__localcas_polar__(1, x == 1)", "polar", "equation"),
        (857, "__localcas_rect__(x == 1, 1)", "rect", "equation"),
    ] {
        let r = expect_result(worker.eval(id, EvalKind::Expression, input));
        assert!(!r.ok, "{input} should fail with a friendly error");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        let message = err.message.to_lowercase();
        assert!(
            message.contains(helper) && message.contains("scalar") && message.contains(kind),
            "{input}: {:?}",
            err.message
        );
    }

    // Malformed phasor arity and literal vector/matrix operands are rejected
    // by the parser before the worker.
    assert!(localcas::mathlang::compile("polar(2)").is_err());
    assert!(localcas::mathlang::compile("conjugate(1, 2)").is_err());
    for input in [
        "polar([1,2], pi/3)",
        "polar(2, [1,2])",
        "rect([1,2], pi/3)",
        "rect(2, [1,2])",
        "polar([[1,2],[3,4]], 1)",
        "rect(1, [[1,2],[3,4]])",
    ] {
        assert!(
            localcas::mathlang::compile(input).is_err(),
            "{input} should be rejected at parse time"
        );
    }

    let r = expect_result(worker.eval(858, EvalKind::Expression, "2+2"));
    assert!(r.ok, "worker should remain usable: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));
}

#[test]
fn raw_var_i_escape_creates_symbolic_i_while_friendly_i_stays_imaginary() {
    let mut worker = Worker::spawn();

    let r = expect_result(worker.eval(900, EvalKind::Expression, &friendly_code("i^2")));
    assert!(r.ok, "friendly i^2 failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("-1"));

    let compiled = localcas::mathlang::compile("sage: var('i')").expect("raw sage compile");
    assert_eq!(compiled.sage_code, "var('i')");
    assert_eq!(compiled.kind, localcas::mathlang::CalculationKind::RawSage);
    let r = expect_result(worker.eval(901, EvalKind::Raw, &compiled.sage_code));
    assert!(r.ok, "sage: var('i') failed: {:?}", r.error);

    let r = expect_result(worker.eval(902, EvalKind::Raw, "i**2"));
    assert!(r.ok, "raw i**2 failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("i^{2}"));

    let r = expect_result(worker.eval(903, EvalKind::Expression, &friendly_code("i^2")));
    assert!(r.ok, "friendly i^2 after raw var failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("-1"));

    let r = expect_result(worker.eval(904, EvalKind::Expression, &friendly_code("i(theta)")));
    assert!(r.ok, "friendly i(theta) failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"i \, \theta"));

    let r = expect_result(worker.eval(905, EvalKind::Expression, &friendly_code("I(2)")));
    assert!(r.ok, "friendly I(2) failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("2 i"));

    let r =
        expect_result(worker.eval(906, EvalKind::Expression, &friendly_code("exp(i(omega*t))")));
    assert!(r.ok, "friendly exp(i(omega*t)) failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("e^(I*omega*t)"));
}
