//! Backend-neutral CAS contracts shared by localcas backends and the app.

use std::fmt;
use std::sync::mpsc::Receiver;

use serde::{Deserialize, Serialize};

use crate::constants::ConstantsCatalog;

pub mod features;
pub mod lowering;
pub mod manifest;
pub mod maxima;
pub mod pari_gp;
pub mod protocol;
pub mod qalculate;
pub mod sympy;
pub mod worker;

#[cfg(test)]
pub mod fake;
#[cfg(test)]
mod tests;

pub use features::{
    calculation_required_features, calculation_required_features_for_backend,
    expr_required_features, expr_required_features_for_backend, missing_features,
    required_features, required_features_for_backend,
};
pub use lowering::{
    BackendLowering, LoweredCalculation, MaximaLowering, PariGpLowering, QalculateLowering,
    SageLowering, SymPyLowering,
};
pub use manifest::{
    builtin_manifests, load_manifest, load_manifest_file, load_manifests_from_dir, BackendManifest,
    ManifestCapabilities, ManifestDirectoryLoad, ManifestError, ManifestFileError,
    ManifestLowering, MAXIMA_MANIFEST_TOML, PARI_GP_MANIFEST_TOML, QALCULATE_MANIFEST_TOML,
    SAGE_MANIFEST_TOML, SCHEMA_VERSION, SYMPY_MANIFEST_TOML,
};
pub use maxima::MaximaHandle;
pub use pari_gp::PariGpHandle;
pub use protocol::{ConstantEntry, ErrorInfo, EvalKind, Request, Response};
pub use qalculate::QalculateHandle;
pub use sympy::SymPyHandle;

/// Stable identity of a local CAS backend.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Default,
)]
pub enum BackendId {
    #[serde(rename = "sage")]
    #[default]
    Sage,
    #[serde(rename = "sympy")]
    SymPy,
    #[serde(rename = "maxima")]
    Maxima,
    #[serde(rename = "qalculate")]
    Qalculate,
    #[serde(rename = "pari_gp")]
    PariGp,
}

impl BackendId {
    pub const ALL: [BackendId; 5] = [
        BackendId::Sage,
        BackendId::SymPy,
        BackendId::Maxima,
        BackendId::Qalculate,
        BackendId::PariGp,
    ];

    /// Stable persisted identifier (also used in serde wire JSON).
    pub const fn as_str(self) -> &'static str {
        match self {
            BackendId::Sage => "sage",
            BackendId::SymPy => "sympy",
            BackendId::Maxima => "maxima",
            BackendId::Qalculate => "qalculate",
            BackendId::PariGp => "pari_gp",
        }
    }

    /// Human-readable backend name shown in status, settings, and diagnostics.
    pub const fn display_name(self) -> &'static str {
        match self {
            BackendId::Sage => "SageMath",
            BackendId::SymPy => "SymPy",
            BackendId::Maxima => "Maxima",
            BackendId::Qalculate => "Qalculate!",
            BackendId::PariGp => "PARI/GP",
        }
    }

    /// Short label for backend-lowered code in labels and copy actions.
    pub const fn code_label(self) -> &'static str {
        match self {
            BackendId::Sage => "Sage",
            BackendId::SymPy => "SymPy",
            BackendId::Maxima => "Maxima",
            BackendId::Qalculate => "Qalculate",
            BackendId::PariGp => "PARI/GP",
        }
    }

    pub fn from_stable_id(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "sage" => Some(Self::Sage),
            "sympy" => Some(Self::SymPy),
            "maxima" => Some(Self::Maxima),
            "qalculate" => Some(Self::Qalculate),
            "pari_gp" => Some(Self::PariGp),
            _ => None,
        }
    }

    pub fn descriptor(self) -> BackendDescriptor {
        BackendDescriptor::for_id(self)
    }
}

impl fmt::Display for BackendId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

impl std::str::FromStr for BackendId {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::from_stable_id(value).ok_or_else(|| format!("unknown backend id: {value}"))
    }
}

/// Feature families used by capability checks and friendly diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackendFeature {
    SymbolicEvaluation,
    NumericEvaluation,
    ExactRationals,
    Calculus,
    Matrices,
    Solve,
    Odes,
    Pdes,
    Vectors,
    Complex,
    Combinatorics,
    Distributions,
    Statistics,
    Transforms,
    UnitsConversions,
    PhysicalConstants,
    Plots,
    RawCode,
    SessionAssignments,
    Replay,
    AdvancedHelpers,
}

