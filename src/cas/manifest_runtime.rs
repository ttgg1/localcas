//! Generic manifest-driven backend runtime: discovery, script/command launch
//! compilation, and `BackendHandle` construction.
//!
//! Loading and compiling never execute anything. Processes are started only
//! by the existing worker supervisor, using argv-only `std::process::Command`
//! calls (no shell interpolation). Built-in manifests resolve their embedded
//! worker scripts through [`builtin_worker_script`]; user manifests resolve
//! script paths strictly relative to their manifest directory and confined to
//! that directory.
//!
//! Schema v2 JSON-lines workers have no manifest result-normalization rules;
//! embedded, external, and command JSON-lines workers speak the existing
//! protocol directly and own any text/LaTeX normalization or wrapper stripping
//! in their scripts. Declarative stateless `oneshot_cli` workers instead use
//! generic framing/timeout/kill handling and optional `[[worker.output_rules]]`.

use std::fs;
use std::io::Write as _;
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::cas::manifest::{
    builtin_manifests, builtin_worker_script, BackendManifest, DiscoveryMode, DiscoveryTarget,
    NormalizationRule, OneshotConfig, OneshotInputMode, OutputFraming, Template, VersionSource,
    WorkerEntryPoint, WorkerProtocol,
};
use crate::cas::protocol::ErrorInfo;
use crate::cas::regex_lite::RegexLite;
use crate::cas::worker::{self, Interpreter, RuntimeWorkerSpec, WorkerBackend};
use crate::cas::{BackendHandle, BackendId, BackendResult};

/// Result of manifest discovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestDiscovery {
    Python(Interpreter),
    Direct,
    /// Direct discovery with an optional validated target executable and its
    /// bound environment variables (for example program/version env bindings).
    DirectTarget(Interpreter),
}

enum ResolvedEntry {
    EmbeddedPython(Arc<String>),
    ExternalScript { path: PathBuf, relative: String },
    Command(Vec<String>),
}

enum OneshotProgram {
    External { path: PathBuf },
    Command(Vec<String>),
}

pub(crate) fn configure_child_process_group(command: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
}

const SPAWN_RETRY_ATTEMPTS: u32 = 20;
const SPAWN_RETRY_DELAY: Duration = Duration::from_millis(5);

/// Spawn a configured child, retrying only the transient `ETXTBSY` error
/// (for example while a concurrently forked child still holds the script
/// open). Other spawn errors are returned immediately, and the final error
/// after bounded retries is unchanged.
pub(crate) fn spawn_child_with_retry(command: &mut Command) -> std::io::Result<Child> {
    let mut attempt = 0;
    loop {
        match command.spawn() {
            Err(err)
                if err.kind() == std::io::ErrorKind::ExecutableFileBusy
                    && attempt + 1 < SPAWN_RETRY_ATTEMPTS =>
            {
                attempt += 1;
                std::thread::sleep(SPAWN_RETRY_DELAY);
            }
            result => return result,
        }
    }
}

/// Kill a spawned child and, on Unix, its whole process group so wrappers that
/// spawn helpers do not leak descendants on cancellation or timeout.
pub(crate) fn kill_child_tree(child: &mut Child) {
    #[cfg(unix)]
    {
        extern "C" {
            fn kill(pid: i32, signal: i32) -> i32;
        }
        let pid = child.id() as i32;
        unsafe {
            let _ = kill(-pid, 9);
        }
    }
    let _ = child.kill();
}

static NEXT_TEMP_PRELUDE: AtomicU64 = AtomicU64::new(0);

// BackendResult can carry optional structured plot data in addition to text
// fields; boxing the variant would add indirection across all oneshot callers.
#[allow(clippy::large_enum_variant)]
pub(crate) enum OneshotRunOutcome {
    Completed(BackendResult),
    Cancelled,
}

pub(crate) struct OneshotRuntime {
    display_name: String,
    program: OneshotProgram,
    static_args: Vec<String>,
    args_template: Option<Vec<String>>,
    manifest_env: Vec<(String, String)>,
    working_dir: Option<PathBuf>,
    timeout: Duration,
    config: OneshotConfig,
    spawn_error: Option<Template>,
}

struct PreludeTempDir {
    path: PathBuf,
}

impl Drop for PreludeTempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Maximum time to wait for a pipe reader/writer thread after the child has
/// exited or been killed. Escaped descendants can keep pipe handles open, so
/// joins must stay bounded instead of hanging the request thread forever.
const PIPE_JOIN_TIMEOUT: Duration = Duration::from_millis(500);

fn collect_reader_output(
    handle: std::thread::JoinHandle<()>,
    done: mpsc::Receiver<()>,
    buffer: Arc<Mutex<Vec<u8>>>,
) -> Vec<u8> {
    if done.recv_timeout(PIPE_JOIN_TIMEOUT).is_ok() {
        let _ = handle.join();
    } else {
        drop(handle);
    }
    buffer.lock().map(|bytes| bytes.clone()).unwrap_or_default()
}

fn wait_stdin_writer(handle: std::thread::JoinHandle<()>, done: mpsc::Receiver<()>) {
    if done.recv_timeout(PIPE_JOIN_TIMEOUT).is_ok() {
        let _ = handle.join();
    } else {
        drop(handle);
    }
}

impl OneshotRuntime {
    fn failed_result(
        &self,
        kind: &str,
        message: String,
        stdout: String,
        stderr: String,
    ) -> BackendResult {
        BackendResult {
            ok: false,
            latex: None,
            text: None,
            stdout,
            stderr,
            image_path: None,
            plot_data: None,
            inspect_data: None,
            error: Some(ErrorInfo {
                kind: kind.to_string(),
                message,
            }),
        }
    }

