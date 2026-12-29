//! App-level controller for the function Inspect view: explicit request
//! lifecycle through the existing lowering/worker path, stale-response
//! rejection, unsupported-backend fallback, copy confirmation, and editor
//! insertion without auto-evaluation.

use std::collections::{HashMap, VecDeque};
use std::time::Duration;

use crate::cas::{BackendId, BackendRequest, BackendResult, EvalKind};
use crate::inspect::{
    analysis_from_wire, backend_supports_inspect, parse_inspect_command, unsupported_analysis,
    InspectAnalysis, InspectStatus, InspectTarget, InspectWire,
};
use crate::plot::PlotView;

use super::{input, LocalCasApp};

/// Synthetic request-id base kept apart from history entry ids, plot resample
/// ids (`1 << 63`), and formula ids (`1 << 62`).
pub(crate) const INSPECT_REQUEST_ID_BASE: u64 = 1 << 61;

const COPY_CONFIRMATION_TTL_SECS: f64 = 2.5;
const INSPECT_CACHE_CAPACITY: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct InspectCacheKey {
    pub backend: BackendId,
    pub session_revision: u64,
    pub source: String,
    pub variable: String,
    pub point: String,
    pub order: u32,
    pub range_bits: [u64; 2],
}

#[derive(Debug, Clone, Default)]
pub(crate) struct InspectCache {
    entries: HashMap<InspectCacheKey, InspectWire>,
    order: VecDeque<InspectCacheKey>,
}