impl BackendFeature {
    pub const ALL: [BackendFeature; 21] = [
        BackendFeature::SymbolicEvaluation,
        BackendFeature::NumericEvaluation,
        BackendFeature::ExactRationals,
        BackendFeature::Calculus,
        BackendFeature::Matrices,
        BackendFeature::Solve,
        BackendFeature::Odes,
        BackendFeature::Pdes,
        BackendFeature::Vectors,
        BackendFeature::Complex,
        BackendFeature::Combinatorics,
        BackendFeature::Distributions,
        BackendFeature::Statistics,
        BackendFeature::Transforms,
        BackendFeature::UnitsConversions,
        BackendFeature::PhysicalConstants,
        BackendFeature::Plots,
        BackendFeature::RawCode,
        BackendFeature::SessionAssignments,
        BackendFeature::Replay,
        BackendFeature::AdvancedHelpers,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            BackendFeature::SymbolicEvaluation => "symbolic evaluation",
            BackendFeature::NumericEvaluation => "numeric evaluation",
            BackendFeature::ExactRationals => "exact rationals",
            BackendFeature::Calculus => "calculus",
            BackendFeature::Matrices => "matrices",
            BackendFeature::Solve => "solving equations",
            BackendFeature::Odes => "ODE solving",
            BackendFeature::Pdes => "PDE solving",
            BackendFeature::Vectors => "vectors",
            BackendFeature::Complex => "complex numbers",
            BackendFeature::Combinatorics => "combinatorics",
            BackendFeature::Distributions => "probability distributions",
            BackendFeature::Statistics => "statistics",
            BackendFeature::Transforms => "integral transforms",
            BackendFeature::UnitsConversions => "units and conversions",
            BackendFeature::PhysicalConstants => "physical constants catalog",
            BackendFeature::Plots => "plots",
            BackendFeature::RawCode => "raw backend code",
            BackendFeature::SessionAssignments => "session assignments",
            BackendFeature::Replay => "session replay after cancel or restart",
            BackendFeature::AdvancedHelpers => "advanced Sage-only helpers",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CancellationStrategy {
    KillAndReplay,
    None,
}

/// Declarative capability metadata for one backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackendCapabilities {
    pub backend: BackendId,
    pub symbolic_evaluation: bool,
    pub numeric_evaluation: bool,
    pub exact_rationals: bool,
    pub calculus: bool,
    pub matrices: bool,
    pub solve: bool,
    pub odes: bool,
    pub pdes: bool,
    pub vectors: bool,
    pub complex: bool,
    pub combinatorics: bool,
    pub distributions: bool,
    pub statistics: bool,
    pub transforms: bool,
    pub units_conversions: bool,
    pub physical_constants: bool,
    pub plots: bool,
    pub raw_code: bool,
    pub session_assignments: bool,
    pub replay: bool,
    pub advanced_helpers: bool,
    pub cancellation_strategy: CancellationStrategy,
}

impl BackendCapabilities {
    /// SageMath preserves every existing localcas capability.
    pub const fn sage() -> Self {
        Self {
            backend: BackendId::Sage,
            symbolic_evaluation: true,
            numeric_evaluation: true,
            exact_rationals: true,
            calculus: true,
            matrices: true,
            solve: true,
            odes: true,
            pdes: true,
            vectors: true,
            complex: true,
            combinatorics: true,
            distributions: true,
            statistics: true,
            transforms: true,
            units_conversions: true,
            physical_constants: true,
            plots: true,
            raw_code: true,
            session_assignments: true,
            replay: true,
            advanced_helpers: true,
            cancellation_strategy: CancellationStrategy::KillAndReplay,
        }
    }

    /// Honest subset for the local SymPy backend: common symbolic/numeric
    /// calculus, matrices, solving, and session replay; disabled Sage-only
    /// features (units, plots, raw code, ODE/PDE/statistics/transforms,
    /// advanced helpers).
    pub const fn sympy() -> Self {
        Self {
            backend: BackendId::SymPy,
            symbolic_evaluation: true,
            numeric_evaluation: true,
            exact_rationals: true,
            calculus: true,
            matrices: true,
            solve: true,
            odes: false,
            pdes: false,
            vectors: true,
            complex: true,
            combinatorics: true,
            distributions: false,
            statistics: false,
            transforms: false,
            units_conversions: false,
            physical_constants: true,
            plots: false,
            raw_code: false,
            session_assignments: true,
            replay: true,
            advanced_helpers: false,
            cancellation_strategy: CancellationStrategy::KillAndReplay,
        }
    }

