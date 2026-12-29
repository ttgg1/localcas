//! App-level integration for interactive plot windows: result-card opening,
//! structured plot cache lifecycle, synthetic debounced resample requests, and
//! bridge event routing. Rendering lives in [`super::plot_window`].

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::cas::{BackendRequest, BackendResult, EvalKind};
use crate::mathlang::CalculationKind;
use crate::plot::{
    load_plot_cache, plot_cache_path_in, plot_spec_from_input, save_plot_cache, OpenOutcome,
    PlotData, PlotOpenRequest, PlotSpec, PlotSpecError, PngFallbackStatus, ResampleApplyOutcome,
    ResampleRequest, CANCELLED_ERROR,
};

use super::help_panel::session_var_names;
use super::{compiled_from_lowered, selected_entry, LocalCasApp, Outcome};

/// Synthetic request-id base kept far above ordinary history entry ids so
/// resample responses never collide with session entries.
pub(super) const RESAMPLE_REQUEST_ID_BASE: u64 = 1 << 63;

const MISSING_CACHE_REASON: &str =
    "No cached interactive plot data for this entry; showing the legacy PNG plot.";
const CORRUPT_CACHE_REASON: &str =
    "Cached interactive plot data for this entry is unreadable; showing the legacy PNG plot.";
const NO_STRUCTURED_DATA_ERROR: &str = "plot returned no usable data";

/// Whether the result card should offer the interactive plot action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PlotOpenAvailability {
    pub available: bool,
    pub reason: Option<String>,
}

impl PlotOpenAvailability {
    pub(super) fn available() -> Self {
        Self {
            available: true,
            reason: None,
        }
    }

    pub(super) fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            available: false,
            reason: Some(reason.into()),
        }
    }

    pub(super) fn is_available(&self) -> bool {
        self.available
    }

    pub(super) fn reason(&self) -> &str {
        self.reason
            .as_deref()
            .unwrap_or("Interactive plot data is unavailable.")
    }
}

/// Mapping for one synthetic resample request currently owned by the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResampleRoute {
    pub request_id: u64,
    pub entry_id: u64,
    pub generation: u64,
    pub image_path: PathBuf,
}

/// Default parameter overrides for an initial plot submission, if any free
/// parameters were discovered. Non-plot or non-friendly inputs return `None`.
pub(super) fn plot_params_for_submission(
    input: &str,
    session_names: &[String],
) -> Option<BTreeMap<String, f64>> {
    let spec = plot_spec_from_input(input, session_names).ok()?;
    let defaults = spec.parameter_defaults();
    (!defaults.is_empty()).then_some(defaults)
}

