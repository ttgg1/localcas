//! Backend-independent worker process lifecycle.
//!
//! The runtime owns interpreter discovery, one worker process per generation,
//! the one-in-flight FIFO queue, kill-and-replay cancellation, strict replay,
//! constants catalogs, and event notification. Backends customize it through a
//! [`WorkerSpec`] describing their identity, probe command, interpreter
//! candidates, embedded worker script/spawn function, and user-facing wording.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::cas::manifest_runtime::{
    kill_child_tree, run_probe_command, spawn_child_with_retry, OneshotRunOutcome, OneshotRuntime,
};
use crate::cas::protocol::{ConstantEntry, ErrorInfo, EvalKind, Request, Response};
use crate::cas::{
    BackendCapabilities, BackendDescriptor, BackendEvent, BackendId, BackendRequest, BackendResult,
    BackendStatus, CasBackend,
};
use crate::constants::ConstantsCatalog;

pub(crate) const WORKER_SCRIPT_CHUNK_BYTES: usize = 60 * 1024;
const WORKER_BOOTSTRAP: &str = "import sys; _a=sys.argv[1:]; sys.argv=sys.argv[:1]; exec(compile(\"\".join(_a), \"<localcas-worker>\", \"exec\"))";
const WORKER_BOOTSTRAP_WITH_ARGS: &str = "import sys; _a=sys.argv[1:]; _i=_a.index(\"--\") if \"--\" in _a else len(_a); _s=_a[:_i]; sys.argv=sys.argv[:1]+(_a[_i+1:] if _i < len(_a) else []); exec(compile(\"\".join(_s), \"<localcas-worker>\", \"exec\"))";

pub(crate) const HANDSHAKE_TIMEOUT_SECS: u64 = 60;
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(HANDSHAKE_TIMEOUT_SECS);
/// Request id used only for supervisor-internal requests (handshake, replay,
/// and the constants catalog). User-visible requests always complete or are
/// cancelled before a replay starts, so this id can never collide with an
/// in-flight user request; constants responses are matched by variant and
/// worker generation independently of user evals.
const INTERNAL_ID: u64 = u64::MAX;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interpreter {
    pub program: String,
    pub prefix_args: Vec<String>,
    /// Optional child-process environment overrides (for example the Maxima
    /// proxy worker's target executable path).
    pub env: Vec<(String, String)>,
}

/// One default interpreter candidate probed in order after the optional
/// user override.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InterpreterCandidate {
    pub program: &'static str,
    pub prefix_args: &'static [&'static str],
}

impl InterpreterCandidate {
    pub const fn new(program: &'static str, prefix_args: &'static [&'static str]) -> Self {
        Self {
            program,
            prefix_args,
        }
    }
}

/// Backend-specific interpreter discovery callback.
pub type CustomDiscovery = fn(Option<&str>) -> Result<Interpreter, String>;

pub(crate) type RuntimeDiscoveryFn =
    Box<dyn Fn(Option<&str>) -> Result<Interpreter, String> + Send + Sync>;
pub(crate) type RuntimeDiscoveryErrorFn = Box<dyn Fn(&str) -> String + Send + Sync>;
pub(crate) type RuntimeSpawnFn = Box<dyn Fn(&Interpreter) -> Result<Child, String> + Send + Sync>;

/// Owned runtime description of one worker backend.
///
/// Unlike the legacy static [`WorkerSpec`], this owns manifest-derived values
/// (labels, timeout, scripts, environment, and discovery rules) and is what the
/// generic manifest launcher hands to [`WorkerBackend`].
pub struct RuntimeWorkerSpec {
    pub(crate) id: BackendId,
    pub(crate) descriptor: BackendDescriptor,
    pub(crate) capabilities: BackendCapabilities,
    pub(crate) raw_code_label: String,
    pub(crate) thread_prefix: String,
    pub(crate) handshake_timeout: Duration,
    pub(crate) discover: RuntimeDiscoveryFn,
    pub(crate) discovery_error: RuntimeDiscoveryErrorFn,
    pub(crate) spawn: RuntimeSpawnFn,
    pub(crate) oneshot: Option<Arc<OneshotRuntime>>,
}

impl std::fmt::Debug for RuntimeWorkerSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RuntimeWorkerSpec")
            .field("id", &self.id)
            .field("descriptor", &self.descriptor)
            .field("capabilities", &self.capabilities)
            .field("raw_code_label", &self.raw_code_label)
            .field("thread_prefix", &self.thread_prefix)
            .field("handshake_timeout", &self.handshake_timeout)
            .field("oneshot", &self.oneshot.is_some())
            .finish()
    }
}

impl RuntimeWorkerSpec {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        id: BackendId,
        descriptor: BackendDescriptor,
        capabilities: BackendCapabilities,
        raw_code_label: String,
        thread_prefix: String,
        handshake_timeout: Duration,
        discover: RuntimeDiscoveryFn,
        discovery_error: RuntimeDiscoveryErrorFn,
        spawn: RuntimeSpawnFn,
        oneshot: Option<Arc<OneshotRuntime>>,
    ) -> Self {
        Self {
            id,
            descriptor,
            capabilities,
            raw_code_label,
            thread_prefix,
            handshake_timeout,
            discover,
            discovery_error,
            spawn,
            oneshot,
        }
    }

    pub(crate) fn from_legacy(spec: &'static WorkerSpec) -> Self {
        let descriptor = spec.descriptor();
        let capabilities = spec.capabilities;
        let id = spec.id;
        let raw_code_label = spec.raw_code_label.to_string();
        let thread_prefix = spec.thread_prefix.to_string();
        let discover: RuntimeDiscoveryFn =
            Box::new(move |override_exe| discover_interpreter(spec, override_exe));
        let discovery_error: RuntimeDiscoveryErrorFn =
            Box::new(move |err| (spec.discovery_error)(err));
        let spawn: RuntimeSpawnFn = Box::new(move |interp| (spec.spawn_worker)(interp));
        Self {
            id,
            descriptor,
            capabilities,
            raw_code_label,
            thread_prefix,
            handshake_timeout: HANDSHAKE_TIMEOUT,
            discover,
            discovery_error,
            spawn,
            oneshot: None,
        }
    }

    pub fn id(&self) -> BackendId {
        self.id
    }

    pub fn descriptor(&self) -> &BackendDescriptor {
        &self.descriptor
    }

    pub fn capabilities(&self) -> &BackendCapabilities {
        &self.capabilities
    }

    pub fn handshake_timeout(&self) -> Duration {
        self.handshake_timeout
    }
}

