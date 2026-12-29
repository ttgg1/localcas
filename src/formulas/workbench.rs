//! Pure Formula Workbench derivation, unit resolution, state, and expression
//! construction. No egui, worker, or I/O dependencies.

use std::collections::BTreeMap;

use crate::cas::BackendCapabilities;
use crate::cas::BackendFeature;
use crate::mathlang::ast::{Calculation, Expr};
use crate::mathlang::expression_free_variables;
use crate::mathlang::lexer::{lex, TokenKind};
use crate::mathlang::names::{is_imaginary_unit_name, is_reserved_constant_name};
use crate::mathlang::parse;
use crate::mathlang::units::{composite_unit_dimension, UnitDimension};
use crate::plot::parse_parameter_text;

use super::model::{Formula, FormulaVariable};

pub const DIMENSIONLESS_UNIT: &str = "dimensionless";

/// One canonical unit resolved from a formula variable legend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkbenchUnit {
    /// Canonical unit label shown in chips/selectors (`dimensionless` when no
    /// units are carried).
    pub label: String,
    /// Parseable unit expression used in friendly input; `None` when
    /// dimensionless.
    pub expression: Option<String>,
    pub dimension: UnitDimension,
    pub affine: bool,
}

impl WorkbenchUnit {
    pub fn is_dimensionless(&self) -> bool {
        self.expression.is_none()
    }
}

/// One editable scalar input variable in the workbench.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkbenchInputSpec {
    pub symbol: String,
    pub meaning: String,
    pub unit: WorkbenchUnit,
}

/// Resolved evaluable Formula Workbench specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormulaWorkbenchSpec {
    pub expression: String,
    pub output_symbol: String,
    pub output_meaning: Option<String>,
    pub output_unit: WorkbenchUnit,
    pub inputs: Vec<WorkbenchInputSpec>,
    pub uses_units: bool,
}

/// Whether a formula exposes an evaluable workbench or an explicit reason it
/// cannot be evaluated numerically.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormulaWorkbench {
    Available(Box<FormulaWorkbenchSpec>),
    Unavailable(String),
}

/// Editable state for one variable input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkbenchInputState {
    pub value: String,
    pub unit: String,
    pub unit_query: String,
    pub error: Option<String>,
}

impl WorkbenchInputState {
    pub fn new(unit: &str) -> Self {
        Self {
            value: String::new(),
            unit: unit.to_string(),
            unit_query: String::new(),
            error: None,
        }
    }
}

/// Workbench calculation lifecycle shown in the output strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkbenchStatus {
    Idle,
    Pending,
    Success { text: String, latex: Option<String> },
    Error(String),
}

/// Mutable workbench state for the currently selected formula.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormulaWorkbenchState {
    pub inputs: Vec<WorkbenchInputState>,
    pub output_unit: String,
    pub output_unit_query: String,
    pub output_error: Option<String>,
    pub status: WorkbenchStatus,
    pub request_token: u64,
}

impl FormulaWorkbenchState {
    pub fn new(spec: &FormulaWorkbenchSpec) -> Self {
        Self {
            inputs: spec
                .inputs
                .iter()
                .map(|input| WorkbenchInputState::new(&input.unit.label))
                .collect(),
            output_unit: spec.output_unit.label.clone(),
            output_unit_query: String::new(),
            output_error: None,
            status: WorkbenchStatus::Idle,
            request_token: 0,
        }
    }

    /// Invalidate any in-flight calculation and clear the visible result when
    /// an input or unit changes.
    pub fn invalidate(&mut self) {
        self.request_token = self.next_token();
        self.status = WorkbenchStatus::Idle;
    }

    pub fn next_token(&mut self) -> u64 {
        self.request_token = self.request_token.wrapping_add(1);
        if self.request_token == 0 {
            self.request_token = 1;
        }
        self.request_token
    }

    pub fn set_success(&mut self, token: u64, text: String, latex: Option<String>) -> bool {
        if token != self.request_token {
            return false;
        }
        self.status = WorkbenchStatus::Success { text, latex };
        true
    }

    pub fn set_error(&mut self, token: u64, message: String) -> bool {
        if token != self.request_token {
            return false;
        }
        self.status = WorkbenchStatus::Error(message);
        true
    }
}

/// Active workbench session cached by the browser for one selected formula.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormulaWorkbenchSession {
    pub formula_id: String,
    pub spec: FormulaWorkbenchSpec,
    pub state: FormulaWorkbenchState,
}

