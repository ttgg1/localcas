use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout};

use localcas::app::scheme::{plot_style, scheme_by_id, PlotStyle};
use localcas::render::decode_png;
use localcas::sage::interpreter::{discover_interpreter, spawn_worker};
use localcas::sage::protocol::{ErrorInfo, EvalKind, Request, Response};

fn has_exact_pixel(image: &localcas::render::DecodedImage, color: [u8; 3]) -> bool {
    image.rgba.as_chunks::<4>().0.iter().any(|pixel| {
        pixel[3] == 255 && pixel[0] == color[0] && pixel[1] == color[1] && pixel[2] == color[2]
    })
}

fn all_pixels_opaque(image: &localcas::render::DecodedImage) -> bool {
    image
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .all(|pixel| pixel[3] == 255)
}

struct Worker {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Worker {
    fn spawn() -> Self {
        let interp = discover_interpreter(None).unwrap_or_else(|err| {
            panic!("Sage-capable Python interpreter not found (Sage is expected here): {err}")
        });
        let mut child =
            spawn_worker(&interp).unwrap_or_else(|err| panic!("failed to spawn worker: {err}"));
        let stdin = child.stdin.take().expect("worker stdin is piped");
        let stdout = BufReader::new(child.stdout.take().expect("worker stdout is piped"));
        Self {
            child,
            stdin,
            stdout,
        }
    }

    fn send(&mut self, request: &Request) -> Response {
        let line = serde_json::to_string(request).expect("request serializes");
        writeln!(self.stdin, "{line}").expect("write request");
        self.stdin.flush().expect("flush request");
        let mut response_line = String::new();
        let read = self
            .stdout
            .read_line(&mut response_line)
            .expect("read response");
        assert!(read > 0, "worker closed stdout before responding");
        serde_json::from_str(response_line.trim_end())
            .unwrap_or_else(|err| panic!("invalid response line {response_line:?}: {err}"))
    }

