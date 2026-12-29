//! Persistent newline-delimited JSON protocol v1 server (`serve --stdio`).
//!
//! The controller thread owns all protocol state and stdout writes. The stdin
//! reader thread and the worker supervisor only exchange events; neither ever
//! writes to stdout. Diagnostics (startup errors, replay warnings, backend
//! errors) go to stderr only.

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{json, Value};

use crate::cas::{
    classify_lowering_failure, lower_input_for_backend, probe_manifest, request_from_lowered,
    BackendCapabilities, BackendEvent, BackendHandle, BackendId, BackendManifest, BackendRegistry,
    BackendResult, BackendStatus, LoweringFailureKind,
};
use crate::mathlang::CalculationKind;
use crate::plot::PlotData;

use super::args::ServeArgs;
use super::backend::{effective_override_exe, TempPlotDir};
use super::error::{CliError, CliErrorKind, EXIT_BACKEND_UNAVAILABLE, EXIT_OK, EXIT_USAGE};
use super::one_shot::{choose_result_text, format_diagnostics};
use super::protocol::{
    decode_request_line, encode_error_line, encode_success_line, spawn_stdin_reader,
    ProtocolRequest, ReadEvent, PROTOCOL_VERSION, REQUEST_LINE_CAP_BYTES,
};

const LOOP_TICK: Duration = Duration::from_millis(5);

/// Resolve and validate the restricted `serve --stdio` backend selection.
///
/// Only the built-in `sage` and `sympy` manifests are supported; custom and
/// other built-in backends are rejected as usage errors.
pub fn parse_serve_backend(raw: &str) -> Result<BackendId, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "sage" => Ok(BackendId::Sage),
        "sympy" => Ok(BackendId::SymPy),
        "maxima" | "qalculate" | "pari_gp" => Err(format!(
            "serve --stdio supports only built-in backends `sage` and `sympy`, got `{}`",
            raw.trim()
        )),
        _ => Err(format!(
            "unknown backend `{raw}`; serve --stdio supports only built-in backends `sage` and `sympy`"
        )),
    }
}

/// Run `localcas serve --stdio` and return its process exit code.
pub fn run_serve(args: ServeArgs) -> i32 {
    let backend = match parse_serve_backend(&args.backend) {
        Ok(backend) => backend,
        Err(message) => {
            eprintln!("error: {message}");
            return EXIT_USAGE;
        }
    };
    let registry = match BackendRegistry::builtins() {
        Ok(registry) => registry,
        Err(errors) => {
            let message = errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ");
            eprintln!("error: failed to load built-in backend manifests: {message}");
            return EXIT_BACKEND_UNAVAILABLE;
        }
    };
    let Some(manifest) = registry.get(backend).cloned() else {
        eprintln!(
            "error: built-in backend manifest `{}` is missing",
            backend.as_str()
        );
        return EXIT_BACKEND_UNAVAILABLE;
    };
    let override_exe = effective_override_exe(&manifest, args.overrides.override_exe());
    if let Err(message) = probe_manifest(&manifest, override_exe.as_deref()) {
        eprintln!(
            "error: backend `{}` is unavailable: {message}",
            backend.as_str()
        );
        return EXIT_BACKEND_UNAVAILABLE;
    }
    let plot_dir = match TempPlotDir::create() {
        Ok(plot_dir) => plot_dir,
        Err(failure) => {
            eprintln!("error: {}", failure.error);
            return EXIT_BACKEND_UNAVAILABLE;
        }
    };
    let notify: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
    let handle = match BackendHandle::spawn_manifest(
        &manifest,
        None,
        override_exe,
        plot_dir.path().to_path_buf(),
        notify,
    ) {
        Ok(handle) => handle,
        Err(message) => {
            eprintln!(
                "error: failed to spawn backend `{}`: {message}",
                backend.as_str()
            );
            return EXIT_BACKEND_UNAVAILABLE;
        }
    };
    let startup_timeout = Duration::from_secs(manifest.worker.startup_timeout_secs);
    let backend_version = match wait_for_ready(&handle, backend, startup_timeout) {
        Ok(version) => version,
        Err(message) => {
            eprintln!("error: {message}");
            handle.shutdown();
            drop(plot_dir);
            return EXIT_BACKEND_UNAVAILABLE;
        }
    };
    let capabilities = handle.capabilities();
    let runtime = ServeRuntime {
        backend,
        backend_version,
        capabilities,
        timeout_ms: args.timeout_ms,
        timeout: Duration::from_millis(args.timeout_ms),
        max_output_bytes: args.max_output_bytes,
        plot_dir: plot_dir.path().to_path_buf(),
        next_internal_id: 1,
    };
    let input = spawn_stdin_reader(REQUEST_LINE_CAP_BYTES);
    let stdout = io::stdout();
    let mut lock = stdout.lock();
    let code = run_controller(handle, manifest, runtime, input, &mut lock);
    drop(plot_dir);
    code
}

fn wait_for_ready(
    handle: &BackendHandle,
    backend: BackendId,
    timeout: Duration,
) -> Result<String, String> {
    let now = Instant::now();
    let deadline = now
        .checked_add(timeout)
        .unwrap_or_else(|| now + Duration::from_secs(86_400));
    loop {
        while let Ok(event) = handle.events().try_recv() {
            match event {
                BackendEvent::Status(BackendStatus::Ready { version }) => return Ok(version),
                BackendEvent::Status(BackendStatus::Error(message)) => {
                    return Err(format!(
                        "backend `{}` failed to start: {message}",
                        backend.as_str()
                    ));
                }
                _ => {}
            }
        }
        let now = Instant::now();
        if now >= deadline {
            return Err(format!(
                "backend `{}` timed out after {} ms waiting to become ready",
                backend.as_str(),
                timeout.as_millis()
            ));
        }
        match handle
            .events()
            .recv_timeout((deadline - now).min(LOOP_TICK))
        {
            Ok(BackendEvent::Status(BackendStatus::Ready { version })) => return Ok(version),
            Ok(BackendEvent::Status(BackendStatus::Error(message))) => {
                return Err(format!(
                    "backend `{}` failed to start: {message}",
                    backend.as_str()
                ));
            }
            Ok(_) => {}
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                return Err(format!(
                    "backend `{}` stopped before becoming ready",
                    backend.as_str()
                ));
            }
        }
    }
}