impl InspectCache {
    pub(crate) fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
    }

    pub(crate) fn get(&mut self, key: &InspectCacheKey) -> Option<InspectWire> {
        if !self.entries.contains_key(key) {
            return None;
        }
        self.order.retain(|existing| existing != key);
        self.order.push_back(key.clone());
        self.entries.get(key).cloned()
    }

    pub(crate) fn insert(&mut self, key: InspectCacheKey, wire: InspectWire) {
        if self.entries.insert(key.clone(), wire).is_none() {
            self.order.push_back(key);
        } else {
            self.order.retain(|existing| existing != &key);
            self.order.push_back(key);
        }
        while self.entries.len() > INSPECT_CACHE_CAPACITY {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            self.entries.remove(&oldest);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InspectRangeField {
    Lower,
    Upper,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum InspectRangeError {
    NotFinite(InspectRangeField),
    Reversed,
}

impl InspectRangeError {
    pub(crate) fn field(&self) -> Option<InspectRangeField> {
        match self {
            Self::NotFinite(field) => Some(*field),
            Self::Reversed => None,
        }
    }

    pub(crate) fn message(&self) -> String {
        match self {
            Self::NotFinite(InspectRangeField::Lower) => {
                "Range lower bound must be a finite number (locale-independent, e.g. -5)."
                    .to_string()
            }
            Self::NotFinite(InspectRangeField::Upper) => {
                "Range upper bound must be a finite number (locale-independent, e.g. 5)."
                    .to_string()
            }
            Self::Reversed => "Range lower bound must be less than the upper bound.".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InspectRoute {
    pub request_id: u64,
    pub generation: u64,
    pub cache_key: Option<InspectCacheKey>,
}

#[derive(Debug, Clone)]
pub(crate) struct InspectCopyConfirmation {
    pub message: String,
    pub expires_at: f64,
}

#[derive(Debug, Clone)]
pub(crate) struct InspectUiState {
    pub open: bool,
    pub analysis: Option<InspectAnalysis>,
    pub generation: u64,
    pub focus_pending: bool,
    pub copy_confirmation: Option<InspectCopyConfirmation>,
    pub range_lower_text: String,
    pub range_upper_text: String,
    pub taylor_point_text: String,
    pub taylor_order_text: String,
    pub range_error: Option<InspectRangeError>,
    pub series_error: Option<String>,
    pub selected_marker: Option<usize>,
    pub full_plot_open: bool,
    pub full_plot_raise: bool,
    pub plot_view: PlotView,
    pub plot_series_visible: Vec<bool>,
    pub cache: InspectCache,
}

impl Default for InspectUiState {
    fn default() -> Self {
        Self {
            open: false,
            analysis: None,
            generation: 0,
            focus_pending: false,
            copy_confirmation: None,
            range_lower_text: format!("{}", crate::inspect::DEFAULT_INSPECT_RANGE[0]),
            range_upper_text: format!("{}", crate::inspect::DEFAULT_INSPECT_RANGE[1]),
            taylor_point_text: crate::inspect::DEFAULT_SERIES_POINT.to_string(),
            taylor_order_text: crate::inspect::DEFAULT_SERIES_ORDER.to_string(),
            range_error: None,
            series_error: None,
            selected_marker: None,
            full_plot_open: false,
            full_plot_raise: false,
            plot_view: PlotView::default(),
            plot_series_visible: Vec::new(),
            cache: InspectCache::default(),
        }
    }
}

impl InspectUiState {
    pub(crate) fn sync_marker_selection(&mut self, analysis: &InspectAnalysis) {
        let marker_len = match &analysis.plot {
            crate::inspect::Section::Ready(plot) => plot.markers.len(),
            _ => 0,
        };
        if self
            .selected_marker
            .is_some_and(|index| index >= marker_len)
        {
            self.selected_marker = None;
        }
        match &analysis.plot {
            crate::inspect::Section::Ready(plot) => {
                let series_count = plot.data.series.len();
                self.plot_series_visible.resize(series_count, true);
                self.plot_series_visible.truncate(series_count);
                if self.plot_view.bounds.is_none() {
                    self.plot_view.bounds = crate::plot::PlotBounds::from_data(&plot.data);
                }
            }
            _ => self.plot_series_visible.clear(),
        }
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
        self.analysis = None;
        self.focus_pending = false;
        self.copy_confirmation = None;
        self.range_error = None;
        self.series_error = None;
        self.selected_marker = None;
        self.full_plot_open = false;
        self.full_plot_raise = false;
        self.plot_view = PlotView::default();
        self.plot_series_visible.clear();
        self.generation = self.generation.wrapping_add(1);
    }
}

fn diagnostics_message(diagnostics: Vec<crate::mathlang::diagnostics::Diagnostic>) -> String {
    let message = diagnostics
        .into_iter()
        .map(|diagnostic| match diagnostic.hint {
            Some(hint) => format!("{} ({hint})", diagnostic.message),
            None => diagnostic.message,
        })
        .collect::<Vec<_>>()
        .join("; ");
    if message.trim().is_empty() {
        "could not lower inspect expression".to_string()
    } else {
        message
    }
}

fn inspect_code_for_backend(
    backend: BackendId,
    target: &InspectTarget,
    point_source: &str,
    order: u32,
    range: [f64; 2],
) -> Result<String, String> {
    match backend {
        BackendId::Sage => crate::mathlang::sage::inspect_to_sage(
            &target.source,
            &target.variable,
            point_source,
            order,
            range,
        )
        .map_err(diagnostics_message),
        BackendId::SymPy => crate::mathlang::sympy::inspect_to_sympy(
            &target.source,
            &target.variable,
            point_source,
            order,
            range,
        )
        .map_err(diagnostics_message),
        _ => Err(format!(
            "Function inspection is unavailable on {}; select SageMath or SymPy in Settings.",
            backend.display_name()
        )),
    }
}

impl LocalCasApp {
    fn next_inspect_request_id(&mut self) -> u64 {
        let mut id = self.next_inspect_request_id;
        if id == 0 || id >= INSPECT_REQUEST_ID_BASE + (1 << 60) {
            id = INSPECT_REQUEST_ID_BASE;
        }
        self.next_inspect_request_id = id.wrapping_add(1);
        if self.next_inspect_request_id == 0 {
            self.next_inspect_request_id = INSPECT_REQUEST_ID_BASE;
        }
        id
    }

    /// Parse and open an explicit `inspect(expr)` command. Returns true when
    /// the input was handled as an Inspect command (success or diagnostics).
    pub(super) fn try_submit_inspect_command(&mut self, input: &str) -> bool {
        match parse_inspect_command(input) {
            Ok(Some(target)) => {
                self.open_inspect_target(target);
                self.clear_input();
                true
            }
            Ok(None) => false,
            Err(diagnostics) => {
                self.diagnostics = diagnostics.clone();
                self.diagnostic_submitted = true;
                self.compiled_input = Some((self.input.clone(), Err(diagnostics)));
                true
            }
        }
    }

    /// Open the Inspect view for one explicit target and submit one analysis
    /// request (or show an immediate honest unsupported view).
    pub(super) fn open_inspect_target(&mut self, target: InspectTarget) {
        self.result_unit_picker = None;
        self.inspect.open = true;
        self.inspect.focus_pending = true;
        self.inspect.copy_confirmation = None;
        self.inspect.range_lower_text =
            crate::mathlang::format_number(crate::inspect::DEFAULT_INSPECT_RANGE[0]);
        self.inspect.range_upper_text =
            crate::mathlang::format_number(crate::inspect::DEFAULT_INSPECT_RANGE[1]);
        self.inspect.taylor_point_text = crate::inspect::DEFAULT_SERIES_POINT.to_string();
        self.inspect.taylor_order_text = crate::inspect::DEFAULT_SERIES_ORDER.to_string();
        self.inspect.range_error = None;
        self.inspect.series_error = None;
        self.inspect.selected_marker = None;
        self.inspect.full_plot_open = false;
        self.inspect.full_plot_raise = false;
        self.inspect.plot_view = PlotView::default();
        self.inspect.plot_series_visible.clear();
        self.submit_inspect_target_with(
            target,
            crate::inspect::DEFAULT_INSPECT_RANGE,
            crate::inspect::DEFAULT_SERIES_POINT,
            crate::inspect::DEFAULT_SERIES_ORDER,
        );
    }

    fn submit_inspect_target_with(
        &mut self,
        target: InspectTarget,
        range: [f64; 2],
        taylor_point: &str,
        taylor_order: u32,
    ) {
        let backend = self.active_backend;
        let backend_name = self.active_display_name();
        let capabilities = self.active_capabilities();
        self.inspect.generation = self.inspect.generation.wrapping_add(1);
        if self.inspect.generation == 0 {
            self.inspect.generation = 1;
        }
        let generation = self.inspect.generation;
        self.inspect.copy_confirmation = None;
        self.inspect.selected_marker = None;
        self.inspect.range_error = None;
        self.inspect.series_error = None;
        self.inspect.plot_view.bounds = None;
        self.inspect.plot_view.auto_fit = true;

        if !backend_supports_inspect(backend) {
            self.inspect.analysis = Some(unsupported_analysis(
                &target,
                backend,
                &backend_name,
                &capabilities,
                range,
                taylor_point,
                taylor_order,
                generation,
            ));
            self.sync_inspect_drafts_from_analysis();
            return;
        }
        let cache_key = InspectCacheKey {
            backend,
            session_revision: self.session_revision,
            source: target.source.clone(),
            variable: target.variable.clone(),
            point: taylor_point.to_string(),
            order: taylor_order,
            range_bits: [range[0].to_bits(), range[1].to_bits()],
        };
        if let Some(wire) = self.inspect.cache.get(&cache_key) {
            let analysis = analysis_from_wire(
                &target,
                backend,
                &backend_name,
                &capabilities,
                range,
                taylor_point,
                taylor_order,
                None,
                generation,
                wire,
            );
            self.inspect.sync_marker_selection(&analysis);
            self.inspect.analysis = Some(analysis);
            self.sync_inspect_drafts_from_analysis();
            return;
        }

        let code =
            match inspect_code_for_backend(backend, &target, taylor_point, taylor_order, range) {
                Ok(code) => code,
                Err(message) => {
                    let mut analysis = InspectAnalysis::pending(
                        &target,
                        backend,
                        &backend_name,
                        range,
                        taylor_point,
                        taylor_order,
                        generation,
                    );
                    analysis.status = InspectStatus::Error(message.clone());
                    analysis.forms = crate::inspect::Section::Error(message.clone());
                    analysis.plot = crate::inspect::Section::Error(message);
                    self.inspect.analysis = Some(analysis);
                    return;
                }
            };
        let request_id = self.next_inspect_request_id();
        let mut analysis = InspectAnalysis::pending(
            &target,
            backend,
            &backend_name,
            range,
            taylor_point,
            taylor_order,
            generation,
        );
        analysis.request_id = Some(request_id);
        self.inspect.analysis = Some(analysis);
        self.inspect_routes.insert(
            request_id,
            InspectRoute {
                request_id,
                generation,
                cache_key: Some(cache_key),
            },
        );
        self.bridge.submit(BackendRequest {
            id: request_id,
            kind: EvalKind::Expression,
            code,
            name: None,
            plot_path: None,
            plot_style: None,
            plot_params: None,
        });
    }

    pub(crate) fn sync_inspect_drafts_from_analysis(&mut self) {
        if let Some(analysis) = &self.inspect.analysis {
            self.inspect.range_lower_text = crate::mathlang::format_number(analysis.range[0]);
            self.inspect.range_upper_text = crate::mathlang::format_number(analysis.range[1]);
            self.inspect.taylor_point_text = analysis.taylor_point.clone();
            self.inspect.taylor_order_text = analysis.taylor_order.to_string();
        }
    }

    /// Validate the explicit range/series controls and submit one replacement
    /// inspect request. Typing in the controls never submits on its own.
    pub(super) fn apply_inspect_controls(&mut self) {
        let Some(analysis) = self.inspect.analysis.clone() else {
            return;
        };
        self.inspect.range_error = None;
        self.inspect.series_error = None;
        let range = match (
            parse_finite_bound(&self.inspect.range_lower_text),
            parse_finite_bound(&self.inspect.range_upper_text),
        ) {
            (None, _) => {
                self.inspect.range_error =
                    Some(InspectRangeError::NotFinite(InspectRangeField::Lower));
                return;
            }
            (_, None) => {
                self.inspect.range_error =
                    Some(InspectRangeError::NotFinite(InspectRangeField::Upper));
                return;
            }
            (Some(lower), Some(upper)) if lower >= upper => {
                self.inspect.range_error = Some(InspectRangeError::Reversed);
                return;
            }
            (Some(lower), Some(upper)) => [lower, upper],
        };
        let point_text = self.inspect.taylor_point_text.trim().to_string();
        let point_valid = !point_text.is_empty()
            && crate::mathlang::parse_expression(&point_text)
                .map(|expr| crate::mathlang::expression_free_variables(&expr).is_empty())
                .unwrap_or(false);
        let order = self
            .inspect
            .taylor_order_text
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|order| *order <= crate::inspect::MAX_SERIES_ORDER);
        let mut series_valid = true;
        if !point_valid {
            series_valid = false;
            self.inspect.series_error = Some(
                "Expansion point must be a valid constant expression, e.g. 0, 1, or pi/2."
                    .to_string(),
            );
        }
        if order.is_none() {
            series_valid = false;
            self.inspect.series_error = Some(format!(
                "Series order must be an integer from 0 to {}.",
                crate::inspect::MAX_SERIES_ORDER
            ));
        }
        if !series_valid {
            return;
        }
        let order = order.expect("validated order");
        let target = InspectTarget {
            source: analysis.expression.clone(),
            variable: analysis.variable.clone(),
        };
        self.submit_inspect_target_with(target, range, &point_text, order);
    }

    /// Apply a backend outcome to the current Inspect analysis, ignoring stale
    /// generations or closed-view responses.
    pub(super) fn apply_inspect_outcome(
        &mut self,
        route: InspectRoute,
        outcome: Result<BackendResult, String>,
    ) {
        let Some(current) = self.inspect.analysis.as_ref() else {
            return;
        };
        if !self.inspect.open
            || current.request_id != Some(route.request_id)
            || current.generation != route.generation
        {
            return;
        }
        let target = InspectTarget {
            source: current.expression.clone(),
            variable: current.variable.clone(),
        };
        let backend = current.backend;
        let backend_name = current.backend_name.clone();
        let range = current.range;
        let taylor_point = current.taylor_point.clone();
        let taylor_order = current.taylor_order;
        let capabilities = self
            .registry
            .capabilities(backend)
            .unwrap_or_else(|| crate::cas::BackendCapabilities::for_backend(backend));
        match outcome {
            Ok(result) if result.ok => {
                if let Some(wire) = result.inspect_data {
                    if let Some(key) = route.cache_key.clone() {
                        if key.session_revision == self.session_revision {
                            self.inspect.cache.insert(key, (*wire).clone());
                        }
                    }
                    let analysis = analysis_from_wire(
                        &target,
                        backend,
                        &backend_name,
                        &capabilities,
                        range,
                        &taylor_point,
                        taylor_order,
                        Some(route.request_id),
                        route.generation,
                        *wire,
                    );
                    self.inspect.sync_marker_selection(&analysis);
                    self.inspect.analysis = Some(analysis);
                    self.sync_inspect_drafts_from_analysis();
                } else {
                    let message = format!(
                        "Backend {} returned no inspection data for inspect(...). Select SageMath or SymPy in Settings or check the backend worker.",
                        backend_name
                    );
                    if let Some(current) = self.inspect.analysis.as_mut() {
                        mark_inspect_error(current, message);
                    }
                }
            }
            Ok(result) => {
                let message = result
                    .error
                    .map(|error| error.message)
                    .filter(|message| !message.trim().is_empty())
                    .unwrap_or_else(|| format!("Inspect analysis failed on {backend_name}."));
                if let Some(current) = self.inspect.analysis.as_mut() {
                    mark_inspect_error(current, message);
                }
            }
            Err(message) => {
                if let Some(current) = self.inspect.analysis.as_mut() {
                    mark_inspect_error(current, message);
                }
            }
        }
    }

    pub(super) fn apply_inspect_cancelled(&mut self, route: InspectRoute) {
        let Some(current) = self.inspect.analysis.as_mut() else {
            return;
        };
        if current.request_id != Some(route.request_id) || current.generation != route.generation {
            return;
        }
        current.status = InspectStatus::Cancelled;
        current.request_id = None;
        let message = "Inspect analysis cancelled.".to_string();
        current.forms = crate::inspect::Section::Unsupported(message.clone());
        current.plot = crate::inspect::Section::Unsupported(message.clone());
        current.derivatives = crate::inspect::Section::Unsupported(message.clone());
        current.series = crate::inspect::Section::Unsupported(message.clone());
        current.roots = crate::inspect::Section::Unsupported(message.clone());
        current.stationary = crate::inspect::Section::Unsupported(message.clone());
        current.multivariable = crate::inspect::Section::Unsupported(message.clone());
        current.limits = crate::inspect::Section::Unsupported(message.clone());
        current.intervals = crate::inspect::Section::Unsupported(message.clone());
        current.additional = crate::inspect::Section::Unsupported(message.clone());
        current.provenance = crate::inspect::Section::Unsupported(message);
    }

    pub(super) fn cancel_active_inspect(&mut self) {
        let Some(request_id) = self
            .inspect
            .analysis
            .as_ref()
            .filter(|analysis| matches!(analysis.status, InspectStatus::Pending))
            .and_then(|analysis| analysis.request_id)
        else {
            return;
        };
        if self.inspect_routes.contains_key(&request_id) {
            self.bridge.cancel(request_id);
        }
    }

    pub(super) fn cancel_inspect_on_backend_switch(&mut self) {
        let routes = std::mem::take(&mut self.inspect_routes);
        for request_id in routes.keys() {
            self.bridge.cancel(*request_id);
        }
        if self.inspect.open || self.inspect.analysis.is_some() {
            self.inspect.close();
        }
    }

    pub(super) fn close_inspect(&mut self, ctx: &egui::Context) {
        if let Some(request_id) = self
            .inspect
            .analysis
            .as_ref()
            .and_then(|analysis| analysis.request_id)
        {
            if self.inspect_routes.remove(&request_id).is_some() {
                self.bridge.cancel(request_id);
            }
        }
        self.inspect.close();
        if !self.settings_open {
            self.focus_input = true;
            ctx.memory_mut(|memory| memory.request_focus(input::input_id()));
        }
        ctx.request_repaint();
    }

    pub(super) fn inspect_copy(&mut self, ctx: &egui::Context, label: &str, text: String) {
        if text.is_empty() {
            return;
        }
        ctx.copy_text(text);
        ctx.request_repaint();
        let now = ctx.input(|input| input.time);
        self.inspect.copy_confirmation = Some(InspectCopyConfirmation {
            message: format!("Copied {label}."),
            expires_at: now + COPY_CONFIRMATION_TTL_SECS,
        });
        ctx.request_repaint_after(Duration::from_secs_f64(COPY_CONFIRMATION_TTL_SECS));
    }

    pub(super) fn inspect_copy_confirmation_text(&self, ctx: &egui::Context) -> Option<String> {
        let confirmation = self.inspect.copy_confirmation.as_ref()?;
        let now = ctx.input(|input| input.time);
        if now >= confirmation.expires_at {
            None
        } else {
            Some(confirmation.message.clone())
        }
    }

    /// Insert a derived Inspect expression into the editor without evaluating,
    /// changing history/selection, or closing the Inspect view.
    pub(super) fn inspect_insert_expression(&mut self, ctx: &egui::Context, expression: &str) {
        let trimmed = expression.trim();
        if trimmed.is_empty() {
            return;
        }
        self.input = trimmed.to_string();
        self.diagnostics.clear();
        self.diagnostic_submitted = false;
        self.history_cursor = None;
        self.assist_popup = None;
        self.refresh_diagnostics();
        self.pending_cursor = Some(self.input.len());
        self.focus_input = true;
        ctx.memory_mut(|memory| memory.request_focus(input::input_id()));
        ctx.request_repaint();
    }

    pub(super) fn inspect_retry(&mut self) {
        let Some(analysis) = self.inspect.analysis.clone() else {
            return;
        };
        if analysis.backend != self.active_backend {
            self.inspect.close();
            return;
        }
        let target = InspectTarget {
            source: analysis.expression,
            variable: analysis.variable,
        };
        self.submit_inspect_target_with(
            target,
            analysis.range,
            &analysis.taylor_point,
            analysis.taylor_order,
        );
    }
}

fn parse_finite_bound(text: &str) -> Option<f64> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    // Reject locale-style commas and non-finite values deterministically.
    if trimmed.contains(',') {
        return None;
    }
    let value = trimmed.parse::<f64>().ok()?;
    value.is_finite().then_some(value)
}

fn mark_inspect_error(analysis: &mut InspectAnalysis, message: String) {
    analysis.status = InspectStatus::Error(message.clone());
    use crate::inspect::Section::Error;
    analysis.forms = Error(message.clone());
    analysis.plot = Error(message.clone());
    analysis.derivatives = Error(message.clone());
    analysis.series = Error(message.clone());
    analysis.roots = Error(message.clone());
    analysis.stationary = Error(message.clone());
    analysis.multivariable = Error(message.clone());
    analysis.limits = Error(message.clone());
    analysis.intervals = Error(message.clone());
    analysis.additional = Error(message.clone());
    analysis.provenance = Error(message);
}
