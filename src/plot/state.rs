//! Pure plot window state, lifecycle, parameter drafts, resampling scheduler,
//! and structured plot cache helpers. No egui, worker, or network access.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::model::PlotData;
use super::spec::{
    format_parameter_value, normalize_plot_data_for_spec, normalize_series_visibility,
    parse_parameter_text, plot_input_with_bounds,
    toggle_series_visibility as toggle_visibility_entry, validate_parameter_value,
    ParameterValueError, PlotSpec,
};

/// Debounce delay before a valid parameter edit is eligible to be resampled.
pub const RESAMPLE_DEBOUNCE_MS: u64 = 180;
/// Schema version stored in structured plot cache files.
pub const PLOT_CACHE_SCHEMA_VERSION: u32 = 1;
/// Subdirectory under the app config directory holding structured plot data.
pub const PLOT_CACHE_DIR: &str = "plot_data";
/// Maximum accepted on-disk plot cache file size (32 MiB).
pub const MAX_PLOT_CACHE_BYTES: u64 = 32 * 1024 * 1024;

const NO_USABLE_DATA_ERROR: &str = "plot returned no usable data";
/// Error stored when a pending plot resample is cancelled (for example on
/// backend switch).
pub const CANCELLED_ERROR: &str = "plot evaluation cancelled";
const EMPTY_ERROR_MESSAGE: &str = "plot evaluation failed";
const UNAVAILABLE_DEFAULT_MESSAGE: &str = "plot window unavailable";

/// Validated visible plot bounds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlotBounds {
    pub x_min: f64,
    pub x_max: f64,
    pub y_min: f64,
    pub y_max: f64,
}

impl PlotBounds {
    /// Build bounds only when all values are finite and ordered.
    pub fn new(x_min: f64, x_max: f64, y_min: f64, y_max: f64) -> Option<Self> {
        let bounds = Self {
            x_min,
            x_max,
            y_min,
            y_max,
        };
        bounds.is_valid().then_some(bounds)
    }

    pub fn is_valid(&self) -> bool {
        self.x_min.is_finite()
            && self.x_max.is_finite()
            && self.y_min.is_finite()
            && self.y_max.is_finite()
            && self.x_min <= self.x_max
            && self.y_min <= self.y_max
    }

    /// Derive bounds from structured plot data. The explicit x range is used
    /// when present; otherwise finite point extents are used. Degenerate spans
    /// are padded by one unit so the view stays drawable.
    pub fn from_data(data: &PlotData) -> Option<Self> {
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for series in &data.series {
            for point in &series.points {
                if !point.is_finite() {
                    continue;
                }
                min_x = min_x.min(point.x);
                max_x = max_x.max(point.x);
                min_y = min_y.min(point.y);
                max_y = max_y.max(point.y);
            }
        }
        if !min_x.is_finite() || !max_x.is_finite() || !min_y.is_finite() || !max_y.is_finite() {
            return None;
        }
        if let Some(range) = data
            .x_range
            .filter(|range| range[0].is_finite() && range[1].is_finite())
        {
            min_x = range[0].min(range[1]);
            max_x = range[0].max(range[1]);
        }
        let (x_min, x_max) = ensure_span(min_x, max_x);
        let (y_min, y_max) = ensure_span(min_y, max_y);
        Self::new(x_min, x_max, y_min, y_max)
    }
}

fn ensure_span(min: f64, max: f64) -> (f64, f64) {
    if max > min {
        return (min, max);
    }
    let high = if max + 1.0 > max {
        max + 1.0
    } else {
        max.next_up()
    };
    let low = if min - 1.0 < min {
        min - 1.0
    } else {
        min.next_down()
    };
    (low, high)
}

/// Per-window view controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlotView {
    pub bounds: Option<PlotBounds>,
    pub auto_fit: bool,
    pub equal_aspect: bool,
    pub grid: bool,
}

impl Default for PlotView {
    fn default() -> Self {
        Self {
            bounds: None,
            auto_fit: true,
            equal_aspect: false,
            grid: true,
        }
    }
}

impl PlotView {
    fn refit_from_data(&mut self, data: &PlotData) {
        if let Some(bounds) = PlotBounds::from_data(data) {
            self.bounds = Some(bounds);
        }
    }
}

/// Optional legacy PNG fallback status for a plot window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PngFallbackStatus {
    pub path: Option<PathBuf>,
    pub available: bool,
    pub message: Option<String>,
}

impl PngFallbackStatus {
    pub fn ready(path: impl Into<PathBuf>) -> Self {
        Self {
            path: Some(path.into()),
            available: true,
            message: None,
        }
    }