struct ServeRuntime {
    backend: BackendId,
    backend_version: String,
    capabilities: BackendCapabilities,
    timeout_ms: u64,
    timeout: Duration,
    max_output_bytes: usize,
    plot_dir: PathBuf,
    next_internal_id: u64,
}

impl ServeRuntime {
    fn allocate_internal_id(&mut self, pending: &BTreeMap<u64, u64>) -> u64 {
        loop {
            let candidate = self.next_internal_id;
            self.next_internal_id = if candidate == u64::MAX {
                1
            } else {
                candidate + 1
            };
            if candidate != u64::MAX && !pending.contains_key(&candidate) {
                return candidate;
            }
        }
    }
}

struct ProtocolOutput<W: Write> {
    out: W,
    max_output_bytes: usize,
    failed: bool,
}

impl<W: Write> ProtocolOutput<W> {
    fn new(out: W, max_output_bytes: usize) -> Self {
        Self {
            out,
            max_output_bytes,
            failed: false,
        }
    }

    fn send_success(&mut self, id: u64, result: Value) {
        let line = encode_success_line(id, &result, self.max_output_bytes);
        self.write(&line);
    }

    fn send_error(&mut self, id: Option<u64>, error: CliError) {
        let line = encode_error_line(id, &error, self.max_output_bytes);
        self.write(&line);
    }

    fn write(&mut self, line: &[u8]) {
        if self.failed {
            return;
        }
        if self.out.write_all(line).is_err() || self.out.flush().is_err() {
            self.failed = true;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    AwaitingHello,
    Ready,
}

struct PendingEval {
    internal_id: u64,
    deadline: Instant,
}

struct Controller<W: Write> {
    handle: BackendHandle,
    manifest: BackendManifest,
    runtime: ServeRuntime,
    output: ProtocolOutput<W>,
    stage: Stage,
    pending_by_client: BTreeMap<u64, PendingEval>,
    pending_by_internal: BTreeMap<u64, u64>,
    shutdown_requested: bool,
    exit_code: i32,
}

#[derive(Debug, Serialize)]
struct EvalResultPayload<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    latex: &'a Option<String>,
    text: &'a Option<String>,
    stdout: &'a str,
    stderr: &'a str,
    image_path: &'a Option<String>,
    plot_data: &'a Option<PlotData>,
}

fn eval_result_value(result: &BackendResult) -> Value {
    let payload = EvalResultPayload {
        kind: "eval",
        latex: &result.latex,
        text: &result.text,
        stdout: &result.stdout,
        stderr: &result.stderr,
        image_path: &result.image_path,
        plot_data: &result.plot_data,
    };
    serde_json::to_value(payload).unwrap_or_else(|err| {
        json!({
            "type": "eval",
            "latex": Value::Null,
            "text": choose_result_text(result),
            "stdout": result.stdout,
            "stderr": result.stderr,
            "image_path": result.image_path,
            "plot_data": Value::Null,
            "serialization_error": err.to_string(),
        })
    })
}

impl<W: Write> Controller<W> {
    fn new(
        handle: BackendHandle,
        manifest: BackendManifest,
        runtime: ServeRuntime,
        out: W,
    ) -> Self {
        let max_output_bytes = runtime.max_output_bytes;
        Self {
            handle,
            manifest,
            runtime,
            output: ProtocolOutput::new(out, max_output_bytes),
            stage: Stage::AwaitingHello,
            pending_by_client: BTreeMap::new(),
            pending_by_internal: BTreeMap::new(),
            shutdown_requested: false,
            exit_code: EXIT_OK,
        }
    }

    fn set_shutdown(&mut self, exit_code: i32) {
        self.shutdown_requested = true;
        self.exit_code = exit_code;
    }

    fn handle_read_event(&mut self, event: ReadEvent) {
        match event {
            ReadEvent::Line(line) => self.handle_line(&line),
            ReadEvent::Oversized => {
                self.output.send_error(
                    None,
                    CliError::new(
                        CliErrorKind::Oversized,
                        format!("request line exceeds maximum of {REQUEST_LINE_CAP_BYTES} bytes"),
                    ),
                );
            }
            ReadEvent::Eof => self.handle_eof(),
            ReadEvent::Error(message) => {
                self.output.send_error(
                    None,
                    CliError::protocol(format!("failed reading request line: {message}")),
                );
                self.handle_eof();
            }
        }
    }

    fn handle_line(&mut self, line: &[u8]) {
        let request = match decode_request_line(line) {
            Ok(request) => request,
            Err(error) => {
                self.output.send_error(error.id, error.into_cli_error());
                return;
            }
        };
        match self.stage {
            Stage::AwaitingHello => self.handle_hello(request),
            Stage::Ready => self.handle_ready_request(request),
        }
    }

