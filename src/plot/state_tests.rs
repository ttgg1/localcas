use super::*;
use crate::plot::{plot_spec_from_input, PlotPoint, PlotSeries};
use std::time::{SystemTime, UNIX_EPOCH};

struct TestDir(PathBuf);

impl TestDir {
    fn new(name: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "localcas-plot-cache-test-{}-{}-{}",
            std::process::id(),
            name,
            nanos
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn spec(input: &str) -> PlotSpec {
    plot_spec_from_input(input, &[]).unwrap()
}

fn series(label: &str, points: &[(f64, f64)]) -> PlotSeries {
    PlotSeries::new(
        label,
        label,
        points.iter().map(|&(x, y)| PlotPoint { x, y }).collect(),
    )
}

fn data(range: Option<[f64; 2]>, series: Vec<PlotSeries>) -> PlotData {
    PlotData::new("x", range, series)
}

fn basic_data() -> PlotData {
    data(
        Some([-1.0, 1.0]),
        vec![series("a*x", &[(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)])],
    )
}

fn open_one(entry_id: u64, spec_input: &str, plot_data: PlotData) -> PlotWindows {
    let mut windows = PlotWindows::new();
    let outcome = windows
        .open(PlotOpenRequest::new(
            entry_id,
            spec(spec_input),
            Some(plot_data),
        ))
        .unwrap();
    assert_eq!(outcome, OpenOutcome::Opened);
    windows
}

#[test]
fn open_rejects_unavailable_and_missing_or_unusable_structured_data() {
    let mut windows = PlotWindows::new();
    let spec = spec("plot(x^2, x=-1..1)");
    let unavailable = PlotOpenRequest::new(1, spec.clone(), Some(basic_data()))
        .with_unavailable_reason("backend does not provide structured data");
    assert_eq!(
        windows.open(unavailable),
        Err(PlotOpenError::Unavailable(
            "backend does not provide structured data".to_string()
        ))
    );
    assert!(!windows.has(1));

    let blank_reason =
        PlotOpenRequest::new(2, spec.clone(), Some(basic_data())).with_unavailable_reason("   ");
    assert_eq!(
        windows.open(blank_reason),
        Err(PlotOpenError::Unavailable(
            UNAVAILABLE_DEFAULT_MESSAGE.to_string()
        ))
    );

    assert_eq!(
        windows.open(PlotOpenRequest::new(3, spec.clone(), None)),
        Err(PlotOpenError::NoStructuredData)
    );
    let empty = data(None, vec![]);
    assert_eq!(
        windows.open(PlotOpenRequest::new(4, spec, Some(empty))),
        Err(PlotOpenError::NoStructuredData)
    );
    assert!(windows.is_empty());
}

#[test]
fn open_initializes_defaults_and_png_fallback() {
    let fallback = PngFallbackStatus::ready("/tmp/plot.png");
    let mut windows = PlotWindows::new();
    let req = PlotOpenRequest::new(
        7,
        spec("plot(a*x, x=-1..1)"),
        Some(data(
            Some([-1.0, 1.0]),
            vec![series("a*x", &[(-1.0, -2.0), (1.0, 2.0)])],
        )),
    )
    .with_png_fallback(fallback.clone());
    assert_eq!(windows.open(req).unwrap(), OpenOutcome::Opened);
    assert!(windows.has(7));
    assert_eq!(windows.list(), vec![7]);
    assert_eq!(windows.len(), 1);
    assert!(!windows.is_empty());
    let window = windows.get(7).unwrap();
    assert_eq!(window.entry_id, 7);
    assert_eq!(window.parameter_text("a"), Some("1"));
    assert_eq!(window.parameter_error("a"), None);
    assert_eq!(window.spec.parameters[0].value, 1.0);
    assert_eq!(window.series_visibility, vec![true]);
    assert!(window.last_valid_data.is_some());
    assert_eq!(window.backend_error, None);
    assert!(window.view.auto_fit);
    assert!(!window.view.equal_aspect);
    assert!(window.view.grid);
    assert_eq!(
        window.view.bounds,
        Some(PlotBounds {
            x_min: -1.0,
            x_max: 1.0,
            y_min: -2.0,
            y_max: 2.0
        })
    );
    assert_eq!(window.last_sampling_params.get("a"), Some(&1.0));
    assert_eq!(window.debounce_deadline_ms, None);
    assert_eq!(window.png_fallback, Some(fallback));
    assert!(!window.is_pending());
    assert_eq!(window.summary(), "plot(a*x, x=-1..1) (a = 1)");
    assert!(windows.take_raise_request(7));
    assert!(!windows.take_raise_request(7));
}

#[test]
fn open_existing_raises_without_resetting_state_and_windows_are_independent() {
    let mut windows = open_one(1, "plot(a*x, x=-1..1)", basic_data());
    windows.set_parameter_value(1, "a", 2.5, 100).unwrap();
    windows.toggle_series_visible(1, 0).unwrap();
    windows.set_equal_aspect(1, true).unwrap();
    windows.set_grid(1, false).unwrap();
    let _ = windows.take_raise_request(1);

    let raised = windows
        .open(PlotOpenRequest::new(
            1,
            spec("plot(a*x, x=-1..1)"),
            Some(basic_data()),
        ))
        .unwrap();
    assert_eq!(raised, OpenOutcome::Raised);
    assert!(windows.take_raise_request(1));
    let window = windows.get(1).unwrap();
    assert_eq!(window.spec.parameters[0].value, 2.5);
    assert_eq!(window.series_visibility, vec![false]);
    assert!(window.view.equal_aspect);
    assert!(!window.view.grid);
    assert_eq!(window.backend_error, None);
    assert!(window.is_pending());
    let generation_one = window.generation;
    let deadline_one = window.debounce_deadline_ms;

    let other = windows
        .open(PlotOpenRequest::new(
            2,
            spec("plot(a*x, x=-1..1)"),
            Some(basic_data()),
        ))
        .unwrap();
    assert_eq!(other, OpenOutcome::Opened);
    assert_eq!(windows.list(), vec![1, 2]);
    assert_eq!(windows.get(2).unwrap().spec.parameters[0].value, 1.0);
    assert_eq!(windows.get(2).unwrap().series_visibility, vec![true]);
    assert_eq!(windows.get(2).unwrap().spec.input, "plot(a*x, x=-1..1)");

    windows.set_parameter_value(2, "a", -3.0, 200).unwrap();
    assert_eq!(windows.get(1).unwrap().spec.parameters[0].value, 2.5);
    assert_eq!(windows.get(2).unwrap().spec.parameters[0].value, -3.0);
    assert_eq!(windows.get(1).unwrap().generation, generation_one);
    assert_eq!(windows.get(1).unwrap().debounce_deadline_ms, deadline_one);
    assert!(windows.get(2).unwrap().is_pending());
}

#[test]
fn close_remove_and_reopen_reset_state_while_late_responses_are_ignored() {
    let mut windows = open_one(5, "plot(a*x, x=-1..1)", basic_data());
    windows.set_parameter_value(5, "a", 2.0, 0).unwrap();
    let old_generation = windows.get(5).unwrap().generation;
    let request = windows.begin_resample(5, RESAMPLE_DEBOUNCE_MS).unwrap();
    assert_eq!(request.generation, old_generation);
    windows.toggle_series_visible(5, 0).unwrap();
    windows.set_grid(5, false).unwrap();

    assert!(windows.close(5));
    assert!(!windows.close(5));
    assert!(!windows.has(5));
    assert!(windows.is_empty());
    assert_eq!(
        windows.apply_resample_success(5, old_generation, basic_data()),
        ResampleApplyOutcome::Ignored
    );
    assert_eq!(
        windows.apply_resample_error(5, old_generation, "late error"),
        ResampleApplyOutcome::Ignored
    );

    let reopened = windows
        .open(PlotOpenRequest::new(
            5,
            spec("plot(a*x, x=-1..1)"),
            Some(basic_data()),
        ))
        .unwrap();
    assert_eq!(reopened, OpenOutcome::Opened);
    let window = windows.get(5).unwrap();
    assert_eq!(window.spec.parameters[0].value, 1.0);
    assert_eq!(window.series_visibility, vec![true]);
    assert!(window.view.grid);
    assert!(window.generation > old_generation);
    assert_eq!(
        windows.apply_resample_success(5, old_generation, basic_data()),
        ResampleApplyOutcome::Ignored
    );
    windows.set_parameter_value(5, "a", 4.0, 0).unwrap();
    let new_request = windows.begin_resample(5, RESAMPLE_DEBOUNCE_MS).unwrap();
    assert_ne!(new_request.generation, old_generation);
    assert_eq!(
        windows.apply_resample_success(5, old_generation, basic_data()),
        ResampleApplyOutcome::Ignored
    );
    assert_eq!(
        windows.apply_resample_success(5, new_request.generation, basic_data()),
        ResampleApplyOutcome::Applied
    );

    assert!(windows.remove(5));
    assert!(!windows.has(5));
    assert_eq!(
        windows.toggle_series_visible(5, 0),
        Err(PlotWindowError::UnknownEntry(5))
    );
}

#[test]
fn parameter_text_validation_preserves_last_valid_state_and_schedules_changes() {
    let mut windows = open_one(1, "plot(a*x, x=-1..1)", basic_data());
    let initial_generation = windows.get(1).unwrap().generation;
    let initial_data = windows.get(1).unwrap().last_valid_data.clone();

    for (text, expected_error) in [
        ("", ParameterValueError::Blank),
        ("   ", ParameterValueError::Blank),
        ("abc", ParameterValueError::InvalidNumber),
        ("1,5", ParameterValueError::InvalidNumber),
        ("NaN", ParameterValueError::NonFinite),
        ("inf", ParameterValueError::NonFinite),
        ("-infinity", ParameterValueError::NonFinite),
    ] {
        assert_eq!(
            windows.set_parameter_text(1, "a", text, 0).unwrap(),
            ParameterEditOutcome::Invalid(expected_error)
        );
        let window = windows.get(1).unwrap();
        assert_eq!(window.parameter_text("a"), Some(text));
        assert_eq!(window.parameter_error("a"), Some(expected_error));
        assert_eq!(window.spec.parameters[0].value, 1.0);
        assert_eq!(window.last_valid_data, initial_data);
        assert_eq!(window.generation, initial_generation);
        assert!(!window.is_pending());
        assert_eq!(window.debounce_deadline_ms, None);
    }

    assert_eq!(
        windows.set_parameter_text(1, "a", "1.0", 50).unwrap(),
        ParameterEditOutcome::Unchanged
    );
    assert_eq!(windows.get(1).unwrap().parameter_error("a"), None);
    assert_eq!(windows.get(1).unwrap().parameter_text("a"), Some("1.0"));
    assert_eq!(windows.get(1).unwrap().generation, initial_generation);
    assert!(!windows.get(1).unwrap().is_pending());

    let scheduled = windows.set_parameter_text(1, "a", "2.5", 100).unwrap();
    assert_eq!(
        scheduled,
        ParameterEditOutcome::Scheduled {
            generation: windows.get(1).unwrap().generation
        }
    );
    assert!(windows.get(1).unwrap().generation > initial_generation);
    let window = windows.get(1).unwrap();
    assert_eq!(window.spec.parameters[0].value, 2.5);
    assert_eq!(window.parameter_text("a"), Some("2.5"));
    assert_eq!(window.parameter_error("a"), None);
    assert_eq!(
        window.debounce_deadline_ms,
        Some(100 + RESAMPLE_DEBOUNCE_MS)
    );
    assert!(window.is_pending());
    assert_eq!(window.last_valid_data, initial_data);

    assert_eq!(
        windows.set_parameter_text(1, "missing", "2", 0),
        Err(PlotWindowError::UnknownParameter("missing".to_string()))
    );
    assert_eq!(
        windows.set_parameter_text(99, "a", "2", 0),
        Err(PlotWindowError::UnknownEntry(99))
    );
}

#[test]
fn slider_value_updates_sync_text_clear_errors_and_validate_finite() {
    let mut windows = open_one(1, "plot(a*x, x=-1..1)", basic_data());
    windows.set_parameter_text(1, "a", "oops", 0).unwrap();
    let before = windows.get(1).unwrap().generation;
    let outcome = windows.set_parameter_value(1, "a", 1.0, 10).unwrap();
    assert_eq!(outcome, ParameterEditOutcome::Unchanged);
    let window = windows.get(1).unwrap();
    assert_eq!(window.parameter_text("a"), Some("1"));
    assert_eq!(window.parameter_error("a"), None);
    assert_eq!(window.generation, before);
    assert!(!window.is_pending());

    let outcome = windows.set_parameter_value(1, "a", 7.25, 20).unwrap();
    assert!(matches!(outcome, ParameterEditOutcome::Scheduled { .. }));
    let window = windows.get(1).unwrap();
    assert_eq!(window.spec.parameters[0].value, 7.25);
    assert_eq!(window.parameter_text("a"), Some("7.25"));
    assert_eq!(window.parameter_error("a"), None);
    assert_eq!(window.debounce_deadline_ms, Some(20 + RESAMPLE_DEBOUNCE_MS));

    let window_before = window.clone();
    assert_eq!(
        windows.set_parameter_value(1, "a", f64::NAN, 30).unwrap(),
        ParameterEditOutcome::Invalid(ParameterValueError::NonFinite)
    );
    assert_eq!(
        windows
            .set_parameter_value(1, "a", f64::INFINITY, 30)
            .unwrap(),
        ParameterEditOutcome::Invalid(ParameterValueError::NonFinite)
    );
    assert_eq!(windows.get(1).unwrap(), &window_before);

    assert_eq!(
        windows.set_parameter_text(1, "a", "2.5", 30).unwrap(),
        ParameterEditOutcome::Scheduled {
            generation: windows.get(1).unwrap().generation
        }
    );
    assert_eq!(windows.get(1).unwrap().spec.parameters[0].value, 2.5);
}

#[test]
fn reset_one_and_all_restore_defaults_and_schedule_only_when_changed() {
    let mut windows = open_one(1, "plot(a*x + b, x=-1..1)", basic_data());
    windows.set_parameter_text(1, "a", "bad", 0).unwrap();
    let unchanged = windows.reset_parameter(1, "a", 10).unwrap();
    assert_eq!(unchanged, ParameterEditOutcome::Unchanged);
    let window = windows.get(1).unwrap();
    assert_eq!(window.parameter_text("a"), Some("1"));
    assert_eq!(window.parameter_error("a"), None);
    assert!(!window.is_pending());

    assert_eq!(
        windows.reset_parameter(1, "missing", 10),
        Err(PlotWindowError::UnknownParameter("missing".to_string()))
    );

    windows.set_parameter_value(1, "a", 2.0, 20).unwrap();
    let after_reset_a = windows.reset_parameter(1, "a", 30).unwrap();
    assert!(matches!(
        after_reset_a,
        ParameterEditOutcome::Scheduled { .. }
    ));
    let after_a = windows.get(1).unwrap().generation;
    let deadline_after_a = windows.get(1).unwrap().debounce_deadline_ms;
    assert_eq!(deadline_after_a, Some(30 + RESAMPLE_DEBOUNCE_MS));
    let unchanged_all = windows.reset_all_parameters(1, 40).unwrap();
    assert_eq!(unchanged_all, ParameterEditOutcome::Unchanged);
    assert_eq!(windows.get(1).unwrap().generation, after_a);
    assert_eq!(
        windows.get(1).unwrap().debounce_deadline_ms,
        deadline_after_a
    );

    windows.set_parameter_value(1, "a", 3.0, 100).unwrap();
    windows.set_parameter_value(1, "b", 4.0, 110).unwrap();
    let before_reset = windows.get(1).unwrap().generation;
    let scheduled = windows.reset_all_parameters(1, 200).unwrap();
    assert!(matches!(scheduled, ParameterEditOutcome::Scheduled { .. }));
    let window = windows.get(1).unwrap();
    assert!(window.generation > before_reset);
    assert_eq!(window.spec.parameters[0].value, 1.0);
    assert_eq!(window.spec.parameters[1].value, 1.0);
    assert_eq!(window.parameter_text("a"), Some("1"));
    assert_eq!(window.parameter_text("b"), Some("1"));
    assert_eq!(
        window.debounce_deadline_ms,
        Some(200 + RESAMPLE_DEBOUNCE_MS)
    );

    let generation = window.generation;
    windows.set_parameter_value(1, "a", 5.0, 300).unwrap();
    let scheduled_one = windows.reset_parameter(1, "a", 400).unwrap();
    assert_eq!(
        scheduled_one,
        ParameterEditOutcome::Scheduled {
            generation: windows.get(1).unwrap().generation
        }
    );
    assert!(windows.get(1).unwrap().generation > generation);
    assert_eq!(windows.get(1).unwrap().spec.parameters[0].value, 1.0);
}

#[test]
fn update_spec_parameter_values_directly_for_reset_tests() {
    let mut windows = open_one(1, "plot(a*x + b, x=-1..1)", basic_data());
    assert_eq!(
        windows.get(1).unwrap().spec.parameter_names(),
        vec!["a", "b"]
    );
    windows.get_mut(1).unwrap().spec.parameters[1].value = 2.0;
    let outcome = windows.reset_parameter(1, "b", 0).unwrap();
    assert!(matches!(outcome, ParameterEditOutcome::Scheduled { .. }));
    assert_eq!(windows.get(1).unwrap().spec.parameters[1].value, 1.0);
}

#[test]
fn series_visibility_toggles_without_resampling_and_survives_success() {
    let two_series = data(
        Some([-1.0, 1.0]),
        vec![
            series("a*x", &[(-1.0, -1.0), (1.0, 1.0)]),
            series("x^2", &[(-1.0, 1.0), (1.0, 1.0)]),
        ],
    );
    let mut windows = open_one(1, "plot([a*x, x^2], x=-1..1)", two_series);
    assert_eq!(windows.get(1).unwrap().series_visibility, vec![true, true]);
    let generation = windows.get(1).unwrap().generation;

    assert!(windows.toggle_series_visible(1, 0).unwrap());
    let window = windows.get(1).unwrap();
    assert_eq!(window.series_visibility, vec![false, true]);
    assert!(!window.is_series_visible(0));
    assert!(window.is_series_visible(1));
    assert_eq!(window.generation, generation);
    assert!(!window.is_pending());
    assert_eq!(window.debounce_deadline_ms, None);
    assert!(windows.begin_resample(1, 10_000).is_none());

    assert!(!windows.toggle_series_visible(1, 5).unwrap());
    assert!(!windows.set_series_visible(1, 5, false).unwrap());
    assert!(!windows.set_series_visible(1, 0, false).unwrap());
    assert!(windows.set_series_visible(1, 1, false).unwrap());
    assert_eq!(
        windows.get(1).unwrap().series_visibility,
        vec![false, false]
    );
    assert!(windows.toggle_series_visible(1, 1).unwrap());
    assert_eq!(windows.get(1).unwrap().series_visibility, vec![false, true]);

    windows.set_parameter_value(1, "a", 2.0, 0).unwrap();
    let request = windows.begin_resample(1, RESAMPLE_DEBOUNCE_MS).unwrap();
    let updated = data(
        Some([-1.0, 1.0]),
        vec![
            series("a*x", &[(-1.0, -2.0), (1.0, 2.0)]),
            series("x^2", &[(-1.0, 1.0), (1.0, 1.0)]),
        ],
    );
    assert_eq!(
        windows.apply_resample_success(1, request.generation, updated),
        ResampleApplyOutcome::Applied
    );
    assert_eq!(windows.get(1).unwrap().series_visibility, vec![false, true]);

    let three = data(
        Some([-1.0, 1.0]),
        vec![
            series("a*x", &[(-1.0, -2.0), (1.0, 2.0)]),
            series("x^2", &[(-1.0, 1.0), (1.0, 1.0)]),
            series("x^3", &[(-1.0, -1.0), (1.0, 1.0)]),
        ],
    );
    windows.set_parameter_value(1, "a", 3.0, 500).unwrap();
    let request = windows
        .begin_resample(1, 500 + RESAMPLE_DEBOUNCE_MS)
        .unwrap();
    assert_eq!(
        windows.apply_resample_success(1, request.generation, three),
        ResampleApplyOutcome::Applied
    );
    assert_eq!(
        windows.get(1).unwrap().series_visibility,
        vec![false, true, true]
    );
    assert_eq!(
        windows.set_series_visible(99, 0, true),
        Err(PlotWindowError::UnknownEntry(99))
    );
}

#[test]
fn view_controls_and_data_bounds_update_respect_auto_fit() {
    let mut windows = open_one(
        1,
        "plot(a*x, x=-1..1)",
        data(None, vec![series("a*x", &[(0.0, 0.0), (2.0, 4.0)])]),
    );
    let initial = windows.get(1).unwrap().view;
    assert!(initial.auto_fit);
    assert_eq!(
        initial.bounds,
        Some(PlotBounds {
            x_min: 0.0,
            x_max: 2.0,
            y_min: 0.0,
            y_max: 4.0
        })
    );

    let custom = PlotBounds::new(-10.0, 10.0, -5.0, 5.0).unwrap();
    windows.set_view_bounds(1, custom).unwrap();
    let view = windows.get(1).unwrap().view;
    assert_eq!(view.bounds, Some(custom));
    assert!(!view.auto_fit);

    let invalid = PlotBounds {
        x_min: 1.0,
        x_max: -1.0,
        y_min: 0.0,
        y_max: 1.0,
    };
    assert_eq!(
        windows.set_view_bounds(1, invalid),
        Err(PlotWindowError::InvalidViewBounds)
    );
    let nan_bounds = PlotBounds {
        x_min: f64::NAN,
        x_max: 1.0,
        y_min: 0.0,
        y_max: 1.0,
    };
    assert_eq!(
        windows.set_view_bounds(1, nan_bounds),
        Err(PlotWindowError::InvalidViewBounds)
    );

    windows.set_equal_aspect(1, true).unwrap();
    windows.set_grid(1, false).unwrap();
    assert!(windows.get(1).unwrap().view.equal_aspect);
    assert!(!windows.get(1).unwrap().view.grid);

    windows.set_parameter_value(1, "a", 2.0, 0).unwrap();
    let request = windows.begin_resample(1, RESAMPLE_DEBOUNCE_MS).unwrap();
    let updated = data(
        Some([-3.0, 3.0]),
        vec![series("a*x", &[(-3.0, -6.0), (3.0, 6.0)])],
    );
    assert_eq!(
        windows.apply_resample_success(1, request.generation, updated),
        ResampleApplyOutcome::Applied
    );
    let view = windows.get(1).unwrap().view;
    assert_eq!(view.bounds, Some(custom));
    assert!(!view.auto_fit);

    windows.set_auto_fit(1, true).unwrap();
    let view = windows.get(1).unwrap().view;
    assert_eq!(
        view.bounds,
        Some(PlotBounds {
            x_min: -3.0,
            x_max: 3.0,
            y_min: -6.0,
            y_max: 6.0
        })
    );
    windows.set_auto_fit(1, false).unwrap();
    windows
        .set_view_bounds(1, PlotBounds::new(-1.0, 1.0, -1.0, 1.0).unwrap())
        .unwrap();
    windows.reset_view(1).unwrap();
    let view = windows.get(1).unwrap().view;
    assert!(view.auto_fit);
    assert_eq!(
        view.bounds,
        Some(PlotBounds {
            x_min: -3.0,
            x_max: 3.0,
            y_min: -6.0,
            y_max: 6.0
        })
    );

    assert_eq!(
        windows.set_grid(99, true),
        Err(PlotWindowError::UnknownEntry(99))
    );
}

#[test]
fn bounds_use_explicit_x_range_and_pad_degenerate_spans() {
    let windows = open_one(
        1,
        "plot(a, x=-2..2)",
        data(
            Some([-5.0, 5.0]),
            vec![series("a", &[(0.0, 3.0), (1.0, 3.0)])],
        ),
    );
    let bounds = windows.get(1).unwrap().view.bounds.unwrap();
    assert_eq!(bounds.x_min, -5.0);
    assert_eq!(bounds.x_max, 5.0);
    assert_eq!(bounds.y_min, 2.0);
    assert_eq!(bounds.y_max, 4.0);
    assert!(bounds.is_valid());

    let flat = PlotBounds::from_data(&data(None, vec![series("a", &[(0.0, 0.0)])])).unwrap();
    assert_eq!(flat.x_min, -1.0);
    assert_eq!(flat.x_max, 1.0);
    assert_eq!(flat.y_min, -1.0);
    assert_eq!(flat.y_max, 1.0);

    assert!(PlotBounds::from_data(&data(None, vec![])).is_none());
}

#[test]
fn debounce_coalesces_latest_params_and_allows_one_in_flight_request() {
    let mut windows = open_one(1, "plot(a*x + b, x=-1..1)", basic_data());
    windows.set_parameter_value(1, "a", 2.0, 1000).unwrap();
    assert_eq!(windows.next_debounce_deadline_ms(), Some(1180));
    assert!(windows.begin_resample(1, 1000).is_none());
    assert!(windows.begin_resample(1, 1179).is_none());

    windows.set_parameter_value(1, "a", 3.0, 1100).unwrap();
    windows.set_parameter_value(1, "b", 4.0, 1150).unwrap();
    assert_eq!(windows.next_debounce_deadline_ms(), Some(1330));
    let latest_generation = windows.get(1).unwrap().generation;
    assert!(windows.begin_resample(1, 1329).is_none());

    let first = windows.begin_resample(1, 1330).unwrap();
    assert_eq!(first.entry_id, 1);
    assert_eq!(first.generation, latest_generation);
    assert_eq!(first.params.get("a"), Some(&3.0));
    assert_eq!(first.params.get("b"), Some(&4.0));
    let window = windows.get(1).unwrap();
    assert_eq!(window.in_flight_generation(), Some(latest_generation));
    assert_eq!(window.debounce_deadline_ms, None);
    assert!(window.is_pending());
    assert!(!window.has_scheduled_resample());
    assert_eq!(window.last_sampling_params.get("a"), Some(&3.0));
    assert_eq!(window.last_sampling_params.get("b"), Some(&4.0));
    assert!(windows.begin_resample(1, 10_000).is_none());

    windows.set_parameter_value(1, "a", 9.0, 1400).unwrap();
    let queued_generation = windows.get(1).unwrap().generation;
    assert_ne!(queued_generation, latest_generation);
    assert!(windows.begin_resample(1, 5000).is_none());
    assert_eq!(windows.next_debounce_deadline_ms(), Some(1580));

    assert_eq!(
        windows.apply_resample_success(1, latest_generation, basic_data()),
        ResampleApplyOutcome::Stale
    );
    let window = windows.get(1).unwrap();
    assert_eq!(window.in_flight_generation(), None);
    assert!(window.has_scheduled_resample());
    assert_eq!(window.spec.parameters[0].value, 9.0);
    assert_eq!(window.spec.parameters[1].value, 4.0);

    assert!(windows.begin_resample(1, 1579).is_none());
    let second = windows.begin_resample(1, 1580).unwrap();
    assert_eq!(second.generation, queued_generation);
    assert_eq!(second.params.get("a"), Some(&9.0));
    assert_eq!(second.params.get("b"), Some(&4.0));
    assert_eq!(
        windows.apply_resample_success(1, queued_generation, basic_data()),
        ResampleApplyOutcome::Applied
    );
    assert!(!windows.get(1).unwrap().is_pending());
    assert!(windows.begin_resample(1, 9000).is_none());
}

#[test]
fn cancel_pending_resamples_hides_stale_curve_and_preserves_idle_windows() {
    let mut windows = open_one(1, "plot(a*x + b, x=-1..1)", basic_data());
    windows
        .open(PlotOpenRequest::new(
            2,
            spec("plot(a*x + b, x=-1..1)"),
            Some(basic_data()),
        ))
        .unwrap();
    let idle_before = windows.get(2).unwrap().clone();
    windows.set_parameter_value(1, "a", 2.0, 0).unwrap();
    let generation = windows
        .begin_resample(1, RESAMPLE_DEBOUNCE_MS)
        .unwrap()
        .generation;
    windows.set_parameter_value(1, "a", 3.0, 200).unwrap();
    assert!(windows.get(1).unwrap().is_pending());
    assert_eq!(
        windows.next_debounce_deadline_ms(),
        Some(200 + RESAMPLE_DEBOUNCE_MS)
    );
    assert!(windows.get(1).unwrap().last_valid_data.is_some());

    windows.cancel_pending_resamples();
    let window = windows.get(1).unwrap();
    assert!(!window.is_pending());
    assert_eq!(window.in_flight_generation(), None);
    assert!(!window.has_scheduled_resample());
    assert_eq!(window.debounce_deadline_ms, None);
    assert_eq!(
        window.last_valid_data, None,
        "cancelled parameter changes must not leave the old curve visible"
    );
    assert_eq!(window.backend_error.as_deref(), Some(CANCELLED_ERROR));
    assert_eq!(window.spec.parameters[0].value, 3.0);
    assert_eq!(window.parameter_text("a"), Some("3"));
    assert!(window.summary().contains("a = 3"));
    assert_eq!(windows.get(2).unwrap(), &idle_before);
    assert_eq!(windows.next_debounce_deadline_ms(), None);
    assert_eq!(
        windows.apply_resample_success(1, generation, basic_data()),
        ResampleApplyOutcome::Ignored
    );

    // A fresh edit after cancellation schedules normally again.
    windows.set_parameter_value(1, "a", 4.0, 500).unwrap();
    assert!(windows.get(1).unwrap().is_pending());
    let next = windows
        .begin_resample(1, 500 + RESAMPLE_DEBOUNCE_MS)
        .unwrap();
    assert_eq!(next.params.get("a"), Some(&4.0));
}

#[test]
fn cancel_pending_resamples_clears_in_flight_changed_curve_geometry() {
    let mut windows = open_one(1, "plot(a*x, x=-1..1)", basic_data());
    windows.set_parameter_value(1, "a", 2.0, 0).unwrap();
    let request = windows.begin_resample(1, RESAMPLE_DEBOUNCE_MS).unwrap();
    assert_eq!(request.params.get("a"), Some(&2.0));
    assert!(windows.get(1).unwrap().last_valid_data.is_some());

    windows.cancel_pending_resamples();
    let window = windows.get(1).unwrap();
    assert!(!window.is_pending());
    assert_eq!(window.spec.parameters[0].value, 2.0);
    assert_eq!(
        window.last_valid_data, None,
        "in-flight params must not leave the previous curve visible after cancel"
    );
    assert_eq!(window.backend_error.as_deref(), Some(CANCELLED_ERROR));
}

#[test]
fn collect_due_resamples_is_sorted_and_retry_schedules_fresh_generation() {
    let mut windows = open_one(2, "plot(a*x, x=-1..1)", basic_data());
    windows
        .open(PlotOpenRequest::new(
            1,
            spec("plot(a*x, x=-1..1)"),
            Some(basic_data()),
        ))
        .unwrap();
    windows.set_parameter_value(2, "a", 2.0, 0).unwrap();
    assert!(windows.collect_due_resamples(100).is_empty());
    windows.set_parameter_value(1, "a", 3.0, 10).unwrap();
    let first_due = windows.collect_due_resamples(RESAMPLE_DEBOUNCE_MS);
    assert_eq!(first_due.len(), 1);
    assert_eq!(first_due[0].entry_id, 2);
    assert_eq!(first_due[0].params.get("a"), Some(&2.0));
    let due = windows.collect_due_resamples(10 + RESAMPLE_DEBOUNCE_MS);
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].entry_id, 1);
    assert_eq!(due[0].params.get("a"), Some(&3.0));
    assert!(windows.next_debounce_deadline_ms().is_none());
    assert!(windows.collect_due_resamples(10_000).is_empty());
    for request in first_due.into_iter().chain(due) {
        assert_eq!(
            windows.apply_resample_success(request.entry_id, request.generation, basic_data()),
            ResampleApplyOutcome::Applied
        );
    }