    pub fn unavailable(message: impl Into<String>) -> Self {
        Self {
            path: None,
            available: false,
            message: Some(message.into()),
        }
    }
}

/// Editable draft state for one plot parameter.
#[derive(Debug, Clone, PartialEq)]
pub struct PlotParameterDraft {
    pub name: String,
    pub text: String,
    pub error: Option<ParameterValueError>,
}

/// Result of a parameter edit or reset request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterEditOutcome {
    /// Input was invalid; last valid value and curve stay intact.
    Invalid(ParameterValueError),
    /// Valid input did not change the value; no resample was scheduled.
    Unchanged,
    /// Valid input changed parameters and scheduled a resample.
    Scheduled { generation: u64 },
}

/// Which editable plot range bound a request edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlotRangeBound {
    Lower,
    Upper,
}

/// Result of a plot range bound edit or reset request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeEditOutcome {
    /// Input was blank, invalid, non-finite, or not ordered; last valid bounds
    /// and curve stay intact.
    Invalid,
    /// Valid input did not change the bounds; no resample was scheduled.
    Unchanged,
    /// Valid input changed the bounds and scheduled a resample.
    Scheduled { generation: u64 },
}

/// Errors from plot window operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlotWindowError {
    UnknownEntry(u64),
    UnknownParameter(String),
    InvalidViewBounds,
}

impl fmt::Display for PlotWindowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownEntry(entry_id) => write!(f, "no plot window for entry {entry_id}"),
            Self::UnknownParameter(name) => write!(f, "unknown plot parameter `{name}`"),
            Self::InvalidViewBounds => write!(f, "plot view bounds must be finite and ordered"),
        }
    }
}

impl std::error::Error for PlotWindowError {}

/// Reason a plot window could not be opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlotOpenError {
    Unavailable(String),
    NoStructuredData,
}

impl fmt::Display for PlotOpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable(reason) => write!(f, "{reason}"),
            Self::NoStructuredData => {
                write!(f, "plot has no structured data for an interactive window")
            }
        }
    }
}

impl std::error::Error for PlotOpenError {}

/// Outcome of opening a plot window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenOutcome {
    Opened,
    Raised,
}

/// Input to open a plot window.
#[derive(Debug, Clone, PartialEq)]
pub struct PlotOpenRequest {
    pub entry_id: u64,
    pub spec: PlotSpec,
    pub data: Option<PlotData>,
    pub png_fallback: Option<PngFallbackStatus>,
    pub unavailable_reason: Option<String>,
}

impl PlotOpenRequest {
    pub fn new(entry_id: u64, spec: PlotSpec, data: Option<PlotData>) -> Self {
        Self {
            entry_id,
            spec,
            data,
            png_fallback: None,
            unavailable_reason: None,
        }
    }

    pub fn with_png_fallback(mut self, fallback: PngFallbackStatus) -> Self {
        self.png_fallback = Some(fallback);
        self
    }

    pub fn with_unavailable_reason(mut self, reason: impl Into<String>) -> Self {
        self.unavailable_reason = Some(reason.into());
        self
    }
}

/// A debounced resample request for one plot window.
#[derive(Debug, Clone, PartialEq)]
pub struct ResampleRequest {
    pub entry_id: u64,
    pub params: BTreeMap<String, f64>,
    pub generation: u64,
}

/// Outcome of applying a resample response to plot window state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResampleApplyOutcome {
    /// Unknown entry, unknown generation, or duplicate response; ignored.
    Ignored,
    /// Response belonged to a superseded generation; ignored.
    Stale,
    /// Response matched the current generation and updated window state.
    Applied,
    /// Current request failed; geometry cleared and backend error stored.
    Failed,
}

/// Complete pure state for one open plot window.
#[derive(Debug, Clone, PartialEq)]
pub struct PlotWindow {
    pub entry_id: u64,
    pub spec: PlotSpec,
    pub parameter_drafts: Vec<PlotParameterDraft>,
    pub range_editable: bool,
    pub range_lower_text: String,
    pub range_upper_text: String,
    pub range_lower_error: Option<ParameterValueError>,
    pub range_upper_error: Option<ParameterValueError>,
    pub range_order_error: bool,
    pub series_visibility: Vec<bool>,
    pub last_valid_data: Option<PlotData>,
    pub backend_error: Option<String>,
    pub view: PlotView,
    pub generation: u64,
    pub last_sampling_params: BTreeMap<String, f64>,
    pub debounce_deadline_ms: Option<u64>,
    pub png_fallback: Option<PngFallbackStatus>,
    in_flight_generation: Option<u64>,
    dirty: bool,
    raise_pending: bool,
    initial_spec_input: String,
    initial_spec_lower: Option<String>,
    initial_spec_upper: Option<String>,
    initial_range_lower_text: String,
    initial_range_upper_text: String,
}