    /// Honest subset for the local Maxima backend: symbolic/numeric
    /// evaluation, exact rationals, calculus, matrices, solving, complex
    /// numbers, combinatorics, and persistent session assignments/replay.
    /// Sage-only families (ODEs/PDEs, vectors, distributions/statistics,
    /// transforms, units/conversions, physical constants, plots, raw code,
    /// advanced helpers) are disabled.
    pub const fn maxima() -> Self {
        Self {
            backend: BackendId::Maxima,
            symbolic_evaluation: true,
            numeric_evaluation: true,
            exact_rationals: true,
            calculus: true,
            matrices: true,
            solve: true,
            odes: false,
            pdes: false,
            vectors: false,
            complex: true,
            combinatorics: true,
            distributions: false,
            statistics: false,
            transforms: false,
            units_conversions: false,
            physical_constants: false,
            plots: false,
            raw_code: false,
            session_assignments: true,
            replay: true,
            advanced_helpers: false,
            cancellation_strategy: CancellationStrategy::KillAndReplay,
        }
    }

    /// Honest subset for the local Qalculate! backend: everyday symbolic and
    /// numeric evaluation, exact rationals, calculus, single-equation solving,
    /// complex numbers, combinatorics, units/conversions, curated physical
    /// constants, and session assignments/replay. Matrices, ODEs/PDEs,
    /// vectors, distributions/statistics/transforms, plots, raw code, and
    /// advanced helpers are disabled.
    pub const fn qalculate() -> Self {
        Self {
            backend: BackendId::Qalculate,
            symbolic_evaluation: true,
            numeric_evaluation: true,
            exact_rationals: true,
            calculus: true,
            matrices: false,
            solve: true,
            odes: false,
            pdes: false,
            vectors: false,
            complex: true,
            combinatorics: true,
            distributions: false,
            statistics: false,
            transforms: false,
            units_conversions: true,
            physical_constants: true,
            plots: false,
            raw_code: false,
            session_assignments: true,
            replay: true,
            advanced_helpers: false,
            cancellation_strategy: CancellationStrategy::KillAndReplay,
        }
    }

    /// Honest subset for the local PARI/GP backend: symbolic and numeric
    /// evaluation, exact rationals, matrices, complex numbers, combinatorics,
    /// and persistent session assignments/replay. Calculus, solving,
    /// ODEs/PDEs, vectors, distributions/statistics/transforms, units,
    /// physical constants, plots, raw code, and advanced helpers are disabled.
    pub const fn pari_gp() -> Self {
        Self {
            backend: BackendId::PariGp,
            symbolic_evaluation: true,
            numeric_evaluation: true,
            exact_rationals: true,
            calculus: false,
            matrices: true,
            solve: false,
            odes: false,
            pdes: false,
            vectors: false,
            complex: true,
            combinatorics: true,
            distributions: false,
            statistics: false,
            transforms: false,
            units_conversions: false,
            physical_constants: false,
            plots: false,
            raw_code: false,
            session_assignments: true,
            replay: true,
            advanced_helpers: false,
            cancellation_strategy: CancellationStrategy::KillAndReplay,
        }
    }

    pub fn for_backend(id: BackendId) -> Self {
        match id {
            BackendId::Sage => Self::sage(),
            BackendId::SymPy => Self::sympy(),
            BackendId::Maxima => Self::maxima(),
            BackendId::Qalculate => Self::qalculate(),
            BackendId::PariGp => Self::pari_gp(),
        }
    }

    pub const fn supports(&self, feature: BackendFeature) -> bool {
        match feature {
            BackendFeature::SymbolicEvaluation => self.symbolic_evaluation,
            BackendFeature::NumericEvaluation => self.numeric_evaluation,
            BackendFeature::ExactRationals => self.exact_rationals,
            BackendFeature::Calculus => self.calculus,
            BackendFeature::Matrices => self.matrices,
            BackendFeature::Solve => self.solve,
            BackendFeature::Odes => self.odes,
            BackendFeature::Pdes => self.pdes,
            BackendFeature::Vectors => self.vectors,
            BackendFeature::Complex => self.complex,
            BackendFeature::Combinatorics => self.combinatorics,
            BackendFeature::Distributions => self.distributions,
            BackendFeature::Statistics => self.statistics,
            BackendFeature::Transforms => self.transforms,
            BackendFeature::UnitsConversions => self.units_conversions,
            BackendFeature::PhysicalConstants => self.physical_constants,
            BackendFeature::Plots => self.plots,
            BackendFeature::RawCode => self.raw_code,
            BackendFeature::SessionAssignments => self.session_assignments,
            BackendFeature::Replay => self.replay,
            BackendFeature::AdvancedHelpers => self.advanced_helpers,
        }
    }

