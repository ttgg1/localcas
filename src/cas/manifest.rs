//! Declarative TOML backend manifests: schema, validation, loading, and pure
//! manifest-driven lowering.
//!
//! A manifest is a self-contained, offline description of a local CAS backend:
//! metadata, interpreter discovery/probe settings, worker protocol config,
//! capability table, and a syntax/lowering mapping. Loading is pure: it never
//! starts workers, runs scripts, or touches the network. Built-in manifests for
//! SageMath, SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia live
//! under `src/cas/manifests/` as canonical schema examples; existing runtime
//! lowering remains the default for the legacy built-ins.
//!
//! Schema v2 `[discovery]` supports the generic Python probe mode and a
//! `direct` probe-free mode. Both modes may declare optional
//! `[discovery.target]` metadata for validating a backend executable (for
//! example `maxima --version`, `qalc --version`, or `gp --version`) with
//! marker or `version_regex` extraction, env bindings, probe timeouts, and
//! error templates. Loading stays pure metadata: no processes are executed.
//!
//! # Schema version 2
//!
//! Every manifest requires `schema_version = 2` and these tables:
//!
//! - `[backend]`: `id` (lowercase custom slug or built-in id), `display_name`,
//!   `code_label`, `error_label`, `raw_code_label`, `thread_prefix`,
//!   `override_key`, and optional `override_env`. `override_env` is the
//!   environment fallback for the Python interpreter in `python_probe` mode
//!   without a target; when `[discovery.target]` is declared it must equal
//!   `discovery.target.program_env`, and it is rejected for `direct` discovery
//!   without a target.
//! - `[discovery]`: `mode = "python_probe" | "direct"` (default
//!   `python_probe`). Python-probe discovery requires `probe`, ordered
//!   `[[discovery.candidates]]` tables (`program` and optional `args`),
//!   `missing_interpreter_error` (`{failures}`), and `discovery_error`
//!   (`{err}`), and either mode may declare `[discovery.target]`
//!   program/version validation metadata (required `program_candidates`,
//!   `version_args`, `missing_error`; optional `version_marker`,
//!   `version_source`, `program_env`, `version_env`, `version_regex`,
//!   `command_label`, `override_error`, `startup_error` (`{path}`/`{err}`
//!   placeholders), and `probe_timeout_secs` default `5`). Direct mode allows
//!   `mode` and optional `target`, and cannot use embedded Python scripts.
//! - `[worker]`: `protocol = "json_lines" | "oneshot_cli"`,
//!   `startup_timeout_secs >= 1`, optional `args` (default `[]`), optional
//!   `env` table, and exactly one entry point. `json_lines` accepts relative
//!   `embedded_script`, relative `embedded_scripts` list, relative
//!   `external_script`, or a non-empty `command` string array. `oneshot_cli`
//!   accepts one relative `external_script` or `command` (argv only, no
//!   shell), requires `input = "stdin" | "arg"` (`arg` requires
//!   `args_template` with `{input}` exactly once), and supports optional
//!   `timeout_secs`, relative `working_dir`, `prelude` lines, `prelude_args`
//!   with `{prelude_file}`, `line_endings = "lf" | "crlf" | "none"`,
//!   `output_framing = "whole_stdout" | "last_line" | "markers"` with
//!   `begin_marker`/`end_marker`, `stderr_is_error`, `error_exit_codes`, and
//!   `[[worker.output_rules]]` normalization rules (`trim`, `strip_prefix`,
//!   `strip_suffix`, `replace`, `regex_replace`). Stateless oneshot manifests
//!   must disable `session_assignments`/`replay`, use
//!   `cancellation_strategy = "none"`, and cannot use `catalog.kind = "worker"`.
//! - `[capabilities]`: every [`BackendFeature`] snake_case key as a boolean plus
//!   `cancellation_strategy` (`"kill_and_replay"` or `"none"`).
//! - `[catalog]` optional: `kind = "worker" | "none" | "inline" | "qalculate" |
//!   "external"`; `inline` requires one or more `[[catalog.constants]]`
//!   entries with `slug`, `token`, `title`, `description`, `value`, `aliases`,
//!   and optional `units`, `physical`, `category`, `latex`, `provenance`.
//!   `external` requires a relative `path` confined to the manifest directory
//!   (`.json` or `.toml`, size/entry bounded) containing the same constants
//!   metadata; it is loaded purely at file/registry load.
//! - `[syntax]`: optional `lowering = "manifest" | "builtin_adapter"`
//!   (default `manifest`), optional `adapter` (required for
//!   `builtin_adapter`, must match a built-in backend id), `raw_prefix`,
//!   operator spellings (including optional `exact_divide_operator` for
//!   statically exact division), structural templates for assignments,
//!   constants, calls, equations, calculus, solving, matrices, vectors,
//!   units, and raw prefixes, plus the `[syntax.constants]`,
//!   `[syntax.functions]`,
//!   `[syntax.units]`, `[syntax.unit_aliases]`, and optional
//!   `[syntax.unit_prefixes]` mapping tables. Unit tables map tokens for
//!   lowering only; the exact offline unit catalog metadata (factors,
//!   dimensions, previews, aliases) remains built-in and manifests cannot
//!   declare a separate units catalog or external units file. Optional
//!   construct templates are required at lowering time only when the
//!   corresponding capability is enabled.
//!
//! Unknown keys at every level are rejected so typos fail loudly. Validation
//! also rejects control characters in template/command/env fields and rejects
//! absolute paths, `..`, and `./` (`Component::CurDir`) path segments in
//! relative script entries. Validation diagnostics carry the TOML path plus
//! line/column when the parser provides a span.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::Range;
use std::path::{Component, Path, PathBuf};

use toml_edit::{Document, Table};

use crate::cas::features::{call_feature_family, call_feature_family_for_capabilities};
use crate::cas::lowering::{parse_and_preview, LoweredCalculation};
use crate::cas::regex_lite::RegexLite;
use crate::cas::{
    BackendCapabilities, BackendDescriptor, BackendFeature, BackendId, CancellationStrategy,
};
use crate::mathlang::ast::{BinaryOp, Calculation, ConversionTarget, Expr, SumKind, UnaryOp};
use crate::mathlang::diagnostics::{Diagnostic, Span};
use crate::mathlang::names::is_imaginary_unit_name;
use crate::mathlang::units::{UnitExponent, UnitExpr, UNIT_PREFIXES};
use crate::mathlang::CalculationKind;

/// Current stable manifest schema version.
pub const SCHEMA_VERSION: u32 = 2;

/// Canonical SageMath manifest TOML.
pub const SAGE_MANIFEST_TOML: &str = include_str!("manifests/sage.toml");
/// Canonical SymPy manifest TOML.
pub const SYMPY_MANIFEST_TOML: &str = include_str!("manifests/sympy.toml");
/// Canonical Maxima manifest TOML.
pub const MAXIMA_MANIFEST_TOML: &str = include_str!("manifests/maxima.toml");
/// Canonical Qalculate! manifest TOML.
pub const QALCULATE_MANIFEST_TOML: &str = include_str!("manifests/qalculate.toml");
/// Canonical PARI/GP manifest TOML.
pub const PARI_GP_MANIFEST_TOML: &str = include_str!("manifests/pari_gp.toml");
/// Canonical GNU Octave manifest TOML.
pub const OCTAVE_MANIFEST_TOML: &str = include_str!("manifests/octave.toml");
/// Canonical Julia manifest TOML.
pub const JULIA_MANIFEST_TOML: &str = include_str!("manifests/julia.toml");

/// Maximum external constants metadata file size accepted by external catalogs.
pub const MAX_EXTERNAL_CATALOG_BYTES: u64 = 256 * 1024;
/// Maximum number of constant entries accepted by an external catalog file.
pub const MAX_EXTERNAL_CATALOG_ENTRIES: usize = 256;
/// Maximum number of declarative output-normalization rules per oneshot worker.
pub const MAX_WORKER_OUTPUT_RULES: usize = 32;

const ROOT_KEYS: &[&str] = &[
    "schema_version",
    "backend",
    "discovery",
    "worker",
    "capabilities",
    "catalog",
    "syntax",
];
const BACKEND_KEYS: &[&str] = &[
    "id",
    "display_name",
    "code_label",
    "error_label",
    "raw_code_label",
    "thread_prefix",
    "override_key",
    "override_env",
];
const DISCOVERY_KEYS: &[&str] = &[
    "mode",
    "probe",
    "candidates",
    "missing_interpreter_error",
    "discovery_error",
    "target",
];
const DISCOVERY_TARGET_KEYS: &[&str] = &[
    "program_candidates",
    "version_args",
    "version_marker",
    "version_regex",
    "version_source",
    "program_env",
    "version_env",
    "missing_error",
    "override_error",
    "startup_error",
    "command_label",
    "probe_timeout_secs",
];
const CANDIDATE_KEYS: &[&str] = &["program", "args"];
const WORKER_KEYS: &[&str] = &[
    "protocol",
    "startup_timeout_secs",
    "args",
    "env",
    "embedded_script",
    "embedded_scripts",
    "external_script",
    "command",
    "spawn_error",
    "input",
    "args_template",
    "timeout_secs",
    "working_dir",
    "prelude",
    "prelude_args",
    "line_endings",
    "output_framing",
    "begin_marker",
    "end_marker",
    "stderr_is_error",
    "error_exit_codes",
    "output_rules",
];
const ONESHOT_ONLY_WORKER_KEYS: &[&str] = &[
    "input",
    "args_template",
    "timeout_secs",
    "working_dir",
    "prelude",
    "prelude_args",
    "line_endings",
    "output_framing",
    "begin_marker",
    "end_marker",
    "stderr_is_error",
    "error_exit_codes",
    "output_rules",
];
const OUTPUT_RULE_KEYS: &[&str] = &["kind", "pattern", "replacement"];
const CATALOG_KEYS: &[&str] = &["kind", "constants", "path"];
const CATALOG_CONSTANT_KEYS: &[&str] = &[
    "slug",
    "token",
    "title",
    "description",
    "value",
    "units",
    "physical",
    "category",
    "aliases",
    "latex",
    "provenance",
];
const SYNTAX_KEYS: &[&str] = &[
    "lowering",
    "adapter",
    "raw_prefix",
    "assignment_template",
    "constant_template",
    "call_template",
    "equation_operator",
    "add_operator",
    "subtract_operator",
    "multiply_operator",
    "divide_operator",
    "exact_divide_operator",
    "power_operator",
    "cross_template",
    "factorial_template",
    "physical_constant_template",
    "derivative_template",
    "integral_indefinite_template",
    "integral_definite_template",
    "limit_template",
    "sum_template",
    "product_template",
    "taylor_template",
    "nint_template",
    "find_root_template",
    "nsolve_template",
    "plot_template",
    "vector_template",
    "matrix_template",
    "matrix_column_template",
    "matrix_row_template",
    "matrix_row_separator",
    "matrix_cell_separator",
    "equation_list_template",
    "quantity_template",
    "unit_quantity_template",
    "conversion_template",
    "conversion_base_template",
    "prime_template",
    "ode_template",
    "pde_template",
    "transform_template",
    "constants",
    "functions",
    "units",
    "unit_aliases",
    "unit_prefixes",
];

const CAPABILITY_KEYS: [&str; 21] = [
    "symbolic_evaluation",
    "numeric_evaluation",
    "exact_rationals",
    "calculus",
    "matrices",
    "solve",
    "odes",
    "pdes",
    "vectors",
    "complex",
    "combinatorics",
    "distributions",
    "statistics",
    "transforms",
    "units_conversions",
    "physical_constants",
    "plots",
    "raw_code",
    "session_assignments",
    "replay",
    "advanced_helpers",
];

/// Deterministic validation or loading diagnostic for one manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestError {
    /// TOML path such as `syntax.power_operator` or `discovery.candidates[1]`.
    pub path: String,
    /// One-based line number when the diagnostic has a source span.
    pub line: Option<usize>,
    /// One-based column number when the diagnostic has a source span.
    pub column: Option<usize>,
    pub message: String,
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.path.is_empty(), self.line, self.column) {
            (false, Some(line), Some(column)) => {
                write!(
                    f,
                    "{} at line {line}, column {column}: {}",
                    self.path, self.message
                )
            }
            (false, _, _) => write!(f, "{}: {}", self.path, self.message),
            (true, Some(line), Some(column)) => {
                write!(f, "line {line}, column {column}: {}", self.message)
            }
            (true, _, _) => write!(f, "{}", self.message),
        }
    }
}

impl std::error::Error for ManifestError {}

/// Per-file error report from directory loading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestFileError {
    pub file: PathBuf,
    pub errors: Vec<ManifestError>,
}

impl fmt::Display for ManifestFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.file.display())?;
        for error in &self.errors {
            write!(f, "\n  {error}")?;
        }
        Ok(())
    }
}

/// A manifest loaded from a directory together with its source path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedManifest {
    pub file: PathBuf,
    pub manifest: BackendManifest,
}

/// Deterministic result of loading every `.toml` file in a directory.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ManifestDirectoryLoad {
    pub manifests: Vec<LoadedManifest>,
    pub errors: Vec<ManifestFileError>,
}

/// Validated backend UI/runtime metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendMetadata {
    pub id: String,
    pub display_name: String,
    pub code_label: String,
    pub error_label: String,
    pub raw_code_label: String,
    pub thread_prefix: String,
    pub override_key: String,
    pub override_env: String,
}

/// One ordered interpreter candidate from a manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestCandidate {
    pub program: String,
    pub args: Vec<String>,
}

/// How interpreter discovery runs for a manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscoveryMode {
    PythonProbe,
    Direct,
}

impl DiscoveryMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            DiscoveryMode::PythonProbe => "python_probe",
            DiscoveryMode::Direct => "direct",
        }
    }
}

/// Streams captured when probing `[discovery.target]` version output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionSource {
    Stdout,
    Stderr,
    Both,
}

impl VersionSource {
    pub const fn as_str(self) -> &'static str {
        match self {
            VersionSource::Stdout => "stdout",
            VersionSource::Stderr => "stderr",
            VersionSource::Both => "both",
        }
    }
}

/// Target executable validation metadata for Python-proxy backends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryTarget {
    pub program_candidates: Vec<String>,
    pub version_args: Vec<String>,
    pub version_marker: Option<String>,
    /// Optional bounded regex used to extract the version label from the
    /// selected probe stream (takes precedence over `version_marker`).
    pub version_regex: Option<String>,
    pub version_source: VersionSource,
    pub program_env: Option<String>,
    pub version_env: Option<String>,
    pub missing_error: Template,
    /// Optional exact template for an invalid explicit target override, with
    /// `{path}` and `{err}` placeholders.
    pub override_error: Option<Template>,
    /// Optional template wrapping a target probe spawn failure, with `{path}`
    /// and `{err}` placeholders.
    pub startup_error: Option<Template>,
    /// Optional canonical command label used in probe diagnostics (for
    /// example `qalc` instead of the override path basename).
    pub command_label: Option<String>,
    /// Per-probe timeout in seconds (default 5).
    pub probe_timeout_secs: u64,
}

/// Interpreter discovery and probe settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryConfig {
    pub mode: DiscoveryMode,
    /// Probe snippet for `mode = "python_probe"`; `None` for direct mode.
    pub probe: Option<String>,
    pub candidates: Vec<ManifestCandidate>,
    pub missing_interpreter_error: Option<Template>,
    pub discovery_error: Option<Template>,
    pub target: Option<DiscoveryTarget>,
}

/// Supported worker wire protocols.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkerProtocol {
    JsonLines,
    OneshotCli,
}

impl WorkerProtocol {
    pub const fn as_str(self) -> &'static str {
        match self {
            WorkerProtocol::JsonLines => "json_lines",
            WorkerProtocol::OneshotCli => "oneshot_cli",
        }
    }
}

/// Where the worker entry point comes from. Loading never resolves or executes
/// these paths; they are metadata/config for a backend launcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkerEntryPoint {
    EmbeddedScript(String),
    EmbeddedScripts(Vec<String>),
    ExternalScript(String),
    Command(Vec<String>),
}

/// Worker protocol and startup configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerConfig {
    pub protocol: WorkerProtocol,
    pub entry_point: WorkerEntryPoint,
    pub startup_timeout_secs: u64,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    /// Optional launch-error template with `{program}` and `{err}`
    /// placeholders; absent uses the generic backend-named error wrapper.
    pub spawn_error: Option<Template>,
    /// Declarative one-shot CLI adapter settings for `protocol = "oneshot_cli"`.
    pub oneshot: Option<OneshotConfig>,
}

/// Input transport for a declarative one-shot CLI worker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OneshotInputMode {
    Stdin,
    Arg,
}

impl OneshotInputMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            OneshotInputMode::Stdin => "stdin",
            OneshotInputMode::Arg => "arg",
        }
    }
}

/// Line ending appended to one-shot stdin/prelude lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OneshotLineEndings {
    Lf,
    Crlf,
    None,
}

impl OneshotLineEndings {
    pub const fn as_str(self) -> &'static str {
        match self {
            OneshotLineEndings::Lf => "lf",
            OneshotLineEndings::Crlf => "crlf",
            OneshotLineEndings::None => "none",
        }
    }

    pub const fn terminator(self) -> &'static str {
        match self {
            OneshotLineEndings::Lf => "\n",
            OneshotLineEndings::Crlf => "\r\n",
            OneshotLineEndings::None => "",
        }
    }
}

/// How one-shot stdout is framed into the result text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputFraming {
    WholeStdout,
    LastLine,
    Markers { begin: String, end: String },
}

impl OutputFraming {
    pub const fn as_str(&self) -> &'static str {
        match self {
            OutputFraming::WholeStdout => "whole_stdout",
            OutputFraming::LastLine => "last_line",
            OutputFraming::Markers { .. } => "markers",
        }
    }
}

/// One declarative output normalization rule for one-shot results.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NormalizationRule {
    Trim,
    StripPrefix(String),
    StripSuffix(String),
    Replace {
        pattern: String,
        replacement: String,
    },
    RegexReplace {
        pattern: String,
        replacement: String,
    },
}

/// Declarative one-shot CLI worker behavior.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OneshotConfig {
    pub input: OneshotInputMode,
    pub args_template: Option<Vec<String>>,
    pub timeout_secs: u64,
    pub working_dir: Option<String>,
    pub prelude: Vec<String>,
    pub prelude_args: Option<Vec<String>>,
    pub line_endings: OneshotLineEndings,
    pub output_framing: OutputFraming,
    pub stderr_is_error: bool,
    pub error_exit_codes: Vec<i32>,
    pub output_rules: Vec<NormalizationRule>,
}

/// Kind of constants catalog provided by a backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogKind {
    Worker,
    None,
    Inline,
    Qalculate,
    External,
}

impl CatalogKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            CatalogKind::Worker => "worker",
            CatalogKind::None => "none",
            CatalogKind::Inline => "inline",
            CatalogKind::Qalculate => "qalculate",
            CatalogKind::External => "external",
        }
    }
}

/// One static inline constant entry from a manifest catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogConstant {
    pub slug: String,
    pub token: String,
    pub title: String,
    pub description: String,
    pub value: String,
    pub units: Option<String>,
    pub physical: bool,
    /// Optional explicit category (`mathematical` or `physical`).
    pub category: Option<String>,
    pub aliases: Vec<String>,
    pub latex: Option<String>,
    pub provenance: Option<String>,
}

/// Manifest `[catalog]` configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogConfig {
    pub kind: CatalogKind,
    pub constants: Vec<CatalogConstant>,
    /// Relative metadata file path for `kind = "external"`.
    pub path: Option<String>,
}

/// Syntax lowering mode selected by a manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoweringKind {
    Manifest,
    BuiltinAdapter,
}

impl LoweringKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            LoweringKind::Manifest => "manifest",
            LoweringKind::BuiltinAdapter => "builtin_adapter",
        }
    }
}

/// Built-in lowering adapter identifiers for `[syntax] lowering = "builtin_adapter"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinAdapter {
    Sage,
    SymPy,
    Maxima,
    Qalculate,
    PariGp,
}

impl BuiltinAdapter {
    pub const fn as_str(self) -> &'static str {
        match self {
            BuiltinAdapter::Sage => "sage",
            BuiltinAdapter::SymPy => "sympy",
            BuiltinAdapter::Maxima => "maxima",
            BuiltinAdapter::Qalculate => "qalculate",
            BuiltinAdapter::PariGp => "pari_gp",
        }
    }

    pub const fn backend_id(self) -> BackendId {
        match self {
            BuiltinAdapter::Sage => BackendId::Sage,
            BuiltinAdapter::SymPy => BackendId::SymPy,
            BuiltinAdapter::Maxima => BackendId::Maxima,
            BuiltinAdapter::Qalculate => BackendId::Qalculate,
            BuiltinAdapter::PariGp => BackendId::PariGp,
        }
    }
}

/// Declarative capability table matching every [`BackendFeature`] family plus
/// a cancellation strategy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestCapabilities {
    features: BTreeMap<String, bool>,
    pub cancellation_strategy: CancellationStrategy,
}

impl ManifestCapabilities {
    pub fn supports(&self, feature: BackendFeature) -> bool {
        self.features
            .get(feature_key(feature))
            .copied()
            .unwrap_or(false)
    }

    pub fn as_map(&self) -> &BTreeMap<String, bool> {
        &self.features
    }

