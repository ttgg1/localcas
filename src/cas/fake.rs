//! In-memory test backend implementing the neutral CAS contract.
//!
//! Test-only: supports immediate or manually completed evaluations, queued
//! requests, cancel-and-replay with warnings, structured errors, and constants
//! outcomes without spawning Python or touching disk.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

use crate::cas::protocol::{ConstantEntry, ErrorInfo, EvalKind, Response};
use crate::cas::{
    BackendCapabilities, BackendDescriptor, BackendEvent, BackendHandle, BackendId, BackendRequest,
    BackendResult, BackendStatus, CasBackend,
};
use crate::constants::ConstantsCatalog;

type EvalFn = Arc<dyn Fn(&BackendRequest) -> Result<BackendResult, String> + Send + Sync>;

fn default_inspect_wire(request: &BackendRequest) -> Option<Box<crate::inspect::InspectWire>> {
    if !request.code.contains("__localcas_inspect__") {
        return None;
    }
    use crate::cas::protocol::{PlotDataWire, PlotSeriesWire};
    use crate::inspect::{
        InspectFormWire, InspectNotableValueWire, InspectPolynomialWire, InspectRootWire,
        InspectStationaryWire, InspectTaylorWire, InspectWire,
    };
    Some(Box::new(InspectWire {
        var: "x".to_string(),
        simplified: Some("x^2".to_string()),
        forms: vec![InspectFormWire {
            kind: "factored".to_string(),
            label: "Factored form".to_string(),
            expression: "x*x".to_string(),
            preferred: false,
            caveat: None,
            status: "ok".to_string(),
            reason: None,
        }],
        derivative1: Some("2*x".to_string()),
        derivative2: Some("2".to_string()),
        derivative3: Some("0".to_string()),
        taylor: Some(InspectTaylorWire {
            point: "0".to_string(),
            order: 3,
            polynomial: "x^2".to_string(),
            remainder_note: Some("Truncated polynomial through degree n.".to_string()),
        }),
        real_roots: vec![InspectRootWire {
            expression: "0".to_string(),
            numeric: Some(0.0),
            approximation: Some("0".to_string()),
            multiplicity: Some(2),
            interval: None,
        }],
        complex_roots: vec![],
        root_note: None,
        stationary: vec![InspectStationaryWire {
            x: "0".to_string(),
            x_numeric: Some(0.0),
            y: "0".to_string(),
            y_numeric: Some(0.0),
            classification: "local minimum".to_string(),
            second_derivative: Some("2".to_string()),
            note: None,
        }],
        multivariable: None,
        limits: vec![],
        asymptotes: vec![],
        monotonicity: vec![],
        concavity: vec![],
        inflection_points: vec![],
        symmetry: vec!["even".to_string()],
        periodicity: None,
        domain: Some("Reals".to_string()),
        continuity: Some("Continuous on its domain.".to_string()),
        differentiability: Some("Differentiable on its domain.".to_string()),
        range_note: None,
        notable_values: vec![InspectNotableValueWire {
            x: "0".to_string(),
            f: "0".to_string(),
            f1: "0".to_string(),
            f2: "2".to_string(),
        }],
        polynomial: Some(InspectPolynomialWire {
            kind: "polynomial".to_string(),
            degree: Some(2),
            leading: Some("1".to_string()),
            numerator: None,
            denominator: None,
            factorization: Some("x^2".to_string()),
            intercepts: vec!["f(0) = 0".to_string()],
            fixed_points: vec!["0".to_string(), "1".to_string()],
            removable_holes: vec![],
        }),
        antiderivative: Some("x^3/3".to_string()),
        definite_integral: None,
        arc_length: None,
        curvature: None,
        fixed_points: vec!["0".to_string(), "1".to_string()],
        removable_holes: vec![],
        plot: Some(PlotDataWire {
            var: "x".to_string(),
            x_range: Some([-5.0, 5.0]),
            series: vec![PlotSeriesWire {
                label: "x^2".to_string(),
                expression: "x^2".to_string(),
                points: vec![[-2.0, 4.0], [-1.0, 1.0], [0.0, 0.0], [1.0, 1.0], [2.0, 4.0]],
            }],
        }),
        warnings: vec![],
        assumptions: vec![
            "Real-valued single-variable analysis unless complex roots are listed.".to_string(),
        ],
        unsupported: vec![],
        ..Default::default()
    }))
}