    /// Friendly diagnostic for an unsupported feature. Callers should check
    /// `supports(feature)` first; it always names the backend and remediation.
    pub fn unsupported_message(&self, feature: BackendFeature) -> String {
        let backend = self.backend.display_name();
        let feature = feature.label();
        if matches!(
            self.backend,
            BackendId::SymPy | BackendId::Maxima | BackendId::Qalculate | BackendId::PariGp
        ) {
            format!(
                "unsupported by {backend} backend: {feature}; select SageMath in Settings for {feature}."
            )
        } else {
            format!(
                "unsupported by {backend} backend: {feature}; select a backend that supports {feature} in Settings."
            )
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackendDescriptor {
    pub id: BackendId,
    pub display_name: String,
    pub capabilities: BackendCapabilities,
}

impl BackendDescriptor {
    pub fn for_id(id: BackendId) -> Self {
        Self {
            id,
            display_name: id.display_name().to_string(),
            capabilities: BackendCapabilities::for_backend(id),
        }
    }

    pub fn sage() -> Self {
        Self::for_id(BackendId::Sage)
    }

    pub fn sympy() -> Self {
        Self::for_id(BackendId::SymPy)
    }

    pub fn maxima() -> Self {
        Self::for_id(BackendId::Maxima)
    }

    pub fn qalculate() -> Self {
        Self::for_id(BackendId::Qalculate)
    }

    pub fn pari_gp() -> Self {
        Self::for_id(BackendId::PariGp)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackendStatus {
    Starting,
    Ready { version: String },
    Restarting,
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendResult {
    pub ok: bool,
    pub latex: Option<String>,
    pub text: Option<String>,
    pub stdout: String,
    pub stderr: String,
    pub image_path: Option<String>,
    pub error: Option<ErrorInfo>,
}

/// Plot style carried to the backend worker and stored with plot outcomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlotStyle {
    pub background: [u8; 3],
    pub curve: [u8; 3],
    pub axes: [u8; 3],
    pub axes_label: [u8; 3],
    pub tick_label: [u8; 3],
    pub grid: [u8; 3],
    pub grid_width: u32,
    pub axes_width: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendRequest {
    pub id: u64,
    pub kind: EvalKind,
    pub code: String,
    pub name: Option<String>,
    pub plot_path: Option<String>,
    pub plot_style: Option<PlotStyle>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackendEvent {
    Status(BackendStatus),
    Started {
        id: u64,
    },
    Completed {
        id: u64,
        outcome: Result<BackendResult, String>,
    },
    Cancelled {
        id: u64,
    },
    /// Session state (raw backend code or assignment) could not be restored
    /// during replay and was dropped; the message describes what was lost.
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

/// Common runtime contract implemented by every local CAS backend.
pub trait CasBackend: Send {
    fn id(&self) -> BackendId;
    fn descriptor(&self) -> BackendDescriptor;
    fn capabilities(&self) -> BackendCapabilities;
    fn submit(&self, request: BackendRequest);
    fn cancel(&self, id: u64);
    fn refresh_constants(&self);
    fn shutdown(&self);
    fn events(&self) -> &Receiver<BackendEvent>;
    fn submitted_count(&self) -> usize;
}

/// Owned backend handle used by the app and tests.
pub struct BackendHandle {
    backend: Box<dyn CasBackend>,
}

impl BackendHandle {
    pub fn new(backend: Box<dyn CasBackend>) -> Self {
        Self { backend }
    }

    /// Spawn the SageMath process backend.
    pub fn spawn_sage(
        sage_python: Option<String>,
        plot_dir: std::path::PathBuf,
        notify: std::sync::Arc<dyn Fn() + Send + Sync>,
    ) -> BackendHandle {
        BackendHandle::new(Box::new(crate::sage::supervisor::SageBackend::spawn(
            sage_python,
            plot_dir,
            notify,
        )))
    }

    /// Spawn the local SymPy process backend.
    pub fn spawn_sympy(
        sympy_python: Option<String>,
        plot_dir: std::path::PathBuf,
        notify: std::sync::Arc<dyn Fn() + Send + Sync>,
    ) -> BackendHandle {
        BackendHandle::new(Box::new(SymPyHandle::spawn(sympy_python, plot_dir, notify)))
    }

    /// Spawn the local Maxima process backend.
    pub fn spawn_maxima(
        maxima_path: Option<String>,
        plot_dir: std::path::PathBuf,
        notify: std::sync::Arc<dyn Fn() + Send + Sync>,
    ) -> BackendHandle {
        BackendHandle::new(Box::new(MaximaHandle::spawn(maxima_path, plot_dir, notify)))
    }

    /// Spawn the local Qalculate! process backend.
    pub fn spawn_qalculate(
        qalc_path: Option<String>,
        plot_dir: std::path::PathBuf,
        notify: std::sync::Arc<dyn Fn() + Send + Sync>,
    ) -> BackendHandle {
        BackendHandle::new(Box::new(QalculateHandle::spawn(
            qalc_path, plot_dir, notify,
        )))
    }

    /// Spawn the local PARI/GP process backend.
    pub fn spawn_pari_gp(
        gp_path: Option<String>,
        plot_dir: std::path::PathBuf,
        notify: std::sync::Arc<dyn Fn() + Send + Sync>,
    ) -> BackendHandle {
        BackendHandle::new(Box::new(PariGpHandle::spawn(gp_path, plot_dir, notify)))
    }

    pub fn id(&self) -> BackendId {
        self.backend.id()
    }

    pub fn descriptor(&self) -> BackendDescriptor {
        self.backend.descriptor()
    }

    pub fn capabilities(&self) -> BackendCapabilities {
        self.backend.capabilities()
    }

    pub fn submit(&self, request: BackendRequest) {
        self.backend.submit(request);
    }

    pub fn cancel(&self, id: u64) {
        self.backend.cancel(id);
    }

    pub fn refresh_constants(&self) {
        self.backend.refresh_constants();
    }

    pub fn shutdown(&self) {
        self.backend.shutdown();
    }

    pub fn events(&self) -> &Receiver<BackendEvent> {
        self.backend.events()
    }

    pub fn submitted_count(&self) -> usize {
        self.backend.submitted_count()
    }

    #[cfg(test)]
    pub fn disconnected() -> Self {
        let (event_tx, events) = std::sync::mpsc::channel();
        drop(event_tx);
        Self::new(Box::new(TestBackend {
            events,
            submitted: std::sync::atomic::AtomicUsize::new(0),
        }))
    }

    /// Test-only handle whose event channel can be driven directly by tests
    /// exercising app-level bridge event polling.
    #[cfg(test)]
    pub fn test_channel() -> (Self, std::sync::mpsc::Sender<BackendEvent>) {
        let (event_tx, events) = std::sync::mpsc::channel();
        (
            Self::new(Box::new(TestBackend {
                events,
                submitted: std::sync::atomic::AtomicUsize::new(0),
            })),
            event_tx,
        )
    }

    #[cfg(test)]
    pub fn fake(config: fake::FakeConfig) -> (Self, fake::FakeControl) {
        fake::FakeBackend::spawn(config)
    }
}

impl Drop for BackendHandle {
    fn drop(&mut self) {
        self.backend.shutdown();
    }
}

#[cfg(test)]
pub(crate) struct TestBackend {
    events: Receiver<BackendEvent>,
    submitted: std::sync::atomic::AtomicUsize,
}

#[cfg(test)]
impl CasBackend for TestBackend {
    fn id(&self) -> BackendId {
        BackendId::Sage
    }

    fn descriptor(&self) -> BackendDescriptor {
        BackendDescriptor::sage()
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities::sage()
    }

    fn submit(&self, _request: BackendRequest) {
        self.submitted
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }

    fn cancel(&self, _id: u64) {}

    fn refresh_constants(&self) {}

    fn shutdown(&self) {}

    fn events(&self) -> &Receiver<BackendEvent> {
        &self.events
    }

    fn submitted_count(&self) -> usize {
        self.submitted.load(std::sync::atomic::Ordering::SeqCst)
    }
}
