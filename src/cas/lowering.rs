//! Backend-neutral lowering seam.
//!
//! Friendly input is parsed once with the shared parser and LaTeX preview.
//! Each backend lowering converts the parsed calculation into that backend's
//! execution code while keeping the neutral preview metadata.

use std::collections::BTreeMap;

use crate::mathlang::ast::Calculation;
use crate::mathlang::diagnostics::Diagnostic;
use crate::mathlang::latex::calculation_to_latex;
use crate::mathlang::{CalculationKind, CompiledCalculation};

use super::{BackendId, BackendRequest, EvalKind, PlotStyle};

/// Backend-neutral result of parsing and lowering one friendly input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoweredCalculation {
    pub input: String,
    pub latex: Option<String>,
    pub display: String,
    pub code: String,
    pub kind: CalculationKind,
}

impl LoweredCalculation {
    /// Adapt the existing Sage-friendly compile result without changing its
    /// fields or lowering output.
    pub fn from_compiled(compiled: CompiledCalculation) -> Self {
        Self {
            input: compiled.input,
            latex: compiled.latex,
            display: compiled.sage_display,
            code: compiled.sage_code,
            kind: compiled.kind,
        }
    }
}

/// Pure backend lowering contract. Implementations must not spawn workers or
/// touch UI state; the app dispatches lowering by active backend.
pub trait BackendLowering: Send + Sync {
    fn id(&self) -> BackendId;

    fn lower(&self, input: &str) -> Result<LoweredCalculation, Vec<Diagnostic>>;
}

/// Shared neutral parsing and LaTeX preview used by all backend lowerings.
///
/// Returns the parsed calculation, its LaTeX preview, and the trimmed input.
pub fn parse_and_preview(
    input: &str,
) -> Result<(Calculation, Option<String>, String), Vec<Diagnostic>> {
    let calculation = crate::mathlang::parse(input)?;
    let latex = calculation_to_latex(&calculation);
    let trimmed_input = input.trim().to_string();
    Ok((calculation, latex, trimmed_input))
}

/// Default localcas backend lowering using the existing friendly-to-Sage
/// compilation path.
#[derive(Debug, Clone, Copy, Default)]
pub struct SageLowering;

impl SageLowering {
    pub const fn new() -> Self {
        Self
    }
}

impl BackendLowering for SageLowering {
    fn id(&self) -> BackendId {
        BackendId::Sage
    }

    fn lower(&self, input: &str) -> Result<LoweredCalculation, Vec<Diagnostic>> {
        crate::mathlang::compile(input).map(LoweredCalculation::from_compiled)
    }
}

/// SymPy backend lowering: shared friendly parse/LaTeX preview plus explicit
/// SymPy call generation and capability diagnostics.
#[derive(Debug, Clone, Copy, Default)]
pub struct SymPyLowering;

impl SymPyLowering {
    pub const fn new() -> Self {
        Self
    }
}

impl BackendLowering for SymPyLowering {
    fn id(&self) -> BackendId {
        BackendId::SymPy
    }

    fn lower(&self, input: &str) -> Result<LoweredCalculation, Vec<Diagnostic>> {
        let (calculation, latex, input) = parse_and_preview(input)?;
        let (display, code, kind) = crate::mathlang::sympy::calculation_to_sympy(&calculation)
            .map_err(|diagnostic| vec![diagnostic])?;
        Ok(LoweredCalculation {
            input,
            latex,
            display,
            code,
            kind,
        })
    }
}

/// Maxima backend lowering: shared friendly parse/LaTeX preview plus explicit
/// Maxima call generation and capability diagnostics.
#[derive(Debug, Clone, Copy, Default)]
pub struct MaximaLowering;

impl MaximaLowering {
    pub const fn new() -> Self {
        Self
    }
}

impl BackendLowering for MaximaLowering {
    fn id(&self) -> BackendId {
        BackendId::Maxima
    }

    fn lower(&self, input: &str) -> Result<LoweredCalculation, Vec<Diagnostic>> {
        let (calculation, latex, input) = parse_and_preview(input)?;
        let (display, code, kind) = crate::mathlang::maxima::calculation_to_maxima(&calculation)
            .map_err(|diagnostic| vec![diagnostic])?;
        Ok(LoweredCalculation {
            input,
            latex,
            display,
            code,
            kind,
        })
    }
}

/// Qalculate! backend lowering: shared friendly parse/LaTeX preview plus
/// explicit Qalculate! expression generation and capability diagnostics.
#[derive(Debug, Clone, Copy, Default)]
pub struct QalculateLowering;

