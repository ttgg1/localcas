//! Local SymPy backend adapter over the generic worker runtime.

use std::path::PathBuf;
use std::process::Child;
use std::sync::mpsc::Receiver;
use std::sync::Arc;

use crate::cas::manifest_runtime;
use crate::cas::worker::{self, Interpreter, WorkerBackend};
#[cfg(test)]
use crate::cas::worker::{InterpreterCandidate, WorkerSpec};
use crate::cas::{
    BackendCapabilities, BackendDescriptor, BackendEvent, BackendId, BackendRequest, CasBackend,
};

/// Embedded, self-contained SymPy JSON-lines worker script.
pub const WORKER_SCRIPT: &str = include_str!("worker/sympy_worker.py");

#[cfg(test)]
const SYMPY_PROBE: &str = "import sympy";

#[cfg(test)]
const SYMPY_DEFAULT_CANDIDATES: &[InterpreterCandidate] = &[
    InterpreterCandidate::new("python3", &[]),
    InterpreterCandidate::new("python", &[]),
    InterpreterCandidate::new("/usr/bin/python", &[]),
];

#[cfg(test)]
fn sympy_missing_interpreter_error(failures: &str) -> String {
    format!(
        "no Python interpreter able to import sympy was found; install sympy or set the SymPy Python path in Settings; tried: {failures}"
    )
}

#[cfg(test)]
fn sympy_discovery_error(err: &str) -> String {
    format!("failed to find a SymPy-capable Python interpreter: {err}")
}

#[cfg(test)]
fn spawn_worker(interp: &Interpreter) -> Result<Child, String> {
    worker::spawn_python_worker(interp, WORKER_SCRIPT)
}

#[cfg(test)]
pub(crate) static SYMPY_WORKER_SPEC: WorkerSpec = WorkerSpec {
    id: BackendId::SymPy,
    capabilities: BackendCapabilities::sympy(),
    probe_code: SYMPY_PROBE,
    default_candidates: SYMPY_DEFAULT_CANDIDATES,
    missing_interpreter_error: sympy_missing_interpreter_error,
    discovery_error: sympy_discovery_error,
    spawn_worker,
    custom_discovery: None,
    thread_prefix: "sympy",
    raw_code_label: "raw SymPy code",
};

/// Find a Python interpreter that can import `sympy`.
///
/// Candidates are probed in order: the optional override (treated as a Python
/// executable), `python3`, `python`, and `/usr/bin/python`.
pub fn discover_interpreter(override_exe: Option<&str>) -> Result<Interpreter, String> {
    manifest_runtime::discover_builtin_interpreter(BackendId::SymPy, override_exe)
}

/// Spawn the long-lived SymPy worker process with piped stdio.
pub fn spawn_worker_process(interp: &Interpreter) -> Result<Child, String> {
    let manifest = manifest_runtime::builtin_manifest(BackendId::SymPy)
        .expect("canonical SymPy manifest must exist");
    let script = manifest_runtime::builtin_embedded_script(BackendId::SymPy)?;
    let envs: Vec<(String, String)> = manifest
        .worker
        .env
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    worker::spawn_python_worker_owned(interp, &script, &envs, &manifest.worker.args)
}

/// Process-backed SymPy backend handle using the generic worker runtime.
pub struct SymPyHandle {
    worker: WorkerBackend,
}

impl SymPyHandle {
    pub fn spawn(
        sympy_python: Option<String>,
        plot_dir: PathBuf,
        notify: Arc<dyn Fn() + Send + Sync>,
    ) -> SymPyHandle {
        let spec = manifest_runtime::builtin_runtime_spec(BackendId::SymPy)
            .expect("canonical SymPy manifest must compile");
        SymPyHandle {
            worker: WorkerBackend::spawn_runtime(spec, sympy_python, plot_dir, notify),
        }
    }

    pub fn discover_interpreter(override_exe: Option<&str>) -> Result<Interpreter, String> {
        discover_interpreter(override_exe)
    }
}

impl CasBackend for SymPyHandle {
    fn id(&self) -> BackendId {
        BackendId::SymPy
    }

    fn descriptor(&self) -> BackendDescriptor {
        BackendDescriptor::sympy()
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities::sympy()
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

#[cfg(test)]
#[path = "sympy_tests.rs"]
mod tests;