    pub(crate) fn run(
        &self,
        code: &str,
        interpreter: &Interpreter,
        stop: &AtomicBool,
        child_slot: &Mutex<Option<Child>>,
    ) -> OneshotRunOutcome {
        let terminator = self.config.line_endings.terminator();
        let mut args: Vec<String> = self.static_args.clone();
        if let Some(template) = &self.args_template {
            for part in template {
                args.push(part.replace("{input}", code));
            }
        }
        let prelude_text = if self.config.prelude.is_empty() {
            String::new()
        } else {
            let mut text = String::new();
            for line in &self.config.prelude {
                text.push_str(line);
                text.push_str(terminator);
            }
            text
        };
        let mut temp_prelude: Option<PreludeTempDir> = None;
        if let Some(prelude_args) = &self.config.prelude_args {
            let counter = NEXT_TEMP_PRELUDE.fetch_add(1, Ordering::Relaxed);
            let dir_path = std::env::temp_dir()
                .join(format!("localcas-oneshot-{}-{counter}", std::process::id()));
            let _ = fs::remove_dir_all(&dir_path);
            if let Err(err) = fs::create_dir(&dir_path) {
                return OneshotRunOutcome::Completed(self.failed_result(
                    "SpawnError",
                    format!(
                        "{} failed to create prelude temporary directory: {err}",
                        self.display_name
                    ),
                    String::new(),
                    String::new(),
                ));
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&dir_path, fs::Permissions::from_mode(0o700));
            }
            let prelude_path = dir_path.join("prelude.txt");
            let write_result = (|| -> std::io::Result<()> {
                let mut options = fs::OpenOptions::new();
                options.write(true).create_new(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    options.mode(0o600);
                }
                let mut file = options.open(&prelude_path)?;
                file.write_all(prelude_text.as_bytes())
            })();
            if let Err(err) = write_result {
                let _ = fs::remove_dir_all(&dir_path);
                return OneshotRunOutcome::Completed(self.failed_result(
                    "SpawnError",
                    format!(
                        "{} failed to write prelude temporary file: {err}",
                        self.display_name
                    ),
                    String::new(),
                    String::new(),
                ));
            }
            temp_prelude = Some(PreludeTempDir { path: dir_path });
            let prelude_path_string = prelude_path.to_string_lossy().into_owned();
            for part in prelude_args {
                args.push(part.replace("{prelude_file}", &prelude_path_string));
            }
        }
        let stdin_input = match self.config.input {
            OneshotInputMode::Stdin => {
                let mut input = if self.config.prelude_args.is_some() {
                    String::new()
                } else {
                    prelude_text.clone()
                };
                input.push_str(code);
                if !matches!(
                    self.config.line_endings,
                    crate::cas::manifest::OneshotLineEndings::None
                ) {
                    input.push_str(terminator);
                }
                input
            }
            OneshotInputMode::Arg => {
                if self.config.prelude_args.is_some() {
                    String::new()
                } else {
                    prelude_text.clone()
                }
            }
        };

