//! One-shot CLI commands: `eval`, `backends`, and `check`.
//!
//! These commands never initialize the GUI, never read or write GUI settings,
//! history, usage, or plot caches, and never launch a worker for `backends`
//! or `check`. `eval` uses the shared lowering/request helpers and the
//! existing manifest worker runtime with an explicit temporary plot directory.

use std::io::{self, Write};
use std::path::Path;
use std::sync::mpsc::RecvTimeoutError;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::cas::{
    classify_lowering_failure, lower_input_for_backend, probe_manifest, request_from_lowered,
    BackendEvent, BackendHandle, BackendId, BackendManifest, BackendResult, BackendStatus,
    LoweredCalculation, LoweringFailureKind,
};
use crate::mathlang::diagnostics::Diagnostic;
use crate::mathlang::CalculationKind;
use crate::plot::PlotData;

use super::args::{BackendsArgs, CheckArgs, EvalArgs};
use super::backend::{
    effective_override_exe, format_backend_entry, load_registry, probe_backend_entries,
    resolve_manifest, BackendListEntry, TempPlotDir,
};
use super::error::{CliError, CliErrorKind, CliFailure, EXIT_OK};

const ONE_SHOT_REQUEST_ID: u64 = 1;

/// Format lowering diagnostics for clear one-line CLI messages.
pub(crate) fn format_diagnostics(diagnostics: &[Diagnostic]) -> String {
    if diagnostics.is_empty() {
        return "invalid input".to_string();
    }
    diagnostics
        .iter()
        .map(|diagnostic| {
            let mut message = diagnostic.message.clone();
            if let Some(hint) = &diagnostic.hint {
                if !hint.trim().is_empty() {
                    message.push_str("; hint: ");
                    message.push_str(hint);
                }
            }
            message
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// Choose the human result text: non-empty `text`, else non-empty `latex`,
/// else `stdout`.
pub(crate) fn choose_result_text(result: &BackendResult) -> String {
    if let Some(text) = result
        .text
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        text.to_string()
    } else if let Some(latex) = result
        .latex
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        latex.to_string()
    } else {
        result.stdout.clone()
    }
}

fn write_stdout_text(text: &str) {
    if text.is_empty() {
        return;
    }
    let mut stdout = io::stdout().lock();
    let _ = stdout.write_all(text.as_bytes());
    if !text.ends_with('\n') {
        let _ = stdout.write_all(b"\n");
    }
    let _ = stdout.flush();
}

fn write_json<T: Serialize>(value: &T) {
    if let Ok(line) = serde_json::to_string(value) {
        let mut stdout = io::stdout().lock();
        let _ = writeln!(stdout, "{line}");
        let _ = stdout.flush();
    }
}

fn lowering_failure(input: &str, diagnostics: &[Diagnostic]) -> CliFailure {
    let kind = match classify_lowering_failure(input) {
        LoweringFailureKind::Parse => CliErrorKind::Parse,
        LoweringFailureKind::Unsupported => CliErrorKind::Unsupported,
    };
    CliFailure::operation(CliError::new(kind, format_diagnostics(diagnostics)))
}

#[derive(Debug, Clone, Serialize)]
struct EvalResultJson {
    latex: Option<String>,
    text: Option<String>,
    stdout: String,
    stderr: String,
    image_path: Option<String>,
    plot_data: Option<PlotData>,
}

impl From<&BackendResult> for EvalResultJson {
    fn from(result: &BackendResult) -> Self {
        Self {
            latex: result.latex.clone(),
            text: result.text.clone(),
            stdout: result.stdout.clone(),
            stderr: result.stderr.clone(),
            image_path: result.image_path.clone(),
            plot_data: result.plot_data.clone(),
        }
    }
}

#[derive(Debug, Serialize)]
struct EvalEnvelope {
    ok: bool,
    backend: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<EvalResultJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<CliError>,
}

struct EvalSuccess {
    backend: String,
    result: BackendResult,
}

fn emit_eval_failure(json: bool, backend: &str, error: CliError) {
    if json {
        write_json(&EvalEnvelope {
            ok: false,
            backend: backend.to_string(),
            result: None,
            error: Some(error),
        });
    } else {
        eprintln!("{error}");
    }
}

fn emit_eval_success(json: bool, success: EvalSuccess) {
    if json {
        write_json(&EvalEnvelope {
            ok: true,
            backend: success.backend,
            result: Some(EvalResultJson::from(&success.result)),
            error: None,
        });
    } else {
        write_stdout_text(&choose_result_text(&success.result));
    }
}

/// Run `localcas eval` and return its process exit code.
pub fn run_eval(args: EvalArgs) -> i32 {
    match execute_eval(&args) {
        Ok(success) => {
            emit_eval_success(args.json, success);
            EXIT_OK
        }
        Err(failure) => {
            emit_eval_failure(args.json, &args.backend, failure.error);
            failure.exit_code
        }
    }
}

fn execute_eval(args: &EvalArgs) -> Result<EvalSuccess, CliFailure> {
    let registry = load_registry()?;
    let (id, manifest) = resolve_manifest(&registry, &args.backend)?;
    let override_exe = effective_override_exe(manifest, args.overrides.override_exe());
    probe_manifest(manifest, override_exe.as_deref()).map_err(|message| {
        CliFailure::backend_unavailable(format!(
            "backend `{}` is unavailable: {message}",
            id.as_str()
        ))
    })?;
    let lowered = lower_input_for_backend(id, Some(manifest), &args.expression)
        .map_err(|diagnostics| lowering_failure(&args.expression, &diagnostics))?;

    let plot_dir = TempPlotDir::create()?;
    let notify: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
    let manifest_dir = registry.manifest_source(id).and_then(Path::parent);
    let handle = match BackendHandle::spawn_manifest(
        manifest,
        manifest_dir,
        override_exe,
        plot_dir.path().to_path_buf(),
        notify,
    ) {
        Ok(handle) => handle,
        Err(message) => {
            return Err(CliFailure::backend_unavailable(format!(
                "failed to spawn backend `{}`: {message}",
                id.as_str()
            )));
        }
    };
    let outcome = run_worker_eval(
        &handle,
        &lowered,
        plot_dir.path(),
        args.timeout_ms,
        id,
        manifest,
    );
    handle.shutdown();
    drop(plot_dir);
    outcome.map(|result| EvalSuccess {
        backend: id.as_str().to_string(),
        result,
    })
}

fn deadline_after(timeout_ms: u64) -> Instant {
    let now = Instant::now();
    now.checked_add(Duration::from_millis(timeout_ms))
        .unwrap_or(now)
}

fn remaining_until(deadline: Instant) -> Option<Duration> {
    let now = Instant::now();
    if now >= deadline {
        None
    } else {
        Some(deadline.saturating_duration_since(now))
    }
}

fn run_worker_eval(
    handle: &BackendHandle,
    lowered: &LoweredCalculation,
    plot_dir: &Path,
    timeout_ms: u64,
    backend: BackendId,
    manifest: &BackendManifest,
) -> Result<BackendResult, CliFailure> {
    let deadline = deadline_after(timeout_ms);

    loop {
        let Some(remaining) = remaining_until(deadline) else {
            handle.cancel(ONE_SHOT_REQUEST_ID);
            return Err(CliFailure::operation(CliError::timeout(format!(
                "evaluation timed out after {timeout_ms} ms waiting for backend `{}` to become ready",
                backend.as_str()
            ))));
        };
        match handle.events().recv_timeout(remaining) {
            Ok(BackendEvent::Status(BackendStatus::Ready { .. })) => break,
            Ok(BackendEvent::Status(BackendStatus::Error(message))) => {
                return Err(CliFailure::backend_unavailable(format!(
                    "backend `{}` failed to start: {message}",
                    backend.as_str()
                )));
            }
            Ok(_) => {}
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                return Err(CliFailure::backend_unavailable(format!(
                    "backend `{}` stopped before becoming ready",
                    backend.as_str()
                )));
            }
        }
    }

    let plot_path = if lowered.kind == CalculationKind::Plot {
        Some(
            plot_dir
                .join(format!("{ONE_SHOT_REQUEST_ID}.png"))
                .to_string_lossy()
                .into_owned(),
        )
    } else {
        None
    };
    let request = request_from_lowered(ONE_SHOT_REQUEST_ID, lowered, plot_path, None, None);
    handle.submit(request);

    loop {
        let Some(remaining) = remaining_until(deadline) else {
            handle.cancel(ONE_SHOT_REQUEST_ID);
            return Err(CliFailure::operation(CliError::timeout(format!(
                "evaluation timed out after {timeout_ms} ms"
            ))));
        };
        match handle.events().recv_timeout(remaining) {
            Ok(BackendEvent::Completed { id, outcome }) if id == ONE_SHOT_REQUEST_ID => {
                let result = outcome.map_err(|message| {
                    CliFailure::operation(CliError::backend(format!(
                        "backend `{}` failed: {message}",
                        backend.as_str()
                    )))
                })?;
                if result.ok {
                    return Ok(result);
                }
                let message = result
                    .error
                    .as_ref()
                    .map(|error| error.message.clone())
                    .filter(|message| !message.trim().is_empty())
                    .unwrap_or_else(|| manifest.backend.error_label.clone());
                return Err(CliFailure::operation(CliError::backend(message)));
            }
            Ok(BackendEvent::Cancelled { id }) if id == ONE_SHOT_REQUEST_ID => {
                return Err(CliFailure::operation(CliError::cancelled(
                    "evaluation was cancelled",
                )));
            }
            Ok(BackendEvent::Status(BackendStatus::Error(message))) => {
                return Err(CliFailure::operation(CliError::backend(format!(
                    "backend `{}` failed: {message}",
                    backend.as_str()
                ))));
            }
            Ok(_) => {}
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                return Err(CliFailure::operation(CliError::backend(format!(
                    "backend `{}` stopped before completing evaluation",
                    backend.as_str()
                ))));
            }
        }
    }
}

