use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout};

use localcas::sage::interpreter::{discover_interpreter, spawn_worker};
use localcas::sage::protocol::{ErrorInfo, EvalKind, Request, Response};
pub struct Worker {
    pub child: Child,
    pub stdin: ChildStdin,
    pub stdout: BufReader<ChildStdout>,
}
impl Worker {
    pub fn spawn() -> Self {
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

    pub fn send(&mut self, request: &Request) -> Response {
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

    pub fn eval(&mut self, id: u64, kind: EvalKind, code: &str) -> Response {
        self.send(&Request::Eval {
            id,
            kind,
            code: code.to_string(),
            name: None,
            plot_path: None,
            plot_style: None,
            plot_params: None,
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
pub struct Outcome {
    pub id: u64,
    pub ok: bool,
    pub latex: Option<String>,
    pub text: Option<String>,
    pub stdout: String,
    pub stderr: String,
    pub image_path: Option<String>,
    pub plot_data: Option<localcas::plot::PlotData>,
    pub error: Option<ErrorInfo>,
}
pub fn expect_result(response: Response) -> Outcome {
    match response {
        Response::Result {
            id,
            ok,
            latex,
            text,
            stdout,
            stderr,
            image_path,
            plot_data,
            inspect_data: _,
            error,
        } => Outcome {
            id,
            ok,
            latex,
            text,
            stdout,
            stderr,
            image_path,
            plot_data: plot_data.and_then(|data| data.into_model()),
            error,
        },
        other => panic!("expected Result, got {other:?}"),
    }
}
pub fn friendly_code(input: &str) -> String {
    localcas::mathlang::compile(input)
        .unwrap_or_else(|diags| panic!("compile {input:?} failed: {diags:?}"))
        .sage_code
}
pub fn assign_friendly(worker: &mut Worker, id: u64, input: &str, name: &str) -> Outcome {
    let response = worker.send(&Request::Eval {
        id,
        kind: EvalKind::Assignment,
        code: friendly_code(input),
        name: Some(name.into()),
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: false,
    });
    expect_result(response)
}
pub fn numeric_text(text: Option<&str>) -> Option<f64> {
    text.and_then(|value| value.trim().parse::<f64>().ok())
}
pub fn assert_numeric(value: Option<&str>, expected: f64, tolerance: f64, label: &str) {
    assert!(
        numeric_text(value).is_some_and(|v| (v - expected).abs() < tolerance),
        "{label}: {:?}",
        value
    );
}

pub fn coefficient_and_unit(text: &str) -> (f64, &str) {
    let trimmed = text.trim();
    let mut parts = trimmed.splitn(2, char::is_whitespace);
    let coefficient = parts
        .next()
        .unwrap_or("")
        .parse::<f64>()
        .unwrap_or_else(|err| panic!("expected numeric coefficient in {text:?}: {err}"));
    (coefficient, parts.next().unwrap_or("").trim())
}

pub fn assert_relative(actual: f64, expected: f64, tolerance: f64, label: &str) {
    let scale = expected.abs().max(f64::MIN_POSITIVE);
    let relative = (actual - expected).abs() / scale;
    assert!(
        relative <= tolerance,
        "{label}: got {actual:?}, expected {expected:?} (relative error {relative:e})"
    );
}

pub fn assert_unit_quantity(
    outcome: &Outcome,
    input: &str,
    expected: f64,
    tolerance: f64,
    unit: &str,
) {
    assert!(outcome.ok, "{input} failed: {:?}", outcome.error);
    let text = outcome
        .text
        .as_deref()
        .unwrap_or_else(|| panic!("{input}: missing text"));
    let (actual, actual_unit) = coefficient_and_unit(text);
    assert_eq!(actual_unit, unit, "{input}: full text {text:?}");
    if tolerance == 0.0 {
        assert_eq!(actual, expected, "{input}");
    } else {
        assert_relative(actual, expected, tolerance, input);
    }
}