    let generation = windows.get(1).unwrap().generation;
    let retried = windows.retry_resample(1, 10_020).unwrap();
    assert!(retried > generation);
    assert_eq!(
        windows.next_debounce_deadline_ms(),
        Some(10_020 + RESAMPLE_DEBOUNCE_MS)
    );
    let request = windows
        .begin_resample(1, 10_020 + RESAMPLE_DEBOUNCE_MS)
        .unwrap();
    assert_eq!(request.generation, retried);
    assert_eq!(
        windows.retry_resample(99, 0),
        Err(PlotWindowError::UnknownEntry(99))
    );
}

#[test]
fn stale_duplicate_and_unknown_responses_are_discarded() {
    let mut windows = open_one(1, "plot(a*x, x=-1..1)", basic_data());
    let original_data = windows.get(1).unwrap().last_valid_data.clone();
    windows.set_parameter_value(1, "a", 2.0, 0).unwrap();
    let generation = windows.get(1).unwrap().generation;
    let request = windows.begin_resample(1, RESAMPLE_DEBOUNCE_MS).unwrap();
    assert_eq!(
        windows.apply_resample_success(1, generation + 100, basic_data()),
        ResampleApplyOutcome::Ignored
    );
    assert_eq!(
        windows.apply_resample_error(1, generation + 100, "wrong"),
        ResampleApplyOutcome::Ignored
    );
    assert_eq!(
        windows.apply_resample_success(99, request.generation, basic_data()),
        ResampleApplyOutcome::Ignored
    );
    assert_eq!(
        windows.apply_resample_error(99, request.generation, "wrong"),
        ResampleApplyOutcome::Ignored
    );
    assert_eq!(windows.get(1).unwrap().last_valid_data, original_data);

    windows.set_parameter_value(1, "a", 5.0, 200).unwrap();
    let newest = windows.get(1).unwrap().generation;
    assert_eq!(
        windows.apply_resample_error(1, request.generation, "stale failure"),
        ResampleApplyOutcome::Stale
    );
    let window = windows.get(1).unwrap();
    assert_eq!(window.last_valid_data, original_data);
    assert_eq!(window.backend_error, None);
    assert!(window.has_scheduled_resample());

    let second = windows.begin_resample(1, 500).unwrap();
    assert_eq!(second.generation, newest);
    let updated = data(
        Some([-1.0, 1.0]),
        vec![series("a*x", &[(-1.0, -5.0), (1.0, 5.0)])],
    );
    assert_eq!(
        windows.apply_resample_success(1, newest, updated.clone()),
        ResampleApplyOutcome::Applied
    );
    assert_eq!(
        windows.apply_resample_success(1, newest, original_data.unwrap()),
        ResampleApplyOutcome::Ignored
    );
    assert_eq!(windows.get(1).unwrap().last_valid_data, Some(updated));
}