fn default_result(request: &BackendRequest) -> BackendResult {
    BackendResult {
        ok: true,
        latex: None,
        text: Some(request.code.clone()),
        stdout: String::new(),
        stderr: String::new(),
        image_path: if request.kind == EvalKind::Plot {
            request.plot_path.clone()
        } else {
            None
        },
        plot_data: None,
        inspect_data: default_inspect_wire(request),
        error: None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FakeConstants {
    Available {
        codata: String,
        entries: Vec<ConstantEntry>,
    },
    Unavailable {
        reason: String,
    },
    Error(String),
}

impl Default for FakeConstants {
    fn default() -> Self {
        Self::Available {
            codata: "CODATA fake".to_string(),
            entries: Vec::new(),
        }
    }
}

impl FakeConstants {
    pub fn available(codata: impl Into<String>, entries: Vec<ConstantEntry>) -> Self {
        Self::Available {
            codata: codata.into(),
            entries,
        }
    }

    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self::Unavailable {
            reason: reason.into(),
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self::Error(message.into())
    }
}

#[derive(Clone)]
pub enum FakeBehavior {
    /// Complete every submitted request immediately using the closure.
    Immediate(EvalFn),
    /// Emit `Started` and hold the request as running until
    /// `FakeControl::complete_running` is called. Replay after cancel/restart
    /// uses the stored closure without emitting user-visible events.
    Manual { replay: EvalFn },
}

impl Default for FakeBehavior {
    fn default() -> Self {
        Self::Immediate(Arc::new(|request| Ok(default_result(request))))
    }
}

impl FakeBehavior {
    pub fn immediate<F>(eval: F) -> Self
    where
        F: Fn(&BackendRequest) -> Result<BackendResult, String> + Send + Sync + 'static,
    {
        Self::Immediate(Arc::new(eval))
    }

    pub fn ok() -> Self {
        Self::immediate(|request| Ok(default_result(request)))
    }

    pub fn manual<F>(replay: F) -> Self
    where
        F: Fn(&BackendRequest) -> Result<BackendResult, String> + Send + Sync + 'static,
    {
        Self::Manual {
            replay: Arc::new(replay),
        }
    }

    pub fn manual_ok() -> Self {
        Self::manual(|request| Ok(default_result(request)))
    }
}

#[derive(Clone)]
pub struct FakeConfig {
    pub id: BackendId,
    pub version: String,
    pub startup_error: Option<String>,
    pub constants: FakeConstants,
    pub behavior: FakeBehavior,
}

impl FakeConfig {
    pub fn new(id: BackendId) -> Self {
        let version = match id {
            BackendId::Sage => "10.10",
            BackendId::SymPy => "1.14.0",
            BackendId::Maxima => "Maxima 5.50.0",
            BackendId::Qalculate => "Qalculate! 5.13.1",
            BackendId::PariGp => "PARI/GP 2.19.1",
            BackendId::Custom(_) => "custom 1.0",
        };
        Self {
            id,
            version: version.to_string(),
            startup_error: None,
            constants: FakeConstants::default(),
            behavior: FakeBehavior::default(),
        }
    }

    pub fn sage() -> Self {
        Self::new(BackendId::Sage)
    }

    pub fn sympy() -> Self {
        Self::new(BackendId::SymPy)
    }

    pub fn maxima() -> Self {
        Self::new(BackendId::Maxima)
    }

    pub fn qalculate() -> Self {
        Self::new(BackendId::Qalculate)
    }

    pub fn pari_gp() -> Self {
        Self::new(BackendId::PariGp)
    }

    pub fn octave() -> Self {
        Self::new(BackendId::custom("octave").expect("octave is a valid custom backend id"))
            .with_version("GNU Octave 11.3.0")
    }

    pub fn julia() -> Self {
        Self::new(BackendId::custom("julia").expect("julia is a valid custom backend id"))
            .with_version("Julia 1.12.3")
    }

    pub fn with_version(mut self, version: impl Into<String>) -> Self {
        self.version = version.into();
        self
    }

    pub fn with_startup_error(mut self, message: impl Into<String>) -> Self {
        self.startup_error = Some(message.into());
        self
    }

    pub fn with_constants(mut self, constants: FakeConstants) -> Self {
        self.constants = constants;
        self
    }

    pub fn with_behavior(mut self, behavior: FakeBehavior) -> Self {
        self.behavior = behavior;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ReplayEntry {
    kind: EvalKind,
    code: String,
    name: Option<String>,
}

struct FakeState {
    id: BackendId,
    version: String,
    status: BackendStatus,
    constants: FakeConstants,
    behavior: FakeBehavior,
    queue: VecDeque<BackendRequest>,
    running: Option<BackendRequest>,
    replay_log: Vec<ReplayEntry>,
    shutting_down: bool,
}

struct FakeInner {
    state: Mutex<FakeState>,
    events: Sender<BackendEvent>,
    submitted: AtomicUsize,
}

pub struct FakeBackend {
    inner: Arc<FakeInner>,
    events: Receiver<BackendEvent>,
}

pub struct FakeControl {
    inner: Arc<FakeInner>,
}

impl FakeBackend {
    pub fn spawn(config: FakeConfig) -> (BackendHandle, FakeControl) {
        let (event_tx, event_rx) = mpsc::channel();
        let status = match &config.startup_error {
            Some(message) => BackendStatus::Error(message.clone()),
            None => BackendStatus::Ready {
                version: config.version.clone(),
            },
        };
        let inner = Arc::new(FakeInner {
            state: Mutex::new(FakeState {
                id: config.id,
                version: config.version.clone(),
                status,
                constants: config.constants.clone(),
                behavior: config.behavior.clone(),
                queue: VecDeque::new(),
                running: None,
                replay_log: Vec::new(),
                shutting_down: false,
            }),
            events: event_tx,
            submitted: AtomicUsize::new(0),
        });

        inner.emit(BackendEvent::Status(BackendStatus::Starting));
        match &config.startup_error {
            Some(message) => {
                inner.emit(BackendEvent::Status(BackendStatus::Error(message.clone())))
            }
            None => {
                inner.emit(BackendEvent::Status(BackendStatus::Ready {
                    version: config.version.clone(),
                }));
                inner.emit(BackendEvent::ConstantsLoaded {
                    outcome: constants_outcome(&config.constants),
                });
            }
        }

        let handle = BackendHandle::new(Box::new(FakeBackend {
            inner: inner.clone(),
            events: event_rx,
        }));
        (handle, FakeControl { inner })
    }

    pub fn handle(config: FakeConfig) -> BackendHandle {
        Self::spawn(config).0
    }
}

impl FakeControl {
    /// Complete the currently running request. Returns false when nothing is
    /// running or the backend is shut down.
    pub fn complete_running(&self, outcome: Result<BackendResult, String>) -> bool {
        let mut state = self.inner.lock_state();
        if state.shutting_down {
            return false;
        }
        let Some(request) = state.running.take() else {
            return false;
        };
        self.inner.finish_request(&mut state, request, outcome);
        self.inner.pump_queue(&mut state);
        true
    }

    pub fn emit_event(&self, event: BackendEvent) {
        self.inner.emit(event);
    }
}

impl FakeInner {
    fn lock_state(&self) -> std::sync::MutexGuard<'_, FakeState> {
        self.state.lock().expect("fake backend state poisoned")
    }

    fn emit(&self, event: BackendEvent) {
        let _ = self.events.send(event);
    }

    fn submit(&self, request: BackendRequest) {
        self.submitted.fetch_add(1, Ordering::SeqCst);
        let mut state = self.lock_state();
        if state.shutting_down {
            return;
        }
        if let BackendStatus::Error(message) = &state.status {
            let message = message.clone();
            self.emit(BackendEvent::Completed {
                id: request.id,
                outcome: Err(message),
            });
            return;
        }
        if state.running.is_some() {
            state.queue.push_back(request);
            return;
        }
        self.start_request(&mut state, request);
        self.pump_queue(&mut state);
    }

    fn start_request(&self, state: &mut FakeState, request: BackendRequest) {
        let id = request.id;
        let behavior = state.behavior.clone();
        state.running = Some(request.clone());
        self.emit(BackendEvent::Started { id });
        if let FakeBehavior::Immediate(eval) = behavior {
            let outcome = eval(&request);
            state.running = None;
            self.finish_request(state, request, outcome);
        }
    }

    fn pump_queue(&self, state: &mut FakeState) {
        while state.running.is_none() && !state.shutting_down {
            let Some(request) = state.queue.pop_front() else {
                return;
            };
            self.start_request(state, request);
        }
    }

    fn finish_request(
        &self,
        state: &mut FakeState,
        request: BackendRequest,
        outcome: Result<BackendResult, String>,
    ) {
        if let Ok(result) = &outcome {
            if result.ok {
                match request.kind {
                    EvalKind::Assignment => {
                        if let Some(name) = &request.name {
                            state.replay_log.push(ReplayEntry {
                                kind: EvalKind::Assignment,
                                code: request.code.clone(),
                                name: Some(name.clone()),
                            });
                        }
                    }
                    EvalKind::Raw => {
                        if !request.code.trim().is_empty() {
                            state.replay_log.push(ReplayEntry {
                                kind: EvalKind::Raw,
                                code: request.code.clone(),
                                name: None,
                            });
                        }
                    }
                    EvalKind::Expression | EvalKind::Plot => {}
                }
            }
        }
        self.emit(BackendEvent::Completed {
            id: request.id,
            outcome,
        });
    }

    fn cancel(&self, id: u64) {
        let mut state = self.lock_state();
        if state.shutting_down {
            return;
        }
        if let Some(position) = state.queue.iter().position(|request| request.id == id) {
            state.queue.remove(position);
            self.emit(BackendEvent::Cancelled { id });
            return;
        }
        if state
            .running
            .as_ref()
            .is_some_and(|request| request.id == id)
        {
            state.running = None;
            self.emit(BackendEvent::Cancelled { id });
            self.emit(BackendEvent::Status(BackendStatus::Restarting));
            state.status = BackendStatus::Restarting;
            self.replay_after_restart(&mut state);
            let version = state.version.clone();
            state.status = BackendStatus::Ready {
                version: version.clone(),
            };
            self.emit(BackendEvent::Status(BackendStatus::Ready { version }));
            self.pump_queue(&mut state);
        }
    }

    fn replay_after_restart(&self, state: &mut FakeState) {
        let entries = std::mem::take(&mut state.replay_log);
        let replay_fn = match &state.behavior {
            FakeBehavior::Immediate(eval) => eval.clone(),
            FakeBehavior::Manual { replay } => replay.clone(),
        };
        let mut restored = Vec::with_capacity(entries.len());
        for entry in entries {
            let request = BackendRequest {
                id: u64::MAX,
                kind: entry.kind,
                code: entry.code.clone(),
                name: entry.name.clone(),
                plot_path: None,
                plot_style: None,
                plot_params: None,
            };
            match replay_fn(&request) {
                Ok(result) if result.ok => restored.push(entry),
                Ok(result) => {
                    let detail = result
                        .error
                        .as_ref()
                        .map(|error| format!("{}: {}", error.kind, error.message))
                        .unwrap_or_else(|| "replay failed".to_string());
                    self.emit(BackendEvent::ReplayWarning {
                        message: format!("could not replay `{}`: {detail}", entry.code),
                    });
                }
                Err(err) => {
                    self.emit(BackendEvent::ReplayWarning {
                        message: format!("could not replay `{}`: {err}", entry.code),
                    });
                }
            }
        }
        state.replay_log = restored;
    }

    fn refresh_constants(&self) {
        let state = self.lock_state();
        if state.shutting_down
            || matches!(
                state.status,
                BackendStatus::Error(_) | BackendStatus::Starting
            )
        {
            return;
        }
        let outcome = constants_outcome(&state.constants);
        self.emit(BackendEvent::ConstantsLoaded { outcome });
    }

    fn shutdown(&self) {
        let mut state = self.lock_state();
        state.shutting_down = true;
        state.running = None;
        state.queue.clear();
    }

    fn id(&self) -> BackendId {
        self.lock_state().id
    }
}

impl CasBackend for FakeBackend {
    fn id(&self) -> BackendId {
        self.inner.id()
    }

    fn descriptor(&self) -> BackendDescriptor {
        BackendDescriptor::for_id(self.id())
    }

    fn capabilities(&self) -> BackendCapabilities {
        self.descriptor().capabilities
    }

    fn submit(&self, request: BackendRequest) {
        self.inner.submit(request);
    }

    fn cancel(&self, id: u64) {
        self.inner.cancel(id);
    }

    fn refresh_constants(&self) {
        self.inner.refresh_constants();
    }

    fn shutdown(&self) {
        self.inner.shutdown();
    }

    fn events(&self) -> &Receiver<BackendEvent> {
        &self.events
    }

    fn submitted_count(&self) -> usize {
        self.inner.submitted.load(Ordering::SeqCst)
    }
}

fn constants_outcome(config: &FakeConstants) -> Result<ConstantsCatalog, String> {
    let response = match config {
        FakeConstants::Available { codata, entries } => Response::Constants {
            id: u64::MAX,
            ok: true,
            available: true,
            codata: Some(codata.clone()),
            entries: entries.clone(),
            error: None,
        },
        FakeConstants::Unavailable { reason } => Response::Constants {
            id: u64::MAX,
            ok: true,
            available: false,
            codata: None,
            entries: Vec::new(),
            error: Some(ErrorInfo {
                kind: "ImportError".to_string(),
                message: reason.clone(),
            }),
        },
        FakeConstants::Error(message) => return Err(message.clone()),
    };
    ConstantsCatalog::from_response(response)
}