        let (program, base_args): (String, Vec<String>) = match &self.program {
            OneshotProgram::External { path } => (path.to_string_lossy().into_owned(), Vec::new()),
            OneshotProgram::Command(argv) => {
                if argv.is_empty() {
                    return OneshotRunOutcome::Completed(self.failed_result(
                        "SpawnError",
                        format!("{} worker command is empty", self.display_name),
                        String::new(),
                        String::new(),
                    ));
                }
                (argv[0].clone(), argv[1..].to_vec())
            }
        };
        let mut command = Command::new(&program);
        command.args(&base_args).args(&args);
        if let Some(dir) = &self.working_dir {
            command.current_dir(dir);
        }
        for (key, value) in &self.manifest_env {
            command.env(key, value);
        }
        for (key, value) in &interpreter.env {
            command.env(key, value);
        }
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        configure_child_process_group(&mut command);
        if stop.load(Ordering::SeqCst) {
            return OneshotRunOutcome::Cancelled;
        }
        let mut child = match spawn_child_with_retry(&mut command) {
            Ok(child) => child,
            Err(err) => {
                let err_text = err.to_string();
                let message = self
                    .spawn_error
                    .as_ref()
                    .and_then(|template| {
                        template.render(&[("program", &program), ("err", &err_text)])
                    })
                    .unwrap_or_else(|| {
                        format!(
                            "failed to start {} worker with {program}: {err_text}",
                            self.display_name
                        )
                    });
                return OneshotRunOutcome::Completed(self.failed_result(
                    "SpawnError",
                    message,
                    String::new(),
                    String::new(),
                ));
            }
        };
        let deadline = Instant::now() + self.timeout;
        let stdin_pipe = child.stdin.take();
        let stdout_pipe = child.stdout.take();
        let stderr_pipe = child.stderr.take();
        {
            let Ok(mut slot) = child_slot.lock() else {
                kill_child_tree(&mut child);
                let _ = child.wait();
                return OneshotRunOutcome::Completed(self.failed_result(
                    "ProcessError",
                    format!(
                        "{} failed to register worker process for cancellation",
                        self.display_name
                    ),
                    String::new(),
                    String::new(),
                ));
            };
            *slot = Some(child);
        }
        let stdout_buffer = Arc::new(Mutex::new(Vec::new()));
        let stdout_buffer_thread = stdout_buffer.clone();
        let (stdout_done_tx, stdout_done_rx) = mpsc::channel();
        let stdout_reader = std::thread::spawn(move || {
            if let Some(mut stdout) = stdout_pipe {
                use std::io::Read as _;
                let mut chunk = [0u8; 8192];
                loop {
                    match stdout.read(&mut chunk) {
                        Ok(0) | Err(_) => break,
                        Ok(count) => {
                            if let Ok(mut bytes) = stdout_buffer_thread.lock() {
                                bytes.extend_from_slice(&chunk[..count]);
                            }
                        }
                    }
                }
            }
            let _ = stdout_done_tx.send(());
        });
        let stderr_buffer = Arc::new(Mutex::new(Vec::new()));
        let stderr_buffer_thread = stderr_buffer.clone();
        let (stderr_done_tx, stderr_done_rx) = mpsc::channel();
        let stderr_reader = std::thread::spawn(move || {
            if let Some(mut stderr) = stderr_pipe {
                use std::io::Read as _;
                let mut chunk = [0u8; 8192];
                loop {
                    match stderr.read(&mut chunk) {
                        Ok(0) | Err(_) => break,
                        Ok(count) => {
                            if let Ok(mut bytes) = stderr_buffer_thread.lock() {
                                bytes.extend_from_slice(&chunk[..count]);
                            }
                        }
                    }
                }
            }
            let _ = stderr_done_tx.send(());
        });
        // Write stdin on a helper thread so a child that does not read input
        // cannot block timeout/cancellation monitoring. The child is already
        // registered in `child_slot` and the deadline is already running.
        let (stdin_done_tx, stdin_done_rx) = mpsc::channel();
        let stdin_writer = std::thread::spawn(move || {
            if let Some(mut stdin) = stdin_pipe {
                let _ = stdin.write_all(stdin_input.as_bytes());
                let _ = stdin.flush();
            }
            let _ = stdin_done_tx.send(());
        });
        let mut timed_out = false;
        let mut cancelled = false;
        let mut wait_error: Option<String> = None;
        let status = loop {
            if stop.load(Ordering::SeqCst) {
                cancelled = true;
                if let Ok(mut slot) = child_slot.lock() {
                    if let Some(mut child) = slot.take() {
                        kill_child_tree(&mut child);
                        let _ = child.wait();
                    }
                }
                break None;
            }
            let poll = {
                let Ok(mut slot) = child_slot.lock() else {
                    break None;
                };
                let Some(child) = slot.as_mut() else {
                    break None;
                };
                match child.try_wait() {
                    Ok(Some(status)) => {
                        slot.take();
                        Some(Ok(Some(status)))
                    }
                    Ok(None) => Some(Ok(None)),
                    Err(err) => {
                        if let Some(mut child) = slot.take() {
                            kill_child_tree(&mut child);
                            let _ = child.wait();
                        }
                        Some(Err(err))
                    }
                }
            };
            match poll {
                Some(Ok(Some(status))) => break Some(status),
                Some(Ok(None)) => {
                    if Instant::now() >= deadline {
                        timed_out = true;
                        if let Ok(mut slot) = child_slot.lock() {
                            if let Some(mut child) = slot.take() {
                                kill_child_tree(&mut child);
                                let _ = child.wait();
                            }
                        }
                        break None;
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
                Some(Err(err)) => {
                    wait_error = Some(err.to_string());
                    break None;
                }
                None => break None,
            }
        };
        let stdout_bytes = collect_reader_output(stdout_reader, stdout_done_rx, stdout_buffer);
        let stderr_bytes = collect_reader_output(stderr_reader, stderr_done_rx, stderr_buffer);
        wait_stdin_writer(stdin_writer, stdin_done_rx);
        let _ = &mut temp_prelude;
        if let Some(err) = wait_error {
            return OneshotRunOutcome::Completed(self.failed_result(
                "ProcessError",
                format!(
                    "{} failed to wait for worker process: {err}",
                    self.display_name
                ),
                String::from_utf8_lossy(&stdout_bytes).into_owned(),
                String::from_utf8_lossy(&stderr_bytes).into_owned(),
            ));
        }
        if cancelled {
            return OneshotRunOutcome::Cancelled;
        }
        let stdout = String::from_utf8_lossy(&stdout_bytes).into_owned();
        let stderr = String::from_utf8_lossy(&stderr_bytes).into_owned();
        if timed_out {
            return OneshotRunOutcome::Completed(self.failed_result(
                "Timeout",
                format!(
                    "{} evaluation timed out after {} s",
                    self.display_name,
                    self.timeout.as_secs()
                ),
                stdout,
                stderr,
            ));
        }
        let Some(status) = status else {
            return OneshotRunOutcome::Completed(self.failed_result(
                "ProcessError",
                format!(
                    "{} worker process terminated unexpectedly",
                    self.display_name
                ),
                stdout,
                stderr,
            ));
        };
        let exit_code = status.code();
        let is_listed_error =
            exit_code.is_some_and(|code| self.config.error_exit_codes.contains(&code));
        if is_listed_error || (!status.success() && !is_listed_error) {
            let detail = if !stderr.trim().is_empty() {
                stderr.trim().to_string()
            } else if let Ok(text) = self.extract_output(&stdout) {
                text.trim().to_string()
            } else {
                String::new()
            };
            let code = exit_code
                .map(|code| code.to_string())
                .unwrap_or_else(|| status.to_string());
            if is_listed_error {
                let message = if detail.is_empty() {
                    format!("command exited with status {code}")
                } else {
                    detail
                };
                return OneshotRunOutcome::Completed(self.failed_result(
                    "EvaluationError",
                    message,
                    stdout,
                    stderr,
                ));
            }
            let message = if detail.is_empty() {
                format!("command exited with status {code}")
            } else {
                format!("command exited with status {code}: {detail}")
            };
            return OneshotRunOutcome::Completed(self.failed_result(
                "ProcessError",
                message,
                stdout,
                stderr,
            ));
        }
        if self.config.stderr_is_error && !stderr.trim().is_empty() {
            return OneshotRunOutcome::Completed(self.failed_result(
                "StderrError",
                stderr.trim().to_string(),
                stdout,
                stderr,
            ));
        }
        let extracted = match self.extract_output(&stdout) {
            Ok(text) => text,
            Err(message) => {
                return OneshotRunOutcome::Completed(self.failed_result(
                    "OutputFormatError",
                    message,
                    stdout,
                    stderr,
                ))
            }
        };
        let normalized = self.normalize_output(&extracted);
        OneshotRunOutcome::Completed(BackendResult {
            ok: true,
            latex: None,
            text: Some(normalized),
            stdout,
            stderr,
            image_path: None,
            plot_data: None,
            inspect_data: None,
            error: None,
        })
    }

    fn extract_output(&self, stdout: &str) -> Result<String, String> {
        let trimmed = stdout.trim_end_matches(['\r', '\n']);
        match &self.config.output_framing {
            OutputFraming::WholeStdout => Ok(trimmed.to_string()),
            OutputFraming::LastLine => Ok(trimmed
                .rsplit('\n')
                .next()
                .unwrap_or("")
                .trim_end_matches('\r')
                .to_string()),
            OutputFraming::Markers { begin, end } => {
                let Some(begin_index) = stdout.find(begin) else {
                    return Err(format!(
                        "{} output is missing begin marker `{begin}`",
                        self.display_name
                    ));
                };
                let rest = &stdout[begin_index + begin.len()..];
                let Some(end_index) = rest.find(end) else {
                    return Err(format!(
                        "{} output is missing end marker `{end}`",
                        self.display_name
                    ));
                };
                let mut content = &rest[..end_index];
                if let Some(stripped) = content.strip_prefix("\r\n") {
                    content = stripped;
                } else if let Some(stripped) = content.strip_prefix('\n') {
                    content = stripped;
                }
                if let Some(stripped) = content.strip_suffix("\r\n") {
                    content = stripped;
                } else if let Some(stripped) = content.strip_suffix('\n') {
                    content = stripped;
                }
                Ok(content.to_string())
            }
        }
    }

    fn normalize_output(&self, text: &str) -> String {
        let mut value = text.to_string();
        for rule in &self.config.output_rules {
            value = match rule {
                NormalizationRule::Trim => value.trim().to_string(),
                NormalizationRule::StripPrefix(prefix) => value
                    .strip_prefix(prefix.as_str())
                    .map(str::to_string)
                    .unwrap_or(value),
                NormalizationRule::StripSuffix(suffix) => value
                    .strip_suffix(suffix.as_str())
                    .map(str::to_string)
                    .unwrap_or(value),
                NormalizationRule::Replace {
                    pattern,
                    replacement,
                } => value.replace(pattern.as_str(), replacement.as_str()),
                NormalizationRule::RegexReplace {
                    pattern,
                    replacement,
                } => RegexLite::compile(pattern)
                    .map(|regex| regex.replace_all(&value, replacement))
                    .unwrap_or(value),
            };
        }
        value
    }
}

static BUILTIN_MANIFESTS: OnceLock<Vec<BackendManifest>> = OnceLock::new();

/// Cached canonical built-in manifest for a built-in backend id.
pub(crate) fn builtin_manifest(id: BackendId) -> Option<&'static BackendManifest> {
    let manifests = BUILTIN_MANIFESTS.get_or_init(|| {
        builtin_manifests().expect("canonical built-in manifests must remain valid")
    });
    manifests
        .iter()
        .find(|manifest| manifest.backend_id() == Some(id))
}

