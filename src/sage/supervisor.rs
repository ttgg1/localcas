use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin};
#[cfg(test)]
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::app::scheme::PlotStyle;
use crate::constants::ConstantsCatalog;

use super::interpreter::{discover_interpreter, spawn_worker, Interpreter};
use super::protocol::{ConstantEntry, ErrorInfo, EvalKind, Request, Response};

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(60);
/// Request id used only for supervisor-internal requests (handshake, replay,
/// and the constants catalog). User-visible requests always complete or are
/// cancelled before a replay starts, so this id can never collide with an
/// in-flight user request; constants responses are matched by variant and
/// worker generation independently of user evals.
const INTERNAL_ID: u64 = u64::MAX;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeStatus {
    Starting,
    Ready { version: String },
    Restarting,
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeResult {
    pub ok: bool,
    pub latex: Option<String>,
    pub text: Option<String>,
    pub stdout: String,
    pub stderr: String,
    pub image_path: Option<String>,
    pub error: Option<ErrorInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvalRequest {
    pub id: u64,
    pub kind: EvalKind,
    pub code: String,
    pub name: Option<String>,
    pub plot_path: Option<String>,
    pub plot_style: Option<PlotStyle>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeEvent {
    Status(BridgeStatus),
    Started {
        id: u64,
    },
    Completed {
        id: u64,
        outcome: Result<BridgeResult, String>,
    },
    Cancelled {
        id: u64,
    },
    /// Session state (raw Sage or assignment) could not be restored during
    /// replay and was dropped; the message describes what was lost.
    ReplayWarning {
        message: String,
    },
    /// Runtime physical constants catalog loaded (or failed to load) for a
    /// worker generation. `Ok` may still be an unavailable catalog carrying
    /// the friendly missing-SciPy reason.
    ConstantsLoaded {
        outcome: Result<ConstantsCatalog, String>,
    },
}

pub struct BridgeHandle {
    commands: Sender<Message>,
    events: Receiver<BridgeEvent>,
    thread: Mutex<Option<JoinHandle<()>>>,
    #[cfg(test)]
    submitted: Arc<AtomicUsize>,
}

impl BridgeHandle {
    pub fn spawn(
        sage_python: Option<String>,
        plot_dir: PathBuf,
        notify: Arc<dyn Fn() + Send + Sync>,
    ) -> BridgeHandle {
        let (commands, command_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        let supervisor = Supervisor::new(
            commands.clone(),
            command_rx,
            event_tx,
            notify,
            sage_python,
            plot_dir,
        );
        let thread = std::thread::Builder::new()
            .name("localcas-sage-supervisor".to_string())
            .spawn(move || supervisor.run())
            .expect("failed to spawn Sage supervisor thread");
        BridgeHandle {
            commands,
            events: event_rx,
            thread: Mutex::new(Some(thread)),
            #[cfg(test)]
            submitted: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub fn submit(&self, request: EvalRequest) {
        #[cfg(test)]
        self.submitted.fetch_add(1, Ordering::SeqCst);
        let _ = self.commands.send(Message::Submit(request));
    }

    pub fn cancel(&self, id: u64) {
        let _ = self.commands.send(Message::Cancel(id));
    }

    /// Request a fresh runtime constants catalog. A disconnected/disabled
    /// handle is a no-op; concurrent refresh requests coalesce in the
    /// supervisor.
    pub fn refresh_constants(&self) {
        let _ = self.commands.send(Message::RefreshConstants);
    }

    pub fn shutdown(&self) {
        let _ = self.commands.send(Message::Shutdown);
        let handle = self.thread.lock().ok().and_then(|mut guard| guard.take());
        if let Some(handle) = handle {
            if handle.thread().id() != std::thread::current().id() {
                let _ = handle.join();
            }
        }
    }

    pub fn events(&self) -> &Receiver<BridgeEvent> {
        &self.events
    }

    #[cfg(test)]
    pub fn disconnected() -> Self {
        let (commands, _command_rx) = mpsc::channel();
        let (_event_tx, events) = mpsc::channel();
        Self {
            commands,
            events,
            thread: Mutex::new(None),
            #[cfg(test)]
            submitted: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// Test-only handle whose event channel can be driven directly by tests
    /// exercising app-level bridge event polling.
    #[cfg(test)]
    pub fn test_channel() -> (Self, Sender<BridgeEvent>) {
        let (commands, _command_rx) = mpsc::channel();
        let (event_tx, events) = mpsc::channel();
        (
            Self {
                commands,
                events,
                thread: Mutex::new(None),
                #[cfg(test)]
                submitted: Arc::new(AtomicUsize::new(0)),
            },
            event_tx,
        )
    }

    /// Test-only count of submitted evaluation requests.
    #[cfg(test)]
    pub fn submitted_count(&self) -> usize {
        self.submitted.load(Ordering::SeqCst)
    }
}

impl Drop for BridgeHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

enum Message {
    Submit(EvalRequest),
    Cancel(u64),
    RefreshConstants,
    Shutdown,
    WorkerResponse { generation: u64, response: Response },
    WorkerClosed { generation: u64, reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ReplayEntry {
    kind: EvalKind,
    code: String,
    name: Option<String>,
}

impl ReplayEntry {
    fn describe(&self) -> String {
        match (&self.kind, &self.name) {
            (EvalKind::Assignment, Some(name)) => format!("assignment `{name} = {}`", self.code),
            (EvalKind::Raw, _) => format!("raw Sage `{}`", self.code),
            (_, Some(name)) => format!("`{name}`"),
            _ => format!("`{}`", self.code),
        }
    }
}

struct WorkerConn {
    child: Child,
    stdin: ChildStdin,
    generation: u64,
}

impl Drop for WorkerConn {
    fn drop(&mut self) {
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
    commands: Sender<Message>,
    input_rx: Receiver<Message>,
    events: Sender<BridgeEvent>,
    notify: Arc<dyn Fn() + Send + Sync>,
    sage_python: Option<String>,
    plot_dir: PathBuf,
    interpreter: Option<Interpreter>,
    worker: Option<WorkerConn>,
    generation: u64,
    phase: Phase,
    queue: VecDeque<EvalRequest>,
    running: Option<EvalRequest>,
    replay_log: Vec<ReplayEntry>,
    sage_version: Option<String>,
    constants_in_flight: bool,
    constants_auto_generation: Option<u64>,
}

impl Supervisor {
    fn new(
        commands: Sender<Message>,
        input_rx: Receiver<Message>,
        events: Sender<BridgeEvent>,
        notify: Arc<dyn Fn() + Send + Sync>,
        sage_python: Option<String>,
        plot_dir: PathBuf,
    ) -> Self {
        Self {
            commands,
            input_rx,
            events,
            notify,
            sage_python,
            plot_dir,
            interpreter: None,
            worker: None,
            generation: 0,
            phase: Phase::Idle,
            queue: VecDeque::new(),
            running: None,
            replay_log: Vec::new(),
            sage_version: None,
            constants_in_flight: false,
            constants_auto_generation: None,
        }
    }

    fn emit(&self, event: BridgeEvent) {
        if self.events.send(event).is_ok() {
            (self.notify)();
        }
    }

    fn run(mut self) {
        let _ = std::fs::create_dir_all(&self.plot_dir);
        self.emit(BridgeEvent::Status(BridgeStatus::Starting));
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
            }
        }
        self.kill_worker();
    }

    fn begin_handshake(&mut self, replay_after: bool) {
        self.phase = Phase::Idle;
        if self.interpreter.is_none() {
            match discover_interpreter(self.sage_python.as_deref()) {
                Ok(interpreter) => self.interpreter = Some(interpreter),
                Err(err) => {
                    let message =
                        format!("failed to find a Sage-capable Python interpreter: {err}");
                    self.emit(BridgeEvent::Status(BridgeStatus::Error(message.clone())));
                    self.fail_queued_requests(&message);
                    return;
                }
            }
        }
        let Some(interpreter) = self.interpreter.clone() else {
            return;
        };
        let mut child = match spawn_worker(&interpreter) {
            Ok(child) => child,
            Err(err) => {
                self.emit(BridgeEvent::Status(BridgeStatus::Error(err.clone())));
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
            self.emit(BridgeEvent::Status(BridgeStatus::Error(message.clone())));
            self.fail_queued_requests(&message);
            return;
        };

        self.generation += 1;
        let generation = self.generation;

        let commands = self.commands.clone();
        if let Err(err) = std::thread::Builder::new()
            .name(format!("localcas-sage-reader-{generation}"))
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
            self.emit(BridgeEvent::Status(BridgeStatus::Error(message.clone())));
            self.fail_queued_requests(&message);
            return;
        }

        let _ = std::thread::Builder::new()
            .name(format!("localcas-sage-stderr-{generation}"))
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
            stdin,
            generation,
        };
        if let Err(err) = write_request(&mut worker.stdin, &Request::Ping { id: INTERNAL_ID }) {
            let message = format!("failed to send worker handshake: {err}");
            self.emit(BridgeEvent::Status(BridgeStatus::Error(message.clone())));
            self.fail_queued_requests(&message);
            return;
        }
        self.worker = Some(worker);
        self.phase = Phase::Handshaking {
            deadline: Instant::now() + HANDSHAKE_TIMEOUT,
            replay_after,
        };
    }

    fn kill_worker(&mut self) {
        self.constants_in_flight = false;
        let _ = self.worker.take();
    }

    fn fail_queued_requests(&mut self, message: &str) {
        if let Some(request) = self.running.take() {
            self.emit(BridgeEvent::Completed {
                id: request.id,
                outcome: Err(message.to_string()),
            });
        }
        while let Some(request) = self.queue.pop_front() {
            self.emit(BridgeEvent::Completed {
                id: request.id,
                outcome: Err(message.to_string()),
            });
        }
    }

    fn on_submit(&mut self, request: EvalRequest) {
        self.queue.push_back(request);
        if matches!(&self.phase, Phase::Idle) {
            self.emit(BridgeEvent::Status(BridgeStatus::Starting));
            self.begin_handshake(!self.replay_log.is_empty());
        } else if matches!(&self.phase, Phase::Ready) {
            self.pump_queue();
        }
    }

    fn on_cancel(&mut self, id: u64) {
        if let Some(position) = self.queue.iter().position(|request| request.id == id) {
            self.queue.remove(position);
            self.emit(BridgeEvent::Cancelled { id });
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
            self.emit(BridgeEvent::Cancelled { id });
            self.emit(BridgeEvent::Status(BridgeStatus::Restarting));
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
                self.emit(BridgeEvent::Status(BridgeStatus::Starting));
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
                self.emit(BridgeEvent::ConstantsLoaded {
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
                self.emit(BridgeEvent::Started { id });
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
            self.emit(BridgeEvent::ConstantsLoaded {
                outcome: Err(format!(
                    "could not load the physical constants catalog: {reason}"
                )),
            });
        }
        if let Some(request) = self.running.take() {
            self.emit(BridgeEvent::Completed {
                id: request.id,
                outcome: Err(reason.clone()),
            });
        }
        self.emit(BridgeEvent::Status(BridgeStatus::Error(reason)));
        self.phase = Phase::Idle;
        self.kill_worker();
        self.emit(BridgeEvent::Status(BridgeStatus::Restarting));
        self.begin_handshake(true);
    }

    fn on_worker_response(&mut self, generation: u64, response: Response) {
        if self.worker.as_ref().map(|worker| worker.generation) != Some(generation) {
            return;
        }
        if matches!(&self.phase, Phase::Handshaking { .. }) {
            match response {
                Response::Pong { sage_version, .. } => {
                    self.sage_version = Some(sage_version.clone());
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
                        self.emit(BridgeEvent::Status(BridgeStatus::Ready {
                            version: sage_version,
                        }));
                        self.maybe_request_constants(false);
                        if matches!(&self.phase, Phase::Ready) {
                            self.pump_queue();
                        }
                    }
                }
                Response::Result { .. } => {
                    let message =
                        "protocol error: unexpected result during worker handshake".to_string();
                    self.phase = Phase::Idle;
                    self.kill_worker();
                    self.emit(BridgeEvent::Status(BridgeStatus::Error(message.clone())));
                    self.fail_queued_requests(&message);
                }
                Response::Constants { .. } => {
                    let message =
                        "protocol error: unexpected constants response during worker handshake"
                            .to_string();
                    self.phase = Phase::Idle;
                    self.kill_worker();
                    self.emit(BridgeEvent::Status(BridgeStatus::Error(message.clone())));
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
                error,
            } => {
                if id != request.id {
                    self.handle_ready_worker_failure(format!(
                        "protocol error: response id {id} did not match request id {}",
                        request.id
                    ));
                    return;
                }
                let result = BridgeResult {
                    ok,
                    latex,
                    text,
                    stdout,
                    stderr,
                    image_path,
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
                self.emit(BridgeEvent::Completed {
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
            self.emit(BridgeEvent::ConstantsLoaded {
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
                self.emit(BridgeEvent::ConstantsLoaded {
                    outcome: Ok(catalog),
                });
            }
            Err(message) => {
                self.emit(BridgeEvent::ConstantsLoaded {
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
            replay: true,
        };
        let sent = match self.worker.as_mut() {
            Some(worker) => write_request(&mut worker.stdin, &message),
            None => Err("worker is not running".to_string()),
        };
        if let Err(err) = sent {
            self.fail_replay(format!(
                "failed to send replay of {}: {err}",
                entry.describe()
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
                self.emit(BridgeEvent::ReplayWarning {
                    message: format!(
                        "Could not restore session state for {}: {detail}; that state was dropped.",
                        entry.describe()
                    ),
                });
                self.advance_replay();
            }
            Response::Pong { .. } => {
                self.fail_replay(format!(
                    "protocol error: unexpected pong while replaying {}",
                    entry.describe()
                ));
            }
            Response::Constants { .. } => {
                self.fail_replay(format!(
                    "protocol error: unexpected constants response while replaying {}",
                    entry.describe()
                ));
            }
        }
    }

    fn finish_replay(&mut self) {
        self.phase = Phase::Ready;
        let version = self.sage_version.clone().unwrap_or_default();
        self.emit(BridgeEvent::Status(BridgeStatus::Ready { version }));
        self.maybe_request_constants(false);
        if matches!(&self.phase, Phase::Ready) {
            self.pump_queue();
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
        self.emit(BridgeEvent::ReplayWarning { message });
        self.emit(BridgeEvent::Status(BridgeStatus::Error(reason)));
    }

    fn on_worker_closed(&mut self, generation: u64, reason: String) {
        if self.worker.as_ref().map(|worker| worker.generation) != Some(generation) {
            return;
        }
        if matches!(&self.phase, Phase::Handshaking { .. }) {
            let message = format!("worker exited during handshake: {reason}");
            self.phase = Phase::Idle;
            self.kill_worker();
            self.emit(BridgeEvent::Status(BridgeStatus::Error(message.clone())));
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
            self.emit(BridgeEvent::Status(BridgeStatus::Error(message.clone())));
            self.fail_queued_requests(&message);
        }
    }
}

fn write_request(stdin: &mut ChildStdin, request: &Request) -> Result<(), String> {
    let line = serde_json::to_string(request).map_err(|err| err.to_string())?;
    writeln!(stdin, "{line}").map_err(|err| err.to_string())?;
    stdin.flush().map_err(|err| err.to_string())
}

#[cfg(test)]
#[path = "supervisor_tests.rs"]
mod tests;
