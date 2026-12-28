//! Local Qalculate! backend adapter over the generic worker runtime.
//!
//! Qalculate!'s `qalc` executable does not speak the localcas JSON-lines
//! protocol, so discovery validates a Qalculate! executable (and captures its
//! version), finds a Python 3 interpreter, and spawns an embedded stdlib-only
//! Python proxy worker that runs one-shot `qalc` invocations with isolated
//! configuration directories and ordered assignment preludes.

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

/// Embedded, self-contained Qalculate! proxy JSON-lines worker script.
pub const WORKER_SCRIPT: &str = include_str!("worker/qalculate_worker.py");

pub const QALCULATE_PATH_ENV: &str = "LOCALCAS_QALC_PATH";
pub const QALCULATE_VERSION_ENV: &str = "LOCALCAS_QALC_VERSION";

#[cfg(test)]
const PYTHON_PROBE: &str = "import subprocess, sys; sys.exit(0 if sys.version_info[0] >= 3 else 1)";

#[cfg(test)]
const PYTHON_DEFAULT_CANDIDATES: &[InterpreterCandidate] = &[
    InterpreterCandidate::new("python3", &[]),
    InterpreterCandidate::new("python", &[]),
    InterpreterCandidate::new("/usr/bin/python", &[]),
];

/// Provenance label shared by the built-in Qalculate! constants catalog.
pub const BUILTIN_CONSTANTS_CATALOG: &str = "Qalculate! built-in catalog";

const QALCULATE_CONSTANTS_MESSAGE: &str =
    "Qalculate! uses its built-in constants catalog; runtime SciPy physical constants are unavailable; select SageMath in Settings for runtime SciPy constants.";

#[cfg(test)]
fn qalculate_missing_interpreter_error(failures: &str) -> String {
    format!(
        "no Qalculate! interpreter was found; install Qalculate! (for example the qalc package) or set an override path in Settings (Qalculate! executable); tried: {failures}"
    )
}

#[cfg(test)]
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

/// Discover a valid Qalculate! executable plus Python 3 proxy interpreter.
///
/// An explicit override (or `LOCALCAS_QALC_PATH`) is validated directly with
/// `qalc --version`; otherwise `qalc` on `PATH` and `/usr/bin/qalc` are tried
/// in order.
pub fn discover_qalculate_interpreter(override_exe: Option<&str>) -> Result<Interpreter, String> {
    manifest_runtime::discover_builtin_interpreter(BackendId::Qalculate, override_exe)
}

#[cfg(test)]
fn spawn_worker(interp: &Interpreter) -> Result<Child, String> {
    worker::spawn_python_worker(interp, WORKER_SCRIPT).map_err(|err| {
        format!(
            "failed to start Qalculate! proxy worker: {err}; install Python 3 or check the Qalculate! executable override in Settings (Qalculate! executable)"
        )
    })
}

#[cfg(test)]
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
        let spec = manifest_runtime::builtin_runtime_spec(BackendId::Qalculate)
            .expect("canonical Qalculate! manifest must compile");
        QalculateHandle {
            worker: WorkerBackend::spawn_runtime(spec, qalc_path, plot_dir, notify),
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
