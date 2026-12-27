//! Local Maxima backend adapter over the generic worker runtime.
//!
//! Maxima itself does not speak the localcas JSON-lines protocol, so discovery
//! validates a Maxima executable (and captures its version), finds a Python 3
//! interpreter, and spawns an embedded stdlib-only Python proxy worker that
//! owns one persistent Maxima child process.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::Receiver;
use std::sync::Arc;

use crate::cas::worker::{self, Interpreter, InterpreterCandidate, WorkerBackend, WorkerSpec};
use crate::cas::{
    BackendCapabilities, BackendDescriptor, BackendEvent, BackendId, BackendRequest, CasBackend,
};

/// Embedded, self-contained Maxima proxy JSON-lines worker script.
pub const WORKER_SCRIPT: &str = include_str!("worker/maxima_worker.py");

pub const MAXIMA_PATH_ENV: &str = "LOCALCAS_MAXIMA_PATH";
pub const MAXIMA_VERSION_ENV: &str = "LOCALCAS_MAXIMA_VERSION";

const MAXIMA_DEFAULT_CANDIDATES: &[&str] = &["maxima", "/usr/bin/maxima"];

const PYTHON_PROBE: &str = "import subprocess, sys; sys.exit(0 if sys.version_info[0] >= 3 else 1)";

const PYTHON_DEFAULT_CANDIDATES: &[InterpreterCandidate] = &[
    InterpreterCandidate::new("python3", &[]),
    InterpreterCandidate::new("python", &[]),
    InterpreterCandidate::new("/usr/bin/python", &[]),
];

const MAXIMA_CONSTANTS_UNAVAILABLE_MESSAGE: &str =
    "Physical constants are unavailable in the Maxima backend; select SageMath in Settings for physical constants.";

fn maxima_missing_interpreter_error(failures: &str) -> String {
    format!(
        "no Maxima interpreter was found; install Maxima (for example the maxima package) or set an override path in Settings (Maxima executable); tried: {failures}"
    )
}

fn maxima_discovery_error(err: &str) -> String {
    format!("failed to find a Maxima interpreter: {err}")
}

/// Parse `maxima --version` output into the canonical `Maxima <version>` label.
pub fn parse_maxima_version(output: &str) -> Option<String> {
    for line in output.lines() {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix("Maxima") else {
            continue;
        };
        if !rest.starts_with(char::is_whitespace) {
            continue;
        }
        let token = rest.split_whitespace().next()?;
        if token.is_empty() {
            continue;
        }
        return Some(format!("Maxima {token}"));
    }
    None
}

fn probe_maxima(path: &str) -> Result<String, String> {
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
            format!("maxima --version exited with {}", output.status)
        } else {
            format!("maxima --version exited with {}: {detail}", output.status)
        });
    }
    parse_maxima_version(&combined).ok_or_else(|| {
        let detail = combined.trim();
        if detail.is_empty() {
            "maxima --version produced no version output".to_string()
        } else {
            format!("unexpected maxima --version output: {detail}")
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

fn discover_maxima_path(override_path: Option<&str>) -> Result<(String, String), String> {
    let env_path = std::env::var(MAXIMA_PATH_ENV).ok();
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
        let version = probe_maxima(path).map_err(|err| {
            format!(
                "failed to find a valid Maxima interpreter at `{path}`: {err}; install Maxima or set a valid override path in Settings (Maxima executable)"
            )
        })?;
        return Ok((path.to_string(), version));
    }

    let mut failures = Vec::new();
    for candidate in MAXIMA_DEFAULT_CANDIDATES {
        match probe_maxima(candidate) {
            Ok(version) => return Ok(((*candidate).to_string(), version)),
            Err(err) => failures.push(format!("{candidate}: {err}")),
        }
    }
    Err(maxima_missing_interpreter_error(&failures.join("; ")))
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
        "no Python 3 interpreter able to launch the Maxima proxy was found; install Python 3; tried: {}",
        failures.join("; ")
    ))
}

/// Discover a valid Maxima executable plus Python 3 proxy interpreter.
///
/// An explicit override (or `LOCALCAS_MAXIMA_PATH`) is validated directly with
/// `maxima --version`; otherwise `maxima` on `PATH` and `/usr/bin/maxima` are
/// tried in order.
pub fn discover_maxima_interpreter(override_exe: Option<&str>) -> Result<Interpreter, String> {
    let (maxima_path, version) = discover_maxima_path(override_exe)?;
    let mut python = discover_python_proxy()?;
    python.env = vec![
        (MAXIMA_PATH_ENV.to_string(), maxima_path),
        (MAXIMA_VERSION_ENV.to_string(), version),
    ];
    Ok(python)
}

fn spawn_worker(interp: &Interpreter) -> Result<Child, String> {
    worker::spawn_python_worker(interp, WORKER_SCRIPT)
}

pub(crate) static MAXIMA_WORKER_SPEC: WorkerSpec = WorkerSpec {
    id: BackendId::Maxima,
    capabilities: BackendCapabilities::maxima(),
    probe_code: PYTHON_PROBE,
    default_candidates: PYTHON_DEFAULT_CANDIDATES,
    missing_interpreter_error: maxima_missing_interpreter_error,
    discovery_error: maxima_discovery_error,
    spawn_worker,
    custom_discovery: Some(discover_maxima_interpreter),
    thread_prefix: "maxima",
    raw_code_label: "raw Maxima code",
};

/// Process-backed Maxima backend handle using the generic worker runtime.
pub struct MaximaHandle {
    worker: WorkerBackend,
}

impl MaximaHandle {
    pub fn spawn(
        maxima_path: Option<String>,
        plot_dir: PathBuf,
        notify: Arc<dyn Fn() + Send + Sync>,
    ) -> MaximaHandle {
        MaximaHandle {
            worker: WorkerBackend::spawn(&MAXIMA_WORKER_SPEC, maxima_path, plot_dir, notify),
        }
    }

    pub fn discover_interpreter(override_exe: Option<&str>) -> Result<Interpreter, String> {
        discover_maxima_interpreter(override_exe)
    }
}

impl CasBackend for MaximaHandle {
    fn id(&self) -> BackendId {
        BackendId::Maxima
    }

    fn descriptor(&self) -> BackendDescriptor {
        BackendDescriptor::maxima()
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities::maxima()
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

/// The exact friendly constants-unavailable message returned by the Maxima
/// proxy worker.
pub const fn constants_unavailable_message() -> &'static str {
    MAXIMA_CONSTANTS_UNAVAILABLE_MESSAGE
}

#[cfg(test)]
#[path = "maxima_tests.rs"]
mod tests;
