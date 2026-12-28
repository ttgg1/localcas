//! Local Qalculate! backend adapter over the generic worker runtime.
//!
//! Qalculate!'s `qalc` executable does not speak the localcas JSON-lines
//! protocol, so discovery validates a Qalculate! executable (and captures its
//! version), finds a Python 3 interpreter, and spawns an embedded stdlib-only
//! Python proxy worker that runs one-shot `qalc` invocations with isolated
//! configuration directories and ordered assignment preludes.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::Receiver;
use std::sync::Arc;

use crate::cas::worker::{self, Interpreter, InterpreterCandidate, WorkerBackend, WorkerSpec};
use crate::cas::{
    BackendCapabilities, BackendDescriptor, BackendEvent, BackendId, BackendRequest, CasBackend,
};

/// Embedded, self-contained Qalculate! proxy JSON-lines worker script.
pub const WORKER_SCRIPT: &str = include_str!("worker/qalculate_worker.py");

pub const QALCULATE_PATH_ENV: &str = "LOCALCAS_QALC_PATH";
pub const QALCULATE_VERSION_ENV: &str = "LOCALCAS_QALC_VERSION";

const QALCULATE_DEFAULT_CANDIDATES: &[&str] = &["qalc", "/usr/bin/qalc"];

const PYTHON_PROBE: &str = "import subprocess, sys; sys.exit(0 if sys.version_info[0] >= 3 else 1)";

const PYTHON_DEFAULT_CANDIDATES: &[InterpreterCandidate] = &[
    InterpreterCandidate::new("python3", &[]),
    InterpreterCandidate::new("python", &[]),
    InterpreterCandidate::new("/usr/bin/python", &[]),
];

/// Provenance label shared by the built-in Qalculate! constants catalog.
pub const BUILTIN_CONSTANTS_CATALOG: &str = "Qalculate! built-in catalog";

const QALCULATE_CONSTANTS_MESSAGE: &str =
    "Qalculate! uses its built-in constants catalog; runtime SciPy physical constants are unavailable; select SageMath in Settings for runtime SciPy constants.";

fn qalculate_missing_interpreter_error(failures: &str) -> String {
    format!(
        "no Qalculate! interpreter was found; install Qalculate! (for example the qalc package) or set an override path in Settings (Qalculate! executable); tried: {failures}"
    )
}

fn qalculate_discovery_error(err: &str) -> String {
    if err.starts_with("failed to find a Qalculate! interpreter") {
        err.to_string()
    } else {
        format!("failed to find a Qalculate! interpreter: {err}")
    }
}

/// Parse `qalc --version` output into the canonical `Qalculate! <version>` label.
pub fn parse_qalculate_version(output: &str) -> Option<String> {
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let rest = trimmed
            .strip_prefix("Qalculate!")
            .map(str::trim)
            .unwrap_or(trimmed);
        for token in rest.split_whitespace() {
            let valid = token.starts_with(|ch: char| ch.is_ascii_digit())
                && token.chars().any(|ch| ch.is_ascii_digit())
                && token
                    .chars()
                    .all(|ch| ch.is_ascii_digit() || matches!(ch, '.' | '-' | '+'));
            if valid {
                return Some(format!("Qalculate! {token}"));
            }
        }
    }
    None
}

fn probe_qalculate(path: &str) -> Result<String, String> {
    let output = Command::new(path)
        .arg("--version")
        .stdin(Stdio::null())
        .output()
        .map_err(|err| format!("{err}"))?;
    let mut combined = String::from_utf8_lossy(&output.stdout).into_owned();
    if !output.stderr.is_empty() {
        combined.push('\n');
        combined.push_str(&String::from_utf8_lossy(&output.stderr));
    }
    if !output.status.success() {
        let detail = combined.trim();
        return Err(if detail.is_empty() {
            format!("qalc --version exited with {}", output.status)
        } else {
            format!("qalc --version exited with {}: {detail}", output.status)
        });
    }
    parse_qalculate_version(&combined).ok_or_else(|| {
        let detail = combined.trim();
        if detail.is_empty() {
            "qalc --version produced no version output".to_string()
        } else {
            format!("unexpected qalc --version output: {detail}")
        }
    })
}

fn probe_python(candidate: &Interpreter) -> Result<(), String> {
    let output = Command::new(&candidate.program)
        .args(&candidate.prefix_args)
        .arg("-c")
        .arg(PYTHON_PROBE)
        .stdin(Stdio::null())
        .output()
        .map_err(|err| err.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr.trim();
        if detail.is_empty() {
            Err(format!("probe exited with {}", output.status))
        } else {
            Err(format!("probe exited with {}: {detail}", output.status))
        }
    }
}

