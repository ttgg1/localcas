use std::process::{Child, Command, Stdio};

pub const WORKER_SCRIPT: &str = concat!(
    include_str!("worker/00_prelude.py"),
    include_str!("worker/10_names.py"),
    include_str!("worker/20_validation.py"),
    include_str!("worker/25_distributions.py"),
    include_str!("worker/27_statistics.py"),
    include_str!("worker/28_constants.py"),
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
    Command::new(&interp.program)
        .args(&interp.prefix_args)
        .arg("-u")
        .arg("-c")
        .arg(WORKER_SCRIPT)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| format!("failed to spawn worker with {}: {err}", interp.program))
}