#[test]
fn backend_error_clears_visible_geometry_and_success_restores_it() {
    let fallback = PngFallbackStatus::unavailable("legacy PNG missing");
    let mut windows = PlotWindows::new();
    windows
        .open(
            PlotOpenRequest::new(1, spec("plot(a*x, x=-1..1)"), Some(basic_data()))
                .with_png_fallback(fallback.clone()),
        )
        .unwrap();
    windows.set_parameter_value(1, "a", 2.0, 0).unwrap();
    windows.set_equal_aspect(1, true).unwrap();
    let request = windows.begin_resample(1, RESAMPLE_DEBOUNCE_MS).unwrap();
    let view_before = windows.get(1).unwrap().view;

    assert_eq!(
        windows.apply_resample_error(1, request.generation, "division by zero"),
        ResampleApplyOutcome::Failed
    );
    let window = windows.get(1).unwrap();
    assert_eq!(window.last_valid_data, None);
    assert_eq!(window.backend_error.as_deref(), Some("division by zero"));
    assert_eq!(window.spec.parameters[0].value, 2.0);
    assert_eq!(window.parameter_text("a"), Some("2"));
    assert_eq!(window.last_sampling_params.get("a"), Some(&2.0));
    assert_eq!(window.in_flight_generation(), None);
    assert!(!window.is_pending());
    assert_eq!(window.view, view_before);
    assert_eq!(window.png_fallback, Some(fallback));
    assert!(!window.has_scheduled_resample());

    let retried = windows.retry_resample(1, 400).unwrap();
    let retry_request = windows
        .begin_resample(1, 400 + RESAMPLE_DEBOUNCE_MS)
        .unwrap();
    assert_eq!(retry_request.generation, retried);
    assert_eq!(
        windows.apply_resample_error(1, retried, "   "),
        ResampleApplyOutcome::Failed
    );
    assert_eq!(
        windows.get(1).unwrap().backend_error.as_deref(),
        Some(EMPTY_ERROR_MESSAGE)
    );

    let retried = windows.retry_resample(1, 800).unwrap();
    let request = windows
        .begin_resample(1, 800 + RESAMPLE_DEBOUNCE_MS)
        .unwrap();
    assert_eq!(request.generation, retried);
    assert_eq!(
        windows.apply_resample_success(1, retried, data(None, vec![series("a*x", &[(0.0, 0.0)])]),),
        ResampleApplyOutcome::Applied
    );
    let window = windows.get(1).unwrap();
    assert_eq!(window.backend_error, None);
    assert!(window.last_valid_data.is_some());
    assert_eq!(
        window.view.bounds,
        Some(PlotBounds {
            x_min: -1.0,
            x_max: 1.0,
            y_min: -1.0,
            y_max: 1.0
        })
    );
    assert_eq!(window.spec.parameters[0].value, 2.0);
    assert_eq!(window.series_visibility, vec![true]);

    let retried = windows.retry_resample(1, 1200).unwrap();
    let _ = windows
        .begin_resample(1, 1200 + RESAMPLE_DEBOUNCE_MS)
        .unwrap();
    assert_eq!(
        windows.apply_resample_success(1, retried, data(None, vec![])),
        ResampleApplyOutcome::Failed
    );
    let window = windows.get(1).unwrap();
    assert_eq!(window.last_valid_data, None);
    assert_eq!(window.backend_error.as_deref(), Some(NO_USABLE_DATA_ERROR));
}