impl FormulaWorkbenchSession {
    pub fn new(formula_id: impl Into<String>, spec: FormulaWorkbenchSpec) -> Self {
        let state = FormulaWorkbenchState::new(&spec);
        Self {
            formula_id: formula_id.into(),
            spec,
            state,
        }
    }
}

/// Whether the active backend can evaluate this workbench honestly.
pub fn workbench_backend_supported(
    spec: &FormulaWorkbenchSpec,
    capabilities: &BackendCapabilities,
) -> bool {
    !spec.uses_units || capabilities.supports(BackendFeature::UnitsConversions)
}

/// Normalize display unit text from the formula JSON into a strict friendly
/// unit expression.
fn normalize_unit_source(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return DIMENSIONLESS_UNIT.to_string();
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower == DIMENSIONLESS_UNIT || lower.starts_with("dimensionless ") {
        return DIMENSIONLESS_UNIT.to_string();
    }
    let mut text = trimmed
        .replace("deg C", "degC")
        .replace("deg F", "degF")
        .replace("°C", "degC")
        .replace("°F", "degF");
    if let Some(inner) = text
        .strip_prefix("1/sqrt(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        text = format!("({inner})^(-1/2)");
    } else if let Some(denominator) = text.strip_prefix("1/") {
        text = format!("({denominator})^-1");
    }
    text
}

/// Parse and resolve one formula unit label or picker token.
pub fn resolve_unit(raw: &str) -> Result<WorkbenchUnit, String> {
    let source = normalize_unit_source(raw);
    if source == DIMENSIONLESS_UNIT {
        return Ok(WorkbenchUnit {
            label: DIMENSIONLESS_UNIT.to_string(),
            expression: None,
            dimension: UnitDimension::DIMENSIONLESS,
            affine: false,
        });
    }
    let parsed = crate::mathlang::parse_unit(&source)
        .map_err(|_| format!("unit `{}` is not in the offline unit catalog.", raw.trim()))?;
    let dimension = composite_unit_dimension(&parsed)
        .ok_or_else(|| format!("unit `{}` is not in the offline unit catalog.", raw.trim()))?;
    let expression = parsed.canonical_string();
    let affine = parsed.factors.len() == 1
        && parsed.factors[0].exponent.is_one()
        && matches!(parsed.factors[0].id.as_str(), "degC" | "degF");
    Ok(WorkbenchUnit {
        label: expression.clone(),
        expression: Some(expression),
        dimension,
        affine,
    })
}

fn friendly_variable_symbol(symbol: &str) -> bool {
    let trimmed = symbol.trim();
    if trimmed.is_empty() || trimmed != symbol {
        return false;
    }
    let mut chars = trimmed.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    if !chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_') {
        return false;
    }
    !is_reserved_constant_name(trimmed) && !is_imaginary_unit_name(trimmed)
}

fn unavailable(reason: impl Into<String>) -> FormulaWorkbench {
    FormulaWorkbench::Unavailable(reason.into())
}