impl PlotWindow {
    fn from_parts(
        entry_id: u64,
        spec: PlotSpec,
        data: PlotData,
        png_fallback: Option<PngFallbackStatus>,
        generation: u64,
    ) -> Self {
        let parameter_drafts = spec
            .parameters
            .iter()
            .map(|parameter| PlotParameterDraft {
                name: parameter.name.clone(),
                text: format_parameter_value(parameter.value),
                error: None,
            })
            .collect();
        let series_count = data.series.len().max(spec.series.len());
        let view = PlotView {
            bounds: PlotBounds::from_data(&data),
            ..PlotView::default()
        };
        let last_sampling_params = spec.parameter_values();
        let (range_lower_text, range_upper_text) = spec.bound_sources();
        let lower_value = parse_parameter_text(&range_lower_text).ok();
        let upper_value = parse_parameter_text(&range_upper_text).ok();
        let range_editable = lower_value.is_some() && upper_value.is_some();
        let range_order_error =
            matches!((lower_value, upper_value), (Some(lower), Some(upper)) if lower >= upper);
        let initial_spec_input = spec.input.clone();
        let initial_spec_lower = spec.lower.clone();
        let initial_spec_upper = spec.upper.clone();
        Self {
            entry_id,
            spec,
            parameter_drafts,
            range_editable,
            range_lower_text: range_lower_text.clone(),
            range_upper_text: range_upper_text.clone(),
            range_lower_error: None,
            range_upper_error: None,
            range_order_error,
            series_visibility: vec![true; series_count],
            last_valid_data: Some(data),
            backend_error: None,
            view,
            generation,
            last_sampling_params,
            debounce_deadline_ms: None,
            png_fallback,
            in_flight_generation: None,
            dirty: false,
            raise_pending: true,
            initial_spec_input,
            initial_spec_lower,
            initial_spec_upper,
            initial_range_lower_text: range_lower_text,
            initial_range_upper_text: range_upper_text,
        }
    }

    /// Whether a resample is in flight or scheduled after the debounce delay.
    pub fn is_pending(&self) -> bool {
        self.in_flight_generation.is_some() || self.dirty
    }

    pub fn in_flight_generation(&self) -> Option<u64> {
        self.in_flight_generation
    }

    /// Whether a valid edit is waiting for debounce and/or the in-flight slot.
    pub fn has_scheduled_resample(&self) -> bool {
        self.dirty
    }

    pub fn series_count(&self) -> usize {
        self.last_valid_data
            .as_ref()
            .map(|data| data.series.len())
            .unwrap_or(0)
            .max(self.spec.series.len())
    }

    pub fn is_series_visible(&self, series_index: usize) -> bool {
        super::spec::is_series_visible(&self.series_visibility, series_index)
    }

    pub fn parameter_text(&self, name: &str) -> Option<&str> {
        self.parameter_drafts
            .iter()
            .find(|draft| draft.name == name)
            .map(|draft| draft.text.as_str())
    }

    pub fn parameter_error(&self, name: &str) -> Option<ParameterValueError> {
        self.parameter_drafts
            .iter()
            .find(|draft| draft.name == name)
            .and_then(|draft| draft.error)
    }

    pub fn parameter_index(&self, name: &str) -> Option<usize> {
        self.spec
            .parameters
            .iter()
            .position(|parameter| parameter.name == name)
    }

    /// Readable current expression plus sorted parameter substitutions.
    pub fn summary(&self) -> String {
        self.spec.summary_with_parameters(&self.spec.parameters)
    }

    /// Whether editable plot range bounds differ from the original input.
    pub fn range_is_modified(&self) -> bool {
        self.spec.input != self.initial_spec_input
            || self.spec.lower != self.initial_spec_lower
            || self.spec.upper != self.initial_spec_upper
    }

    /// Whether Reset range can restore the effective bounds or clear a draft
    /// text change or validation error.
    pub fn range_can_reset(&self) -> bool {
        self.range_is_modified()
            || self.range_lower_text != self.initial_range_lower_text
            || self.range_upper_text != self.initial_range_upper_text
            || self.range_lower_error.is_some()
            || self.range_upper_error.is_some()
            || self.range_order_error
    }

    fn mark_scheduled(&mut self, generation: u64, now_ms: u64) {
        self.generation = generation;
        self.dirty = true;
        self.debounce_deadline_ms = Some(now_ms.saturating_add(RESAMPLE_DEBOUNCE_MS));
    }