#[test]
fn cache_path_and_roundtrip_overwrite_delete() {
    let dir = TestDir::new("roundtrip");
    let path = plot_cache_path_in(dir.path(), 42);
    assert_eq!(path, dir.path().join("plot_data").join("42.json"));
    assert_eq!(load_plot_cache(dir.path(), 42), None);

    let original = data(
        Some([-2.0, 2.0]),
        vec![
            series("a*x", &[(-2.0, -4.0), (0.0, 0.0), (2.0, 4.0)]),
            series("x^2", &[(-2.0, 4.0), (2.0, 4.0)]),
        ],
    );
    save_plot_cache(dir.path(), 42, &original).unwrap();
    let raw: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(raw["version"], PLOT_CACHE_SCHEMA_VERSION);
    assert_eq!(raw["entry_id"], 42);
    assert_eq!(load_plot_cache(dir.path(), 42), Some(original.clone()));
    assert_eq!(load_plot_cache(dir.path(), 43), None);

    let updated = data(None, vec![series("x", &[(0.0, 0.0), (1.0, 1.0)])]);
    save_plot_cache(dir.path(), 42, &updated).unwrap();
    assert_eq!(load_plot_cache(dir.path(), 42), Some(updated.clone()));
    let mut names: Vec<String> = fs::read_dir(plot_cache_dir(dir.path()))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, vec!["42.json".to_string()]);

    delete_plot_cache(dir.path(), 42).unwrap();
    assert_eq!(load_plot_cache(dir.path(), 42), None);
    delete_plot_cache(dir.path(), 42).unwrap();
    delete_plot_cache(dir.path(), 42).unwrap();
}