    /// Compare against runtime capability metadata family by family.
    pub fn matches(&self, capabilities: &BackendCapabilities) -> bool {
        self.cancellation_strategy == capabilities.cancellation_strategy
            && BackendFeature::ALL
                .iter()
                .all(|feature| self.supports(*feature) == capabilities.supports(*feature))
    }

    /// Materialize runtime capability metadata for a backend id.
    pub fn to_backend_capabilities(&self, backend: BackendId) -> BackendCapabilities {
        BackendCapabilities {
            backend,
            symbolic_evaluation: self.supports(BackendFeature::SymbolicEvaluation),
            numeric_evaluation: self.supports(BackendFeature::NumericEvaluation),
            exact_rationals: self.supports(BackendFeature::ExactRationals),
            calculus: self.supports(BackendFeature::Calculus),
            matrices: self.supports(BackendFeature::Matrices),
            solve: self.supports(BackendFeature::Solve),
            odes: self.supports(BackendFeature::Odes),
            pdes: self.supports(BackendFeature::Pdes),
            vectors: self.supports(BackendFeature::Vectors),
            complex: self.supports(BackendFeature::Complex),
            combinatorics: self.supports(BackendFeature::Combinatorics),
            distributions: self.supports(BackendFeature::Distributions),
            statistics: self.supports(BackendFeature::Statistics),
            transforms: self.supports(BackendFeature::Transforms),
            units_conversions: self.supports(BackendFeature::UnitsConversions),
            physical_constants: self.supports(BackendFeature::PhysicalConstants),
            plots: self.supports(BackendFeature::Plots),
            raw_code: self.supports(BackendFeature::RawCode),
            session_assignments: self.supports(BackendFeature::SessionAssignments),
            replay: self.supports(BackendFeature::Replay),
            advanced_helpers: self.supports(BackendFeature::AdvancedHelpers),
            cancellation_strategy: self.cancellation_strategy,
        }
    }
}

/// Validated string template with checked placeholders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    source: String,
    parts: Vec<TemplatePart>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TemplatePart {
    Literal(String),
    Named(String),
    Positional(usize),
}

#[derive(Debug, Clone, Copy)]
enum TemplateKind {
    Named {
        allowed: &'static [&'static str],
        required: &'static [&'static str],
    },
    Function,
}

impl Template {
    pub fn as_str(&self) -> &str {
        &self.source
    }

    /// Render a named-placeholder template. Returns `None` when a requested
    /// value is missing or the template uses positional placeholders.
    pub fn render(&self, values: &[(&str, &str)]) -> Option<String> {
        let mut out = String::new();
        for part in &self.parts {
            match part {
                TemplatePart::Literal(literal) => out.push_str(literal),
                TemplatePart::Named(name) => {
                    let (_, value) = values.iter().find(|(key, _)| key == name)?;
                    out.push_str(value);
                }
                TemplatePart::Positional(_) => return None,
            }
        }
        Some(out)
    }

    fn has_placeholders(&self) -> bool {
        self.parts
            .iter()
            .any(|part| !matches!(part, TemplatePart::Literal(_)))
    }

    fn render_function(&self, args: &[String]) -> Result<String, String> {
        let mut out = String::new();
        let mut max_positional = None;
        for part in &self.parts {
            match part {
                TemplatePart::Literal(literal) => out.push_str(literal),
                TemplatePart::Named(name) if name == "args" => out.push_str(&args.join(", ")),
                TemplatePart::Named(name) => {
                    return Err(format!(
                        "template `{}` contains unsupported placeholder `{{{name}}}`",
                        self.source
                    ));
                }
                TemplatePart::Positional(index) => {
                    let Some(value) = args.get(*index) else {
                        return Err(format!(
                            "function template `{}` requires argument {} but call has {} argument(s)",
                            self.source,
                            index,
                            args.len()
                        ));
                    };
                    max_positional =
                        Some(max_positional.map_or(*index, |max: usize| max.max(*index)));
                    out.push_str(value);
                }
            }
        }
        if let Some(max_index) = max_positional {
            let expected = max_index + 1;
            if args.len() > expected {
                return Err(format!(
                    "function template `{}` expects {} argument(s) but call has {} argument(s)",
                    self.source,
                    expected,
                    args.len()
                ));
            }
        }
        Ok(out)
    }
}

/// Manifest syntax mapping used by [`ManifestLowering`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxMapping {
    pub lowering: LoweringKind,
    pub adapter: Option<BuiltinAdapter>,
    pub raw_prefix: String,
    pub assignment_template: Template,
    pub constant_template: Template,
    pub call_template: Template,
    pub equation_operator: String,
    pub add_operator: String,
    pub subtract_operator: String,
    pub multiply_operator: String,
    pub divide_operator: String,
    pub exact_divide_operator: String,
    pub power_operator: String,
    pub cross_template: Template,
    pub factorial_template: Template,
    pub physical_constant_template: Template,
    pub derivative_template: Option<Template>,
    pub integral_indefinite_template: Option<Template>,
    pub integral_definite_template: Option<Template>,
    pub limit_template: Option<Template>,
    pub sum_template: Option<Template>,
    pub product_template: Option<Template>,
    pub taylor_template: Option<Template>,
    pub nint_template: Option<Template>,
    pub find_root_template: Option<Template>,
    pub nsolve_template: Option<Template>,
    pub plot_template: Option<Template>,
    pub vector_template: Option<Template>,
    pub matrix_template: Option<Template>,
    pub matrix_column_template: Option<Template>,
    pub matrix_row_template: Option<Template>,
    pub matrix_row_separator: String,
    pub matrix_cell_separator: String,
    pub equation_list_template: Option<Template>,
    pub quantity_template: Option<Template>,
    pub unit_quantity_template: Option<Template>,
    pub conversion_template: Option<Template>,
    pub conversion_base_template: Option<Template>,
    pub prime_template: Option<Template>,
    pub ode_template: Option<Template>,
    pub pde_template: Option<Template>,
    pub transform_template: Option<Template>,
    pub constants: BTreeMap<String, String>,
    pub functions: BTreeMap<String, Template>,
    pub units: BTreeMap<String, String>,
    pub unit_aliases: BTreeMap<String, String>,
    pub unit_prefixes: BTreeMap<String, String>,
}

/// One fully validated backend manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendManifest {
    pub schema_version: u32,
    pub backend: BackendMetadata,
    pub discovery: DiscoveryConfig,
    pub worker: WorkerConfig,
    pub capabilities: ManifestCapabilities,
    pub catalog: Option<CatalogConfig>,
    pub syntax: SyntaxMapping,
}

impl BackendManifest {
    pub fn backend_id(&self) -> Option<BackendId> {
        BackendId::from_stable_id(&self.backend.id)
    }

    /// Runtime descriptor built from this manifest's id, display name, and
    /// capability table.
    pub fn descriptor(&self) -> Option<BackendDescriptor> {
        BackendId::descriptor_from_manifest(self)
    }

    /// Check metadata, capability table, and cancellation strategy against a
    /// runtime descriptor.
    pub fn descriptor_matches(&self, descriptor: &BackendDescriptor) -> bool {
        self.backend_id() == Some(descriptor.id)
            && self.backend.display_name == descriptor.display_name
            && self.capabilities.matches(&descriptor.capabilities)
    }
}

/// Compile-time embedded worker script source for built-in manifest paths.
///
/// Built-in manifests reference embedded files from `src/cas/worker/` and the
/// Sage worker chunks under `src/sage/worker/` in runtime order. Loading a
/// manifest never reads or executes these files; this map is the canonical
/// compile-time lookup used by runtime launchers.
pub fn builtin_worker_script(path: &str) -> Option<&'static str> {
    match path {
        "src/cas/worker/julia_worker.py" => Some(include_str!("worker/julia_worker.py")),
        "src/cas/worker/maxima_worker.py" => Some(include_str!("worker/maxima_worker.py")),
        "src/cas/worker/octave_worker.py" => Some(include_str!("worker/octave_worker.py")),
        "src/cas/worker/pari_gp_worker.py" => Some(include_str!("worker/pari_gp_worker.py")),
        "src/cas/worker/qalculate_worker.py" => Some(include_str!("worker/qalculate_worker.py")),
        "src/cas/worker/sympy_worker.py" => Some(include_str!("worker/sympy_worker.py")),
        "src/sage/worker/00_prelude.py" => Some(include_str!("../sage/worker/00_prelude.py")),
        "src/sage/worker/10_names.py" => Some(include_str!("../sage/worker/10_names.py")),
        "src/sage/worker/20_validation.py" => Some(include_str!("../sage/worker/20_validation.py")),
        "src/sage/worker/25_distributions.py" => {
            Some(include_str!("../sage/worker/25_distributions.py"))
        }
        "src/sage/worker/27_statistics.py" => Some(include_str!("../sage/worker/27_statistics.py")),
        "src/sage/worker/28_constants.py" => Some(include_str!("../sage/worker/28_constants.py")),
        "src/sage/worker/29_units_catalog.py" => {
            Some(include_str!("../sage/worker/29_units_catalog.py"))
        }
        "src/sage/worker/29_units_engine.py" => {
            Some(include_str!("../sage/worker/29_units_engine.py"))
        }
        "src/sage/worker/29_units_format.py" => {
            Some(include_str!("../sage/worker/29_units_format.py"))
        }
        "src/sage/worker/30_helpers.py" => Some(include_str!("../sage/worker/30_helpers.py")),
        "src/sage/worker/40_special.py" => Some(include_str!("../sage/worker/40_special.py")),
        "src/sage/worker/45_integration_steps.py" => {
            Some(include_str!("../sage/worker/45_integration_steps.py"))
        }
        "src/sage/worker/50_eval.py" => Some(include_str!("../sage/worker/50_eval.py")),
        "src/sage/worker/60_main.py" => Some(include_str!("../sage/worker/60_main.py")),
        _ => None,
    }
}

/// Load and validate the canonical built-in manifests.
pub fn builtin_manifests() -> Result<Vec<BackendManifest>, Vec<ManifestError>> {
    let sage = load_manifest(SAGE_MANIFEST_TOML)?;
    let sympy = load_manifest(SYMPY_MANIFEST_TOML)?;
    let maxima = load_manifest(MAXIMA_MANIFEST_TOML)?;
    let qalculate = load_manifest(QALCULATE_MANIFEST_TOML)?;
    let pari_gp = load_manifest(PARI_GP_MANIFEST_TOML)?;
    let octave = load_manifest(OCTAVE_MANIFEST_TOML)?;
    let julia = load_manifest(JULIA_MANIFEST_TOML)?;
    Ok(vec![sage, sympy, maxima, qalculate, pari_gp, octave, julia])
}

/// Parse and validate a manifest from TOML source.
pub fn load_manifest(source: &str) -> Result<BackendManifest, Vec<ManifestError>> {
    let document = match Document::parse(source) {
        Ok(document) => document,
        Err(err) => {
            let (line, column) = err
                .span()
                .map(|span| line_column(source, span.start))
                .map(|(line, column)| (Some(line), Some(column)))
                .unwrap_or((None, None));
            return Err(vec![ManifestError {
                path: String::new(),
                line,
                column,
                message: format!("malformed TOML: {}", err.message()),
            }]);
        }
    };

    let mut validator = Validator::new(source);
    let root = document.as_table();
    validator.reject_unknown_keys(root, "", ROOT_KEYS);
    let schema_version = validator.schema_version(root);
    let backend = validator.parse_backend(root);
    let discovery = validator.parse_discovery(root);
    let worker = validator.parse_worker(root);
    let capabilities = validator.parse_capabilities(root);
    let catalog = validator.parse_catalog(root);
    let syntax = validator.parse_syntax(root);
    validator.validate_lowering_reference(backend.as_ref(), syntax.as_ref());
    validator.validate_oneshot_consistency(
        root,
        worker.as_ref(),
        capabilities.as_ref(),
        catalog.as_ref(),
    );
    validator.validate_override_contract(root, backend.as_ref(), discovery.as_ref());
    validator.validate_direct_worker_consistency(discovery.as_ref(), worker.as_ref(), root);

    if validator.errors.is_empty() {
        if let (
            Some(schema_version),
            Some(backend),
            Some(discovery),
            Some(worker),
            Some(capabilities),
            Some(syntax),
        ) = (
            schema_version,
            backend,
            discovery,
            worker,
            capabilities,
            syntax,
        ) {
            return Ok(BackendManifest {
                schema_version,
                backend,
                discovery,
                worker,
                capabilities,
                catalog,
                syntax,
            });
        }
    }
    Err(validator.errors)
}

/// Load and validate one manifest file.
pub fn load_manifest_file(path: &Path) -> Result<BackendManifest, ManifestFileError> {
    let source = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(err) => {
            return Err(ManifestFileError {
                file: path.to_path_buf(),
                errors: vec![ManifestError {
                    path: String::new(),
                    line: None,
                    column: None,
                    message: format!("failed to read manifest file: {err}"),
                }],
            })
        }
    };
    let mut manifest = match load_manifest(&source) {
        Ok(manifest) => manifest,
        Err(errors) => {
            return Err(ManifestFileError {
                file: path.to_path_buf(),
                errors,
            })
        }
    };
    if let Some(catalog) = manifest.catalog.as_mut() {
        if catalog.kind == CatalogKind::External {
            let manifest_dir = path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."));
            let relative = catalog.path.clone().unwrap_or_default();
            match load_external_catalog_file(manifest_dir, &relative) {
                Ok(constants) => catalog.constants = constants,
                Err(errors) => {
                    return Err(ManifestFileError {
                        file: path.to_path_buf(),
                        errors,
                    })
                }
            }
        }
    }
    Ok(manifest)
}

/// Load and validate an external constants metadata file (`JSON` or `TOML`)
/// confined to the manifest directory. Pure: never executes scripts or
/// processes and never touches the network.
pub fn load_external_catalog_file(
    manifest_dir: &Path,
    relative: &str,
) -> Result<Vec<CatalogConstant>, Vec<ManifestError>> {
    let fail = |message: String| ManifestError {
        path: "catalog.path".to_string(),
        line: None,
        column: None,
        message,
    };
    if let Err(message) = validate_external_catalog_path(relative) {
        return Err(vec![fail(message)]);
    }
    let base = std::fs::canonicalize(manifest_dir).map_err(|err| {
        vec![fail(format!(
            "external catalog `{relative}`: manifest directory `{}` cannot be resolved: {err}",
            manifest_dir.display()
        ))]
    })?;
    let candidate = base.join(relative);
    let resolved = std::fs::canonicalize(&candidate).map_err(|err| {
        vec![fail(format!(
            "external catalog `{relative}` cannot be resolved from the manifest directory: {err}"
        ))]
    })?;
    if !resolved.starts_with(&base) {
        return Err(vec![fail(format!(
            "external catalog `{relative}` escapes the manifest directory"
        ))]);
    }
    let metadata = std::fs::metadata(&resolved).map_err(|err| {
        vec![fail(format!(
            "external catalog `{relative}` cannot be inspected: {err}"
        ))]
    })?;
    if !metadata.is_file() {
        return Err(vec![fail(format!(
            "external catalog `{relative}` is not a regular file"
        ))]);
    }
    if metadata.len() > MAX_EXTERNAL_CATALOG_BYTES {
        return Err(vec![fail(format!(
            "external catalog `{relative}` is {} bytes; maximum is {MAX_EXTERNAL_CATALOG_BYTES} bytes",
            metadata.len()
        ))]);
    }
    let source = std::fs::read_to_string(&resolved).map_err(|err| {
        vec![fail(format!(
            "external catalog `{relative}` cannot be read: {err}"
        ))]
    })?;
    if source.len() as u64 > MAX_EXTERNAL_CATALOG_BYTES {
        return Err(vec![fail(format!(
            "external catalog `{relative}` is {} bytes; maximum is {MAX_EXTERNAL_CATALOG_BYTES} bytes",
            source.len()
        ))]);
    }
    match resolved.extension().and_then(|ext| ext.to_str()) {
        Some("toml") => {
            let mut validator = Validator::new(&source);
            let document = match Document::parse(&source) {
                Ok(document) => document,
                Err(err) => {
                    let (line, column) = err
                        .span()
                        .map(|span| line_column(&source, span.start))
                        .map(|(line, column)| (Some(line), Some(column)))
                        .unwrap_or((None, None));
                    return Err(vec![ManifestError {
                        path: "catalog.path".to_string(),
                        line,
                        column,
                        message: format!(
                            "external catalog `{relative}` has malformed TOML: {}",
                            err.message()
                        ),
                    }]);
                }
            };
            let root = document.as_table();
            validator.reject_unknown_keys(root, "", &["constants"]);
            let constants = validator.parse_catalog_constants_at(
                root,
                "constants",
                "missing required key `constants`",
                "an external catalog requires at least one constant entry",
                Some(MAX_EXTERNAL_CATALOG_ENTRIES),
            );
            if !validator.errors.is_empty() {
                return Err(validator
                    .errors
                    .into_iter()
                    .map(|error| ManifestError {
                        path: "catalog.path".to_string(),
                        line: error.line,
                        column: error.column,
                        message: format!(
                            "external catalog `{relative}`: {}: {}",
                            error.path, error.message
                        ),
                    })
                    .collect());
            }
            Ok(constants.unwrap_or_default())
        }
        Some("json") => parse_external_catalog_json(&source, relative),
        _ => Err(vec![fail("invalid external catalog path".to_string())]),
    }
}

fn parse_external_catalog_json(
    source: &str,
    relative: &str,
) -> Result<Vec<CatalogConstant>, Vec<ManifestError>> {
    let value: serde_json::Value = serde_json::from_str(source).map_err(|err| {
        vec![ManifestError {
            path: "catalog.path".to_string(),
            line: Some(err.line()),
            column: Some(err.column()),
            message: format!("external catalog `{relative}` has malformed JSON: {err}"),
        }]
    })?;
    let mut errors: Vec<ManifestError> = Vec::new();
    let push_error = |errors: &mut Vec<ManifestError>, detail: String| {
        errors.push(ManifestError {
            path: "catalog.path".to_string(),
            line: None,
            column: None,
            message: format!("external catalog `{relative}`: {detail}"),
        });
    };
    let Some(root) = value.as_object() else {
        push_error(
            &mut errors,
            "expected a JSON object with a `constants` array".to_string(),
        );
        return Err(errors);
    };
    let mut keys: Vec<&String> = root.keys().collect();
    keys.sort();
    for key in keys {
        if key != "constants" {
            push_error(&mut errors, format!("unknown key `{key}`"));
        }
    }
    let Some(entries) = root.get("constants").and_then(|value| value.as_array()) else {
        push_error(
            &mut errors,
            "missing required array `constants`".to_string(),
        );
        return Err(errors);
    };
    if entries.is_empty() {
        push_error(
            &mut errors,
            "an external catalog requires at least one constant entry".to_string(),
        );
        return Err(errors);
    }
    if entries.len() > MAX_EXTERNAL_CATALOG_ENTRIES {
        push_error(
            &mut errors,
            format!(
                "catalog declares {} constants; maximum is {MAX_EXTERNAL_CATALOG_ENTRIES}",
                entries.len()
            ),
        );
        return Err(errors);
    }
    let mut constants = Vec::with_capacity(entries.len());
    let mut seen_slugs = BTreeSet::new();
    for (index, entry) in entries.iter().enumerate() {
        let entry_path = format!("constants[{index}]");
        let Some(object) = entry.as_object() else {
            push_error(&mut errors, format!("{entry_path}: expected an object"));
            continue;
        };
        let mut entry_keys: Vec<&String> = object.keys().collect();
        entry_keys.sort();
        for key in entry_keys {
            if !CATALOG_CONSTANT_KEYS.contains(&key.as_str()) {
                push_error(
                    &mut errors,
                    format!("{entry_path}.{key}: unknown key `{key}`"),
                );
            }
        }
        let slug = json_required_string(
            object,
            "slug",
            &entry_path,
            validate_catalog_slug,
            &mut errors,
            &push_error,
        );
        let token = json_required_string(
            object,
            "token",
            &entry_path,
            |value| validate_non_empty_text(value, "token"),
            &mut errors,
            &push_error,
        );
        let title = json_required_string(
            object,
            "title",
            &entry_path,
            |value| validate_non_empty_text(value, "title"),
            &mut errors,
            &push_error,
        );
        let description = json_required_string(
            object,
            "description",
            &entry_path,
            |value| validate_non_empty_text(value, "description"),
            &mut errors,
            &push_error,
        );
        let value = json_required_string(
            object,
            "value",
            &entry_path,
            |value| validate_non_empty_text(value, "value"),
            &mut errors,
            &push_error,
        );
        let units = json_optional_string(
            object,
            "units",
            &entry_path,
            |value| validate_non_empty_text(value, "units"),
            &mut errors,
            &push_error,
        );
        let physical = match object.get("physical") {
            None => false,
            Some(serde_json::Value::Bool(value)) => *value,
            Some(_) => {
                push_error(
                    &mut errors,
                    format!("{entry_path}.physical: expected `physical` to be a boolean"),
                );
                false
            }
        };
        let category = json_optional_string(
            object,
            "category",
            &entry_path,
            validate_catalog_category,
            &mut errors,
            &push_error,
        );
        if let Some(category) = category.as_deref() {
            if physical != (category == "physical") {
                push_error(
                    &mut errors,
                    format!(
                        "{entry_path}.category: catalog constant category must agree with `physical`"
                    ),
                );
            }
        }
        let aliases = match object.get("aliases") {
            None => {
                push_error(
                    &mut errors,
                    format!("{entry_path}.aliases: missing required key `aliases`"),
                );
                None
            }
            Some(serde_json::Value::Array(items)) => {
                let mut aliases = Vec::with_capacity(items.len());
                let mut valid = true;
                for (alias_index, item) in items.iter().enumerate() {
                    match item {
                        serde_json::Value::String(text)
                            if !text.chars().any(|ch| ch == '\0' || ch.is_control()) =>
                        {
                            aliases.push(text.clone());
                        }
                        serde_json::Value::String(_) => {
                            push_error(
                                &mut errors,
                                format!(
                                    "{entry_path}.aliases[{alias_index}]: string must not contain control characters"
                                ),
                            );
                            valid = false;
                        }
                        _ => {
                            push_error(
                                &mut errors,
                                format!("{entry_path}.aliases[{alias_index}]: expected a string"),
                            );
                            valid = false;
                        }
                    }
                }
                valid.then_some(aliases)
            }
            Some(_) => {
                push_error(
                    &mut errors,
                    format!("{entry_path}.aliases: expected `aliases` to be an array of strings"),
                );
                None
            }
        };
        let latex = json_optional_string(
            object,
            "latex",
            &entry_path,
            |value| validate_non_empty_text(value, "latex"),
            &mut errors,
            &push_error,
        );
        let provenance = json_optional_string(
            object,
            "provenance",
            &entry_path,
            |value| validate_non_empty_text(value, "provenance"),
            &mut errors,
            &push_error,
        );
        if let Some(slug) = &slug {
            if !seen_slugs.insert(slug.clone()) {
                push_error(
                    &mut errors,
                    format!("{entry_path}.slug: duplicate catalog constant slug `{slug}`"),
                );
            }
        }
        if let (
            Some(slug),
            Some(token),
            Some(title),
            Some(description),
            Some(value),
            Some(aliases),
        ) = (slug, token, title, description, value, aliases)
        {
            constants.push(CatalogConstant {
                slug,
                token,
                title,
                description,
                value,
                units,
                physical,
                category,
                aliases,
                latex,
                provenance,
            });
        }
    }
    if errors.is_empty() {
        Ok(constants)
    } else {
        Err(errors)
    }
}