/// Extract the first version token from manifest target probe output.
///
/// When `marker` is present, the first line containing the marker is used;
/// otherwise the first line of the output is used. The first whitespace token
/// starting with an ASCII digit and containing only `0-9 . - _ +` wins, with
/// trailing punctuation trimmed.
pub fn parse_target_version(output: &str, marker: Option<&str>) -> Option<String> {
    for line in output.lines() {
        if let Some(marker) = marker {
            if !line.contains(marker) {
                continue;
            }
        }
        for raw in line.split_whitespace() {
            let trimmed = raw.trim_end_matches(|ch: char| {
                !ch.is_ascii_alphanumeric() && !matches!(ch, '.' | '-' | '_' | '+')
            });
            let token = trimmed.trim_end_matches('.');
            if !token.starts_with(|ch: char| ch.is_ascii_digit()) {
                continue;
            }
            if !token
                .chars()
                .all(|ch| ch.is_ascii_digit() || matches!(ch, '.' | '-' | '_' | '+'))
            {
                continue;
            }
            if !token.is_empty() {
                return Some(token.to_string());
            }
        }
    }
    None
}

/// Validate a manifest's target executable (override/env/candidates) and return
/// `(program path, "<display_name> <version>")`.
pub fn discover_manifest_target(
    target: &DiscoveryTarget,
    display_name: &str,
    override_exe: Option<&str>,
) -> Result<(String, String), String> {
    let env_program = target
        .program_env
        .as_ref()
        .and_then(|key| std::env::var(key).ok());
    let explicit = override_exe
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or_else(|| {
            env_program
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
        });
    if let Some(path) = explicit {
        let version = probe_target_version(path, target, display_name).map_err(|err| {
            target
                .override_error
                .as_ref()
                .and_then(|template| template.render(&[("path", path), ("err", &err)]))
                .unwrap_or_else(|| {
                    format!(
                        "failed to find a {display_name} interpreter at `{path}`: {err}; install {display_name} or set a valid override path in Settings ({display_name} executable)"
                    )
                })
        })?;
        return Ok((path.to_string(), version));
    }

    let mut failures = Vec::new();
    for candidate in &target.program_candidates {
        match probe_target_version(candidate, target, display_name) {
            Ok(version) => return Ok((candidate.clone(), version)),
            Err(err) => failures.push(format!("{candidate}: {err}")),
        }
    }
    let rendered = target
        .missing_error
        .render(&[("failures", &failures.join("; "))])
        .ok_or_else(|| {
            format!("{display_name} discovery target missing_error template could not be rendered")
        })?;
    Err(rendered)
}

fn format_probe_timeout(timeout: Duration) -> String {
    if timeout.subsec_nanos() == 0 {
        format!("timed out after {}s", timeout.as_secs())
    } else {
        format!("timed out after {:.3}s", timeout.as_secs_f64())
    }
}

pub(crate) fn run_probe_command(
    program: &str,
    args: &[String],
    timeout: Duration,
) -> Result<(std::process::ExitStatus, Vec<u8>, Vec<u8>), String> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    configure_child_process_group(&mut command);
    let mut child = spawn_child_with_retry(&mut command).map_err(|err| err.to_string())?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let (stdout_tx, stdout_rx) = mpsc::channel();
    let stdout_reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut stdout) = stdout {
            use std::io::Read as _;
            let _ = stdout.read_to_end(&mut bytes);
        }
        let _ = stdout_tx.send(bytes);
    });
    let (stderr_tx, stderr_rx) = mpsc::channel();
    let stderr_reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut stderr) = stderr {
            use std::io::Read as _;
            let _ = stderr.read_to_end(&mut bytes);
        }
        let _ = stderr_tx.send(bytes);
    });
    let deadline = std::time::Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if std::time::Instant::now() >= deadline {
                    kill_child_tree(&mut child);
                    let _ = child.wait();
                    // Do not join the pipe readers unboundedly: an escaped
                    // descendant can keep stdout/stderr open after the killed
                    // process group is gone.
                    drop(stdout_reader);
                    drop(stderr_reader);
                    return Err(format_probe_timeout(timeout));
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(err) => {
                kill_child_tree(&mut child);
                let _ = child.wait();
                drop(stdout_reader);
                drop(stderr_reader);
                return Err(err.to_string());
            }
        }
    };
    let stdout = match stdout_rx.recv_timeout(PIPE_JOIN_TIMEOUT) {
        Ok(bytes) => {
            let _ = stdout_reader.join();
            bytes
        }
        Err(_) => {
            drop(stdout_reader);
            Vec::new()
        }
    };
    let stderr = match stderr_rx.recv_timeout(PIPE_JOIN_TIMEOUT) {
        Ok(bytes) => {
            let _ = stderr_reader.join();
            bytes
        }
        Err(_) => {
            drop(stderr_reader);
            Vec::new()
        }
    };
    Ok((status, stdout, stderr))
}

