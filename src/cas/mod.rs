//! Backend-neutral CAS contracts shared by localcas backends and the app.

use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, OnceLock};

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::constants::ConstantsCatalog;

pub mod features;
pub mod lowering;
pub mod manifest;
pub mod manifest_runtime;
pub mod maxima;
pub mod pari_gp;
pub mod protocol;
pub mod qalculate;
pub mod regex_lite;
pub mod registry;
pub mod sympy;
pub mod worker;

#[cfg(test)]
pub mod fake;
#[cfg(test)]
mod julia_tests;
#[cfg(test)]
mod octave_tests;
#[cfg(test)]
mod tests;

pub use features::{
    calculation_required_features, calculation_required_features_for_backend,
    calculation_required_features_for_capabilities, expr_required_features,
    expr_required_features_for_backend, expr_required_features_for_capabilities, missing_features,
    required_features, required_features_for_backend, required_features_for_capabilities,
};
pub use lowering::{
    classify_lowering_failure, compiled_from_lowered, eval_target, lower_input_for_backend,
    lower_with_adapter, lower_with_manifest, request_from_compiled, request_from_lowered,
    BackendLowering, LoweredCalculation, LoweringFailureKind, MaximaLowering, PariGpLowering,
    QalculateLowering, SageLowering, SymPyLowering,
};
pub use manifest::{
    builtin_manifests, builtin_worker_script, load_external_catalog_file, load_manifest,
    load_manifest_file, load_manifests_from_dir, BackendManifest, BackendMetadata, BuiltinAdapter,
    CatalogConfig, CatalogConstant, CatalogKind, DiscoveryConfig, DiscoveryMode, DiscoveryTarget,
    LoweringKind, ManifestCandidate, ManifestCapabilities, ManifestDirectoryLoad, ManifestError,
    ManifestFileError, ManifestLowering, NormalizationRule, OneshotConfig, OneshotInputMode,
    OneshotLineEndings, OutputFraming, SyntaxMapping, Template, VersionSource, WorkerConfig,
    WorkerEntryPoint, WorkerProtocol, JULIA_MANIFEST_TOML, MAXIMA_MANIFEST_TOML,
    MAX_EXTERNAL_CATALOG_BYTES, MAX_EXTERNAL_CATALOG_ENTRIES, MAX_WORKER_OUTPUT_RULES,
    OCTAVE_MANIFEST_TOML, PARI_GP_MANIFEST_TOML, QALCULATE_MANIFEST_TOML, SAGE_MANIFEST_TOML,
    SCHEMA_VERSION, SYMPY_MANIFEST_TOML,
};
pub use manifest_runtime::{
    discover_manifest, discover_manifest_interpreter, discover_manifest_target,
    manifest_runtime_spec, manifest_uses_override, parse_target_version, probe_manifest,
    spawn_worker_from_manifest, ManifestDiscovery, ManifestProbe,
};
pub use maxima::MaximaHandle;
pub use pari_gp::PariGpHandle;
pub use protocol::{
    ConstantEntry, ErrorInfo, EvalKind, PlotDataWire, PlotSeriesWire, Request, Response,
};
pub use qalculate::QalculateHandle;
pub use registry::BackendRegistry;
pub use sympy::SymPyHandle;
pub use worker::RuntimeWorkerSpec;

/// Stable identity of a local CAS backend.
///
/// The five built-in variants remain fixed; user manifests use
/// [`BackendId::Custom`] with an interned, validated lowercase slug. `BackendId`
/// stays `Copy`, and serde always uses the string identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum BackendId {
    #[default]
    Sage,
    SymPy,
    Maxima,
    Qalculate,
    PariGp,
    Custom(&'static str),
}

impl Serialize for BackendId {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for BackendId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        Self::from_stable_id(&raw)
            .ok_or_else(|| D::Error::custom(format!("invalid backend id `{raw}`")))
    }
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
            BackendId::Custom(raw) => raw,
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
            BackendId::Custom(raw) => raw,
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
            BackendId::Custom(raw) => raw,
        }
    }

    /// True for the five built-in backends; false for manifest-defined ids.
    pub const fn is_builtin(self) -> bool {
        !matches!(self, BackendId::Custom(_))
    }

    /// Intern a validated custom backend slug.
    ///
    /// Slugs must match `[a-z0-9_]+` and be 1..=48 characters long. Invalid
    /// slugs return `None`.
    pub fn custom(raw: &str) -> Option<Self> {
        if !is_valid_custom_slug(raw) {
            return None;
        }
        Some(BackendId::Custom(intern_custom_slug(raw)))
    }

    pub fn from_stable_id(value: &str) -> Option<Self> {
        let normalized = value.trim().to_ascii_lowercase();
        match normalized.as_str() {
            "sage" => Some(Self::Sage),
            "sympy" => Some(Self::SymPy),
            "maxima" => Some(Self::Maxima),
            "qalculate" => Some(Self::Qalculate),
            "pari_gp" => Some(Self::PariGp),
            _ => Self::custom(&normalized),
        }
    }

    pub fn descriptor(self) -> BackendDescriptor {
        BackendDescriptor::for_id(self)
    }

    /// Build a runtime descriptor from a validated manifest, including custom
    /// backend ids and their manifest display name/capabilities.
    pub fn descriptor_from_manifest(
        manifest: &manifest::BackendManifest,
    ) -> Option<BackendDescriptor> {
        let id = Self::from_stable_id(&manifest.backend.id)?;
        Some(BackendDescriptor {
            id,
            display_name: manifest.backend.display_name.clone(),
            capabilities: manifest.capabilities.to_backend_capabilities(id),
        })
    }
}