impl QalculateLowering {
    pub const fn new() -> Self {
        Self
    }
}

impl BackendLowering for QalculateLowering {
    fn id(&self) -> BackendId {
        BackendId::Qalculate
    }

    fn lower(&self, input: &str) -> Result<LoweredCalculation, Vec<Diagnostic>> {
        let (calculation, latex, input) = parse_and_preview(input)?;
        let (display, code, kind) =
            crate::mathlang::qalculate::calculation_to_qalculate(&calculation)
                .map_err(|diagnostic| vec![diagnostic])?;
        Ok(LoweredCalculation {
            input,
            latex,
            display,
            code,
            kind,
        })
    }
}

/// PARI/GP backend lowering: shared friendly parse/LaTeX preview plus explicit
/// PARI/GP call generation and capability diagnostics.
#[derive(Debug, Clone, Copy, Default)]
pub struct PariGpLowering;

impl PariGpLowering {
    pub const fn new() -> Self {
        Self
    }
}

impl BackendLowering for PariGpLowering {
    fn id(&self) -> BackendId {
        BackendId::PariGp
    }

    fn lower(&self, input: &str) -> Result<LoweredCalculation, Vec<Diagnostic>> {
        let (calculation, latex, input) = parse_and_preview(input)?;
        let (display, code, kind) = crate::mathlang::pari_gp::calculation_to_pari_gp(&calculation)
            .map_err(|diagnostic| vec![diagnostic])?;
        Ok(LoweredCalculation {
            input,
            latex,
            display,
            code,
            kind,
        })
    }
}

/// Run one explicit built-in lowering adapter.
pub fn lower_with_adapter(
    adapter: super::manifest::BuiltinAdapter,
    input: &str,
) -> Result<LoweredCalculation, Vec<Diagnostic>> {
    match adapter {
        super::manifest::BuiltinAdapter::Sage => SageLowering::new().lower(input),
        super::manifest::BuiltinAdapter::SymPy => SymPyLowering::new().lower(input),
        super::manifest::BuiltinAdapter::Maxima => MaximaLowering::new().lower(input),
        super::manifest::BuiltinAdapter::Qalculate => QalculateLowering::new().lower(input),
        super::manifest::BuiltinAdapter::PariGp => PariGpLowering::new().lower(input),
    }
}

/// Production lowering dispatch driven by a manifest's `[syntax] lowering`
/// mode. Manifest-defined backends use the generic lowering engine; built-in
/// manifests opt into an explicit built-in adapter. Missing, mismatched, or
/// unknown adapters fail cleanly with a positioned diagnostic.
pub fn lower_with_manifest(
    manifest: &super::manifest::BackendManifest,
    input: &str,
) -> Result<LoweredCalculation, Vec<Diagnostic>> {
    use super::manifest::LoweringKind;
    let display_name = &manifest.backend.display_name;
    match manifest.syntax.lowering {
        LoweringKind::Manifest => {
            super::manifest::ManifestLowering::new(manifest.clone()).lower(input)
        }
        LoweringKind::BuiltinAdapter => {
            let Some(adapter) = manifest.syntax.adapter else {
                return Err(vec![lowering_manifest_error(
                    display_name,
                    input,
                    "lowering = \"builtin_adapter\" requires an `adapter` value in `[syntax]`",
                )]);
            };
            let Some(backend_id) = manifest.backend_id() else {
                return Err(vec![lowering_manifest_error(
                    display_name,
                    input,
                    "manifest backend id is not a valid backend identifier",
                )]);
            };
            if backend_id != adapter.backend_id() {
                return Err(vec![lowering_manifest_error(
                    display_name,
                    input,
                    &format!(
                        "built-in lowering adapter `{}` does not match backend id `{}`",
                        adapter.as_str(),
                        backend_id.as_str()
                    ),
                )]);
            }
            lower_with_adapter(adapter, input)
        }
    }
}

