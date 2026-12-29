//! Pure plot specification, parameter discovery/validation, formatting, CSV,
//! and hover-readout helpers. No egui, worker, or I/O dependencies.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use super::model::{PlotData, PlotSeries, MAX_PLOT_SERIES};
use crate::mathlang::ast::{Calculation, Expr};
use crate::mathlang::expression_free_variables;
use crate::mathlang::names::{is_imaginary_unit_name, is_reserved_constant_name};
use crate::mathlang::parse;
use crate::mathlang::sage::expr_to_friendly_source;

/// Default value for every discovered plot parameter.
pub const DEFAULT_PARAMETER_VALUE: f64 = 1.0;
/// Compact default minimum slider bound for plot parameters.
pub const DEFAULT_PARAMETER_MIN: f64 = -5.0;
/// Compact default maximum slider bound for plot parameters.
pub const DEFAULT_PARAMETER_MAX: f64 = 5.0;
/// Default slider step for plot parameters.
pub const DEFAULT_PARAMETER_STEP: f64 = 0.1;
/// Effective default lower bound when a plot omits explicit bounds.
pub const DEFAULT_PLOT_LOWER: &str = "-5";
/// Effective default upper bound when a plot omits explicit bounds.
pub const DEFAULT_PLOT_UPPER: &str = "5";

/// One editable plot parameter with a deterministic default and compact
/// slider bounds. Numeric text entry may move [`value`](Self::value) outside
/// `min..=max`; [`slider_bounds`](Self::slider_bounds) expands to include it.
#[derive(Debug, Clone, PartialEq)]
pub struct PlotParameter {
    pub name: String,
    pub value: f64,
    pub default: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

impl PlotParameter {
    /// Create a parameter with defaults `1.0`, range `-5.0..=5.0`, step `0.1`.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: DEFAULT_PARAMETER_VALUE,
            default: DEFAULT_PARAMETER_VALUE,
            min: DEFAULT_PARAMETER_MIN,
            max: DEFAULT_PARAMETER_MAX,
            step: DEFAULT_PARAMETER_STEP,
        }
    }

    /// Restore the deterministic default value.
    pub fn reset(&mut self) {
        self.value = self.default;
    }

    pub fn is_default(&self) -> bool {
        self.value == self.default
    }

    /// Validate a finite value and update `value`; invalid values leave the
    /// previous valid value unchanged. Out-of-range finite values are accepted.
    pub fn set_value(&mut self, value: f64) -> Result<f64, ParameterValueError> {
        let value = validate_parameter_value(value)?;
        self.value = value;
        Ok(value)
    }

    /// Parse locale-independent numeric text and update `value`; invalid text
    /// leaves the previous valid value unchanged.
    pub fn set_text(&mut self, text: &str) -> Result<f64, ParameterValueError> {
        let value = parse_parameter_text(text)?;
        self.value = value;
        Ok(value)
    }

    /// Slider bounds expanded outward to include an out-of-range value.
    pub fn slider_bounds(&self) -> (f64, f64) {
        expand_slider_bounds(self.min, self.max, self.value)
    }

    /// Positive finite step used for slider/keyboard stepping.
    pub fn effective_step(&self) -> f64 {
        if self.step.is_finite() && self.step > 0.0 {
            self.step
        } else {
            DEFAULT_PARAMETER_STEP
        }
    }

    /// Snap `value` to the nearest slider step, avoiding floating noise.
    pub fn snap_to_step(&self, value: f64) -> f64 {
        if !value.is_finite() {
            return value;
        }
        let step = self.effective_step();
        let inverted = 1.0 / step;
        let steps = (value * inverted).round();
        if !steps.is_finite() {
            return value;
        }
        let snapped = steps / inverted;
        if snapped == 0.0 {
            0.0
        } else {
            snapped
        }
    }

    /// Slider position for `value` as a percentage in `0.0..=100.0` of the
    /// expanded slider range.
    pub fn slider_percent(&self, value: f64) -> f64 {
        if !value.is_finite() {
            return 0.0;
        }
        let (low, high) = self.slider_bounds();
        if high <= low {
            return 0.0;
        }
        ((value - low) / (high - low) * 100.0).clamp(0.0, 100.0)
    }

    /// Value at slider percentage `percent` in `0.0..=100.0`.
    pub fn value_from_percent(&self, percent: f64) -> f64 {
        let (low, high) = self.slider_bounds();
        let fraction = if percent.is_finite() {
            percent.clamp(0.0, 100.0) / 100.0
        } else {
            0.0
        };
        low + (high - low) * fraction
    }
}