/// Validate a custom backend id slug (`[a-z0-9_]+`, 1..=48 characters).
pub fn is_valid_custom_slug(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 48
        && value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

fn intern_custom_slug(slug: &str) -> &'static str {
    static INTERNED: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let set = INTERNED.get_or_init(|| Mutex::new(HashSet::new()));
    let mut guard = set.lock().unwrap_or_else(|err| err.into_inner());
    if let Some(existing) = guard.get(slug) {
        return existing;
    }
    let leaked: &'static str = Box::leak(slug.to_string().into_boxed_str());
    guard.insert(leaked);
    leaked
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

    /// Conservative fallback capability table for a custom backend id when no
    /// manifest metadata is available: nothing supported, no cancellation.
    pub const fn custom(backend: BackendId) -> Self {
        Self {
            backend,
            symbolic_evaluation: false,
            numeric_evaluation: false,
            exact_rationals: false,
            calculus: false,
            matrices: false,
            solve: false,
            odes: false,
            pdes: false,
            vectors: false,
            complex: false,
            combinatorics: false,
            distributions: false,
            statistics: false,
            transforms: false,
            units_conversions: false,
            physical_constants: false,
            plots: false,
            raw_code: false,
            session_assignments: false,
            replay: false,
            advanced_helpers: false,
            cancellation_strategy: CancellationStrategy::None,
        }
    }

    pub fn for_backend(id: BackendId) -> Self {
        match id {
            BackendId::Sage => Self::sage(),
            BackendId::SymPy => Self::sympy(),
            BackendId::Maxima => Self::maxima(),
            BackendId::Qalculate => Self::qalculate(),
            BackendId::PariGp => Self::pari_gp(),
            BackendId::Custom(_) => Self::custom(id),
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
        self.unsupported_message_with_backend_name(feature, self.backend.display_name())
    }

    /// Friendly diagnostic using a manifest/registry-resolved backend display
    /// name (for custom ids whose raw slug is not the display name).
    pub fn unsupported_message_with_backend_name(
        &self,
        feature: BackendFeature,
        backend_name: &str,
    ) -> String {
        let feature = feature.label();
        if self.backend == BackendId::Sage {
            format!(
                "unsupported by {backend_name} backend: {feature}; select a backend that supports {feature} in Settings."
            )
        } else {
            format!(
                "unsupported by {backend_name} backend: {feature}; select SageMath in Settings for {feature}."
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

#[derive(Debug, Clone, PartialEq)]
pub struct BackendResult {
    pub ok: bool,
    pub latex: Option<String>,
    pub text: Option<String>,
    pub stdout: String,
    pub stderr: String,
    pub image_path: Option<String>,
    pub plot_data: Option<crate::plot::PlotData>,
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

#[derive(Debug, Clone, PartialEq)]
pub struct BackendRequest {
    pub id: u64,
    pub kind: EvalKind,
    pub code: String,
    pub name: Option<String>,
    pub plot_path: Option<String>,
    pub plot_style: Option<PlotStyle>,
    pub plot_params: Option<BTreeMap<String, f64>>,
}

#[derive(Debug, Clone, PartialEq)]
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

    /// Spawn a backend from a validated manifest through the generic runtime.
    ///
    /// `manifest_dir` is the directory containing the manifest file for user
    /// manifests (script paths resolve strictly inside it); built-in manifests
    /// pass `None` and use the compile-time embedded script map.
    pub fn spawn_manifest(
        manifest: &manifest::BackendManifest,
        manifest_dir: Option<&std::path::Path>,
        override_exe: Option<String>,
        plot_dir: std::path::PathBuf,
        notify: std::sync::Arc<dyn Fn() + Send + Sync>,
    ) -> Result<BackendHandle, String> {
        manifest_runtime::spawn_worker_from_manifest(
            manifest,
            manifest_dir,
            override_exe,
            plot_dir,
            notify,
        )
    }

    /// Spawn the SageMath process backend from its built-in manifest.
    pub fn spawn_sage(
        sage_python: Option<String>,
        plot_dir: std::path::PathBuf,
        notify: std::sync::Arc<dyn Fn() + Send + Sync>,
    ) -> BackendHandle {
        manifest_runtime::spawn_builtin_manifest(BackendId::Sage, sage_python, plot_dir, notify)
    }

    /// Spawn the local SymPy process backend from its built-in manifest.
    pub fn spawn_sympy(
        sympy_python: Option<String>,
        plot_dir: std::path::PathBuf,
        notify: std::sync::Arc<dyn Fn() + Send + Sync>,
    ) -> BackendHandle {
        manifest_runtime::spawn_builtin_manifest(BackendId::SymPy, sympy_python, plot_dir, notify)
    }

    /// Spawn the local Maxima process backend from its built-in manifest.
    pub fn spawn_maxima(
        maxima_path: Option<String>,
        plot_dir: std::path::PathBuf,
        notify: std::sync::Arc<dyn Fn() + Send + Sync>,
    ) -> BackendHandle {
        manifest_runtime::spawn_builtin_manifest(BackendId::Maxima, maxima_path, plot_dir, notify)
    }

    /// Spawn the local Qalculate! process backend from its built-in manifest.
    pub fn spawn_qalculate(
        qalc_path: Option<String>,
        plot_dir: std::path::PathBuf,
        notify: std::sync::Arc<dyn Fn() + Send + Sync>,
    ) -> BackendHandle {
        manifest_runtime::spawn_builtin_manifest(BackendId::Qalculate, qalc_path, plot_dir, notify)
    }

    /// Spawn the local PARI/GP process backend from its built-in manifest.
    pub fn spawn_pari_gp(
        gp_path: Option<String>,
        plot_dir: std::path::PathBuf,
        notify: std::sync::Arc<dyn Fn() + Send + Sync>,
    ) -> BackendHandle {
        manifest_runtime::spawn_builtin_manifest(BackendId::PariGp, gp_path, plot_dir, notify)
    }

    /// Clean erroring handle for manifest/runtime construction failures.
    pub(crate) fn spawn_error(id: BackendId, message: String) -> Self {
        Self::new(Box::new(ErrorBackend::new(id, message)))
    }

    /// Compile-safe fallback handle for a dynamic backend id that has no
    /// runtime launcher yet. Reports a clean error instead of panicking.
    pub fn unsupported(id: BackendId) -> Self {
        Self::new(Box::new(UnsupportedBackend::new(id)))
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

/// Clean erroring fallback for runtime construction failures.
pub(crate) struct ErrorBackend {
    id: BackendId,
    message: String,
    sender: Sender<BackendEvent>,
    events: Receiver<BackendEvent>,
    submitted: AtomicUsize,
}

impl ErrorBackend {
    fn new(id: BackendId, message: String) -> Self {
        let (sender, events) = mpsc::channel();
        let _ = sender.send(BackendEvent::Status(BackendStatus::Error(message.clone())));
        Self {
            id,
            message,
            sender,
            events,
            submitted: AtomicUsize::new(0),
        }
    }
}

impl CasBackend for ErrorBackend {
    fn id(&self) -> BackendId {
        self.id
    }

    fn descriptor(&self) -> BackendDescriptor {
        BackendDescriptor::for_id(self.id)
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities::for_backend(self.id)
    }

    fn submit(&self, request: BackendRequest) {
        self.submitted.fetch_add(1, Ordering::SeqCst);
        let _ = self.sender.send(BackendEvent::Completed {
            id: request.id,
            outcome: Err(self.message.clone()),
        });
    }

    fn cancel(&self, _id: u64) {}

    fn refresh_constants(&self) {}

    fn shutdown(&self) {}

    fn events(&self) -> &Receiver<BackendEvent> {
        &self.events
    }

    fn submitted_count(&self) -> usize {
        self.submitted.load(Ordering::SeqCst)
    }
}

/// Clean erroring fallback for backend ids without a runtime launcher.
pub(crate) struct UnsupportedBackend {
    id: BackendId,
    events: Receiver<BackendEvent>,
    sender: Sender<BackendEvent>,
    submitted: AtomicUsize,
}

impl UnsupportedBackend {
    fn new(id: BackendId) -> Self {
        let (sender, events) = mpsc::channel();
        let _ = sender.send(BackendEvent::Status(BackendStatus::Error(format!(
            "backend `{}` is not available in this build",
            id.display_name()
        ))));
        Self {
            id,
            events,
            sender,
            submitted: AtomicUsize::new(0),
        }
    }
}

impl CasBackend for UnsupportedBackend {
    fn id(&self) -> BackendId {
        self.id
    }

    fn descriptor(&self) -> BackendDescriptor {
        BackendDescriptor::for_id(self.id)
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities::for_backend(self.id)
    }

    fn submit(&self, request: BackendRequest) {
        self.submitted.fetch_add(1, Ordering::SeqCst);
        let _ = self.sender.send(BackendEvent::Completed {
            id: request.id,
            outcome: Err(format!(
                "backend `{}` is not available in this build",
                self.id.display_name()
            )),
        });
    }

    fn cancel(&self, _id: u64) {}

    fn refresh_constants(&self) {}

    fn shutdown(&self) {}

    fn events(&self) -> &Receiver<BackendEvent> {
        &self.events
    }

    fn submitted_count(&self) -> usize {
        self.submitted.load(Ordering::SeqCst)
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