fn json_required_string(
    object: &serde_json::Map<String, serde_json::Value>,
    key: &str,
    entry_path: &str,
    validate: impl FnOnce(&str) -> Result<(), String>,
    errors: &mut Vec<ManifestError>,
    push_error: &impl Fn(&mut Vec<ManifestError>, String),
) -> Option<String> {
    match object.get(key) {
        None => {
            push_error(
                errors,
                format!("{entry_path}.{key}: missing required key `{key}`"),
            );
            None
        }
        Some(serde_json::Value::String(text)) => match validate(text) {
            Ok(()) => Some(text.clone()),
            Err(message) => {
                push_error(errors, format!("{entry_path}.{key}: {message}"));
                None
            }
        },
        Some(_) => {
            push_error(
                errors,
                format!("{entry_path}.{key}: expected `{key}` to be a string"),
            );
            None
        }
    }
}

fn json_optional_string(
    object: &serde_json::Map<String, serde_json::Value>,
    key: &str,
    entry_path: &str,
    validate: impl FnOnce(&str) -> Result<(), String>,
    errors: &mut Vec<ManifestError>,
    push_error: &impl Fn(&mut Vec<ManifestError>, String),
) -> Option<String> {
    match object.get(key) {
        None => None,
        Some(serde_json::Value::String(text)) => match validate(text) {
            Ok(()) => Some(text.clone()),
            Err(message) => {
                push_error(errors, format!("{entry_path}.{key}: {message}"));
                None
            }
        },
        Some(_) => {
            push_error(
                errors,
                format!("{entry_path}.{key}: expected `{key}` to be a string"),
            );
            None
        }
    }
}

/// Discover and load `.toml` manifests from `dir` in sorted path order.
///
/// Non-`.toml` entries and directories are ignored. Every invalid file is
/// reported in `errors`; valid files are still returned in `manifests`.
/// Duplicate backend ids keep the first sorted file and report later files.
pub fn load_manifests_from_dir(dir: &Path) -> ManifestDirectoryLoad {
    let mut result = ManifestDirectoryLoad::default();
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) => {
            result.errors.push(ManifestFileError {
                file: dir.to_path_buf(),
                errors: vec![ManifestError {
                    path: String::new(),
                    line: None,
                    column: None,
                    message: format!("failed to read manifest directory: {err}"),
                }],
            });
            return result;
        }
    };

    let mut paths = Vec::new();
    for entry in entries {
        match entry {
            Ok(entry) => {
                let path = entry.path();
                if path.extension().and_then(|ext| ext.to_str()) == Some("toml") && path.is_file() {
                    paths.push(path);
                }
            }
            Err(err) => result.errors.push(ManifestFileError {
                file: dir.to_path_buf(),
                errors: vec![ManifestError {
                    path: String::new(),
                    line: None,
                    column: None,
                    message: format!("failed to read manifest directory entry: {err}"),
                }],
            }),
        }
    }
    paths.sort();

    let mut loaded = Vec::new();
    for path in paths {
        match load_manifest_file(&path) {
            Ok(manifest) => loaded.push(LoadedManifest {
                file: path,
                manifest,
            }),
            Err(error) => result.errors.push(error),
        }
    }

    let mut seen: BTreeMap<String, PathBuf> = BTreeMap::new();
    for item in loaded {
        let id = item.manifest.backend.id.clone();
        if let Some(first) = seen.get(&id) {
            result.errors.push(ManifestFileError {
                file: item.file,
                errors: vec![ManifestError {
                    path: "backend.id".to_string(),
                    line: None,
                    column: None,
                    message: format!(
                        "duplicate backend id `{id}` (already defined in {})",
                        first.display()
                    ),
                }],
            });
        } else {
            seen.insert(id, item.file.clone());
            result.manifests.push(item);
        }
    }

    result.errors.sort_by(|a, b| a.file.cmp(&b.file));
    result
}

/// Pure manifest-backed lowering adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestLowering {
    manifest: BackendManifest,
}

impl ManifestLowering {
    pub fn new(manifest: BackendManifest) -> Self {
        Self { manifest }
    }

    pub fn manifest(&self) -> &BackendManifest {
        &self.manifest
    }

    pub fn backend_id(&self) -> Option<BackendId> {
        self.manifest.backend_id()
    }

    fn call_feature_family(&self, name: &str) -> Option<Vec<BackendFeature>> {
        match self.manifest.backend_id() {
            Some(backend) => {
                let capabilities = self.manifest.capabilities.to_backend_capabilities(backend);
                call_feature_family_for_capabilities(name, &capabilities)
            }
            None => call_feature_family(name, None),
        }
    }

    /// Lower one friendly input string using this manifest's syntax mapping.
    pub fn lower(&self, input: &str) -> Result<LoweredCalculation, Vec<Diagnostic>> {
        let trimmed = input.trim();
        let prefix = &self.manifest.syntax.raw_prefix;
        if trimmed.starts_with(prefix) {
            let span = Span::new(0, trimmed.len());
            self.require_feature(
                BackendFeature::RawCode,
                span,
                &format!("raw prefix `{prefix}`"),
            )
            .map_err(|diagnostic| vec![diagnostic])?;
            let code = trimmed[prefix.len()..].trim();
            if code.is_empty() {
                return Err(vec![Diagnostic {
                    span,
                    message: format!(
                        "Enter {} code after `{prefix}`",
                        self.manifest.backend.display_name
                    ),
                    hint: None,
                }]);
            }
            return Ok(LoweredCalculation {
                input: trimmed.to_string(),
                latex: None,
                display: code.to_string(),
                code: code.to_string(),
                kind: CalculationKind::RawSage,
            });
        }

        let (calculation, latex, trimmed_input) = parse_and_preview(input)?;
        self.lower_calculation(&calculation, trimmed_input, latex)
            .map_err(|diagnostic| vec![diagnostic])
    }

    fn lower_calculation(
        &self,
        calculation: &Calculation,
        input: String,
        latex: Option<String>,
    ) -> Result<LoweredCalculation, Diagnostic> {
        match calculation {
            Calculation::Expression(expr) => {
                self.require_any_feature(
                    &[
                        BackendFeature::SymbolicEvaluation,
                        BackendFeature::NumericEvaluation,
                    ],
                    expr.span(),
                    "expressions",
                )?;
                let code = self.lower_expr(expr)?;
                let kind = if matches!(expr, Expr::Plot { .. }) {
                    CalculationKind::Plot
                } else {
                    CalculationKind::Expression
                };
                Ok(LoweredCalculation {
                    input,
                    latex,
                    display: code.clone(),
                    code,
                    kind,
                })
            }
            Calculation::Assignment { name, value, span } => {
                self.require_any_feature(
                    &[
                        BackendFeature::SymbolicEvaluation,
                        BackendFeature::NumericEvaluation,
                    ],
                    *span,
                    "assignments",
                )?;
                self.require_feature(
                    BackendFeature::SessionAssignments,
                    *span,
                    "assignments",
                )?;
                let code = self.lower_expr(value)?;
                let display = self.render_named_template(
                    &self.manifest.syntax.assignment_template,
                    &[("name", name), ("value", &code)],
                    value.span(),
                    "assignment",
                )?;
                Ok(LoweredCalculation {
                    input,
                    latex,
                    display,
                    code,
                    kind: CalculationKind::Assignment { name: name.clone() },
                })
            }
            Calculation::ConstantDeclaration { name, span } => {
                self.require_feature(
                    BackendFeature::SymbolicEvaluation,
                    *span,
                    "constant declarations",
                )?;
                self.require_feature(
                    BackendFeature::SessionAssignments,
                    *span,
                    "constant declarations",
                )?;
                let code = self.render_named_template(
                    &self.manifest.syntax.constant_template,
                    &[("name", name)],
                    *span,
                    "constant declaration",
                )?;
                let display = self.render_named_template(
                    &self.manifest.syntax.assignment_template,
                    &[("name", name), ("value", &code)],
                    *span,
                    "constant declaration",
                )?;
                Ok(LoweredCalculation {
                    input,
                    latex,
                    display,
                    code,
                    kind: CalculationKind::Constant { name: name.clone() },
                })
            }
            Calculation::RawSage { span, .. } => Err(Diagnostic {
                span: *span,
                message: format!(
                    "unsupported by {} backend: raw input must start with the configured manifest raw_prefix `{}`; select SageMath in Settings for raw code.",
                    self.manifest.backend.display_name,
                    self.manifest.syntax.raw_prefix
                ),
                hint: Some(format!(
                    "prefix raw input with `{}` or select SageMath in Settings for raw code",
                    self.manifest.syntax.raw_prefix
                )),
            }),
        }
    }

    fn lower_expr(&self, expr: &Expr) -> Result<String, Diagnostic> {
        let syntax = &self.manifest.syntax;
        match expr {
            Expr::Number { value, span } => {
                if value.contains(['.', 'e', 'E']) {
                    self.require_feature(
                        BackendFeature::NumericEvaluation,
                        *span,
                        "numeric literals",
                    )?;
                } else {
                    self.require_any_feature(
                        &[
                            BackendFeature::ExactRationals,
                            BackendFeature::NumericEvaluation,
                        ],
                        *span,
                        "numeric literals",
                    )?;
                }
                Ok(normalize_number_literal(value))
            }
            Expr::Ident { name, span } => {
                if is_imaginary_unit_name(name) {
                    self.require_feature(
                        BackendFeature::Complex,
                        *span,
                        &format!("constant `{name}`"),
                    )?;
                }
                Ok(syntax
                    .constants
                    .get(name)
                    .cloned()
                    .unwrap_or_else(|| name.clone()))
            }
            Expr::PhysicalConstant { name, span } => {
                self.require_feature(
                    BackendFeature::PhysicalConstants,
                    *span,
                    "physical constants",
                )?;
                self.require_feature(
                    BackendFeature::NumericEvaluation,
                    *span,
                    "physical constants",
                )?;
                self.render_named_template(
                    &syntax.physical_constant_template,
                    &[("name", name)],
                    *span,
                    "physical constant",
                )
            }
            Expr::Unary { op, expr, .. } => {
                let inner = self.maybe_paren(expr, PREC_UNARY)?;
                match op {
                    UnaryOp::Neg => Ok(format!("-{inner}")),
                    UnaryOp::Pos => Ok(format!("+{inner}")),
                }
            }
            Expr::Binary { op, lhs, rhs, span } => self.binary_to_code(*op, lhs, rhs, *span),
            Expr::Call { name, args, span } => self.call_to_code(name, args, *span),
            Expr::Factorial { expr, span } => {
                self.require_feature(BackendFeature::Combinatorics, *span, "factorials")?;
                let inner = self.lower_expr(expr)?;
                self.render_named_template(
                    &syntax.factorial_template,
                    &[("expr", &inner)],
                    *span,
                    "factorial",
                )
            }
            Expr::Equation { lhs, rhs, span } => {
                self.require_feature(BackendFeature::Solve, *span, "equations")?;
                Ok(format!(
                    "{}{}{}",
                    self.lower_expr(lhs)?,
                    syntax.equation_operator,
                    self.lower_expr(rhs)?
                ))
            }
            Expr::Integral {
                integrand,
                var,
                lower,
                upper,
                span,
            } => {
                self.require_feature(BackendFeature::Calculus, *span, "integrals")?;
                let expr_code = self.lower_expr(integrand)?;
                match (lower.as_deref(), upper.as_deref()) {
                    (Some(lower), Some(upper)) => {
                        let lower_code = self.lower_expr(lower)?;
                        let upper_code = self.lower_expr(upper)?;
                        self.render_optional_named(
                            &syntax.integral_definite_template,
                            &[
                                ("expr", &expr_code),
                                ("var", var),
                                ("lower", &lower_code),
                                ("upper", &upper_code),
                            ],
                            *span,
                            "definite integrals",
                        )
                    }
                    (None, None) => self.render_optional_named(
                        &syntax.integral_indefinite_template,
                        &[("expr", &expr_code), ("var", var)],
                        *span,
                        "indefinite integrals",
                    ),
                    _ => Err(Diagnostic {
                        span: *span,
                        message: format!(
                            "unsupported by {} backend: integrals must have both bounds or neither",
                            self.manifest.backend.display_name
                        ),
                        hint: Some(
                            "write an indefinite integral or both lower and upper bounds"
                                .to_string(),
                        ),
                    }),
                }
            }
            Expr::Derivative { var, expr, span } => {
                self.require_feature(BackendFeature::Calculus, *span, "derivatives")?;
                let expr_code = self.lower_expr(expr)?;
                self.render_optional_named(
                    &syntax.derivative_template,
                    &[("expr", &expr_code), ("var", var)],
                    *span,
                    "derivatives",
                )
            }
            Expr::Limit {
                var,
                target,
                expr,
                span,
            } => {
                self.require_feature(BackendFeature::Calculus, *span, "limits")?;
                let expr_code = self.lower_expr(expr)?;
                let target_code = self.lower_expr(target)?;
                self.render_optional_named(
                    &syntax.limit_template,
                    &[("expr", &expr_code), ("var", var), ("target", &target_code)],
                    *span,
                    "limits",
                )
            }
            Expr::SumProduct {
                kind,
                expr,
                var,
                lower,
                upper,
                span,
            } => {
                self.require_feature(BackendFeature::Calculus, *span, "sums and products")?;
                let expr_code = self.lower_expr(expr)?;
                let lower_code = self.lower_expr(lower)?;
                let upper_code = self.lower_expr(upper)?;
                let (template, construct) = match kind {
                    SumKind::Sum => (&syntax.sum_template, "sums"),
                    SumKind::Product => (&syntax.product_template, "products"),
                };
                self.render_optional_named(
                    template,
                    &[
                        ("expr", &expr_code),
                        ("var", var),
                        ("lower", &lower_code),
                        ("upper", &upper_code),
                    ],
                    *span,
                    construct,
                )
            }
            Expr::Plot {
                expr,
                var,
                lower,
                upper,
                span,
            } => {
                self.require_feature(BackendFeature::Plots, *span, "plots")?;
                let expr_code = self.lower_expr(expr)?;
                let lower_code = match lower.as_deref() {
                    Some(lower) => self.lower_expr(lower)?,
                    None => "-5".to_string(),
                };
                let upper_code = match upper.as_deref() {
                    Some(upper) => self.lower_expr(upper)?,
                    None => "5".to_string(),
                };
                self.render_optional_named(
                    &syntax.plot_template,
                    &[
                        ("expr", &expr_code),
                        ("var", var),
                        ("lower", &lower_code),
                        ("upper", &upper_code),
                    ],
                    *span,
                    "plots",
                )
            }
            Expr::Taylor {
                expr,
                var,
                point,
                order,
                span,
            } => {
                self.require_feature(BackendFeature::Calculus, *span, "Taylor expansions")?;
                let Some(var) = var else {
                    return Err(Diagnostic {
                        span: *span,
                        message: format!(
                            "unsupported by {} backend: Taylor expansions need an explicit expansion variable",
                            self.manifest.backend.display_name
                        ),
                        hint: Some("write `taylor(expr, x=a)` with a named variable".to_string()),
                    });
                };
                let expr_code = self.lower_expr(expr)?;
                let point_code = match point.as_deref() {
                    Some(point) => self.lower_expr(point)?,
                    None => "0".to_string(),
                };
                let order_code = order.unwrap_or(3).to_string();
                self.render_optional_named(
                    &syntax.taylor_template,
                    &[
                        ("expr", &expr_code),
                        ("var", var),
                        ("point", &point_code),
                        ("order", &order_code),
                    ],
                    *span,
                    "Taylor expansions",
                )
            }
            Expr::NInt {
                expr,
                var,
                lower,
                upper,
                span,
            } => {
                self.require_feature(BackendFeature::Calculus, *span, "numeric integrals")?;
                self.require_feature(
                    BackendFeature::NumericEvaluation,
                    *span,
                    "numeric integrals",
                )?;
                let expr_code = self.lower_expr(expr)?;
                let lower_code = self.lower_expr(lower)?;
                let upper_code = self.lower_expr(upper)?;
                self.render_optional_named(
                    &syntax.nint_template,
                    &[
                        ("expr", &expr_code),
                        ("var", var),
                        ("lower", &lower_code),
                        ("upper", &upper_code),
                    ],
                    *span,
                    "numeric integrals",
                )
            }
            Expr::FindRoot {
                expr,
                var,
                lower,
                upper,
                span,
            } => {
                self.require_feature(BackendFeature::Solve, *span, "find_root")?;
                self.require_feature(BackendFeature::NumericEvaluation, *span, "find_root")?;
                let expr_code = self.lower_expr(expr)?;
                let lower_code = self.lower_expr(lower)?;
                let upper_code = self.lower_expr(upper)?;
                self.render_optional_named(
                    &syntax.find_root_template,
                    &[
                        ("expr", &expr_code),
                        ("var", var),
                        ("lower", &lower_code),
                        ("upper", &upper_code),
                    ],
                    *span,
                    "find_root",
                )
            }
            Expr::NSolve {
                equation,
                var,
                guess,
                span,
            } => {
                if let Some(features) = self.call_feature_family("nsolve") {
                    for feature in features {
                        self.require_feature(feature, *span, "nsolve")?;
                    }
                } else {
                    self.require_feature(BackendFeature::Solve, *span, "nsolve")?;
                    self.require_feature(BackendFeature::NumericEvaluation, *span, "nsolve")?;
                }
                let expr_code = self.lower_expr(equation)?;
                let guess_code = self.lower_expr(guess)?;
                self.render_optional_named(
                    &syntax.nsolve_template,
                    &[("expr", &expr_code), ("var", var), ("guess", &guess_code)],
                    *span,
                    "nsolve",
                )
            }
            Expr::Vector { items, span } => {
                self.require_feature(BackendFeature::Vectors, *span, "vectors")?;
                let mut rendered = Vec::with_capacity(items.len());
                for item in items {
                    rendered.push(self.lower_expr(item)?);
                }
                let args = rendered.join(", ");
                self.render_optional_named(
                    &syntax.vector_template,
                    &[("args", &args)],
                    *span,
                    "vectors",
                )
            }
            Expr::Matrix { rows, span } => {
                self.require_feature(BackendFeature::Matrices, *span, "matrices")?;
                let single_column = !rows.is_empty() && rows.iter().all(|row| row.len() == 1);
                let mut rendered_rows = Vec::with_capacity(rows.len());
                for row in rows {
                    let mut cells = Vec::with_capacity(row.len());
                    for cell in row {
                        cells.push(self.lower_expr(cell)?);
                    }
                    let joined_cells = cells.join(&syntax.matrix_cell_separator);
                    let rendered_row = match &syntax.matrix_row_template {
                        Some(template) => self.render_named_template(
                            template,
                            &[("cells", &joined_cells)],
                            *span,
                            "matrix row",
                        )?,
                        None => format!("[{joined_cells}]"),
                    };
                    rendered_rows.push(rendered_row);
                }
                let rows = rendered_rows.join(&syntax.matrix_row_separator);
                let template = if single_column {
                    syntax
                        .matrix_column_template
                        .as_ref()
                        .or(syntax.matrix_template.as_ref())
                } else {
                    syntax.matrix_template.as_ref()
                };
                match template {
                    Some(template) => {
                        self.render_named_template(template, &[("rows", &rows)], *span, "matrices")
                    }
                    None => Err(self.missing_template(*span, "matrices")),
                }
            }
            Expr::EquationList { equations, span } => {
                self.require_feature(BackendFeature::Solve, *span, "equation lists")?;
                let mut rendered = Vec::with_capacity(equations.len());
                for equation in equations {
                    rendered.push(self.lower_expr(equation)?);
                }
                let equations = rendered.join(", ");
                self.render_optional_named(
                    &syntax.equation_list_template,
                    &[("equations", &equations)],
                    *span,
                    "equation lists",
                )
            }
            Expr::Prime {
                name,
                order,
                arg,
                span,
            } => {
                self.require_feature(BackendFeature::Odes, *span, "ODE derivative notation")?;
                let arg_code = match arg.as_deref() {
                    Some(arg) => self.lower_expr(arg)?,
                    None => String::new(),
                };
                let order_code = order.to_string();
                self.render_optional_named(
                    &syntax.prime_template,
                    &[("name", name), ("order", &order_code), ("arg", &arg_code)],
                    *span,
                    "ODE derivative notation",
                )
            }
            Expr::Ode {
                equation,
                dependent,
                independent,
                initial_conditions,
                order,
                span,
            } => {
                self.require_feature(BackendFeature::Odes, *span, "differential equations")?;
                self.require_feature(BackendFeature::Solve, *span, "differential equations")?;
                let Expr::Equation { lhs, rhs, .. } = &**equation else {
                    return Err(Diagnostic {
                        span: *span,
                        message: format!(
                            "unsupported by {} backend: differential equations must be equations",
                            self.manifest.backend.display_name
                        ),
                        hint: None,
                    });
                };
                let lhs_code = self.lower_expr(lhs)?;
                let rhs_code = self.lower_expr(rhs)?;
                let mut conditions = Vec::with_capacity(initial_conditions.len());
                for condition in initial_conditions {
                    let point = self.lower_expr(&condition.point)?;
                    let value = self.lower_expr(&condition.value)?;
                    conditions.push(format!(
                        "[{}, {}, {}]",
                        condition.derivative_order, point, value
                    ));
                }
                let conditions = format!("[{}]", conditions.join(", "));
                let order_code = order.to_string();
                self.render_optional_named(
                    &syntax.ode_template,
                    &[
                        ("lhs", &lhs_code),
                        ("rhs", &rhs_code),
                        ("dependent", dependent),
                        ("independent", independent),
                        ("order", &order_code),
                        ("conditions", &conditions),
                    ],
                    *span,
                    "differential equations",
                )
            }
            Expr::Pde {
                equation,
                dependent,
                independent,
                order,
                span,
            } => {
                self.require_feature(
                    BackendFeature::Pdes,
                    *span,
                    "partial differential equations",
                )?;
                self.require_feature(
                    BackendFeature::Solve,
                    *span,
                    "partial differential equations",
                )?;
                let Expr::Equation { lhs, rhs, .. } = &**equation else {
                    return Err(Diagnostic {
                        span: *span,
                        message: format!(
                            "unsupported by {} backend: partial differential equations must be equations",
                            self.manifest.backend.display_name
                        ),
                        hint: None,
                    });
                };
                let lhs_code = self.lower_expr(lhs)?;
                let rhs_code = self.lower_expr(rhs)?;
                let independent = independent.join(", ");
                let order_code = order.to_string();
                self.render_optional_named(
                    &syntax.pde_template,
                    &[
                        ("lhs", &lhs_code),
                        ("rhs", &rhs_code),
                        ("dependent", dependent),
                        ("independents", &independent),
                        ("order", &order_code),
                    ],
                    *span,
                    "partial differential equations",
                )
            }
            Expr::Transform {
                kind,
                expr,
                source,
                target,
                span,
            } => {
                self.require_feature(BackendFeature::Transforms, *span, "integral transforms")?;
                let expr_code = self.lower_expr(expr)?;
                let kind = kind.command_name();
                self.render_optional_named(
                    &syntax.transform_template,
                    &[
                        ("kind", kind),
                        ("expr", &expr_code),
                        ("source", source),
                        ("target", target),
                    ],
                    *span,
                    "integral transforms",
                )
            }
            Expr::Quantity { value, unit, span } => {
                self.require_feature(
                    BackendFeature::UnitsConversions,
                    *span,
                    "units and quantities",
                )?;
                let value_code = self.lower_expr(value)?;
                let unit_code = self.lower_unit(unit, *span)?;
                self.render_optional_named(
                    &syntax.quantity_template,
                    &[("value", &value_code), ("unit", &unit_code)],
                    *span,
                    "units and quantities",
                )
            }
            Expr::UnitQuantity { unit, span } => {
                self.require_feature(BackendFeature::UnitsConversions, *span, "unit quantities")?;
                let unit_code = self.lower_unit(unit, *span)?;
                self.render_optional_named(
                    &syntax.unit_quantity_template,
                    &[("unit", &unit_code)],
                    *span,
                    "unit quantities",
                )
            }
            Expr::Conversion { expr, target, span } => {
                self.require_feature(BackendFeature::UnitsConversions, *span, "unit conversions")?;
                let expr_code = self.lower_expr(expr)?;
                match target {
                    ConversionTarget::Base => self.render_optional_named(
                        &syntax.conversion_base_template,
                        &[("expr", &expr_code)],
                        *span,
                        "base unit conversions",
                    ),
                    ConversionTarget::Units(unit) => {
                        let unit_code = self.lower_unit(unit, *span)?;
                        self.render_optional_named(
                            &syntax.conversion_template,
                            &[("expr", &expr_code), ("target", &unit_code)],
                            *span,
                            "unit conversions",
                        )
                    }
                }
            }
        }
    }

