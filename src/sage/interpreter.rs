use std::process::Child;

#[cfg(test)]
use crate::cas::worker::WORKER_SCRIPT_CHUNK_BYTES as CHUNK_BYTES;
use crate::cas::worker::{self, InterpreterCandidate, WorkerSpec};
use crate::cas::{BackendCapabilities, BackendId};

pub use crate::cas::worker::Interpreter;

pub const WORKER_SCRIPT: &str = concat!(
    include_str!("worker/00_prelude.py"),
    include_str!("worker/10_names.py"),
    include_str!("worker/20_validation.py"),
    include_str!("worker/25_distributions.py"),
    include_str!("worker/27_statistics.py"),
    include_str!("worker/28_constants.py"),
    include_str!("worker/29_units_catalog.py"),
    include_str!("worker/29_units_engine.py"),
    include_str!("worker/29_units_format.py"),
    include_str!("worker/30_helpers.py"),
    include_str!("worker/40_special.py"),
    include_str!("worker/45_integration_steps.py"),
    include_str!("worker/50_eval.py"),
    include_str!("worker/60_main.py"),
);

const SAGE_PROBE: &str = "import sage.all; from sage.repl.preparse import preparse";

const SAGE_DEFAULT_CANDIDATES: &[InterpreterCandidate] = &[
    InterpreterCandidate::new("sage", &["-python"]),
    InterpreterCandidate::new("python3", &[]),
    InterpreterCandidate::new("python", &[]),
    InterpreterCandidate::new("/usr/bin/python", &[]),
];

fn sage_missing_interpreter_error(failures: &str) -> String {
    format!("no Python interpreter able to import sage.all was found; tried: {failures}")
}

fn sage_discovery_error(err: &str) -> String {
    format!("failed to find a Sage-capable Python interpreter: {err}")
}

pub(crate) static SAGE_WORKER_SPEC: WorkerSpec = WorkerSpec {
    id: BackendId::Sage,
    capabilities: BackendCapabilities::sage(),
    probe_code: SAGE_PROBE,
    default_candidates: SAGE_DEFAULT_CANDIDATES,
    missing_interpreter_error: sage_missing_interpreter_error,
    discovery_error: sage_discovery_error,
    spawn_worker,
    custom_discovery: None,
    thread_prefix: "sage",
    raw_code_label: "raw Sage",
};

#[cfg(test)]
const WORKER_SCRIPT_CHUNK_BYTES: usize = CHUNK_BYTES;

/// Find a Python interpreter that can import `sage.all`.
///
/// Candidates are probed in order: the optional override (treated as a Python
/// executable), `sage -python`, `python3`, `python`, and `/usr/bin/python`.
/// Failed candidates are skipped; the first successful probe wins.
pub fn discover_interpreter(override_exe: Option<&str>) -> Result<Interpreter, String> {
    worker::discover_interpreter(&SAGE_WORKER_SPEC, override_exe)
}

/// Spawn the long-lived Python worker with piped stdio.
pub fn spawn_worker(interp: &Interpreter) -> Result<Child, String> {
    worker::spawn_python_worker(interp, WORKER_SCRIPT)
}

/// Spawn the long-lived Python worker with optional environment overrides.
///
/// The embedded worker script is passed as UTF-8-safe `argv` chunks after a
/// small Python bootstrap so the combined script does not hit Linux's
/// per-argument limit and no temporary script file is created.
pub fn spawn_worker_with_env(interp: &Interpreter, envs: &[(&str, &str)]) -> Result<Child, String> {
    worker::spawn_python_worker_with_env(interp, WORKER_SCRIPT, envs)
}

#[cfg(test)]
fn worker_script_chunks() -> Vec<&'static str> {
    worker::worker_script_chunks(WORKER_SCRIPT)
}

#[cfg(test)]
#[path = "interpreter_tests.rs"]
mod tests;