/// Static description of one backend worker.
pub struct WorkerSpec {
    pub id: BackendId,
    pub capabilities: BackendCapabilities,
    pub probe_code: &'static str,
    pub default_candidates: &'static [InterpreterCandidate],
    /// Formats the final discovery error after every candidate failed.
    pub missing_interpreter_error: fn(&str) -> String,
    /// Formats the supervisor's user-facing message when discovery returns an
    /// error.
    pub discovery_error: fn(&str) -> String,
    pub spawn_worker: fn(&Interpreter) -> Result<Child, String>,
    /// Optional backend-specific discovery override. When present it replaces
    /// the default Python-candidate probing loop (Sage/SymPy leave this
    /// unset and keep the existing Python interpreter discovery).
    pub custom_discovery: Option<CustomDiscovery>,
    pub thread_prefix: &'static str,
    /// Human-readable label for raw backend code in replay messages.
    pub raw_code_label: &'static str,
}

impl WorkerSpec {
    pub fn descriptor(&self) -> BackendDescriptor {
        BackendDescriptor {
            id: self.id,
            display_name: self.id.display_name().to_string(),
            capabilities: self.capabilities,
        }
    }
}

/// Find a Python interpreter that satisfies the backend's probe command.
///
/// Candidates are probed in order: the optional override (treated as a Python
/// executable), then the spec's defaults. Failed candidates are skipped; the
/// first successful probe wins.
pub fn discover_interpreter(
    spec: &WorkerSpec,
    override_exe: Option<&str>,
) -> Result<Interpreter, String> {
    if let Some(custom) = spec.custom_discovery {
        return custom(override_exe);
    }
    let mut candidates = Vec::new();
    if let Some(exe) = override_exe {
        candidates.push(Interpreter {
            program: exe.to_string(),
            prefix_args: Vec::new(),
            env: Vec::new(),
        });
    }
    for candidate in spec.default_candidates {
        candidates.push(Interpreter {
            program: candidate.program.to_string(),
            prefix_args: candidate
                .prefix_args
                .iter()
                .map(|arg| (*arg).to_string())
                .collect(),
            env: Vec::new(),
        });
    }

    let mut failures = Vec::new();
    for candidate in &candidates {
        match probe(spec, candidate) {
            Ok(()) => return Ok(candidate.clone()),
            Err(err) => failures.push(format!(
                "{} {}: {}",
                candidate.program,
                candidate.prefix_args.join(" "),
                err
            )),
        }
    }

    Err((spec.missing_interpreter_error)(&failures.join("; ")))
}

fn probe(spec: &WorkerSpec, interp: &Interpreter) -> Result<(), String> {
    probe_python(interp, spec.probe_code)
}

/// Fixed timeout for Python discovery probes when no manifest target timeout
/// applies.
pub(crate) const PYTHON_PROBE_TIMEOUT: Duration = Duration::from_secs(5);

/// Run a Python candidate with a probe snippet and report success/failure.
pub(crate) fn probe_python(interp: &Interpreter, probe_code: &str) -> Result<(), String> {
    probe_python_with_timeout(interp, probe_code, PYTHON_PROBE_TIMEOUT)
}

/// Bounded, argv-only Python candidate probe. The child runs in its own
/// process group and is killed and reaped on timeout; no shell is invoked.
pub(crate) fn probe_python_with_timeout(
    interp: &Interpreter,
    probe_code: &str,
    timeout: Duration,
) -> Result<(), String> {
    let mut args = interp.prefix_args.clone();
    args.push("-c".to_string());
    args.push(probe_code.to_string());
    let (status, _stdout, stderr) = run_probe_command(&interp.program, &args, timeout)?;
    if status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&stderr);
        let detail = stderr.trim();
        if detail.is_empty() {
            Err(format!("probe exited with {status}"))
        } else {
            Err(format!("probe exited with {status}: {detail}"))
        }
    }
}

/// Spawn the long-lived Python worker with piped stdio using the embedded
/// script passed in `script` and any environment overrides carried by
/// `interp`.
pub fn spawn_python_worker(interp: &Interpreter, script: &'static str) -> Result<Child, String> {
    let envs: Vec<(&str, &str)> = interp
        .env
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    spawn_python_worker_with_env(interp, script, &envs)
}

/// Spawn the long-lived Python worker with optional environment overrides.
///
/// The embedded worker script is passed as UTF-8-safe `argv` chunks after a
/// small Python bootstrap so the combined script does not hit Linux's
/// per-argument limit and no temporary script file is created.
pub fn spawn_python_worker_with_env(
    interp: &Interpreter,
    script: &str,
    envs: &[(&str, &str)],
) -> Result<Child, String> {
    spawn_python_worker_command(interp, script, envs, false, &[])
}

/// Raw spawn failure for Python worker launch, before backend-specific
/// manifest error templates are applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PythonSpawnFailure {
    pub program: String,
    pub message: String,
}

impl PythonSpawnFailure {
    pub(crate) fn formatted(&self) -> String {
        format!(
            "failed to spawn worker with {}: {}",
            self.program, self.message
        )
    }
}

/// Spawn a Python worker with owned (manifest-derived) script/args, applying
/// manifest environment variables before interpreter environment overrides.
pub fn spawn_python_worker_owned(
    interp: &Interpreter,
    script: &str,
    extra_envs: &[(String, String)],
    args: &[String],
) -> Result<Child, String> {
    spawn_python_worker_owned_detailed(interp, script, extra_envs, args)
        .map_err(|failure| failure.formatted())
}