    fn binary_to_code(
        &self,
        op: BinaryOp,
        lhs: &Expr,
        rhs: &Expr,
        span: Span,
    ) -> Result<String, Diagnostic> {
        let syntax = &self.manifest.syntax;
        match op {
            BinaryOp::Add => Ok(format!(
                "{}{}{}",
                self.maybe_paren(lhs, PREC_ADD)?,
                syntax.add_operator,
                self.maybe_paren(rhs, PREC_ADD)?
            )),
            BinaryOp::Sub => {
                let rhs_rendered = if precedence(rhs) <= PREC_ADD {
                    format!("({})", self.lower_expr(rhs)?)
                } else {
                    self.lower_expr(rhs)?
                };
                Ok(format!(
                    "{}{}{}",
                    self.maybe_paren(lhs, PREC_ADD)?,
                    syntax.subtract_operator,
                    rhs_rendered
                ))
            }
            BinaryOp::Mul | BinaryOp::ImplicitMul => Ok(format!(
                "{}{}{}",
                self.maybe_paren(lhs, PREC_MUL)?,
                syntax.multiply_operator,
                self.maybe_paren(rhs, PREC_MUL)?
            )),
            BinaryOp::Cross => {
                self.require_feature(BackendFeature::Vectors, span, "cross products")?;
                let lhs_code = self.lower_expr(lhs)?;
                let rhs_code = self.lower_expr(rhs)?;
                self.render_named_template(
                    &syntax.cross_template,
                    &[("lhs", &lhs_code), ("rhs", &rhs_code)],
                    lhs.span(),
                    "cross product",
                )
            }
            BinaryOp::Div => {
                self.require_any_feature(
                    &[
                        BackendFeature::ExactRationals,
                        BackendFeature::NumericEvaluation,
                    ],
                    span,
                    "division",
                )?;
                let rhs_rendered = if precedence(rhs) <= PREC_MUL {
                    format!("({})", self.lower_expr(rhs)?)
                } else {
                    self.lower_expr(rhs)?
                };
                let operator = if self
                    .manifest
                    .capabilities
                    .supports(BackendFeature::ExactRationals)
                    && expr_is_statically_exact(lhs)
                    && expr_is_statically_exact(rhs)
                {
                    &syntax.exact_divide_operator
                } else {
                    &syntax.divide_operator
                };
                Ok(format!(
                    "{}{}{}",
                    self.maybe_paren(lhs, PREC_MUL)?,
                    operator,
                    rhs_rendered
                ))
            }
            BinaryOp::Pow => {
                let base = if precedence(lhs) < PREC_ATOM {
                    format!("({})", self.lower_expr(lhs)?)
                } else {
                    self.lower_expr(lhs)?
                };
                let exponent = if precedence(rhs) < PREC_UNARY {
                    format!("({})", self.lower_expr(rhs)?)
                } else {
                    self.lower_expr(rhs)?
                };
                Ok(format!("{base}{}{exponent}", syntax.power_operator))
            }
        }
    }

    fn call_to_code(&self, name: &str, args: &[Expr], span: Span) -> Result<String, Diagnostic> {
        let families = self.call_feature_family(name);
        let detail = format!("function `{name}`");
        if let Some(features) = &families {
            for feature in features {
                self.require_feature(*feature, span, &detail)?;
            }
        }
        let Some(template) = self.manifest.syntax.functions.get(name) else {
            return Err(Diagnostic {
                span,
                message: format!(
                    "unsupported by {} backend: function `{name}` is not mapped in the backend manifest; select SageMath in Settings for it.",
                    self.manifest.backend.display_name
                ),
                hint: Some(format!(
                    "add `{name}` to `[syntax.functions]` in the {} manifest or select SageMath in Settings",
                    self.manifest.backend.display_name
                )),
            });
        };
        if families.is_none() {
            self.require_feature(BackendFeature::AdvancedHelpers, span, &detail)?;
        }
        let is_system_solve = name == "solve"
            && args
                .first()
                .is_some_and(|arg| matches!(arg, Expr::EquationList { .. }));
        let mut rendered_args = Vec::with_capacity(args.len());
        for (index, arg) in args.iter().enumerate() {
            if is_system_solve && index == 1 {
                if let Expr::Vector { items, .. } = arg {
                    let mut variables = Vec::with_capacity(items.len());
                    for item in items {
                        variables.push(self.lower_expr(item)?);
                    }
                    rendered_args.push(format!("[{}]", variables.join(", ")));
                    continue;
                }
            }
            rendered_args.push(self.lower_expr(arg)?);
        }
        if template.has_placeholders() {
            template
                .render_function(&rendered_args)
                .map_err(|message| Diagnostic {
                    span,
                    message: format!(
                        "backend manifest error for {}: {message}; select SageMath in Settings for this call.",
                        self.manifest.backend.display_name
                    ),
                    hint: Some(format!(
                        "use the mapped arity in the {} manifest or select SageMath in Settings",
                        self.manifest.backend.display_name
                    )),
                })
        } else {
            let rendered = rendered_args.join(", ");
            self.render_named_template(
                &self.manifest.syntax.call_template,
                &[("name", template.as_str()), ("args", &rendered)],
                span,
                "function call",
            )
        }
    }

    fn maybe_paren(&self, expr: &Expr, parent_prec: u8) -> Result<String, Diagnostic> {
        let rendered = self.lower_expr(expr)?;
        if precedence(expr) < parent_prec {
            Ok(format!("({rendered})"))
        } else {
            Ok(rendered)
        }
    }

    fn render_named_template(
        &self,
        template: &Template,
        values: &[(&str, &str)],
        span: Span,
        context: &str,
    ) -> Result<String, Diagnostic> {
        template.render(values).ok_or_else(|| Diagnostic {
            span,
            message: format!(
                "backend manifest error for {}: template `{}` for {context} could not be rendered",
                self.manifest.backend.display_name,
                template.as_str()
            ),
            hint: Some("fix the template placeholders in the backend manifest".to_string()),
        })
    }

    fn render_optional_named(
        &self,
        template: &Option<Template>,
        values: &[(&str, &str)],
        span: Span,
        construct: &str,
    ) -> Result<String, Diagnostic> {
        match template {
            Some(template) => self.render_named_template(template, values, span, construct),
            None => Err(self.missing_template(span, construct)),
        }
    }

    fn lower_unit(&self, unit: &UnitExpr, span: Span) -> Result<String, Diagnostic> {
        let syntax = &self.manifest.syntax;
        let mut positive = Vec::new();
        let mut negative = Vec::new();
        for factor in &unit.factors {
            let mapped = self
                .resolve_unit_id(&factor.id)
                .ok_or_else(|| self.unknown_unit(factor.id.as_str(), span))?;
            let exponent = factor.exponent;
            if exponent.is_negative() {
                if let Some(abs) = exponent.abs() {
                    negative.push((mapped, abs));
                }
            } else if !exponent.is_zero() {
                positive.push((mapped, exponent));
            }
        }
        if positive.is_empty() && negative.is_empty() {
            return Ok("1".to_string());
        }
        let render_atom = |mapped: &str, exponent: UnitExponent| {
            let needs_parens = mapped
                .chars()
                .any(|ch| !(ch.is_ascii_alphanumeric() || ch == '_'));
            let base = if needs_parens {
                format!("({mapped})")
            } else {
                mapped.to_string()
            };
            if exponent.is_one() {
                base
            } else {
                let exponent_text = if exponent.denominator == 1 {
                    exponent.numerator.to_string()
                } else {
                    format!("({}/{})", exponent.numerator, exponent.denominator)
                };
                format!("{base}{}{exponent_text}", syntax.power_operator)
            }
        };
        let multiply = &syntax.multiply_operator;
        if positive.is_empty() {
            return Ok(negative
                .iter()
                .map(|(mapped, exponent)| {
                    let signed = UnitExponent {
                        numerator: -exponent.numerator,
                        denominator: exponent.denominator,
                    };
                    render_atom(mapped, signed)
                })
                .collect::<Vec<_>>()
                .join(multiply));
        }
        let numerator = positive
            .iter()
            .map(|(mapped, exponent)| render_atom(mapped, *exponent))
            .collect::<Vec<_>>()
            .join(multiply);
        if negative.is_empty() {
            return Ok(numerator);
        }
        let denominator = negative
            .iter()
            .map(|(mapped, exponent)| render_atom(mapped, *exponent))
            .collect::<Vec<_>>()
            .join(multiply);
        let denominator = if negative.len() > 1 {
            format!("({denominator})")
        } else {
            denominator
        };
        Ok(format!(
            "{numerator}{}{denominator}",
            syntax.divide_operator
        ))
    }

    fn resolve_unit_id(&self, id: &str) -> Option<String> {
        let syntax = &self.manifest.syntax;
        if let Some(target) = syntax.units.get(id) {
            return Some(target.clone());
        }
        if let Some(alias) = syntax.unit_aliases.get(id) {
            if let Some(target) = syntax.units.get(alias) {
                return Some(target.clone());
            }
            if !alias.is_empty() {
                return Some(alias.clone());
            }
        }
        if crate::mathlang::units::is_canonical_unit(id) {
            return None;
        }
        for (_, prefix_symbol) in UNIT_PREFIXES {
            if prefix_symbol.is_empty() {
                continue;
            }
            let Some(rest) = id.strip_prefix(prefix_symbol) else {
                continue;
            };
            if rest.is_empty() || !crate::mathlang::units::is_prefixable_unit(rest) {
                continue;
            }
            let base = if let Some(base) = syntax.units.get(rest) {
                base.clone()
            } else if let Some(alias) = syntax.unit_aliases.get(rest) {
                syntax
                    .units
                    .get(alias)
                    .cloned()
                    .unwrap_or_else(|| alias.clone())
            } else {
                continue;
            };
            if base.is_empty() {
                continue;
            }
            if let Some(prefix_target) = syntax.unit_prefixes.get(*prefix_symbol) {
                return Some(format!("{prefix_target}{base}"));
            }
            if base == rest {
                return Some(format!("{prefix_symbol}{base}"));
            }
        }
        None
    }

    fn require_feature(
        &self,
        feature: BackendFeature,
        span: Span,
        detail: &str,
    ) -> Result<(), Diagnostic> {
        if self.manifest.capabilities.supports(feature) {
            Ok(())
        } else {
            Err(self.unsupported_feature(feature, span, detail))
        }
    }

    /// Require any one of a capability family. When none is supported, the
    /// first feature supplies the diagnostic label so existing single-feature
    /// error messages stay stable.
    fn require_any_feature(
        &self,
        features: &[BackendFeature],
        span: Span,
        detail: &str,
    ) -> Result<(), Diagnostic> {
        if features
            .iter()
            .any(|feature| self.manifest.capabilities.supports(*feature))
        {
            Ok(())
        } else {
            Err(self.unsupported_feature(features[0], span, detail))
        }
    }

    fn unknown_unit(&self, unit: &str, span: Span) -> Diagnostic {
        Diagnostic {
            span,
            message: format!(
                "unsupported by {} backend: unit `{unit}` is not mapped in the backend manifest",
                self.manifest.backend.display_name
            ),
            hint: Some(format!(
                "add `{unit}` to `[syntax.units]`, `[syntax.unit_aliases]`, or `[syntax.unit_prefixes]` in the {} manifest",
                self.manifest.backend.display_name
            )),
        }
    }

    fn missing_template(&self, span: Span, construct: &str) -> Diagnostic {
        Diagnostic {
            span,
            message: format!(
                "unsupported by {} backend: {construct} are not mapped by the backend manifest; select SageMath in Settings for them.",
                self.manifest.backend.display_name
            ),
            hint: Some(
                "extend the manifest syntax mapping or select SageMath in Settings for this construct"
                    .to_string(),
            ),
        }
    }

    fn unsupported_feature(&self, feature: BackendFeature, span: Span, detail: &str) -> Diagnostic {
        let label = feature.label();
        Diagnostic {
            span,
            message: format!(
                "unsupported by {} backend: {label} ({detail}); select SageMath in Settings for {label}.",
                self.manifest.backend.display_name
            ),
            hint: Some(format!(
                "enable {label} in the manifest capability table or select a backend that supports it in Settings"
            )),
        }
    }
}

fn feature_key(feature: BackendFeature) -> &'static str {
    match feature {
        BackendFeature::SymbolicEvaluation => "symbolic_evaluation",
        BackendFeature::NumericEvaluation => "numeric_evaluation",
        BackendFeature::ExactRationals => "exact_rationals",
        BackendFeature::Calculus => "calculus",
        BackendFeature::Matrices => "matrices",
        BackendFeature::Solve => "solve",
        BackendFeature::Odes => "odes",
        BackendFeature::Pdes => "pdes",
        BackendFeature::Vectors => "vectors",
        BackendFeature::Complex => "complex",
        BackendFeature::Combinatorics => "combinatorics",
        BackendFeature::Distributions => "distributions",
        BackendFeature::Statistics => "statistics",
        BackendFeature::Transforms => "transforms",
        BackendFeature::UnitsConversions => "units_conversions",
        BackendFeature::PhysicalConstants => "physical_constants",
        BackendFeature::Plots => "plots",
        BackendFeature::RawCode => "raw_code",
        BackendFeature::SessionAssignments => "session_assignments",
        BackendFeature::Replay => "replay",
        BackendFeature::AdvancedHelpers => "advanced_helpers",
    }
}

fn parse_template(source: &str, kind: TemplateKind) -> Result<Template, String> {
    if source.chars().any(char::is_control) {
        return Err(format!(
            "template `{source}` must not contain control characters"
        ));
    }
    let mut parts: Vec<TemplatePart> = Vec::new();
    let mut literal = String::new();
    let mut i = 0usize;
    let mut seen_args = false;
    let mut seen_positional = false;
    let mut named_placeholders: Vec<String> = Vec::new();

    while i < source.len() {
        let ch = source[i..]
            .chars()
            .next()
            .expect("index is a char boundary");
        if ch == '{' {
            if source[i..].starts_with("{{") {
                literal.push('{');
                i += 2;
                continue;
            }
            let Some(relative_end) = source[i + 1..].find('}') else {
                return Err(format!("unterminated template placeholder in `{source}`"));
            };
            let content = &source[i + 1..i + 1 + relative_end];
            if content.is_empty() {
                return Err(format!("empty template placeholder `{{}}` in `{source}`"));
            }
            if content
                .chars()
                .any(|ch| matches!(ch, '{' | '}') || ch.is_whitespace() || ch.is_control())
            {
                return Err(format!(
                    "invalid template placeholder `{{{content}}}` in `{source}`"
                ));
            }
            let part = if content.chars().all(|ch| ch.is_ascii_digit()) {
                if content.len() > 1 && content.starts_with('0') {
                    return Err(format!(
                        "invalid positional placeholder `{{{content}}}` in `{source}`"
                    ));
                }
                if !matches!(kind, TemplateKind::Function) {
                    return Err(format!(
                        "positional placeholder `{{{content}}}` is only allowed in function templates"
                    ));
                }
                let index = content.parse::<usize>().map_err(|_| {
                    format!("invalid positional placeholder `{{{content}}}` in `{source}`")
                })?;
                seen_positional = true;
                TemplatePart::Positional(index)
            } else {
                match kind {
                    TemplateKind::Named { allowed, .. } => {
                        if !allowed.contains(&content) {
                            return Err(format!(
                                "unknown template placeholder `{{{content}}}`; allowed placeholders are {}",
                                format_allowed_placeholders(allowed)
                            ));
                        }
                        named_placeholders.push(content.to_string());
                        TemplatePart::Named(content.to_string())
                    }
                    TemplateKind::Function => {
                        if content == "args" {
                            seen_args = true;
                            TemplatePart::Named("args".to_string())
                        } else {
                            return Err(format!(
                                "unknown template placeholder `{{{content}}}` in function template; expected `{{args}}` or positional placeholders like `{{0}}`"
                            ));
                        }
                    }
                }
            };
            if !literal.is_empty() {
                parts.push(TemplatePart::Literal(std::mem::take(&mut literal)));
            }
            parts.push(part);
            i = i + 1 + relative_end + 1;
        } else if ch == '}' {
            if source[i..].starts_with("}}") {
                literal.push('}');
                i += 2;
                continue;
            }
            return Err(format!(
                "unmatched `}}` in template `{source}`; escape literal braces as `}}}}`"
            ));
        } else {
            literal.push(ch);
            i += ch.len_utf8();
        }
    }
    if !literal.is_empty() {
        parts.push(TemplatePart::Literal(literal));
    }

    match kind {
        TemplateKind::Named { required, .. } => {
            for required_name in required {
                if !named_placeholders.iter().any(|name| name == required_name) {
                    return Err(format!(
                        "template `{source}` is missing required placeholder `{{{required_name}}}`"
                    ));
                }
            }
        }
        TemplateKind::Function => {
            if seen_args && seen_positional {
                return Err(format!(
                    "function template `{source}` cannot mix `{{args}}` with positional placeholders"
                ));
            }
            if !seen_args && !seen_positional && validate_identifier(source).is_err() {
                return Err(format!(
                    "function template `{source}` must contain `{{args}}`, a positional placeholder, or be a bare callee identifier"
                ));
            }
        }
    }

    Ok(Template {
        source: source.to_string(),
        parts,
    })
}