/// Lower friendly input for one backend using its loaded manifest, or the
/// matching built-in lowering adapter when no manifest is available.
///
/// Shared by the GUI submission path and the CLI one-shot commands so both
/// use the same parser, capability classification, and lowering rules.
pub fn lower_input_for_backend(
    backend: BackendId,
    manifest: Option<&super::manifest::BackendManifest>,
    input: &str,
) -> Result<LoweredCalculation, Vec<Diagnostic>> {
    if let Some(manifest) = manifest {
        return lower_with_manifest(manifest, input);
    }
    let adapter = match backend {
        BackendId::Sage => super::manifest::BuiltinAdapter::Sage,
        BackendId::SymPy => super::manifest::BuiltinAdapter::SymPy,
        BackendId::Maxima => super::manifest::BuiltinAdapter::Maxima,
        BackendId::Qalculate => super::manifest::BuiltinAdapter::Qalculate,
        BackendId::PariGp => super::manifest::BuiltinAdapter::PariGp,
        BackendId::Custom(_) => {
            return Err(vec![Diagnostic {
                span: crate::mathlang::diagnostics::Span::new(0, input.len()),
                message: format!(
                    "backend manifest lowering error for {}: no manifest is loaded for this backend",
                    backend.display_name()
                ),
                hint: Some(
                    "load or reinstall the backend manifest in Settings and try again".to_string(),
                ),
            }]);
        }
    };
    lower_with_adapter(adapter, input)
}

/// Convert a backend-neutral lowered calculation into the shared preview
/// representation used by GUI history/session entries.
pub fn compiled_from_lowered(lowered: LoweredCalculation) -> CompiledCalculation {
    CompiledCalculation {
        input: lowered.input,
        latex: lowered.latex,
        sage_display: lowered.display,
        sage_code: lowered.code,
        kind: lowered.kind,
    }
}

/// Reason a friendly input failed lowering before any worker dispatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoweringFailureKind {
    Parse,
    Unsupported,
}

impl LoweringFailureKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Parse => "parse",
            Self::Unsupported => "unsupported",
        }
    }
}

/// Classify a lowering failure as a parser error or an unsupported-input
/// error using the shared friendly parser. Input that parses but fails
/// lowering is unsupported by the selected backend; input that does not parse
/// is a parse error.
pub fn classify_lowering_failure(input: &str) -> LoweringFailureKind {
    if crate::mathlang::parse(input).is_err() {
        LoweringFailureKind::Parse
    } else {
        LoweringFailureKind::Unsupported
    }
}

/// Map a lowered calculation kind to the worker request target kind/name.
pub fn eval_target(kind: &CalculationKind) -> (EvalKind, Option<String>) {
    match kind {
        CalculationKind::Expression => (EvalKind::Expression, None),
        CalculationKind::Assignment { name } | CalculationKind::Constant { name } => {
            (EvalKind::Assignment, Some(name.clone()))
        }
        CalculationKind::Plot => (EvalKind::Plot, None),
        CalculationKind::RawSage => (EvalKind::Raw, None),
    }
}

fn request_from_parts(
    id: u64,
    kind: &CalculationKind,
    code: String,
    plot_path: Option<String>,
    plot_style: Option<PlotStyle>,
    plot_params: Option<BTreeMap<String, f64>>,
) -> BackendRequest {
    let (kind, name) = eval_target(kind);
    BackendRequest {
        id,
        kind,
        code,
        name,
        plot_path,
        plot_style,
        plot_params,
    }
}

/// Build a worker request from a lowered calculation without duplicating the
/// kind/name and plot-field mapping.
pub fn request_from_lowered(
    id: u64,
    lowered: &LoweredCalculation,
    plot_path: Option<String>,
    plot_style: Option<PlotStyle>,
    plot_params: Option<BTreeMap<String, f64>>,
) -> BackendRequest {
    request_from_parts(
        id,
        &lowered.kind,
        lowered.code.clone(),
        plot_path,
        plot_style,
        plot_params,
    )
}

/// Build a worker request from a compiled calculation without duplicating the
/// kind/name and plot-field mapping.
pub fn request_from_compiled(
    id: u64,
    compiled: &CompiledCalculation,
    plot_path: Option<String>,
    plot_style: Option<PlotStyle>,
    plot_params: Option<BTreeMap<String, f64>>,
) -> BackendRequest {
    request_from_parts(
        id,
        &compiled.kind,
        compiled.sage_code.clone(),
        plot_path,
        plot_style,
        plot_params,
    )
}

fn lowering_manifest_error(display_name: &str, input: &str, detail: &str) -> Diagnostic {
    Diagnostic {
        span: super::super::mathlang::diagnostics::Span::new(0, input.len()),
        message: format!("backend manifest lowering error for {display_name}: {detail}"),
        hint: Some("fix the manifest `[syntax]` lowering mode and adapter metadata".to_string()),
    }
}

#[cfg(test)]
#[path = "lowering_tests.rs"]
mod tests;
