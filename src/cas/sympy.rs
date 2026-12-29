//! Local SymPy backend adapter over the generic worker runtime.

#[cfg(test)]
use std::process::Child;

use crate::cas::manifest_runtime;
use crate::cas::worker::Interpreter;
#[cfg(test)]
use crate::cas::worker::{self, InterpreterCandidate, WorkerSpec};
#[cfg(test)]
use crate::cas::BackendCapabilities;
use crate::cas::BackendId;

/// Embedded, self-contained SymPy JSON-lines worker script.
pub const WORKER_SCRIPT: &str = concat!(
    include_str!("worker/inspect_common.py"),
    include_str!("worker/sympy_worker.py"),
);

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

#[cfg(test)]
#[path = "sympy_tests.rs"]
mod tests;