fn format_allowed_placeholders(allowed: &[&str]) -> String {
    allowed
        .iter()
        .map(|name| format!("`{{{name}}}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

struct Validator<'a> {
    source: &'a str,
    errors: Vec<ManifestError>,
}

impl<'a> Validator<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            errors: Vec::new(),
        }
    }

    fn push(
        &mut self,
        path: impl Into<String>,
        span: Option<Range<usize>>,
        message: impl Into<String>,
    ) {
        let (line, column) = match span {
            Some(range) => {
                let (line, column) = line_column(self.source, range.start);
                (Some(line), Some(column))
            }
            None => (None, None),
        };
        self.errors.push(ManifestError {
            path: path.into(),
            line,
            column,
            message: message.into(),
        });
    }

    fn reject_unknown_keys(&mut self, table: &Table, path: &str, allowed: &[&str]) {
        let mut keys: Vec<String> = table
            .iter()
            .map(|(key, _)| key.to_string())
            .filter(|key| !allowed.contains(&key.as_str()))
            .collect();
        keys.sort();
        for key in keys {
            let span =
                key_span(table, &key).or_else(|| table.get(&key).and_then(|item| item.span()));
            self.push(join_path(path, &key), span, format!("unknown key `{key}`"));
        }
    }

    fn require_table<'t>(
        &mut self,
        parent: &'t Table,
        parent_path: &str,
        key: &str,
    ) -> Option<&'t Table> {
        let path = join_path(parent_path, key);
        match parent.get(key) {
            Some(item) => match item.as_table() {
                Some(table) => Some(table),
                None => {
                    self.push(path, item.span(), format!("expected `{key}` to be a table"));
                    None
                }
            },
            None => {
                self.push(
                    path,
                    parent.span(),
                    format!("missing required table `{key}`"),
                );
                None
            }
        }
    }

    fn require_string(
        &mut self,
        table: &Table,
        parent_path: &str,
        key: &str,
    ) -> Option<(String, Option<Range<usize>>)> {
        let path = join_path(parent_path, key);
        match table.get(key) {
            Some(item) => match item.as_str() {
                Some(value) => Some((
                    value.to_string(),
                    key_span(table, key).or_else(|| item.span()),
                )),
                None => {
                    self.push(
                        path,
                        key_span(table, key).or_else(|| item.span()),
                        format!("expected `{key}` to be a string"),
                    );
                    None
                }
            },
            None => {
                self.push(path, table.span(), format!("missing required key `{key}`"));
                None
            }
        }
    }

    fn validated_string<F>(
        &mut self,
        table: &Table,
        parent_path: &str,
        key: &str,
        validate: F,
    ) -> Option<String>
    where
        F: FnOnce(&str) -> Result<(), String>,
    {
        let path = join_path(parent_path, key);
        let (value, span) = self.require_string(table, parent_path, key)?;
        match validate(&value) {
            Ok(()) => Some(value),
            Err(message) => {
                self.push(path, span, message);
                None
            }
        }
    }

    fn optional_validated_string<F>(
        &mut self,
        table: &Table,
        parent_path: &str,
        key: &str,
        validate: F,
    ) -> Option<Option<String>>
    where
        F: FnOnce(&str) -> Result<(), String>,
    {
        if table.get(key).is_none() {
            return Some(None);
        }
        self.validated_string(table, parent_path, key, validate)
            .map(Some)
    }

    fn optional_string_array(
        &mut self,
        table: &Table,
        parent_path: &str,
        key: &str,
    ) -> Option<Vec<String>> {
        if table.get(key).is_none() {
            return Some(Vec::new());
        }
        self.require_string_array(table, parent_path, key)
    }

    fn optional_bool(
        &mut self,
        table: &Table,
        parent_path: &str,
        key: &str,
        default: bool,
    ) -> Option<bool> {
        let path = join_path(parent_path, key);
        match table.get(key) {
            Some(item) => match item.as_bool() {
                Some(value) => Some(value),
                None => {
                    self.push(
                        path,
                        key_span(table, key).or_else(|| item.span()),
                        format!("expected `{key}` to be a boolean"),
                    );
                    None
                }
            },
            None => Some(default),
        }
    }

    fn validated_template(
        &mut self,
        table: &Table,
        parent_path: &str,
        key: &str,
        kind: TemplateKind,
    ) -> Option<Template> {
        let path = join_path(parent_path, key);
        let (value, span) = self.require_string(table, parent_path, key)?;
        match parse_template(&value, kind) {
            Ok(template) => Some(template),
            Err(message) => {
                self.push(path, span, message);
                None
            }
        }
    }

    fn optional_template(
        &mut self,
        table: &Table,
        parent_path: &str,
        key: &str,
        kind: TemplateKind,
    ) -> Option<Option<Template>> {
        if table.get(key).is_none() {
            return Some(None);
        }
        self.validated_template(table, parent_path, key, kind)
            .map(Some)
    }

    fn require_bool(&mut self, table: &Table, parent_path: &str, key: &str) -> Option<bool> {
        let path = join_path(parent_path, key);
        match table.get(key) {
            Some(item) => match item.as_bool() {
                Some(value) => Some(value),
                None => {
                    self.push(
                        path,
                        key_span(table, key).or_else(|| item.span()),
                        format!("expected `{key}` to be a boolean"),
                    );
                    None
                }
            },
            None => {
                self.push(path, table.span(), format!("missing required key `{key}`"));
                None
            }
        }
    }

    fn validated_integer<F>(
        &mut self,
        table: &Table,
        parent_path: &str,
        key: &str,
        validate: F,
    ) -> Option<i64>
    where
        F: FnOnce(i64) -> Result<(), String>,
    {
        let path = join_path(parent_path, key);
        match table.get(key) {
            Some(item) => match item.as_integer() {
                Some(value) => match validate(value) {
                    Ok(()) => Some(value),
                    Err(message) => {
                        self.push(path, key_span(table, key).or_else(|| item.span()), message);
                        None
                    }
                },
                None => {
                    self.push(
                        path,
                        key_span(table, key).or_else(|| item.span()),
                        format!("expected `{key}` to be an integer"),
                    );
                    None
                }
            },
            None => {
                self.push(path, table.span(), format!("missing required key `{key}`"));
                None
            }
        }
    }

    fn optional_validated_integer<F>(
        &mut self,
        table: &Table,
        parent_path: &str,
        key: &str,
        default: i64,
        validate: F,
    ) -> Option<i64>
    where
        F: FnOnce(i64) -> Result<(), String>,
    {
        if table.get(key).is_none() {
            return Some(default);
        }
        let path = join_path(parent_path, key);
        match table.get(key).and_then(|item| item.as_integer()) {
            Some(value) => match validate(value) {
                Ok(()) => Some(value),
                Err(message) => {
                    let span = key_span(table, key)
                        .or_else(|| table.get(key).and_then(|item| item.span()));
                    self.push(path, span, message);
                    None
                }
            },
            None => {
                let span =
                    key_span(table, key).or_else(|| table.get(key).and_then(|item| item.span()));
                self.push(path, span, format!("expected `{key}` to be an integer"));
                None
            }
        }
    }

    fn require_string_array(
        &mut self,
        table: &Table,
        parent_path: &str,
        key: &str,
    ) -> Option<Vec<String>> {
        let path = join_path(parent_path, key);
        let Some(item) = table.get(key) else {
            self.push(path, table.span(), format!("missing required key `{key}`"));
            return None;
        };
        let Some(array) = item.as_array() else {
            self.push(
                path,
                key_span(table, key).or_else(|| item.span()),
                format!("expected `{key}` to be an array of strings"),
            );
            return None;
        };
        let mut values = Vec::with_capacity(array.len());
        let mut valid = true;
        for (index, value) in array.iter().enumerate() {
            match value.as_str() {
                Some(text) => {
                    if text.chars().any(|ch| ch == '\0' || ch.is_control()) {
                        self.push(
                            format!("{path}[{index}]"),
                            value.span(),
                            "string must not contain control characters",
                        );
                        valid = false;
                    } else {
                        values.push(text.to_string());
                    }
                }
                None => {
                    self.push(
                        format!("{path}[{index}]"),
                        value.span(),
                        "expected a string",
                    );
                    valid = false;
                }
            }
        }
        if valid {
            Some(values)
        } else {
            None
        }
    }

    fn schema_version(&mut self, root: &Table) -> Option<u32> {
        let value = self.validated_integer(root, "", "schema_version", |value| {
            if value == i64::from(SCHEMA_VERSION) {
                Ok(())
            } else {
                Err(format!(
                    "unsupported schema_version {value}; expected {SCHEMA_VERSION}"
                ))
            }
        })?;
        u32::try_from(value).ok()
    }

    fn parse_backend(&mut self, root: &Table) -> Option<BackendMetadata> {
        let table = self.require_table(root, "", "backend")?;
        let errors_before = self.errors.len();
        self.reject_unknown_keys(table, "backend", BACKEND_KEYS);

        let id = self.validated_string(table, "backend", "id", validate_backend_id);
        let display_name = self.validated_string(table, "backend", "display_name", |value| {
            validate_non_empty_text(value, "display_name")
        });
        let code_label = self.validated_string(table, "backend", "code_label", |value| {
            validate_non_empty_text(value, "code_label")
        });
        let error_label = self.validated_string(table, "backend", "error_label", |value| {
            validate_non_empty_text(value, "error_label")
        });
        let raw_code_label = self.validated_string(table, "backend", "raw_code_label", |value| {
            validate_non_empty_text(value, "raw_code_label")
        });
        let thread_prefix =
            self.validated_string(table, "backend", "thread_prefix", validate_thread_prefix);
        let override_key =
            self.validated_string(table, "backend", "override_key", validate_override_key);
        let override_env = self
            .optional_validated_string(table, "backend", "override_env", |value| {
                if value.is_empty() {
                    Ok(())
                } else {
                    validate_env_key(value)
                }
            })
            .flatten()
            .unwrap_or_default();

        if self.errors.len() != errors_before {
            return None;
        }
        Some(BackendMetadata {
            id: id?,
            display_name: display_name?,
            code_label: code_label?,
            error_label: error_label?,
            raw_code_label: raw_code_label?,
            thread_prefix: thread_prefix?,
            override_key: override_key?,
            override_env,
        })
    }

    fn parse_discovery(&mut self, root: &Table) -> Option<DiscoveryConfig> {
        let table = self.require_table(root, "", "discovery")?;
        let errors_before = self.errors.len();

        let mode = match table.get("mode") {
            None => Some(DiscoveryMode::PythonProbe),
            Some(_) => self
                .validated_string(table, "discovery", "mode", |value| {
                    parse_discovery_mode(value).map(|_| ())
                })
                .and_then(|value| parse_discovery_mode(&value).ok()),
        };
        let Some(mode) = mode else {
            self.reject_unknown_keys(table, "discovery", DISCOVERY_KEYS);
            return None;
        };

        if mode == DiscoveryMode::Direct {
            for key in [
                "probe",
                "candidates",
                "missing_interpreter_error",
                "discovery_error",
            ] {
                if table.get(key).is_some() {
                    let path = join_path("discovery", key);
                    let span = key_span(table, key)
                        .or_else(|| table.get(key).and_then(|item| item.span()));
                    self.push(
                        path,
                        span,
                        format!("`{key}` is not allowed when discovery.mode = \"direct\""),
                    );
                }
            }
            self.reject_unknown_keys(table, "discovery", DISCOVERY_KEYS);
            let target = if table.get("target").is_some() {
                self.parse_discovery_target(table)
            } else {
                None
            };
            if self.errors.len() != errors_before {
                return None;
            }
            return Some(DiscoveryConfig {
                mode,
                probe: None,
                candidates: Vec::new(),
                missing_interpreter_error: None,
                discovery_error: None,
                target,
            });
        }

        self.reject_unknown_keys(table, "discovery", DISCOVERY_KEYS);
        let probe = self.validated_string(table, "discovery", "probe", |value| {
            validate_non_empty_text(value, "probe")
        });
        let candidates = self.parse_candidates(table);
        let missing_interpreter_error = self.validated_template(
            table,
            "discovery",
            "missing_interpreter_error",
            TemplateKind::Named {
                allowed: &["failures"],
                required: &["failures"],
            },
        );
        let discovery_error = self.validated_template(
            table,
            "discovery",
            "discovery_error",
            TemplateKind::Named {
                allowed: &["err"],
                required: &["err"],
            },
        );
        let target = if table.get("target").is_some() {
            self.parse_discovery_target(table)
        } else {
            None
        };

        if self.errors.len() != errors_before {
            return None;
        }
        Some(DiscoveryConfig {
            mode,
            probe: Some(probe?),
            candidates: candidates?,
            missing_interpreter_error: Some(missing_interpreter_error?),
            discovery_error: Some(discovery_error?),
            target,
        })
    }

    fn parse_discovery_target(&mut self, discovery: &Table) -> Option<DiscoveryTarget> {
        let path = "discovery.target";
        let item = discovery.get("target")?;
        let Some(table) = item.as_table() else {
            self.push(
                path,
                key_span(discovery, "target").or_else(|| item.span()),
                "expected `target` to be a table",
            );
            return None;
        };
        let errors_before = self.errors.len();
        self.reject_unknown_keys(table, path, DISCOVERY_TARGET_KEYS);

        let program_candidates = self.require_string_array(table, path, "program_candidates");
        if let Some(candidates) = &program_candidates {
            if candidates.is_empty() {
                let span = key_span(table, "program_candidates")
                    .or_else(|| table.get("program_candidates").and_then(|item| item.span()));
                self.push(
                    format!("{path}.program_candidates"),
                    span,
                    "at least one target program candidate is required",
                );
            }
            for (index, candidate) in candidates.iter().enumerate() {
                if let Err(message) = validate_non_empty_text(candidate, "program candidate") {
                    let span = table
                        .get("program_candidates")
                        .and_then(|item| item.as_array())
                        .and_then(|array| array.get(index))
                        .and_then(|item| item.span());
                    self.push(format!("{path}.program_candidates[{index}]"), span, message);
                }
            }
        }
        let version_args = self.require_string_array(table, path, "version_args");
        let version_marker = self
            .optional_validated_string(table, path, "version_marker", |value| {
                validate_non_empty_text(value, "version_marker")
            })
            .flatten();
        let version_regex = self
            .optional_validated_string(table, path, "version_regex", |value| {
                RegexLite::compile(value).map(|_| ())
            })
            .flatten();
        let version_source = match table.get("version_source") {
            None => Some(VersionSource::Both),
            Some(_) => self
                .validated_string(table, path, "version_source", |value| {
                    parse_version_source(value).map(|_| ())
                })
                .and_then(|value| parse_version_source(&value).ok()),
        };
        let program_env = self
            .optional_validated_string(table, path, "program_env", validate_env_key)
            .flatten();
        let version_env = self
            .optional_validated_string(table, path, "version_env", validate_env_key)
            .flatten();
        let missing_error = self.validated_template(
            table,
            path,
            "missing_error",
            TemplateKind::Named {
                allowed: &["failures"],
                required: &["failures"],
            },
        );
        let override_error = self
            .optional_template(
                table,
                path,
                "override_error",
                TemplateKind::Named {
                    allowed: &["path", "err"],
                    required: &["path", "err"],
                },
            )
            .flatten();
        let startup_error = self
            .optional_template(
                table,
                path,
                "startup_error",
                TemplateKind::Named {
                    allowed: &["path", "err"],
                    required: &["path", "err"],
                },
            )
            .flatten();
        let command_label = self
            .optional_validated_string(table, path, "command_label", |value| {
                validate_non_empty_text(value, "command_label")
            })
            .flatten();
        let probe_timeout_secs = self
            .optional_validated_integer(table, path, "probe_timeout_secs", 5, |value| {
                if value > 0 {
                    Ok(())
                } else {
                    Err("probe_timeout_secs must be a positive integer (>= 1)".to_string())
                }
            })
            .and_then(|value| u64::try_from(value).ok());

        if self.errors.len() != errors_before {
            return None;
        }
        Some(DiscoveryTarget {
            program_candidates: program_candidates?,
            version_args: version_args?,
            version_marker,
            version_regex,
            version_source: version_source?,
            program_env,
            version_env,
            missing_error: missing_error?,
            override_error,
            startup_error,
            command_label,
            probe_timeout_secs: probe_timeout_secs?,
        })
    }

    fn parse_candidates(&mut self, table: &Table) -> Option<Vec<ManifestCandidate>> {
        let path = "discovery.candidates";
        let Some(item) = table.get("candidates") else {
            self.push(path, table.span(), "missing required key `candidates`");
            return None;
        };
        let Some(array) = item.as_array_of_tables() else {
            self.push(
                path,
                key_span(table, "candidates").or_else(|| item.span()),
                "expected an array of tables (`[[discovery.candidates]]`)",
            );
            return None;
        };
        if array.is_empty() {
            self.push(
                path,
                key_span(table, "candidates").or_else(|| item.span()),
                "at least one interpreter candidate is required",
            );
            return None;
        }

        let errors_before = self.errors.len();
        let mut candidates = Vec::with_capacity(array.len());
        let mut seen = BTreeSet::new();
        for (index, candidate_table) in array.iter().enumerate() {
            let candidate_path = format!("{path}[{index}]");
            self.reject_unknown_keys(candidate_table, &candidate_path, CANDIDATE_KEYS);
            let program =
                self.validated_string(candidate_table, &candidate_path, "program", |value| {
                    validate_non_empty_text(value, "program")
                });
            let args = if candidate_table.get("args").is_some() {
                self.require_string_array(candidate_table, &candidate_path, "args")
            } else {
                Some(Vec::new())
            };
            if let (Some(program), Some(args)) = (&program, &args) {
                if !seen.insert((program.clone(), args.clone())) {
                    let rendered = if args.is_empty() {
                        program.clone()
                    } else {
                        format!("{program} {}", args.join(" "))
                    };
                    self.push(
                        candidate_path.clone(),
                        candidate_table.span(),
                        format!("duplicate interpreter candidate `{rendered}`"),
                    );
                }
            }
            if let (Some(program), Some(args)) = (program, args) {
                candidates.push(ManifestCandidate { program, args });
            }
        }
        if self.errors.len() == errors_before {
            Some(candidates)
        } else {
            None
        }
    }

    fn parse_worker(&mut self, root: &Table) -> Option<WorkerConfig> {
        let table = self.require_table(root, "", "worker")?;
        let errors_before = self.errors.len();
        self.reject_unknown_keys(table, "worker", WORKER_KEYS);

        let protocol = self
            .validated_string(table, "worker", "protocol", |value| {
                if matches!(value, "json_lines" | "oneshot_cli") {
                    Ok(())
                } else {
                    Err(format!(
                        "unsupported worker protocol `{value}`; expected `json_lines` or `oneshot_cli`"
                    ))
                }
            })
            .and_then(|value| match value.as_str() {
                "json_lines" => Some(WorkerProtocol::JsonLines),
                "oneshot_cli" => Some(WorkerProtocol::OneshotCli),
                _ => None,
            });
        let startup_timeout_secs = self
            .validated_integer(table, "worker", "startup_timeout_secs", |value| {
                if value > 0 {
                    Ok(())
                } else {
                    Err("startup_timeout_secs must be a positive integer (>= 1)".to_string())
                }
            })
            .and_then(|value| u64::try_from(value).ok());
        let args = self
            .optional_string_array(table, "worker", "args")
            .unwrap_or_default();
        let env = self.parse_env(table, "worker", "env");
        let spawn_error = self.optional_template(
            table,
            "worker",
            "spawn_error",
            TemplateKind::Named {
                allowed: &["program", "err"],
                required: &["program", "err"],
            },
        );

        let entry_keys = [
            "embedded_script",
            "embedded_scripts",
            "external_script",
            "command",
        ];
        let oneshot = match protocol {
            Some(WorkerProtocol::OneshotCli) => self.parse_oneshot_config(table, &entry_keys),
            Some(WorkerProtocol::JsonLines) => {
                for key in ONESHOT_ONLY_WORKER_KEYS {
                    if table.get(key).is_some() {
                        let path = join_path("worker", key);
                        let span = key_span(table, key)
                            .or_else(|| table.get(key).and_then(|item| item.span()));
                        self.push(
                            path,
                            span,
                            format!(
                                "`{key}` is only allowed when worker.protocol = \"oneshot_cli\""
                            ),
                        );
                    }
                }
                None
            }
            None => None,
        };

        let entry_point = if protocol == Some(WorkerProtocol::OneshotCli) {
            let mut present: Vec<&str> = Vec::new();
            for key in ["embedded_script", "embedded_scripts"] {
                if table.get(key).is_some() {
                    let path = join_path("worker", key);
                    let span = key_span(table, key)
                        .or_else(|| table.get(key).and_then(|item| item.span()));
                    self.push(
                        path,
                        span,
                        format!("`{key}` is not supported when worker.protocol = \"oneshot_cli\""),
                    );
                }
            }
            for key in ["external_script", "command"] {
                if table.get(key).is_some() {
                    present.push(key);
                }
            }
            if present.is_empty() {
                self.push(
                    "worker",
                    table.span(),
                    "missing worker entry point: oneshot_cli requires exactly one of `external_script` or `command`",
                );
                None
            } else if present.len() > 1 {
                self.push(
                    "worker",
                    table.span(),
                    "ambiguous worker entry point: oneshot_cli requires exactly one of `external_script` or `command` (found external_script, command)",
                );
                None
            } else {
                match present[0] {
                    "external_script" => self
                        .validated_string(table, "worker", "external_script", validate_script_path)
                        .map(WorkerEntryPoint::ExternalScript),
                    "command" => self.parse_worker_command(table),
                    _ => None,
                }
            }
        } else {
            let present: Vec<&str> = entry_keys
                .iter()
                .copied()
                .filter(|key| table.get(key).is_some())
                .collect();
            if present.is_empty() {
                self.push(
                    "worker",
                    table.span(),
                    "missing worker entry point: set exactly one of `embedded_script`, `embedded_scripts`, `external_script`, or `command`",
                );
                None
            } else if present.len() > 1 {
                self.push(
                    "worker",
                    table.span(),
                    format!(
                        "ambiguous worker entry point: set exactly one of `embedded_script`, `embedded_scripts`, `external_script`, or `command` (found {})",
                        present.join(", ")
                    ),
                );
                None
            } else {
                match present[0] {
                    "embedded_script" => self
                        .validated_string(table, "worker", "embedded_script", validate_script_path)
                        .map(WorkerEntryPoint::EmbeddedScript),
                    "embedded_scripts" => self
                        .parse_script_list(table, "worker", "embedded_scripts")
                        .map(WorkerEntryPoint::EmbeddedScripts),
                    "external_script" => self
                        .validated_string(table, "worker", "external_script", validate_script_path)
                        .map(WorkerEntryPoint::ExternalScript),
                    "command" => self.parse_worker_command(table),
                    _ => None,
                }
            }
        };

        if self.errors.len() != errors_before {
            return None;
        }
        Some(WorkerConfig {
            protocol: protocol?,
            entry_point: entry_point?,
            startup_timeout_secs: startup_timeout_secs?,
            args,
            env: env?,
            spawn_error: spawn_error.flatten(),
            oneshot,
        })
    }

    fn parse_oneshot_config(
        &mut self,
        table: &Table,
        _entry_keys: &[&str],
    ) -> Option<OneshotConfig> {
        let errors_before = self.errors.len();
        let input = self
            .validated_string(table, "worker", "input", |value| {
                parse_oneshot_input(value).map(|_| ())
            })
            .and_then(|value| parse_oneshot_input(&value).ok());
        let args_template =
            self.optional_placeholder_templates(table, "worker", "args_template", "input");
        if input == Some(OneshotInputMode::Arg)
            && args_template.as_ref().is_some_and(Option::is_none)
        {
            let span = table.span();
            self.push(
                "worker.args_template",
                span,
                "worker.input = \"arg\" requires `args_template` with `{input}` exactly once",
            );
        } else if input == Some(OneshotInputMode::Stdin)
            && args_template.as_ref().is_some_and(Option::is_some)
        {
            let span = key_span(table, "args_template")
                .or_else(|| table.get("args_template").and_then(|item| item.span()));
            self.push(
                "worker.args_template",
                span,
                "`args_template` is only allowed when worker.input = \"arg\"",
            );
        }
        let timeout_secs =
            self.optional_validated_integer(table, "worker", "timeout_secs", 30, |value| {
                if value > 0 {
                    Ok(())
                } else {
                    Err("timeout_secs must be a positive integer (>= 1)".to_string())
                }
            });
        let working_dir = self
            .optional_validated_string(table, "worker", "working_dir", |value| {
                validate_working_dir(value)
            })
            .flatten();
        let prelude = self
            .optional_string_array(table, "worker", "prelude")
            .unwrap_or_default();
        let prelude_args =
            self.optional_placeholder_templates(table, "worker", "prelude_args", "prelude_file");
        if prelude.is_empty() && prelude_args.as_ref().is_some_and(Option::is_some) {
            let span = key_span(table, "prelude_args")
                .or_else(|| table.get("prelude_args").and_then(|item| item.span()));
            self.push(
                "worker.prelude_args",
                span,
                "`prelude_args` requires a non-empty `prelude`",
            );
        }
        let line_endings = self
            .optional_validated_string(table, "worker", "line_endings", |value| {
                parse_line_endings(value).map(|_| ())
            })
            .flatten()
            .map(|value| parse_line_endings(&value).unwrap_or(OneshotLineEndings::Lf))
            .unwrap_or(OneshotLineEndings::Lf);
        let framing_kind = self
            .optional_validated_string(table, "worker", "output_framing", |value| {
                parse_framing_kind(value).map(|_| ())
            })
            .flatten();
        let begin_marker = self
            .optional_validated_string(table, "worker", "begin_marker", |value| {
                validate_non_empty_text(value, "begin_marker")
            })
            .flatten();
        let end_marker = self
            .optional_validated_string(table, "worker", "end_marker", |value| {
                validate_non_empty_text(value, "end_marker")
            })
            .flatten();
        let output_framing = match framing_kind.as_deref() {
            None | Some("whole_stdout") | Some("last_line") => {
                for (key, present) in [
                    ("begin_marker", begin_marker.is_some()),
                    ("end_marker", end_marker.is_some()),
                ] {
                    if present {
                        let span = key_span(table, key)
                            .or_else(|| table.get(key).and_then(|item| item.span()));
                        self.push(
                            join_path("worker", key),
                            span,
                            format!(
                                "`{key}` is only allowed when worker.output_framing = \"markers\""
                            ),
                        );
                    }
                }
                if framing_kind.as_deref() == Some("last_line") {
                    Some(OutputFraming::LastLine)
                } else {
                    Some(OutputFraming::WholeStdout)
                }
            }
            Some("markers") => match (begin_marker, end_marker) {
                (Some(begin), Some(end)) => {
                    if begin == end {
                        self.push(
                            "worker.output_framing",
                            table.get("output_framing").and_then(|item| item.span()),
                            "`begin_marker` and `end_marker` must differ",
                        );
                        None
                    } else {
                        Some(OutputFraming::Markers { begin, end })
                    }
                }
                _ => {
                    let span = table.get("output_framing").and_then(|item| item.span());
                    self.push(
                        "worker.output_framing",
                        span,
                        "markers framing requires both `begin_marker` and `end_marker`",
                    );
                    None
                }
            },
            Some(_) => None,
        };
        let stderr_is_error = self
            .optional_bool(table, "worker", "stderr_is_error", true)
            .unwrap_or(true);
        let error_exit_codes = self.parse_error_exit_codes(table);
        let output_rules = self.parse_output_rules(table);

        if self.errors.len() != errors_before {
            return None;
        }
        Some(OneshotConfig {
            input: input?,
            args_template: args_template.flatten(),
            timeout_secs: u64::try_from(timeout_secs?).ok()?,
            working_dir,
            prelude,
            prelude_args: prelude_args.flatten(),
            line_endings,
            output_framing: output_framing?,
            stderr_is_error,
            error_exit_codes: error_exit_codes?,
            output_rules: output_rules?,
        })
    }

    fn optional_placeholder_templates(
        &mut self,
        table: &Table,
        parent_path: &str,
        key: &str,
        placeholder: &str,
    ) -> Option<Option<Vec<String>>> {
        let path = join_path(parent_path, key);
        if table.get(key).is_none() {
            return Some(None);
        }
        let item = table.get(key)?;
        let Some(array) = item.as_array() else {
            self.push(
                path,
                key_span(table, key).or_else(|| item.span()),
                format!("expected `{key}` to be an array of strings"),
            );
            return None;
        };
        if array.is_empty() {
            self.push(
                path,
                key_span(table, key).or_else(|| item.span()),
                format!("`{key}` must contain at least one template argument"),
            );
            return None;
        }
        let errors_before = self.errors.len();
        let mut values = Vec::with_capacity(array.len());
        let mut placeholder_count = 0usize;
        for (index, value) in array.iter().enumerate() {
            let entry_path = format!("{path}[{index}]");
            let Some(text) = value.as_str() else {
                self.push(entry_path, value.span(), "expected a string");
                continue;
            };
            match validate_placeholder_template(text, placeholder) {
                Ok(count) => {
                    placeholder_count += count;
                    values.push(text.to_string());
                }
                Err(message) => self.push(entry_path, value.span(), message),
            }
        }
        if placeholder_count != 1 {
            self.push(
                path,
                key_span(table, key).or_else(|| item.span()),
                format!("`{key}` must contain the placeholder `{{{placeholder}}}` exactly once"),
            );
        }
        if self.errors.len() == errors_before {
            Some(Some(values))
        } else {
            None
        }
    }

    fn parse_error_exit_codes(&mut self, table: &Table) -> Option<Vec<i32>> {
        let path = "worker.error_exit_codes";
        let Some(item) = table.get("error_exit_codes") else {
            return Some(Vec::new());
        };
        let Some(array) = item.as_array() else {
            self.push(
                path,
                key_span(table, "error_exit_codes").or_else(|| item.span()),
                "expected `error_exit_codes` to be an array of integers",
            );
            return None;
        };
        let errors_before = self.errors.len();
        let mut codes = Vec::with_capacity(array.len());
        let mut seen = BTreeSet::new();
        for (index, value) in array.iter().enumerate() {
            let entry_path = format!("{path}[{index}]");
            let Some(code) = value.as_integer() else {
                self.push(entry_path, value.span(), "expected an integer");
                continue;
            };
            if !(1..=255).contains(&code) {
                self.push(
                    entry_path,
                    value.span(),
                    "error exit code must be between 1 and 255",
                );
                continue;
            }
            let code = code as i32;
            if !seen.insert(code) {
                self.push(
                    entry_path,
                    value.span(),
                    format!("duplicate error exit code {code}"),
                );
                continue;
            }
            codes.push(code);
        }
        if self.errors.len() == errors_before {
            Some(codes)
        } else {
            None
        }
    }

    fn parse_output_rules(&mut self, table: &Table) -> Option<Vec<NormalizationRule>> {
        let path = "worker.output_rules";
        let Some(item) = table.get("output_rules") else {
            return Some(Vec::new());
        };
        let Some(array) = item.as_array_of_tables() else {
            self.push(
                path,
                key_span(table, "output_rules").or_else(|| item.span()),
                "expected an array of tables (`[[worker.output_rules]]`)",
            );
            return None;
        };
        if array.len() > MAX_WORKER_OUTPUT_RULES {
            self.push(
                path,
                key_span(table, "output_rules").or_else(|| item.span()),
                format!("at most {MAX_WORKER_OUTPUT_RULES} output normalization rules are allowed"),
            );
            return None;
        }
        let errors_before = self.errors.len();
        let mut rules = Vec::with_capacity(array.len());
        for (index, rule_table) in array.iter().enumerate() {
            let rule_path = format!("{path}[{index}]");
            self.reject_unknown_keys(rule_table, &rule_path, OUTPUT_RULE_KEYS);
            let kind = self
                .validated_string(rule_table, &rule_path, "kind", |value| {
                    parse_output_rule_kind(value).map(|_| ())
                })
                .unwrap_or_default();
            let pattern = self
                .optional_validated_string(rule_table, &rule_path, "pattern", |value| {
                    validate_non_empty_text(value, "pattern")
                })
                .flatten();
            let replacement = self
                .optional_validated_string(rule_table, &rule_path, "replacement", |value| {
                    validate_non_empty_text(value, "replacement")
                })
                .flatten();
            match kind.as_str() {
                "trim" => {
                    for key in ["pattern", "replacement"] {
                        if rule_table.get(key).is_some() {
                            let span = key_span(rule_table, key)
                                .or_else(|| rule_table.get(key).and_then(|item| item.span()));
                            self.push(
                                format!("{rule_path}.{key}"),
                                span,
                                format!("`{key}` is not allowed for kind = \"trim\""),
                            );
                        }
                    }
                    rules.push(NormalizationRule::Trim);
                }
                "strip_prefix" | "strip_suffix" => {
                    if pattern.is_none() {
                        let span = rule_table
                            .get("pattern")
                            .and_then(|item| item.span())
                            .or_else(|| rule_table.span());
                        self.push(
                            format!("{rule_path}.pattern"),
                            span,
                            format!("kind = \"{kind}\" requires `pattern`"),
                        );
                    }
                    if rule_table.get("replacement").is_some() {
                        let span = key_span(rule_table, "replacement")
                            .or_else(|| rule_table.get("replacement").and_then(|item| item.span()));
                        self.push(
                            format!("{rule_path}.replacement"),
                            span,
                            format!("`replacement` is not allowed for kind = \"{kind}\""),
                        );
                    }
                    if let Some(pattern) = pattern {
                        if kind == "strip_prefix" {
                            rules.push(NormalizationRule::StripPrefix(pattern));
                        } else {
                            rules.push(NormalizationRule::StripSuffix(pattern));
                        }
                    }
                }
                "replace" | "regex_replace" => {
                    if pattern.is_none() {
                        let span = rule_table
                            .get("pattern")
                            .and_then(|item| item.span())
                            .or_else(|| rule_table.span());
                        self.push(
                            format!("{rule_path}.pattern"),
                            span,
                            format!("kind = \"{kind}\" requires `pattern`"),
                        );
                    }
                    if kind == "regex_replace" {
                        if let Some(pattern) = &pattern {
                            if let Err(message) = RegexLite::compile(pattern) {
                                let span = rule_table.get("pattern").and_then(|item| item.span());
                                self.push(format!("{rule_path}.pattern"), span, message);
                            }
                        }
                    }
                    if let Some(pattern) = pattern {
                        rules.push(if kind == "replace" {
                            NormalizationRule::Replace {
                                pattern,
                                replacement: replacement.unwrap_or_default(),
                            }
                        } else {
                            NormalizationRule::RegexReplace {
                                pattern,
                                replacement: replacement.unwrap_or_default(),
                            }
                        });
                    }
                }
                "" => {}
                other => {
                    let span = rule_table
                        .get("kind")
                        .and_then(|item| item.span())
                        .or_else(|| rule_table.span());
                    self.push(
                        format!("{rule_path}.kind"),
                        span,
                        format!(
                            "unsupported output rule kind `{other}`; expected trim, strip_prefix, strip_suffix, replace, or regex_replace"
                        ),
                    );
                }
            }
        }
        if self.errors.len() == errors_before {
            Some(rules)
        } else {
            None
        }
    }

    fn parse_script_list(
        &mut self,
        table: &Table,
        parent_path: &str,
        key: &str,
    ) -> Option<Vec<String>> {
        let path = join_path(parent_path, key);
        let Some(item) = table.get(key) else {
            self.push(path, table.span(), format!("missing required key `{key}`"));
            return None;
        };
        let Some(array) = item.as_array() else {
            self.push(
                path,
                key_span(table, key).or_else(|| item.span()),
                format!("expected `{key}` to be an array of strings"),
            );
            return None;
        };
        if array.is_empty() {
            self.push(
                path,
                key_span(table, key).or_else(|| item.span()),
                format!("`{key}` must contain at least one script path"),
            );
            return None;
        }
        let errors_before = self.errors.len();
        let mut paths = Vec::with_capacity(array.len());
        for (index, value) in array.iter().enumerate() {
            let entry_path = format!("{path}[{index}]");
            match value.as_str() {
                Some(text) => match validate_script_path(text) {
                    Ok(()) => paths.push(text.to_string()),
                    Err(message) => self.push(entry_path, value.span(), message),
                },
                None => {
                    self.push(entry_path, value.span(), "expected a string");
                }
            }
        }
        if self.errors.len() == errors_before {
            Some(paths)
        } else {
            None
        }
    }

    fn parse_env(
        &mut self,
        table: &Table,
        parent_path: &str,
        key: &str,
    ) -> Option<BTreeMap<String, String>> {
        let path = join_path(parent_path, key);
        let Some(item) = table.get(key) else {
            return Some(BTreeMap::new());
        };
        let Some(env_table) = item.as_table() else {
            self.push(
                path,
                key_span(table, key).or_else(|| item.span()),
                "expected a table of environment variable names to string values",
            );
            return None;
        };
        let errors_before = self.errors.len();
        let mut env = BTreeMap::new();
        let mut keys: Vec<String> = env_table.iter().map(|(key, _)| key.to_string()).collect();
        keys.sort();
        for env_key in keys {
            let entry_path = join_path(&path, &env_key);
            let span = key_span(env_table, &env_key)
                .or_else(|| env_table.get(&env_key).and_then(|v| v.span()));
            let Some(value) = env_table.get(&env_key) else {
                continue;
            };
            let mut valid_key = true;
            if let Err(message) = validate_env_key(&env_key) {
                self.push(&entry_path, span.clone(), message);
                valid_key = false;
            }
            match value.as_str() {
                Some(text) => match validate_env_value(text) {
                    Ok(()) => {
                        if valid_key {
                            env.insert(env_key, text.to_string());
                        }
                    }
                    Err(message) => {
                        self.push(&entry_path, value.span().or(span), message);
                    }
                },
                None => {
                    self.push(
                        &entry_path,
                        value.span().or(span),
                        format!("expected a string value for environment variable `{env_key}`"),
                    );
                }
            }
        }
        if self.errors.len() == errors_before {
            Some(env)
        } else {
            None
        }
    }

    fn parse_worker_command(&mut self, table: &Table) -> Option<WorkerEntryPoint> {
        let path = "worker.command";
        let item = table.get("command")?;
        let Some(array) = item.as_array() else {
            self.push(
                path,
                key_span(table, "command").or_else(|| item.span()),
                "expected `command` to be an array of strings",
            );
            return None;
        };
        if array.is_empty() {
            self.push(
                path,
                key_span(table, "command").or_else(|| item.span()),
                "worker command must contain at least one argument",
            );
            return None;
        }
        let errors_before = self.errors.len();
        let mut command = Vec::with_capacity(array.len());
        for (index, value) in array.iter().enumerate() {
            match value.as_str() {
                Some(text)
                    if !text.trim().is_empty() && !text.chars().any(|ch| ch.is_control()) =>
                {
                    command.push(text.to_string());
                }
                Some(_) => {
                    self.push(
                        format!("{path}[{index}]"),
                        value.span(),
                        "worker command argument must be a non-empty string without control characters",
                    );
                }
                None => {
                    self.push(
                        format!("{path}[{index}]"),
                        value.span(),
                        "expected a string",
                    );
                }
            }
        }
        if command
            .first()
            .is_some_and(|program| program == "." || program == "..")
        {
            self.push(
                format!("{path}[0]"),
                array
                    .get(0)
                    .and_then(|value| value.span())
                    .or_else(|| key_span(table, "command")),
                "worker command program must not be `.` or `..`",
            );
        }
        if self.errors.len() == errors_before {
            Some(WorkerEntryPoint::Command(command))
        } else {
            None
        }
    }

    fn parse_catalog(&mut self, root: &Table) -> Option<CatalogConfig> {
        let item = root.get("catalog")?;
        let path = "catalog";
        let Some(table) = item.as_table() else {
            self.push(
                path,
                key_span(root, "catalog").or_else(|| item.span()),
                "expected `catalog` to be a table",
            );
            return None;
        };
        let errors_before = self.errors.len();
        let kind = self
            .validated_string(table, path, "kind", |value| {
                parse_catalog_kind(value).map(|_| ())
            })
            .and_then(|value| parse_catalog_kind(&value).ok());
        let Some(kind) = kind else {
            self.reject_unknown_keys(table, path, CATALOG_KEYS);
            return None;
        };
        self.reject_unknown_keys(table, path, CATALOG_KEYS);
        match kind {
            CatalogKind::Inline => {
                if table.get("path").is_some() {
                    let span = key_span(table, "path")
                        .or_else(|| table.get("path").and_then(|item| item.span()));
                    self.push(
                        format!("{path}.path"),
                        span,
                        "`path` is only allowed when catalog.kind = \"external\"",
                    );
                }
                let constants = self.parse_catalog_constants_at(
                    table,
                    "catalog.constants",
                    "missing required key `constants` for an inline catalog",
                    "an inline catalog requires at least one constant entry",
                    None,
                );
                if self.errors.len() != errors_before {
                    return None;
                }
                Some(CatalogConfig {
                    kind,
                    constants: constants?,
                    path: None,
                })
            }
            CatalogKind::External => {
                if table.get("constants").is_some() {
                    let span = key_span(table, "constants");
                    self.push(
                        format!("{path}.constants"),
                        span,
                        "`constants` is only allowed when catalog.kind = \"inline\"",
                    );
                }
                let path_value = self.validated_string(table, path, "path", |value| {
                    validate_external_catalog_path(value)
                });
                if self.errors.len() != errors_before {
                    return None;
                }
                Some(CatalogConfig {
                    kind,
                    constants: Vec::new(),
                    path: Some(path_value?),
                })
            }
            CatalogKind::Worker | CatalogKind::None | CatalogKind::Qalculate => {
                if table.get("constants").is_some() {
                    let span = key_span(table, "constants");
                    self.push(
                        format!("{path}.constants"),
                        span,
                        "`constants` is only allowed when catalog.kind = \"inline\"",
                    );
                }
                if table.get("path").is_some() {
                    let span = key_span(table, "path")
                        .or_else(|| table.get("path").and_then(|item| item.span()));
                    self.push(
                        format!("{path}.path"),
                        span,
                        "`path` is only allowed when catalog.kind = \"external\"",
                    );
                }
                if self.errors.len() != errors_before {
                    return None;
                }
                Some(CatalogConfig {
                    kind,
                    constants: Vec::new(),
                    path: None,
                })
            }
        }
    }

    fn parse_catalog_constants_at(
        &mut self,
        catalog: &Table,
        path: &str,
        missing_message: &str,
        empty_message: &str,
        max_entries: Option<usize>,
    ) -> Option<Vec<CatalogConstant>> {
        let Some(item) = catalog.get("constants") else {
            self.push(path, catalog.span(), missing_message);
            return None;
        };
        let Some(array) = item.as_array_of_tables() else {
            self.push(
                path,
                key_span(catalog, "constants").or_else(|| item.span()),
                "expected an array of tables (`[[catalog.constants]]`)",
            );
            return None;
        };
        if array.is_empty() {
            self.push(
                path,
                key_span(catalog, "constants").or_else(|| item.span()),
                empty_message,
            );
            return None;
        }
        if let Some(max_entries) = max_entries {
            if array.len() > max_entries {
                self.push(
                    path,
                    key_span(catalog, "constants").or_else(|| item.span()),
                    format!(
                        "catalog declares {} constants; maximum is {max_entries}",
                        array.len()
                    ),
                );
                return None;
            }
        }
        let errors_before = self.errors.len();
        let mut constants = Vec::with_capacity(array.len());
        let mut seen_slugs = BTreeSet::new();
        for (index, entry) in array.iter().enumerate() {
            let entry_path = format!("{path}[{index}]");
            self.reject_unknown_keys(entry, &entry_path, CATALOG_CONSTANT_KEYS);
            let slug = self.validated_string(entry, &entry_path, "slug", validate_catalog_slug);
            let token = self.validated_string(entry, &entry_path, "token", |value| {
                validate_non_empty_text(value, "token")
            });
            let title = self.validated_string(entry, &entry_path, "title", |value| {
                validate_non_empty_text(value, "title")
            });
            let description = self.validated_string(entry, &entry_path, "description", |value| {
                validate_non_empty_text(value, "description")
            });
            let value = self.validated_string(entry, &entry_path, "value", |value| {
                validate_non_empty_text(value, "value")
            });
            let units = self
                .optional_validated_string(entry, &entry_path, "units", |value| {
                    validate_non_empty_text(value, "units")
                })
                .flatten();
            let physical = self
                .optional_bool(entry, &entry_path, "physical", false)
                .unwrap_or(false);
            let category = self
                .optional_validated_string(entry, &entry_path, "category", |value| {
                    validate_catalog_category(value)
                })
                .flatten();
            let aliases = self.require_string_array(entry, &entry_path, "aliases");
            let latex = self
                .optional_validated_string(entry, &entry_path, "latex", |value| {
                    validate_non_empty_text(value, "latex")
                })
                .flatten();
            let provenance = self
                .optional_validated_string(entry, &entry_path, "provenance", |value| {
                    validate_non_empty_text(value, "provenance")
                })
                .flatten();
            if let Some(category) = category.as_deref() {
                let category_physical = category == "physical";
                if physical != category_physical {
                    let span = key_span(entry, "category")
                        .or_else(|| entry.get("category").and_then(|item| item.span()));
                    self.push(
                        format!("{entry_path}.category"),
                        span,
                        "catalog constant category must agree with `physical`",
                    );
                }
            }
            if let Some(slug) = &slug {
                if !seen_slugs.insert(slug.clone()) {
                    let span = key_span(entry, "slug")
                        .or_else(|| entry.get("slug").and_then(|item| item.span()))
                        .or_else(|| entry.span());
                    self.push(
                        format!("{entry_path}.slug"),
                        span,
                        format!("duplicate catalog constant slug `{slug}`"),
                    );
                }
            }
            if let (
                Some(slug),
                Some(token),
                Some(title),
                Some(description),
                Some(value),
                Some(aliases),
            ) = (slug, token, title, description, value, aliases)
            {
                constants.push(CatalogConstant {
                    slug,
                    token,
                    title,
                    description,
                    value,
                    units,
                    physical,
                    category,
                    aliases,
                    latex,
                    provenance,
                });
            }
        }
        if self.errors.len() == errors_before {
            Some(constants)
        } else {
            None
        }
    }

    fn parse_capabilities(&mut self, root: &Table) -> Option<ManifestCapabilities> {
        let table = self.require_table(root, "", "capabilities")?;
        let errors_before = self.errors.len();
        let mut allowed = Vec::with_capacity(CAPABILITY_KEYS.len() + 1);
        allowed.push("cancellation_strategy");
        allowed.extend_from_slice(&CAPABILITY_KEYS);
        self.reject_unknown_keys(table, "capabilities", &allowed);

        let mut features = BTreeMap::new();
        for feature in BackendFeature::ALL {
            let key = feature_key(feature);
            if let Some(value) = self.require_bool(table, "capabilities", key) {
                features.insert(key.to_string(), value);
            }
        }
        let cancellation = self
            .validated_string(table, "capabilities", "cancellation_strategy", |value| {
                parse_cancellation_strategy(value).map(|_| ())
            })
            .and_then(|value| parse_cancellation_strategy(&value).ok());

        if self.errors.len() != errors_before {
            return None;
        }
        Some(ManifestCapabilities {
            features,
            cancellation_strategy: cancellation?,
        })
    }

    fn validate_oneshot_consistency(
        &mut self,
        root: &Table,
        worker: Option<&WorkerConfig>,
        capabilities: Option<&ManifestCapabilities>,
        catalog: Option<&CatalogConfig>,
    ) {
        let Some(worker) = worker else {
            return;
        };
        if worker.protocol != WorkerProtocol::OneshotCli {
            return;
        }
        if let Some(capabilities) = capabilities {
            let cap_table = root.get("capabilities").and_then(|item| item.as_table());
            for (feature, key, message) in [
                (
                    BackendFeature::SessionAssignments,
                    "session_assignments",
                    "`session_assignments` must be false for the stateless oneshot_cli worker protocol",
                ),
                (
                    BackendFeature::Replay,
                    "replay",
                    "`replay` must be false for the stateless oneshot_cli worker protocol",
                ),
            ] {
                if capabilities.supports(feature) {
                    let span = cap_table.and_then(|table| key_span(table, key));
                    self.push(format!("capabilities.{key}"), span, message);
                }
            }
            if capabilities.cancellation_strategy != CancellationStrategy::None {
                let span = cap_table.and_then(|table| key_span(table, "cancellation_strategy"));
                self.push(
                    "capabilities.cancellation_strategy",
                    span,
                    "`cancellation_strategy` must be \"none\" for the stateless oneshot_cli worker protocol",
                );
            }
        }
        if let Some(catalog) = catalog {
            if catalog.kind == CatalogKind::Worker {
                let span = root
                    .get("catalog")
                    .and_then(|item| item.as_table())
                    .and_then(|table| key_span(table, "kind"));
                self.push(
                    "catalog.kind",
                    span,
                    "`catalog.kind = \"worker\"` is not supported with worker.protocol = \"oneshot_cli\"",
                );
            }
        }
    }

    fn validate_override_contract(
        &mut self,
        root: &Table,
        backend: Option<&BackendMetadata>,
        discovery: Option<&DiscoveryConfig>,
    ) {
        let (Some(backend), Some(discovery)) = (backend, discovery) else {
            return;
        };
        if backend.override_env.is_empty() {
            return;
        }
        let span = root
            .get("backend")
            .and_then(|item| item.as_table())
            .and_then(|table| key_span(table, "override_env"));
        match &discovery.target {
            Some(target) => match target.program_env.as_deref() {
                Some(program_env) if program_env == backend.override_env => {}
                Some(program_env) => self.push(
                    "backend.override_env",
                    span,
                    format!(
                        "`backend.override_env` (`{}`) must match `discovery.target.program_env` (`{program_env}`)",
                        backend.override_env
                    ),
                ),
                None => self.push(
                    "backend.override_env",
                    span,
                    format!(
                        "`backend.override_env` (`{}`) requires `discovery.target.program_env` to be set to the same value",
                        backend.override_env
                    ),
                ),
            },
            None if discovery.mode == DiscoveryMode::PythonProbe => {}
            None => self.push(
                "backend.override_env",
                span,
                format!(
                    "`backend.override_env` (`{}`) is not supported for direct discovery without a target",
                    backend.override_env
                ),
            ),
        }
    }

    fn validate_direct_worker_consistency(
        &mut self,
        discovery: Option<&DiscoveryConfig>,
        worker: Option<&WorkerConfig>,
        root: &Table,
    ) {
        let (Some(discovery), Some(worker)) = (discovery, worker) else {
            return;
        };
        if discovery.mode != DiscoveryMode::Direct {
            return;
        }
        let key = match &worker.entry_point {
            WorkerEntryPoint::EmbeddedScript(_) => "embedded_script",
            WorkerEntryPoint::EmbeddedScripts(_) => "embedded_scripts",
            WorkerEntryPoint::ExternalScript(_) | WorkerEntryPoint::Command(_) => return,
        };
        let span = root
            .get("worker")
            .and_then(|item| item.as_table())
            .and_then(|table| key_span(table, key));
        self.push(
            format!("worker.{key}"),
            span,
            format!(
                "`{key}` requires discovery.mode = \"python_probe\"; direct discovery has no Python interpreter"
            ),
        );
    }

    fn validate_lowering_reference(
        &mut self,
        backend: Option<&BackendMetadata>,
        syntax: Option<&SyntaxMapping>,
    ) {
        let (Some(backend), Some(syntax)) = (backend, syntax) else {
            return;
        };
        if syntax.lowering != LoweringKind::BuiltinAdapter {
            return;
        }
        let Some(adapter) = syntax.adapter else {
            return;
        };
        let Some(backend_id) = BackendId::from_stable_id(&backend.id) else {
            return;
        };
        if !backend_id.is_builtin() {
            self.push(
                "syntax.lowering",
                None,
                format!(
                    "only built-in manifests may use lowering = \"builtin_adapter\"; `{}` is a custom backend",
                    backend.id
                ),
            );
            return;
        }
        if backend_id != adapter.backend_id() {
            self.push(
                "syntax.adapter",
                None,
                format!(
                    "`adapter = \"{}\"` does not match built-in backend id `{}`",
                    adapter.as_str(),
                    backend.id
                ),
            );
        }
    }

    fn parse_syntax(&mut self, root: &Table) -> Option<SyntaxMapping> {
        let table = self.require_table(root, "", "syntax")?;
        let errors_before = self.errors.len();
        self.reject_unknown_keys(table, "syntax", SYNTAX_KEYS);

        let lowering = match table.get("lowering") {
            None => Some(LoweringKind::Manifest),
            Some(_) => self
                .validated_string(table, "syntax", "lowering", |value| {
                    parse_lowering_kind(value).map(|_| ())
                })
                .and_then(|value| parse_lowering_kind(&value).ok()),
        };
        let adapter = if table.get("adapter").is_some() {
            self.validated_string(table, "syntax", "adapter", |value| {
                parse_builtin_adapter(value).map(|_| ())
            })
            .and_then(|value| parse_builtin_adapter(&value).ok())
        } else {
            None
        };
        let lowering = lowering?;
        if lowering == LoweringKind::BuiltinAdapter && table.get("adapter").is_none() {
            self.push(
                "syntax.adapter",
                table.span(),
                "missing required key `adapter` when lowering = \"builtin_adapter\"",
            );
        }
        if lowering == LoweringKind::Manifest && table.get("adapter").is_some() {
            let span = key_span(table, "adapter")
                .or_else(|| table.get("adapter").and_then(|item| item.span()));
            self.push(
                "syntax.adapter",
                span,
                "`adapter` is only allowed when lowering = \"builtin_adapter\"",
            );
        }

        let raw_prefix = self.validated_string(table, "syntax", "raw_prefix", validate_raw_prefix);
        let assignment_template = self.validated_template(
            table,
            "syntax",
            "assignment_template",
            TemplateKind::Named {
                allowed: &["name", "value"],
                required: &["name", "value"],
            },
        );
        let constant_template = self.validated_template(
            table,
            "syntax",
            "constant_template",
            TemplateKind::Named {
                allowed: &["name"],
                required: &["name"],
            },
        );
        let call_template = self.validated_template(
            table,
            "syntax",
            "call_template",
            TemplateKind::Named {
                allowed: &["name", "args"],
                required: &["name", "args"],
            },
        );
        let equation_operator =
            self.validated_string(table, "syntax", "equation_operator", validate_operator);
        let add_operator =
            self.validated_string(table, "syntax", "add_operator", validate_operator);
        let subtract_operator =
            self.validated_string(table, "syntax", "subtract_operator", validate_operator);
        let multiply_operator =
            self.validated_string(table, "syntax", "multiply_operator", validate_operator);
        let divide_operator =
            self.validated_string(table, "syntax", "divide_operator", validate_operator);
        let exact_divide_operator = if table.get("exact_divide_operator").is_some() {
            self.validated_string(table, "syntax", "exact_divide_operator", validate_operator)
        } else {
            divide_operator.clone()
        };
        let power_operator =
            self.validated_string(table, "syntax", "power_operator", validate_operator);
        let cross_template = self.validated_template(
            table,
            "syntax",
            "cross_template",
            TemplateKind::Named {
                allowed: &["lhs", "rhs"],
                required: &["lhs", "rhs"],
            },
        );
        let factorial_template = self.validated_template(
            table,
            "syntax",
            "factorial_template",
            TemplateKind::Named {
                allowed: &["expr"],
                required: &["expr"],
            },
        );
        let physical_constant_template = self.validated_template(
            table,
            "syntax",
            "physical_constant_template",
            TemplateKind::Named {
                allowed: &["name"],
                required: &["name"],
            },
        );
        let derivative_template = self.optional_template(
            table,
            "syntax",
            "derivative_template",
            TemplateKind::Named {
                allowed: &["expr", "var"],
                required: &["expr", "var"],
            },
        );
        let integral_indefinite_template = self.optional_template(
            table,
            "syntax",
            "integral_indefinite_template",
            TemplateKind::Named {
                allowed: &["expr", "var"],
                required: &["expr", "var"],
            },
        );
        let integral_definite_template = self.optional_template(
            table,
            "syntax",
            "integral_definite_template",
            TemplateKind::Named {
                allowed: &["expr", "var", "lower", "upper"],
                required: &["expr", "var", "lower", "upper"],
            },
        );
        let limit_template = self.optional_template(
            table,
            "syntax",
            "limit_template",
            TemplateKind::Named {
                allowed: &["expr", "var", "target"],
                required: &["expr", "var", "target"],
            },
        );
        let sum_template = self.optional_template(
            table,
            "syntax",
            "sum_template",
            TemplateKind::Named {
                allowed: &["expr", "var", "lower", "upper"],
                required: &["expr", "var", "lower", "upper"],
            },
        );
        let product_template = self.optional_template(
            table,
            "syntax",
            "product_template",
            TemplateKind::Named {
                allowed: &["expr", "var", "lower", "upper"],
                required: &["expr", "var", "lower", "upper"],
            },
        );
        let taylor_template = self.optional_template(
            table,
            "syntax",
            "taylor_template",
            TemplateKind::Named {
                allowed: &["expr", "var", "point", "order"],
                required: &["expr", "var", "point", "order"],
            },
        );
        let nint_template = self.optional_template(
            table,
            "syntax",
            "nint_template",
            TemplateKind::Named {
                allowed: &["expr", "var", "lower", "upper"],
                required: &["expr", "var", "lower", "upper"],
            },
        );
        let find_root_template = self.optional_template(
            table,
            "syntax",
            "find_root_template",
            TemplateKind::Named {
                allowed: &["expr", "var", "lower", "upper"],
                required: &["expr", "var", "lower", "upper"],
            },
        );
        let nsolve_template = self.optional_template(
            table,
            "syntax",
            "nsolve_template",
            TemplateKind::Named {
                allowed: &["expr", "var", "guess"],
                required: &["expr", "var", "guess"],
            },
        );
        let plot_template = self.optional_template(
            table,
            "syntax",
            "plot_template",
            TemplateKind::Named {
                allowed: &["expr", "var", "lower", "upper"],
                required: &["expr", "var"],
            },
        );
        let vector_template = self.optional_template(
            table,
            "syntax",
            "vector_template",
            TemplateKind::Named {
                allowed: &["args"],
                required: &["args"],
            },
        );
        let matrix_template = self.optional_template(
            table,
            "syntax",
            "matrix_template",
            TemplateKind::Named {
                allowed: &["rows"],
                required: &["rows"],
            },
        );
        let matrix_column_template = self.optional_template(
            table,
            "syntax",
            "matrix_column_template",
            TemplateKind::Named {
                allowed: &["rows"],
                required: &["rows"],
            },
        );
        let matrix_row_template = self.optional_template(
            table,
            "syntax",
            "matrix_row_template",
            TemplateKind::Named {
                allowed: &["cells"],
                required: &["cells"],
            },
        );
        let matrix_row_separator = if table.get("matrix_row_separator").is_some() {
            self.validated_string(table, "syntax", "matrix_row_separator", |value| {
                validate_separator_text(value, "matrix_row_separator")
            })
        } else {
            Some(", ".to_string())
        };
        let matrix_cell_separator = if table.get("matrix_cell_separator").is_some() {
            self.validated_string(table, "syntax", "matrix_cell_separator", |value| {
                validate_separator_text(value, "matrix_cell_separator")
            })
        } else {
            Some(", ".to_string())
        };
        let equation_list_template = self.optional_template(
            table,
            "syntax",
            "equation_list_template",
            TemplateKind::Named {
                allowed: &["equations"],
                required: &["equations"],
            },
        );
        let quantity_template = self.optional_template(
            table,
            "syntax",
            "quantity_template",
            TemplateKind::Named {
                allowed: &["value", "unit"],
                required: &["value", "unit"],
            },
        );
        let unit_quantity_template = self.optional_template(
            table,
            "syntax",
            "unit_quantity_template",
            TemplateKind::Named {
                allowed: &["unit"],
                required: &["unit"],
            },
        );
        let conversion_template = self.optional_template(
            table,
            "syntax",
            "conversion_template",
            TemplateKind::Named {
                allowed: &["expr", "target"],
                required: &["expr", "target"],
            },
        );
        let conversion_base_template = self.optional_template(
            table,
            "syntax",
            "conversion_base_template",
            TemplateKind::Named {
                allowed: &["expr"],
                required: &["expr"],
            },
        );
        let prime_template = self.optional_template(
            table,
            "syntax",
            "prime_template",
            TemplateKind::Named {
                allowed: &["name", "order", "arg"],
                required: &["name"],
            },
        );
        let ode_template = self.optional_template(
            table,
            "syntax",
            "ode_template",
            TemplateKind::Named {
                allowed: &[
                    "lhs",
                    "rhs",
                    "dependent",
                    "independent",
                    "order",
                    "conditions",
                ],
                required: &["lhs", "rhs", "dependent", "independent"],
            },
        );
        let pde_template = self.optional_template(
            table,
            "syntax",
            "pde_template",
            TemplateKind::Named {
                allowed: &["lhs", "rhs", "dependent", "independents", "order"],
                required: &["lhs", "rhs", "dependent", "independents"],
            },
        );
        let transform_template = self.optional_template(
            table,
            "syntax",
            "transform_template",
            TemplateKind::Named {
                allowed: &["kind", "expr", "source", "target"],
                required: &["expr", "source", "target"],
            },
        );
        let constants = self.parse_constants(table);
        let functions = self.parse_functions(table);
        let units = self.parse_unit_table(table, "units", false);
        let unit_aliases = self.parse_unit_table(table, "unit_aliases", true);
        let unit_prefixes = self.parse_unit_table(table, "unit_prefixes", true);

        if self.errors.len() != errors_before {
            return None;
        }
        Some(SyntaxMapping {
            lowering,
            adapter,
            raw_prefix: raw_prefix?,
            assignment_template: assignment_template?,
            constant_template: constant_template?,
            call_template: call_template?,
            equation_operator: equation_operator?,
            add_operator: add_operator?,
            subtract_operator: subtract_operator?,
            multiply_operator: multiply_operator?,
            divide_operator: divide_operator?,
            exact_divide_operator: exact_divide_operator?,
            power_operator: power_operator?,
            cross_template: cross_template?,
            factorial_template: factorial_template?,
            physical_constant_template: physical_constant_template?,
            derivative_template: derivative_template?,
            integral_indefinite_template: integral_indefinite_template?,
            integral_definite_template: integral_definite_template?,
            limit_template: limit_template?,
            sum_template: sum_template?,
            product_template: product_template?,
            taylor_template: taylor_template?,
            nint_template: nint_template?,
            find_root_template: find_root_template?,
            nsolve_template: nsolve_template?,
            plot_template: plot_template?,
            vector_template: vector_template?,
            matrix_template: matrix_template?,
            matrix_column_template: matrix_column_template?,
            matrix_row_template: matrix_row_template?,
            matrix_row_separator: matrix_row_separator?,
            matrix_cell_separator: matrix_cell_separator?,
            equation_list_template: equation_list_template?,
            quantity_template: quantity_template?,
            unit_quantity_template: unit_quantity_template?,
            conversion_template: conversion_template?,
            conversion_base_template: conversion_base_template?,
            prime_template: prime_template?,
            ode_template: ode_template?,
            pde_template: pde_template?,
            transform_template: transform_template?,
            constants: constants?,
            functions: functions?,
            units: units?,
            unit_aliases: unit_aliases?,
            unit_prefixes: unit_prefixes?,
        })
    }

    fn parse_unit_table(
        &mut self,
        syntax: &Table,
        key: &str,
        aliases: bool,
    ) -> Option<BTreeMap<String, String>> {
        let path = join_path("syntax", key);
        let Some(item) = syntax.get(key) else {
            return Some(BTreeMap::new());
        };
        let Some(table) = item.as_table() else {
            self.push(
                path,
                key_span(syntax, key).or_else(|| item.span()),
                format!("expected `{key}` to be a table"),
            );
            return None;
        };
        let errors_before = self.errors.len();
        let mut keys: Vec<String> = table.iter().map(|(key, _)| key.to_string()).collect();
        keys.sort();
        let mut mappings = BTreeMap::new();
        for token in keys {
            let entry_path = join_path(&path, &token);
            let span =
                key_span(table, &token).or_else(|| table.get(&token).and_then(|item| item.span()));
            if let Err(message) = validate_unit_token(&token) {
                self.push(&entry_path, span, message);
                continue;
            }
            let Some(item) = table.get(&token) else {
                continue;
            };
            match item.as_str() {
                Some(value) => {
                    let result = if aliases {
                        validate_unit_token(value)
                    } else {
                        validate_non_empty_text(value, "unit mapping value")
                    };
                    if let Err(message) = result {
                        self.push(&entry_path, item.span().or(span), message);
                    } else {
                        mappings.insert(token, value.to_string());
                    }
                }
                None => {
                    self.push(
                        &entry_path,
                        item.span().or(span),
                        format!("expected a string for unit mapping `{token}`"),
                    );
                }
            }
        }
        if self.errors.len() == errors_before {
            Some(mappings)
        } else {
            None
        }
    }

    fn parse_constants(&mut self, syntax: &Table) -> Option<BTreeMap<String, String>> {
        let path = "syntax.constants";
        let Some(item) = syntax.get("constants") else {
            self.push(path, syntax.span(), "missing required table `constants`");
            return None;
        };
        let Some(table) = item.as_table() else {
            self.push(
                path,
                key_span(syntax, "constants").or_else(|| item.span()),
                "expected `constants` to be a table",
            );
            return None;
        };
        let errors_before = self.errors.len();
        let mut keys: Vec<String> = table.iter().map(|(key, _)| key.to_string()).collect();
        keys.sort();
        let mut constants = BTreeMap::new();
        for key in keys {
            let entry_path = join_path(path, &key);
            let span =
                key_span(table, &key).or_else(|| table.get(&key).and_then(|item| item.span()));
            if let Err(message) = validate_identifier(&key) {
                self.push(entry_path, span, message);
                continue;
            }
            let Some(item) = table.get(&key) else {
                continue;
            };
            match item.as_str() {
                Some(value) => {
                    if let Err(message) = validate_non_empty_text(value, "constant mapping value") {
                        self.push(entry_path, item.span().or(span), message);
                    } else {
                        constants.insert(key, value.to_string());
                    }
                }
                None => {
                    self.push(
                        entry_path,
                        item.span().or(span),
                        format!("expected a string for constant `{key}`"),
                    );
                }
            }
        }
        if self.errors.len() == errors_before {
            Some(constants)
        } else {
            None
        }
    }

    fn parse_functions(&mut self, syntax: &Table) -> Option<BTreeMap<String, Template>> {
        let path = "syntax.functions";
        let Some(item) = syntax.get("functions") else {
            self.push(path, syntax.span(), "missing required table `functions`");
            return None;
        };
        let Some(table) = item.as_table() else {
            self.push(
                path,
                key_span(syntax, "functions").or_else(|| item.span()),
                "expected `functions` to be a table",
            );
            return None;
        };
        let errors_before = self.errors.len();
        let mut keys: Vec<String> = table.iter().map(|(key, _)| key.to_string()).collect();
        keys.sort();
        let mut functions = BTreeMap::new();
        for key in keys {
            let entry_path = join_path(path, &key);
            let span =
                key_span(table, &key).or_else(|| table.get(&key).and_then(|item| item.span()));
            if let Err(message) = validate_identifier(&key) {
                self.push(entry_path, span, message);
                continue;
            }
            let Some(item) = table.get(&key) else {
                continue;
            };
            match item.as_str() {
                Some(value) => match parse_template(value, TemplateKind::Function) {
                    Ok(template) => {
                        functions.insert(key, template);
                    }
                    Err(message) => {
                        self.push(entry_path, item.span().or(span), message);
                    }
                },
                None => {
                    self.push(
                        entry_path,
                        item.span().or(span),
                        format!("expected a string template for function `{key}`"),
                    );
                }
            }
        }
        if self.errors.len() == errors_before {
            Some(functions)
        } else {
            None
        }
    }
}