    fn handle_hello(&mut self, request: ProtocolRequest) {
        if request.method != "hello" {
            self.output.send_error(
                Some(request.id),
                CliError::protocol(format!(
                    "first valid request must be `hello`; got `{}`",
                    request.method
                )),
            );
            return;
        }
        let version_value = request.params.get("protocol_version");
        let accepted = matches!(
            version_value,
            Some(Value::Number(number)) if number.as_u64() == Some(u64::from(PROTOCOL_VERSION))
        );
        if !accepted {
            let detail = match version_value {
                Some(Value::Number(number)) => format!("unsupported protocol_version {number}"),
                Some(Value::String(text)) => {
                    format!("unsupported protocol_version `{text}`")
                }
                Some(other) => format!("invalid protocol_version {other}"),
                None => "missing protocol_version".to_string(),
            };
            let message =
                format!("{detail}; this server supports protocol version {PROTOCOL_VERSION}");
            self.output
                .send_error(Some(request.id), CliError::protocol(message));
            self.set_shutdown(EXIT_USAGE);
            return;
        }
        self.stage = Stage::Ready;
        let ready = json!({
            "type": "ready",
            "protocol_version": PROTOCOL_VERSION,
            "localcas_version": env!("CARGO_PKG_VERSION"),
            "backend_id": self.runtime.backend.as_str(),
            "backend_version": self.runtime.backend_version,
            "capabilities": self.runtime.capabilities,
        });
        self.output.send_success(request.id, ready);
    }

    fn handle_ready_request(&mut self, request: ProtocolRequest) {
        if self.pending_by_client.contains_key(&request.id) {
            self.output.send_error(
                Some(request.id),
                CliError::protocol(format!("duplicate pending request id {}", request.id)),
            );
            return;
        }
        match request.method.as_str() {
            "hello" => self.output.send_error(
                Some(request.id),
                CliError::protocol("`hello` is only valid as the first request"),
            ),
            "capabilities" => {
                let result = json!({
                    "type": "capabilities",
                    "capabilities": self.runtime.capabilities,
                });
                self.output.send_success(request.id, result);
            }
            "eval" => self.handle_eval(request),
            "cancel" => self.handle_cancel(request),
            "shutdown" => self.handle_shutdown(request),
            other => self.output.send_error(
                Some(request.id),
                CliError::protocol(format!("unknown method `{other}`")),
            ),
        }
    }

    fn handle_eval(&mut self, request: ProtocolRequest) {
        let input = match request.params.get("input") {
            Some(Value::String(input)) => input.clone(),
            Some(_) => {
                self.output.send_error(
                    Some(request.id),
                    CliError::protocol("`eval` param `input` must be a string"),
                );
                return;
            }
            None => {
                self.output.send_error(
                    Some(request.id),
                    CliError::protocol("`eval` requires a string `input` param"),
                );
                return;
            }
        };
        let lowered =
            match lower_input_for_backend(self.runtime.backend, Some(&self.manifest), &input) {
                Ok(lowered) => lowered,
                Err(diagnostics) => {
                    let kind = match classify_lowering_failure(&input) {
                        LoweringFailureKind::Parse => CliErrorKind::Parse,
                        LoweringFailureKind::Unsupported => CliErrorKind::Unsupported,
                    };
                    self.output.send_error(
                        Some(request.id),
                        CliError::new(kind, format_diagnostics(&diagnostics)),
                    );
                    return;
                }
            };
        let internal_id = self.runtime.allocate_internal_id(&self.pending_by_internal);
        let plot_path = if lowered.kind == CalculationKind::Plot {
            Some(
                self.runtime
                    .plot_dir
                    .join(format!("plot-{internal_id}.png"))
                    .to_string_lossy()
                    .into_owned(),
            )
        } else {
            None
        };
        let backend_request = request_from_lowered(internal_id, &lowered, plot_path, None, None);
        let now = Instant::now();
        let deadline = now
            .checked_add(self.runtime.timeout)
            .unwrap_or_else(|| now + Duration::from_secs(86_400));
        self.pending_by_client.insert(
            request.id,
            PendingEval {
                internal_id,
                deadline,
            },
        );
        self.pending_by_internal.insert(internal_id, request.id);
        self.handle.submit(backend_request);
    }

    fn handle_cancel(&mut self, request: ProtocolRequest) {
        let target_id = match request.params.get("target_id") {
            Some(Value::Number(number)) => match number.as_u64() {
                Some(id) if id < u64::MAX => id,
                _ => {
                    self.output.send_error(
                        Some(request.id),
                        CliError::protocol(format!(
                            "`cancel` param `target_id` must be an integer less than {}",
                            u64::MAX
                        )),
                    );
                    return;
                }
            },
            Some(_) => {
                self.output.send_error(
                    Some(request.id),
                    CliError::protocol(format!(
                        "`cancel` param `target_id` must be an integer less than {}",
                        u64::MAX
                    )),
                );
                return;
            }
            None => {
                self.output.send_error(
                    Some(request.id),
                    CliError::protocol("`cancel` requires an integer `target_id` param"),
                );
                return;
            }
        };
        let cancelled = if let Some(pending) = self.pending_by_client.remove(&target_id) {
            self.pending_by_internal.remove(&pending.internal_id);
            self.handle.cancel(pending.internal_id);
            self.output.send_error(
                Some(target_id),
                CliError::cancelled("evaluation cancelled by client request"),
            );
            true
        } else {
            false
        };
        self.output.send_success(
            request.id,
            json!({
                "type": "cancel",
                "target_id": target_id,
                "cancelled": cancelled,
            }),
        );
    }

    fn handle_shutdown(&mut self, request: ProtocolRequest) {
        self.finalize_pending_cancelled("evaluation cancelled by shutdown");
        self.output
            .send_success(request.id, json!({"type": "shutdown"}));
        self.set_shutdown(EXIT_OK);
    }

    fn handle_eof(&mut self) {
        self.finalize_pending_cancelled("evaluation cancelled by client disconnect");
        self.set_shutdown(EXIT_OK);
    }

    fn finalize_pending_cancelled(&mut self, message: &str) {
        let pending = std::mem::take(&mut self.pending_by_client);
        self.pending_by_internal.clear();
        for (client_id, eval) in pending {
            self.handle.cancel(eval.internal_id);
            self.output
                .send_error(Some(client_id), CliError::cancelled(message.to_string()));
        }
    }

    fn poll_worker_events(&mut self) {
        while let Ok(event) = self.handle.events().try_recv() {
            self.handle_worker_event(event);
        }
    }

