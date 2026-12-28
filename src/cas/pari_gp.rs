//! Local PARI/GP backend adapter over the generic worker runtime.
//!
//! `gp` does not speak the localcas JSON-lines protocol, so discovery validates
//! a PARI/GP executable (and captures its version), finds a Python 3
//! interpreter, and spawns an embedded stdlib-only Python proxy worker that
//! owns one persistent `gp -f -q` child process.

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

/// Embedded, self-contained PARI/GP proxy JSON-lines worker script.
pub const WORKER_SCRIPT: &str = include_str!("worker/pari_gp_worker.py");

pub const PARI_GP_PATH_ENV: &str = "LOCALCAS_GP_PATH";
pub const PARI_GP_VERSION_ENV: &str = "LOCALCAS_GP_VERSION";

#[cfg(test)]
const PYTHON_PROBE: &str = "import subprocess, sys; sys.exit(0 if sys.version_info[0] >= 3 else 1)";

#[cfg(test)]
const PYTHON_DEFAULT_CANDIDATES: &[InterpreterCandidate] = &[
    InterpreterCandidate::new("python3", &[]),
    InterpreterCandidate::new("python", &[]),
    InterpreterCandidate::new("/usr/bin/python", &[]),
];

const PARI_GP_CONSTANTS_UNAVAILABLE_MESSAGE: &str =
    "Physical constants are unavailable in the PARI/GP backend; select SageMath in Settings for physical constants.";

#[cfg(test)]
fn pari_gp_missing_interpreter_error(failures: &str) -> String {
    format!(
        "failed to find a PARI/GP interpreter: no PARI/GP interpreter was found; install PARI/GP (for example the pari-gp package) or set an override path in Settings (PARI/GP executable); tried: {failures}"
    )
}

#[cfg(test)]
fn pari_gp_discovery_error(err: &str) -> String {
    if err.starts_with("failed to find a PARI/GP interpreter") {
        err.to_string()
    } else {
        format!("failed to find a PARI/GP interpreter: {err}")
    }
}

/// Parse `gp --version` output into the canonical `PARI/GP <version>` label.
///
/// GP prints its version banner on stderr as
/// `GP/PARI CALCULATOR Version <version> (...)`.
pub fn parse_pari_gp_version(output: &str) -> Option<String> {
    for line in output.lines() {
        let trimmed = line.trim();
        let Some(index) = trimmed.find("GP/PARI CALCULATOR Version") else {
            continue;
        };
        let rest = trimmed[index + "GP/PARI CALCULATOR Version".len()..].trim_start();
        let token = rest.split_whitespace().next()?;
        if !token.starts_with(|ch: char| ch.is_ascii_digit()) {
            continue;
        }
        if !token
            .chars()
            .all(|ch| ch.is_ascii_digit() || matches!(ch, '.' | '-' | '+'))
        {
            continue;
        }
        return Some(format!("PARI/GP {token}"));
    }
    None
}

/// Discover a valid PARI/GP executable plus Python 3 proxy interpreter.
///
/// An explicit override (or `LOCALCAS_GP_PATH`) is validated directly with
/// `gp --version`; otherwise `gp` on `PATH` and `/usr/bin/gp` are tried in
/// order.
pub fn discover_pari_gp_interpreter(override_exe: Option<&str>) -> Result<Interpreter, String> {
    manifest_runtime::discover_builtin_interpreter(BackendId::PariGp, override_exe)
}

#[cfg(test)]
fn spawn_worker(interp: &Interpreter) -> Result<Child, String> {
    worker::spawn_python_worker(interp, WORKER_SCRIPT).map_err(|err| {
        let detail = err.replace("failed to spawn worker", "could not launch worker");
        format!(
            "failed to start PARI/GP proxy worker: {detail}; install Python 3 or check the PARI/GP executable override in Settings (PARI/GP executable)"
        )
    })
}

#[cfg(test)]
pub(crate) static PARI_GP_WORKER_SPEC: WorkerSpec = WorkerSpec {
    id: BackendId::PariGp,
    capabilities: BackendCapabilities::pari_gp(),
    probe_code: PYTHON_PROBE,
    default_candidates: PYTHON_DEFAULT_CANDIDATES,
    missing_interpreter_error: pari_gp_missing_interpreter_error,
    discovery_error: pari_gp_discovery_error,
    spawn_worker,
    custom_discovery: Some(discover_pari_gp_interpreter),
    thread_prefix: "pari_gp",
    raw_code_label: "raw PARI/GP code",
};

/// Process-backed PARI/GP backend handle using the generic worker runtime.
pub struct PariGpHandle {
    worker: WorkerBackend,
}

impl PariGpHandle {
    pub fn spawn(
        gp_path: Option<String>,
        plot_dir: PathBuf,
        notify: Arc<dyn Fn() + Send + Sync>,
    ) -> PariGpHandle {
        let spec = manifest_runtime::builtin_runtime_spec(BackendId::PariGp)
            .expect("canonical PARI/GP manifest must compile");
        PariGpHandle {
            worker: WorkerBackend::spawn_runtime(spec, gp_path, plot_dir, notify),
        }
    }

    pub fn discover_interpreter(override_exe: Option<&str>) -> Result<Interpreter, String> {
        discover_pari_gp_interpreter(override_exe)
    }
}

impl CasBackend for PariGpHandle {
    fn id(&self) -> BackendId {
        BackendId::PariGp
    }

    fn descriptor(&self) -> BackendDescriptor {
        BackendDescriptor::pari_gp()
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities::pari_gp()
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

/// The exact friendly constants-unavailable message returned by the PARI/GP
/// proxy worker.
pub const fn constants_unavailable_message() -> &'static str {
    PARI_GP_CONSTANTS_UNAVAILABLE_MESSAGE
}

#[cfg(test)]
#[path = "pari_gp_tests.rs"]
mod tests;
