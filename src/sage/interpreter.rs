use std::process::{Child, Command, Stdio};

const WORKER_SCRIPT_CHUNK_BYTES: usize = 60 * 1024;
const WORKER_BOOTSTRAP: &str = "import sys; _a=sys.argv[1:]; sys.argv=sys.argv[:1]; exec(compile(\"\".join(_a), \"<localcas-worker>\", \"exec\"))";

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
/// The embedded worker script is passed as UTF-8-safe `argv` chunks after a
/// small Python bootstrap so the combined script does not hit Linux's
/// per-argument limit and no temporary script file is created.
pub fn spawn_worker_with_env(interp: &Interpreter, envs: &[(&str, &str)]) -> Result<Child, String> {
    let mut command = Command::new(&interp.program);
    command
        .args(&interp.prefix_args)
        .arg("-u")
        .arg("-c")
        .arg(WORKER_BOOTSTRAP);
    for chunk in worker_script_chunks() {
        command.arg(chunk);
    }
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in envs {
        command.env(key, value);
    }
    command
        .spawn()
        .map_err(|err| format!("failed to spawn worker with {}: {err}", interp.program))
}

fn worker_script_chunks() -> Vec<&'static str> {
    let mut chunks = Vec::new();
    let mut start = 0;
    while start < WORKER_SCRIPT.len() {
        let mut end = (start + WORKER_SCRIPT_CHUNK_BYTES).min(WORKER_SCRIPT.len());
        while end > start && !WORKER_SCRIPT.is_char_boundary(end) {
            end -= 1;
        }
        chunks.push(&WORKER_SCRIPT[start..end]);
        start = end;
    }
    chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_script_chunks_are_bounded_utf8_safe_and_reassemble() {
        let chunks = worker_script_chunks();
        assert!(
            chunks.len() >= 3,
            "worker script should require multiple argv chunks"
        );
        for chunk in &chunks {
            assert!(!chunk.is_empty());
            assert!(
                chunk.len() <= WORKER_SCRIPT_CHUNK_BYTES,
                "chunk exceeds limit: {}",
                chunk.len()
            );
        }
        assert_eq!(chunks.concat(), WORKER_SCRIPT);
        assert!(
            WORKER_SCRIPT.len() > 2 * WORKER_SCRIPT_CHUNK_BYTES,
            "combined worker script should exceed two chunks"
        );
    }
}