/// Expand default slider bounds outward so an out-of-range finite value stays
/// reachable on the slider.
pub fn expand_slider_bounds(min: f64, max: f64, value: f64) -> (f64, f64) {
    let mut low = if min.is_finite() {
        min
    } else {
        DEFAULT_PARAMETER_MIN
    };
    let mut high = if max.is_finite() {
        max
    } else {
        DEFAULT_PARAMETER_MAX
    };
    if low > high {
        std::mem::swap(&mut low, &mut high);
    }
    if value.is_finite() {
        low = low.min(value);
        high = high.max(value);
    }
    (low, high)
}

/// Restore every parameter in `parameters` to its default value.
pub fn reset_parameters(parameters: &mut [PlotParameter]) {
    for parameter in parameters {
        parameter.reset();
    }
}

/// Reason a parameter text/value entry was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterValueError {
    Blank,
    InvalidNumber,
    NonFinite,
}

impl fmt::Display for ParameterValueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Blank => write!(f, "enter a finite number"),
            Self::InvalidNumber => write!(f, "enter a valid number"),
            Self::NonFinite => write!(f, "value must be finite"),
        }
    }
}

impl std::error::Error for ParameterValueError {}

/// Validate that a parameter value is finite; negative zero is canonicalized.
pub fn validate_parameter_value(value: f64) -> Result<f64, ParameterValueError> {
    if !value.is_finite() {
        return Err(ParameterValueError::NonFinite);
    }
    Ok(if value == 0.0 { 0.0 } else { value })
}

/// Parse locale-independent decimal/scientific parameter text, rejecting
/// blank text, non-numeric text (including comma decimals), NaN, and infinity.
pub fn parse_parameter_text(text: &str) -> Result<f64, ParameterValueError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(ParameterValueError::Blank);
    }
    let value = trimmed
        .parse::<f64>()
        .map_err(|_| ParameterValueError::InvalidNumber)?;
    validate_parameter_value(value)
}

/// One source-preserving friendly expression series in a plot specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlotSeriesSpec {
    pub expression: String,
    pub label: String,
}

/// Parsed friendly plot specification and its discovered parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct PlotSpec {
    /// Trimmed original input text.
    pub input: String,
    /// Expression series (vector plot literals keep item order and labels).
    pub series: Vec<PlotSeriesSpec>,
    /// Plot variable.
    pub var: String,
    /// Friendly lower-bound source, when explicitly provided.
    pub lower: Option<String>,
    /// Friendly upper-bound source, when explicitly provided.
    pub upper: Option<String>,
    /// Discovered free parameters initialized to defaults.
    pub parameters: Vec<PlotParameter>,
}

impl PlotSpec {
    pub fn parameter_names(&self) -> Vec<&str> {
        self.parameters
            .iter()
            .map(|parameter| parameter.name.as_str())
            .collect()
    }

    pub fn parameter_defaults(&self) -> BTreeMap<String, f64> {
        self.parameters
            .iter()
            .map(|parameter| (parameter.name.clone(), parameter.default))
            .collect()
    }

    pub fn parameter_values(&self) -> BTreeMap<String, f64> {
        self.parameters
            .iter()
            .map(|parameter| (parameter.name.clone(), parameter.value))
            .collect()
    }

    /// Readable current expression plus parameter substitutions.
    pub fn summary_with_parameters(&self, parameters: &[PlotParameter]) -> String {
        format_plot_summary(self, parameters)
    }

    /// Lower/upper bound source strings, using the default `-5..5` range when
    /// the input omitted explicit bounds.
    pub fn bound_sources(&self) -> (String, String) {
        (
            self.lower
                .clone()
                .unwrap_or_else(|| DEFAULT_PLOT_LOWER.to_string()),
            self.upper
                .clone()
                .unwrap_or_else(|| DEFAULT_PLOT_UPPER.to_string()),
        )
    }
}