fn probe_target_version(
    path: &str,
    target: &DiscoveryTarget,
    display_name: &str,
) -> Result<String, String> {
    let timeout = Duration::from_secs(target.probe_timeout_secs.max(1));
    let (status, stdout_bytes, stderr_bytes) =
        run_probe_command(path, &target.version_args, timeout).map_err(|err| {
            target
                .startup_error
                .as_ref()
                .and_then(|template| template.render(&[("path", path), ("err", &err)]))
                .unwrap_or(err)
        })?;
    let stdout = String::from_utf8_lossy(&stdout_bytes);
    let stderr = String::from_utf8_lossy(&stderr_bytes);
    let mut combined = stdout.to_string();
    if !stderr.is_empty() {
        if !combined.is_empty() {
            combined.push('\n');
        }
        combined.push_str(&stderr);
    }
    let selected = match target.version_source {
        VersionSource::Stdout => stdout.into_owned(),
        VersionSource::Stderr => stderr.into_owned(),
        VersionSource::Both => combined.clone(),
    };
    let label = target
        .command_label
        .as_deref()
        .filter(|label| !label.is_empty())
        .or_else(|| {
            Path::new(path)
                .file_name()
                .and_then(|name| name.to_str())
                .filter(|name| !name.is_empty())
        })
        .unwrap_or(path);
    let args = target.version_args.join(" ");
    if !status.success() {
        let detail = combined.trim();
        return Err(if detail.is_empty() {
            format!("{label} {args} exited with {status}")
        } else {
            format!("{label} {args} exited with {status}: {detail}")
        });
    }
    let token = match target.version_regex.as_deref() {
        Some(pattern) => RegexLite::compile(pattern)
            .ok()
            .and_then(|regex| regex.first_capture(&selected)),
        None => parse_target_version(&selected, target.version_marker.as_deref()),
    }
    .ok_or_else(|| {
        let detail = combined.trim();
        if detail.is_empty() {
            format!("{label} {args} produced no version output")
        } else {
            format!("unexpected {label} {args} output: {detail}")
        }
    })?;
    Ok(format!("{display_name} {token}"))
}

/// Run generic discovery for a manifest.
///
/// The returned error is the raw discovery failure (missing interpreter
/// template, target failure, or invalid backend name). The worker supervisor
/// applies the manifest's `discovery_error` template on top of it.
pub fn discover_manifest(
    manifest: &BackendManifest,
    override_exe: Option<&str>,
) -> Result<ManifestDiscovery, String> {
    match manifest.discovery.mode {
        DiscoveryMode::Direct => match &manifest.discovery.target {
            Some(target) => {
                let display = manifest.backend.display_name.as_str();
                let (path, version) = discover_manifest_target(target, display, override_exe)?;
                let mut env = Vec::new();
                if let Some(key) = &target.program_env {
                    env.push((key.clone(), path.clone()));
                }
                if let Some(key) = &target.version_env {
                    env.push((key.clone(), version));
                }
                Ok(ManifestDiscovery::DirectTarget(Interpreter {
                    program: path,
                    prefix_args: Vec::new(),
                    env,
                }))
            }
            None => Ok(ManifestDiscovery::Direct),
        },
        DiscoveryMode::PythonProbe => {
            discover_python_probe(manifest, override_exe).map(ManifestDiscovery::Python)
        }
    }
}

struct PythonProbeDiscovery {
    interpreter: Interpreter,
    target: Option<(String, String)>,
}

fn discover_python_probe(
    manifest: &BackendManifest,
    override_exe: Option<&str>,
) -> Result<Interpreter, String> {
    discover_python_probe_detailed(manifest, override_exe, worker::PYTHON_PROBE_TIMEOUT)
        .map(|found| found.interpreter)
}

fn discover_python_probe_detailed(
    manifest: &BackendManifest,
    override_exe: Option<&str>,
    python_timeout: Duration,
) -> Result<PythonProbeDiscovery, String> {
    let display = manifest.backend.display_name.as_str();
    let probe = manifest
        .discovery
        .probe
        .as_deref()
        .ok_or_else(|| format!("{display} manifest is missing discovery.probe"))?;
    let mut target_env: Vec<(String, String)> = Vec::new();
    let mut resolved_target: Option<(String, String)> = None;
    let target_present = manifest.discovery.target.is_some();
    if let Some(target) = &manifest.discovery.target {
        let (path, version) = discover_manifest_target(target, display, override_exe)?;
        if let Some(key) = &target.program_env {
            target_env.push((key.clone(), path.clone()));
        }
        if let Some(key) = &target.version_env {
            target_env.push((key.clone(), version.clone()));
        }
        resolved_target = Some((path, version));
    }
    let env_override = if target_present || manifest.backend.override_env.is_empty() {
        None
    } else {
        std::env::var(&manifest.backend.override_env)
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    };
    let explicit_override = override_exe
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or(env_override);
    let mut candidates = Vec::new();
    if !target_present {
        if let Some(exe) = explicit_override {
            candidates.push(Interpreter {
                program: exe,
                prefix_args: Vec::new(),
                env: Vec::new(),
            });
        }
    }
    for candidate in &manifest.discovery.candidates {
        candidates.push(Interpreter {
            program: candidate.program.clone(),
            prefix_args: candidate.args.clone(),
            env: Vec::new(),
        });
    }

    let mut failures = Vec::new();
    for candidate in &candidates {
        match worker::probe_python_with_timeout(candidate, probe, python_timeout) {
            Ok(()) => {
                let mut found = candidate.clone();
                if target_present {
                    found.env = target_env;
                }
                return Ok(PythonProbeDiscovery {
                    interpreter: found,
                    target: resolved_target,
                });
            }
            Err(err) => failures.push(format!(
                "{} {}: {}",
                candidate.program,
                candidate.prefix_args.join(" "),
                err
            )),
        }
    }
    let rendered = manifest
        .discovery
        .missing_interpreter_error
        .as_ref()
        .ok_or_else(|| {
            format!("{display} manifest is missing discovery.missing_interpreter_error")
        })?
        .render(&[("failures", &failures.join("; "))])
        .ok_or_else(|| {
            format!("{display} discovery missing_interpreter_error template could not be rendered")
        })?;
    Err(rendered)
}

/// Result of a non-mutating manifest availability probe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestProbe {
    pub version: Option<String>,
    pub detail: Option<String>,
}

fn describe_interpreter(interpreter: &Interpreter) -> String {
    if interpreter.prefix_args.is_empty() {
        interpreter.program.clone()
    } else {
        format!(
            "{} {}",
            interpreter.program,
            interpreter.prefix_args.join(" ")
        )
    }
}

/// Whether a manifest's discovery step accepts an explicit executable
/// override (`--python`/`--executable` in the CLI, settings overrides in the
/// app). Python-probe manifests and direct manifests with a target can use an
/// override; target-less direct manifests cannot.
pub fn manifest_uses_override(manifest: &BackendManifest) -> bool {
    manifest.discovery.target.is_some() || manifest.discovery.mode == DiscoveryMode::PythonProbe
}