/// Derive the evaluable workbench specification or explicit unavailability
/// reason from formula metadata.
pub fn formula_workbench(formula: &Formula) -> FormulaWorkbench {
    let Some(expression) = formula
        .expression
        .as_deref()
        .map(str::trim)
        .filter(|expression| !expression.is_empty())
    else {
        if let Some(reason) = formula
            .workbench_unavailable
            .as_deref()
            .map(str::trim)
            .filter(|reason| !reason.is_empty())
        {
            return unavailable(reason);
        }
        return unavailable(
            "No machine-readable expression metadata is defined for this formula; use the calculator directly or add expression metadata.",
        );
    };
    let Some(output_symbol) = formula
        .output_symbol
        .as_deref()
        .map(str::trim)
        .filter(|symbol| !symbol.is_empty())
    else {
        return unavailable("Machine-readable expression metadata has no explicit output symbol.");
    };
    if !friendly_variable_symbol(output_symbol) {
        return unavailable(format!(
            "Output symbol `{output_symbol}` is not a plain friendly identifier; use the calculator directly."
        ));
    }
    let Some(output_variable) = formula
        .variables
        .iter()
        .find(|variable| variable.symbol == output_symbol)
    else {
        return unavailable(format!(
            "Output symbol `{output_symbol}` is missing from the variable legend."
        ));
    };

    let mut inputs = Vec::new();
    for variable in &formula.variables {
        if variable.symbol == output_symbol {
            continue;
        }
        if !friendly_variable_symbol(&variable.symbol) {
            return unavailable(format!(
                "Variable symbol `{}` is not a plain friendly identifier; use the calculator directly.",
                variable.symbol
            ));
        }
        let unit = match resolve_unit(&variable.units) {
            Ok(unit) => unit,
            Err(message) => {
                return unavailable(format!(
                    "Variable `{}` units are unavailable: {message}",
                    variable.symbol
                ));
            }
        };
        inputs.push(WorkbenchInputSpec {
            symbol: variable.symbol.clone(),
            meaning: variable.meaning.clone(),
            unit,
        });
    }
    if inputs.is_empty() {
        return unavailable("Formula has no input variables to fill in.");
    }
    let output_unit = match resolve_unit(&output_variable.units) {
        Ok(unit) => unit,
        Err(message) => {
            return unavailable(format!(
                "Output `{output_symbol}` units are unavailable: {message}"
            ));
        }
    };

    let parsed = match parse(expression) {
        Ok(Calculation::Expression(expr)) => expr,
        Ok(_) => {
            return unavailable("Machine-readable expression must be a single scalar expression.");
        }
        Err(diagnostics) => {
            let detail = diagnostics
                .into_iter()
                .map(|diagnostic| diagnostic.message)
                .collect::<Vec<_>>()
                .join("; ");
            return unavailable(format!(
                "Machine-readable expression is not valid friendly syntax: {detail}"
            ));
        }
    };
    if !expr_is_scalar(&parsed) {
        return unavailable("Machine-readable expression must be a single scalar expression.");
    }
    let free_variables = expression_free_variables(&parsed);
    let input_symbols: Vec<&str> = inputs.iter().map(|input| input.symbol.as_str()).collect();
    for (name, _) in &free_variables {
        if input_symbols.iter().any(|symbol| *symbol == name)
            || is_reserved_constant_name(name)
            || is_imaginary_unit_name(name)
        {
            continue;
        }
        return unavailable(format!(
            "Machine-readable expression references unknown variable `{name}`."
        ));
    }
    for input in &inputs {
        if !free_variables.iter().any(|(name, _)| name == &input.symbol) {
            return unavailable(format!(
                "Machine-readable expression does not use input variable `{}`.",
                input.symbol
            ));
        }
    }
    if let Err(diagnostics) = crate::mathlang::compile(expression) {
        let detail = diagnostics
            .into_iter()
            .map(|diagnostic| diagnostic.message)
            .collect::<Vec<_>>()
            .join("; ");
        return unavailable(format!(
            "Machine-readable expression cannot be lowered: {detail}"
        ));
    }

    let uses_units = output_unit.expression.is_some()
        || inputs.iter().any(|input| input.unit.expression.is_some());
    FormulaWorkbench::Available(Box::new(FormulaWorkbenchSpec {
        expression: expression.to_string(),
        output_symbol: output_symbol.to_string(),
        output_meaning: Some(output_variable.meaning.clone()),
        output_unit,
        inputs,
        uses_units,
    }))
}

fn validate_input_value(text: &str) -> Result<String, String> {
    let value = parse_parameter_text(text).map_err(|error| match error {
        crate::plot::ParameterValueError::Blank => "enter a finite number".to_string(),
        crate::plot::ParameterValueError::InvalidNumber => "enter a valid number".to_string(),
        crate::plot::ParameterValueError::NonFinite => "value must be finite".to_string(),
    })?;
    let trimmed = text.trim();
    if trimmed.parse::<f64>().map(|parsed| parsed.is_finite()) == Ok(true) {
        Ok(trimmed.to_string())
    } else {
        Ok(crate::plot::format_parameter_value(value))
    }
}

fn validate_unit_choice(
    chosen: &str,
    expected: &WorkbenchUnit,
    subject: &str,
) -> Result<WorkbenchUnit, String> {
    let unit = resolve_unit(chosen).map_err(|message| {
        format!(
            "Unit `{}` for {subject} is unavailable: {message}",
            chosen.trim()
        )
    })?;
    if !unit.dimension.compatible(&expected.dimension) {
        return Err(format!(
            "Unit `{}` is not compatible with {subject}'s canonical unit `{}`.",
            chosen.trim(),
            expected.label
        ));
    }
    Ok(unit)
}

