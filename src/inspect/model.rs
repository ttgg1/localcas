//! Pure, backend-neutral data model for the function Inspect view.
//!
//! Workers return an optional [`InspectWire`] payload alongside a normal result.
//! The app turns that payload into [`InspectAnalysis`] with explicit section
//! states so unsupported or failed sections stay visible and never carry stale
//! or guessed data.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::cas::protocol::PlotDataWire;
use crate::cas::{BackendCapabilities, BackendFeature, BackendId};
use crate::mathlang::ast::{BinaryOp, Calculation, Expr};
use crate::mathlang::diagnostics::{Diagnostic, Span};
use crate::mathlang::parse;
use crate::plot::PlotData;

/// Declarative table of built-in backends whose worker embeds the Inspect
/// helper. This is the single capability source used by request routing and
/// tests instead of ad-hoc backend-id checks scattered through the app.
pub const INSPECT_CAPABLE_BACKENDS: &[BackendId] = &[BackendId::Sage, BackendId::SymPy];

/// Whether `backend` supports Inspect without a fallback unsupported view.
pub fn backend_supports_inspect(backend: BackendId) -> bool {
    INSPECT_CAPABLE_BACKENDS.contains(&backend)
}

/// Default Taylor expansion point for Inspect (matches `taylor` semantics).
pub const DEFAULT_SERIES_POINT: &str = "0";
/// Default Taylor expansion order for Inspect.
pub const DEFAULT_SERIES_ORDER: u32 = 3;
/// Default plot range for Inspect.
pub const DEFAULT_INSPECT_RANGE: [f64; 2] = [-5.0, 5.0];
/// Upper bound for the Inspect Taylor order control.
pub const MAX_SERIES_ORDER: u32 = 20;

