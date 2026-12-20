use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_WORKER_SCRIPT_ID: AtomicU64 = AtomicU64::new(0);

pub const WORKER_SCRIPT: &str = concat!(
    include_str!("worker/00_prelude.py"),
    include_str!("worker/10_names.py"),
    include_str!("worker/20_validation.py"),
    include_str!("worker/25_distributions.py"),
    include_str!("worker/27_statistics.py"),
    include_str!("worker/28_constants.py"),
    include_str!("worker/29_units.py"),
    include_str!("worker/30_helpers.py"),
    include_str!("worker/40_special.py"),
    include_str!("worker/50_eval.py"),
    include_str!("worker/60_main.py"),
);

const SAGE_PROBE: &str = "import sage.all; from sage.repl.preparse import preparse";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interpreter {
    pub program: String,
    pub prefix_args: Vec<String>,
}

/// Find a Python interpreter that can import `sage.all`.
///
/// Candidates are probed in order: the optional override (treated as a Python
/// executable), `sage -python`, `python3`, `python`, and `/usr/bin/python`.
/// Failed candidates are skipped; the first successful probe wins.
pub fn discover_interpreter(override_exe: Option<&str>) -> Result<Interpreter, String> {
    let mut candidates = Vec::new();
    if let Some(exe) = override_exe {
        candidates.push(Interpreter {
            program: exe.to_string(),
            prefix_args: Vec::new(),
        });
    }
    candidates.push(Interpreter {
        program: "sage".to_string(),
        prefix_args: vec!["-python".to_string()],
    });
    for program in ["python3", "python", "/usr/bin/python"] {
        candidates.push(Interpreter {
            program: program.to_string(),
            prefix_args: Vec::new(),
        });
    }

    let mut failures = Vec::new();
    for candidate in &candidates {
        match probe(candidate) {
            Ok(()) => return Ok(candidate.clone()),
            Err(err) => failures.push(format!(
                "{} {}: {}",
                candidate.program,
                candidate.prefix_args.join(" "),
                err
            )),
        }
    }

    Err(format!(
        "no Python interpreter able to import sage.all was found; tried: {}",
        failures.join("; ")
    ))
}

fn probe(interp: &Interpreter) -> Result<(), String> {
    let output = Command::new(&interp.program)
        .args(&interp.prefix_args)
        .arg("-c")
        .arg(SAGE_PROBE)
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

/// Spawn the long-lived Python worker with piped stdio.
pub fn spawn_worker(interp: &Interpreter) -> Result<Child, String> {
    spawn_worker_with_env(interp, &[])
}

/// Spawn the long-lived Python worker with optional environment overrides.
///
/// The embedded worker script is written to a temporary file instead of being
/// passed via `-c`, because the combined script can exceed Linux's per-argument
/// size limit. The worker removes its own script file as soon as it starts.
pub fn spawn_worker_with_env(interp: &Interpreter, envs: &[(&str, &str)]) -> Result<Child, String> {
    let script_path = std::env::temp_dir().join(format!(
        "localcas-worker-{}-{}.py",
        std::process::id(),
        NEXT_WORKER_SCRIPT_ID.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&script_path, WORKER_SCRIPT).map_err(|err| {
        format!(
            "failed to write worker script {}: {err}",
            script_path.display()
        )
    })?;
    let mut command = Command::new(&interp.program);
    command
        .args(&interp.prefix_args)
        .arg("-u")
        .arg(&script_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in envs {
        command.env(key, value);
    }
    command.spawn().map_err(|err| {
        let _ = std::fs::remove_file(&script_path);
        format!("failed to spawn worker with {}: {err}", interp.program)
    })
}