fn discover_qalculate_path(override_path: Option<&str>) -> Result<(String, String), String> {
    let env_path = std::env::var(QALCULATE_PATH_ENV).ok();
    let explicit = override_path
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or_else(|| {
            env_path
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
        });
    if let Some(path) = explicit {
        let version = probe_qalculate(path).map_err(|err| {
            format!(
                "failed to find a Qalculate! interpreter at `{path}`: {err}; install Qalculate! (for example the qalc package) or set a valid override path in Settings (Qalculate! executable)"
            )
        })?;
        return Ok((path.to_string(), version));
    }

    let mut failures = Vec::new();
    for candidate in QALCULATE_DEFAULT_CANDIDATES {
        match probe_qalculate(candidate) {
            Ok(version) => return Ok(((*candidate).to_string(), version)),
            Err(err) => failures.push(format!("{candidate}: {err}")),
        }
    }
    Err(qalculate_missing_interpreter_error(&failures.join("; ")))
}

fn discover_python_proxy() -> Result<Interpreter, String> {
    let mut failures = Vec::new();
    for candidate in PYTHON_DEFAULT_CANDIDATES {
        let interp = Interpreter {
            program: candidate.program.to_string(),
            prefix_args: candidate
                .prefix_args
                .iter()
                .map(|arg| (*arg).to_string())
                .collect(),
            env: Vec::new(),
        };
        match probe_python(&interp) {
            Ok(()) => return Ok(interp),
            Err(err) => failures.push(format!(
                "{} {}: {err}",
                interp.program,
                interp.prefix_args.join(" ")
            )),
        }
    }
    Err(format!(
        "no Python 3 interpreter able to launch the Qalculate! proxy was found; install Python 3; tried: {}",
        failures.join("; ")
    ))
}

/// Discover a valid Qalculate! executable plus Python 3 proxy interpreter.
///
/// An explicit override (or `LOCALCAS_QALC_PATH`) is validated directly with
/// `qalc --version`; otherwise `qalc` on `PATH` and `/usr/bin/qalc` are tried
/// in order.
pub fn discover_qalculate_interpreter(override_exe: Option<&str>) -> Result<Interpreter, String> {
    let (qalc_path, version) = discover_qalculate_path(override_exe)?;
    let mut python = discover_python_proxy()?;
    python.env = vec![
        (QALCULATE_PATH_ENV.to_string(), qalc_path),
        (QALCULATE_VERSION_ENV.to_string(), version),
    ];
    Ok(python)
}

fn spawn_worker(interp: &Interpreter) -> Result<Child, String> {
    worker::spawn_python_worker(interp, WORKER_SCRIPT).map_err(|err| {
        format!(
            "failed to start Qalculate! proxy worker: {err}; install Python 3 or check the Qalculate! executable override in Settings (Qalculate! executable)"
        )
    })
}

pub(crate) static QALCULATE_WORKER_SPEC: WorkerSpec = WorkerSpec {
    id: BackendId::Qalculate,
    capabilities: BackendCapabilities::qalculate(),
    probe_code: PYTHON_PROBE,
    default_candidates: PYTHON_DEFAULT_CANDIDATES,
    missing_interpreter_error: qalculate_missing_interpreter_error,
    discovery_error: qalculate_discovery_error,
    spawn_worker,
    custom_discovery: Some(discover_qalculate_interpreter),
    thread_prefix: "qalculate",
    raw_code_label: "raw Qalculate! code",
};

/// Process-backed Qalculate! backend handle using the generic worker runtime.
pub struct QalculateHandle {
    worker: WorkerBackend,
}

impl QalculateHandle {
    pub fn spawn(
        qalc_path: Option<String>,
        plot_dir: PathBuf,
        notify: Arc<dyn Fn() + Send + Sync>,
    ) -> QalculateHandle {
        QalculateHandle {
            worker: WorkerBackend::spawn(&QALCULATE_WORKER_SPEC, qalc_path, plot_dir, notify),
        }
    }

    pub fn discover_interpreter(override_exe: Option<&str>) -> Result<Interpreter, String> {
        discover_qalculate_interpreter(override_exe)
    }
}

impl CasBackend for QalculateHandle {
    fn id(&self) -> BackendId {
        BackendId::Qalculate
    }

    fn descriptor(&self) -> BackendDescriptor {
        BackendDescriptor::qalculate()
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities::qalculate()
    }

    fn submit(&self, request: BackendRequest) {
        self.worker.submit(request);
    }

    fn cancel(&self, id: u64) {
        self.worker.cancel(id);
    }

    fn refresh_constants(&self) {
        self.worker.refresh_constants();
    }

    fn shutdown(&self) {
        self.worker.shutdown();
    }

    fn events(&self) -> &Receiver<BackendEvent> {
        self.worker.events()
    }

    fn submitted_count(&self) -> usize {
        self.worker.submitted_count()
    }
}

/// Friendly static-catalog message returned by the Qalculate! proxy worker.
pub const fn constants_message() -> &'static str {
    QALCULATE_CONSTANTS_MESSAGE
}

/// App-facing constants availability message for the Qalculate! backend.
pub const fn constants_unavailable_message() -> &'static str {
    QALCULATE_CONSTANTS_MESSAGE
}

#[cfg(test)]
#[path = "qalculate_tests.rs"]
mod tests;