fn join_path(parent: &str, key: &str) -> String {
    if parent.is_empty() {
        key.to_string()
    } else {
        format!("{parent}.{key}")
    }
}

fn key_span(table: &Table, key: &str) -> Option<Range<usize>> {
    table.key(key).and_then(|key| key.span())
}

fn line_column(source: &str, offset: usize) -> (usize, usize) {
    let offset = offset.min(source.len());
    let mut line = 1usize;
    let mut column = 1usize;
    for (index, ch) in source.char_indices() {
        if index >= offset {
            break;
        }
        if ch == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }
    (line, column)
}

fn validate_backend_id(value: &str) -> Result<(), String> {
    if !crate::cas::is_valid_custom_slug(value) {
        return Err(format!(
            "invalid backend id `{value}`: must be a lowercase slug matching [a-z0-9_]+ (1-48 characters)"
        ));
    }
    Ok(())
}

fn validate_override_key(value: &str) -> Result<(), String> {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return Err("override_key must not be empty".to_string());
    };
    if !first.is_ascii_lowercase()
        || !chars.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')
    {
        return Err(format!(
            "invalid override_key `{value}`: must match [a-z][a-z0-9_]*"
        ));
    }
    Ok(())
}

fn validate_env_key(value: &str) -> Result<(), String> {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return Err("environment variable name must not be empty".to_string());
    };
    if !(first.is_ascii_alphabetic() || first == '_')
        || !chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return Err(format!(
            "invalid environment variable name `{value}`: must match [A-Za-z_][A-Za-z0-9_]*"
        ));
    }
    Ok(())
}