    /// Issue the latest debounced request when due and nothing is in flight.
    pub fn begin_resample(&mut self, now_ms: u64) -> Option<ResampleRequest> {
        if self.in_flight_generation.is_some() || !self.dirty {
            return None;
        }
        if let Some(deadline) = self.debounce_deadline_ms {
            if now_ms < deadline {
                return None;
            }
        }
        let params = self.spec.parameter_values();
        self.in_flight_generation = Some(self.generation);
        self.dirty = false;
        self.debounce_deadline_ms = None;
        self.last_sampling_params = params.clone();
        Some(ResampleRequest {
            entry_id: self.entry_id,
            params,
            generation: self.generation,
        })
    }

    fn accept_response_generation(&mut self, generation: u64) -> Result<(), ResampleApplyOutcome> {
        if self.in_flight_generation != Some(generation) {
            return Err(ResampleApplyOutcome::Ignored);
        }
        self.in_flight_generation = None;
        if generation != self.generation {
            return Err(ResampleApplyOutcome::Stale);
        }
        self.dirty = false;
        Ok(())
    }

    /// Apply a successful resample response for `generation`.
    pub fn apply_resample_success(
        &mut self,
        generation: u64,
        data: PlotData,
    ) -> ResampleApplyOutcome {
        if let Err(outcome) = self.accept_response_generation(generation) {
            return outcome;
        }
        match normalize_plot_data_for_spec(data, &self.spec) {
            Some(data) => {
                let series_count = data.series.len().max(self.spec.series.len());
                self.series_visibility =
                    normalize_series_visibility(series_count, &self.series_visibility);
                if self.view.auto_fit || self.view.bounds.is_none() {
                    self.view.refit_from_data(&data);
                }
                self.last_valid_data = Some(data);
                self.backend_error = None;
                ResampleApplyOutcome::Applied
            }
            None => {
                self.last_valid_data = None;
                self.backend_error = Some(NO_USABLE_DATA_ERROR.to_string());
                ResampleApplyOutcome::Failed
            }
        }
    }

    /// Apply a backend error for `generation`; visible geometry is cleared
    /// while parameters, view state, and window identity are preserved.
    pub fn apply_resample_error(
        &mut self,
        generation: u64,
        message: impl Into<String>,
    ) -> ResampleApplyOutcome {
        if let Err(outcome) = self.accept_response_generation(generation) {
            return outcome;
        }
        self.last_valid_data = None;
        let message = message.into();
        self.backend_error = Some(if message.trim().is_empty() {
            EMPTY_ERROR_MESSAGE.to_string()
        } else {
            message
        });
        ResampleApplyOutcome::Failed
    }

    /// Consume a pending focus/raise request for this window.
    pub fn take_raise_request(&mut self) -> bool {
        std::mem::take(&mut self.raise_pending)
    }

    pub fn request_raise(&mut self) {
        self.raise_pending = true;
    }

    pub fn set_png_fallback(&mut self, fallback: Option<PngFallbackStatus>) {
        self.png_fallback = fallback;
    }
}

fn allocate_generation(counter: &mut u64) -> u64 {
    *counter = counter.saturating_add(1);
    *counter
}

/// Manager for all open plot windows keyed by history entry id.
#[derive(Debug, Clone, Default)]
pub struct PlotWindows {
    windows: BTreeMap<u64, PlotWindow>,
    next_generation: u64,
}

impl PlotWindows {
    pub fn new() -> Self {
        Self::default()
    }

    /// Open a new plot window, or raise an existing one without resetting its
    /// state. Unavailable entries and entries without structured data are
    /// rejected.
    pub fn open(&mut self, request: PlotOpenRequest) -> Result<OpenOutcome, PlotOpenError> {
        if let Some(reason) = request.unavailable_reason {
            let reason = if reason.trim().is_empty() {
                UNAVAILABLE_DEFAULT_MESSAGE.to_string()
            } else {
                reason
            };
            return Err(PlotOpenError::Unavailable(reason));
        }
        let data = request.data.ok_or(PlotOpenError::NoStructuredData)?;
        let normalized = normalize_plot_data_for_spec(data, &request.spec)
            .ok_or(PlotOpenError::NoStructuredData)?;
        if let Some(existing) = self.windows.get_mut(&request.entry_id) {
            existing.request_raise();
            return Ok(OpenOutcome::Raised);
        }
        let generation = allocate_generation(&mut self.next_generation);
        let window = PlotWindow::from_parts(
            request.entry_id,
            request.spec,
            normalized,
            request.png_fallback,
            generation,
        );
        self.windows.insert(request.entry_id, window);
        Ok(OpenOutcome::Opened)
    }

    /// Close and remove a plot window. Late responses for it are ignored.
    pub fn close(&mut self, entry_id: u64) -> bool {
        self.windows.remove(&entry_id).is_some()
    }