/// Build a canonical friendly plot call with explicit numeric bounds while
/// preserving the plot variable and every series expression in source order.
/// This reuses the existing explicit-bound lowering path without a second
/// parser or solver.
pub fn plot_input_with_bounds(spec: &PlotSpec, lower: &str, upper: &str) -> String {
    let var = &spec.var;
    if spec.series.len() == 1 {
        let expression = spec
            .series
            .first()
            .map(|series| series.expression.trim())
            .filter(|expression| !expression.is_empty())
            .unwrap_or(spec.input.trim());
        format!("plot({expression}, {var}={lower}..{upper})")
    } else {
        let expressions = spec
            .series
            .iter()
            .map(|series| series.expression.trim())
            .collect::<Vec<_>>()
            .join(", ");
        format!("plot([{expressions}], {var}={lower}..{upper})")
    }
}

/// Errors from deriving a pure plot specification or discovering parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlotSpecError {
    EmptyInput,
    Parse(String),
    LegacyRawSage,
    NotAPlot,
    UnsupportedAst { detail: String },
    NoSeries,
    TooManySeries { count: usize },
}

impl fmt::Display for PlotSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "enter a plot expression"),
            Self::Parse(message) => write!(f, "invalid plot input: {message}"),
            Self::LegacyRawSage => write!(
                f,
                "raw `sage:` plots are legacy raster-only plots and have no interactive plot specification"
            ),
            Self::NotAPlot => write!(f, "input is not a friendly plot expression"),
            Self::UnsupportedAst { detail } => {
                write!(f, "unsupported plot expression: {detail}")
            }
            Self::NoSeries => write!(f, "plot has no series expressions"),
            Self::TooManySeries { count } => write!(
                f,
                "plot has {count} series (maximum {MAX_PLOT_SERIES})"
            ),
        }
    }
}

impl std::error::Error for PlotSpecError {}

/// Derive a pure [`PlotSpec`] from friendly plot input, excluding current
/// session variable names from discovered parameters.
pub fn plot_spec_from_input(
    input: &str,
    session_var_names: &[String],
) -> Result<PlotSpec, PlotSpecError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(PlotSpecError::EmptyInput);
    }
    let calculation = parse(trimmed).map_err(|diagnostics| {
        let message = diagnostics
            .into_iter()
            .map(|diagnostic| match diagnostic.hint {
                Some(hint) => format!("{} ({hint})", diagnostic.message),
                None => diagnostic.message,
            })
            .collect::<Vec<_>>()
            .join("; ");
        PlotSpecError::Parse(message)
    })?;

    let plot = match calculation {
        Calculation::RawSage { .. } => return Err(PlotSpecError::LegacyRawSage),
        Calculation::Expression(plot @ Expr::Plot { .. }) => plot,
        Calculation::Expression(_)
        | Calculation::Assignment { .. }
        | Calculation::ConstantDeclaration { .. } => return Err(PlotSpecError::NotAPlot),
    };
    plot_spec_from_plot(&plot, trimmed, session_var_names)
}

fn plot_spec_from_plot(
    plot: &Expr,
    input: &str,
    session_var_names: &[String],
) -> Result<PlotSpec, PlotSpecError> {
    let Expr::Plot {
        expr,
        var,
        lower,
        upper,
        ..
    } = plot
    else {
        return Err(PlotSpecError::NotAPlot);
    };

    let mut items = Vec::new();
    flatten_plot_series(expr, &mut items);
    if items.is_empty() {
        return Err(PlotSpecError::NoSeries);
    }
    if items.len() > MAX_PLOT_SERIES {
        return Err(PlotSpecError::TooManySeries { count: items.len() });
    }
    for (index, item) in items.iter().enumerate() {
        if let Some(kind) = unsupported_ast_kind(item) {
            return Err(PlotSpecError::UnsupportedAst {
                detail: format!("series {} is {kind}", index + 1),
            });
        }
    }
    validate_bound_ast(lower.as_deref(), "lower")?;
    validate_bound_ast(upper.as_deref(), "upper")?;

    let series = items
        .into_iter()
        .map(|item| {
            let expression = expr_to_friendly_source(item);
            PlotSeriesSpec {
                label: expression.clone(),
                expression,
            }
        })
        .collect();
    let parameters = discover_parameters(plot, session_var_names)
        .into_iter()
        .map(PlotParameter::new)
        .collect();

    Ok(PlotSpec {
        input: input.to_string(),
        series,
        var: var.clone(),
        lower: lower.as_deref().map(expr_to_friendly_source),
        upper: upper.as_deref().map(expr_to_friendly_source),
        parameters,
    })
}