    fn handle_worker_event(&mut self, event: BackendEvent) {
        match event {
            BackendEvent::Status(BackendStatus::Starting | BackendStatus::Restarting) => {
                // Pending requests stay pending across supervisor restarts;
                // the supervisor replays session state before serving them.
            }
            BackendEvent::Status(BackendStatus::Ready { version }) => {
                self.runtime.backend_version = version;
            }
            BackendEvent::Status(BackendStatus::Error(message)) => {
                eprintln!(
                    "localcas serve: backend `{}` error: {message}",
                    self.runtime.backend.as_str()
                );
            }
            BackendEvent::Started { .. } => {}
            BackendEvent::Completed { id, outcome } => {
                let Some(client_id) = self.pending_by_internal.remove(&id) else {
                    return;
                };
                let Some(pending) = self.pending_by_client.remove(&client_id) else {
                    return;
                };
                debug_assert_eq!(pending.internal_id, id);
                match outcome {
                    Ok(result) if result.ok => {
                        self.output
                            .send_success(client_id, eval_result_value(&result));
                    }
                    Ok(result) => {
                        let message = result
                            .error
                            .as_ref()
                            .map(|error| error.message.clone())
                            .filter(|message| !message.trim().is_empty())
                            .unwrap_or_else(|| self.manifest.backend.error_label.clone());
                        self.output
                            .send_error(Some(client_id), CliError::backend(message));
                    }
                    Err(message) => {
                        self.output.send_error(
                            Some(client_id),
                            CliError::backend(format!(
                                "backend `{}` failed: {message}",
                                self.runtime.backend.as_str()
                            )),
                        );
                    }
                }
            }
            BackendEvent::Cancelled { id } => {
                let Some(client_id) = self.pending_by_internal.remove(&id) else {
                    return;
                };
                if let Some(pending) = self.pending_by_client.remove(&client_id) {
                    debug_assert_eq!(pending.internal_id, id);
                    self.output.send_error(
                        Some(client_id),
                        CliError::cancelled("evaluation was cancelled"),
                    );
                }
            }
            BackendEvent::ReplayWarning { message } => {
                eprintln!("localcas serve: replay warning: {message}");
            }
            BackendEvent::ConstantsLoaded { .. } => {}
        }
    }

    fn check_timeouts(&mut self) {
        let now = Instant::now();
        let expired: Vec<(u64, u64)> = self
            .pending_by_client
            .iter()
            .filter(|(_, pending)| now >= pending.deadline)
            .map(|(client_id, pending)| (*client_id, pending.internal_id))
            .collect();
        for (client_id, internal_id) in expired {
            self.pending_by_client.remove(&client_id);
            self.pending_by_internal.remove(&internal_id);
            self.handle.cancel(internal_id);
            self.output.send_error(
                Some(client_id),
                CliError::timeout(format!(
                    "evaluation timed out after {} ms",
                    self.runtime.timeout_ms
                )),
            );
        }
    }

    fn next_wait(&self) -> Duration {
        let mut wait = LOOP_TICK;
        if let Some(deadline) = self
            .pending_by_client
            .values()
            .map(|pending| pending.deadline)
            .min()
        {
            let now = Instant::now();
            if deadline <= now {
                return Duration::ZERO;
            }
            wait = wait.min(deadline.saturating_duration_since(now));
        }
        wait
    }

    fn finish(&mut self) {
        if !self.pending_by_client.is_empty() {
            self.finalize_pending_cancelled("server shutting down");
        }
        self.handle.shutdown();
    }
}

fn run_controller<W: Write>(
    handle: BackendHandle,
    manifest: BackendManifest,
    runtime: ServeRuntime,
    input: Receiver<ReadEvent>,
    out: W,
) -> i32 {
    let mut controller = Controller::new(handle, manifest, runtime, out);
    while !controller.shutdown_requested && !controller.output.failed {
        let wait = controller.next_wait();
        match input.recv_timeout(wait) {
            Ok(event) => controller.handle_read_event(event),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => controller.handle_eof(),
        }
        if controller.shutdown_requested || controller.output.failed {
            break;
        }
        controller.poll_worker_events();
        controller.check_timeouts();
    }
    let code = controller.exit_code;
    controller.finish();
    code
}

#[cfg(test)]
mod tests {
    use std::io::{BufReader, Cursor};

    use super::*;
    use crate::cas::fake::{FakeBackend, FakeBehavior, FakeConfig, FakeControl};
    use crate::cas::{BackendCapabilities, BackendRegistry};
    use crate::cli::protocol::{read_bounded_line, LineRead};

    fn manifest_for(backend: BackendId) -> BackendManifest {
        BackendRegistry::builtins()
            .expect("builtins")
            .get(backend)
            .cloned()
            .expect("manifest")
    }

    fn test_runtime(backend: BackendId, timeout_ms: u64, max_output_bytes: usize) -> ServeRuntime {
        ServeRuntime {
            backend,
            backend_version: "10.10".to_string(),
            capabilities: BackendCapabilities::sage(),
            timeout_ms,
            timeout: Duration::from_millis(timeout_ms),
            max_output_bytes,
            plot_dir: std::env::temp_dir().join("localcas-serve-test-plots"),
            next_internal_id: 1,
        }
    }

    fn fake_handle(behavior: FakeBehavior) -> (BackendHandle, FakeControl) {
        let config = FakeConfig::sage().with_behavior(behavior);
        FakeBackend::spawn(config)
    }

    fn parse_lines(bytes: &[u8]) -> Vec<Value> {
        let text = std::str::from_utf8(bytes).expect("utf8 output");
        text.lines()
            .map(|line| serde_json::from_str(line).expect("json line"))
            .collect()
    }

    fn line(value: Value) -> ReadEvent {
        ReadEvent::Line(serde_json::to_vec(&value).expect("serialize request"))
    }

    fn hello_line(id: u64) -> ReadEvent {
        line(json!({"id": id, "method": "hello", "params": {"protocol_version": 1}}))
    }