fn input_replacement(
    value: &str,
    chosen_unit: &WorkbenchUnit,
    canonical: &WorkbenchUnit,
) -> String {
    let Some(canonical_expr) = canonical.expression.as_deref() else {
        return format!("({value})");
    };
    if chosen_unit.label == canonical.label {
        return format!("({value} {canonical_expr})");
    }
    let chosen_expr = chosen_unit.expression.as_deref().unwrap_or(canonical_expr);
    format!("(({value} {chosen_expr}) to {canonical_expr})")
}

fn substitute_expression(
    expression: &str,
    replacements: &BTreeMap<&str, Option<String>>,
) -> String {
    let Ok(tokens) = lex(expression) else {
        return expression.to_string();
    };
    let mut out = String::new();
    let mut cursor = 0usize;
    for token in tokens {
        if let TokenKind::Ident(name) = &token.kind {
            if let Some(Some(replacement)) = replacements.get(name.as_str()) {
                out.push_str(&expression[cursor..token.span.start]);
                out.push_str(replacement);
                cursor = token.span.end;
            }
        }
    }
    out.push_str(&expression[cursor..]);
    out
}

impl FormulaWorkbenchState {
    /// Validate every row and output unit, updating row errors while
    /// preserving all entered text, and build the friendly expression to send
    /// through the normal lowering/worker path.
    pub fn validate_and_build(&mut self, spec: &FormulaWorkbenchSpec) -> Result<String, String> {
        let mut first_error: Option<String> = None;
        self.output_error = None;
        let mut replacements: BTreeMap<&str, Option<String>> = BTreeMap::new();
        for (index, input_spec) in spec.inputs.iter().enumerate() {
            let Some(input_state) = self.inputs.get_mut(index) else {
                continue;
            };
            let mut error: Option<String> = None;
            let value = match validate_input_value(&input_state.value) {
                Ok(value) => Some(value),
                Err(message) => {
                    error = Some(format!("{}: {message}.", input_spec.symbol));
                    None
                }
            };
            let chosen_unit = if input_spec.unit.is_dimensionless() {
                Ok(input_spec.unit.clone())
            } else {
                validate_unit_choice(
                    &input_state.unit,
                    &input_spec.unit,
                    &format!("`{}`", input_spec.symbol),
                )
            };
            if error.is_none() {
                if let Err(message) = &chosen_unit {
                    error = Some(message.clone());
                }
            }
            input_state.error = error.clone();
            if let Some(message) = error {
                if first_error.is_none() {
                    first_error = Some(message);
                }
                replacements.insert(input_spec.symbol.as_str(), None);
                continue;
            }
            let value = value.expect("value validated when no error");
            let chosen_unit = chosen_unit.expect("unit validated when no error");
            replacements.insert(
                input_spec.symbol.as_str(),
                Some(input_replacement(&value, &chosen_unit, &input_spec.unit)),
            );
        }
        let output_unit = if spec.output_unit.is_dimensionless() {
            Ok(spec.output_unit.clone())
        } else {
            validate_unit_choice(
                &self.output_unit,
                &spec.output_unit,
                &format!("output `{}`", spec.output_symbol),
            )
        };
        if let Err(message) = &output_unit {
            self.output_error = Some(message.clone());
            if first_error.is_none() {
                first_error = Some(message.clone());
            }
        }
        if let Some(message) = first_error {
            return Err(message);
        }
        let output_unit = output_unit.expect("output unit validated when no error");
        let mut expression = substitute_expression(&spec.expression, &replacements);
        if let Some(output_expr) = spec.output_unit.expression.as_deref() {
            if output_unit.label != spec.output_unit.label {
                let selected = output_unit.expression.as_deref().unwrap_or(output_expr);
                expression = format!("({expression}) to {selected}");
            }
        }
        Ok(expression)
    }

