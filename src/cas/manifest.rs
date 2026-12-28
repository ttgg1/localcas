//! Declarative TOML backend manifests: schema, validation, loading, and pure
//! manifest-driven lowering.
//!
//! A manifest is a self-contained, offline description of a local CAS backend:
//! metadata, interpreter discovery/probe settings, worker protocol config,
//! capability table, and a syntax/lowering mapping. Loading is pure: it never
//! starts workers, runs scripts, or touches the network. Built-in manifests for
//! SageMath, SymPy, Maxima, Qalculate!, and PARI/GP live under
//! `src/cas/manifests/` as canonical schema examples; existing runtime lowering
//! remains the default.
//!
//! Schema v1 `[discovery]` mirrors the generic [`WorkerSpec`](crate::cas::worker::WorkerSpec)
//! Python probe, proxy interpreter candidates, and error templates. Backend
//! custom discovery hooks (for example Maxima's separate `maxima --version`
//! executable validation and PARI/GP's `gp --version` validation before Python
//! proxy discovery) are runtime-only and cannot be expressed as data in this
//! schema version; runtime discovery stays authoritative.
//!
//! # Schema version 1
//!
//! Every manifest requires `schema_version = 1` and these tables:
//!
//! - `[backend]`: `id` (lowercase slug), `display_name`, `raw_code_label`,
//!   `thread_prefix`.
//! - `[discovery]`: `probe` Python snippet, ordered
//!   `[[discovery.candidates]]` tables with `program` and optional `args`, plus
//!   `missing_interpreter_error` (`{failures}` placeholder) and
//!   `discovery_error` (`{err}` placeholder) templates.
//! - `[worker]`: `protocol = "json_lines"`, `startup_timeout_secs`, `args`,
//!   and exactly one entry point: relative `embedded_script`,
//!   `external_script`, or a non-empty `command` string array.
//! - `[capabilities]`: every [`BackendFeature`] snake_case key as a boolean plus
//!   `cancellation_strategy` (`"kill_and_replay"` or `"none"`).
//! - `[syntax]`: `raw_prefix`, operator spellings (`equation_operator`,
//!   `add_operator`, `subtract_operator`, `multiply_operator`,
//!   `divide_operator`, `power_operator`), structural templates
//!   (`assignment_template`, `constant_template`, `call_template`,
//!   `cross_template`, `factorial_template`,
//!   `physical_constant_template`), and the `[syntax.constants]` and
//!   `[syntax.functions]` mapping tables. Function values are either templates
//!   using `{args}`/positional placeholders (`{0}`, `{1}`, ...) or a bare
//!   callee identifier rendered through `call_template`.
//!
//! Unknown keys at every level are rejected so typos fail loudly. Validation
//! also rejects control characters in template sources and rejects `./`
//! (`Component::CurDir`) path segments in relative `embedded_script` entries.
//! Validation diagnostics carry the TOML path plus line/column when the parser
//! provides a span.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::Range;
use std::path::{Component, Path, PathBuf};

use toml_edit::{Document, Table};

use crate::cas::lowering::{parse_and_preview, LoweredCalculation};
use crate::cas::{
    BackendCapabilities, BackendDescriptor, BackendFeature, BackendId, CancellationStrategy,
};
use crate::mathlang::ast::{BinaryOp, Calculation, Expr, UnaryOp};
use crate::mathlang::diagnostics::{Diagnostic, Span};
use crate::mathlang::CalculationKind;

/// Current stable manifest schema version.
pub const SCHEMA_VERSION: u32 = 1;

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