/// Probe a manifest's declared discovery rules without spawning a worker or
/// mutating history. Pure discovery (no targets) returns `Available` with no
/// version; `direct` discovery without a target reports
/// `No discovery probe declared` explicitly.
pub fn probe_manifest(
    manifest: &BackendManifest,
    override_exe: Option<&str>,
) -> Result<ManifestProbe, String> {
    probe_manifest_with_timeout(manifest, override_exe, worker::PYTHON_PROBE_TIMEOUT)
}

pub(crate) fn probe_manifest_with_timeout(
    manifest: &BackendManifest,
    override_exe: Option<&str>,
    python_timeout: Duration,
) -> Result<ManifestProbe, String> {
    let display = manifest.backend.display_name.as_str();
    match manifest.discovery.mode {
        DiscoveryMode::Direct => match &manifest.discovery.target {
            Some(target) => {
                let (path, version) = discover_manifest_target(target, display, override_exe)?;
                Ok(ManifestProbe {
                    version: Some(version),
                    detail: Some(format!("{display} target: {path}")),
                })
            }
            None => Ok(ManifestProbe {
                version: None,
                detail: Some("No discovery probe declared".to_string()),
            }),
        },
        DiscoveryMode::PythonProbe => {
            let discovered =
                discover_python_probe_detailed(manifest, override_exe, python_timeout)?;
            let interpreter = describe_interpreter(&discovered.interpreter);
            match discovered.target {
                Some((path, version)) => Ok(ManifestProbe {
                    version: Some(version.clone()),
                    detail: Some(format!(
                        "Python 3 available: {interpreter}; {display} target `{path}` ({version})"
                    )),
                }),
                None => Ok(ManifestProbe {
                    version: None,
                    detail: Some(format!("Python 3 available: {interpreter}")),
                }),
            }
        }
    }
}

/// Run generic discovery for a manifest that requires a Python interpreter
/// (`python_probe` mode), rejecting `direct` manifests.
pub fn discover_manifest_interpreter(
    manifest: &BackendManifest,
    override_exe: Option<&str>,
) -> Result<Interpreter, String> {
    let display = manifest.backend.display_name.as_str();
    match discover_manifest(manifest, override_exe)? {
        ManifestDiscovery::Python(interpreter) => Ok(interpreter),
        ManifestDiscovery::Direct | ManifestDiscovery::DirectTarget(_) => Err(format!(
            "{display} uses direct discovery and has no Python interpreter to discover"
        )),
    }
}

fn discovery_error_formatter(
    manifest: &BackendManifest,
) -> impl Fn(&str) -> String + Send + Sync + 'static {
    let display = manifest.backend.display_name.clone();
    let template = manifest.discovery.discovery_error.clone();
    move |err: &str| {
        let prefix = format!("failed to find a {display} interpreter");
        if err.starts_with(&prefix) {
            return err.to_string();
        }
        match &template {
            Some(template) => template
                .render(&[("err", err)])
                .unwrap_or_else(|| format!("{prefix}: {err}")),
            None => err.to_string(),
        }
    }
}

fn validate_env_runtime(
    env: &std::collections::BTreeMap<String, String>,
    display: &str,
) -> Result<Vec<(String, String)>, String> {
    let mut values = Vec::with_capacity(env.len());
    for (key, value) in env {
        let mut chars = key.chars();
        let Some(first) = chars.next() else {
            return Err(format!(
                "{display} worker environment variable name is empty"
            ));
        };
        if !(first.is_ascii_alphabetic() || first == '_')
            || !chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            return Err(format!(
                "{display} worker environment variable name `{key}` is invalid"
            ));
        }
        if value.chars().any(|ch| ch == '\0' || ch.is_control()) {
            return Err(format!(
                "{display} worker environment variable `{key}` contains control characters"
            ));
        }
        values.push((key.clone(), value.clone()));
    }
    Ok(values)
}

fn validate_worker_args_runtime(args: &[String], display: &str) -> Result<(), String> {
    for (index, arg) in args.iter().enumerate() {
        if arg.chars().any(|ch| ch == '\0' || ch.is_control()) {
            return Err(format!(
                "{display} worker.args[{index}] contains control characters"
            ));
        }
    }
    Ok(())
}

fn validate_relative_script_path(path: &str, display: &str, kind: &str) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err(format!("{display} {kind} path must not be empty"));
    }
    if path.chars().any(|ch| ch == '\0' || ch.is_control()) {
        return Err(format!("{display} {kind} path contains control characters"));
    }
    let candidate = Path::new(path);
    if candidate.is_absolute() {
        return Err(format!(
            "{display} {kind} path `{path}` must be relative to the manifest directory"
        ));
    }
    if candidate.components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_) | Component::CurDir
        )
    }) {
        return Err(format!(
            "{display} {kind} path `{path}` must not contain current, parent, or root path components"
        ));
    }
    Ok(())
}

fn resolve_confined_file(
    manifest_dir: Option<&Path>,
    relative: &str,
    display: &str,
    kind: &str,
) -> Result<PathBuf, String> {
    validate_relative_script_path(relative, display, kind)?;
    let Some(manifest_dir) = manifest_dir else {
        return Err(format!(
            "{display} {kind} `{relative}` requires a manifest directory"
        ));
    };
    let base = fs::canonicalize(manifest_dir).map_err(|err| {
        format!(
            "{display} manifest directory `{}` cannot be resolved: {err}",
            manifest_dir.display()
        )
    })?;
    let candidate = base.join(relative);
    let resolved = fs::canonicalize(&candidate).map_err(|err| {
        format!(
            "{display} {kind} `{relative}` cannot be resolved from the manifest directory: {err}"
        )
    })?;
    if !resolved.starts_with(&base) {
        return Err(format!(
            "{display} {kind} `{relative}` escapes the manifest directory"
        ));
    }
    let metadata = fs::metadata(&resolved)
        .map_err(|err| format!("{display} {kind} `{relative}` cannot be inspected: {err}"))?;
    if !metadata.is_file() {
        return Err(format!(
            "{display} {kind} `{relative}` is not a regular file"
        ));
    }
    Ok(resolved)
}

