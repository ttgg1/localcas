//! Local PARI/GP backend adapter over the generic worker runtime.
//!
//! `gp` does not speak the localcas JSON-lines protocol, so discovery validates
//! a PARI/GP executable (and captures its version), finds a Python 3
//! interpreter, and spawns an embedded stdlib-only Python proxy worker that
//! owns one persistent `gp -f -q` child process.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::Receiver;
use std::sync::Arc;

use crate::cas::worker::{self, Interpreter, InterpreterCandidate, WorkerBackend, WorkerSpec};
use crate::cas::{
    BackendCapabilities, BackendDescriptor, BackendEvent, BackendId, BackendRequest, CasBackend,
};

/// Embedded, self-contained PARI/GP proxy JSON-lines worker script.
pub const WORKER_SCRIPT: &str = include_str!("worker/pari_gp_worker.py");

pub const PARI_GP_PATH_ENV: &str = "LOCALCAS_GP_PATH";
pub const PARI_GP_VERSION_ENV: &str = "LOCALCAS_GP_VERSION";

const PARI_GP_DEFAULT_CANDIDATES: &[&str] = &["gp", "/usr/bin/gp"];

const PYTHON_PROBE: &str = "import subprocess, sys; sys.exit(0 if sys.version_info[0] >= 3 else 1)";

const PYTHON_DEFAULT_CANDIDATES: &[InterpreterCandidate] = &[
    InterpreterCandidate::new("python3", &[]),
    InterpreterCandidate::new("python", &[]),
    InterpreterCandidate::new("/usr/bin/python", &[]),
];

const PARI_GP_CONSTANTS_UNAVAILABLE_MESSAGE: &str =
    "Physical constants are unavailable in the PARI/GP backend; select SageMath in Settings for physical constants.";

fn pari_gp_missing_interpreter_error(failures: &str) -> String {
    format!(
        "failed to find a PARI/GP interpreter: no PARI/GP interpreter was found; install PARI/GP (for example the pari-gp package) or set an override path in Settings (PARI/GP executable); tried: {failures}"
    )
}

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

fn probe_pari_gp(path: &str) -> Result<String, String> {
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
            format!("gp --version exited with {}", output.status)
        } else {
            format!("gp --version exited with {}: {detail}", output.status)
        });
    }
    parse_pari_gp_version(&combined).ok_or_else(|| {
        let detail = combined.trim();
        if detail.is_empty() {
            "gp --version produced no version output".to_string()
        } else {
            format!("unexpected gp --version output: {detail}")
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

fn discover_pari_gp_path(override_path: Option<&str>) -> Result<(String, String), String> {
    let env_path = std::env::var(PARI_GP_PATH_ENV).ok();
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
        let version = probe_pari_gp(path).map_err(|err| {
            format!(
                "failed to find a PARI/GP interpreter at `{path}`: {err}; install PARI/GP (for example the pari-gp package) or set a valid override path in Settings (PARI/GP executable)"
            )
        })?;
        return Ok((path.to_string(), version));
    }

    let mut failures = Vec::new();
    for candidate in PARI_GP_DEFAULT_CANDIDATES {
        match probe_pari_gp(candidate) {
            Ok(version) => return Ok(((*candidate).to_string(), version)),
            Err(err) => failures.push(format!("{candidate}: {err}")),
        }
    }
    Err(pari_gp_missing_interpreter_error(&failures.join("; ")))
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
        "no Python 3 interpreter able to launch the PARI/GP proxy was found; install Python 3; tried: {}",
        failures.join("; ")
    ))
}

/// Discover a valid PARI/GP executable plus Python 3 proxy interpreter.
///
/// An explicit override (or `LOCALCAS_GP_PATH`) is validated directly with
/// `gp --version`; otherwise `gp` on `PATH` and `/usr/bin/gp` are tried in
/// order.
pub fn discover_pari_gp_interpreter(override_exe: Option<&str>) -> Result<Interpreter, String> {
    let (gp_path, version) = discover_pari_gp_path(override_exe)?;
    let mut python = discover_python_proxy()?;
    python.env = vec![
        (PARI_GP_PATH_ENV.to_string(), gp_path),
        (PARI_GP_VERSION_ENV.to_string(), version),
    ];
    Ok(python)
}

fn spawn_worker(interp: &Interpreter) -> Result<Child, String> {
    worker::spawn_python_worker(interp, WORKER_SCRIPT).map_err(|err| {
        let detail = err.replace("failed to spawn worker", "could not launch worker");
        format!(
            "failed to start PARI/GP proxy worker: {detail}; install Python 3 or check the PARI/GP executable override in Settings (PARI/GP executable)"
        )
    })
}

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
        PariGpHandle {
            worker: WorkerBackend::spawn(&PARI_GP_WORKER_SPEC, gp_path, plot_dir, notify),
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