pub(crate) fn spawn_python_worker_owned_detailed(
    interp: &Interpreter,
    script: &str,
    extra_envs: &[(String, String)],
    args: &[String],
) -> Result<Child, PythonSpawnFailure> {
    let envs: Vec<(&str, &str)> = extra_envs
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    spawn_python_worker_command_detailed(interp, script, &envs, true, args)
}

fn spawn_python_worker_command(
    interp: &Interpreter,
    script: &str,
    envs: &[(&str, &str)],
    include_interp_env: bool,
    args: &[String],
) -> Result<Child, String> {
    spawn_python_worker_command_detailed(interp, script, envs, include_interp_env, args)
        .map_err(|failure| failure.formatted())
}

fn spawn_python_worker_command_detailed(
    interp: &Interpreter,
    script: &str,
    envs: &[(&str, &str)],
    include_interp_env: bool,
    args: &[String],
) -> Result<Child, PythonSpawnFailure> {
    let mut command = Command::new(&interp.program);
    command.args(&interp.prefix_args).arg("-u").arg("-c");
    if args.is_empty() {
        command.arg(WORKER_BOOTSTRAP);
    } else {
        command.arg(WORKER_BOOTSTRAP_WITH_ARGS);
    }
    for chunk in worker_script_chunks(script) {
        command.arg(chunk);
    }
    if !args.is_empty() {
        command.arg("--").args(args);
    }
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in envs {
        command.env(key, value);
    }
    if include_interp_env {
        for (key, value) in &interp.env {
            command.env(key, value);
        }
    }
    spawn_child_with_retry(&mut command).map_err(|err| PythonSpawnFailure {
        program: interp.program.clone(),
        message: err.to_string(),
    })
}

pub(crate) fn worker_script_chunks(script: &str) -> Vec<&str> {
    let mut chunks = Vec::new();
    let mut start = 0;
    while start < script.len() {
        let mut end = (start + WORKER_SCRIPT_CHUNK_BYTES).min(script.len());
        while end > start && !script.is_char_boundary(end) {
            end -= 1;
        }
        chunks.push(&script[start..end]);
        start = end;
    }
    chunks
}

/// A process-backed CAS backend using the generic worker runtime.
pub struct WorkerBackend {
    spec: Arc<RuntimeWorkerSpec>,
    commands: Sender<Message>,
    events: Receiver<BackendEvent>,
    thread: Mutex<Option<JoinHandle<()>>>,
    submitted: Arc<AtomicUsize>,
}

impl WorkerBackend {
    /// Spawn a legacy static worker spec (kept for existing backend adapters
    /// and direct tests).
    pub fn spawn(
        spec: &'static WorkerSpec,
        interpreter_override: Option<String>,
        plot_dir: PathBuf,
        notify: Arc<dyn Fn() + Send + Sync>,
    ) -> WorkerBackend {
        Self::spawn_runtime(
            Arc::new(RuntimeWorkerSpec::from_legacy(spec)),
            interpreter_override,
            plot_dir,
            notify,
        )
    }

    /// Spawn a worker from an owned runtime spec (for manifest-driven
    /// backends).
    pub fn spawn_runtime(
        spec: Arc<RuntimeWorkerSpec>,
        interpreter_override: Option<String>,
        plot_dir: PathBuf,
        notify: Arc<dyn Fn() + Send + Sync>,
    ) -> WorkerBackend {
        let (commands, command_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        let supervisor = Supervisor::new(
            spec.clone(),
            commands.clone(),
            command_rx,
            event_tx,
            notify,
            interpreter_override,
            plot_dir,
        );
        let thread = std::thread::Builder::new()
            .name(format!("localcas-{}-supervisor", spec.thread_prefix))
            .spawn(move || supervisor.run())
            .unwrap_or_else(|err| {
                panic!(
                    "failed to spawn {} supervisor thread: {err}",
                    spec.id.display_name()
                )
            });
        WorkerBackend {
            spec,
            commands,
            events: event_rx,
            thread: Mutex::new(Some(thread)),
            submitted: Arc::new(AtomicUsize::new(0)),
        }
    }

    fn shutdown_backend(&self) {
        let _ = self.commands.send(Message::Shutdown);
        let handle = self.thread.lock().ok().and_then(|mut guard| guard.take());
        if let Some(handle) = handle {
            if handle.thread().id() != std::thread::current().id() {
                let _ = handle.join();
            }
        }
    }
}

impl CasBackend for WorkerBackend {
    fn id(&self) -> BackendId {
        self.spec.id
    }

    fn descriptor(&self) -> BackendDescriptor {
        self.spec.descriptor.clone()
    }

    fn capabilities(&self) -> BackendCapabilities {
        self.spec.capabilities
    }

    fn submit(&self, request: BackendRequest) {
        self.submitted.fetch_add(1, Ordering::SeqCst);
        let _ = self.commands.send(Message::Submit(request));
    }

    fn cancel(&self, id: u64) {
        let _ = self.commands.send(Message::Cancel(id));
    }

    /// Request a fresh runtime constants catalog. A disconnected/disabled
    /// handle is a no-op; concurrent refresh requests coalesce in the
    /// supervisor.
    fn refresh_constants(&self) {
        let _ = self.commands.send(Message::RefreshConstants);
    }

    fn shutdown(&self) {
        self.shutdown_backend();
    }

    fn events(&self) -> &Receiver<BackendEvent> {
        &self.events
    }