fn resolve_confined_dir(
    manifest_dir: Option<&Path>,
    relative: &str,
    display: &str,
) -> Result<PathBuf, String> {
    let Some(manifest_dir) = manifest_dir else {
        return Err(format!(
            "{display} worker.working_dir `{relative}` requires a manifest directory"
        ));
    };
    let base = fs::canonicalize(manifest_dir).map_err(|err| {
        format!(
            "{display} manifest directory `{}` cannot be resolved: {err}",
            manifest_dir.display()
        )
    })?;
    let candidate = base.join(relative);
    let resolved = fs::canonicalize(&candidate).map_err(|err| {
        format!(
            "{display} worker.working_dir `{relative}` cannot be resolved from the manifest directory: {err}"
        )
    })?;
    if !resolved.starts_with(&base) {
        return Err(format!(
            "{display} worker.working_dir `{relative}` escapes the manifest directory"
        ));
    }
    let metadata = fs::metadata(&resolved).map_err(|err| {
        format!("{display} worker.working_dir `{relative}` cannot be inspected: {err}")
    })?;
    if !metadata.is_dir() {
        return Err(format!(
            "{display} worker.working_dir `{relative}` is not a directory"
        ));
    }
    Ok(resolved)
}

fn is_canonical_builtin_manifest(manifest: &BackendManifest) -> bool {
    manifest
        .backend_id()
        .and_then(builtin_manifest)
        .is_some_and(|canonical| canonical == manifest)
}

fn resolve_embedded_script(
    manifest: &BackendManifest,
    manifest_dir: Option<&Path>,
    relative: &str,
    display: &str,
) -> Result<String, String> {
    if is_canonical_builtin_manifest(manifest) {
        if let Some(script) = builtin_worker_script(relative) {
            return Ok(script.to_string());
        }
    }
    let resolved = resolve_confined_file(manifest_dir, relative, display, "embedded script")?;
    fs::read_to_string(&resolved)
        .map_err(|err| format!("{display} failed to read embedded script `{relative}`: {err}"))
}

fn check_external_script(path: &Path, relative: &str, display: &str) -> Result<(), String> {
    let metadata = fs::metadata(path).map_err(|err| {
        format!("{display} external script `{relative}` cannot be inspected: {err}")
    })?;
    if !metadata.is_file() {
        return Err(format!(
            "{display} external script `{relative}` is not a regular file"
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o111 == 0 {
            return Err(format!(
                "{display} external script `{relative}` is not executable"
            ));
        }
    }
    Ok(())
}

fn validate_command_runtime(argv: &[String], display: &str) -> Result<(), String> {
    let Some(program) = argv.first() else {
        return Err(format!("{display} worker.command must not be empty"));
    };
    if program.trim().is_empty() || program.chars().any(|ch| ch == '\0' || ch.is_control()) {
        return Err(format!(
            "{display} worker command program must be a non-empty string without control characters"
        ));
    }
    if program == "." || program == ".." {
        return Err(format!(
            "{display} worker command program must not be `.` or `..`"
        ));
    }
    for (index, arg) in argv.iter().enumerate().skip(1) {
        if arg.trim().is_empty() || arg.chars().any(|ch| ch == '\0' || ch.is_control()) {
            return Err(format!(
                "{display} worker.command[{index}] must be a non-empty string without control characters"
            ));
        }
    }
    Ok(())
}

fn resolve_entry(
    manifest: &BackendManifest,
    manifest_dir: Option<&Path>,
    display: &str,
) -> Result<ResolvedEntry, String> {
    match &manifest.worker.entry_point {
        WorkerEntryPoint::EmbeddedScript(path) => {
            let script = resolve_embedded_script(manifest, manifest_dir, path, display)?;
            Ok(ResolvedEntry::EmbeddedPython(Arc::new(script)))
        }
        WorkerEntryPoint::EmbeddedScripts(paths) => {
            if paths.is_empty() {
                return Err(format!(
                    "{display} worker.embedded_scripts must contain at least one script"
                ));
            }
            let mut combined = String::new();
            for path in paths {
                combined.push_str(&resolve_embedded_script(
                    manifest,
                    manifest_dir,
                    path,
                    display,
                )?);
            }
            Ok(ResolvedEntry::EmbeddedPython(Arc::new(combined)))
        }
        WorkerEntryPoint::ExternalScript(relative) => {
            let path = resolve_confined_file(manifest_dir, relative, display, "external script")?;
            check_external_script(&path, relative, display)?;
            Ok(ResolvedEntry::ExternalScript {
                path,
                relative: relative.clone(),
            })
        }
        WorkerEntryPoint::Command(argv) => {
            validate_command_runtime(argv, display)?;
            Ok(ResolvedEntry::Command(argv.clone()))
        }
    }
}

fn format_spawn_error(
    template: Option<&Template>,
    display: &str,
    program: &str,
    err: &str,
) -> String {
    if let Some(template) = template {
        if let Some(rendered) = template.render(&[("program", program), ("err", err)]) {
            return rendered;
        }
    }
    format!(
        "failed to start {display} proxy worker: failed to spawn worker with {program}: {err}; install Python 3 or check the {display} executable override in Settings ({display} executable)"
    )
}

fn apply_launch_env(
    command: &mut Command,
    manifest_env: &[(String, String)],
    interp: &Interpreter,
) {
    for (key, value) in manifest_env {
        command.env(key, value);
    }
    for (key, value) in &interp.env {
        command.env(key, value);
    }
}

/// Compile an owned runtime worker spec for a manifest without executing it.
///
/// For user manifests `manifest_dir` is the directory containing the manifest
/// file; script paths must resolve inside it. Built-in manifests pass `None`
/// and resolve embedded scripts through the compile-time built-in script map.
pub fn manifest_runtime_spec(
    manifest: &BackendManifest,
    manifest_dir: Option<&Path>,
) -> Result<Arc<RuntimeWorkerSpec>, String> {
    let id = manifest
        .backend_id()
        .ok_or_else(|| format!("invalid backend id `{}`", manifest.backend.id))?;
    let display = manifest.backend.display_name.clone();
    let descriptor = manifest.descriptor().ok_or_else(|| {
        format!("{display} manifest does not describe a valid backend descriptor")
    })?;
    let capabilities = manifest.capabilities.to_backend_capabilities(id);
    if manifest.worker.startup_timeout_secs == 0 {
        return Err(format!(
            "{display} worker.startup_timeout_secs must be at least 1"
        ));
    }
    validate_worker_args_runtime(&manifest.worker.args, &display)?;
    let manifest_env = validate_env_runtime(&manifest.worker.env, &display)?;
    let args = manifest.worker.args.clone();
    let spawn_error_template = manifest.worker.spawn_error.clone();
    let entry = resolve_entry(manifest, manifest_dir, &display)?;
    let oneshot = match manifest.worker.protocol {
        WorkerProtocol::JsonLines => None,
        WorkerProtocol::OneshotCli => {
            let config = manifest.worker.oneshot.clone().ok_or_else(|| {
                format!("{display} oneshot_cli worker is missing its declared oneshot config")
            })?;
            if config.timeout_secs == 0 {
                return Err(format!("{display} worker.timeout_secs must be at least 1"));
            }
            let working_dir = match &config.working_dir {
                Some(relative) => Some(resolve_confined_dir(manifest_dir, relative, &display)?),
                None => None,
            };
            let program = match &entry {
                ResolvedEntry::ExternalScript { path, .. } => {
                    OneshotProgram::External { path: path.clone() }
                }
                ResolvedEntry::Command(argv) => OneshotProgram::Command(argv.clone()),
                ResolvedEntry::EmbeddedPython(_) => {
                    return Err(format!(
                        "{display} oneshot_cli worker does not support embedded Python scripts"
                    ))
                }
            };
            Some(Arc::new(OneshotRuntime {
                display_name: display.clone(),
                program,
                static_args: args.clone(),
                args_template: config.args_template.clone(),
                manifest_env: manifest_env.clone(),
                working_dir,
                timeout: Duration::from_secs(config.timeout_secs),
                config,
                spawn_error: spawn_error_template.clone(),
            }))
        }
    };

    let discovery_manifest = manifest.clone();
    let discover = Box::new(move |override_exe: Option<&str>| {
        match discover_manifest(&discovery_manifest, override_exe)? {
            ManifestDiscovery::Python(interpreter) => Ok(interpreter),
            ManifestDiscovery::Direct => Ok(Interpreter {
                program: String::new(),
                prefix_args: Vec::new(),
                env: Vec::new(),
            }),
            ManifestDiscovery::DirectTarget(interpreter) => Ok(interpreter),
        }
    });
    let discovery_error = Box::new(discovery_error_formatter(manifest));

    let spawn_display = display.clone();
    let spawn = Box::new(move |interp: &Interpreter| -> Result<Child, String> {
        match &entry {
            ResolvedEntry::EmbeddedPython(script) => {
                if interp.program.trim().is_empty() {
                    return Err(format!(
                        "failed to start {spawn_display} worker: embedded scripts require discovery.mode = \"python_probe\" (no Python interpreter was selected)"
                    ));
                }
                worker::spawn_python_worker_owned_detailed(interp, script, &manifest_env, &args)
                    .map_err(|failure| {
                        format_spawn_error(
                            spawn_error_template.as_ref(),
                            &spawn_display,
                            &failure.program,
                            &failure.message,
                        )
                    })
            }
            ResolvedEntry::ExternalScript { path, relative } => {
                check_external_script(path, relative, &spawn_display)?;
                let mut command = Command::new(path);
                command.args(&args);
                apply_launch_env(&mut command, &manifest_env, interp);
                command
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped());
                spawn_child_with_retry(&mut command).map_err(|err| {
                    if spawn_error_template.is_some() {
                        format_spawn_error(
                            spawn_error_template.as_ref(),
                            &spawn_display,
                            &path.display().to_string(),
                            &err.to_string(),
                        )
                    } else {
                        format!("failed to start {spawn_display} worker script `{relative}`: {err}")
                    }
                })
            }
            ResolvedEntry::Command(argv) => {
                validate_command_runtime(argv, &spawn_display)?;
                let program = &argv[0];
                let mut command = Command::new(program);
                command.args(&argv[1..]).args(&args);
                apply_launch_env(&mut command, &manifest_env, interp);
                command
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped());
                spawn_child_with_retry(&mut command).map_err(|err| {
                    if spawn_error_template.is_some() {
                        format_spawn_error(
                            spawn_error_template.as_ref(),
                            &spawn_display,
                            program,
                            &err.to_string(),
                        )
                    } else {
                        format!("failed to start {spawn_display} worker command `{program}`: {err}")
                    }
                })
            }
        }
    });
    Ok(Arc::new(RuntimeWorkerSpec::new(
        id,
        descriptor,
        capabilities,
        manifest.backend.raw_code_label.clone(),
        manifest.backend.thread_prefix.clone(),
        Duration::from_secs(manifest.worker.startup_timeout_secs),
        discover,
        discovery_error,
        spawn,
        oneshot,
    )))
}