fn validate_env_value(value: &str) -> Result<(), String> {
    if value.chars().any(|ch| ch == '\0' || ch.is_control()) {
        return Err("environment variable value must not contain control characters".to_string());
    }
    Ok(())
}

fn validate_catalog_slug(value: &str) -> Result<(), String> {
    if !crate::cas::is_valid_custom_slug(value) {
        return Err(format!(
            "invalid catalog slug `{value}`: must match [a-z0-9_]+ (1-48 characters)"
        ));
    }
    Ok(())
}

fn validate_catalog_category(value: &str) -> Result<(), String> {
    match value {
        "mathematical" | "physical" => Ok(()),
        other => Err(format!(
            "invalid catalog constant category `{other}`; expected `mathematical` or `physical`"
        )),
    }
}

fn validate_external_catalog_path(value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err("catalog path must not be empty".to_string());
    }
    if value.chars().any(|ch| ch == '\0' || ch.is_control()) {
        return Err("catalog path must not contain control characters".to_string());
    }
    let path = Path::new(value);
    if path.is_absolute() {
        return Err(format!(
            "catalog path `{value}` must be relative to the manifest directory"
        ));
    }
    if path.components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_) | Component::CurDir
        )
    }) {
        return Err(format!(
            "catalog path `{value}` must not contain current, parent, or root path components"
        ));
    }
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("toml") | Some("json") => Ok(()),
        _ => Err(format!(
            "catalog path `{value}` must end with `.toml` or `.json`"
        )),
    }
}