/// One equivalent form returned by a backend.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct InspectFormWire {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub expression: String,
    #[serde(default)]
    pub preferred: bool,
    #[serde(default)]
    pub caveat: Option<String>,
    /// Result status of this form candidate (`ok`, `unsupported`, `error`).
    #[serde(default)]
    pub status: String,
    /// Explicit reason when the form is unsupported or failed.
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct InspectTaylorWire {
    #[serde(default)]
    pub point: String,
    #[serde(default)]
    pub order: u32,
    #[serde(default)]
    pub polynomial: String,
    #[serde(default)]
    pub remainder_note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct InspectRootWire {
    #[serde(default)]
    pub expression: String,
    #[serde(default)]
    pub numeric: Option<f64>,
    #[serde(default)]
    pub approximation: Option<String>,
    #[serde(default)]
    pub multiplicity: Option<u32>,
    #[serde(default)]
    pub interval: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct InspectStationaryWire {
    #[serde(default)]
    pub x: String,
    #[serde(default)]
    pub x_numeric: Option<f64>,
    #[serde(default)]
    pub y: String,
    #[serde(default)]
    pub y_numeric: Option<f64>,
    #[serde(default)]
    pub classification: String,
    #[serde(default)]
    pub second_derivative: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct InspectLimitWire {
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub direction: String,
    #[serde(default)]
    pub value: String,
    #[serde(default)]
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct InspectAsymptoteWire {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub numeric: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct InspectIntervalWire {
    #[serde(default)]
    pub lower: String,
    #[serde(default)]
    pub upper: String,
    #[serde(default)]
    pub behavior: String,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct InspectPointWire {
    #[serde(default)]
    pub expression: String,
    #[serde(default)]
    pub numeric: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
    #[serde(default)]
    pub classification: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct InspectNotableValueWire {
    #[serde(default)]
    pub x: String,
    #[serde(default)]
    pub f: String,
    #[serde(default)]
    pub f1: String,
    #[serde(default)]
    pub f2: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct InspectPolynomialWire {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub degree: Option<u32>,
    #[serde(default)]
    pub leading: Option<String>,
    #[serde(default)]
    pub numerator: Option<String>,
    #[serde(default)]
    pub denominator: Option<String>,
    #[serde(default)]
    pub factorization: Option<String>,
    #[serde(default)]
    pub intercepts: Vec<String>,
    #[serde(default)]
    pub fixed_points: Vec<String>,
    #[serde(default)]
    pub removable_holes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct InspectMultivariableWire {
    #[serde(default)]
    pub variables: Vec<String>,
    #[serde(default)]
    pub gradient: Vec<String>,
    #[serde(default)]
    pub hessian: Vec<String>,
    #[serde(default)]
    pub eigenvalues: Vec<String>,
    #[serde(default)]
    pub classification: String,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct InspectUnsupportedWire {
    #[serde(default)]
    pub section: String,
    #[serde(default)]
    pub reason: String,
}

/// Structured payload emitted by a worker's `__localcas_inspect__` helper.
///
/// Unknown/missing fields stay backward compatible via serde defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct InspectWire {
    #[serde(default)]
    pub var: String,
    #[serde(default)]
    pub simplified: Option<String>,
    #[serde(default)]
    pub forms: Vec<InspectFormWire>,
    #[serde(default)]
    pub derivative1: Option<String>,
    #[serde(default)]
    pub derivative1_simplified: Option<String>,
    #[serde(default)]
    pub derivative2: Option<String>,
    #[serde(default)]
    pub derivative2_simplified: Option<String>,
    #[serde(default)]
    pub derivative3: Option<String>,
    #[serde(default)]
    pub derivative3_simplified: Option<String>,
    #[serde(default)]
    pub taylor: Option<InspectTaylorWire>,
    #[serde(default)]
    pub real_roots: Vec<InspectRootWire>,
    #[serde(default)]
    pub complex_roots: Vec<InspectRootWire>,
    #[serde(default)]
    pub root_note: Option<String>,
    /// Sign changes detected around real roots, e.g. `+ to - at x = 1`.
    #[serde(default)]
    pub sign_changes: Vec<String>,
    #[serde(default)]
    pub stationary: Vec<InspectStationaryWire>,
    #[serde(default)]
    pub multivariable: Option<InspectMultivariableWire>,
    #[serde(default)]
    pub limits: Vec<InspectLimitWire>,
    #[serde(default)]
    pub asymptotes: Vec<InspectAsymptoteWire>,
    #[serde(default)]
    pub monotonicity: Vec<InspectIntervalWire>,
    #[serde(default)]
    pub concavity: Vec<InspectIntervalWire>,
    #[serde(default)]
    pub inflection_points: Vec<InspectPointWire>,
    #[serde(default)]
    pub symmetry: Vec<String>,
    #[serde(default)]
    pub periodicity: Option<String>,
    #[serde(default)]
    pub domain: Option<String>,
    #[serde(default)]
    pub continuity: Option<String>,
    #[serde(default)]
    pub differentiability: Option<String>,
    #[serde(default)]
    pub range_note: Option<String>,
    #[serde(default)]
    pub notable_values: Vec<InspectNotableValueWire>,
    #[serde(default)]
    pub polynomial: Option<InspectPolynomialWire>,
    #[serde(default)]
    pub antiderivative: Option<String>,
    #[serde(default)]
    pub definite_integral: Option<String>,
    #[serde(default)]
    pub arc_length: Option<String>,
    #[serde(default)]
    pub curvature: Option<String>,
    #[serde(default)]
    pub fixed_points: Vec<String>,
    #[serde(default)]
    pub removable_holes: Vec<String>,
    #[serde(default)]
    pub plot: Option<PlotDataWire>,
    #[serde(default)]
    pub warnings: Vec<String>,
    #[serde(default)]
    pub assumptions: Vec<String>,
    #[serde(default)]
    pub unsupported: Vec<InspectUnsupportedWire>,
    /// Explicit diagnostics for extended analyses that are not computed.
    #[serde(default)]
    pub gaps: Vec<String>,
}

impl InspectWire {
    fn unsupported_reason(&self, section: &str) -> Option<String> {
        self.unsupported
            .iter()
            .find(|entry| entry.section == section)
            .map(|entry| entry.reason.clone())
    }
}

/// Resolved target for one Inspect view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InspectTarget {
    /// Friendly source of the function expression (without `inspect(...)`).
    pub source: String,
    /// The single free variable name inferred from the parsed AST.
    pub variable: String,
}

/// Parsed `inspect(expr)` command, or `Ok(None)` for ordinary input.
pub fn parse_inspect_command(input: &str) -> Result<Option<InspectTarget>, Vec<Diagnostic>> {
    let trimmed = input.trim();
    if !trimmed.starts_with("inspect") {
        return Ok(None);
    }
    let calculation = parse(trimmed)?;
    let Calculation::Expression(expr) = calculation else {
        return Ok(None);
    };
    let Expr::Call {
        name, args, span, ..
    } = &expr
    else {
        return Ok(None);
    };
    if name != "inspect" {
        return Ok(None);
    }
    if args.len() != 1 {
        return Err(vec![Diagnostic {
            span: *span,
            message: "inspect(expr) expects exactly one expression argument.".to_string(),
            hint: Some("write inspect(expr), for example inspect(x^3 - 3*x)".to_string()),
        }]);
    }
    let arg_source = source_slice(trimmed, args[0].span()).ok_or_else(|| {
        vec![Diagnostic {
            span: args[0].span(),
            message: "inspect(expr) could not read the function expression.".to_string(),
            hint: Some("write a complete scalar expression inside inspect(...)".to_string()),
        }]
    })?;
    target_from_expression_source(arg_source)
        .map(Some)
        .map_err(|reason| {
            vec![Diagnostic {
                span: args[0].span(),
                message: format!("inspect(expr) {reason}"),
                hint: Some(
                    "write inspect(expr) for a unit-free single-variable function such as inspect(x^3 - 3*x)"
                        .to_string(),
                ),
            }]
        })
}

fn target_from_expression_source(source: &str) -> Result<InspectTarget, String> {
    let parsed =
        parse(source).map_err(|_| "could not parse the function expression.".to_string())?;
    let Calculation::Expression(expr) = &parsed else {
        return Err("requires a scalar function expression.".to_string());
    };
    if !is_scalar_function_expr(expr) {
        return Err(
            "requires a scalar function without units, physical constants, matrices, equations, or control forms."
                .to_string(),
        );
    }
    let variables: Vec<String> = crate::mathlang::expression_free_variables(expr)
        .into_iter()
        .map(|(name, _)| name)
        .filter(|name| !crate::mathlang::names::is_imaginary_unit_name(name))
        .collect();
    if variables.len() != 1 {
        let detail = if variables.is_empty() {
            "found no free variables".to_string()
        } else {
            format!(
                "found {} free variables ({})",
                variables.len(),
                variables.join(", ")
            )
        };
        return Err(format!("requires exactly one free variable; {detail}."));
    }
    let variable = variables[0].clone();
    let source = source_slice(source, expr.span())
        .ok_or_else(|| "could not read the function expression.".to_string())?
        .to_string();
    Ok(InspectTarget { source, variable })
}

/// Extract a function Inspect target from a completed result-card input
/// (either a bare expression or an assignment right-hand side).
///
/// This is the single canonical eligibility helper shared by the result-card
/// action and `next_steps`; it uses the same scalar/control-form checks and
/// the same imaginary-unit filtering as the `inspect(expr)` command.
pub fn target_for_input(input: &str) -> Option<InspectTarget> {
    let calculation = parse(input).ok()?;
    let expr = match &calculation {
        Calculation::Expression(expr) => expr,
        Calculation::Assignment { value, .. } => value,
        Calculation::ConstantDeclaration { .. } | Calculation::RawSage { .. } => return None,
    };
    if !is_scalar_function_expr(expr) {
        return None;
    }
    let mut variables: Vec<String> = crate::mathlang::expression_free_variables(expr)
        .into_iter()
        .map(|(name, _)| name)
        .filter(|name| !crate::mathlang::names::is_imaginary_unit_name(name))
        .collect();
    if variables.len() != 1 {
        return None;
    }
    let source = source_slice(input, expr.span())?.to_string();
    Some(InspectTarget {
        source,
        variable: variables.remove(0),
    })
}

fn source_slice(source: &str, span: Span) -> Option<&str> {
    if span.start > span.end
        || span.end > source.len()
        || !source.is_char_boundary(span.start)
        || !source.is_char_boundary(span.end)
    {
        return None;
    }
    let slice = source.get(span.start..span.end)?.trim();
    (!slice.is_empty()).then_some(slice)
}

fn is_scalar_function_expr(expr: &Expr) -> bool {
    let mut valid = true;
    walk_expr(expr, &mut |node| {
        match node {
            Expr::Quantity { .. }
            | Expr::UnitQuantity { .. }
            | Expr::Conversion { .. }
            | Expr::PhysicalConstant { .. }
            | Expr::Matrix { .. }
            | Expr::Vector { .. }
            | Expr::Equation { .. }
            | Expr::EquationList { .. }
            | Expr::Plot { .. }
            | Expr::Integral { .. }
            | Expr::Derivative { .. }
            | Expr::Limit { .. }
            | Expr::SumProduct { .. }
            | Expr::Taylor { .. }
            | Expr::NInt { .. }
            | Expr::FindRoot { .. }
            | Expr::NSolve { .. }
            | Expr::Ode { .. }
            | Expr::Pde { .. }
            | Expr::Transform { .. }
            | Expr::Prime { .. } => valid = false,
            Expr::Call { name, .. } => {
                if matches!(
                    name.as_str(),
                    "solve"
                        | "steps"
                        | "eigenvalues"
                        | "eigenvectors"
                        | "det"
                        | "inverse"
                        | "transpose"
                        | "rref"
                        | "rank"
                        | "trace"
                        | "charpoly"
                        | "plot"
                        | "ode"
                        | "pde"
                        | "laplace"
                        | "inverse_laplace"
                        | "fourier"
                        | "inverse_fourier"
                        | "inspect"
                ) {
                    valid = false;
                }
            }
            _ => {}
        }
        !valid
    });
    valid
}

fn walk_expr(expr: &Expr, visit: &mut impl FnMut(&Expr) -> bool) -> bool {
    if visit(expr) {
        return true;
    }
    match expr {
        Expr::Number { .. }
        | Expr::Ident { .. }
        | Expr::PhysicalConstant { .. }
        | Expr::UnitQuantity { .. } => false,
        Expr::Unary { expr, .. }
        | Expr::Factorial { expr, .. }
        | Expr::Derivative { expr, .. }
        | Expr::Quantity { value: expr, .. }
        | Expr::Conversion { expr, .. }
        | Expr::Transform { expr, .. } => walk_expr(expr, visit),
        Expr::Binary { lhs, rhs, .. } | Expr::Equation { lhs, rhs, .. } => {
            walk_expr(lhs, visit) || walk_expr(rhs, visit)
        }
        Expr::Call { args, .. } => args.iter().any(|arg| walk_expr(arg, visit)),
        Expr::Integral {
            integrand,
            lower,
            upper,
            ..
        } => {
            walk_expr(integrand, visit)
                || lower.as_deref().is_some_and(|e| walk_expr(e, visit))
                || upper.as_deref().is_some_and(|e| walk_expr(e, visit))
        }
        Expr::Limit { target, expr, .. } => walk_expr(target, visit) || walk_expr(expr, visit),
        Expr::SumProduct {
            expr, lower, upper, ..
        } => walk_expr(expr, visit) || walk_expr(lower, visit) || walk_expr(upper, visit),
        Expr::Plot {
            expr, lower, upper, ..
        } => {
            walk_expr(expr, visit)
                || lower.as_deref().is_some_and(|e| walk_expr(e, visit))
                || upper.as_deref().is_some_and(|e| walk_expr(e, visit))
        }
        Expr::Taylor { expr, point, .. } => {
            walk_expr(expr, visit) || point.as_deref().is_some_and(|e| walk_expr(e, visit))
        }
        Expr::NInt {
            expr, lower, upper, ..
        }
        | Expr::FindRoot {
            expr, lower, upper, ..
        } => walk_expr(expr, visit) || walk_expr(lower, visit) || walk_expr(upper, visit),
        Expr::NSolve {
            equation, guess, ..
        } => walk_expr(equation, visit) || walk_expr(guess, visit),
        Expr::Vector { items, .. } => items.iter().any(|item| walk_expr(item, visit)),
        Expr::Matrix { rows, .. } => rows
            .iter()
            .any(|row| row.iter().any(|entry| walk_expr(entry, visit))),
        Expr::EquationList { equations, .. } => {
            equations.iter().any(|equation| walk_expr(equation, visit))
        }
        Expr::Prime { arg, .. } => arg.as_deref().is_some_and(|e| walk_expr(e, visit)),
        Expr::Ode {
            equation,
            initial_conditions,
            ..
        } => {
            walk_expr(equation, visit)
                || initial_conditions.iter().any(|condition| {
                    walk_expr(&condition.point, visit) || walk_expr(&condition.value, visit)
                })
        }
        Expr::Pde { equation, .. } => walk_expr(equation, visit),
    }
}

/// Where an Inspect value came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provenance {
    Exact,
    Numeric,
    Mixed,
    Structural,
    Unsupported,
    NotComputed,
}

impl Provenance {
    pub fn label(self) -> &'static str {
        match self {
            Self::Exact => "exact / symbolic",
            Self::Numeric => "numeric",
            Self::Mixed => "mixed (exact / symbolic + numeric)",
            Self::Structural => "structural (from parsed input)",
            Self::Unsupported => "unsupported / not computed",
            Self::NotComputed => "not computed",
        }
    }
}

/// Status/result of one Inspect section. Unsupported and failed sections stay
/// visible instead of being silently omitted.
#[derive(Debug, Clone, PartialEq)]
pub enum Section<T> {
    Ready(T),
    Unsupported(String),
    Error(String),
}

impl<T> Section<T> {
    pub fn is_ready(&self) -> bool {
        matches!(self, Self::Ready(_))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InspectStatus {
    Pending,
    Ready,
    Cancelled,
    Error(String),
}

impl InspectStatus {
    pub fn label(&self) -> String {
        match self {
            Self::Pending => "… Pending — analyzing…".to_string(),
            Self::Ready => "● Ready".to_string(),
            Self::Cancelled => "○ Cancelled".to_string(),
            Self::Error(message) => format!("× Error: {message}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overview {
    pub original: String,
    pub simplified: Option<String>,
    pub variable: String,
    pub backend_name: String,
    pub domain: Option<String>,
    pub assumptions: Vec<String>,
    pub family: String,
    pub parity: Option<String>,
    pub periodicity: Option<String>,
    pub summary: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormStatus {
    Ready,
    Unsupported,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormEntry {
    pub kind: String,
    pub label: String,
    pub expression: String,
    pub preferred: bool,
    pub caveat: Option<String>,
    pub status: FormStatus,
    pub reason: Option<String>,
    pub provenance: Provenance,
    /// Friendly-parser-compatible text when conversion succeeded.
    pub friendly_expression: String,
    pub friendly_valid: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FormsSection {
    pub original: String,
    pub simplified: Option<String>,
    pub forms: Vec<FormEntry>,
    pub caveat: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerKind {
    Root,
    Minimum,
    Maximum,
    StationaryInflection,
    Inflection,
    Saddle,
    CriticalPoint,
    VerticalAsymptote,
    HorizontalAsymptote,
    Discontinuity,
}

impl MarkerKind {
    pub fn glyph(self) -> &'static str {
        match self {
            Self::Root => "◆",
            Self::Minimum => "▲",
            Self::Maximum => "▼",
            Self::StationaryInflection => "◇",
            Self::Inflection => "■",
            Self::Saddle => "✚",
            Self::CriticalPoint => "●",
            Self::VerticalAsymptote => "┊",
            Self::HorizontalAsymptote => "┄",
            Self::Discontinuity => "┆",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Root => "Root",
            Self::Minimum => "Local minimum",
            Self::Maximum => "Local maximum",
            Self::StationaryInflection => "Stationary inflection",
            Self::Inflection => "Inflection point",
            Self::Saddle => "Saddle point",
            Self::CriticalPoint => "Critical point",
            Self::VerticalAsymptote => "Vertical asymptote",
            Self::HorizontalAsymptote => "Horizontal asymptote",
            Self::Discontinuity => "Discontinuity",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlotMarker {
    pub kind: MarkerKind,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub label: String,
    pub detail: String,
}

impl PlotMarker {
    pub fn accessible_label(&self) -> String {
        format!(
            "{} {}: {}",
            self.kind.glyph(),
            self.kind.label(),
            self.label
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlotSection {
    pub data: PlotData,
    pub markers: Vec<PlotMarker>,
    pub provenance: Provenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivativeEntry {
    pub order: u8,
    pub expression: String,
    pub simplified: Option<String>,
    pub friendly_expression: String,
    pub friendly_valid: bool,
    pub provenance: Provenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntervalEntry {
    pub lower: String,
    pub upper: String,
    pub behavior: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PointEntry {
    pub expression: String,
    pub numeric: Option<f64>,
    pub y: Option<f64>,
    pub classification: String,
    pub provenance: Provenance,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DerivativesSection {
    pub derivatives: Vec<DerivativeEntry>,
    pub monotonicity: Vec<IntervalEntry>,
    pub concavity: Vec<IntervalEntry>,
    pub inflection_points: Vec<PointEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeriesSection {
    pub point: String,
    pub order: u32,
    pub polynomial: String,
    pub friendly_polynomial: String,
    pub friendly_valid: bool,
    pub remainder_note: Option<String>,
    pub provenance: Provenance,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RootEntry {
    pub expression: String,
    pub numeric: Option<f64>,
    pub approximation: Option<String>,
    pub multiplicity: Option<u32>,
    pub interval: Option<String>,
    pub provenance: Provenance,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RootsSection {
    pub real: Vec<RootEntry>,
    pub complex: Vec<RootEntry>,
    pub note: Option<String>,
    pub sign_changes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StationaryEntry {
    pub x: String,
    pub x_numeric: Option<f64>,
    pub y: String,
    pub y_numeric: Option<f64>,
    pub classification: String,
    pub second_derivative: Option<String>,
    pub note: Option<String>,
    pub provenance: Provenance,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MultivariableSection {
    pub variables: Vec<String>,
    pub gradient: Vec<String>,
    pub hessian: Vec<String>,
    pub eigenvalues: Vec<String>,
    pub classification: String,
    pub note: Option<String>,
    pub provenance: Provenance,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StationarySection {
    pub points: Vec<StationaryEntry>,
    pub multivariable: Option<MultivariableSection>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitEntry {
    pub target: String,
    pub direction: String,
    pub value: String,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsymptoteEntry {
    pub kind: String,
    pub location: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitsSection {
    pub limits: Vec<LimitEntry>,
    pub asymptotes: Vec<AsymptoteEntry>,
    pub domain: Option<String>,
    pub continuity: Option<String>,
    pub differentiability: Option<String>,
    pub range_note: Option<String>,
    pub gaps: Vec<String>,
    pub provenance: Provenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntervalsSection {
    pub monotonicity: Vec<IntervalEntry>,
    pub concavity: Vec<IntervalEntry>,
    pub symmetry: Vec<String>,
    pub periodicity: Option<String>,
    pub provenance: Provenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotableValue {
    pub x: String,
    pub f: String,
    pub f1: String,
    pub f2: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolynomialAnatomy {
    pub kind: String,
    pub degree: Option<u32>,
    pub leading: Option<String>,
    pub numerator: Option<String>,
    pub denominator: Option<String>,
    pub factorization: Option<String>,
    pub intercepts: Vec<String>,
    pub fixed_points: Vec<String>,
    pub removable_holes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdditionalSection {
    pub polynomial: Option<PolynomialAnatomy>,
    pub notable_values: Vec<NotableValue>,
    pub antiderivative: Option<String>,
    pub definite_integral: Option<String>,
    pub arc_length: Option<String>,
    pub curvature: Option<String>,
    pub fixed_points: Vec<String>,
    pub removable_holes: Vec<String>,
    pub notable_values_provenance: Provenance,
    pub integral_provenance: Provenance,
    pub symbolic_provenance: Provenance,
    pub gaps: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultProvenance {
    pub result: String,
    pub provenance: Provenance,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvenanceSection {
    pub overall: Provenance,
    pub results: Vec<ResultProvenance>,
    pub backend_name: String,
    pub assumptions: Vec<String>,
    pub warnings: Vec<String>,
    pub unsupported: Vec<(String, String)>,
}

/// Complete Inspect view state for one request/result.
#[derive(Debug, Clone, PartialEq)]
pub struct InspectAnalysis {
    pub input_label: String,
    pub expression: String,
    pub variable: String,
    pub backend: BackendId,
    pub backend_name: String,
    pub range: [f64; 2],
    pub taylor_point: String,
    pub taylor_order: u32,
    pub status: InspectStatus,
    pub request_id: Option<u64>,
    pub generation: u64,
    pub overview: Section<Overview>,
    pub forms: Section<FormsSection>,
    pub plot: Section<PlotSection>,
    pub derivatives: Section<DerivativesSection>,
    pub series: Section<SeriesSection>,
    pub roots: Section<RootsSection>,
    pub stationary: Section<StationarySection>,
    pub multivariable: Section<MultivariableSection>,
    pub limits: Section<LimitsSection>,
    pub intervals: Section<IntervalsSection>,
    pub additional: Section<AdditionalSection>,
    pub provenance: Section<ProvenanceSection>,
}

impl InspectAnalysis {
    pub fn pending(
        target: &InspectTarget,
        backend: BackendId,
        backend_name: &str,
        range: [f64; 2],
        taylor_point: &str,
        taylor_order: u32,
        generation: u64,
    ) -> Self {
        let (family, parity) = structural_summary(&target.source, &target.variable);
        let message = "Analysis is pending — waiting for the backend.".to_string();
        let overview = Overview {
            original: target.source.clone(),
            simplified: None,
            variable: target.variable.clone(),
            backend_name: backend_name.to_string(),
            domain: None,
            assumptions: default_assumptions(),
            family,
            parity,
            periodicity: None,
            summary: format!(
                "f({}) = {} · waiting for {} analysis…",
                target.variable, target.source, backend_name
            ),
        };
        Self {
            input_label: format!("inspect({})", target.source),
            expression: target.source.clone(),
            variable: target.variable.clone(),
            backend,
            backend_name: backend_name.to_string(),
            range,
            taylor_point: taylor_point.to_string(),
            taylor_order,
            status: InspectStatus::Pending,
            request_id: None,
            generation,
            overview: Section::Ready(overview),
            forms: Section::Unsupported(message.clone()),
            plot: Section::Unsupported(message.clone()),
            derivatives: Section::Unsupported(message.clone()),
            series: Section::Unsupported(message.clone()),
            roots: Section::Unsupported(message.clone()),
            stationary: Section::Unsupported(message.clone()),
            multivariable: Section::Unsupported(message.clone()),
            limits: Section::Unsupported(message.clone()),
            intervals: Section::Unsupported(message.clone()),
            additional: Section::Unsupported(message.clone()),
            provenance: Section::Unsupported(message),
        }
    }
}

fn default_assumptions() -> Vec<String> {
    vec![
        "Real-valued single-variable analysis unless complex roots are listed.".to_string(),
        "Simplified/equivalent forms may exclude isolated singularities or branch-cut points where the original is undefined.".to_string(),
    ]
}

/// Build an honest, fully unsupported analysis for backends that cannot run
/// the worker inspection helper.
#[allow(clippy::too_many_arguments)]
pub fn unsupported_analysis(
    target: &InspectTarget,
    backend: BackendId,
    backend_name: &str,
    capabilities: &BackendCapabilities,
    range: [f64; 2],
    taylor_point: &str,
    taylor_order: u32,
    generation: u64,
) -> InspectAnalysis {
    let (family, parity) = structural_summary(&target.source, &target.variable);
    let reason = if capabilities.supports(BackendFeature::SymbolicEvaluation) {
        format!(
            "Function inspection is unavailable on {backend_name}; select SageMath or SymPy in Settings for function inspection."
        )
    } else {
        format!(
            "Function inspection is unavailable on {backend_name} (no symbolic evaluation); select SageMath or SymPy in Settings."
        )
    };
    let overview = Overview {
        original: target.source.clone(),
        simplified: None,
        variable: target.variable.clone(),
        backend_name: backend_name.to_string(),
        domain: None,
        assumptions: default_assumptions(),
        family: family.clone(),
        parity,
        periodicity: None,
        summary: format!(
            "f({}) = {} · {} · inspect unavailable on {}",
            target.variable, target.source, family, backend_name
        ),
    };
    InspectAnalysis {
        input_label: format!("inspect({})", target.source),
        expression: target.source.clone(),
        variable: target.variable.clone(),
        backend,
        backend_name: backend_name.to_string(),
        range,
        taylor_point: taylor_point.to_string(),
        taylor_order,
        status: InspectStatus::Ready,
        request_id: None,
        generation,
        overview: Section::Ready(overview),
        forms: Section::Unsupported(reason.clone()),
        plot: Section::Unsupported(reason.clone()),
        derivatives: Section::Unsupported(reason.clone()),
        series: Section::Unsupported(reason.clone()),
        roots: Section::Unsupported(reason.clone()),
        stationary: Section::Unsupported(reason.clone()),
        multivariable: Section::Unsupported(reason.clone()),
        limits: Section::Unsupported(reason.clone()),
        intervals: Section::Unsupported(reason.clone()),
        additional: Section::Unsupported(reason.clone()),
        provenance: Section::Ready(ProvenanceSection {
            overall: Provenance::Unsupported,
            results: vec![ResultProvenance {
                result: "all analysis sections".to_string(),
                provenance: Provenance::Unsupported,
                detail: Some(reason.clone()),
            }],
            backend_name: backend_name.to_string(),
            assumptions: default_assumptions(),
            warnings: vec![reason.clone()],
            unsupported: vec![("all sections".to_string(), reason)],
        }),
    }
}

/// Build a complete Inspect analysis from a normal worker result carrying
/// [`InspectWire`] data. Missing or unsupported sections stay explicit.
#[allow(clippy::too_many_arguments)]
pub fn analysis_from_wire(
    target: &InspectTarget,
    backend: BackendId,
    backend_name: &str,
    capabilities: &BackendCapabilities,
    range: [f64; 2],
    taylor_point: &str,
    taylor_order: u32,
    request_id: Option<u64>,
    generation: u64,
    wire: InspectWire,
) -> InspectAnalysis {
    let var = if wire.var.trim().is_empty() {
        target.variable.clone()
    } else {
        wire.var.clone()
    };
    let (structural_family, structural_parity) =
        structural_summary(&target.source, &target.variable);
    let symbolic_provenance = if capabilities.supports(BackendFeature::SymbolicEvaluation) {
        Provenance::Exact
    } else {
        Provenance::Unsupported
    };
    let numeric_provenance = if capabilities.supports(BackendFeature::NumericEvaluation)
        || capabilities.supports(BackendFeature::SymbolicEvaluation)
    {
        Provenance::Numeric
    } else {
        Provenance::Unsupported
    };

    let symmetry = if wire.symmetry.is_empty() {
        structural_parity.clone().into_iter().collect()
    } else {
        wire.symmetry.clone()
    };
    let parity = symmetry.first().cloned().or(structural_parity);
    let simplified = wire
        .simplified
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let mut assumptions = wire.assumptions.clone();
    if assumptions.is_empty() {
        assumptions = default_assumptions();
    }
    let domain = wire.domain.clone();
    let overview = Overview {
        original: target.source.clone(),
        simplified: simplified.clone(),
        variable: var.clone(),
        backend_name: backend_name.to_string(),
        domain: domain.clone(),
        assumptions: assumptions.clone(),
        family: structural_family.clone(),
        parity: parity.clone(),
        periodicity: wire.periodicity.clone(),
        summary: overview_summary(
            &target.source,
            &var,
            structural_family.as_str(),
            parity.as_deref(),
            simplified.as_deref(),
        ),
    };

    let forms = build_forms(target, &simplified, &wire, symbolic_provenance);
    let plot = build_plot(&wire, capabilities, backend_name, numeric_provenance);
    let derivatives = build_derivatives(&wire, symbolic_provenance);
    let series = build_series(&wire, taylor_point, taylor_order, symbolic_provenance);
    let roots = build_roots(&wire, symbolic_provenance, numeric_provenance);
    let stationary = build_stationary(&wire, numeric_provenance);
    let multivariable = build_multivariable(&wire, symbolic_provenance);
    let limits = build_limits(&wire, symbolic_provenance);
    let intervals = build_intervals(
        &wire,
        &symmetry,
        wire.periodicity.as_deref(),
        numeric_provenance,
    );
    let additional = build_additional(&wire, symbolic_provenance, numeric_provenance);
    let markers = build_markers(&wire, &var);
    let plot = match plot {
        Section::Ready(mut section) => {
            section.markers = markers;
            Section::Ready(section)
        }
        other => other,
    };
    let mut provenance_results = vec![ResultProvenance {
        result: "Overview structure/family/parity".to_string(),
        provenance: Provenance::Structural,
        detail: Some("Read from the parsed input AST.".to_string()),
    }];
    let forms_ready = matches!(&forms, Section::Ready(section) if section.forms.iter().any(|form| form.status == FormStatus::Ready));
    let derivatives_ready = matches!(&derivatives, Section::Ready(_));
    if forms_ready || derivatives_ready {
        provenance_results.push(ResultProvenance {
            result: "Forms and derivatives (symbolic)".to_string(),
            provenance: symbolic_provenance,
            detail: if symbolic_provenance == Provenance::Exact {
                Some(
                    "Symbolic backend algebra; equivalent only on the original domain.".to_string(),
                )
            } else {
                Some("Backend lacks symbolic evaluation.".to_string())
            },
        });
    }
    if matches!(&series, Section::Ready(_)) {
        provenance_results.push(ResultProvenance {
            result: "Taylor/Maclaurin series".to_string(),
            provenance: symbolic_provenance,
            detail: Some("Truncated polynomial from backend series expansion.".to_string()),
        });
    }
    if let Section::Ready(roots_section) = &roots {
        if roots_section
            .real
            .iter()
            .chain(roots_section.complex.iter())
            .any(|root| !root.expression.trim().is_empty())
        {
            provenance_results.push(ResultProvenance {
                result: "Root symbolic expressions".to_string(),
                provenance: symbolic_provenance,
                detail: Some(
                    "Symbolic root expressions come from the backend solver when available."
                        .to_string(),
                ),
            });
        }
        if roots_section
            .real
            .iter()
            .chain(roots_section.complex.iter())
            .any(|root| {
                root.approximation.is_some() || root.numeric.is_some() || root.interval.is_some()
            })
            || !roots_section.sign_changes.is_empty()
        {
            provenance_results.push(ResultProvenance {
                result: "Root approximations, brackets, and sign changes".to_string(),
                provenance: numeric_provenance,
                detail: Some("Numeric approximations and sign samples; brackets are approximate, not certified exact isolating intervals.".to_string()),
            });
        }
    }
    if matches!(&stationary, Section::Ready(section) if !section.points.is_empty()) {
        provenance_results.push(ResultProvenance {
            result: "Stationary points and extrema classification".to_string(),
            provenance: numeric_provenance,
            detail: Some("Symbolic derivatives are evaluated with numeric tolerance; flat/higher-order points use the first nonzero derivative sign.".to_string()),
        });
    }
    if matches!(&limits, Section::Ready(_)) {
        provenance_results.push(ResultProvenance {
            result: "Limits and asymptotes".to_string(),
            provenance: symbolic_provenance,
            detail: Some("Only finite limits become asymptotes; non-convergent or unevaluated limits are reported explicitly.".to_string()),
        });
    }
    if matches!(&intervals, Section::Ready(_)) {
        provenance_results.push(ResultProvenance {
            result: "Intervals (monotonicity/concavity)".to_string(),
            provenance: numeric_provenance,
            detail: Some("Signs are determined from numeric interior samples.".to_string()),
        });
    }
    if matches!(&plot, Section::Ready(_)) {
        provenance_results.push(ResultProvenance {
            result: "Plot curve samples".to_string(),
            provenance: numeric_provenance,
            detail: Some("Numerically sampled points from the backend plot routine.".to_string()),
        });
    }
    if let Section::Ready(additional_section) = &additional {
        if additional_section.polynomial.is_some()
            || additional_section.antiderivative.is_some()
            || additional_section.curvature.is_some()
            || !additional_section.fixed_points.is_empty()
            || !additional_section.removable_holes.is_empty()
        {
            provenance_results.push(ResultProvenance {
                result: "Polynomial anatomy, antiderivative, curvature".to_string(),
                provenance: symbolic_provenance,
                detail: Some(
                    "Symbolic backend results; antiderivatives omit integration constants."
                        .to_string(),
                ),
            });
        }
        if !additional_section.notable_values.is_empty()
            || additional_section.definite_integral.is_some()
            || additional_section.arc_length.is_some()
        {
            provenance_results.push(ResultProvenance {
                result: "Notable values, definite integral, arc length".to_string(),
                provenance: numeric_provenance,
                detail: Some(
                    "Evaluated numerically; rounded display values are approximate.".to_string(),
                ),
            });
        }
    }
    for (section_name, reason) in wire
        .unsupported
        .iter()
        .map(|entry| (entry.section.clone(), entry.reason.clone()))
    {
        provenance_results.push(ResultProvenance {
            result: section_name,
            provenance: Provenance::Unsupported,
            detail: Some(reason),
        });
    }
    for gap in &wire.gaps {
        provenance_results.push(ResultProvenance {
            result: "Extended analysis gap".to_string(),
            provenance: Provenance::NotComputed,
            detail: Some(gap.clone()),
        });
    }
    let has_exact = provenance_results
        .iter()
        .any(|entry| entry.provenance == Provenance::Exact);
    let has_numeric = provenance_results
        .iter()
        .any(|entry| entry.provenance == Provenance::Numeric);
    let overall = match (has_exact, has_numeric) {
        (true, true) => Provenance::Mixed,
        (true, false) => Provenance::Exact,
        (false, true) => Provenance::Numeric,
        (false, false) => Provenance::Unsupported,
    };
    let provenance_section = ProvenanceSection {
        overall,
        results: provenance_results,
        backend_name: backend_name.to_string(),
        assumptions,
        warnings: wire.warnings.clone(),
        unsupported: wire
            .unsupported
            .iter()
            .map(|entry| (entry.section.clone(), entry.reason.clone()))
            .collect(),
    };
    InspectAnalysis {
        input_label: format!("inspect({})", target.source),
        expression: target.source.clone(),
        variable: var,
        backend,
        backend_name: backend_name.to_string(),
        range,
        taylor_point: taylor_point.to_string(),
        taylor_order,
        status: InspectStatus::Ready,
        request_id,
        generation,
        overview: Section::Ready(overview),
        forms,
        plot,
        derivatives,
        series,
        roots,
        stationary,
        multivariable,
        limits,
        intervals,
        additional,
        provenance: Section::Ready(provenance_section),
    }
}

fn overview_summary(
    original: &str,
    var: &str,
    family: &str,
    parity: Option<&str>,
    simplified: Option<&str>,
) -> String {
    let mut parts = vec![format!("f({var}) = {original}")];
    if let Some(simplified) = simplified {
        if simplified != original {
            parts.push(format!("simplified: {simplified}"));
        }
    }
    parts.push(family.to_string());
    if let Some(parity) = parity {
        if parity == "even" || parity == "odd" {
            parts.push(parity.to_string());
        }
    }
    parts.join(" · ")
}

fn build_forms(
    target: &InspectTarget,
    simplified: &Option<String>,
    wire: &InspectWire,
    symbolic_provenance: Provenance,
) -> Section<FormsSection> {
    if let Some(reason) = wire.unsupported_reason("forms") {
        return Section::Unsupported(reason);
    }
    let mut forms = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    seen.insert(target.source.trim().to_string());
    if let Some(simplified) = simplified {
        forms.push(form_entry(
            "simplified",
            "Simplified form",
            simplified.clone(),
            true,
            None,
            FormStatus::Ready,
            None,
            symbolic_provenance,
        ));
        seen.insert(simplified.trim().to_string());
    }
    let mut unavailable_forms = 0usize;
    for form in &wire.forms {
        let expression = form.expression.trim();
        let kind = form.kind.trim();
        let status = match form.status.trim() {
            "error" => FormStatus::Error,
            "unsupported" | "not_computed" => FormStatus::Unsupported,
            _ if expression.is_empty() => FormStatus::Unsupported,
            _ => FormStatus::Ready,
        };
        if kind == "simplified" && status == FormStatus::Ready && simplified.is_some() {
            continue;
        }
        let label = if form.label.trim().is_empty() {
            default_form_label(kind)
        } else {
            form.label.trim().to_string()
        };
        let reason = form
            .reason
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .or_else(|| {
                form.caveat
                    .as_deref()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(str::to_string)
            })
            .or_else(|| match status {
                FormStatus::Ready => None,
                FormStatus::Unsupported => {
                    Some("The backend did not produce this equivalent form.".to_string())
                }
                FormStatus::Error => Some("The backend failed to compute this form.".to_string()),
            });
        if status == FormStatus::Ready {
            if !seen.insert(expression.to_string()) {
                continue;
            }
            forms.push(form_entry(
                kind,
                &label,
                expression.to_string(),
                form.preferred,
                form.caveat.clone(),
                status,
                reason,
                symbolic_provenance,
            ));
        } else {
            unavailable_forms += 1;
            forms.push(form_entry(
                kind,
                &label,
                String::new(),
                false,
                form.caveat.clone(),
                status,
                reason,
                Provenance::Unsupported,
            ));
        }
    }
    if let Some(taylor) = &wire.taylor {
        let polynomial = taylor.polynomial.trim();
        if !polynomial.is_empty() && seen.insert(polynomial.to_string()) {
            forms.push(form_entry(
                "series",
                "Series-equivalent form",
                polynomial.to_string(),
                false,
                Some(form_series_caveat()),
                FormStatus::Ready,
                None,
                symbolic_provenance,
            ));
        }
    }
    if simplified.is_none()
        && forms.iter().all(|form| form.status != FormStatus::Ready)
        && unavailable_forms == 0
    {
        return Section::Unsupported(
            "The backend did not return a verified simplified or equivalent form for this expression."
                .to_string(),
        );
    }
    let caveat = if forms.iter().any(|form| form.status == FormStatus::Ready) {
        Some(
            "Equivalent forms assume matching domains; check denominators, logarithms, roots, and branch cuts before substituting."
                .to_string(),
        )
    } else {
        None
    };
    Section::Ready(FormsSection {
        original: target.source.clone(),
        simplified: simplified.clone(),
        forms,
        caveat,
    })
}

fn form_series_caveat() -> String {
    "Equivalent only near the expansion point; finite truncation drops higher-order terms."
        .to_string()
}

#[allow(clippy::too_many_arguments)]
fn form_entry(
    kind: &str,
    label: &str,
    expression: String,
    preferred: bool,
    caveat: Option<String>,
    status: FormStatus,
    reason: Option<String>,
    provenance: Provenance,
) -> FormEntry {
    let friendly = if expression.trim().is_empty() {
        String::new()
    } else {
        friendly_expression(&expression)
    };
    let valid =
        status == FormStatus::Ready && matches!(parse(&friendly), Ok(Calculation::Expression(_)));
    FormEntry {
        kind: kind.to_string(),
        label: label.to_string(),
        expression,
        preferred,
        caveat,
        status,
        reason,
        provenance,
        friendly_expression: friendly,
        friendly_valid: valid,
    }
}

fn default_form_label(kind: &str) -> String {
    match kind {
        "factored" => "Factored form".to_string(),
        "expanded" => "Expanded form".to_string(),
        "partial_fractions" => "Partial fractions".to_string(),
        "rationalized" => "Rationalized form".to_string(),
        "trigonometric" => "Trigonometric simplification".to_string(),
        "hyperbolic" => "Hyperbolic simplification".to_string(),
        "series" => "Series-equivalent form".to_string(),
        "" => "Equivalent form".to_string(),
        other => format!("Equivalent form ({other})"),
    }
}

/// Convert common backend printer syntax into friendly localcas syntax when
/// possible. The raw backend expression is always retained for Copy actions.
pub fn friendly_expression(expression: &str) -> String {
    let mut text = expression.trim().to_string();
    text = text.replace("**", "^");
    for (from, to) in [
        ("Abs(", "abs("),
        ("Rational(", "rational("),
        ("Infinity", "inf"),
    ] {
        text = text.replace(from, to);
    }
    // SymPy prints `E` for Euler's number; map standalone `E` tokens.
    text = replace_standalone_e(&text);
    text = text.replace(" * ", " ");
    text.trim().to_string()
}

fn replace_standalone_e(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for (index, ch) in chars.iter().copied().enumerate() {
        if ch == 'E' {
            let prev = index.checked_sub(1).and_then(|i| chars.get(i));
            let next = chars.get(index + 1);
            let is_ident =
                |c: Option<&char>| c.is_some_and(|ch| ch.is_alphanumeric() || *ch == '_');
            if !is_ident(prev) && !is_ident(next) {
                out.push('e');
                continue;
            }
        }
        out.push(ch);
    }
    out
}

fn build_plot(
    wire: &InspectWire,
    capabilities: &BackendCapabilities,
    backend_name: &str,
    numeric_provenance: Provenance,
) -> Section<PlotSection> {
    if let Some(reason) = wire.unsupported_reason("plot") {
        return Section::Unsupported(reason);
    }
    if !capabilities.supports(BackendFeature::Plots) {
        return Section::Unsupported(
            capabilities.unsupported_message_with_backend_name(BackendFeature::Plots, backend_name),
        );
    }
    let Some(plot) = wire.plot.clone().and_then(PlotDataWire::into_model) else {
        return Section::Unsupported(
            "The backend returned no structured plot data for this function.".to_string(),
        );
    };
    Section::Ready(PlotSection {
        data: plot,
        markers: Vec::new(),
        provenance: numeric_provenance,
    })
}

fn build_derivatives(
    wire: &InspectWire,
    symbolic_provenance: Provenance,
) -> Section<DerivativesSection> {
    let mut derivatives = Vec::new();
    for (order, expression, simplified) in [
        (1, &wire.derivative1, &wire.derivative1_simplified),
        (2, &wire.derivative2, &wire.derivative2_simplified),
        (3, &wire.derivative3, &wire.derivative3_simplified),
    ] {
        let Some(expression) = expression
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        else {
            continue;
        };
        let simplified = simplified
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty() && *value != expression)
            .map(str::to_string);
        let friendly = friendly_expression(expression);
        let valid = matches!(parse(&friendly), Ok(Calculation::Expression(_)));
        derivatives.push(DerivativeEntry {
            order,
            expression: expression.to_string(),
            simplified,
            friendly_expression: friendly,
            friendly_valid: valid,
            provenance: symbolic_provenance,
        });
    }
    if derivatives.is_empty() {
        let reason = wire.unsupported_reason("derivatives").unwrap_or_else(|| {
            "The backend did not return symbolic derivatives for this expression.".to_string()
        });
        return Section::Unsupported(reason);
    }
    let monotonicity = wire
        .monotonicity
        .iter()
        .map(|interval| IntervalEntry {
            lower: interval.lower.clone(),
            upper: interval.upper.clone(),
            behavior: interval.behavior.clone(),
            note: interval.note.clone(),
        })
        .collect();
    let concavity = wire
        .concavity
        .iter()
        .map(|interval| IntervalEntry {
            lower: interval.lower.clone(),
            upper: interval.upper.clone(),
            behavior: interval.behavior.clone(),
            note: interval.note.clone(),
        })
        .collect();
    let inflection_points = wire
        .inflection_points
        .iter()
        .map(|point| point_entry(point, Provenance::Numeric))
        .collect();
    Section::Ready(DerivativesSection {
        derivatives,
        monotonicity,
        concavity,
        inflection_points,
    })
}

fn point_entry(point: &InspectPointWire, provenance: Provenance) -> PointEntry {
    PointEntry {
        expression: point.expression.clone(),
        numeric: point.numeric,
        y: point.y,
        classification: point.classification.clone(),
        provenance,
    }
}

fn build_series(
    wire: &InspectWire,
    taylor_point: &str,
    taylor_order: u32,
    symbolic_provenance: Provenance,
) -> Section<SeriesSection> {
    if let Some(reason) = wire
        .unsupported_reason("taylor")
        .or_else(|| wire.unsupported_reason("series"))
    {
        return Section::Unsupported(reason);
    }
    let Some(taylor) = wire.taylor.as_ref() else {
        return Section::Unsupported(
            "The backend did not return a Taylor/Maclaurin expansion for this function."
                .to_string(),
        );
    };
    if taylor.polynomial.trim().is_empty() {
        return Section::Unsupported("The backend returned an empty Taylor expansion.".to_string());
    }
    let friendly = friendly_expression(&taylor.polynomial);
    let valid = matches!(parse(&friendly), Ok(Calculation::Expression(_)));
    let point = if taylor.point.trim().is_empty() {
        taylor_point.to_string()
    } else {
        taylor.point.clone()
    };
    let order = if taylor.order == 0 && taylor_order != 0 {
        taylor_order
    } else {
        taylor.order
    };
    Section::Ready(SeriesSection {
        point,
        order,
        polynomial: taylor.polynomial.clone(),
        friendly_polynomial: friendly,
        friendly_valid: valid,
        remainder_note: taylor.remainder_note.clone(),
        provenance: symbolic_provenance,
    })
}

fn root_entry(root: &InspectRootWire, provenance: Provenance) -> RootEntry {
    RootEntry {
        expression: root.expression.clone(),
        numeric: root.numeric,
        approximation: root.approximation.clone(),
        multiplicity: root.multiplicity,
        interval: root.interval.clone(),
        provenance,
    }
}

fn build_roots(
    wire: &InspectWire,
    symbolic_provenance: Provenance,
    numeric_provenance: Provenance,
) -> Section<RootsSection> {
    if let Some(reason) = wire.unsupported_reason("roots") {
        return Section::Unsupported(reason);
    }
    if wire.real_roots.is_empty()
        && wire.complex_roots.is_empty()
        && wire.root_note.is_none()
        && wire.sign_changes.is_empty()
    {
        return Section::Unsupported(
            "The backend returned no root information for this function.".to_string(),
        );
    }
    let mut real: Vec<RootEntry> = wire
        .real_roots
        .iter()
        .map(|root| {
            let provenance = if root.expression.trim().is_empty() {
                numeric_provenance
            } else {
                symbolic_provenance
            };
            root_entry(root, provenance)
        })
        .collect();
    real.sort_by(|left, right| match (left.numeric, right.numeric) {
        (Some(a), Some(b)) => a.total_cmp(&b),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => left.expression.cmp(&right.expression),
    });
    Section::Ready(RootsSection {
        real,
        complex: wire
            .complex_roots
            .iter()
            .map(|root| root_entry(root, symbolic_provenance))
            .collect(),
        note: wire.root_note.clone(),
        sign_changes: wire.sign_changes.clone(),
    })
}

fn build_stationary(
    wire: &InspectWire,
    numeric_provenance: Provenance,
) -> Section<StationarySection> {
    let section_unsupported = wire.unsupported_reason("stationary");
    let points: Vec<StationaryEntry> = wire
        .stationary
        .iter()
        .map(|point| StationaryEntry {
            x: point.x.clone(),
            x_numeric: point.x_numeric,
            y: point.y.clone(),
            y_numeric: point.y_numeric,
            classification: point.classification.clone(),
            second_derivative: point.second_derivative.clone(),
            note: point.note.clone(),
            provenance: numeric_provenance,
        })
        .collect();
    let multivariable = wire.multivariable.as_ref().map(|mv| MultivariableSection {
        variables: mv.variables.clone(),
        gradient: mv.gradient.clone(),
        hessian: mv.hessian.clone(),
        eigenvalues: mv.eigenvalues.clone(),
        classification: mv.classification.clone(),
        note: mv.note.clone(),
        provenance: numeric_provenance,
    });
    if points.is_empty() && multivariable.is_none() {
        if let Some(reason) = section_unsupported {
            return Section::Unsupported(reason);
        }
        return Section::Ready(StationarySection {
            points,
            multivariable,
            note: Some(
                "No stationary points were returned by the backend for this function.".to_string(),
            ),
        });
    }
    let note = if points.is_empty() {
        Some("No stationary points found.".to_string())
    } else {
        None
    };
    Section::Ready(StationarySection {
        points,
        multivariable,
        note,
    })
}

fn build_multivariable(
    wire: &InspectWire,
    symbolic_provenance: Provenance,
) -> Section<MultivariableSection> {
    if let Some(reason) = wire.unsupported_reason("multivariable") {
        return Section::Unsupported(reason);
    }
    if let Some(mv) = &wire.multivariable {
        return Section::Ready(MultivariableSection {
            variables: mv.variables.clone(),
            gradient: mv.gradient.clone(),
            hessian: mv.hessian.clone(),
            eigenvalues: mv.eigenvalues.clone(),
            classification: mv.classification.clone(),
            note: mv.note.clone(),
            provenance: symbolic_provenance,
        });
    }
    Section::Unsupported(
        "Multivariable inspection (partial derivatives, gradient, Hessian, level curves, and constrained extrema) is not implemented; inspect(expr) currently accepts single-variable functions with exactly one free variable."
            .to_string(),
    )
}

fn build_limits(wire: &InspectWire, symbolic_provenance: Provenance) -> Section<LimitsSection> {
    let domain = &wire.domain;
    if let Some(reason) = wire
        .unsupported_reason("limits")
        .or_else(|| wire.unsupported_reason("asymptotes"))
    {
        return Section::Unsupported(reason);
    }
    if wire.limits.is_empty() && wire.asymptotes.is_empty() && wire.continuity.is_none() {
        return Section::Unsupported(
            "The backend did not return limit/asymptote information for this function.".to_string(),
        );
    }
    Section::Ready(LimitsSection {
        limits: wire
            .limits
            .iter()
            .map(|limit| LimitEntry {
                target: limit.target.clone(),
                direction: limit.direction.clone(),
                value: limit.value.clone(),
                kind: limit.kind.clone(),
            })
            .collect(),
        asymptotes: wire
            .asymptotes
            .iter()
            .map(|asymptote| AsymptoteEntry {
                kind: asymptote.kind.clone(),
                location: asymptote.location.clone(),
                detail: asymptote.detail.clone(),
            })
            .collect(),
        domain: domain.clone(),
        continuity: wire.continuity.clone(),
        differentiability: wire.differentiability.clone(),
        range_note: wire.range_note.clone(),
        gaps: wire.gaps.clone(),
        provenance: symbolic_provenance,
    })
}

fn build_intervals(
    wire: &InspectWire,
    symmetry: &[String],
    periodicity: Option<&str>,
    numeric_provenance: Provenance,
) -> Section<IntervalsSection> {
    if let Some(reason) = wire.unsupported_reason("intervals") {
        return Section::Unsupported(reason);
    }
    if wire.monotonicity.is_empty()
        && wire.concavity.is_empty()
        && symmetry.is_empty()
        && periodicity.is_none()
    {
        return Section::Unsupported(
            "The backend did not return monotonicity/concavity interval information for this function."
                .to_string(),
        );
    }
    Section::Ready(IntervalsSection {
        monotonicity: wire
            .monotonicity
            .iter()
            .map(|interval| IntervalEntry {
                lower: interval.lower.clone(),
                upper: interval.upper.clone(),
                behavior: interval.behavior.clone(),
                note: interval.note.clone(),
            })
            .collect(),
        concavity: wire
            .concavity
            .iter()
            .map(|interval| IntervalEntry {
                lower: interval.lower.clone(),
                upper: interval.upper.clone(),
                behavior: interval.behavior.clone(),
                note: interval.note.clone(),
            })
            .collect(),
        symmetry: symmetry.to_vec(),
        periodicity: periodicity.map(str::to_string),
        provenance: numeric_provenance,
    })
}

fn build_additional(
    wire: &InspectWire,
    symbolic_provenance: Provenance,
    numeric_provenance: Provenance,
) -> Section<AdditionalSection> {
    if let Some(reason) = wire.unsupported_reason("additional") {
        return Section::Unsupported(reason);
    }
    let polynomial = wire.polynomial.as_ref().map(|poly| PolynomialAnatomy {
        kind: poly.kind.clone(),
        degree: poly.degree,
        leading: poly.leading.clone(),
        numerator: poly.numerator.clone(),
        denominator: poly.denominator.clone(),
        factorization: poly.factorization.clone(),
        intercepts: poly.intercepts.clone(),
        fixed_points: poly.fixed_points.clone(),
        removable_holes: poly.removable_holes.clone(),
    });
    let notable_values: Vec<NotableValue> = wire
        .notable_values
        .iter()
        .map(|value| NotableValue {
            x: value.x.clone(),
            f: value.f.clone(),
            f1: value.f1.clone(),
            f2: value.f2.clone(),
        })
        .collect();
    let empty = polynomial.is_none()
        && notable_values.is_empty()
        && wire.antiderivative.is_none()
        && wire.definite_integral.is_none()
        && wire.arc_length.is_none()
        && wire.curvature.is_none()
        && wire.fixed_points.is_empty()
        && wire.removable_holes.is_empty();
    if empty {
        return Section::Unsupported(
            "The backend did not return additional function analysis for this input.".to_string(),
        );
    }
    Section::Ready(AdditionalSection {
        polynomial,
        notable_values,
        antiderivative: wire.antiderivative.clone(),
        definite_integral: wire.definite_integral.clone(),
        arc_length: wire.arc_length.clone(),
        curvature: wire.curvature.clone(),
        fixed_points: wire.fixed_points.clone(),
        removable_holes: wire.removable_holes.clone(),
        notable_values_provenance: numeric_provenance,
        integral_provenance: numeric_provenance,
        symbolic_provenance,
        gaps: wire.gaps.clone(),
    })
}

fn build_markers(wire: &InspectWire, var: &str) -> Vec<PlotMarker> {
    let mut markers = Vec::new();
    for root in &wire.real_roots {
        if let Some(x) = root.numeric {
            let label = match root.multiplicity {
                Some(m) if m > 1 => format!("{} ≈ {:.6} (multiplicity {m})", var, round6(x)),
                _ => format!("{} ≈ {:.6}", var, round6(x)),
            };
            markers.push(PlotMarker {
                kind: MarkerKind::Root,
                x: Some(x),
                y: Some(0.0),
                label: label
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .to_string(),
                detail: root
                    .approximation
                    .clone()
                    .unwrap_or_else(|| root.expression.clone()),
            });
        }
    }
    for point in &wire.stationary {
        let Some(x) = point.x_numeric else { continue };
        let classification = point.classification.to_lowercase();
        let kind = if classification.contains("minimum") {
            MarkerKind::Minimum
        } else if classification.contains("maximum") {
            MarkerKind::Maximum
        } else if classification.contains("saddle") {
            MarkerKind::Saddle
        } else if classification.contains("stationary inflection") {
            MarkerKind::StationaryInflection
        } else {
            MarkerKind::CriticalPoint
        };
        markers.push(PlotMarker {
            kind,
            x: Some(x),
            y: point.y_numeric,
            label: format!("{} ≈ {:.6}", var, round6(x)),
            detail: format!("{} · f({var}) = {}", point.classification, point.y),
        });
    }
    for point in &wire.inflection_points {
        if let Some(x) = point.numeric {
            // Skip if already represented as a stationary inflection.
            if markers.iter().any(|marker| {
                marker.kind == MarkerKind::StationaryInflection
                    && marker.x.is_some_and(|existing| (existing - x).abs() < 1e-6)
            }) {
                continue;
            }
            markers.push(PlotMarker {
                kind: MarkerKind::Inflection,
                x: Some(x),
                y: point.y,
                label: format!("{} ≈ {:.6}", var, round6(x)),
                detail: point.classification.clone(),
            });
        }
    }
    for asymptote in &wire.asymptotes {
        let Some(value) = asymptote.numeric else {
            continue;
        };
        let kind_lower = asymptote.kind.to_lowercase();
        let kind = if kind_lower.contains("vertical") {
            MarkerKind::VerticalAsymptote
        } else if kind_lower.contains("horizontal") {
            MarkerKind::HorizontalAsymptote
        } else if kind_lower.contains("removable") {
            MarkerKind::Discontinuity
        } else {
            continue;
        };
        markers.push(PlotMarker {
            kind,
            x: if matches!(
                kind,
                MarkerKind::VerticalAsymptote | MarkerKind::Discontinuity
            ) {
                Some(value)
            } else {
                None
            },
            y: if kind == MarkerKind::HorizontalAsymptote {
                Some(value)
            } else {
                None
            },
            label: asymptote.location.clone(),
            detail: asymptote.detail.clone(),
        });
    }
    markers
}

fn round6(value: f64) -> f64 {
    (value * 1_000_000.0).round() / 1_000_000.0
}

/// Structural family and parity classification from the parsed input AST only
/// (never presented as a computed CAS result).
pub fn structural_summary(source: &str, variable: &str) -> (String, Option<String>) {
    let Ok(Calculation::Expression(expr)) = parse(source) else {
        return ("function".to_string(), None);
    };
    let family = classify_family(&expr, variable);
    let parity = match compute_parity(&expr, variable) {
        Parity::Even => Some("even".to_string()),
        Parity::Odd => Some("odd".to_string()),
        Parity::Neither => None,
    };
    (family, parity)
}

fn classify_family(expr: &Expr, variable: &str) -> String {
    if let Some(degree) = polynomial_degree(expr, variable) {
        return if degree == 0 {
            "constant polynomial".to_string()
        } else {
            format!("polynomial of degree {degree}")
        };
    }
    let flags = collect_family_flags(expr, variable);
    if flags.rational && flags.other.is_empty() {
        "rational function".to_string()
    } else if flags.other.is_empty() && flags.has_var {
        "algebraic function".to_string()
    } else if !flags.other.is_empty() {
        let mut parts = Vec::new();
        if flags.rational {
            parts.push("rational".to_string());
        }
        for name in &flags.other {
            if !parts.iter().any(|part| part == name) {
                parts.push(name.clone());
            }
        }
        if parts.is_empty() {
            "elementary function".to_string()
        } else {
            format!("{} function", parts.join(" / "))
        }
    } else if flags.has_var {
        "function".to_string()
    } else {
        "constant".to_string()
    }
}

#[derive(Default)]
struct FamilyFlags {
    has_var: bool,
    rational: bool,
    other: Vec<String>,
}

fn collect_family_flags(expr: &Expr, variable: &str) -> FamilyFlags {
    let mut flags = FamilyFlags::default();
    visit_family(expr, variable, &mut flags, false);
    flags
}

fn visit_family(expr: &Expr, variable: &str, flags: &mut FamilyFlags, in_denominator: bool) {
    match expr {
        Expr::Ident { name, .. } => {
            if name == variable {
                flags.has_var = true;
                if in_denominator {
                    flags.rational = true;
                }
            }
        }
        Expr::Number { .. } | Expr::PhysicalConstant { .. } | Expr::UnitQuantity { .. } => {}
        Expr::Unary { expr, .. }
        | Expr::Factorial { expr, .. }
        | Expr::Derivative { expr, .. }
        | Expr::Quantity { value: expr, .. }
        | Expr::Conversion { expr, .. }
        | Expr::Transform { expr, .. } => visit_family(expr, variable, flags, in_denominator),
        Expr::Binary { op, lhs, rhs, .. } => {
            if matches!(op, BinaryOp::Div) {
                visit_family(lhs, variable, flags, in_denominator);
                visit_family(rhs, variable, flags, true);
            } else {
                visit_family(lhs, variable, flags, in_denominator);
                visit_family(rhs, variable, flags, in_denominator);
            }
        }
        Expr::Call { name, args, .. } => {
            let family = match name.as_str() {
                "sin" | "cos" | "tan" | "cot" | "sec" | "csc" | "asin" | "arcsin" | "acos"
                | "arccos" | "atan" | "arctan" => Some("trigonometric"),
                "sinh" | "cosh" | "tanh" => Some("hyperbolic"),
                "exp" => Some("exponential"),
                "log" | "ln" => Some("logarithmic"),
                "sqrt" | "abs" => Some("radical / absolute value"),
                "simplify" | "factor" | "expand" => None,
                _ => Some("special"),
            };
            if let Some(family) = family {
                flags.other.push(family.to_string());
            }
            for arg in args {
                visit_family(arg, variable, flags, in_denominator);
            }
        }
        _ => {}
    }
}

/// Polynomial degree in `variable`, or `None` when not a polynomial.
fn polynomial_degree(expr: &Expr, variable: &str) -> Option<u32> {
    match expr {
        Expr::Number { .. } | Expr::PhysicalConstant { .. } => Some(0),
        Expr::Ident { name, .. } => {
            if name == variable {
                Some(1)
            } else {
                // Other symbolic/constant names are treated as constants for
                // the structural summary only; the command already requires
                // exactly one free variable.
                Some(0)
            }
        }
        Expr::Unary { expr, .. } => polynomial_degree(expr, variable),
        Expr::Binary { op, lhs, rhs, .. } => match op {
            BinaryOp::Add | BinaryOp::Sub => {
                Some(polynomial_degree(lhs, variable)?.max(polynomial_degree(rhs, variable)?))
            }
            BinaryOp::Mul | BinaryOp::ImplicitMul => {
                Some(polynomial_degree(lhs, variable)? + polynomial_degree(rhs, variable)?)
            }
            BinaryOp::Div => {
                let denominator = rhs.as_ref();
                if polynomial_degree(denominator, variable) == Some(0) {
                    polynomial_degree(lhs, variable)
                } else {
                    None
                }
            }
            BinaryOp::Pow => {
                let base = polynomial_degree(lhs, variable)?;
                let exponent = constant_u32(rhs)?;
                if base == 0 {
                    Some(0)
                } else {
                    Some(base.checked_mul(exponent)?)
                }
            }
            BinaryOp::Cross => None,
        },
        Expr::Call { name, args, .. } if matches!(name.as_str(), "simplify" | "expand") => args
            .first()
            .and_then(|arg| polynomial_degree(arg, variable)),
        _ => None,
    }
}

fn constant_u32(expr: &Expr) -> Option<u32> {
    match expr {
        Expr::Number { value, .. } => value.parse::<u32>().ok(),
        Expr::Unary {
            op: crate::mathlang::ast::UnaryOp::Pos,
            expr,
            ..
        } => constant_u32(expr),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Parity {
    Even,
    Odd,
    Neither,
}

fn compute_parity(expr: &Expr, variable: &str) -> Parity {
    match expr {
        Expr::Number { .. } | Expr::PhysicalConstant { .. } => Parity::Even,
        Expr::Ident { name, .. } => {
            if name == variable {
                Parity::Odd
            } else {
                Parity::Even
            }
        }
        Expr::Unary { expr, .. } => compute_parity(expr, variable),
        Expr::Binary { op, lhs, rhs, .. } => {
            let left = compute_parity(lhs, variable);
            let right = compute_parity(rhs, variable);
            match op {
                BinaryOp::Add | BinaryOp::Sub => match (left, right) {
                    (Parity::Even, Parity::Even) => Parity::Even,
                    (Parity::Odd, Parity::Odd) => Parity::Odd,
                    _ => Parity::Neither,
                },
                BinaryOp::Mul | BinaryOp::ImplicitMul | BinaryOp::Div => match (left, right) {
                    (Parity::Even, Parity::Even) | (Parity::Odd, Parity::Odd) => Parity::Even,
                    (Parity::Even, Parity::Odd) | (Parity::Odd, Parity::Even) => Parity::Odd,
                    _ => Parity::Neither,
                },
                BinaryOp::Pow => match constant_u32(rhs) {
                    Some(0) => Parity::Even,
                    Some(exponent) => match left {
                        Parity::Even => Parity::Even,
                        Parity::Odd if exponent % 2 == 0 => Parity::Even,
                        Parity::Odd => Parity::Odd,
                        Parity::Neither => Parity::Neither,
                    },
                    None => Parity::Neither,
                },
                BinaryOp::Cross => Parity::Neither,
            }
        }
        Expr::Call { name, args, .. } => match name.as_str() {
            "sin" | "tan" | "sinh" | "tanh" | "asin" | "atan" => {
                if args
                    .first()
                    .is_some_and(|arg| compute_parity(arg, variable) == Parity::Odd)
                {
                    Parity::Odd
                } else {
                    Parity::Neither
                }
            }
            "cos" | "cosh" => {
                if args
                    .first()
                    .is_some_and(|arg| compute_parity(arg, variable) == Parity::Even)
                {
                    Parity::Even
                } else {
                    Parity::Neither
                }
            }
            "abs" => {
                if args
                    .first()
                    .is_some_and(|arg| compute_parity(arg, variable) == Parity::Even)
                {
                    Parity::Even
                } else {
                    Parity::Neither
                }
            }
            "simplify" | "expand" => args
                .first()
                .map(|arg| compute_parity(arg, variable))
                .unwrap_or(Parity::Even),
            _ => Parity::Neither,
        },
        _ => Parity::Neither,
    }
}

/// Generate a CSV table for notable values.
pub fn notable_values_csv(values: &[NotableValue], var: &str) -> String {
    let mut out = format!("{var},f,f',f''\n");
    for value in values {
        out.push_str(&csv_field(&value.x));
        out.push(',');
        out.push_str(&csv_field(&value.f));
        out.push(',');
        out.push_str(&csv_field(&value.f1));
        out.push(',');
        out.push_str(&csv_field(&value.f2));
        out.push('\n');
    }
    out
}

/// Generate a CSV table for real and complex roots.
pub fn roots_csv(roots: &RootsSection, var: &str) -> String {
    let mut out = format!("{var},kind,expression,approximation,multiplicity,interval\n");
    for (kind, entries) in [("real", &roots.real), ("complex", &roots.complex)] {
        for root in entries {
            let numeric = root
                .numeric
                .map(|value| value.to_string())
                .unwrap_or_default();
            out.push_str(&csv_field(&numeric));
            out.push(',');
            out.push_str(kind);
            out.push(',');
            out.push_str(&csv_field(&root.expression));
            out.push(',');
            out.push_str(&csv_field(root.approximation.as_deref().unwrap_or("")));
            out.push(',');
            if let Some(multiplicity) = root.multiplicity {
                out.push_str(&multiplicity.to_string());
            }
            out.push(',');
            out.push_str(&csv_field(root.interval.as_deref().unwrap_or("")));
            out.push('\n');
        }
    }
    out
}

fn csv_field(value: &str) -> String {
    if value.contains([',', '"', '\n']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

/// Deterministic plain-text summary for one stationary-point table.
pub fn stationary_csv(points: &[StationaryEntry], var: &str) -> String {
    let mut out = format!("{var},f({var}),classification,second_derivative\n");
    for point in points {
        out.push_str(&csv_field(&point.x));
        out.push(',');
        out.push_str(&csv_field(&point.y));
        out.push(',');
        out.push_str(&csv_field(&point.classification));
        out.push(',');
        out.push_str(&csv_field(point.second_derivative.as_deref().unwrap_or("")));
        out.push('\n');
    }
    out
}

/// Parameter map used by the plot export helpers when no labels exist.
pub fn plot_marker_counts(markers: &[PlotMarker]) -> BTreeMap<MarkerKindKey, usize> {
    let mut map = BTreeMap::new();
    for marker in markers {
        *map.entry(MarkerKindKey::from_kind(marker.kind))
            .or_insert(0) += 1;
    }
    map
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MarkerKindKey {
    Root,
    Extremum,
    Inflection,
    Asymptote,
    Discontinuity,
}

impl MarkerKindKey {
    fn from_kind(kind: MarkerKind) -> Self {
        match kind {
            MarkerKind::Root => Self::Root,
            MarkerKind::Minimum
            | MarkerKind::Maximum
            | MarkerKind::Saddle
            | MarkerKind::CriticalPoint => Self::Extremum,
            MarkerKind::StationaryInflection | MarkerKind::Inflection => Self::Inflection,
            MarkerKind::VerticalAsymptote | MarkerKind::HorizontalAsymptote => Self::Asymptote,
            MarkerKind::Discontinuity => Self::Discontinuity,
        }
    }
}

/// Ensure a source expression is available for the editor (friendlier than raw
/// backend text, while falling back safely).
pub fn insert_text_for_form(entry: &FormEntry) -> String {
    if entry.friendly_valid {
        entry.friendly_expression.clone()
    } else {
        entry.expression.clone()
    }
}