#[derive(Debug, Serialize)]
struct BackendsEnvelope {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    backends: Option<Vec<BackendListEntry>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<CliError>,
}

/// Run `localcas backends` and return its process exit code.
pub fn run_backends(args: BackendsArgs) -> i32 {
    match execute_backends(&args) {
        Ok(entries) => {
            if args.json {
                write_json(&BackendsEnvelope {
                    ok: true,
                    backends: Some(entries),
                    error: None,
                });
            } else {
                let mut stdout = io::stdout().lock();
                for entry in &entries {
                    let _ = stdout.write_all(format_backend_entry(entry).as_bytes());
                }
                let _ = stdout.flush();
            }
            EXIT_OK
        }
        Err(failure) => {
            if args.json {
                write_json(&BackendsEnvelope {
                    ok: false,
                    backends: None,
                    error: Some(failure.error),
                });
            } else {
                eprintln!("{}", failure.error);
            }
            failure.exit_code
        }
    }
}

fn execute_backends(args: &BackendsArgs) -> Result<Vec<BackendListEntry>, CliFailure> {
    let registry = load_registry()?;
    probe_backend_entries(
        &registry,
        args.backend.as_deref(),
        args.overrides.override_exe(),
    )
}

#[derive(Debug, Clone, Serialize)]
struct CheckResultJson {
    input: String,
    code: String,
    display: String,
    latex: Option<String>,
    kind: CalculationKind,
}