fn parse_oneshot_input(value: &str) -> Result<OneshotInputMode, String> {
    match value {
        "stdin" => Ok(OneshotInputMode::Stdin),
        "arg" => Ok(OneshotInputMode::Arg),
        other => Err(format!(
            "unsupported oneshot input mode `{other}`; expected `stdin` or `arg`"
        )),
    }
}

fn parse_line_endings(value: &str) -> Result<OneshotLineEndings, String> {
    match value {
        "lf" => Ok(OneshotLineEndings::Lf),
        "crlf" => Ok(OneshotLineEndings::Crlf),
        "none" => Ok(OneshotLineEndings::None),
        other => Err(format!(
            "unsupported line_endings `{other}`; expected `lf`, `crlf`, or `none`"
        )),
    }
}

fn parse_framing_kind(value: &str) -> Result<(), String> {
    match value {
        "whole_stdout" | "last_line" | "markers" => Ok(()),
        other => Err(format!(
            "unsupported output_framing `{other}`; expected `whole_stdout`, `last_line`, or `markers`"
        )),
    }
}

fn parse_output_rule_kind(value: &str) -> Result<(), String> {
    match value {
        "trim" | "strip_prefix" | "strip_suffix" | "replace" | "regex_replace" => Ok(()),
        other => Err(format!(
            "unsupported output rule kind `{other}`; expected trim, strip_prefix, strip_suffix, replace, or regex_replace"
        )),
    }
}

fn validate_working_dir(value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err("working_dir must not be empty".to_string());
    }
    if value.chars().any(|ch| ch == '\0' || ch.is_control()) {
        return Err("working_dir must not contain control characters".to_string());
    }
    let path = Path::new(value);
    if path.is_absolute() {
        return Err(format!(
            "working_dir `{value}` must be relative to the manifest directory"
        ));
    }
    if path.components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_) | Component::CurDir
        )
    }) {
        return Err(format!(
            "working_dir `{value}` must not contain current, parent, or root path components"
        ));
    }
    Ok(())
}

fn validate_placeholder_template(value: &str, placeholder: &str) -> Result<usize, String> {
    if value.is_empty() {
        return Err("template argument must not be empty".to_string());
    }
    if value.chars().any(|ch| ch == '\0' || ch.is_control()) {
        return Err("template argument must not contain control characters".to_string());
    }
    if value.contains('`') || value.contains("$(") || value.contains("${") {
        return Err(
            "shell interpolation (`$(`/`${`/backticks) is not supported in one-shot templates"
                .to_string(),
        );
    }
    let mut count = 0usize;
    let chars: Vec<char> = value.chars().collect();
    let mut index = 0usize;
    while index < chars.len() {
        match chars[index] {
            '{' => {
                let Some(relative_end) = chars[index + 1..].iter().position(|ch| *ch == '}') else {
                    return Err(format!(
                        "unclosed `{{` in template `{value}`; expected `{{{placeholder}}}`"
                    ));
                };
                let end = index + 1 + relative_end;
                let name: String = chars[index + 1..end].iter().collect();
                if name != placeholder {
                    return Err(format!(
                        "unknown template placeholder `{{{name}}}`; expected `{{{placeholder}}}`"
                    ));
                }
                count += 1;
                index = end + 1;
            }
            '}' => {
                return Err(format!(
                    "unexpected `}}` in template `{value}`; expected `{{{placeholder}}}`"
                ));
            }
            _ => index += 1,
        }
    }
    Ok(count)
}

fn parse_discovery_mode(value: &str) -> Result<DiscoveryMode, String> {
    match value {
        "python_probe" => Ok(DiscoveryMode::PythonProbe),
        "direct" => Ok(DiscoveryMode::Direct),
        other => Err(format!(
            "unsupported discovery mode `{other}`; expected `python_probe` or `direct`"
        )),
    }
}

fn parse_version_source(value: &str) -> Result<VersionSource, String> {
    match value {
        "stdout" => Ok(VersionSource::Stdout),
        "stderr" => Ok(VersionSource::Stderr),
        "both" => Ok(VersionSource::Both),
        other => Err(format!(
            "invalid version_source `{other}`; expected `stdout`, `stderr`, or `both`"
        )),
    }
}

fn parse_catalog_kind(value: &str) -> Result<CatalogKind, String> {
    match value {
        "worker" => Ok(CatalogKind::Worker),
        "none" => Ok(CatalogKind::None),
        "inline" => Ok(CatalogKind::Inline),
        "qalculate" => Ok(CatalogKind::Qalculate),
        "external" => Ok(CatalogKind::External),
        other => Err(format!(
            "unsupported catalog kind `{other}`; expected `worker`, `none`, `inline`, `qalculate`, or `external`"
        )),
    }
}

fn parse_lowering_kind(value: &str) -> Result<LoweringKind, String> {
    match value {
        "manifest" => Ok(LoweringKind::Manifest),
        "builtin_adapter" => Ok(LoweringKind::BuiltinAdapter),
        other => Err(format!(
            "unsupported lowering `{other}`; expected `manifest` or `builtin_adapter`"
        )),
    }
}

fn parse_builtin_adapter(value: &str) -> Result<BuiltinAdapter, String> {
    match value {
        "sage" => Ok(BuiltinAdapter::Sage),
        "sympy" => Ok(BuiltinAdapter::SymPy),
        "maxima" => Ok(BuiltinAdapter::Maxima),
        "qalculate" => Ok(BuiltinAdapter::Qalculate),
        "pari_gp" => Ok(BuiltinAdapter::PariGp),
        other => Err(format!(
            "invalid built-in lowering adapter `{other}`; expected `sage`, `sympy`, `maxima`, `qalculate`, or `pari_gp`"
        )),
    }
}

fn validate_thread_prefix(value: &str) -> Result<(), String> {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return Err("thread_prefix must not be empty".to_string());
    };
    if !first.is_ascii_alphanumeric()
        || !chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return Err(format!(
            "invalid thread_prefix `{value}`: must match [A-Za-z0-9][A-Za-z0-9_-]*"
        ));
    }
    Ok(())
}

fn validate_non_empty_text(value: &str, field: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err(format!("{field} must not be empty"));
    }
    if value.chars().any(|ch| ch == '\0' || ch.is_control()) {
        return Err(format!("{field} must not contain control characters"));
    }
    Ok(())
}

fn validate_separator_text(value: &str, field: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err(format!("{field} must not be empty"));
    }
    if value.chars().any(|ch| ch == '\0' || ch.is_control()) {
        return Err(format!("{field} must not contain control characters"));
    }
    Ok(())
}

fn validate_raw_prefix(value: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err("raw_prefix must not be empty".to_string());
    }
    if value
        .chars()
        .any(|ch| ch.is_whitespace() || ch.is_control() || matches!(ch, '{' | '}'))
    {
        return Err(format!(
            "invalid raw_prefix `{value}`: must not contain whitespace, control characters, or template braces"
        ));
    }
    Ok(())
}

fn validate_operator(value: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err("operator must not be empty".to_string());
    }
    if value.chars().any(|ch| {
        ch.is_whitespace()
            || ch.is_control()
            || ch.is_alphanumeric()
            || matches!(ch, '{' | '}' | '\'' | '"' | '(' | ')' | '[' | ']' | ',')
    }) {
        return Err(format!(
            "invalid operator `{value}`: must be symbolic characters without whitespace, letters, digits, quotes, or template braces"
        ));
    }
    Ok(())
}

fn validate_identifier(value: &str) -> Result<(), String> {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return Err("mapping key must not be empty".to_string());
    };
    if !(first.is_ascii_alphabetic() || first == '_')
        || !chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return Err(format!(
            "invalid friendly identifier `{value}`: must match [A-Za-z_][A-Za-z0-9_]*"
        ));
    }
    Ok(())
}

fn validate_unit_token(value: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err("unit token must not be empty".to_string());
    }
    if value
        .chars()
        .any(|ch| ch.is_whitespace() || ch.is_control() || matches!(ch, '{' | '}'))
    {
        return Err(format!(
            "invalid unit token `{value}`: must not contain whitespace, control characters, or template braces"
        ));
    }
    Ok(())
}

fn validate_script_path(value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err("script path must not be empty".to_string());
    }
    if value.chars().any(|ch| ch == '\0' || ch.is_control()) {
        return Err("script path must not contain control characters".to_string());
    }
    let path = Path::new(value);
    if path.is_absolute() {
        return Err(format!("script path `{value}` must be a relative path"));
    }
    if path.components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_) | Component::CurDir
        )
    }) {
        return Err(format!(
            "script path `{value}` must not contain current, parent, or root path components"
        ));
    }
    Ok(())
}

fn parse_cancellation_strategy(value: &str) -> Result<CancellationStrategy, String> {
    match value {
        "kill_and_replay" => Ok(CancellationStrategy::KillAndReplay),
        "none" => Ok(CancellationStrategy::None),
        other => Err(format!(
            "invalid cancellation_strategy `{other}`; expected `kill_and_replay` or `none`"
        )),
    }
}

/// Whether a friendly expression is statically exact rational/integer
/// arithmetic for `exact_divide_operator` selection.
///
/// Integer literals and unary sign are exact. Binary `+`, `-`, `*`, implicit
/// multiplication, and `/` are exact when both operands are exact; `^` is exact
/// when its base is exact and its exponent is a nonnegative integer literal.
/// Decimal/exponent literals, identifiers (including mapped constants such as
/// `pi`), function calls, factorials, matrices/vectors, and all other
/// constructs are conservatively non-exact and keep `divide_operator`.
fn expr_is_statically_exact(expr: &Expr) -> bool {
    match expr {
        Expr::Number { value, .. } => is_integer_literal(value),
        Expr::Unary { expr, .. } => expr_is_statically_exact(expr),
        Expr::Binary { op, lhs, rhs, .. } => match op {
            BinaryOp::Add
            | BinaryOp::Sub
            | BinaryOp::Mul
            | BinaryOp::ImplicitMul
            | BinaryOp::Div => expr_is_statically_exact(lhs) && expr_is_statically_exact(rhs),
            BinaryOp::Pow => {
                expr_is_statically_exact(lhs)
                    && matches!(rhs.as_ref(), Expr::Number { value, .. } if is_integer_literal(value))
            }
            BinaryOp::Cross => false,
        },
        _ => false,
    }
}

fn is_integer_literal(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn normalize_number_literal(value: &str) -> String {
    let split = value.find(['.', 'e', 'E']).unwrap_or(value.len());
    let (integer_part, suffix) = value.split_at(split);
    if integer_part.is_empty() {
        return format!("0{value}");
    }
    if !integer_part.bytes().all(|byte| byte.is_ascii_digit()) {
        return value.to_string();
    }
    let trimmed = integer_part.trim_start_matches('0');
    let integer_part = if trimmed.is_empty() { "0" } else { trimmed };
    format!("{integer_part}{suffix}")
}

const PREC_ADD: u8 = 1;
const PREC_MUL: u8 = 2;
const PREC_UNARY: u8 = 3;
const PREC_POW: u8 = 4;
const PREC_ATOM: u8 = 5;

fn precedence(expr: &Expr) -> u8 {
    match expr {
        Expr::Binary { op, .. } => match op {
            BinaryOp::Add | BinaryOp::Sub => PREC_ADD,
            BinaryOp::Mul | BinaryOp::ImplicitMul | BinaryOp::Div | BinaryOp::Cross => PREC_MUL,
            BinaryOp::Pow => PREC_POW,
        },
        Expr::Unary { .. } => PREC_UNARY,
        Expr::Equation { .. } | Expr::Conversion { .. } => 0,
        Expr::Number { .. }
        | Expr::Ident { .. }
        | Expr::PhysicalConstant { .. }
        | Expr::Call { .. }
        | Expr::Factorial { .. }
        | Expr::Integral { .. }
        | Expr::Derivative { .. }
        | Expr::Limit { .. }
        | Expr::SumProduct { .. }
        | Expr::Plot { .. }
        | Expr::Taylor { .. }
        | Expr::NInt { .. }
        | Expr::FindRoot { .. }
        | Expr::NSolve { .. }
        | Expr::Vector { .. }
        | Expr::Matrix { .. }
        | Expr::EquationList { .. }
        | Expr::Prime { .. }
        | Expr::Ode { .. }
        | Expr::Pde { .. }
        | Expr::Transform { .. }
        | Expr::Quantity { .. }
        | Expr::UnitQuantity { .. } => PREC_ATOM,
    }
}

#[cfg(test)]
#[path = "manifest_tests.rs"]
mod tests;
