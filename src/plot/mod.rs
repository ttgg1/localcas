//! Pure plot data structures shared by the protocol, workers, and UI.

pub mod model;
pub mod spec;
pub mod state;

pub use model::{
    default_plot_var, PlotData, PlotDataError, PlotPoint, PlotSeries, MAX_PLOT_POINTS_PER_SERIES,
    MAX_PLOT_SERIES,
};
pub use spec::{
    discover_parameters, discover_parameters_from_input, expand_slider_bounds,
    format_parameter_map_substitutions, format_parameter_substitutions, format_parameter_value,
    format_plot_summary, is_series_visible, nearest_plot_point, normalize_plot_data_for_spec,
    normalize_series_visibility, parse_parameter_text, plot_data_to_csv, plot_data_to_csv_visible,
    plot_input_with_bounds, plot_spec_from_input, reset_parameters, series_display_label,
    toggle_series_visibility, validate_parameter_value, NearestPoint, ParameterValueError,
    PlotParameter, PlotSeriesSpec, PlotSpec, PlotSpecError, DEFAULT_PARAMETER_MAX,
    DEFAULT_PARAMETER_MIN, DEFAULT_PARAMETER_STEP, DEFAULT_PARAMETER_VALUE, DEFAULT_PLOT_LOWER,
    DEFAULT_PLOT_UPPER,
};
pub use state::{
    delete_plot_cache, load_plot_cache, plot_cache_dir, plot_cache_path, plot_cache_path_in,
    save_plot_cache, OpenOutcome, ParameterEditOutcome, PlotBounds, PlotOpenError, PlotOpenRequest,
    PlotParameterDraft, PlotRangeBound, PlotView, PlotWindow, PlotWindowError, PlotWindows,
    PngFallbackStatus, RangeEditOutcome, ResampleApplyOutcome, ResampleRequest, CANCELLED_ERROR,
    MAX_PLOT_CACHE_BYTES, PLOT_CACHE_DIR, PLOT_CACHE_SCHEMA_VERSION, RESAMPLE_DEBOUNCE_MS,
};

#[cfg(test)]
mod tests;