fn flatten_plot_series<'a>(expr: &'a Expr, series: &mut Vec<&'a Expr>) {
    if let Expr::Vector { items, .. } = expr {
        for item in items {
            flatten_plot_series(item, series);
        }
    } else {
        series.push(expr);
    }
}

fn validate_bound_ast(bound: Option<&Expr>, role: &str) -> Result<(), PlotSpecError> {
    if let Some(kind) = bound.and_then(unsupported_ast_kind) {
        return Err(PlotSpecError::UnsupportedAst {
            detail: format!("{role} bound is {kind}"),
        });
    }
    Ok(())
}

fn unsupported_ast_kind(expr: &Expr) -> Option<&'static str> {
    match expr {
        Expr::Vector { .. } => Some("a vector"),
        Expr::Matrix { .. } => Some("a matrix"),
        Expr::Equation { .. } | Expr::EquationList { .. } => Some("an equation"),
        Expr::Plot { .. } => Some("a nested plot"),
        Expr::Ode { .. } | Expr::Pde { .. } => Some("a differential equation"),
        _ => None,
    }
}

/// Discover sorted unique free parameter names in a plot expression and its
/// bounds, excluding the plot variable, reserved constants/functions/commands,
/// imaginary units, and current session variable names.
pub fn discover_parameters(plot: &Expr, session_var_names: &[String]) -> Vec<String> {
    let Expr::Plot { var, .. } = plot else {
        return Vec::new();
    };
    let session_names: BTreeSet<&str> = session_var_names.iter().map(String::as_str).collect();
    let mut names = BTreeSet::new();
    for (name, _) in expression_free_variables(plot) {
        if name == *var
            || is_imaginary_unit_name(&name)
            || is_reserved_constant_name(&name)
            || session_names.contains(name.as_str())
        {
            continue;
        }
        names.insert(name);
    }
    names.into_iter().collect()
}

/// Parse friendly plot input and return its discovered parameter names.
pub fn discover_parameters_from_input(
    input: &str,
    session_var_names: &[String],
) -> Result<Vec<String>, PlotSpecError> {
    let spec = plot_spec_from_input(input, session_var_names)?;
    Ok(spec
        .parameters
        .into_iter()
        .map(|parameter| parameter.name)
        .collect())
}

/// Format one parameter value with a locale-independent decimal point.
pub fn format_parameter_value(value: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    value.to_string()
}