const ROOT_KEYS: &[&str] = &[
    "schema_version",
    "backend",
    "discovery",
    "worker",
    "capabilities",
    "syntax",
];
const BACKEND_KEYS: &[&str] = &["id", "display_name", "raw_code_label", "thread_prefix"];
const DISCOVERY_KEYS: &[&str] = &[
    "probe",
    "candidates",
    "missing_interpreter_error",
    "discovery_error",
];
const CANDIDATE_KEYS: &[&str] = &["program", "args"];
const WORKER_KEYS: &[&str] = &[
    "protocol",
    "startup_timeout_secs",
    "args",
    "embedded_script",
    "external_script",
    "command",
];
const SYNTAX_KEYS: &[&str] = &[
    "raw_prefix",
    "assignment_template",
    "constant_template",
    "call_template",
    "equation_operator",
    "add_operator",
    "subtract_operator",
    "multiply_operator",
    "divide_operator",
    "power_operator",
    "cross_template",
    "factorial_template",
    "physical_constant_template",
    "constants",
    "functions",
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

/// Validated backend metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendMetadata {
    pub id: String,
    pub display_name: String,
    pub raw_code_label: String,
    pub thread_prefix: String,
}

/// One ordered interpreter candidate from a manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestCandidate {
    pub program: String,
    pub args: Vec<String>,
}

/// Interpreter discovery and probe settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryConfig {
    pub probe: String,
    pub candidates: Vec<ManifestCandidate>,
    pub missing_interpreter_error: Template,
    pub discovery_error: Template,
}

/// Supported worker wire protocols.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkerProtocol {
    JsonLines,
}

impl WorkerProtocol {
    pub const fn as_str(self) -> &'static str {
        match self {
            WorkerProtocol::JsonLines => "json_lines",
        }
    }
}

/// Where the worker entry point comes from. Loading never resolves or executes
/// these paths; they are metadata/config for a backend launcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkerEntryPoint {
    EmbeddedScript(String),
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

    /// Materialize runtime capability metadata for a built-in backend id.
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
    pub raw_prefix: String,
    pub assignment_template: Template,
    pub constant_template: Template,
    pub call_template: Template,
    pub equation_operator: String,
    pub add_operator: String,
    pub subtract_operator: String,
    pub multiply_operator: String,
    pub divide_operator: String,
    pub power_operator: String,
    pub cross_template: Template,
    pub factorial_template: Template,
    pub physical_constant_template: Template,
    pub constants: BTreeMap<String, String>,
    pub functions: BTreeMap<String, Template>,
}

/// One fully validated backend manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendManifest {
    pub schema_version: u32,
    pub backend: BackendMetadata,
    pub discovery: DiscoveryConfig,
    pub worker: WorkerConfig,
    pub capabilities: ManifestCapabilities,
    pub syntax: SyntaxMapping,
}

impl BackendManifest {
    pub fn backend_id(&self) -> Option<BackendId> {
        BackendId::from_stable_id(&self.backend.id)
    }

    /// Check metadata, capability table, and cancellation strategy against a
    /// runtime descriptor.
    pub fn descriptor_matches(&self, descriptor: &BackendDescriptor) -> bool {
        self.backend_id() == Some(descriptor.id)
            && self.backend.display_name == descriptor.display_name
            && self.capabilities.matches(&descriptor.capabilities)
    }
}

/// Load and validate the canonical built-in manifests.
pub fn builtin_manifests() -> Result<Vec<BackendManifest>, Vec<ManifestError>> {
    let sage = load_manifest(SAGE_MANIFEST_TOML)?;
    let sympy = load_manifest(SYMPY_MANIFEST_TOML)?;
    let maxima = load_manifest(MAXIMA_MANIFEST_TOML)?;
    let qalculate = load_manifest(QALCULATE_MANIFEST_TOML)?;
    let pari_gp = load_manifest(PARI_GP_MANIFEST_TOML)?;
    Ok(vec![sage, sympy, maxima, qalculate, pari_gp])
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
    let syntax = validator.parse_syntax(root);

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
                syntax,
            });
        }
    }
    Err(validator.errors)
}

