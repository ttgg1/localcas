use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout};

use localcas::sage::interpreter::{discover_interpreter, spawn_worker};
use localcas::sage::protocol::{ErrorInfo, EvalKind, Request, Response};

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
    };
    assert_eq!(
        serde_json::to_string(&eval).unwrap(),
        r#"{"type":"eval","id":2,"kind":"expression","code":"integrate(1/(1+x**2), x)","name":null,"plot_path":null}"#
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
    // are symbolic variables too.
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