impl LocalCasApp {
    pub(super) fn plot_now_ms(&self) -> u64 {
        if let Some(ms) = self.plot_clock_ms {
            return ms;
        }
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis() as u64)
            .unwrap_or(0)
    }

    fn session_names_for_entry(&self, entry_id: u64) -> Vec<String> {
        if let Some(index) = self
            .session
            .entries
            .iter()
            .position(|entry| entry.id == entry_id)
        {
            session_var_names(&self.session.entries[..=index])
        } else {
            session_var_names(&self.session.entries)
        }
    }

    fn plot_spec_for_entry_id(
        &self,
        entry_id: u64,
        input: &str,
    ) -> Result<PlotSpec, PlotSpecError> {
        let names = self.session_names_for_entry(entry_id);
        plot_spec_from_input(input, &names)
    }

    fn load_plot_data_into_memory(&mut self, entry_id: u64) -> bool {
        if self.plot_data_cache.contains_key(&entry_id) {
            return true;
        }
        if let Some(data) = load_plot_cache(&self.config_dir, entry_id) {
            self.plot_data_cache.insert(entry_id, data);
            return true;
        }
        false
    }

    pub(super) fn store_initial_plot_data(&mut self, entry_id: u64, data: PlotData) {
        if let Some(normalized) = data.normalized() {
            let _ = save_plot_cache(&self.config_dir, entry_id, &normalized);
            self.plot_data_cache.insert(entry_id, normalized);
        }
    }

    /// Availability for the `Open interactive plot` result-card action.
    pub(super) fn plot_open_availability_for_id(&mut self, entry_id: u64) -> PlotOpenAvailability {
        let Some((input, kind, is_plot_outcome)) = self
            .session
            .entries
            .iter()
            .find(|entry| entry.id == entry_id)
            .map(|entry| {
                (
                    entry.input.clone(),
                    entry.kind.clone(),
                    matches!(entry.outcome, Outcome::Plot { .. }),
                )
            })
        else {
            return PlotOpenAvailability::unavailable("Plot entry is no longer in history.");
        };
        if kind != CalculationKind::Plot {
            return PlotOpenAvailability::unavailable(
                "This entry is not a friendly plot calculation; showing the legacy PNG plot.",
            );
        }
        if !is_plot_outcome {
            return PlotOpenAvailability::unavailable(
                "This entry has no completed plot result; showing the legacy outcome.",
            );
        }
        if let Err(error) = self.plot_spec_for_entry_id(entry_id, &input) {
            return PlotOpenAvailability::unavailable(format!(
                "Interactive plot unavailable: {error}. Showing the legacy PNG plot."
            ));
        }
        if self.plot_windows.has(entry_id) || self.load_plot_data_into_memory(entry_id) {
            return PlotOpenAvailability::available();
        }
        let cache_path = plot_cache_path_in(&self.config_dir, entry_id);
        if cache_path.is_file() {
            PlotOpenAvailability::unavailable(CORRUPT_CACHE_REASON)
        } else {
            PlotOpenAvailability::unavailable(MISSING_CACHE_REASON)
        }
    }

    /// Precompute result-card plot availability for every completed plot entry.
    pub(super) fn plot_open_availability_map(&mut self) -> HashMap<u64, PlotOpenAvailability> {
        let plot_ids: Vec<u64> = self
            .session
            .entries
            .iter()
            .filter(|entry| {
                entry.kind == CalculationKind::Plot && matches!(entry.outcome, Outcome::Plot { .. })
            })
            .map(|entry| entry.id)
            .collect();
        let mut map = HashMap::new();
        for entry_id in plot_ids {
            map.insert(entry_id, self.plot_open_availability_for_id(entry_id));
        }
        map
    }

    /// Availability for the currently selected result card, if any.
    pub(super) fn selected_plot_open_availability(&mut self) -> Option<PlotOpenAvailability> {
        let entry_id = selected_entry(&self.session).map(|entry| entry.id)?;
        Some(self.plot_open_availability_for_id(entry_id))
    }

    /// Open (or raise) the interactive plot window for a completed structured
    /// plot entry using in-memory data or the on-disk cache. Never submits a
    /// bridge request or mutates history/selection/editor state.
    pub(super) fn open_plot_entry_window(&mut self, entry_id: u64) -> Result<OpenOutcome, String> {
        if self.plot_windows.has(entry_id) {
            self.plot_windows
                .request_raise(entry_id)
                .map_err(|error| error.to_string())?;
            return Ok(OpenOutcome::Raised);
        }
        let Some((input, kind, image_path)) = self
            .session
            .entries
            .iter()
            .find(|entry| entry.id == entry_id)
            .map(|entry| {
                let image_path = match &entry.outcome {
                    Outcome::Plot { image_path, .. } => Some(image_path.clone()),
                    _ => None,
                };
                (entry.input.clone(), entry.kind.clone(), image_path)
            })
        else {
            return Err("plot entry is no longer in history".to_string());
        };
        if kind != CalculationKind::Plot {
            return Err("entry is not a plot calculation".to_string());
        }
        let Some(image_path) = image_path else {
            return Err("entry has no completed plot result".to_string());
        };
        let spec = self
            .plot_spec_for_entry_id(entry_id, &input)
            .map_err(|error| error.to_string())?;
        if !self.load_plot_data_into_memory(entry_id) {
            let cache_path = plot_cache_path_in(&self.config_dir, entry_id);
            return Err(if cache_path.is_file() {
                CORRUPT_CACHE_REASON.to_string()
            } else {
                MISSING_CACHE_REASON.to_string()
            });
        }
        let data = self
            .plot_data_cache
            .get(&entry_id)
            .cloned()
            .ok_or_else(|| MISSING_CACHE_REASON.to_string())?;
        let fallback = if image_path.as_os_str().is_empty() {
            PngFallbackStatus::unavailable("legacy plot PNG path is empty")
        } else {
            PngFallbackStatus::ready(image_path)
        };
        let request = PlotOpenRequest::new(entry_id, spec, Some(data)).with_png_fallback(fallback);
        self.plot_windows
            .open(request)
            .map_err(|error| error.to_string())
    }

    /// Route one completed/error/cancelled event for a resample route.
    pub(super) fn apply_plot_resample_outcome(
        &mut self,
        route: ResampleRoute,
        outcome: Result<BackendResult, String>,
    ) {
        let _ = std::fs::remove_file(&route.image_path);
        match outcome {
            Ok(result) if result.ok => {
                let Some(data) = result.plot_data else {
                    let _ = self.plot_windows.apply_resample_error(
                        route.entry_id,
                        route.generation,
                        NO_STRUCTURED_DATA_ERROR,
                    );
                    return;
                };
                let applied = self.plot_windows.apply_resample_success(
                    route.entry_id,
                    route.generation,
                    data,
                );
                if applied == ResampleApplyOutcome::Applied {
                    if let Some(data) = self
                        .plot_windows
                        .get(route.entry_id)
                        .and_then(|window| window.last_valid_data.clone())
                    {
                        let _ = save_plot_cache(&self.config_dir, route.entry_id, &data);
                        self.plot_data_cache.insert(route.entry_id, data);
                    }
                }
            }
            Ok(result) => {
                let error_label = self.registry.error_label(self.active_backend);
                let message = result
                    .error
                    .map(|error| error.message)
                    .unwrap_or(error_label);
                self.invalidate_result_cache();
                let _ = self.plot_windows.apply_resample_error(
                    route.entry_id,
                    route.generation,
                    message,
                );
            }
            Err(message) => {
                self.invalidate_result_cache();
                let _ = self.plot_windows.apply_resample_error(
                    route.entry_id,
                    route.generation,
                    message,
                );
            }
        }
    }

    pub(super) fn apply_plot_resample_cancelled(&mut self, route: ResampleRoute) {
        let _ = std::fs::remove_file(&route.image_path);
        self.invalidate_result_cache();
        let _ = self.plot_windows.apply_resample_error(
            route.entry_id,
            route.generation,
            CANCELLED_ERROR,
        );
    }

    /// Submit due debounced resample requests using the source plot input and
    /// parameter overrides. Resample results never create history entries.
    pub(super) fn dispatch_due_plot_resamples(&mut self) {
        let now_ms = self.plot_now_ms();
        let requests = self.plot_windows.collect_due_resamples(now_ms);
        for request in requests {
            self.submit_plot_resample(request);
        }
    }

    fn submit_plot_resample(&mut self, request: ResampleRequest) {
        let ResampleRequest {
            entry_id,
            params,
            generation,
        } = request;
        let Some(input) = self
            .plot_windows
            .get(entry_id)
            .map(|window| window.spec.input.clone())
        else {
            return;
        };
        let compiled = match self.lower_input_active(&input).map(compiled_from_lowered) {
            Ok(compiled) => compiled,
            Err(diagnostics) => {
                let message = diagnostics
                    .into_iter()
                    .map(|diagnostic| diagnostic.message)
                    .collect::<Vec<_>>()
                    .join("; ");
                let message = if message.trim().is_empty() {
                    "could not lower plot expression".to_string()
                } else {
                    message
                };
                let _ = self
                    .plot_windows
                    .apply_resample_error(entry_id, generation, message);
                return;
            }
        };
        if compiled.kind != CalculationKind::Plot {
            let _ = self.plot_windows.apply_resample_error(
                entry_id,
                generation,
                "plot input no longer lowers to a plot",
            );
            return;
        }
        let request_id = self.next_plot_resample_id;
        self.next_plot_resample_id = self.next_plot_resample_id.wrapping_add(1);
        if self.next_plot_resample_id == 0 {
            self.next_plot_resample_id = RESAMPLE_REQUEST_ID_BASE;
        }
        let image_path = self
            .plot_dir
            .join(format!("{entry_id}.resample-{generation}.png"));
        let route = ResampleRoute {
            request_id,
            entry_id,
            generation,
            image_path: image_path.clone(),
        };
        self.plot_resample_routes.insert(request_id, route);
        self.bridge.submit(BackendRequest {
            id: request_id,
            kind: EvalKind::Plot,
            code: compiled.sage_code,
            name: None,
            plot_path: Some(image_path.to_string_lossy().into_owned()),
            plot_style: None,
            plot_params: Some(params),
        });
    }

    /// Drop pending routes and temporary PNGs for windows that have closed.
    pub(super) fn cleanup_closed_plot_windows(&mut self) {
        let stale: Vec<u64> = self
            .plot_resample_routes
            .iter()
            .filter(|(_, route)| !self.plot_windows.has(route.entry_id))
            .map(|(request_id, _)| *request_id)
            .collect();
        for request_id in stale {
            if let Some(route) = self.plot_resample_routes.remove(&request_id) {
                let _ = std::fs::remove_file(&route.image_path);
            }
        }
    }

    /// Cancel any in-flight plot resampling when the backend is replaced.
    pub(super) fn cancel_plot_resamples_on_backend_switch(&mut self) {
        self.plot_windows.cancel_pending_resamples();
        let routes = std::mem::take(&mut self.plot_resample_routes);
        for (_, route) in routes {
            let _ = std::fs::remove_file(&route.image_path);
        }
    }

    /// Request a repaint when the next debounce deadline is reached.
    pub(super) fn schedule_plot_repaint(&self, ctx: &egui::Context) {
        let Some(deadline) = self.plot_windows.next_debounce_deadline_ms() else {
            return;
        };
        let now_ms = self.plot_now_ms();
        if deadline > now_ms {
            ctx.request_repaint_after(Duration::from_millis(deadline - now_ms));
        } else if self.plot_windows.iter().any(|window| {
            window.has_scheduled_resample() && window.in_flight_generation().is_none()
        }) {
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
#[path = "plot_integration_tests.rs"]
mod tests;