    /// Alias for [`PlotWindows::close`].
    pub fn remove(&mut self, entry_id: u64) -> bool {
        self.close(entry_id)
    }

    pub fn has(&self, entry_id: u64) -> bool {
        self.windows.contains_key(&entry_id)
    }

    pub fn list(&self) -> Vec<u64> {
        self.windows.keys().copied().collect()
    }

    pub fn entry_ids(&self) -> Vec<u64> {
        self.list()
    }

    pub fn len(&self) -> usize {
        self.windows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.windows.is_empty()
    }

    pub fn get(&self, entry_id: u64) -> Option<&PlotWindow> {
        self.windows.get(&entry_id)
    }

    pub fn get_mut(&mut self, entry_id: u64) -> Option<&mut PlotWindow> {
        self.windows.get_mut(&entry_id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &PlotWindow> {
        self.windows.values()
    }

    pub fn take_raise_request(&mut self, entry_id: u64) -> bool {
        self.windows
            .get_mut(&entry_id)
            .is_some_and(PlotWindow::take_raise_request)
    }

    pub fn request_raise(&mut self, entry_id: u64) -> Result<(), PlotWindowError> {
        let window = self
            .windows
            .get_mut(&entry_id)
            .ok_or(PlotWindowError::UnknownEntry(entry_id))?;
        window.request_raise();
        Ok(())
    }

    /// Update one parameter draft from numeric text. Invalid text keeps the
    /// last valid value, data, and generation; valid changes schedule a
    /// debounced resample.
    pub fn set_parameter_text(
        &mut self,
        entry_id: u64,
        name: &str,
        text: &str,
        now_ms: u64,
    ) -> Result<ParameterEditOutcome, PlotWindowError> {
        let PlotWindows {
            windows,
            next_generation,
        } = self;
        let window = windows
            .get_mut(&entry_id)
            .ok_or(PlotWindowError::UnknownEntry(entry_id))?;
        let index = window
            .parameter_index(name)
            .ok_or_else(|| PlotWindowError::UnknownParameter(name.to_string()))?;
        let parsed = parse_parameter_text(text);
        {
            let draft = &mut window.parameter_drafts[index];
            draft.text = text.to_string();
            match parsed {
                Ok(_) => draft.error = None,
                Err(error) => draft.error = Some(error),
            }
        }
        match parsed {
            Err(error) => Ok(ParameterEditOutcome::Invalid(error)),
            Ok(value) => {
                let previous = window.spec.parameters[index].value;
                if previous == value {
                    return Ok(ParameterEditOutcome::Unchanged);
                }
                window.spec.parameters[index].value = value;
                let generation = allocate_generation(next_generation);
                window.mark_scheduled(generation, now_ms);
                Ok(ParameterEditOutcome::Scheduled { generation })
            }
        }
    }

    /// Set one parameter from a valid slider value, syncing its draft text.
    pub fn set_parameter_value(
        &mut self,
        entry_id: u64,
        name: &str,
        value: f64,
        now_ms: u64,
    ) -> Result<ParameterEditOutcome, PlotWindowError> {
        let value = match validate_parameter_value(value) {
            Ok(value) => value,
            Err(error) => return Ok(ParameterEditOutcome::Invalid(error)),
        };
        let PlotWindows {
            windows,
            next_generation,
        } = self;
        let window = windows
            .get_mut(&entry_id)
            .ok_or(PlotWindowError::UnknownEntry(entry_id))?;
        let index = window
            .parameter_index(name)
            .ok_or_else(|| PlotWindowError::UnknownParameter(name.to_string()))?;
        {
            let draft = &mut window.parameter_drafts[index];
            draft.text = format_parameter_value(value);
            draft.error = None;
        }
        let previous = window.spec.parameters[index].value;
        if previous == value {
            return Ok(ParameterEditOutcome::Unchanged);
        }
        window.spec.parameters[index].value = value;
        let generation = allocate_generation(next_generation);
        window.mark_scheduled(generation, now_ms);
        Ok(ParameterEditOutcome::Scheduled { generation })
    }

    /// Restore one parameter to its default value, clearing any draft error.
    pub fn reset_parameter(
        &mut self,
        entry_id: u64,
        name: &str,
        now_ms: u64,
    ) -> Result<ParameterEditOutcome, PlotWindowError> {
        let PlotWindows {
            windows,
            next_generation,
        } = self;
        let window = windows
            .get_mut(&entry_id)
            .ok_or(PlotWindowError::UnknownEntry(entry_id))?;
        let index = window
            .parameter_index(name)
            .ok_or_else(|| PlotWindowError::UnknownParameter(name.to_string()))?;
        let default = window.spec.parameters[index].default;
        {
            let draft = &mut window.parameter_drafts[index];
            draft.text = format_parameter_value(default);
            draft.error = None;
        }
        let previous = window.spec.parameters[index].value;
        window.spec.parameters[index].value = default;
        if previous == default {
            return Ok(ParameterEditOutcome::Unchanged);
        }
        let generation = allocate_generation(next_generation);
        window.mark_scheduled(generation, now_ms);
        Ok(ParameterEditOutcome::Scheduled { generation })
    }

    /// Restore every parameter to its default, scheduling at most one
    /// resample when any value changed.
    pub fn reset_all_parameters(
        &mut self,
        entry_id: u64,
        now_ms: u64,
    ) -> Result<ParameterEditOutcome, PlotWindowError> {
        let PlotWindows {
            windows,
            next_generation,
        } = self;
        let window = windows
            .get_mut(&entry_id)
            .ok_or(PlotWindowError::UnknownEntry(entry_id))?;
        let mut changed = false;
        let parameters = &mut window.spec.parameters;
        let drafts = &mut window.parameter_drafts;
        for (parameter, draft) in parameters.iter_mut().zip(drafts.iter_mut()) {
            let default = parameter.default;
            if parameter.value != default {
                changed = true;
                parameter.value = default;
            }
            draft.text = format_parameter_value(default);
            draft.error = None;
        }
        if !changed {
            return Ok(ParameterEditOutcome::Unchanged);
        }
        let generation = allocate_generation(next_generation);
        window.mark_scheduled(generation, now_ms);
        Ok(ParameterEditOutcome::Scheduled { generation })
    }

    /// Update one numeric plot range bound draft. Invalid, non-finite, or
    /// reversed bounds keep the last valid plot bounds and curve intact; valid
    /// changed ordered bounds rewrite only the plot's explicit range through
    /// the existing spec input and schedule a debounced resample.
    pub fn set_range_text(
        &mut self,
        entry_id: u64,
        bound: PlotRangeBound,
        text: &str,
        now_ms: u64,
    ) -> Result<RangeEditOutcome, PlotWindowError> {
        let PlotWindows {
            windows,
            next_generation,
        } = self;
        let window = windows
            .get_mut(&entry_id)
            .ok_or(PlotWindowError::UnknownEntry(entry_id))?;
        if !window.range_editable {
            return Ok(RangeEditOutcome::Invalid);
        }
        match bound {
            PlotRangeBound::Lower => window.range_lower_text = text.to_string(),
            PlotRangeBound::Upper => window.range_upper_text = text.to_string(),
        }
        let lower = parse_parameter_text(&window.range_lower_text);
        let upper = parse_parameter_text(&window.range_upper_text);
        window.range_lower_error = lower.err();
        window.range_upper_error = upper.err();
        let (Ok(lower), Ok(upper)) = (lower, upper) else {
            window.range_order_error = false;
            return Ok(RangeEditOutcome::Invalid);
        };
        if lower >= upper {
            window.range_order_error = true;
            return Ok(RangeEditOutcome::Invalid);
        }
        window.range_order_error = false;
        let (current_lower, current_upper) = window.spec.bound_sources();
        let current_lower = parse_parameter_text(&current_lower).ok();
        let current_upper = parse_parameter_text(&current_upper).ok();
        if current_lower == Some(lower) && current_upper == Some(upper) {
            return Ok(RangeEditOutcome::Unchanged);
        }
        let lower_text = format_parameter_value(lower);
        let upper_text = format_parameter_value(upper);
        let input = plot_input_with_bounds(&window.spec, &lower_text, &upper_text);
        window.spec.lower = Some(lower_text);
        window.spec.upper = Some(upper_text);
        window.spec.input = input;
        let generation = allocate_generation(next_generation);
        window.mark_scheduled(generation, now_ms);
        Ok(RangeEditOutcome::Scheduled { generation })
    }

    /// Restore the original plot input and bounds, scheduling a resample only
    /// when the effective range changed.
    pub fn reset_range(
        &mut self,
        entry_id: u64,
        now_ms: u64,
    ) -> Result<RangeEditOutcome, PlotWindowError> {
        let PlotWindows {
            windows,
            next_generation,
        } = self;
        let window = windows
            .get_mut(&entry_id)
            .ok_or(PlotWindowError::UnknownEntry(entry_id))?;
        window.range_lower_text = window.initial_range_lower_text.clone();
        window.range_upper_text = window.initial_range_upper_text.clone();
        window.range_lower_error = None;
        window.range_upper_error = None;
        window.range_order_error = false;
        let changed = window.spec.input != window.initial_spec_input
            || window.spec.lower != window.initial_spec_lower
            || window.spec.upper != window.initial_spec_upper;
        if !changed {
            return Ok(RangeEditOutcome::Unchanged);
        }
        window.spec.input = window.initial_spec_input.clone();
        window.spec.lower = window.initial_spec_lower.clone();
        window.spec.upper = window.initial_spec_upper.clone();
        let generation = allocate_generation(next_generation);
        window.mark_scheduled(generation, now_ms);
        Ok(RangeEditOutcome::Scheduled { generation })
    }

    /// Retry the current parameters with a fresh generation.
    pub fn retry_resample(&mut self, entry_id: u64, now_ms: u64) -> Result<u64, PlotWindowError> {
        let PlotWindows {
            windows,
            next_generation,
        } = self;
        let window = windows
            .get_mut(&entry_id)
            .ok_or(PlotWindowError::UnknownEntry(entry_id))?;
        let generation = allocate_generation(next_generation);
        window.mark_scheduled(generation, now_ms);
        Ok(generation)
    }

    /// Toggle one series visibility without resampling. Out-of-range series
    /// indexes are ignored and return `false`.
    pub fn toggle_series_visible(
        &mut self,
        entry_id: u64,
        series_index: usize,
    ) -> Result<bool, PlotWindowError> {
        let window = self
            .windows
            .get_mut(&entry_id)
            .ok_or(PlotWindowError::UnknownEntry(entry_id))?;
        let series_count = window.series_count();
        if series_index >= series_count {
            return Ok(false);
        }
        toggle_visibility_entry(&mut window.series_visibility, series_count, series_index);
        Ok(true)
    }

    /// Set one series visibility without resampling. Returns whether it changed.
    pub fn set_series_visible(
        &mut self,
        entry_id: u64,
        series_index: usize,
        visible: bool,
    ) -> Result<bool, PlotWindowError> {
        let window = self
            .windows
            .get_mut(&entry_id)
            .ok_or(PlotWindowError::UnknownEntry(entry_id))?;
        let series_count = window.series_count();
        if series_index >= series_count {
            return Ok(false);
        }
        if window.is_series_visible(series_index) == visible {
            return Ok(false);
        }
        window.series_visibility =
            normalize_series_visibility(series_count, &window.series_visibility);
        window.series_visibility[series_index] = visible;
        Ok(true)
    }

    pub fn set_view_bounds(
        &mut self,
        entry_id: u64,
        bounds: PlotBounds,
    ) -> Result<(), PlotWindowError> {
        if !bounds.is_valid() {
            return Err(PlotWindowError::InvalidViewBounds);
        }
        let window = self
            .windows
            .get_mut(&entry_id)
            .ok_or(PlotWindowError::UnknownEntry(entry_id))?;
        window.view.bounds = Some(bounds);
        window.view.auto_fit = false;
        Ok(())
    }

    /// Enable or disable auto-fit; enabling immediately refits to current data.
    pub fn set_auto_fit(&mut self, entry_id: u64, auto_fit: bool) -> Result<(), PlotWindowError> {
        let window = self
            .windows
            .get_mut(&entry_id)
            .ok_or(PlotWindowError::UnknownEntry(entry_id))?;
        window.view.auto_fit = auto_fit;
        if auto_fit {
            if let Some(data) = &window.last_valid_data {
                let bounds = PlotBounds::from_data(data);
                if let Some(bounds) = bounds {
                    window.view.bounds = Some(bounds);
                }
            }
        }
        Ok(())
    }

    /// Reset view bounds to the current data bounds and re-enable auto-fit.
    pub fn reset_view(&mut self, entry_id: u64) -> Result<(), PlotWindowError> {
        let window = self
            .windows
            .get_mut(&entry_id)
            .ok_or(PlotWindowError::UnknownEntry(entry_id))?;
        window.view.auto_fit = true;
        window.view.bounds = window
            .last_valid_data
            .as_ref()
            .and_then(PlotBounds::from_data)
            .or(window.view.bounds);
        Ok(())
    }

    pub fn set_equal_aspect(
        &mut self,
        entry_id: u64,
        equal_aspect: bool,
    ) -> Result<(), PlotWindowError> {
        let window = self
            .windows
            .get_mut(&entry_id)
            .ok_or(PlotWindowError::UnknownEntry(entry_id))?;
        window.view.equal_aspect = equal_aspect;
        Ok(())
    }

    pub fn set_grid(&mut self, entry_id: u64, grid: bool) -> Result<(), PlotWindowError> {
        let window = self
            .windows
            .get_mut(&entry_id)
            .ok_or(PlotWindowError::UnknownEntry(entry_id))?;
        window.view.grid = grid;
        Ok(())
    }

    /// Return the latest debounced request for `entry_id` when due.
    pub fn begin_resample(&mut self, entry_id: u64, now_ms: u64) -> Option<ResampleRequest> {
        self.windows.get_mut(&entry_id)?.begin_resample(now_ms)
    }

    /// Collect all due resample requests in deterministic entry-id order.
    pub fn collect_due_resamples(&mut self, now_ms: u64) -> Vec<ResampleRequest> {
        self.windows
            .values_mut()
            .filter_map(|window| window.begin_resample(now_ms))
            .collect()
    }

    /// Earliest debounce deadline among windows with a scheduled resample.
    pub fn next_debounce_deadline_ms(&self) -> Option<u64> {
        self.windows
            .values()
            .filter(|window| window.dirty)
            .filter_map(|window| window.debounce_deadline_ms)
            .min()
    }

    /// Abandon any pending or in-flight resample state. Windows with pending
    /// work keep their parameters and identity but clear stale curve geometry
    /// and store a cancelled error; idle windows remain untouched.
    pub fn cancel_pending_resamples(&mut self) {
        for window in self.windows.values_mut() {
            let was_pending = window.is_pending();
            window.in_flight_generation = None;
            window.dirty = false;
            window.debounce_deadline_ms = None;
            if was_pending {
                window.last_valid_data = None;
                window.backend_error = Some(CANCELLED_ERROR.to_string());
            }
        }
    }

    pub fn apply_resample_success(
        &mut self,
        entry_id: u64,
        generation: u64,
        data: PlotData,
    ) -> ResampleApplyOutcome {
        match self.windows.get_mut(&entry_id) {
            Some(window) => window.apply_resample_success(generation, data),
            None => ResampleApplyOutcome::Ignored,
        }
    }

    pub fn apply_resample_error(
        &mut self,
        entry_id: u64,
        generation: u64,
        message: impl Into<String>,
    ) -> ResampleApplyOutcome {
        match self.windows.get_mut(&entry_id) {
            Some(window) => window.apply_resample_error(generation, message),
            None => ResampleApplyOutcome::Ignored,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct PlotCacheRecord {
    version: u32,
    entry_id: u64,
    data: PlotData,
}

/// Directory holding structured plot cache files under `config_dir`.
pub fn plot_cache_dir(config_dir: &Path) -> PathBuf {
    config_dir.join(PLOT_CACHE_DIR)
}

/// Structured plot cache path: `<config_dir>/plot_data/<entry_id>.json`.
pub fn plot_cache_path_in(config_dir: &Path, entry_id: u64) -> PathBuf {
    plot_cache_dir(config_dir).join(format!("{entry_id}.json"))
}

/// Standard structured plot cache path under the app config directory.
pub fn plot_cache_path(entry_id: u64) -> PathBuf {
    plot_cache_path_in(&crate::app::config_dir(), entry_id)
}

/// Load structured plot data for `entry_id`. Missing, unreadable, corrupt,
/// wrong-version, mismatched-entry, or oversize files safely return `None`.
pub fn load_plot_cache(config_dir: &Path, entry_id: u64) -> Option<PlotData> {
    let path = plot_cache_path_in(config_dir, entry_id);
    let metadata = fs::metadata(&path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_PLOT_CACHE_BYTES {
        return None;
    }
    let file = fs::File::open(&path).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_PLOT_CACHE_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_PLOT_CACHE_BYTES {
        return None;
    }
    let record: PlotCacheRecord = serde_json::from_slice(&bytes).ok()?;
    if record.version != PLOT_CACHE_SCHEMA_VERSION || record.entry_id != entry_id {
        return None;
    }
    record.data.normalized()
}

/// Atomically save structured plot data for `entry_id`.
pub fn save_plot_cache(config_dir: &Path, entry_id: u64, data: &PlotData) -> io::Result<()> {
    let normalized = data.clone().normalized().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "plot data has no finite series to cache",
        )
    })?;
    let record = PlotCacheRecord {
        version: PLOT_CACHE_SCHEMA_VERSION,
        entry_id,
        data: normalized,
    };
    let bytes = serde_json::to_vec(&record)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if bytes.len() as u64 > MAX_PLOT_CACHE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "plot cache entry exceeds maximum size",
        ));
    }
    crate::formulas::atomic_write(&plot_cache_path_in(config_dir, entry_id), &bytes)
}

/// Delete structured plot data for `entry_id`; a missing file is not an error.
pub fn delete_plot_cache(config_dir: &Path, entry_id: u64) -> io::Result<()> {
    match fs::remove_file(plot_cache_path_in(config_dir, entry_id)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