    #[test]
    fn decode_request_defaults_params_and_strictly_validates() {
        let request =
            decode_request_line(br#"{"id":7,"method":"capabilities"}"#).expect("valid request");
        assert_eq!(request.id, 7);
        assert_eq!(request.method, "capabilities");
        assert!(request.params.is_empty());

        let request =
            decode_request_line(br#"{"id":0,"method":"eval","params":{"input":"1 + 1"}}"#)
                .expect("valid eval");
        assert_eq!(
            request.params.get("input").and_then(Value::as_str),
            Some("1 + 1")
        );

        for bad in [
            br#"[]"#.as_slice(),
            br#"not json"#,
            br#"{"method":"hello"}"#,
            br#"{"id":"1","method":"hello"}"#,
            br#"{"id":-1,"method":"hello"}"#,
            br#"{"id":1.5,"method":"hello"}"#,
            br#"{"id":18446744073709551615,"method":"hello"}"#,
            br#"{"id":1}"#,
            br#"{"id":1,"method":2}"#,
            br#"{"id":1,"method":"hello","params":[]}"#,
            br#"{"id":1,"method":"hello","params":null}"#,
            br#"{"id":1,"method":"hello","extra":true}"#,
        ] {
            let err = decode_request_line(bad).expect_err("invalid request rejected");
            assert_eq!(
                err.into_cli_error().kind,
                CliErrorKind::Protocol,
                "input: {:?}",
                String::from_utf8_lossy(bad)
            );
        }

        let err = decode_request_line(br#"{"id":5,"method":2}"#).expect_err("bad method");
        assert_eq!(err.id, Some(5));
        let err = decode_request_line(br#"{"id":5,"params":{}}"#).expect_err("missing method");
        assert_eq!(err.id, Some(5));
        let err = decode_request_line(br#"{"id":18446744073709551615,"method":"hello"}"#)
            .expect_err("reserved id");
        assert_eq!(err.id, None);
        let err = decode_request_line(&[0xff, 0xfe]).expect_err("bad utf8");
        assert_eq!(err.id, None);
    }

    #[test]
    fn output_encoding_enforces_cap_and_preserves_ids() {
        let small = json!({"type":"eval","text":"ok"});
        let encoded = encode_success_line(42, &small, 256);
        assert!(encoded.ends_with(b"\n"));
        assert!(encoded.len() <= 256);
        let value: Value = serde_json::from_slice(&encoded).expect("json");
        assert_eq!(value["id"], 42);
        assert_eq!(value["ok"], true);
        assert_eq!(value["result"]["text"], "ok");

        let huge = json!({"type":"eval","text":"x".repeat(10_000)});
        let encoded = encode_success_line(43, &huge, 256);
        assert!(encoded.len() <= 256, "len {}", encoded.len());
        let value: Value = serde_json::from_slice(&encoded).expect("json");
        assert_eq!(value["id"], 43);
        assert_eq!(value["ok"], false);
        assert_eq!(value["error"]["kind"], "oversized");

        let long_error = CliError::parse("y".repeat(10_000));
        let encoded = encode_error_line(Some(44), &long_error, 256);
        assert!(encoded.len() <= 256, "len {}", encoded.len());
        let value: Value = serde_json::from_slice(&encoded).expect("json");
        assert_eq!(value["id"], 44);
        assert_eq!(value["error"]["kind"], "parse");

        let encoded = encode_error_line(None, &CliError::protocol("bad"), 256);
        let value: Value = serde_json::from_slice(&encoded).expect("json");
        assert_eq!(value["id"], Value::Null);
        assert_eq!(value["error"]["kind"], "protocol");
    }

    #[test]
    fn bounded_line_reader_discards_oversized_through_newline() {
        let input = b"first\r\nsecond\nthird\n";
        let mut reader = BufReader::new(Cursor::new(input.to_vec()));
        assert_eq!(
            read_bounded_line(&mut reader, 64).expect("read"),
            LineRead::Line(b"first".to_vec())
        );
        assert_eq!(
            read_bounded_line(&mut reader, 64).expect("read"),
            LineRead::Line(b"second".to_vec())
        );
        assert_eq!(
            read_bounded_line(&mut reader, 64).expect("read"),
            LineRead::Line(b"third".to_vec())
        );
        assert_eq!(
            read_bounded_line(&mut reader, 64).expect("eof"),
            LineRead::Eof
        );

        let mut reader = BufReader::new(Cursor::new(b"123456789\nok\n".to_vec()));
        assert_eq!(
            read_bounded_line(&mut reader, 8).expect("read"),
            LineRead::Oversized
        );
        assert_eq!(
            read_bounded_line(&mut reader, 8).expect("read"),
            LineRead::Line(b"ok".to_vec())
        );
        assert_eq!(
            read_bounded_line(&mut reader, 8).expect("eof"),
            LineRead::Eof
        );

        let mut reader = BufReader::new(Cursor::new(b"12345678\n123456789".to_vec()));
        assert_eq!(
            read_bounded_line(&mut reader, 8).expect("read"),
            LineRead::Line(b"12345678".to_vec())
        );
        assert_eq!(
            read_bounded_line(&mut reader, 8).expect("read"),
            LineRead::Oversized
        );

        let mut reader = BufReader::new(Cursor::new(b"tail".to_vec()));
        assert_eq!(
            read_bounded_line(&mut reader, 8).expect("read"),
            LineRead::Line(b"tail".to_vec())
        );
        assert_eq!(
            read_bounded_line(&mut reader, 8).expect("eof"),
            LineRead::Eof
        );
    }

    struct Harness {
        controller: Controller<Vec<u8>>,
        _control: FakeControl,
    }

    impl Harness {
        fn new(behavior: FakeBehavior, timeout_ms: u64, max_output_bytes: usize) -> Self {
            let (handle, control) = fake_handle(behavior);
            let manifest = manifest_for(BackendId::Sage);
            let runtime = test_runtime(BackendId::Sage, timeout_ms, max_output_bytes);
            let mut controller = Controller::new(handle, manifest, runtime, Vec::new());
            controller.poll_worker_events();
            Self {
                controller,
                _control: control,
            }
        }

        fn lines(&self) -> Vec<Value> {
            parse_lines(&self.controller.output.out)
        }

        fn send(&mut self, event: ReadEvent) {
            self.controller.handle_read_event(event);
        }

        fn send_request(&mut self, value: Value) {
            self.send(line(value));
        }

        fn poll(&mut self) {
            self.controller.poll_worker_events();
        }
    }

    #[test]
    fn handshake_ready_and_prehello_errors_keep_serving() {
        let mut harness = Harness::new(FakeBehavior::ok(), 30_000, 1_048_576);
        harness.send(ReadEvent::Line(b"not json".to_vec()));
        harness.send(ReadEvent::Oversized);
        harness.send(line(
            json!({"id": 9, "method": "eval", "params": {"input": "1+1"}}),
        ));
        let lines = harness.lines();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0]["id"], Value::Null);
        assert_eq!(lines[0]["error"]["kind"], "protocol");
        assert_eq!(lines[1]["id"], Value::Null);
        assert_eq!(lines[1]["error"]["kind"], "oversized");
        assert_eq!(lines[2]["id"], 9);
        assert_eq!(lines[2]["error"]["kind"], "protocol");

        harness.send(hello_line(1));
        let lines = harness.lines();
        let ready = &lines[3];
        assert_eq!(ready["id"], 1);
        assert_eq!(ready["ok"], true);
        assert_eq!(ready["result"]["type"], "ready");
        assert_eq!(ready["result"]["protocol_version"], 1);
        assert_eq!(
            ready["result"]["localcas_version"],
            env!("CARGO_PKG_VERSION")
        );
        assert_eq!(ready["result"]["backend_id"], "sage");
        assert_eq!(ready["result"]["backend_version"], "10.10");
        assert!(ready["result"]["capabilities"].is_object());
        assert!(!harness.controller.shutdown_requested);
    }

    #[test]
    fn unsupported_protocol_version_returns_protocol_error_and_exit_2() {
        let mut harness = Harness::new(FakeBehavior::ok(), 30_000, 1_048_576);
        harness.send(line(
            json!({"id": 3, "method": "hello", "params": {"protocol_version": 2}}),
        ));
        assert!(harness.controller.shutdown_requested);
        assert_eq!(harness.controller.exit_code, EXIT_USAGE);
        let lines = harness.lines();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0]["id"], 3);
        assert_eq!(lines[0]["ok"], false);
        assert_eq!(lines[0]["error"]["kind"], "protocol");
        let message = lines[0]["error"]["message"].as_str().unwrap();
        assert!(message.contains("version 1"), "{message}");

        let mut harness = Harness::new(FakeBehavior::ok(), 30_000, 1_048_576);
        harness.send(line(json!({"id": 4, "method": "hello"})));
        assert!(harness.controller.shutdown_requested);
        assert_eq!(harness.controller.exit_code, EXIT_USAGE);
        let message = harness.lines()[0]["error"]["message"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(message.contains("version 1"), "{message}");
    }

    #[test]
    fn eval_success_parse_unsupported_and_backend_errors() {
        let behavior = FakeBehavior::immediate(|request| {
            if request.code.contains('x') {
                Ok(BackendResult {
                    ok: false,
                    latex: None,
                    text: None,
                    stdout: String::new(),
                    stderr: String::new(),
                    image_path: None,
                    plot_data: None,
                    inspect_data: None,
                    error: Some(crate::cas::ErrorInfo {
                        kind: "Error".to_string(),
                        message: "boom".to_string(),
                    }),
                })
            } else {
                Ok(BackendResult {
                    ok: true,
                    latex: Some("2".to_string()),
                    text: Some("2".to_string()),
                    stdout: String::new(),
                    stderr: String::new(),
                    image_path: None,
                    plot_data: None,
                    inspect_data: None,
                    error: None,
                })
            }
        });
        let (handle, control) = FakeBackend::spawn(FakeConfig::sympy().with_behavior(behavior));
        let manifest = manifest_for(BackendId::SymPy);
        let runtime = test_runtime(BackendId::SymPy, 30_000, 1_048_576);
        let mut harness = Harness {
            controller: Controller::new(handle, manifest, runtime, Vec::new()),
            _control: control,
        };
        harness.controller.poll_worker_events();
        harness.send(hello_line(1));
        harness.send_request(json!({"id": 2, "method": "eval", "params": {"input": "1 + 1"}}));
        harness.send_request(json!({"id": 3, "method": "eval", "params": {"input": "x +"}}));
        harness
            .send_request(json!({"id": 4, "method": "eval", "params": {"input": "sage: 1 + 1"}}));
        harness.send_request(json!({"id": 5, "method": "eval", "params": {"input": "x + 1"}}));
        harness.poll();
        let lines = harness.lines();
        let eval = lines.iter().find(|v| v["id"] == 2).unwrap();
        assert_eq!(eval["ok"], true);
        assert_eq!(eval["result"]["type"], "eval");
        assert_eq!(eval["result"]["text"], "2");
        assert_eq!(eval["result"]["latex"], "2");
        assert_eq!(eval["result"]["stdout"], "");
        let parse_line = lines.iter().find(|v| v["id"] == 3).unwrap();
        assert_eq!(parse_line["error"]["kind"], "parse");
        let unsupported = lines.iter().find(|v| v["id"] == 4).unwrap();
        assert_eq!(unsupported["error"]["kind"], "unsupported");
        let backend = lines.iter().find(|v| v["id"] == 5).unwrap();
        assert_eq!(backend["error"]["kind"], "backend");
        assert_eq!(backend["error"]["message"], "boom");
        assert!(harness.controller.pending_by_client.is_empty());
    }

    #[test]
    fn cancel_orders_target_then_cancel_result_and_ignores_late_events() {
        let (handle, control) = fake_handle(FakeBehavior::manual_ok());
        let manifest = manifest_for(BackendId::Sage);
        let runtime = test_runtime(BackendId::Sage, 30_000, 1_048_576);
        let mut controller = Controller::new(handle, manifest, runtime, Vec::new());
        controller.poll_worker_events();
        controller.handle_read_event(hello_line(1));
        controller.handle_read_event(line(json!({
            "id": 10,
            "method": "eval",
            "params": {"input": "1 + 1"}
        })));
        controller.poll_worker_events();
        assert_eq!(controller.pending_by_client.len(), 1);

        controller.handle_read_event(line(json!({
            "id": 11,
            "method": "cancel",
            "params": {"target_id": 10}
        })));
        let lines = parse_lines(&controller.output.out);
        let tail = &lines[lines.len() - 2..];
        assert_eq!(tail[0]["id"], 10);
        assert_eq!(tail[0]["ok"], false);
        assert_eq!(tail[0]["error"]["kind"], "cancelled");
        assert_eq!(tail[1]["id"], 11);
        assert_eq!(tail[1]["ok"], true);
        assert_eq!(tail[1]["result"]["type"], "cancel");
        assert_eq!(tail[1]["result"]["target_id"], 10);
        assert_eq!(tail[1]["result"]["cancelled"], true);
        assert!(controller.pending_by_client.is_empty());
        let before = parse_lines(&controller.output.out).len();
        controller.poll_worker_events();
        control.emit_event(BackendEvent::Completed {
            id: 10,
            outcome: Err("late result".to_string()),
        });
        controller.poll_worker_events();
        assert_eq!(parse_lines(&controller.output.out).len(), before);

        controller.handle_read_event(line(json!({
            "id": 12,
            "method": "cancel",
            "params": {"target_id": 10}
        })));
        let lines = parse_lines(&controller.output.out);
        let last = &lines[lines.len() - 1];
        assert_eq!(last["id"], 12);
        assert_eq!(last["result"]["cancelled"], false);
    }

    #[test]
    fn timeout_cancels_worker_ignores_late_result_and_server_continues() {
        let (handle, control) = fake_handle(FakeBehavior::manual_ok());
        let manifest = manifest_for(BackendId::Sage);
        let runtime = test_runtime(BackendId::Sage, 20, 1_048_576);
        let mut controller = Controller::new(handle, manifest, runtime, Vec::new());
        controller.poll_worker_events();
        controller.handle_read_event(hello_line(1));
        controller.handle_read_event(line(json!({
            "id": 20,
            "method": "eval",
            "params": {"input": "1 + 1"}
        })));
        controller.poll_worker_events();
        let internal_id = controller.pending_by_client.get(&20).unwrap().internal_id;
        std::thread::sleep(Duration::from_millis(30));
        controller.check_timeouts();
        let lines = parse_lines(&controller.output.out);
        let timed_out = lines.iter().find(|v| v["id"] == 20).unwrap();
        assert_eq!(timed_out["error"]["kind"], "timeout");
        assert!(controller.pending_by_client.is_empty());
        let before = parse_lines(&controller.output.out).len();
        control.emit_event(BackendEvent::Completed {
            id: internal_id,
            outcome: Ok(BackendResult {
                ok: true,
                latex: None,
                text: Some("late".to_string()),
                stdout: String::new(),
                stderr: String::new(),
                image_path: None,
                plot_data: None,
                inspect_data: None,
                error: None,
            }),
        });
        controller.poll_worker_events();
        assert_eq!(parse_lines(&controller.output.out).len(), before);

        controller.handle_read_event(line(json!({
            "id": 21,
            "method": "eval",
            "params": {"input": "1 + 2"}
        })));
        let next_internal = controller.pending_by_client.get(&21).unwrap().internal_id;
        assert!(control.complete_running(Ok(BackendResult {
            ok: true,
            latex: None,
            text: Some("3".to_string()),
            stdout: String::new(),
            stderr: String::new(),
            image_path: None,
            plot_data: None,
            inspect_data: None,
            error: None,
        })));
        let _ = next_internal;
        controller.poll_worker_events();
        let lines = parse_lines(&controller.output.out);
        let last = &lines[lines.len() - 1];
        assert_eq!(last["id"], 21);
        assert_eq!(last["ok"], true);
        assert_eq!(last["result"]["text"], "3");
    }

    #[test]
    fn capabilities_unknown_method_duplicate_id_and_shutdown_ordering() {
        let (handle, _control) = fake_handle(FakeBehavior::manual_ok());
        let manifest = manifest_for(BackendId::Sage);
        let runtime = test_runtime(BackendId::Sage, 30_000, 1_048_576);
        let mut controller = Controller::new(handle, manifest, runtime, Vec::new());
        controller.poll_worker_events();
        controller.handle_read_event(hello_line(1));
        controller.handle_read_event(line(json!({"id": 2, "method": "capabilities"})));
        controller.handle_read_event(line(json!({"id": 3, "method": "bogus"})));
        controller.handle_read_event(line(json!({
            "id": 5,
            "method": "eval",
            "params": {"input": "1 + 1"}
        })));
        controller.poll_worker_events();
        controller.handle_read_event(line(json!({
            "id": 5,
            "method": "eval",
            "params": {"input": "2 + 2"}
        })));
        let lines = parse_lines(&controller.output.out);
        let capabilities = lines.iter().find(|v| v["id"] == 2).unwrap();
        assert_eq!(capabilities["result"]["type"], "capabilities");
        assert_eq!(
            capabilities["result"]["capabilities"]["symbolic_evaluation"],
            true
        );
        let bogus = lines.iter().find(|v| v["id"] == 3).unwrap();
        assert_eq!(bogus["error"]["kind"], "protocol");
        let duplicate = lines.iter().filter(|v| v["id"] == 5).count();
        assert_eq!(duplicate, 1, "duplicate request rejected");
        assert!(lines
            .iter()
            .any(|v| v["id"] == 5 && v["error"]["kind"] == "protocol"));

        controller.handle_read_event(line(json!({"id": 6, "method": "shutdown"})));
        let lines = parse_lines(&controller.output.out);
        let tail = &lines[lines.len() - 2..];
        assert_eq!(tail[0]["id"], 5);
        assert_eq!(tail[0]["error"]["kind"], "cancelled");
        assert_eq!(tail[1]["id"], 6);
        assert_eq!(tail[1]["ok"], true);
        assert_eq!(tail[1]["result"]["type"], "shutdown");
        assert!(controller.shutdown_requested);
        assert_eq!(controller.exit_code, EXIT_OK);
    }

    #[test]
    fn runtime_malformed_lines_and_oversized_output_keep_serving() {
        let behavior = FakeBehavior::immediate(|request| {
            let text = if request.id == 1 {
                "z".repeat(2000)
            } else {
                "ok".to_string()
            };
            Ok(BackendResult {
                ok: true,
                latex: None,
                text: Some(text),
                stdout: String::new(),
                stderr: String::new(),
                image_path: None,
                plot_data: None,
                inspect_data: None,
                error: None,
            })
        });
        let mut harness = Harness::new(behavior, 30_000, 1024);
        harness.send(hello_line(1));
        harness.send(ReadEvent::Line(b"{broken".to_vec()));
        harness.send(ReadEvent::Oversized);
        harness.send_request(json!({"id": 2, "method": "eval", "params": {"input": "1 + 1"}}));
        harness.poll();
        harness.send_request(json!({"id": 3, "method": "eval", "params": {"input": "1"}}));
        harness.poll();
        let lines = harness.lines();
        let ready = lines
            .iter()
            .find(|v| v["id"] == 1)
            .expect("ready within min cap");
        assert_eq!(ready["ok"], true);
        assert_eq!(ready["result"]["type"], "ready");
        let broken = lines
            .iter()
            .find(|v| v["id"].is_null() && v["error"]["kind"] == "protocol");
        assert!(broken.is_some());
        let oversized = lines
            .iter()
            .find(|v| v["id"].is_null() && v["error"]["kind"] == "oversized");
        assert!(oversized.is_some());
        let eval = lines.iter().find(|v| v["id"] == 2).unwrap();
        assert_eq!(eval["error"]["kind"], "oversized");
        let next_eval = lines.iter().find(|v| v["id"] == 3).unwrap();
        assert_eq!(next_eval["ok"], true);
        assert!(next_eval["result"]["text"].as_str().unwrap().len() < 100);
    }

    #[test]
    fn run_controller_shutdown_eof_and_handshake_exit_codes() {
        let (handle, _control) = fake_handle(FakeBehavior::manual_ok());
        let manifest = manifest_for(BackendId::Sage);
        let runtime = test_runtime(BackendId::Sage, 30_000, 1_048_576);
        let rx = {
            let (tx, rx) = std::sync::mpsc::channel();
            tx.send(hello_line(1)).unwrap();
            tx.send(line(json!({
                "id": 2,
                "method": "eval",
                "params": {"input": "1 + 1"}
            })))
            .unwrap();
            tx.send(line(json!({"id": 3, "method": "shutdown"})))
                .unwrap();
            rx
        };
        let mut output = Vec::new();
        assert_eq!(
            run_controller(handle, manifest, runtime, rx, &mut output),
            EXIT_OK
        );
        let lines = parse_lines(&output);
        assert_eq!(lines[0]["result"]["type"], "ready");
        assert_eq!(lines[1]["id"], 2);
        assert_eq!(lines[1]["error"]["kind"], "cancelled");
        assert_eq!(lines[2]["id"], 3);
        assert_eq!(lines[2]["result"]["type"], "shutdown");

        let (handle, _control) = fake_handle(FakeBehavior::ok());
        let manifest = manifest_for(BackendId::Sage);
        let runtime = test_runtime(BackendId::Sage, 30_000, 1_048_576);
        let rx = {
            let (tx, rx) = std::sync::mpsc::channel();
            tx.send(hello_line(1)).unwrap();
            tx.send(ReadEvent::Eof).unwrap();
            rx
        };
        let mut output = Vec::new();
        assert_eq!(
            run_controller(handle, manifest, runtime, rx, &mut output),
            EXIT_OK
        );
        let lines = parse_lines(&output);
        assert_eq!(lines[0]["result"]["type"], "ready");
        assert_eq!(lines.len(), 1);

        let (handle, _control) = fake_handle(FakeBehavior::ok());
        let manifest = manifest_for(BackendId::Sage);
        let runtime = test_runtime(BackendId::Sage, 30_000, 1_048_576);
        let rx = {
            let (tx, rx) = std::sync::mpsc::channel();
            tx.send(line(json!({
                "id": 1,
                "method": "hello",
                "params": {"protocol_version": 9}
            })))
            .unwrap();
            rx
        };
        let mut output = Vec::new();
        assert_eq!(
            run_controller(handle, manifest, runtime, rx, &mut output),
            EXIT_USAGE
        );
        let lines = parse_lines(&output);
        assert_eq!(lines[0]["error"]["kind"], "protocol");
    }

    #[test]
    fn serve_backend_validation_restricts_to_sage_and_sympy() {
        assert_eq!(parse_serve_backend("sage"), Ok(BackendId::Sage));
        assert_eq!(parse_serve_backend("sympy"), Ok(BackendId::SymPy));
        assert!(parse_serve_backend("maxima")
            .expect_err("maxima rejected")
            .contains("sage"));
        assert!(parse_serve_backend("nope")
            .expect_err("unknown rejected")
            .contains("unknown backend"));
    }
}