/// Load and validate one manifest file.
pub fn load_manifest_file(path: &Path) -> Result<BackendManifest, ManifestFileError> {
    match std::fs::read_to_string(path) {
        Ok(source) => load_manifest(&source).map_err(|errors| ManifestFileError {
            file: path.to_path_buf(),
            errors,
        }),
        Err(err) => Err(ManifestFileError {
            file: path.to_path_buf(),
            errors: vec![ManifestError {
                path: String::new(),
                line: None,
                column: None,
                message: format!("failed to read manifest file: {err}"),
            }],
        }),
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

    /// Lower one friendly input string using this manifest's syntax mapping.
    pub fn lower(&self, input: &str) -> Result<LoweredCalculation, Vec<Diagnostic>> {
        let trimmed = input.trim();
        let prefix = &self.manifest.syntax.raw_prefix;
        if trimmed.starts_with(prefix) {
            if !self.manifest.capabilities.supports(BackendFeature::RawCode) {
                return Err(vec![self.unsupported_feature(
                    BackendFeature::RawCode,
                    Span::new(0, trimmed.len()),
                    &format!("raw prefix `{prefix}`"),
                )]);
            }
            let code = trimmed[prefix.len()..].trim();
            if code.is_empty() {
                return Err(vec![Diagnostic {
                    span: Span::new(0, trimmed.len()),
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
                let code = self.lower_expr(expr)?;
                Ok(LoweredCalculation {
                    input,
                    latex,
                    display: code.clone(),
                    code,
                    kind: CalculationKind::Expression,
                })
            }
            Calculation::Assignment { name, value, .. } => {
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
                    "unsupported by {} backend: raw input must start with the configured manifest raw_prefix `{}`",
                    self.manifest.backend.display_name,
                    self.manifest.syntax.raw_prefix
                ),
                hint: Some(format!(
                    "prefix raw input with `{}` or select a backend that supports this prefix",
                    self.manifest.syntax.raw_prefix
                )),
            }),
        }
    }

    fn lower_expr(&self, expr: &Expr) -> Result<String, Diagnostic> {
        match expr {
            Expr::Number { value, .. } => Ok(normalize_number_literal(value)),
            Expr::Ident { name, .. } => Ok(self
                .manifest
                .syntax
                .constants
                .get(name)
                .cloned()
                .unwrap_or_else(|| name.clone())),
            Expr::PhysicalConstant { name, span } => self.render_named_template(
                &self.manifest.syntax.physical_constant_template,
                &[("name", name)],
                *span,
                "physical constant",
            ),
            Expr::Unary { op, expr, .. } => {
                let inner = self.maybe_paren(expr, PREC_UNARY)?;
                match op {
                    UnaryOp::Neg => Ok(format!("-{inner}")),
                    UnaryOp::Pos => Ok(format!("+{inner}")),
                }
            }
            Expr::Binary { op, lhs, rhs, .. } => self.binary_to_code(*op, lhs, rhs),
            Expr::Call { name, args, span } => self.call_to_code(name, args, *span),
            Expr::Factorial { expr, span } => {
                let inner = self.lower_expr(expr)?;
                self.render_named_template(
                    &self.manifest.syntax.factorial_template,
                    &[("expr", &inner)],
                    *span,
                    "factorial",
                )
            }
            Expr::Equation { lhs, rhs, .. } => Ok(format!(
                "{}{}{}",
                self.lower_expr(lhs)?,
                self.manifest.syntax.equation_operator,
                self.lower_expr(rhs)?
            )),
            Expr::Integral { span, .. } => Err(self.unsupported_expr(*span, "integrals")),
            Expr::Derivative { span, .. } => Err(self.unsupported_expr(*span, "derivatives")),
            Expr::Limit { span, .. } => Err(self.unsupported_expr(*span, "limits")),
            Expr::SumProduct { span, .. } => Err(self.unsupported_expr(*span, "sums and products")),
            Expr::Plot { span, .. } => Err(self.unsupported_expr(*span, "plots")),
            Expr::Taylor { span, .. } => Err(self.unsupported_expr(*span, "Taylor expansions")),
            Expr::NInt { span, .. } => Err(self.unsupported_expr(*span, "numeric integrals")),
            Expr::FindRoot { span, .. } => Err(self.unsupported_expr(*span, "find_root")),
            Expr::NSolve { span, .. } => Err(self.unsupported_expr(*span, "nsolve")),
            Expr::Vector { span, .. } => Err(self.unsupported_expr(*span, "vectors")),
            Expr::Matrix { span, .. } => Err(self.unsupported_expr(*span, "matrices")),
            Expr::EquationList { span, .. } => Err(self.unsupported_expr(*span, "equation lists")),
            Expr::Prime { span, .. } => {
                Err(self.unsupported_expr(*span, "ODE derivative notation"))
            }
            Expr::Ode { span, .. } => Err(self.unsupported_expr(*span, "differential equations")),
            Expr::Pde { span, .. } => {
                Err(self.unsupported_expr(*span, "partial differential equations"))
            }
            Expr::Transform { span, .. } => {
                Err(self.unsupported_expr(*span, "integral transforms"))
            }
            Expr::Quantity { span, .. } => {
                Err(self.unsupported_expr(*span, "units and quantities"))
            }
            Expr::UnitQuantity { span, .. } => Err(self.unsupported_expr(*span, "unit quantities")),
            Expr::Conversion { span, .. } => Err(self.unsupported_expr(*span, "unit conversions")),
        }
    }

    fn binary_to_code(&self, op: BinaryOp, lhs: &Expr, rhs: &Expr) -> Result<String, Diagnostic> {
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
                let rhs_rendered = if precedence(rhs) <= PREC_MUL {
                    format!("({})", self.lower_expr(rhs)?)
                } else {
                    self.lower_expr(rhs)?
                };
                Ok(format!(
                    "{}{}{}",
                    self.maybe_paren(lhs, PREC_MUL)?,
                    syntax.divide_operator,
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
        let Some(template) = self.manifest.syntax.functions.get(name) else {
            return Err(Diagnostic {
                span,
                message: format!(
                    "unsupported by {} backend: function `{name}` is not mapped in the backend manifest",
                    self.manifest.backend.display_name
                ),
                hint: Some(format!(
                    "add `{name}` to `[syntax.functions]` in the {} manifest",
                    self.manifest.backend.display_name
                )),
            });
        };
        let mut rendered_args = Vec::with_capacity(args.len());
        for arg in args {
            rendered_args.push(self.lower_expr(arg)?);
        }
        if template.has_placeholders() {
            template
                .render_function(&rendered_args)
                .map_err(|message| Diagnostic {
                    span,
                    message: format!(
                        "backend manifest error for {}: {message}",
                        self.manifest.backend.display_name
                    ),
                    hint: Some(
                        "fix the function template placeholders in the backend manifest"
                            .to_string(),
                    ),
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

    fn unsupported_expr(&self, span: Span, construct: &str) -> Diagnostic {
        Diagnostic {
            span,
            message: format!(
                "unsupported by {} backend: {construct} are not mapped by the backend manifest",
                self.manifest.backend.display_name
            ),
            hint: Some(
                "extend the manifest syntax mapping or select a backend that supports this construct"
                    .to_string(),
            ),
        }
    }

    fn unsupported_feature(&self, feature: BackendFeature, span: Span, detail: &str) -> Diagnostic {
        Diagnostic {
            span,
            message: format!(
                "unsupported by {} backend: {} ({detail}); enable it in the manifest capability table or select another backend.",
                self.manifest.backend.display_name,
                feature.label()
            ),
            hint: Some(
                "update the backend manifest capability table or select a backend that supports this feature"
                    .to_string(),
            ),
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
        let raw_code_label = self.validated_string(table, "backend", "raw_code_label", |value| {
            validate_non_empty_text(value, "raw_code_label")
        });
        let thread_prefix =
            self.validated_string(table, "backend", "thread_prefix", validate_thread_prefix);

        if self.errors.len() != errors_before {
            return None;
        }
        Some(BackendMetadata {
            id: id?,
            display_name: display_name?,
            raw_code_label: raw_code_label?,
            thread_prefix: thread_prefix?,
        })
    }

    fn parse_discovery(&mut self, root: &Table) -> Option<DiscoveryConfig> {
        let table = self.require_table(root, "", "discovery")?;
        let errors_before = self.errors.len();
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

        if self.errors.len() != errors_before {
            return None;
        }
        Some(DiscoveryConfig {
            probe: probe?,
            candidates: candidates?,
            missing_interpreter_error: missing_interpreter_error?,
            discovery_error: discovery_error?,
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
                if value == "json_lines" {
                    Ok(())
                } else {
                    Err(format!(
                        "unsupported worker protocol `{value}`; expected `json_lines`"
                    ))
                }
            })
            .and_then(|value| {
                if value == "json_lines" {
                    Some(WorkerProtocol::JsonLines)
                } else {
                    None
                }
            });
        let startup_timeout_secs = self
            .validated_integer(table, "worker", "startup_timeout_secs", |value| {
                if value > 0 {
                    Ok(())
                } else {
                    Err("startup_timeout_secs must be a positive integer".to_string())
                }
            })
            .and_then(|value| u64::try_from(value).ok());
        let args = self.require_string_array(table, "worker", "args");

        let entry_keys = ["embedded_script", "external_script", "command"];
        let present: Vec<&str> = entry_keys
            .iter()
            .copied()
            .filter(|key| table.get(key).is_some())
            .collect();
        let entry_point = if present.is_empty() {
            self.push(
                "worker",
                table.span(),
                "missing worker entry point: set exactly one of `embedded_script`, `external_script`, or `command`",
            );
            None
        } else if present.len() > 1 {
            self.push(
                "worker",
                table.span(),
                format!(
                    "ambiguous worker entry point: set exactly one of `embedded_script`, `external_script`, or `command` (found {})",
                    present.join(", ")
                ),
            );
            None
        } else {
            match present[0] {
                "embedded_script" => self
                    .validated_string(table, "worker", "embedded_script", validate_embedded_script)
                    .map(WorkerEntryPoint::EmbeddedScript),
                "external_script" => self
                    .validated_string(table, "worker", "external_script", |value| {
                        validate_non_empty_text(value, "external_script")
                    })
                    .map(WorkerEntryPoint::ExternalScript),
                "command" => self.parse_worker_command(table),
                _ => None,
            }
        };

        if self.errors.len() != errors_before {
            return None;
        }
        Some(WorkerConfig {
            protocol: protocol?,
            entry_point: entry_point?,
            startup_timeout_secs: startup_timeout_secs?,
            args: args?,
        })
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
        if self.errors.len() == errors_before {
            Some(WorkerEntryPoint::Command(command))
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

    fn parse_syntax(&mut self, root: &Table) -> Option<SyntaxMapping> {
        let table = self.require_table(root, "", "syntax")?;
        let errors_before = self.errors.len();
        self.reject_unknown_keys(table, "syntax", SYNTAX_KEYS);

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
        let constants = self.parse_constants(table);
        let functions = self.parse_functions(table);

        if self.errors.len() != errors_before {
            return None;
        }
        Some(SyntaxMapping {
            raw_prefix: raw_prefix?,
            assignment_template: assignment_template?,
            constant_template: constant_template?,
            call_template: call_template?,
            equation_operator: equation_operator?,
            add_operator: add_operator?,
            subtract_operator: subtract_operator?,
            multiply_operator: multiply_operator?,
            divide_operator: divide_operator?,
            power_operator: power_operator?,
            cross_template: cross_template?,
            factorial_template: factorial_template?,
            physical_constant_template: physical_constant_template?,
            constants: constants?,
            functions: functions?,
        })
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
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return Err("backend id must not be empty".to_string());
    };
    if !first.is_ascii_lowercase()
        || !chars.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-' || ch == '_')
    {
        return Err(format!(
            "invalid backend id `{value}`: must be a lowercase slug matching [a-z][a-z0-9_-]*"
        ));
    }
    Ok(())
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

fn validate_embedded_script(value: &str) -> Result<(), String> {
    validate_non_empty_text(value, "embedded_script")?;
    let path = Path::new(value);
    if path.is_absolute() {
        return Err(format!("embedded_script `{value}` must be a relative path"));
    }
    if path.components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_) | Component::CurDir
        )
    }) {
        return Err(format!(
            "embedded_script `{value}` must not contain current, parent, or root path components"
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
