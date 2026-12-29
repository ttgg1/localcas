use crate::support::*;
use localcas::sage::protocol::{EvalKind, Request};

#[test]
fn friendly_free_variables_shadow_sage_builtin_names() {
    let mut worker = Worker::spawn();

    // `n` is a Sage builtin (numerical_approx), but in friendly input it is a
    // free symbolic variable, e.g. in `sum 1/n^2, n=1..inf`.
    let r = expect_result(worker.eval(20, EvalKind::Expression, "sum(1/n**2, n, 1, oo)"));
    assert!(r.ok, "sum with n failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"\frac{1}{6} \, \pi^{2}"));

    let r = expect_result(worker.eval(21, EvalKind::Expression, "product(n, n, 1, 5)"));
    assert!(r.ok, "product with n failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("120"));

    // Other single-letter / Greek names that collide with sage.all attributes
    // are symbolic variables too. This direct worker code bypasses friendly
    // lowering, so lowercase `i` stays a free symbolic variable here; friendly
    // input lowers `i`/`I` to Sage `I` (covered by the complex tests below).
    let r = expect_result(worker.eval(22, EvalKind::Expression, "i**2"));
    assert!(r.ok, "i**2 failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("i^{2}"));

    let r = expect_result(worker.eval(23, EvalKind::Expression, "r**2"));
    assert!(r.ok, "r**2 failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("r^{2}"));

    // Friendly assignments still shadow free variables, and raw Sage keeps
    // working in the shared namespace (including variables defined by raw).
    let response = worker.send(&Request::Eval {
        id: 24,
        kind: EvalKind::Assignment,
        code: "5".into(),
        name: Some("a".into()),
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: false,
    });
    let r = expect_result(response);
    assert!(r.ok, "assignment failed: {:?}", r.error);
    let r = expect_result(worker.eval(25, EvalKind::Expression, "a**2"));
    assert!(r.ok, "a**2 failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("25"));

    let r = expect_result(worker.eval(26, EvalKind::Raw, "rawvar = 7"));
    assert!(r.ok, "raw assignment failed: {:?}", r.error);
    let r = expect_result(worker.eval(27, EvalKind::Expression, "rawvar**2"));
    assert!(r.ok, "rawvar**2 failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("49"));

    let r = expect_result(worker.eval(28, EvalKind::Raw, "factor(x^2 - 1)"));
    assert!(r.ok, "raw factor failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(r"{\left(x + 1\right)} {\left(x - 1\right)}")
    );
}

#[test]
fn raw_assignment_before_error_remains_visible_to_friendly_input() {
    let mut worker = Worker::spawn();

    // Raw code may mutate the shared namespace and then raise; the mutation
    // still happened and must stay visible to friendly input.
    let r = expect_result(worker.eval(30, EvalKind::Raw, "rawerr = 7; 1/0"));
    assert!(
        !r.ok,
        "raw code after assignment should still report the error"
    );
    let err = r.error.expect("raw error must include details");
    assert_eq!(err.kind, "ZeroDivisionError");

    let r = expect_result(worker.eval(31, EvalKind::Expression, "rawerr**2"));
    assert!(r.ok, "rawerr**2 failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("49"));

    // Reassigning a name that collides with a sage.all attribute before an
    // error must also stay user-owned in friendly evaluation.
    let r = expect_result(worker.eval(32, EvalKind::Raw, "n = 5; 1/0"));
    assert!(!r.ok, "raw code should report the error");
    let err = r.error.expect("raw error must include details");
    assert_eq!(err.kind, "ZeroDivisionError");

    let r = expect_result(worker.eval(33, EvalKind::Expression, "n**2"));
    assert!(r.ok, "n**2 failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("25"));
}

#[test]
fn one_argument_solve_requires_a_single_free_variable() {
    let mut worker = Worker::spawn();
    let code = |input: &str| {
        localcas::mathlang::compile(input)
            .unwrap_or_else(|diags| panic!("compile {input:?} failed: {diags:?}"))
            .sage_code
    };

    // Inferred single free variable works.
    let r = expect_result(worker.eval(60, EvalKind::Expression, &code("solve(x^2 = 4)")));
    assert!(r.ok, "solve(x^2 = 4) failed: {:?}", r.error);
    assert!(r.latex.is_some());

    // Explicit variable form works.
    let r = expect_result(worker.eval(61, EvalKind::Expression, &code("solve(x^2 = 4, x)")));
    assert!(r.ok, "solve(x^2 = 4, x) failed: {:?}", r.error);
    assert!(r.latex.is_some());

    // Multiple free symbols without an explicit solve variable is a friendly
    // error instead of Sage's parametric `r1` output.
    let r = expect_result(worker.eval(62, EvalKind::Expression, &code("solve(x + y = 1)")));
    assert!(
        !r.ok,
        "multivariate solve(eq) must fail with a friendly diagnostic, got {:?}",
        r.latex
    );
    let err = r
        .error
        .expect("multivariate solve must include error details");
    assert!(
        err.message.contains("free variable") && err.message.contains("explicitly"),
        "unexpected solve diagnostic: {}",
        err.message
    );
    let r = expect_result(worker.eval(63, EvalKind::Expression, &code("solve(x + y = 1, x)")));
    assert!(
        r.ok,
        "explicit multivariate solve(eq, x) remains available: {:?}",
        r.error
    );

    // Assigned coefficients are values, not free symbols: after `a = 5`,
    // solve(a*x^2 = 4) has exactly one free symbol (x).
    let response = worker.send(&Request::Eval {
        id: 64,
        kind: EvalKind::Assignment,
        code: "5".into(),
        name: Some("a".into()),
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: false,
    });
    let r = expect_result(response);
    assert!(r.ok, "assignment a=5 failed: {:?}", r.error);
    let r = expect_result(worker.eval(65, EvalKind::Expression, &code("solve(a*x^2 = 4)")));
    assert!(r.ok, "solve(a*x^2 = 4) with a=5 failed: {:?}", r.error);
    assert!(r.latex.is_some());
}

#[test]
fn taylor_expansions_default_order_and_explicit_forms() {
    let mut worker = Worker::spawn();
    let code = |input: &str| {
        localcas::mathlang::compile(input)
            .unwrap_or_else(|diags| panic!("compile {input:?} failed: {diags:?}"))
            .sage_code
    };

    // Single-argument form infers x and expands as a degree-3 Maclaurin series.
    let r = expect_result(worker.eval(110, EvalKind::Expression, &code("taylor(sin(x))")));
    assert!(r.ok, "taylor(sin(x)) failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"-\frac{1}{6} \, x^{3} + x"));
    assert_eq!(r.text.as_deref(), Some("-1/6*x^3 + x"));

    // Explicit point defaults to order 3.
    let r = expect_result(worker.eval(111, EvalKind::Expression, &code("taylor(ln(x), x=1)")));
    assert!(r.ok, "taylor(ln(x), x=1) failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(
            r"\frac{1}{3} \, {\left(x - 1\right)}^{3} - \frac{1}{2} \, {\left(x - 1\right)}^{2} + x - 1"
        )
    );

    // Explicit order 5 gives a degree-5 Maclaurin polynomial.
    let r = expect_result(worker.eval(112, EvalKind::Expression, &code("taylor(exp(x), x=0, 5)")));
    assert!(r.ok, "taylor(exp(x), x=0, 5) failed: {:?}", r.error);
    let latex = r.latex.as_deref().expect("degree-5 taylor latex");
    assert_eq!(
        latex,
        r"\frac{1}{120} \, x^{5} + \frac{1}{24} \, x^{4} + \frac{1}{6} \, x^{3} + \frac{1}{2} \, x^{2} + x + 1"
    );
    assert!(latex.contains("x^{5}"));

    // Declared symbolic constants stay symbolic in the expansion.
    let compiled = localcas::mathlang::compile("phi = const").unwrap();
    let r = expect_result(worker.send(&Request::Eval {
        id: 113,
        kind: EvalKind::Assignment,
        code: compiled.sage_code,
        name: Some("phi".into()),
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: false,
    }));
    assert!(r.ok, "constant declaration failed: {:?}", r.error);
    let r = expect_result(worker.eval(
        114,
        EvalKind::Expression,
        &code("taylor(sin(phi*x), x=0, 3)"),
    ));
    assert!(r.ok, "taylor(sin(phi*x), x=0, 3) failed: {:?}", r.error);
    assert_eq!(
        r.latex.as_deref(),
        Some(r"-\frac{1}{6} \, \phi^{3} x^{3} + \phi x")
    );
    assert!(r.latex.as_deref().unwrap().contains(r"\phi"));

    // Multi-free-variable single-argument form is a friendly error, not a
    // parametric or arbitrary expansion.
    let r = expect_result(worker.eval(115, EvalKind::Expression, &code("taylor(x*y)")));
    assert!(
        !r.ok,
        "taylor(x*y) must fail with a friendly diagnostic, got {:?}",
        r.latex
    );
    let err = r.error.expect("taylor(x*y) must include error details");
    assert_eq!(err.kind, "ValueError");
    assert!(
        err.message.contains("free variable")
            && err.message.contains("found 2 free variables")
            && err.message.contains("Pass it explicitly"),
        "unexpected taylor diagnostic: {}",
        err.message
    );

    let r = expect_result(worker.eval(116, EvalKind::Expression, &code("taylor(2)")));
    assert!(!r.ok, "taylor(2) must fail without a free variable");
    let err = r.error.expect("taylor(2) must include error details");
    assert_eq!(err.kind, "ValueError");
    assert!(
        err.message.contains("found no free variables")
            && err.message.contains("Pass it explicitly"),
        "unexpected taylor diagnostic: {}",
        err.message
    );

    // Explicit variable still supports expressions with several symbols.
    let r = expect_result(worker.eval(117, EvalKind::Expression, &code("taylor(x*y, x=0, 1)")));
    assert!(
        r.ok,
        "explicit multivariate taylor(x*y, x=0, 1) should work: {:?}",
        r.error
    );
    let latex = r
        .latex
        .as_deref()
        .expect("explicit multivariate taylor latex");
    assert!(latex.contains('x') && latex.contains('y'), "latex: {latex}");
}

#[test]
fn symbolic_constants_remain_symbolic_through_calculus() {
    let mut worker = Worker::spawn();

    let response = worker.send(&Request::Eval {
        id: 90,
        kind: EvalKind::Assignment,
        code: "var('phi')".into(),
        name: Some("phi".into()),
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: false,
    });
    let r = expect_result(response);
    assert!(r.ok, "constant declaration failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"\phi"));

    let r = expect_result(worker.eval(91, EvalKind::Expression, "diff(phi*x**2, x)"));
    assert!(r.ok, "derivative with phi failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"2 \, \phi x"));
    assert_eq!(r.text.as_deref(), Some("2*phi*x"));

    let r = expect_result(worker.eval(92, EvalKind::Expression, "integrate(phi*x, x)"));
    assert!(r.ok, "integral with phi failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"\frac{1}{2} \, \phi x^{2}"));
    assert_eq!(r.text.as_deref(), Some("1/2*phi*x^2"));

    let r = expect_result(worker.eval(93, EvalKind::Expression, "limit(phi*sin(x)/x, x=0)"));
    assert!(r.ok, "limit with phi failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"\phi"));
    assert_eq!(r.text.as_deref(), Some("phi"));

    // Strict replay restores the constant from var('phi') without autovars.
    let mut replay_worker = Worker::spawn();
    let response = replay_worker.send(&Request::Eval {
        id: 94,
        kind: EvalKind::Assignment,
        code: "var('phi')".into(),
        name: Some("phi".into()),
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: true,
    });
    let r = expect_result(response);
    assert!(
        r.ok,
        "strict replay of constant declaration failed: {:?}",
        r.error
    );
    let r = expect_result(replay_worker.eval(95, EvalKind::Expression, "diff(phi*x**2, x)"));
    assert!(r.ok, "replayed constant lookup failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"2 \, \phi x"));
}

#[test]
fn rejected_reserved_constant_declarations_cannot_reach_the_worker_session() {
    let mut worker = Worker::spawn();

    for input in [
        "var = const",
        "N = const",
        "diff = const",
        "integrate = const",
        "limit = const",
        "product = const",
        "__builtins__ = const",
        "__localcas_solve_auto__ = const",
    ] {
        let err = localcas::mathlang::compile(input).unwrap_err();
        assert!(
            err[0].message.contains("built-in or reserved"),
            "{input}: {:?}",
            err[0].message
        );
    }

    // The rejected declarations never reach the worker, so its friendly
    // built-ins and internal helpers remain intact.
    let r = expect_result(worker.eval(100, EvalKind::Expression, "diff(x**3, x)"));
    assert!(
        r.ok,
        "diff failed after rejected declarations: {:?}",
        r.error
    );
    assert_eq!(r.text.as_deref(), Some("3*x^2"));
    let r = expect_result(worker.eval(101, EvalKind::Expression, "N(pi, digits=5)"));
    assert!(r.ok, "N failed after rejected declarations: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("3.1416"));

    // A valid symbolic constant declaration still works normally.
    let compiled = localcas::mathlang::compile("phi = const").unwrap();
    let response = worker.send(&Request::Eval {
        id: 102,
        kind: EvalKind::Assignment,
        code: compiled.sage_code,
        name: Some("phi".into()),
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: false,
    });
    let r = expect_result(response);
    assert!(r.ok, "valid constant declaration failed: {:?}", r.error);
}

#[test]
fn replay_mode_is_strict_and_does_not_autocreate_symbolic_variables() {
    let mut worker = Worker::spawn();

    let r = expect_result(worker.send(&Request::Eval {
        id: 80,
        kind: EvalKind::Assignment,
        code: "5".into(),
        name: Some("replayed".into()),
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: true,
    }));
    assert!(
        r.ok,
        "strict replay of literal assignment failed: {:?}",
        r.error
    );
    let r = expect_result(worker.eval(81, EvalKind::Expression, "replayed**2"));
    assert!(r.ok, "replayed assignment missing: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("25"));

    // Strict assignment replay must fail loudly on a missing dependency
    // instead of silently auto-creating a symbolic variable.
    let r = expect_result(worker.send(&Request::Eval {
        id: 82,
        kind: EvalKind::Assignment,
        code: "ghostvar + 1".into(),
        name: Some("bad_assignment".into()),
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: true,
    }));
    assert!(
        !r.ok,
        "strict assignment replay must not auto-create ghostvar"
    );
    let err = r.error.expect("replay failure must include error");
    assert_eq!(err.kind, "NameError");
    assert!(err.message.contains("ghostvar"));

    // Strict raw replay has the same no-autovar guarantee.
    let r = expect_result(worker.send(&Request::Eval {
        id: 83,
        kind: EvalKind::Raw,
        code: "ghost_rawvar + 1".into(),
        name: None,
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: true,
    }));
    assert!(!r.ok, "strict raw replay must not auto-create ghost_rawvar");
    let err = r.error.expect("raw replay failure must include error");
    assert_eq!(err.kind, "NameError");
    assert!(err.message.contains("ghost_rawvar"));

    // Strict raw replay still restores definitions in the shared namespace.
    let r = expect_result(worker.send(&Request::Eval {
        id: 84,
        kind: EvalKind::Raw,
        code: "replayed_raw = 4".into(),
        name: None,
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: true,
    }));
    assert!(r.ok, "strict raw replay failed: {:?}", r.error);
    let r = expect_result(worker.eval(85, EvalKind::Expression, "replayed_raw**2"));
    assert!(r.ok, "replayed raw variable missing: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("16"));

    let r = expect_result(worker.eval(86, EvalKind::Expression, "2+2"));
    assert!(
        r.ok,
        "worker should remain usable after replay failures: {:?}",
        r.error
    );
}

#[test]
fn solve_single_equation_rejects_assigned_and_invalid_variables() {
    let mut worker = Worker::spawn();
    let r = assign_friendly(&mut worker, 700, "vars = [x,y]", "vars");
    assert!(r.ok, "assign vars failed: {:?}", r.error);
    let r = assign_friendly(&mut worker, 701, "matrixvars = [[x,y]]", "matrixvars");
    assert!(r.ok, "assign matrixvars failed: {:?}", r.error);
    let r = assign_friendly(&mut worker, 702, "singlevec = [x]", "singlevec");
    assert!(r.ok, "assign singlevec failed: {:?}", r.error);
    let r = assign_friendly(&mut worker, 703, "scalarvars = 5", "scalarvars");
    assert!(r.ok, "assign scalarvars failed: {:?}", r.error);

    let mut next_id = 704;
    for input in [
        "solve(x = 1, vars)",
        "solve(x = 1, matrixvars)",
        "solve(x = 1, singlevec)",
        "solve(x = 1, scalarvars)",
        "solve(x = 1, 2)",
        "solve(x = 1, x + 1)",
    ] {
        let id = next_id;
        next_id += 1;
        let r = expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)));
        assert!(!r.ok, "{input} should fail with a friendly error");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        let message = err.message.to_lowercase();
        assert!(
            message.contains("solve")
                && message.contains("single variable")
                && message.contains("system"),
            "{input}: {:?}",
            err.message
        );
    }

    let r = expect_result(worker.eval(
        next_id,
        EvalKind::Expression,
        &friendly_code("solve(x = 1, x)"),
    ));
    assert!(r.ok, "valid single-variable solve failed: {:?}", r.error);
    let r = expect_result(worker.eval(next_id + 1, EvalKind::Expression, "2+2"));
    assert!(r.ok, "worker should remain usable: {:?}", r.error);
}