fn format_substitution_pairs<'a>(pairs: impl IntoIterator<Item = (&'a str, f64)>) -> String {
    let sorted: BTreeMap<&str, f64> = pairs.into_iter().collect();
    sorted
        .into_iter()
        .map(|(name, value)| format!("{name} = {}", format_parameter_value(value)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Format sorted, stable parameter substitutions such as `a = 2, b = 1`.
pub fn format_parameter_substitutions(parameters: &[PlotParameter]) -> String {
    format_substitution_pairs(
        parameters
            .iter()
            .map(|parameter| (parameter.name.as_str(), parameter.value)),
    )
}

/// Format sorted, stable substitutions from a parameter value map.
pub fn format_parameter_map_substitutions(values: &BTreeMap<String, f64>) -> String {
    format_substitution_pairs(values.iter().map(|(name, value)| (name.as_str(), *value)))
}

/// Format a readable current expression plus sorted parameter substitutions.
pub fn format_plot_summary(spec: &PlotSpec, parameters: &[PlotParameter]) -> String {
    let substitutions = format_parameter_substitutions(parameters);
    if substitutions.is_empty() {
        spec.input.clone()
    } else {
        format!("{} ({substitutions})", spec.input)
    }
}

/// Readable label for a series: label, then expression, then `series N`.
pub fn series_display_label(series: &PlotSeries, index: usize) -> String {
    let label = series.label.trim();
    if !label.is_empty() {
        return label.to_string();
    }
    let expression = series.expression.trim();
    if !expression.is_empty() {
        return expression.to_string();
    }
    format!("series {}", index + 1)
}

/// Whether a series at `series_index` is visible; missing visibility entries
/// default to visible.
pub fn is_series_visible(visibility: &[bool], series_index: usize) -> bool {
    visibility.get(series_index).copied().unwrap_or(true)
}

/// Build a visibility list of exactly `series_count` entries, preserving
/// explicit values and defaulting new series to visible.
pub fn normalize_series_visibility(series_count: usize, visibility: &[bool]) -> Vec<bool> {
    (0..series_count)
        .map(|index| is_series_visible(visibility, index))
        .collect()
}

/// Toggle one series visibility entry, growing or trimming the list to
/// `series_count` first. Out-of-range series indexes are ignored.
pub fn toggle_series_visibility(
    visibility: &mut Vec<bool>,
    series_count: usize,
    series_index: usize,
) {
    for _ in visibility.len()..series_count {
        visibility.push(true);
    }
    visibility.truncate(series_count);
    if series_index >= series_count {
        return;
    }
    if let Some(visible) = visibility.get_mut(series_index) {
        *visible = !*visible;
    }
}

/// Normalize worker data and fill missing series labels/expressions from the
/// plot specification when available.
pub fn normalize_plot_data_for_spec(data: PlotData, spec: &PlotSpec) -> Option<PlotData> {
    let mut normalized = data.normalized()?;
    for (index, series) in normalized.series.iter_mut().enumerate() {
        let spec_series = spec.series.get(index);
        if series.label.trim().is_empty() {
            series.label = spec_series
                .map(|spec| spec.label.clone())
                .unwrap_or_else(|| series_display_label(series, index));
        }
        if series.expression.trim().is_empty() {
            series.expression = spec_series
                .map(|spec| spec.expression.clone())
                .unwrap_or_else(|| series.label.clone());
        }
    }
    Some(normalized)
}

fn csv_escape(field: &str) -> String {
    if field
        .chars()
        .any(|ch| matches!(ch, ',' | '"' | '\n' | '\r'))
    {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

/// Serialize plot data as CSV with a `series,x,y` header and one row per
/// finite point. Labels are preserved and CSV-escaped; numbers are
/// locale-independent.
pub fn plot_data_to_csv(data: &PlotData) -> String {
    plot_data_to_csv_visible(data, &[])
}

/// Serialize visible series as CSV; hidden series are omitted.
pub fn plot_data_to_csv_visible(data: &PlotData, visibility: &[bool]) -> String {
    let mut lines = vec!["series,x,y".to_string()];
    for (index, series) in data.series.iter().enumerate() {
        if !is_series_visible(visibility, index) {
            continue;
        }
        let label = csv_escape(&series_display_label(series, index));
        for point in &series.points {
            if !point.is_finite() {
                continue;
            }
            lines.push(format!(
                "{label},{},{}",
                format_parameter_value(point.x),
                format_parameter_value(point.y)
            ));
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Hover readout for the nearest visible sampled point.
#[derive(Debug, Clone, PartialEq)]
pub struct NearestPoint {
    pub series_index: usize,
    pub point_index: usize,
    pub label: String,
    pub x: f64,
    pub y: f64,
    pub distance: f64,
}

/// Find the nearest visible finite sampled point to `target` using Euclidean
/// distance in plot coordinates. Ties keep the earliest series/point.
pub fn nearest_plot_point(
    data: &PlotData,
    visibility: &[bool],
    target: [f64; 2],
) -> Option<NearestPoint> {
    if !target[0].is_finite() || !target[1].is_finite() {
        return None;
    }
    let mut best: Option<NearestPoint> = None;
    for (series_index, series) in data.series.iter().enumerate() {
        if !is_series_visible(visibility, series_index) {
            continue;
        }
        let label = series_display_label(series, series_index);
        for (point_index, point) in series.points.iter().copied().enumerate() {
            if !point.is_finite() {
                continue;
            }
            let distance = (point.x - target[0]).hypot(point.y - target[1]);
            if !distance.is_finite() {
                continue;
            }
            if best
                .as_ref()
                .is_none_or(|current| distance < current.distance)
            {
                best = Some(NearestPoint {
                    series_index,
                    point_index,
                    label: label.clone(),
                    x: point.x,
                    y: point.y,
                    distance,
                });
            }
        }
    }
    best
}