impl From<&LoweredCalculation> for CheckResultJson {
    fn from(lowered: &LoweredCalculation) -> Self {
        Self {
            input: lowered.input.clone(),
            code: lowered.code.clone(),
            display: lowered.display.clone(),
            latex: lowered.latex.clone(),
            kind: lowered.kind.clone(),
        }
    }
}

#[derive(Debug, Serialize)]
struct CheckEnvelope {
    ok: bool,
    backend: String,
    valid: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<CheckResultJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<CliError>,
}

/// Run `localcas check` and return its process exit code.
pub fn run_check(args: CheckArgs) -> i32 {
    match execute_check(&args) {
        Ok((backend, lowered)) => {
            if args.json {
                write_json(&CheckEnvelope {
                    ok: true,
                    backend,
                    valid: true,
                    result: Some(CheckResultJson::from(&lowered)),
                    error: None,
                });
            } else {
                write_stdout_text(&format!("valid: {}", lowered.display));
            }
            EXIT_OK
        }
        Err(failure) => {
            if args.json {
                write_json(&CheckEnvelope {
                    ok: false,
                    backend: args.backend.clone(),
                    valid: false,
                    result: None,
                    error: Some(failure.error),
                });
            } else {
                eprintln!("{}", failure.error);
            }
            failure.exit_code
        }
    }
}

fn execute_check(args: &CheckArgs) -> Result<(String, LoweredCalculation), CliFailure> {
    let registry = load_registry()?;
    let (id, manifest) = resolve_manifest(&registry, &args.backend)?;
    match lower_input_for_backend(id, Some(manifest), &args.expression) {
        Ok(lowered) => Ok((id.as_str().to_string(), lowered)),
        Err(diagnostics) => Err(lowering_failure(&args.expression, &diagnostics)),
    }
}