    fn submitted_count(&self) -> usize {
        self.submitted.load(Ordering::SeqCst)
    }
}

impl Drop for WorkerBackend {
    fn drop(&mut self) {
        self.shutdown_backend();
    }
}

enum Message {
    Submit(BackendRequest),
    Cancel(u64),
    RefreshConstants,
    Shutdown,
    WorkerResponse { generation: u64, response: Response },
    WorkerClosed { generation: u64, reason: String },
    OneshotOutcome { id: u64, outcome: OneshotRunOutcome },
}

struct ActiveOneshot {
    id: u64,
    stop: Arc<AtomicBool>,
    child: Arc<Mutex<Option<Child>>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ReplayEntry {
    kind: EvalKind,
    code: String,
    name: Option<String>,
}

impl ReplayEntry {
    fn describe(&self, raw_code_label: &str) -> String {
        match (&self.kind, &self.name) {
            (EvalKind::Assignment, Some(name)) => format!("assignment `{name} = {}`", self.code),
            (EvalKind::Raw, _) => format!("{raw_code_label} `{}`", self.code),
            (_, Some(name)) => format!("`{name}`"),
            _ => format!("`{}`", self.code),
        }
    }
}

struct WorkerConn {
    child: Child,
    stdin: Option<ChildStdin>,
    generation: u64,
}

impl Drop for WorkerConn {
    fn drop(&mut self) {
        // Closing the worker's stdin lets protocol workers exit cleanly (and
        // remove temporary state such as proxy temp directories) before the
        // supervisor falls back to killing a still-running process.
        drop(self.stdin.take());
        let deadline = Instant::now() + Duration::from_millis(500);
        loop {
            match self.child.try_wait() {
                Ok(Some(_)) => return,
                Ok(None) => {}
                Err(_) => break,
            }
            if Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

enum Phase {
    Idle,
    Handshaking {
        deadline: Instant,
        replay_after: bool,
    },
    Replaying {
        pending: VecDeque<ReplayEntry>,
        in_flight: Option<ReplayEntry>,
    },
    Ready,
}

struct Supervisor {
    spec: Arc<RuntimeWorkerSpec>,
    commands: Sender<Message>,
    input_rx: Receiver<Message>,
    events: Sender<BackendEvent>,
    notify: Arc<dyn Fn() + Send + Sync>,
    interpreter_override: Option<String>,
    plot_dir: PathBuf,
    interpreter: Option<Interpreter>,
    worker: Option<WorkerConn>,
    generation: u64,
    phase: Phase,
    queue: VecDeque<BackendRequest>,
    running: Option<BackendRequest>,
    replay_log: Vec<ReplayEntry>,
    worker_version: Option<String>,
    constants_in_flight: bool,
    constants_auto_generation: Option<u64>,
}

impl Supervisor {
    fn new(
        spec: Arc<RuntimeWorkerSpec>,
        commands: Sender<Message>,
        input_rx: Receiver<Message>,
        events: Sender<BackendEvent>,
        notify: Arc<dyn Fn() + Send + Sync>,
        interpreter_override: Option<String>,
        plot_dir: PathBuf,
    ) -> Self {
        Self {
            spec,
            commands,
            input_rx,
            events,
            notify,
            interpreter_override,
            plot_dir,
            interpreter: None,
            worker: None,
            generation: 0,
            phase: Phase::Idle,
            queue: VecDeque::new(),
            running: None,
            replay_log: Vec::new(),
            worker_version: None,
            constants_in_flight: false,
            constants_auto_generation: None,
        }
    }

    fn emit(&self, event: BackendEvent) {
        if self.events.send(event).is_ok() {
            (self.notify)();
        }
    }

    fn run(mut self) {
        if self.spec.oneshot.is_some() {
            self.run_oneshot();
            return;
        }
        let _ = std::fs::create_dir_all(&self.plot_dir);
        self.emit(BackendEvent::Status(BackendStatus::Starting));
        self.begin_handshake(false);
        loop {
            let message = if matches!(&self.phase, Phase::Handshaking { .. }) {
                let deadline = match &self.phase {
                    Phase::Handshaking { deadline, .. } => *deadline,
                    _ => unreachable!(),
                };
                let now = Instant::now();
                if now >= deadline {
                    self.on_handshake_timeout();
                    continue;
                }
                match self.input_rx.recv_timeout(deadline - now) {
                    Ok(message) => message,
                    Err(RecvTimeoutError::Timeout) => {
                        self.on_handshake_timeout();
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            } else {
                match self.input_rx.recv() {
                    Ok(message) => message,
                    Err(_) => break,
                }
            };
            match message {
                Message::Shutdown => break,
                Message::Submit(request) => self.on_submit(request),
                Message::Cancel(id) => self.on_cancel(id),
                Message::RefreshConstants => self.on_refresh_constants(),
                Message::WorkerResponse {
                    generation,
                    response,
                } => self.on_worker_response(generation, response),
                Message::WorkerClosed { generation, reason } => {
                    self.on_worker_closed(generation, reason)
                }
                Message::OneshotOutcome { .. } => {}
            }
        }
        self.kill_worker();
    }

    fn run_oneshot(mut self) {
        let _ = std::fs::create_dir_all(&self.plot_dir);
        self.emit(BackendEvent::Status(BackendStatus::Starting));
        let mut ready = false;
        let mut running: Option<ActiveOneshot> = None;
        let mut queue: VecDeque<BackendRequest> = VecDeque::new();
        let mut constants_emitted = false;
        let Some(runtime) = self.spec.oneshot.clone() else {
            return;
        };
        let display_name = self.spec.descriptor.display_name.clone();
        let discover_and_ready = |this: &mut Supervisor,
                                  ready: &mut bool,
                                  constants_emitted: &mut bool|
         -> Result<(), String> {
            match (this.spec.discover)(this.interpreter_override.as_deref()) {
                Ok(interpreter) => {
                    this.interpreter = Some(interpreter);
                    *ready = true;
                    let version = format!("{display_name} (oneshot)");
                    this.emit(BackendEvent::Status(BackendStatus::Ready { version }));
                    if !*constants_emitted {
                        *constants_emitted = true;
                        this.emit(BackendEvent::ConstantsLoaded {
                            outcome: Ok(ConstantsCatalog {
                                available: false,
                                codata: None,
                                entries: Vec::new(),
                                error: None,
                            }),
                        });
                    }
                    Ok(())
                }
                Err(err) => {
                    let message = (this.spec.discovery_error)(&err);
                    this.emit(BackendEvent::Status(BackendStatus::Error(message.clone())));
                    Err(message)
                }
            }
        };
        let _ = discover_and_ready(&mut self, &mut ready, &mut constants_emitted);
        while let Ok(message) = self.input_rx.recv() {
            match message {
                Message::Shutdown => {
                    if let Some(active) = running.take() {
                        active.stop.store(true, Ordering::SeqCst);
                        if let Ok(mut slot) = active.child.lock() {
                            if let Some(mut child) = slot.take() {
                                kill_child_tree(&mut child);
                                let _ = child.wait();
                            }
                        }
                    }
                    break;
                }
                Message::Submit(request) => {
                    if !ready {
                        match discover_and_ready(&mut self, &mut ready, &mut constants_emitted) {
                            Ok(()) => {
                                queue.push_back(request);
                                self.pump_oneshot(
                                    &runtime,
                                    &mut queue,
                                    &mut running,
                                    &display_name,
                                );
                            }
                            Err(message) => {
                                self.emit(BackendEvent::Completed {
                                    id: request.id,
                                    outcome: Err(message),
                                });
                            }
                        }
                        continue;
                    }
                    queue.push_back(request);
                    self.pump_oneshot(&runtime, &mut queue, &mut running, &display_name);
                }
                Message::Cancel(id) => {
                    if let Some(position) = queue.iter().position(|request| request.id == id) {
                        queue.remove(position);
                        self.emit(BackendEvent::Cancelled { id });
                    } else if running.as_ref().is_some_and(|active| active.id == id) {
                        if let Some(active) = running.take() {
                            active.stop.store(true, Ordering::SeqCst);
                            if let Ok(mut slot) = active.child.lock() {
                                if let Some(mut child) = slot.take() {
                                    kill_child_tree(&mut child);
                                    let _ = child.wait();
                                }
                            }
                        }
                        self.emit(BackendEvent::Cancelled { id });
                        self.pump_oneshot(&runtime, &mut queue, &mut running, &display_name);
                    }
                }
                Message::RefreshConstants => {
                    self.emit(BackendEvent::ConstantsLoaded {
                        outcome: Ok(ConstantsCatalog {
                            available: false,
                            codata: None,
                            entries: Vec::new(),
                            error: None,
                        }),
                    });
                }
                Message::OneshotOutcome { id, outcome } => {
                    if running.as_ref().is_some_and(|active| active.id == id) {
                        running = None;
                        match outcome {
                            OneshotRunOutcome::Cancelled => {
                                self.emit(BackendEvent::Cancelled { id });
                            }
                            OneshotRunOutcome::Completed(result) => {
                                self.emit(BackendEvent::Completed {
                                    id,
                                    outcome: Ok(result),
                                });
                            }
                        }
                        self.pump_oneshot(&runtime, &mut queue, &mut running, &display_name);
                    } else if matches!(outcome, OneshotRunOutcome::Completed(_)) {
                        // Late outcome from a cancelled request: ignore.
                    }
                }
                Message::WorkerResponse { .. } | Message::WorkerClosed { .. } => {}
            }
        }
    }

    fn pump_oneshot(
        &self,
        runtime: &Arc<OneshotRuntime>,
        queue: &mut VecDeque<BackendRequest>,
        running: &mut Option<ActiveOneshot>,
        display_name: &str,
    ) {
        if running.is_some() {
            return;
        }
        let Some(request) = queue.pop_front() else {
            return;
        };
        let Some(interpreter) = self.interpreter.clone() else {
            self.emit(BackendEvent::Completed {
                id: request.id,
                outcome: Err(format!(
                    "{display_name} oneshot worker has no discovery result"
                )),
            });
            return;
        };
        let id = request.id;
        let stop = Arc::new(AtomicBool::new(false));
        let child: Arc<Mutex<Option<Child>>> = Arc::new(Mutex::new(None));
        let runtime = runtime.clone();
        let stop_thread = stop.clone();
        let child_thread = child.clone();
        let commands = self.commands.clone();
        let evaluator = move || {
            let outcome = runtime.run(&request.code, &interpreter, &stop_thread, &child_thread);
            let _ = commands.send(Message::OneshotOutcome { id, outcome });
        };
        let thread_name = format!("localcas-{}-oneshot", self.spec.thread_prefix);
        match std::thread::Builder::new()
            .name(thread_name)
            .spawn(evaluator)
        {
            Ok(_) => {
                self.emit(BackendEvent::Started { id });
                *running = Some(ActiveOneshot { id, stop, child });
            }
            Err(err) => {
                self.emit(BackendEvent::Completed {
                    id,
                    outcome: Err(format!(
                        "{display_name} failed to spawn oneshot request thread: {err}"
                    )),
                });
            }
        }
    }

    fn begin_handshake(&mut self, replay_after: bool) {
        self.phase = Phase::Idle;
        if self.interpreter.is_none() {
            match (self.spec.discover)(self.interpreter_override.as_deref()) {
                Ok(interpreter) => self.interpreter = Some(interpreter),
                Err(err) => {
                    let message = (self.spec.discovery_error)(&err);
                    self.emit(BackendEvent::Status(BackendStatus::Error(message.clone())));
                    self.fail_queued_requests(&message);
                    return;
                }
            }
        }
        let Some(interpreter) = self.interpreter.clone() else {
            return;
        };
        let mut child = match (self.spec.spawn)(&interpreter) {
            Ok(child) => child,
            Err(err) => {
                self.emit(BackendEvent::Status(BackendStatus::Error(err.clone())));
                self.fail_queued_requests(&err);
                return;
            }
        };
        let (Some(stdin), Some(stdout), Some(stderr)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            let _ = child.kill();
            let _ = child.wait();
            let message = "worker spawned without piped stdio".to_string();
            self.emit(BackendEvent::Status(BackendStatus::Error(message.clone())));
            self.fail_queued_requests(&message);
            return;
        };

        self.generation += 1;
        let generation = self.generation;

        let commands = self.commands.clone();
        let reader_name = format!("localcas-{}-reader-{generation}", self.spec.thread_prefix);
        if let Err(err) = std::thread::Builder::new()
            .name(reader_name)
            .spawn(move || {
                let mut reader = BufReader::new(stdout);
                let mut line = String::new();
                loop {
                    line.clear();
                    match reader.read_line(&mut line) {
                        Ok(0) => {
                            let _ = commands.send(Message::WorkerClosed {
                                generation,
                                reason: "worker closed stdout".to_string(),
                            });
                            break;
                        }
                        Ok(_) => {
                            let trimmed = line.trim();
                            if trimmed.is_empty() {
                                continue;
                            }
                            match serde_json::from_str::<Response>(trimmed) {
                                Ok(response) => {
                                    if commands
                                        .send(Message::WorkerResponse {
                                            generation,
                                            response,
                                        })
                                        .is_err()
                                    {
                                        break;
                                    }
                                }
                                Err(err) => {
                                    let _ = commands.send(Message::WorkerClosed {
                                        generation,
                                        reason: format!(
                                            "invalid worker response {trimmed:?}: {err}"
                                        ),
                                    });
                                    break;
                                }
                            }
                        }
                        Err(err) => {
                            let _ = commands.send(Message::WorkerClosed {
                                generation,
                                reason: format!("failed reading worker stdout: {err}"),
                            });
                            break;
                        }
                    }
                }
            })
        {
            let _ = child.kill();
            let _ = child.wait();
            let message = format!("failed to spawn worker reader thread: {err}");
            self.emit(BackendEvent::Status(BackendStatus::Error(message.clone())));
            self.fail_queued_requests(&message);
            return;
        }

        let _ = std::thread::Builder::new()
            .name(format!(
                "localcas-{}-stderr-{generation}",
                self.spec.thread_prefix
            ))
            .spawn(move || {
                let mut reader = BufReader::new(stderr);
                let mut buffer = [0u8; 1024];
                loop {
                    match reader.read(&mut buffer) {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {}
                    }
                }
            });

        let mut worker = WorkerConn {
            child,
            stdin: Some(stdin),
            generation,
        };
        if let Err(err) = write_request(&mut worker.stdin, &Request::Ping { id: INTERNAL_ID }) {
            let message = format!("failed to send worker handshake: {err}");
            self.emit(BackendEvent::Status(BackendStatus::Error(message.clone())));
            self.fail_queued_requests(&message);
            return;
        }
        self.worker = Some(worker);
        self.phase = Phase::Handshaking {
            deadline: Instant::now() + self.spec.handshake_timeout,
            replay_after,
        };
    }

    fn kill_worker(&mut self) {
        self.constants_in_flight = false;
        let _ = self.worker.take();
    }

    fn fail_queued_requests(&mut self, message: &str) {
        if let Some(request) = self.running.take() {
            self.emit(BackendEvent::Completed {
                id: request.id,
                outcome: Err(message.to_string()),
            });
        }
        while let Some(request) = self.queue.pop_front() {
            self.emit(BackendEvent::Completed {
                id: request.id,
                outcome: Err(message.to_string()),
            });
        }
    }

    fn on_submit(&mut self, request: BackendRequest) {
        self.queue.push_back(request);
        if matches!(&self.phase, Phase::Idle) {
            self.emit(BackendEvent::Status(BackendStatus::Starting));
            self.begin_handshake(!self.replay_log.is_empty());
        } else if matches!(&self.phase, Phase::Ready) {
            self.pump_queue();
        }
    }

    fn on_cancel(&mut self, id: u64) {
        if let Some(position) = self.queue.iter().position(|request| request.id == id) {
            self.queue.remove(position);
            self.emit(BackendEvent::Cancelled { id });
            return;
        }
        if self
            .running
            .as_ref()
            .is_some_and(|request| request.id == id)
        {
            self.running = None;
            self.kill_worker();
            self.phase = Phase::Idle;
            self.emit(BackendEvent::Cancelled { id });
            self.emit(BackendEvent::Status(BackendStatus::Restarting));
            self.begin_handshake(true);
        }
    }

    fn on_refresh_constants(&mut self) {
        // Explicit refresh re-fetches immediately when ready; requests while a
        // fetch is already pending/in flight (or before the generation becomes
        // ready, where the automatic fetch will run) coalesce into that fetch.
        // When the supervisor is idle after a handshake/replay failure, an
        // explicit Retry/Refresh starts a new handshake generation so the
        // automatic catalog fetch runs once the bridge recovers.
        match &self.phase {
            Phase::Ready => {
                if !self.constants_in_flight {
                    self.maybe_request_constants(true);
                }
            }
            Phase::Idle => {
                self.constants_in_flight = false;
                self.emit(BackendEvent::Status(BackendStatus::Starting));
                self.begin_handshake(!self.replay_log.is_empty());
            }
            Phase::Handshaking { .. } | Phase::Replaying { .. } => {}
        }
    }

    /// Issue a constants request if requested explicitly, or automatically
    /// once for the current worker generation. An in-flight or already
    /// completed automatic fetch for a generation is never duplicated.
    fn maybe_request_constants(&mut self, force: bool) {
        if self.constants_in_flight {
            return;
        }
        let generation = self.generation;
        if !force && self.constants_auto_generation == Some(generation) {
            return;
        }
        let message = Request::Constants { id: INTERNAL_ID };
        let sent = match self.worker.as_mut() {
            Some(worker) => write_request(&mut worker.stdin, &message),
            None => Err("worker is not running".to_string()),
        };
        match sent {
            Ok(()) => {
                self.constants_in_flight = true;
                self.constants_auto_generation = Some(generation);
            }
            Err(err) => {
                let message = format!(
                    "could not load the physical constants catalog: failed to send request: {err}"
                );
                self.emit(BackendEvent::ConstantsLoaded {
                    outcome: Err(message.clone()),
                });
                self.handle_ready_worker_failure(message);
            }
        }
    }

    fn pump_queue(&mut self) {
        if !matches!(&self.phase, Phase::Ready) || self.running.is_some() {
            return;
        }
        let Some(request) = self.queue.pop_front() else {
            return;
        };
        let message = Request::Eval {
            id: request.id,
            kind: request.kind,
            code: request.code.clone(),
            name: request.name.clone(),
            plot_path: request.plot_path.clone(),
            plot_style: request.plot_style,
            plot_params: request.plot_params.clone(),
            replay: false,
        };
        let sent = match self.worker.as_mut() {
            Some(worker) => write_request(&mut worker.stdin, &message),
            None => Err("worker is not running".to_string()),
        };
        match sent {
            Ok(()) => {
                let id = request.id;
                self.running = Some(request);
                self.emit(BackendEvent::Started { id });
            }
            Err(err) => {
                self.queue.push_front(request);
                self.handle_ready_worker_failure(format!("failed to send request: {err}"));
            }
        }
    }

    fn handle_ready_worker_failure(&mut self, reason: String) {
        if self.constants_in_flight {
            self.constants_in_flight = false;
            self.emit(BackendEvent::ConstantsLoaded {
                outcome: Err(format!(
                    "could not load the physical constants catalog: {reason}"
                )),
            });
        }
        if let Some(request) = self.running.take() {
            self.emit(BackendEvent::Completed {
                id: request.id,
                outcome: Err(reason.clone()),
            });
        }
        self.emit(BackendEvent::Status(BackendStatus::Error(reason)));
        self.phase = Phase::Idle;
        self.kill_worker();
        self.emit(BackendEvent::Status(BackendStatus::Restarting));
        self.begin_handshake(true);
    }

    fn on_worker_response(&mut self, generation: u64, response: Response) {
        if self.worker.as_ref().map(|worker| worker.generation) != Some(generation) {
            return;
        }
        if matches!(&self.phase, Phase::Handshaking { .. }) {
            match response {
                Response::Pong {
                    sage_version: version,
                    ..
                } => {
                    self.worker_version = Some(version.clone());
                    let replay_after = matches!(
                        &self.phase,
                        Phase::Handshaking {
                            replay_after: true,
                            ..
                        }
                    );
                    if replay_after && !self.replay_log.is_empty() {
                        self.phase = Phase::Replaying {
                            pending: self.replay_log.iter().cloned().collect(),
                            in_flight: None,
                        };
                        self.pump_replay();
                    } else {
                        self.phase = Phase::Ready;
                        self.emit(BackendEvent::Status(BackendStatus::Ready { version }));
                        // Give an already-queued user request priority over the
                        // automatic constants catalog fetch on the worker's
                        // request stream, so first-evaluation latency does not
                        // wait behind the SciPy import.
                        if !self.queue.is_empty() {
                            self.pump_queue();
                        }
                        if matches!(&self.phase, Phase::Ready) {
                            self.maybe_request_constants(false);
                        }
                    }
                }
                Response::Result { .. } => {
                    let message =
                        "protocol error: unexpected result during worker handshake".to_string();
                    self.phase = Phase::Idle;
                    self.kill_worker();
                    self.emit(BackendEvent::Status(BackendStatus::Error(message.clone())));
                    self.fail_queued_requests(&message);
                }
                Response::Constants { .. } => {
                    let message =
                        "protocol error: unexpected constants response during worker handshake"
                            .to_string();
                    self.phase = Phase::Idle;
                    self.kill_worker();
                    self.emit(BackendEvent::Status(BackendStatus::Error(message.clone())));
                    self.fail_queued_requests(&message);
                }
            }
            return;
        }
        if matches!(&self.phase, Phase::Replaying { .. }) {
            self.on_replay_response(response);
            return;
        }
        if matches!(&self.phase, Phase::Ready) {
            self.on_ready_response(response);
        }
    }

    fn on_ready_response(&mut self, response: Response) {
        if let Response::Constants {
            id,
            ok,
            available,
            codata,
            entries,
            error,
        } = response
        {
            self.on_ready_constants_response(id, ok, available, codata, entries, error);
            return;
        }
        let Some(request) = self.running.clone() else {
            self.handle_ready_worker_failure(
                "protocol error: worker response while no request is running".to_string(),
            );
            return;
        };
        match response {
            Response::Result {
                id,
                ok,
                latex,
                text,
                stdout,
                stderr,
                image_path,
                plot_data,
                inspect_data,
                error,
            } => {
                if id != request.id {
                    self.handle_ready_worker_failure(format!(
                        "protocol error: response id {id} did not match request id {}",
                        request.id
                    ));
                    return;
                }
                let result = BackendResult {
                    ok,
                    latex,
                    text,
                    stdout,
                    stderr,
                    image_path,
                    plot_data: plot_data.and_then(|data| data.into_model()),
                    inspect_data,
                    error,
                };
                if result.ok {
                    match request.kind {
                        EvalKind::Assignment => {
                            if let Some(name) = &request.name {
                                self.replay_log.push(ReplayEntry {
                                    kind: EvalKind::Assignment,
                                    code: request.code.clone(),
                                    name: Some(name.clone()),
                                });
                            }
                        }
                        EvalKind::Raw => {
                            if !request.code.trim().is_empty() {
                                self.replay_log.push(ReplayEntry {
                                    kind: EvalKind::Raw,
                                    code: request.code.clone(),
                                    name: None,
                                });
                            }
                        }
                        EvalKind::Expression | EvalKind::Plot => {}
                    }
                }
                self.running = None;
                self.emit(BackendEvent::Completed {
                    id: request.id,
                    outcome: Ok(result),
                });
                self.pump_queue();
            }
            Response::Pong { .. } => {
                self.handle_ready_worker_failure(
                    "protocol error: unexpected pong while waiting for a result".to_string(),
                );
            }
            Response::Constants { .. } => unreachable!("handled before result matching"),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn on_ready_constants_response(
        &mut self,
        id: u64,
        ok: bool,
        available: bool,
        codata: Option<String>,
        entries: Vec<ConstantEntry>,
        error: Option<ErrorInfo>,
    ) {
        if !self.constants_in_flight {
            self.handle_ready_worker_failure(
                "protocol error: unexpected constants response while no constants request is in flight"
                    .to_string(),
            );
            return;
        }
        if id != INTERNAL_ID {
            self.constants_in_flight = false;
            let message = format!(
                "protocol error: constants response id {id} did not match internal request id {INTERNAL_ID}"
            );
            self.emit(BackendEvent::ConstantsLoaded {
                outcome: Err(message.clone()),
            });
            self.handle_ready_worker_failure(message);
            return;
        }
        self.constants_in_flight = false;
        let response = Response::Constants {
            id,
            ok,
            available,
            codata,
            entries,
            error,
        };
        match ConstantsCatalog::from_response(response) {
            Ok(catalog) => {
                self.emit(BackendEvent::ConstantsLoaded {
                    outcome: Ok(catalog),
                });
            }
            Err(message) => {
                self.emit(BackendEvent::ConstantsLoaded {
                    outcome: Err(message.clone()),
                });
                self.handle_ready_worker_failure(message);
            }
        }
    }

    fn drop_replay_entry(&mut self, entry: &ReplayEntry) {
        if let Some(position) = self.replay_log.iter().position(|item| item == entry) {
            self.replay_log.remove(position);
        }
    }

    fn pump_replay(&mut self) {
        let next = match &mut self.phase {
            Phase::Replaying { pending, in_flight } => {
                if in_flight.is_some() {
                    return;
                }
                match pending.pop_front() {
                    Some(entry) => {
                        *in_flight = Some(entry.clone());
                        Some(entry)
                    }
                    None => None,
                }
            }
            _ => return,
        };
        let Some(entry) = next else {
            self.finish_replay();
            return;
        };
        let message = Request::Eval {
            id: INTERNAL_ID,
            kind: entry.kind,
            code: entry.code.clone(),
            name: entry.name.clone(),
            plot_path: None,
            plot_style: None,
            plot_params: None,
            replay: true,
        };
        let sent = match self.worker.as_mut() {
            Some(worker) => write_request(&mut worker.stdin, &message),
            None => Err("worker is not running".to_string()),
        };
        if let Err(err) = sent {
            self.fail_replay(format!(
                "failed to send replay of {}: {err}",
                entry.describe(&self.spec.raw_code_label)
            ));
        }
    }

    fn advance_replay(&mut self) {
        let finished = match &mut self.phase {
            Phase::Replaying { pending, in_flight } => {
                *in_flight = None;
                pending.is_empty()
            }
            _ => return,
        };
        if finished {
            self.finish_replay();
        } else {
            self.pump_replay();
        }
    }

    fn on_replay_response(&mut self, response: Response) {
        let in_flight = match &self.phase {
            Phase::Replaying { in_flight, .. } => in_flight.clone(),
            _ => return,
        };
        let Some(entry) = in_flight else {
            self.fail_replay("protocol error: unexpected response during replay".to_string());
            return;
        };
        match response {
            Response::Result { ok: true, .. } => {
                self.advance_replay();
            }
            Response::Result {
                ok: false, error, ..
            } => {
                let detail = match error {
                    Some(error) => format!("{}: {}", error.kind, error.message),
                    None => "evaluation failed".to_string(),
                };
                self.drop_replay_entry(&entry);
                self.emit(BackendEvent::ReplayWarning {
                    message: format!(
                        "Could not restore session state for {}: {detail}; that state was dropped.",
                        entry.describe(&self.spec.raw_code_label)
                    ),
                });
                self.advance_replay();
            }
            Response::Pong { .. } => {
                self.fail_replay(format!(
                    "protocol error: unexpected pong while replaying {}",
                    entry.describe(&self.spec.raw_code_label)
                ));
            }
            Response::Constants { .. } => {
                self.fail_replay(format!(
                    "protocol error: unexpected constants response while replaying {}",
                    entry.describe(&self.spec.raw_code_label)
                ));
            }
        }
    }

    fn finish_replay(&mut self) {
        self.phase = Phase::Ready;
        let version = self.worker_version.clone().unwrap_or_default();
        self.emit(BackendEvent::Status(BackendStatus::Ready { version }));
        if !self.queue.is_empty() {
            self.pump_queue();
        }
        if matches!(&self.phase, Phase::Ready) {
            self.maybe_request_constants(false);
        }
    }

    fn fail_replay(&mut self, reason: String) {
        let in_flight = match &self.phase {
            Phase::Replaying { in_flight, .. } => in_flight.clone(),
            _ => None,
        };
        if let Some(entry) = in_flight {
            self.drop_replay_entry(&entry);
        }
        self.phase = Phase::Idle;
        self.kill_worker();
        let message = format!(
            "Could not restore session state: {reason}; affected queued requests were failed."
        );
        self.fail_queued_requests(&message);
        self.emit(BackendEvent::ReplayWarning { message });
        self.emit(BackendEvent::Status(BackendStatus::Error(reason)));
    }

    fn on_worker_closed(&mut self, generation: u64, reason: String) {
        if self.worker.as_ref().map(|worker| worker.generation) != Some(generation) {
            return;
        }
        if matches!(&self.phase, Phase::Handshaking { .. }) {
            let message = format!("worker exited during handshake: {reason}");
            self.phase = Phase::Idle;
            self.kill_worker();
            self.emit(BackendEvent::Status(BackendStatus::Error(message.clone())));
            self.fail_queued_requests(&message);
        } else if matches!(&self.phase, Phase::Replaying { .. }) {
            self.fail_replay(format!("worker exited during replay: {reason}"));
        } else if matches!(&self.phase, Phase::Ready) {
            self.handle_ready_worker_failure(reason);
        } else {
            self.kill_worker();
        }
    }

    fn on_handshake_timeout(&mut self) {
        if matches!(&self.phase, Phase::Handshaking { .. }) {
            let message = "worker handshake timed out".to_string();
            self.phase = Phase::Idle;
            self.kill_worker();
            self.emit(BackendEvent::Status(BackendStatus::Error(message.clone())));
            self.fail_queued_requests(&message);
        }
    }
}

fn write_request(stdin: &mut Option<ChildStdin>, request: &Request) -> Result<(), String> {
    let Some(stdin) = stdin.as_mut() else {
        return Err("worker stdin is closed".to_string());
    };
    let line = serde_json::to_string(request).map_err(|err| err.to_string())?;
    writeln!(stdin, "{line}").map_err(|err| err.to_string())?;
    stdin.flush().map_err(|err| err.to_string())
}

#[cfg(test)]
#[path = "worker_tests.rs"]
mod tests;
