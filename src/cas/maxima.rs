//! Local Maxima backend adapter over the generic worker runtime.
//!
//! Maxima itself does not speak the localcas JSON-lines protocol, so discovery
//! validates a Maxima executable (and captures its version), finds a Python 3
//! interpreter, and spawns an embedded stdlib-only Python proxy worker that
//! owns one persistent Maxima child process.

use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::Arc;

use crate::cas::manifest_runtime;
use crate::cas::worker::{Interpreter, WorkerBackend};
use crate::cas::{
    BackendCapabilities, BackendDescriptor, BackendEvent, BackendId, BackendRequest, CasBackend,
};

#[cfg(test)]
use crate::cas::worker::{self, InterpreterCandidate, WorkerSpec};
#[cfg(test)]
use std::process::Child;

/// Embedded, self-contained Maxima proxy JSON-lines worker script.
pub const WORKER_SCRIPT: &str = include_str!("worker/maxima_worker.py");

pub const MAXIMA_PATH_ENV: &str = "LOCALCAS_MAXIMA_PATH";
pub const MAXIMA_VERSION_ENV: &str = "LOCALCAS_MAXIMA_VERSION";

#[cfg(test)]
const PYTHON_PROBE: &str = "import subprocess, sys; sys.exit(0 if sys.version_info[0] >= 3 else 1)";

#[cfg(test)]
const PYTHON_DEFAULT_CANDIDATES: &[InterpreterCandidate] = &[
    InterpreterCandidate::new("python3", &[]),
    InterpreterCandidate::new("python", &[]),
    InterpreterCandidate::new("/usr/bin/python", &[]),
];

const MAXIMA_CONSTANTS_UNAVAILABLE_MESSAGE: &str =
    "Physical constants are unavailable in the Maxima backend; select SageMath in Settings for physical constants.";

#[cfg(test)]
fn maxima_missing_interpreter_error(failures: &str) -> String {
    format!(
        "no Maxima interpreter was found; install Maxima (for example the maxima package) or set an override path in Settings (Maxima executable); tried: {failures}"
    )
}

#[cfg(test)]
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

/// Discover a valid Maxima executable plus Python 3 proxy interpreter.
///
/// An explicit override (or `LOCALCAS_MAXIMA_PATH`) is validated directly with
/// `maxima --version`; otherwise `maxima` on `PATH` and `/usr/bin/maxima` are
/// tried in order.
pub fn discover_maxima_interpreter(override_exe: Option<&str>) -> Result<Interpreter, String> {
    manifest_runtime::discover_builtin_interpreter(BackendId::Maxima, override_exe)
}

#[cfg(test)]
fn spawn_worker(interp: &Interpreter) -> Result<Child, String> {
    worker::spawn_python_worker(interp, WORKER_SCRIPT)
}

#[cfg(test)]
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
        let spec = manifest_runtime::builtin_runtime_spec(BackendId::Maxima)
            .expect("canonical Maxima manifest must compile");
        MaximaHandle {
            worker: WorkerBackend::spawn_runtime(spec, maxima_path, plot_dir, notify),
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