    fn eval(&mut self, id: u64, kind: EvalKind, code: &str) -> Response {
        self.send(&Request::Eval {
            id,
            kind,
            code: code.to_string(),
            name: None,
            plot_path: None,
            plot_style: None,
            replay: false,
        })
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[derive(Debug)]
#[allow(dead_code)]
struct Outcome {
    id: u64,
    ok: bool,
    latex: Option<String>,
    text: Option<String>,
    stdout: String,
    stderr: String,
    image_path: Option<String>,
    error: Option<ErrorInfo>,
}

fn expect_result(response: Response) -> Outcome {
    match response {
        Response::Result {
            id,
            ok,
            latex,
            text,
            stdout,
            stderr,
            image_path,
            error,
        } => Outcome {
            id,
            ok,
            latex,
            text,
            stdout,
            stderr,
            image_path,
            error,
        },
        other => panic!("expected Result, got {other:?}"),
    }
}

#[test]
fn protocol_json_shapes_roundtrip() {
    let ping = Request::Ping { id: 1 };
    assert_eq!(
        serde_json::to_string(&ping).unwrap(),
        r#"{"type":"ping","id":1}"#
    );

    let eval = Request::Eval {
        id: 2,
        kind: EvalKind::Expression,
        code: "integrate(1/(1+x**2), x)".into(),
        name: None,
        plot_path: None,
        plot_style: None,
        replay: false,
    };
    assert_eq!(
        serde_json::to_string(&eval).unwrap(),
        r#"{"type":"eval","id":2,"kind":"expression","code":"integrate(1/(1+x**2), x)","name":null,"plot_path":null}"#
    );

    // Styled eval carries plot_style as data; requests without it still parse.
    let style = plot_style(&scheme_by_id("dark_laboratory"));
    let styled = Request::Eval {
        id: 3,
        kind: EvalKind::Plot,
        code: "plot(sin(x), (x, -5, 5))".into(),
        name: None,
        plot_path: Some("/tmp/plot.png".into()),
        plot_style: Some(style),
        replay: false,
    };
    let styled_json = serde_json::to_string(&styled).unwrap();
    assert!(styled_json.contains("\"plot_style\""));
    let parsed: Request = serde_json::from_str(&styled_json).unwrap();
    assert_eq!(parsed, styled);

    let legacy: Request = serde_json::from_str(
        r#"{"type":"eval","id":4,"kind":"plot","code":"plot(sin(x), (x, -5, 5))","name":null,"plot_path":null}"#,
    )
    .unwrap();
    assert_eq!(
        legacy,
        Request::Eval {
            id: 4,
            kind: EvalKind::Plot,
            code: "plot(sin(x), (x, -5, 5))".into(),
            name: None,
            plot_path: None,
            plot_style: None,
            replay: false,
        }
    );

    let pong: Response =
        serde_json::from_str(r#"{"type":"pong","id":1,"sage_version":"10.10"}"#).unwrap();
    assert_eq!(
        pong,
        Response::Pong {
            id: 1,
            sage_version: "10.10".into()
        }
    );

    for (kind, json) in [
        (EvalKind::Expression, r#""expression""#),
        (EvalKind::Assignment, r#""assignment""#),
        (EvalKind::Plot, r#""plot""#),
        (EvalKind::Raw, r#""raw""#),
    ] {
        assert_eq!(serde_json::to_string(&kind).unwrap(), json);
    }
}

#[test]
fn handshake_latex_plot_raw_error_and_stdout() {
    let mut worker = Worker::spawn();

    // ping -> ok Pong with non-empty sage_version
    match worker.send(&Request::Ping { id: 1 }) {
        Response::Pong { id, sage_version } => {
            assert_eq!(id, 1);
            assert!(!sage_version.is_empty(), "sage_version must be non-empty");
        }
        other => panic!("expected Pong, got {other:?}"),
    }

    // eval expression code "integrate(1/(1+x**2), x)" -> ok, latex == Some(r"\arctan\left(x\right)")
    let r = expect_result(worker.eval(2, EvalKind::Expression, "integrate(1/(1+x**2), x)"));
    assert_eq!(r.id, 2);
    assert!(r.ok, "integrate should succeed, error: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"\arctan\left(x\right)"));

    // eval assignment code "5" name Some("a") -> ok; then expression code "a**2" -> latex == Some("25")
    let response = worker.send(&Request::Eval {
        id: 3,
        kind: EvalKind::Assignment,
        code: "5".into(),
        name: Some("a".into()),
        plot_path: None,
        plot_style: None,
        replay: false,
    });
    let r = expect_result(response);
    assert_eq!(r.id, 3);
    assert!(r.ok, "assignment should succeed, error: {:?}", r.error);

    let r = expect_result(worker.eval(4, EvalKind::Expression, "a**2"));
    assert_eq!(r.id, 4);
    assert!(
        r.ok,
        "expression using assigned name should succeed, error: {:?}",
        r.error
    );
    assert_eq!(r.latex.as_deref(), Some("25"));

    // eval raw code "factor(x^2 - 1)" -> ok, latex is Some
    let r = expect_result(worker.eval(5, EvalKind::Raw, "factor(x^2 - 1)"));
    assert_eq!(r.id, 5);
    assert!(r.ok, "raw factor should succeed, error: {:?}", r.error);
    assert!(r.latex.is_some(), "raw factor should produce LaTeX");

    // eval plot code "plot(sin(x), (x, -5, 5))" with temp plot_path -> ok, image_path is Some and file starts with PNG magic bytes
    let plot_path =
        std::env::temp_dir().join(format!("localcas-worker-test-{}.png", std::process::id()));
    let _ = std::fs::remove_file(&plot_path);
    let response = worker.send(&Request::Eval {
        id: 6,
        kind: EvalKind::Plot,
        code: "plot(sin(x), (x, -5, 5))".into(),
        name: None,
        plot_path: Some(plot_path.to_string_lossy().into_owned()),
        plot_style: None,
        replay: false,
    });
    let r = expect_result(response);
    assert_eq!(r.id, 6);
    assert!(r.ok, "plot should succeed, error: {:?}", r.error);
    assert_eq!(
        r.image_path.as_deref(),
        Some(plot_path.to_string_lossy().as_ref())
    );
    let bytes = std::fs::read(&plot_path).expect("plot file should exist");
    assert!(
        bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "plot file should start with PNG magic bytes"
    );
    let _ = std::fs::remove_file(&plot_path);

    // eval raw code "print(\"hello\")" -> ok, stdout contains "hello"
    let r = expect_result(worker.eval(7, EvalKind::Raw, "print(\"hello\")"));
    assert_eq!(r.id, 7);
    assert!(r.ok, "raw print should succeed, error: {:?}", r.error);
    assert!(
        r.stdout.contains("hello"),
        "captured stdout was {:?}",
        r.stdout
    );
    assert!(
        r.latex.is_none() && r.text.is_none(),
        "raw statements returning None must not render a result: latex={:?} text={:?}",
        r.latex,
        r.text
    );

    // Raw assignments are statements too: no `None` result, only the namespace change.
    let r = expect_result(worker.eval(70, EvalKind::Raw, "raw_none_probe = 7"));
    assert!(r.ok, "raw assignment failed: {:?}", r.error);
    assert!(
        r.latex.is_none() && r.text.is_none(),
        "raw assignment must not show None as a result: latex={:?} text={:?}",
        r.latex,
        r.text
    );
    let r = expect_result(worker.eval(71, EvalKind::Expression, "raw_none_probe**2"));
    assert!(r.ok, "rawvar lookup failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("49"));

    // eval expression code "1/0" -> ok == false, error.kind == "ZeroDivisionError"
    let r = expect_result(worker.eval(8, EvalKind::Expression, "1/0"));
    assert_eq!(r.id, 8);
    assert!(!r.ok, "1/0 should fail");
    let error = r.error.expect("failed eval must include error");
    assert_eq!(error.kind, "ZeroDivisionError");

    // follow-up expression code "2+2" -> ok, latex == Some("4") // worker survived error
    let r = expect_result(worker.eval(9, EvalKind::Expression, "2+2"));
    assert_eq!(r.id, 9);
    assert!(r.ok, "worker should survive errors, error: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));
}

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
        replay: true,
    }));
    assert!(!r.ok, "strict replay must reject unknown non-ODE names");
    let err = r.error.expect("replay failure must include error");
    assert_eq!(err.kind, "NameError");
    assert!(err.message.contains("ghost_ode_name"));
}

fn send_styled_plot(
    worker: &mut Worker,
    id: u64,
    path: &std::path::Path,
    style: PlotStyle,
) -> Outcome {
    let _ = std::fs::remove_file(path);
    let response = worker.send(&Request::Eval {
        id,
        kind: EvalKind::Plot,
        code: "plot(sin(x), (x, -5, 5))".into(),
        name: None,
        plot_path: Some(path.to_string_lossy().into_owned()),
        plot_style: Some(style),
        replay: false,
    });
    expect_result(response)
}

fn friendly_code(input: &str) -> String {
    localcas::mathlang::compile(input)
        .unwrap_or_else(|diags| panic!("compile {input:?} failed: {diags:?}"))
        .sage_code
}

fn assign_friendly(worker: &mut Worker, id: u64, input: &str, name: &str) -> Outcome {
    let response = worker.send(&Request::Eval {
        id,
        kind: EvalKind::Assignment,
        code: friendly_code(input),
        name: Some(name.into()),
        plot_path: None,
        plot_style: None,
        replay: false,
    });
    expect_result(response)
}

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
fn styled_plots_follow_requested_plot_style_and_legacy_default_works() {
    let mut worker = Worker::spawn();
    let dark = plot_style(&scheme_by_id("dark_laboratory"));
    let light = plot_style(&scheme_by_id("white_paper"));
    assert_ne!(dark.background, light.background);
    assert_ne!(dark.curve, light.curve);
    for (name, style) in [("dark", dark), ("light", light)] {
        assert!(
            style.curve[0] != style.curve[1] || style.curve[1] != style.curve[2],
            "{name} curve should be colored, not grayscale"
        );
    }

    let dir = std::env::temp_dir().join(format!("localcas-styled-plot-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let dark_path = dir.join("dark.png");
    let light_path = dir.join("light.png");

    let r = send_styled_plot(&mut worker, 40, &dark_path, dark);
    assert!(r.ok, "dark styled plot failed: {:?}", r.error);
    assert_eq!(
        r.image_path.as_deref(),
        Some(dark_path.to_string_lossy().as_ref())
    );
    let dark_img = decode_png(&dark_path).expect("dark plot PNG decodes");
    assert!(
        all_pixels_opaque(&dark_img),
        "worker must composite the plot onto its background"
    );
    assert!(
        has_exact_pixel(&dark_img, dark.background),
        "dark plot is missing its background color {:?}",
        dark.background
    );
    assert!(
        has_exact_pixel(&dark_img, dark.curve),
        "dark plot is missing its curve color {:?}",
        dark.curve
    );

    let r = send_styled_plot(&mut worker, 41, &light_path, light);
    assert!(r.ok, "light styled plot failed: {:?}", r.error);
    assert_eq!(
        r.image_path.as_deref(),
        Some(light_path.to_string_lossy().as_ref())
    );
    let light_img = decode_png(&light_path).expect("light plot PNG decodes");
    assert!(all_pixels_opaque(&light_img));
    assert!(
        has_exact_pixel(&light_img, light.background),
        "light plot is missing its background color {:?}",
        light.background
    );
    assert!(
        has_exact_pixel(&light_img, light.curve),
        "light plot is missing its curve color {:?}",
        light.curve
    );
    assert!(
        !has_exact_pixel(&light_img, dark.background),
        "light plot should not contain the dark background"
    );
    assert_ne!(
        dark_img.rgba, light_img.rgba,
        "two different PlotStyles must produce different images"
    );

    // Legacy request without a style still renders normally.
    let legacy_path = dir.join("legacy.png");
    let _ = std::fs::remove_file(&legacy_path);
    let response = worker.send(&Request::Eval {
        id: 42,
        kind: EvalKind::Plot,
        code: "plot(sin(x), (x, -5, 5))".into(),
        name: None,
        plot_path: Some(legacy_path.to_string_lossy().into_owned()),
        plot_style: None,
        replay: false,
    });
    let r = expect_result(response);
    assert!(r.ok, "legacy unstyled plot failed: {:?}", r.error);
    let legacy_img = decode_png(&legacy_path).expect("legacy plot PNG decodes");
    assert!(legacy_img.width > 0 && legacy_img.height > 0);

    let _ = std::fs::remove_dir_all(&dir);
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

fn numeric_text(text: Option<&str>) -> Option<f64> {
    text.and_then(|value| value.trim().parse::<f64>().ok())
}

fn assert_numeric(value: Option<&str>, expected: f64, tolerance: f64, label: &str) {
    assert!(
        numeric_text(value).is_some_and(|v| (v - expected).abs() < tolerance),
        "{label}: {:?}",
        value
    );
}

#[test]
fn numerical_methods_acceptance_and_symbolic_constants() {
    let mut worker = Worker::spawn();
    let mut next_id = 1200u64;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    let r = eval(&mut worker, "nint(sin(x), x=0..pi)");
    assert!(r.ok, "nint(sin(x), x=0..pi) failed: {:?}", r.error);
    assert_numeric(r.latex.as_deref(), 2.0, 1e-9, "nint sin latex");
    assert_numeric(r.text.as_deref(), 2.0, 1e-9, "nint sin text");

    let r = eval(&mut worker, "nint(exp(-x^2), x=-inf..inf)");
    assert!(r.ok, "nint(exp(-x^2), x=-inf..inf) failed: {:?}", r.error);
    assert_numeric(r.latex.as_deref(), 1.7724538509055139, 1e-9, "gauss latex");
    assert_numeric(r.text.as_deref(), 1.7724538509055139, 1e-9, "gauss text");

    let r = eval(&mut worker, "nint(sin(θ), θ=0..π)");
    assert!(r.ok, "nint(sin(θ), θ=0..π) failed: {:?}", r.error);
    assert_numeric(r.latex.as_deref(), 2.0, 1e-9, "nint theta latex");

    // Constant integrands are valid: there is no free variable to mismatch.
    let r = eval(&mut worker, "nint(1, x=0..1)");
    assert!(r.ok, "nint(1, x=0..1) failed: {:?}", r.error);
    assert_numeric(r.text.as_deref(), 1.0, 1e-9, "nint constant text");

    let r = eval(&mut worker, "nint(5, t=0..2)");
    assert!(r.ok, "nint(5, t=0..2) failed: {:?}", r.error);
    assert_numeric(r.text.as_deref(), 10.0, 1e-9, "nint constant t text");

    let r = eval(&mut worker, "find_root(x^2 = 4, x=0..3)");
    assert!(r.ok, "find_root(x^2 = 4, x=0..3) failed: {:?}", r.error);
    assert_numeric(r.latex.as_deref(), 2.0, 1e-9, "find_root equation latex");
    assert_numeric(r.text.as_deref(), 2.0, 1e-9, "find_root equation text");

    let r = eval(&mut worker, "find_root(x^2 - 4, x=0..3)");
    assert!(r.ok, "find_root(x^2 - 4, x=0..3) failed: {:?}", r.error);
    assert_numeric(r.latex.as_deref(), 2.0, 1e-9, "find_root expr latex");
    assert_numeric(r.text.as_deref(), 2.0, 1e-9, "find_root expr text");

    let r = eval(&mut worker, "find_root(cos(x) = x, x=0..1)");
    assert!(r.ok, "find_root(cos(x) = x, x=0..1) failed: {:?}", r.error);
    assert_numeric(
        r.latex.as_deref(),
        0.7390851332151607,
        1e-9,
        "find_root cos latex",
    );
    assert_numeric(
        r.text.as_deref(),
        0.7390851332151607,
        1e-9,
        "find_root cos text",
    );

    let r = eval(&mut worker, "find_root(cos(θ) = θ, θ=0..1)");
    assert!(r.ok, "find_root(cos(θ) = θ, θ=0..1) failed: {:?}", r.error);
    assert_numeric(
        r.latex.as_deref(),
        0.7390851332151607,
        1e-9,
        "find_root theta latex",
    );

    let r = eval(&mut worker, "nsolve(cos(x) = x, x=0.7)");
    assert!(r.ok, "nsolve(cos(x) = x, x=0.7) failed: {:?}", r.error);
    assert_numeric(r.latex.as_deref(), 0.739085133215161, 1e-9, "nsolve latex");
    assert_numeric(r.text.as_deref(), 0.739085133215161, 1e-9, "nsolve text");

    let r = eval(&mut worker, "nsolve(cos(θ) = θ, θ=0.7)");
    assert!(r.ok, "nsolve(cos(θ) = θ, θ=0.7) failed: {:?}", r.error);
    assert_numeric(
        r.latex.as_deref(),
        0.739085133215161,
        1e-9,
        "nsolve theta latex",
    );

    let r = eval(&mut worker, "nsolve(exp(x) = 2, x=0)");
    assert!(r.ok, "nsolve(exp(x) = 2, x=0) failed: {:?}", r.error);
    assert_numeric(
        r.latex.as_deref(),
        std::f64::consts::LN_2,
        1e-12,
        "nsolve ln2 latex",
    );

    // Declared symbolic constants stay symbolic and remain legitimate
    // constants for bound-variable validation (not reported as mismatches),
    // but numeric methods still cannot evaluate them without a numeric value.
    let r = assign_friendly(&mut worker, 1250, "phi = const", "phi");
    assert!(r.ok, "phi = const failed: {:?}", r.error);

    for (input, call, phase) in [
        (
            "nint(phi*x, x=0..1)",
            "nint",
            "could not numerically integrate",
        ),
        (
            "find_root(phi*x - 1, x=0..3)",
            "find_root",
            "could not find a root",
        ),
        ("nsolve(phi*x = 1, x=1)", "nsolve", "could not find a root"),
    ] {
        let r = eval(&mut worker, input);
        assert!(!r.ok, "{input} should fail with phi symbolic");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        let message = err.message.to_lowercase();
        assert!(message.contains(call), "{input}: {:?}", err.message);
        assert!(message.contains(phase), "{input}: {:?}", err.message);
        assert!(
            !message.contains("does not match"),
            "{input} should not be rejected as a variable mismatch: {:?}",
            err.message
        );
    }

    // A symbolic constant can still be used as the explicit integration
    // variable; the declared binding takes precedence over constant tracking.
    let r = eval(&mut worker, "nint(cos(phi), phi=0..1)");
    assert!(r.ok, "nint(cos(phi), phi=0..1) failed: {:?}", r.error);
    assert_numeric(
        r.text.as_deref(),
        1.0_f64.sin(),
        1e-9,
        "nint declared constant as variable",
    );

    // Reassigning the constant to a value removes its symbolic-constant status.
    let r = assign_friendly(&mut worker, 1251, "phi = 2", "phi");
    assert!(r.ok, "phi = 2 failed: {:?}", r.error);
    let r = eval(&mut worker, "nint(phi*x, x=0..1)");
    assert!(
        r.ok,
        "nint(phi*x, x=0..1) after numeric phi failed: {:?}",
        r.error
    );
    assert_numeric(r.text.as_deref(), 1.0, 1e-9, "nint numeric phi text");

    let r = eval(&mut worker, "2 + 2");
    assert!(r.ok, "worker should survive errors: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));
}

#[test]
fn numerical_prefix_nint_shorthand_worker_integration() {
    let mut worker = Worker::spawn();
    let mut next_id = 1290u64;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    let compiled = localcas::mathlang::compile("nint x^2 0..4").expect("compile prefix nint");
    assert_eq!(compiled.sage_code, "__localcas_nint__(x**2, 'x', 0, 4)");
    assert_eq!(
        compiled.kind,
        localcas::mathlang::CalculationKind::Expression
    );

    let r = eval(&mut worker, "nint x^2 0..4");
    assert!(r.ok, "nint x^2 0..4 failed: {:?}", r.error);
    assert_numeric(r.text.as_deref(), 64.0 / 3.0, 1e-6, "prefix x^2 text");
    assert_numeric(r.latex.as_deref(), 64.0 / 3.0, 1e-6, "prefix x^2 latex");

    let r = eval(&mut worker, "nint sin(x) 0..pi");
    assert!(r.ok, "nint sin(x) 0..pi failed: {:?}", r.error);
    assert_numeric(r.text.as_deref(), 2.0, 1e-6, "prefix sin text");

    let r = eval(&mut worker, "nint sin(θ) 0..π");
    assert!(r.ok, "nint sin(θ) 0..π failed: {:?}", r.error);
    assert_numeric(r.text.as_deref(), 2.0, 1e-6, "prefix Greek sin text");

    let r = eval(&mut worker, "nint exp(-x^2) -inf..inf");
    assert!(r.ok, "nint exp(-x^2) -inf..inf failed: {:?}", r.error);
    assert_numeric(
        r.text.as_deref(),
        1.7724538509055139,
        1e-6,
        "prefix gauss text",
    );

    // Numeric session assignments can supply bounds.
    let r = assign_friendly(&mut worker, 1295, "a = 2", "a");
    assert!(r.ok, "a = 2 failed: {:?}", r.error);
    let r = eval(&mut worker, "nint x^2 0..a");
    assert!(r.ok, "nint x^2 0..a failed: {:?}", r.error);
    assert_numeric(
        r.text.as_deref(),
        8.0 / 3.0,
        1e-6,
        "prefix numeric bound text",
    );

    // Constant integrands cannot infer a variable in shorthand; the explicit
    // call form must be used and still accepts constants.
    let err = localcas::mathlang::compile("nint 1 0..1").unwrap_err();
    assert!(
        err[0].message.to_lowercase().contains("no free variables")
            && err[0]
                .hint
                .as_deref()
                .unwrap_or("")
                .contains("nint(expr, x=a..b)"),
        "{err:?}"
    );
    let r = eval(&mut worker, "nint(1, x=0..1)");
    assert!(r.ok, "explicit constant nint failed: {:?}", r.error);
    assert_numeric(r.text.as_deref(), 1.0, 1e-6, "explicit constant text");

    // Symbolic constants are not known to parser-side shorthand inference,
    // so shorthand with a constant is rejected with direction to the call
    // form; the explicit call form still applies the scoped worker behavior.
    let r = assign_friendly(&mut worker, 1296, "phi = const", "phi");
    assert!(r.ok, "phi = const failed: {:?}", r.error);
    let err = localcas::mathlang::compile("nint phi*x 0..1").unwrap_err();
    assert!(
        err[0].message.contains("x, phi") || err[0].message.contains("phi, x"),
        "{err:?}"
    );
    assert!(err[0].message.contains("nint(expr, x=a..b)"), "{err:?}");
    let r = eval(&mut worker, "nint(phi*x, x=0..1)");
    assert!(
        !r.ok,
        "explicit nint with phi should still fail numerically"
    );
    let err = r.error.expect("missing error");
    assert_eq!(err.kind, "ValueError", "{err:?}");
    let message = err.message.to_lowercase();
    assert!(message.contains("nint") && message.contains("could not numerically integrate"));
    assert!(!message.contains("does not match"), "{:?}", err.message);

    // Explicit-form mismatch validation still works and the worker survives.
    let r = eval(&mut worker, "nint(x, t=0..2)");
    assert!(!r.ok, "nint(x, t=0..2) should fail");
    let err = r.error.expect("missing error");
    assert_eq!(err.kind, "ValueError", "{err:?}");
    assert!(err.message.contains("does not match"), "{:?}", err.message);

    let r = eval(&mut worker, "2 + 2");
    assert!(r.ok, "worker should survive errors: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));
}

#[test]
fn numerical_methods_validate_bound_variables() {
    let mut worker = Worker::spawn();
    let mut next_id = 1280u64;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    // Mismatched or missing declared variables produce friendly errors naming
    // both the declared variable and the free variables actually found.
    for (input, call, declared, found) in [
        ("nint(x, t=0..2)", "nint", "t", "found x"),
        ("find_root(x^2 - 4, t=0..3)", "find_root", "t", "found x"),
        ("nsolve(x^2 = 4, y=2)", "nsolve", "y", "found x"),
        ("nint(sin(t), x=0..pi)", "nint", "x", "found t"),
        ("nint(sin(θ), x=0..π)", "nint", "x", "found theta"),
        ("find_root(x^2 = 4, y=0..3)", "find_root", "y", "found x"),
        ("nint(x*y, x=0..1)", "nint", "x", "found x, y"),
    ] {
        let r = eval(&mut worker, input);
        assert!(!r.ok, "{input} should fail with a variable mismatch");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        let message = err.message.to_lowercase();
        assert!(message.contains(call), "{input}: {:?}", err.message);
        assert!(
            message.contains("does not match"),
            "{input}: {:?}",
            err.message
        );
        assert!(
            message.contains(&format!("declared variable '{declared}'")),
            "{input}: {:?}",
            err.message
        );
        assert!(
            message.contains("free variable"),
            "{input}: {:?}",
            err.message
        );
        assert!(message.contains(found), "{input}: {:?}", err.message);
        assert!(
            !message.contains("subscriptable"),
            "{input} leaked a raw SymPy error: {:?}",
            err.message
        );
    }

    // find_root and nsolve require the declared variable to appear; constant
    // expressions are not silently accepted.
    for (input, call, declared) in [
        ("find_root(1, x=0..1)", "find_root", "x"),
        ("nsolve(x - x = 1, x=1)", "nsolve", "x"),
    ] {
        let r = eval(&mut worker, input);
        assert!(!r.ok, "{input} should fail without a free variable");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        let message = err.message.to_lowercase();
        assert!(message.contains(call), "{input}: {:?}", err.message);
        assert!(
            message.contains(&format!("declared variable '{declared}'")),
            "{input}: {:?}",
            err.message
        );
        assert!(
            message.contains("no free variables"),
            "{input}: {:?}",
            err.message
        );
    }

    // Matching labels (including normalized Greek names) are accepted.
    let r = eval(&mut worker, "nint(sin(θ), θ=0..π)");
    assert!(r.ok, "nint(sin(θ), θ=0..π) failed: {:?}", r.error);
    assert_numeric(r.text.as_deref(), 2.0, 1e-9, "matching Greek nint text");

    let r = eval(&mut worker, "find_root(cos(θ) = θ, θ=0..1)");
    assert!(r.ok, "find_root(cos(θ) = θ, θ=0..1) failed: {:?}", r.error);
    assert_numeric(
        r.text.as_deref(),
        0.7390851332151607,
        1e-9,
        "matching Greek find_root text",
    );

    let r = eval(&mut worker, "nint(1, x=0..1)");
    assert!(r.ok, "nint(1, x=0..1) failed: {:?}", r.error);
    assert_numeric(r.text.as_deref(), 1.0, 1e-9, "constant integrand text");

    // The worker stays alive after validation errors.
    let r = eval(&mut worker, "2 + 2");
    assert!(r.ok, "worker should survive errors: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));
}

#[test]
fn numerical_methods_error_paths_types_arity_and_replay() {
    let mut worker = Worker::spawn();
    let mut next_id = 1300u64;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    // No sign change, bad bounds, and non-convergence give friendly ValueErrors.
    for (input, call, needles) in [
        (
            "find_root(x^2 + 1, x=0..1)",
            "find_root",
            &["find_root", "could not find a root", "sign"][..],
        ),
        (
            "nint(sin(x), x=0..b)",
            "nint",
            &["nint", "could not numerically integrate"][..],
        ),
        (
            "nsolve(x^2 + 1 = 0, x=1)",
            "nsolve",
            &["nsolve", "could not find a root", "starting"][..],
        ),
        (
            "nsolve(exp(x) = 0, x=0)",
            "nsolve",
            &["nsolve", "could not find a root"][..],
        ),
    ] {
        let r = eval(&mut worker, input);
        assert!(!r.ok, "{input} should fail");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        let message = err.message.to_lowercase();
        assert!(message.contains(call), "{input}: {:?}", err.message);
        for needle in needles {
            assert!(message.contains(needle), "{input}: {:?}", err.message);
        }
    }

    // Wrong runtime types from session assignments are friendly ValueErrors.
    let r = assign_friendly(&mut worker, 1350, "v = [1, 2]", "v");
    assert!(r.ok, "assign v failed: {:?}", r.error);
    let r = assign_friendly(&mut worker, 1351, "M = [[1, 2], [3, 4]]", "M");
    assert!(r.ok, "assign M failed: {:?}", r.error);
    for (input, needles) in [
        ("nint(v, x=0..1)", &["nint", "scalar", "vector"][..]),
        (
            "nint(sin(x), x=v..1)",
            &["nint", "scalar", "lower", "vector"][..],
        ),
        (
            "find_root(v, x=0..1)",
            &["find_root", "scalar", "vector"][..],
        ),
        (
            "find_root(x^2 - 4, x=M..3)",
            &["find_root", "scalar", "lower", "matrix"][..],
        ),
        (
            "nsolve(cos(x) = x, x=v)",
            &["nsolve", "starting guess", "vector"][..],
        ),
        (
            "nsolve(cos(x) = x, x=M)",
            &["nsolve", "starting guess", "matrix"][..],
        ),
    ] {
        let r = eval(&mut worker, input);
        assert!(!r.ok, "{input} should fail");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        let message = err.message.to_lowercase();
        for needle in needles {
            assert!(message.contains(needle), "{input}: {:?}", err.message);
        }
    }

    // Direct helper calls enforce arity, variable names, and equation requirements.
    for (code, needles) in [
        ("__localcas_nint__(sin(x), 'x', 0)", &["nint", "4"][..]),
        ("__localcas_find_root__(x, 'x', 0)", &["find_root", "4"][..]),
        (
            "__localcas_nint__(sin(x), 1, 0, 1)",
            &["nint", "variable name"][..],
        ),
        (
            "__localcas_find_root__(x, None, 0, 1)",
            &["find_root", "variable name"][..],
        ),
        (
            "__localcas_nsolve__(cos(x) == x, 'x')",
            &["nsolve", "3"][..],
        ),
        (
            "__localcas_nsolve__(cos(x), 'x', 0.7)",
            &["nsolve", "equation"][..],
        ),
        (
            "__localcas_nsolve__(cos(x) == x, 'x', [1, 2])",
            &["nsolve", "guess"][..],
        ),
    ] {
        let r = expect_result(worker.eval(next_id, EvalKind::Expression, code));
        next_id += 1;
        assert!(!r.ok, "{code} should fail");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{code}: {err:?}");
        let message = err.message.to_lowercase();
        for needle in needles {
            assert!(message.contains(needle), "{code}: {:?}", err.message);
        }
    }

    let r = expect_result(worker.eval(next_id, EvalKind::Expression, "2+2"));
    assert!(r.ok, "worker should remain usable: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));

    // Replayed assignments are visible to numerical methods.
    let mut replay_worker = Worker::spawn();
    let compiled = localcas::mathlang::compile("a = 5").expect("compile assignment");
    let r = expect_result(replay_worker.send(&Request::Eval {
        id: 1400,
        kind: EvalKind::Assignment,
        code: compiled.sage_code,
        name: Some("a".into()),
        plot_path: None,
        plot_style: None,
        replay: true,
    }));
    assert!(r.ok, "replay assignment failed: {:?}", r.error);
    let r = expect_result(replay_worker.eval(
        1401,
        EvalKind::Expression,
        &friendly_code("nint(a*x, x=0..1)"),
    ));
    assert!(r.ok, "nint with replayed assignment failed: {:?}", r.error);
    assert!(
        numeric_text(r.text.as_deref()).is_some_and(|v| (v - 2.5).abs() < 1e-9),
        "text: {:?}",
        r.text
    );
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

#[test]
fn laplace_and_fourier_transforms_acceptance_examples() {
    let mut worker = Worker::spawn();
    let mut next_id = 2000u64;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    for (input, text, latex) in [
        ("laplace(1, t, s)", "1/s", r"\frac{1}{s}"),
        ("laplace(exp(-a*t), t, s)", "1/(a + s)", r"\frac{1}{a + s}"),
        ("laplace(t^2, t, s)", "2/s^3", r"\frac{2}{s^{3}}"),
        (
            "laplace(sin(omega*t), t, s)",
            "omega/(omega^2 + s^2)",
            r"\frac{\omega}{\omega^{2} + s^{2}}",
        ),
        (
            "laplace(cos(omega*t), t, s)",
            "s/(omega^2 + s^2)",
            r"\frac{s}{\omega^{2} + s^{2}}",
        ),
        (
            "inverse_laplace(1/(s + a), s, t)",
            "e^(-a*t)",
            r"e^{\left(-a t\right)}",
        ),
        ("inverse_laplace(1/s, s, t)", "1", "1"),
        (
            "inverse_laplace(1/(s^2 + 1), s, t)",
            "sin(t)",
            r"\sin\left(t\right)",
        ),
        (
            "inverse_laplace(s/(s^2 + omega^2), s, t)",
            "cos(omega*t)",
            r"\cos\left(\omega t\right)",
        ),
        (
            "inverse_laplace(1/(s*(s + 1)), s, t)",
            "-e^(-t) + 1",
            r"-e^{\left(-t\right)} + 1",
        ),
        (
            "fourier(exp(-x^2), x, k)",
            "sqrt(pi)*e^(-1/4*k^2)",
            r"\sqrt{\pi} e^{\left(-\frac{1}{4} \, k^{2}\right)}",
        ),
        (
            "inverse_fourier(sqrt(pi)*exp(-k^2/4), k, x)",
            "e^(-x^2)",
            r"e^{\left(-x^{2}\right)}",
        ),
    ] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(r.text.as_deref(), Some(text), "{input}");
        assert_eq!(r.latex.as_deref(), Some(latex), "{input}");
        if input.contains("inverse_laplace") {
            assert!(
                !r.text.as_deref().unwrap_or("").contains("Heaviside"),
                "{input}: causal Heaviside should be stripped"
            );
            assert!(
                !r.latex.as_deref().unwrap_or("").contains("Heaviside"),
                "{input}: causal Heaviside should be stripped"
            );
        }
    }

    // Arithmetic composition, Greek normalization, and nested inverse round-trips.
    for (input, text, latex) in [
        ("2 * laplace(1, t, s)", "2/s", r"\frac{2}{s}"),
        (
            "1 + laplace(exp(-a*t), t, s)",
            "1/(a + s) + 1",
            r"\frac{1}{a + s} + 1",
        ),
        (
            "inverse_laplace(laplace(exp(-a*t), t, s), s, t)",
            "e^(-a*t)",
            r"e^{\left(-a t\right)}",
        ),
        (
            "inverse_fourier(fourier(exp(-x^2), x, k), k, x)",
            "e^(-x^2)",
            r"e^{\left(-x^{2}\right)}",
        ),
        (
            "laplace(exp(-alpha*t), t, s)",
            "1/(alpha + s)",
            r"\frac{1}{\alpha + s}",
        ),
    ] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(r.text.as_deref(), Some(text), "{input}");
        assert_eq!(r.latex.as_deref(), Some(latex), "{input}");
    }

    // Declared symbolic constants stay symbolic parameters.
    let r = assign_friendly(&mut worker, 2030, "a = const", "a");
    assert!(r.ok, "declaring a failed: {:?}", r.error);
    let r = eval(&mut worker, "laplace(exp(-a*t), t, s)");
    assert!(
        r.ok,
        "laplace with declared constant a failed: {:?}",
        r.error
    );
    assert_eq!(r.text.as_deref(), Some("1/(a + s)"));
    assert_eq!(r.latex.as_deref(), Some(r"\frac{1}{a + s}"));

    let r = assign_friendly(&mut worker, 2031, "a = const", "a");
    assert!(r.ok);
    let r = eval(&mut worker, "fourier(a*exp(-x^2), x, k)");
    assert!(
        r.ok,
        "fourier with declared constant a failed: {:?}",
        r.error
    );
    assert_eq!(r.text.as_deref(), Some("sqrt(pi)*a*e^(-1/4*k^2)"));
    assert_eq!(
        r.latex.as_deref(),
        Some(r"\sqrt{\pi} a e^{\left(-\frac{1}{4} \, k^{2}\right)}")
    );

    let r = eval(
        &mut worker,
        "inverse_laplace(laplace(exp(-a*t), t, s), s, t)",
    );
    assert!(r.ok, "nested round-trip failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("e^(-a*t)"));
}

#[test]
fn transforms_validate_targets_declared_constants_types_and_helpers() {
    let mut worker = Worker::spawn();
    let mut next_id = 2100u64;
    let mut eval_code = |worker: &mut Worker, code: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, code))
    };

    // Target/source cannot be declared symbolic constants.
    let r = assign_friendly(&mut worker, 2110, "s = const", "s");
    assert!(r.ok);
    let r = eval_code(&mut worker, &friendly_code("laplace(1, t, s)"));
    assert!(!r.ok, "declared constant target should fail");
    let err = r.error.expect("missing error");
    assert_eq!(err.kind, "ValueError", "{err:?}");
    for needle in ["laplace", "declared symbolic constant", "target", "`s`"] {
        assert!(
            err.message.contains(needle),
            "expected {needle:?} in {:?}",
            err.message
        );
    }
    assert!(!err.message.contains("Traceback"), "{}", err.message);

    let r = assign_friendly(&mut worker, 2111, "t = const", "t");
    assert!(r.ok);
    let r = eval_code(&mut worker, &friendly_code("laplace(exp(-a*t), t, u)"));
    assert!(!r.ok, "declared constant source should fail");
    let err = r.error.expect("missing error");
    assert_eq!(err.kind, "ValueError", "{err:?}");
    for needle in ["laplace", "declared symbolic constant", "source", "`t`"] {
        assert!(
            err.message.contains(needle),
            "expected {needle:?} in {:?}",
            err.message
        );
    }
    assert!(!err.message.contains("Traceback"), "{}", err.message);

    // Direct helper validation on a clean worker: arity, names, conflicts,
    // freshness, and scalar types.
    let mut helper_worker = Worker::spawn();
    for (code, needles) in [
        ("__localcas_laplace__()", &["laplace", "3"][..]),
        (
            "__localcas_laplace__(1, 't')",
            &["laplace", "3", "got 2"][..],
        ),
        (
            "__localcas_laplace__(1, 't', 't')",
            &["laplace", "distinct", "`t`"][..],
        ),
        (
            "__localcas_laplace__(1, 'i', 's')",
            &["laplace", "imaginary unit", "`i`"][..],
        ),
        (
            "__localcas_laplace__(1, 't', 'I')",
            &["laplace", "imaginary unit", "`I`"][..],
        ),
        (
            "__localcas_laplace__(1, 'sin', 's')",
            &["laplace", "reserved", "`sin`"][..],
        ),
        (
            "__localcas_laplace__(1, 'bad name', 's')",
            &["laplace", "identifier", "bad name"][..],
        ),
        (
            "__localcas_laplace__(t*s, 't', 's')",
            &["laplace", "target", "fresh", "`s`"][..],
        ),
        (
            "__localcas_fourier__([1, 2], 'x', 'k')",
            &["fourier", "scalar", "list"][..],
        ),
        (
            "__localcas_inverse_fourier__(1, 'k', 3)",
            &["inverse_fourier", "string"][..],
        ),
        (
            "__localcas_laplace__('not a scalar', 't', 's')",
            &["laplace", "could not convert"][..],
        ),
    ] {
        let r = eval_code(&mut helper_worker, code);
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
        assert!(
            !err.message.contains("Traceback"),
            "{code}: {}",
            err.message
        );
    }

    // Runtime non-scalars from assigned session values.
    let mut worker2 = Worker::spawn();
    let r = assign_friendly(&mut worker2, 2130, "v = [1, 2, 3]", "v");
    assert!(r.ok, "vector assignment failed: {:?}", r.error);
    let r = expect_result(worker2.eval(
        2131,
        EvalKind::Expression,
        &friendly_code("laplace(v, t, s)"),
    ));
    assert!(!r.ok, "vector transform input should fail");
    let err = r.error.expect("missing error");
    assert_eq!(err.kind, "ValueError", "{err:?}");
    for needle in ["laplace", "scalar", "vector"] {
        assert!(
            err.message.contains(needle),
            "expected {needle:?} in {:?}",
            err.message
        );
    }
    let r = expect_result(worker2.eval(2132, EvalKind::Expression, "2+2"));
    assert!(
        r.ok,
        "worker should survive transform type errors: {:?}",
        r.error
    );
    assert_eq!(r.latex.as_deref(), Some("4"));

    // Both workers survive their friendly validation errors.
    let r = eval_code(&mut helper_worker, "2+2");
    assert!(
        r.ok,
        "helper worker should survive transform errors: {:?}",
        r.error
    );
    assert_eq!(r.latex.as_deref(), Some("4"));
    let r = eval_code(&mut worker, "2+2");
    assert!(
        r.ok,
        "worker should survive transform errors: {:?}",
        r.error
    );
    assert_eq!(r.latex.as_deref(), Some("4"));
}

#[test]
fn transform_unsupported_forms_friendly_errors_replay_and_survival() {
    let mut worker = Worker::spawn();
    let mut next_id = 2200u64;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    for (input, command, transform_kind) in [
        ("laplace(exp(t^2), t, s)", "laplace", "LaplaceTransform"),
        (
            "inverse_laplace(exp(s), s, t)",
            "inverse_laplace",
            "InverseLaplaceTransform",
        ),
        ("fourier(exp(x^3), x, k)", "fourier", "FourierTransform"),
        (
            "inverse_fourier(exp(k^3), k, x)",
            "inverse_fourier",
            "InverseFourierTransform",
        ),
    ] {
        let r = eval(&mut worker, input);
        assert!(!r.ok, "{input} should fail as unsupported/unevaluated");
        let err = r.error.expect("missing error");
        assert_eq!(err.kind, "ValueError", "{input}: {err:?}");
        for needle in [
            command,
            "unsupported",
            "unevaluated",
            transform_kind,
            "sage:",
        ] {
            assert!(
                err.message.contains(needle),
                "{input}: expected {needle:?} in {:?}",
                err.message
            );
        }
        for leaked in ["Traceback", "NotImplementedError", "LaplaceTransform("] {
            assert!(
                !err.message.contains(leaked),
                "{input}: leaked {leaked:?}: {:?}",
                err.message
            );
        }
    }

    // Worker survives all unsupported/unevaluated errors.
    let r = eval(&mut worker, "2+2");
    assert!(
        r.ok,
        "worker should survive unsupported transforms: {:?}",
        r.error
    );
    assert_eq!(r.latex.as_deref(), Some("4"));

    // Strict replay resolves free symbolic parameters in lowered transform code.
    let mut replay_worker = Worker::spawn();
    let code = friendly_code("laplace(exp(-a*t), t, s)");
    let replayed = expect_result(replay_worker.send(&Request::Eval {
        id: 2250,
        kind: EvalKind::Expression,
        code,
        name: None,
        plot_path: None,
        plot_style: None,
        replay: true,
    }));
    assert!(
        replayed.ok,
        "strict replay of transform failed: {:?}",
        replayed.error
    );
    assert_eq!(replayed.text.as_deref(), Some("1/(a + s)"));
    assert_eq!(replayed.latex.as_deref(), Some(r"\frac{1}{a + s}"));
    let r = expect_result(replay_worker.eval(2251, EvalKind::Expression, "2+2"));
    assert!(r.ok, "replay worker should stay usable: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));
}

#[test]
fn hep_worked_examples_evaluate_to_expected_numbers_in_worker() {
    use std::f64::consts::PI;

    let mut worker = Worker::spawn();
    let example = |id: &str| {
        localcas::help::examples::all_examples()
            .iter()
            .find(|entry| entry.id == id)
            .unwrap_or_else(|| panic!("missing example {id}"))
    };
    let evaluate_numeric = |worker: &mut Worker, id: u64, input: &str| -> f64 {
        let compiled = localcas::mathlang::compile(input)
            .unwrap_or_else(|diags| panic!("example `{input}` failed to compile: {diags:?}"));
        let code = format!("N({}, digits=30)", compiled.sage_code);
        let r = expect_result(worker.eval(id, EvalKind::Expression, &code));
        assert!(r.ok, "evaluating `{input}` failed: {:?}", r.error);
        let text = r.text.expect("numeric result text");
        text.trim()
            .parse::<f64>()
            .unwrap_or_else(|err| panic!("could not parse numeric result {text:?}: {err}"))
    };

    let momentum_example = example("hep-two-body-momentum");
    let momentum = evaluate_numeric(&mut worker, 9001, momentum_example.input);
    let expected_momentum = ((100.0_f64 - 9.0) * (100.0 - 1.0)).sqrt() / 20.0;
    assert!(
        (momentum - expected_momentum).abs() < 1e-9,
        "two-body momentum example evaluated to {momentum}, expected {expected_momentum}"
    );
    assert!(
        (momentum - 4.745_787_605_866_912).abs() < 1e-6,
        "two-body momentum should be about 4.746 GeV, got {momentum}"
    );

    let width_example = example("hep-two-body-width");
    let width = evaluate_numeric(&mut worker, 9002, width_example.input);
    let expected_width = 1.5 * 12.0 / (8.0 * PI * 25.0);
    assert!(
        (width - expected_width).abs() < 1e-12,
        "two-body width example evaluated to {width}, expected {expected_width}"
    );
    assert!(
        (width - 0.028_647_889_756_541_16).abs() < 1e-9,
        "two-body width should be about 0.02865 GeV, got {width}"
    );
    let stale_wrong_width = 12.0 * (2.5_f64.powi(2) - 1.0).sqrt() / (8.0 * PI * 25.0);
    assert!(
        (width - stale_wrong_width).abs() > 1e-4,
        "sanity: stale wrong p=sqrt(2.5^2-1^2) value {stale_wrong_width} must not match"
    );
}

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
        if input == "rising_factorial(M, 2)" {
            // Sage evaluates rising_factorial elementwise on matrices; only
            // assert it does not crash the worker if it succeeds.
            if r.ok {
                assert!(r.latex.is_some(), "{input}: expected a result");
                continue;
            }
        }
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