/// Spawn the generic worker backend described by a validated manifest.
#[allow(clippy::too_many_arguments)]
pub fn spawn_worker_from_manifest(
    manifest: &BackendManifest,
    manifest_dir: Option<&Path>,
    override_exe: Option<String>,
    plot_dir: PathBuf,
    notify: Arc<dyn Fn() + Send + Sync>,
) -> Result<BackendHandle, String> {
    let spec = manifest_runtime_spec(manifest, manifest_dir)?;
    Ok(BackendHandle::new(Box::new(WorkerBackend::spawn_runtime(
        spec,
        override_exe,
        plot_dir,
        notify,
    ))))
}

pub(crate) fn spawn_builtin_manifest(
    id: BackendId,
    override_exe: Option<String>,
    plot_dir: PathBuf,
    notify: Arc<dyn Fn() + Send + Sync>,
) -> BackendHandle {
    let Some(manifest) = builtin_manifest(id) else {
        return BackendHandle::spawn_error(
            id,
            format!("built-in backend `{}` has no manifest", id.as_str()),
        );
    };
    match spawn_worker_from_manifest(manifest, None, override_exe, plot_dir, notify) {
        Ok(handle) => handle,
        Err(message) => BackendHandle::spawn_error(id, message),
    }
}

pub(crate) fn discover_builtin_interpreter(
    id: BackendId,
    override_exe: Option<&str>,
) -> Result<Interpreter, String> {
    let manifest = builtin_manifest(id)
        .ok_or_else(|| format!("built-in backend `{}` has no manifest", id.as_str()))?;
    discover_manifest_interpreter(manifest, override_exe)
}

pub(crate) fn builtin_embedded_script(id: BackendId) -> Result<String, String> {
    let manifest = builtin_manifest(id)
        .ok_or_else(|| format!("built-in backend `{}` has no manifest", id.as_str()))?;
    let display = manifest.backend.display_name.clone();
    match &manifest.worker.entry_point {
        WorkerEntryPoint::EmbeddedScript(path) => {
            resolve_embedded_script(manifest, None, path, &display)
        }
        WorkerEntryPoint::EmbeddedScripts(paths) => {
            let mut combined = String::new();
            for path in paths {
                combined.push_str(&resolve_embedded_script(manifest, None, path, &display)?);
            }
            Ok(combined)
        }
        other => Err(format!(
            "built-in backend `{}` does not use an embedded script (found {other:?})",
            id.as_str()
        )),
    }
}

#[cfg(test)]
#[path = "manifest_runtime_tests.rs"]
mod tests;