    /// Build a best-effort substituted preview without mutating errors or
    /// status. Blank or invalid fields keep their symbol placeholder.
    pub fn preview_expression(&self, spec: &FormulaWorkbenchSpec) -> String {
        let mut replacements: BTreeMap<&str, Option<String>> = BTreeMap::new();
        for (index, input_spec) in spec.inputs.iter().enumerate() {
            let Some(input_state) = self.inputs.get(index) else {
                replacements.insert(input_spec.symbol.as_str(), None);
                continue;
            };
            let value = validate_input_value(&input_state.value).ok();
            let chosen = if input_spec.unit.is_dimensionless() {
                Some(input_spec.unit.clone())
            } else {
                validate_unit_choice(
                    &input_state.unit,
                    &input_spec.unit,
                    &format!("`{}`", input_spec.symbol),
                )
                .ok()
            };
            let replacement = match (value, chosen) {
                (Some(value), Some(chosen)) => {
                    Some(input_replacement(&value, &chosen, &input_spec.unit))
                }
                _ => None,
            };
            replacements.insert(input_spec.symbol.as_str(), replacement);
        }
        let mut expression = substitute_expression(&spec.expression, &replacements);
        if let Some(output_expr) = spec.output_unit.expression.as_deref() {
            if let Ok(selected_unit) = validate_unit_choice(
                &self.output_unit,
                &spec.output_unit,
                &format!("output `{}`", spec.output_symbol),
            ) {
                if selected_unit.label != spec.output_unit.label {
                    let selected = selected_unit.expression.as_deref().unwrap_or(output_expr);
                    expression = format!("({expression}) to {selected}");
                }
            }
        }
        expression
    }
}

/// Unit-picker rows for one workbench unit, filtered to compatible canonical
/// dimensions and reusing the shared offline unit catalog metadata.
pub fn workbench_unit_rows(unit: &WorkbenchUnit, query: &str) -> Vec<crate::assist::AssistRow> {
    if unit.is_dimensionless() {
        return Vec::new();
    }
    let mut rows = crate::assist::unit_picker_rows(query, Some(unit.dimension));
    if !rows.iter().any(|row| row.insert_text == unit.label) {
        let detail = if unit.affine {
            "affine temperature unit"
        } else {
            "formula canonical unit"
        };
        rows.insert(
            0,
            crate::assist::AssistRow {
                kind: crate::assist::AssistKind::Unit,
                display: unit.label.clone(),
                detail: detail.to_string(),
                insert_text: unit.label.clone(),
                signature: unit.label.clone(),
                description: detail.to_string(),
                example: String::new(),
                meta: String::new(),
                group: Some("Formula canonical unit".to_string()),
            },
        );
    }
    rows
}

/// Check that all declared input variables are consumed by the expression.
/// Intended for catalog validation tests.
pub fn expression_uses_all_inputs(formula: &Formula) -> bool {
    let Some(expression) = formula.expression.as_deref() else {
        return false;
    };
    let Ok(Calculation::Expression(expr)) = parse(expression) else {
        return false;
    };
    let used: Vec<String> = expression_free_variables(&expr)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    formula
        .variables
        .iter()
        .filter(|variable| Some(variable.symbol.as_str()) != formula.output_symbol.as_deref())
        .all(|variable| used.iter().any(|name| name == &variable.symbol))
}

/// Validate that a variable's units resolve for workbench use.
pub fn variable_units_supported(variable: &FormulaVariable) -> bool {
    resolve_unit(&variable.units).is_ok()
}

fn expr_is_scalar(expr: &Expr) -> bool {
    match expr {
        Expr::Number { .. }
        | Expr::Ident { .. }
        | Expr::PhysicalConstant { .. }
        | Expr::UnitQuantity { .. }
        | Expr::Taylor { .. }
        | Expr::NInt { .. }
        | Expr::FindRoot { .. }
        | Expr::NSolve { .. } => true,
        Expr::Unary { expr, .. } | Expr::Factorial { expr, .. } => expr_is_scalar(expr),
        Expr::Prime { arg, .. } => arg.as_deref().is_none_or(expr_is_scalar),
        Expr::Binary { lhs, rhs, .. } => expr_is_scalar(lhs) && expr_is_scalar(rhs),
        Expr::Call { args, .. } => args.iter().all(expr_is_scalar),
        Expr::Quantity { value, .. } => expr_is_scalar(value),
        Expr::Conversion { expr, .. } => expr_is_scalar(expr),
        Expr::Vector { .. }
        | Expr::Matrix { .. }
        | Expr::Equation { .. }
        | Expr::EquationList { .. }
        | Expr::Integral { .. }
        | Expr::Derivative { .. }
        | Expr::Limit { .. }
        | Expr::SumProduct { .. }
        | Expr::Plot { .. }
        | Expr::Ode { .. }
        | Expr::Pde { .. }
        | Expr::Transform { .. } => false,
    }
}

/// Validate an expression AST contains no non-scalar/material constructs.
pub fn expression_is_scalar(expression: &str) -> bool {
    match parse(expression) {
        Ok(Calculation::Expression(expr)) => expr_is_scalar(&expr),
        _ => false,
    }
}
