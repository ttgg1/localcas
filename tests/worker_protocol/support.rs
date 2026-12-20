use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout};

use localcas::app::scheme::PlotStyle;
use localcas::sage::interpreter::{discover_interpreter, spawn_worker};
use localcas::sage::protocol::{ErrorInfo, EvalKind, Request, Response};
pub fn has_exact_pixel(image: &localcas::render::DecodedImage, color: [u8; 3]) -> bool {
    image.rgba.as_chunks::<4>().0.iter().any(|pixel| {
        pixel[3] == 255 && pixel[0] == color[0] && pixel[1] == color[1] && pixel[2] == color[2]
    })
}
pub fn all_pixels_opaque(image: &localcas::render::DecodedImage) -> bool {
    image
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .all(|pixel| pixel[3] == 255)
}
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
pub fn send_styled_plot(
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