#[test]
fn cache_rejects_corrupt_wrong_shape_version_entry_and_oversize_files() {
    let dir = TestDir::new("corrupt");
    let cache_dir = plot_cache_dir(dir.path());
    fs::create_dir_all(&cache_dir).unwrap();
    let path = plot_cache_path_in(dir.path(), 7);

    fs::write(&path, b"not valid json").unwrap();
    assert_eq!(load_plot_cache(dir.path(), 7), None);

    fs::write(&path, b"{}").unwrap();
    assert_eq!(load_plot_cache(dir.path(), 7), None);

    let record = serde_json::json!({
        "version": PLOT_CACHE_SCHEMA_VERSION,
        "entry_id": 8,
        "data": {
            "var": "x",
            "series": [{"label": "x", "points": [{"x": 0.0, "y": 0.0}]}]
        }
    });
    fs::write(&path, serde_json::to_vec(&record).unwrap()).unwrap();
    assert_eq!(load_plot_cache(dir.path(), 7), None);

    let wrong_version = serde_json::json!({
        "version": PLOT_CACHE_SCHEMA_VERSION + 1,
        "entry_id": 7,
        "data": {
            "var": "x",
            "series": [{"label": "x", "points": [{"x": 0.0, "y": 0.0}]}]
        }
    });
    fs::write(&path, serde_json::to_vec(&wrong_version).unwrap()).unwrap();
    assert_eq!(load_plot_cache(dir.path(), 7), None);

    let unusable_data = serde_json::json!({
        "version": PLOT_CACHE_SCHEMA_VERSION,
        "entry_id": 7,
        "data": { "var": "x", "series": [] }
    });
    fs::write(&path, serde_json::to_vec(&unusable_data).unwrap()).unwrap();
    assert_eq!(load_plot_cache(dir.path(), 7), None);

    let file = fs::File::create(&path).unwrap();
    file.set_len(MAX_PLOT_CACHE_BYTES + 1).unwrap();
    drop(file);
    assert_eq!(load_plot_cache(dir.path(), 7), None);

    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    assert_eq!(load_plot_cache(dir.path(), 7), None);
    fs::remove_dir(&path).unwrap();

    assert_eq!(
        save_plot_cache(dir.path(), 7, &data(None, vec![]))
            .unwrap_err()
            .kind(),
        io::ErrorKind::InvalidInput
    );
}
