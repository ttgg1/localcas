use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::app::plot_window::render_plot_windows_test_frame;
use crate::app::scheme::{all_schemes, apply_visuals, plot_style, scheme_by_id};
use crate::app::state::{HistoryEntry, LayoutMode, Outcome, Session};
use crate::cas::fake::{FakeBehavior, FakeConfig};
use crate::cas::{
    BackendEvent, BackendHandle, BackendId, BackendRequest, BackendResult, ErrorInfo, EvalKind,
};
use crate::mathlang::CalculationKind;
use crate::plot::{
    load_plot_cache, plot_cache_dir, plot_cache_path_in, save_plot_cache, PlotData, PlotPoint,
    PlotSeries,
};

use super::*;

const STANDARD_SIZE: egui::Vec2 = egui::Vec2::new(1100.0, 760.0);
const NARROW_SIZE: egui::Vec2 = egui::Vec2::new(360.0, 520.0);
const PLOT_SIZE: egui::Vec2 = egui::Vec2::new(900.0, 640.0);

struct TestDir(PathBuf);

impl TestDir {
    fn new(name: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "localcas-plot-integration-{}-{}-{}",
            std::process::id(),
            name,
            nanos
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn raw_input(size: egui::Vec2, events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        events,
        ..Default::default()
    }
}

fn collect_text_shapes(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
    match shape {
        egui::Shape::Text(text) => {
            out.push((text.galley.text().to_string(), text.visual_bounding_rect()));
        }
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_text_shapes(shape, out);
            }
        }
        _ => {}
    }
}

fn rendered_texts(output: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
    let mut texts = Vec::new();
    for clipped in &output.shapes {
        collect_text_shapes(&clipped.shape, &mut texts);
    }
    texts
}

fn click_positions(press: egui::PointerButton, pos: egui::Pos2) -> [Vec<egui::Event>; 4] {
    [
        vec![egui::Event::PointerMoved(pos)],
        vec![egui::Event::PointerButton {
            pos,
            button: press,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        vec![egui::Event::PointerButton {
            pos,
            button: press,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
        vec![],
    ]
}

fn render_layout_output(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    layout: LayoutMode,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    app.settings.layout = layout;
    ctx.run_ui(raw_input(size, events), |ui| {
        egui::CentralPanel::default().show(ui, |ui| match layout {
            LayoutMode::Rail => app.rail_view(ui),
            LayoutMode::Desk => app.desk_view(ui),
        });
    })
}

fn render_layout_texts(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    layout: LayoutMode,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> Vec<(String, egui::Rect)> {
    let output = render_layout_output(ctx, app, layout, size, events);
    let texts = rendered_texts(&output);
    output.drop_without_applying_deltas();
    texts
}

fn click_layout_text(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    layout: LayoutMode,
    size: egui::Vec2,
    label: &str,
) -> Vec<egui::OutputCommand> {
    let texts = render_layout_texts(ctx, app, layout, size, vec![]);
    let pos = texts
        .iter()
        .find(|(text, _)| text == label)
        .map(|(_, rect)| rect.center())
        .unwrap_or_else(|| {
            panic!(
                "missing `{label}`; texts: {:?}",
                texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
            )
        });
    let mut commands = Vec::new();
    for events in click_positions(egui::PointerButton::Primary, pos) {
        let output = render_layout_output(ctx, app, layout, size, events);
        commands.extend(output.platform_output.commands.clone());
        output.drop_without_applying_deltas();
    }
    commands
}

fn click_plot_window_text(
    ctx: &egui::Context,
    windows: &mut crate::plot::PlotWindows,
    scheme: &crate::app::scheme::ColorScheme,
    layout: LayoutMode,
    label: &str,
) -> Vec<egui::OutputCommand> {
    let _ = render_plot_windows_test_frame(ctx, windows, scheme, layout, PLOT_SIZE, vec![]);
    let probe = render_plot_windows_test_frame(ctx, windows, scheme, layout, PLOT_SIZE, vec![]);
    let texts = rendered_texts(&probe);
    probe.drop_without_applying_deltas();
    let pos = texts
        .iter()
        .find(|(text, _)| text == label)
        .map(|(_, rect)| rect.center())
        .unwrap_or_else(|| {
            panic!(
                "missing plot window `{label}`; texts: {:?}",
                texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
            )
        });
    let mut commands = Vec::new();
    for events in click_positions(egui::PointerButton::Primary, pos) {
        let output =
            render_plot_windows_test_frame(ctx, windows, scheme, layout, PLOT_SIZE, events);
        commands.extend(output.platform_output.commands.clone());
        output.drop_without_applying_deltas();
    }
    commands
}

fn data_scaled(scale: f64, label: &str) -> PlotData {
    PlotData::new(
        "x",
        Some([-2.0, 2.0]),
        vec![PlotSeries::new(
            label.to_string(),
            label.to_string(),
            vec![
                PlotPoint {
                    x: -2.0,
                    y: -2.0 * scale,
                },
                PlotPoint { x: 0.0, y: 0.0 },
                PlotPoint {
                    x: 2.0,
                    y: 2.0 * scale,
                },
            ],
        )],
    )
}

fn approx_y(data: &PlotData) -> Vec<f64> {
    data.series
        .first()
        .map(|series| series.points.iter().map(|point| point.y).collect())
        .unwrap_or_default()
}

fn assert_close(actual: &[f64], expected: &[f64]) {
    assert_eq!(actual.len(), expected.len(), "{actual:?} vs {expected:?}");
    for (left, right) in actual.iter().zip(expected.iter()) {
        assert!(
            (left - right).abs() < 1e-9,
            "left {actual:?} vs right {expected:?}"
        );
    }
}

fn ok_plot_result(image_path: Option<String>, plot_data: Option<PlotData>) -> BackendResult {
    BackendResult {
        ok: true,
        latex: None,
        text: Some("plot".to_string()),
        stdout: String::new(),
        stderr: String::new(),
        image_path,
        plot_data,
        inspect_data: None,
        error: None,
    }
}

fn plot_entry(id: u64, input: &str, image_path: &Path) -> HistoryEntry {
    HistoryEntry {
        id,
        backend: BackendId::Sage,
        input: input.to_string(),
        latex: None,
        sage_display: input.to_string(),
        kind: CalculationKind::Plot,
        outcome: Outcome::Plot {
            image_path: image_path.to_path_buf(),
            background: [12, 13, 14],
        },
        created_at_secs: id,
    }
}

fn test_app_with_paths(ctx: &egui::Context, dir: &TestDir, name: &str) -> LocalCasApp {
    let mut app = LocalCasApp::test_app(ctx);
    let root = dir.path().join(name);
    app.config_dir = root.join("config");
    app.plot_dir = root.join("plots");
    std::fs::create_dir_all(&app.plot_dir).unwrap();
    app.help_open = false;
    app
}

fn write_png(path: &Path, contents: &[u8]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, contents).unwrap();
}

#[test]
fn pending_error_cancelled_and_legacy_entries_never_open_interactive_plot() {
    let ctx = egui::Context::default();
    for (layout, size) in [
        (LayoutMode::Rail, STANDARD_SIZE),
        (LayoutMode::Desk, STANDARD_SIZE),
        (LayoutMode::Desk, NARROW_SIZE),
    ] {
        for outcome in [
            Outcome::Pending,
            Outcome::Cancelled,
            Outcome::Error {
                message: "plot failed".to_string(),
            },
        ] {
            let mut app = LocalCasApp::test_app(&ctx);
            app.help_open = false;
            let mut entry = plot_entry(1, "plot(sin(x), x=-2..2)", Path::new("none.png"));
            entry.outcome = outcome.clone();
            app.session = Session::new(vec![entry]);
            app.session.select(Some(1));
            let texts = render_layout_texts(&ctx, &mut app, layout, size, vec![]);
            assert!(
                !texts
                    .iter()
                    .any(|(text, _)| text == "Open interactive plot"),
                "{layout:?} {size:?} {outcome:?}: open action must stay hidden; texts: {:?}",
                texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
            );
            assert!(app.plot_windows.is_empty());
        }

        let dir = TestDir::new("legacy-card");
        let mut app = test_app_with_paths(&ctx, &dir, "legacy");
        let image_path = app.plot_dir.join("legacy.png");
        write_png(&image_path, b"legacy");
        let entry = plot_entry(7, "plot(sin(x), x=-2..2)", &image_path);
        app.session = Session::new(vec![entry.clone()]);
        app.session.select(Some(7));
        app.input = "keep draft".to_string();
        let availability = app.plot_open_availability_for_id(7);
        assert!(!availability.is_available());
        assert!(
            availability.reason().contains("legacy PNG"),
            "reason: {}",
            availability.reason()
        );
        assert_eq!(app.bridge.submitted_count(), 0);
        let _ = click_layout_text(&ctx, &mut app, layout, size, "Open interactive plot");
        assert!(!app.plot_windows.has(7));
        assert_eq!(app.bridge.submitted_count(), 0);
        assert_eq!(app.session.entries, vec![entry]);
        assert_eq!(app.session.selected, Some(7));
        assert_eq!(app.input, "keep draft");
    }

    // Corrupt cache is ignored and disables the open action cleanly.
    let dir = TestDir::new("corrupt-card");
    let mut app = test_app_with_paths(&ctx, &dir, "corrupt");
    let image_path = app.plot_dir.join("corrupt.png");
    write_png(&image_path, b"png");
    let entry = plot_entry(8, "plot(sin(x), x=-2..2)", &image_path);
    app.session = Session::new(vec![entry]);
    app.session.select(Some(8));
    std::fs::create_dir_all(plot_cache_dir(&app.config_dir)).unwrap();
    std::fs::write(plot_cache_path_in(&app.config_dir, 8), b"not json").unwrap();
    let availability = app.plot_open_availability_for_id(8);
    assert!(!availability.is_available());
    assert!(
        availability.reason().contains("unreadable"),
        "reason: {}",
        availability.reason()
    );
    let _ = click_layout_text(
        &ctx,
        &mut app,
        LayoutMode::Desk,
        STANDARD_SIZE,
        "Open interactive plot",
    );
    assert!(!app.plot_windows.has(8));
    assert_eq!(app.bridge.submitted_count(), 0);
}

#[test]
fn structured_completion_caches_data_and_result_card_opens_without_eval_mutation() {
    let ctx = egui::Context::default();
    let dir = TestDir::new("structured-open");
    let mut app = test_app_with_paths(&ctx, &dir, "structured");
    let (bridge, event_tx) = crate::cas::BackendHandle::test_channel();
    app.bridge = bridge;

    app.input = "keep editing".to_string();
    app.focus_input = false;
    app.submit_derived_input("plot(sin(x), x=-2..2)".to_string());
    assert_eq!(app.session.entries.len(), 1);
    let entry_id = app.session.entries[0].id;
    let image_path = app.plot_dir.join(format!("{entry_id}.png"));
    write_png(&image_path, b"plot-png");
    event_tx
        .send(BackendEvent::Completed {
            id: entry_id,
            outcome: Ok(ok_plot_result(
                Some(image_path.to_string_lossy().into_owned()),
                Some(data_scaled(1.0, "sin(x)")),
            )),
        })
        .unwrap();
    app.poll_bridge_events();

    let entry = app.session.entries[0].clone();
    assert_eq!(
        entry.outcome,
        Outcome::Plot {
            image_path: image_path.clone(),
            background: plot_style(&app.active_scheme()).background,
        }
    );
    assert!(app.plot_windows.is_empty(), "completion must not auto-open");
    let cached = load_plot_cache(&app.config_dir, entry_id).expect("plot cache written");
    assert_close(&approx_y(&cached), &[-2.0, 0.0, 2.0]);
    assert!(app.plot_data_cache.contains_key(&entry_id));
    assert_eq!(app.bridge.submitted_count(), 1);

    let entries_before = app.session.entries.clone();
    let selected_before = app.session.selected;
    let input_before = app.input.clone();

    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        app.plot_windows.close(entry_id);
        app.cleanup_closed_plot_windows();
        let availability = app.plot_open_availability_for_id(entry_id);
        assert!(availability.is_available(), "{layout:?}");
        let commands = click_layout_text(
            &ctx,
            &mut app,
            layout,
            STANDARD_SIZE,
            "Open interactive plot",
        );
        assert!(commands.is_empty(), "opening must not copy anything");
        assert!(app.plot_windows.has(entry_id));
        let window = app.plot_windows.get(entry_id).expect("window");
        assert!(window.spec.parameters.is_empty());
        assert_eq!(window.spec.var, "x");
        assert_eq!(
            window.last_valid_data.as_ref().map(approx_y),
            Some(vec![-2.0, 0.0, 2.0])
        );
        assert_eq!(
            window.png_fallback.as_ref().and_then(|f| f.path.clone()),
            Some(image_path.clone())
        );
        assert_eq!(app.bridge.submitted_count(), 1, "opening must not evaluate");
        assert!(app.plot_resample_routes.is_empty());
        assert_eq!(app.session.entries, entries_before);
        assert_eq!(app.session.selected, selected_before);
        assert_eq!(app.input, input_before);
    }

    // Opening an already-open window only raises it and preserves window state.
    let window = app.plot_windows.get_mut(entry_id).unwrap();
    let _ = window.take_raise_request();
    app.plot_windows.set_grid(entry_id, false).unwrap();
    let outcome = app.open_plot_entry_window(entry_id).unwrap();
    assert_eq!(outcome, crate::plot::OpenOutcome::Raised);
    assert!(app.plot_windows.take_raise_request(entry_id));
    assert!(!app.plot_windows.get(entry_id).unwrap().view.grid);
    assert_eq!(app.bridge.submitted_count(), 1);
}

#[test]
fn initial_default_params_and_resample_success_update_window_cache_and_preserve_png() {
    let ctx = egui::Context::default();
    let dir = TestDir::new("resample-fake");
    let mut app = test_app_with_paths(&ctx, &dir, "resample");
    let seen: Arc<Mutex<Vec<BackendRequest>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_closure = seen.clone();
    let behavior = FakeBehavior::immediate(move |request| {
        seen_closure.lock().unwrap().push(request.clone());
        if request.kind == EvalKind::Plot {
            let a = request
                .plot_params
                .as_ref()
                .and_then(|params| params.get("a"))
                .copied()
                .unwrap_or(1.0);
            let contents: &[u8] = if (a - 2.0).abs() < 1e-12 {
                b"resample-png"
            } else {
                b"original-png"
            };
            if let Some(path) = &request.plot_path {
                write_png(Path::new(path), contents);
            }
            Ok(ok_plot_result(
                request.plot_path.clone(),
                Some(data_scaled(a, "a*x")),
            ))
        } else {
            Ok(BackendResult {
                ok: true,
                latex: None,
                text: Some("ok".to_string()),
                stdout: String::new(),
                stderr: String::new(),
                image_path: None,
                plot_data: None,
                inspect_data: None,
                error: None,
            })
        }
    });
    let (handle, _control) = BackendHandle::fake(FakeConfig::sage().with_behavior(behavior));
    app.bridge = handle;
    app.plot_clock_ms = Some(0);
    app.input = "keep editor".to_string();

    app.submit_derived_input("plot(a*x, x=-2..2)".to_string());
    app.poll_bridge_events();
    let entry_id = app.session.entries[0].id;
    let entry_before = app.session.entries[0].clone();
    let image_path = match &entry_before.outcome {
        Outcome::Plot { image_path, .. } => image_path.clone(),
        other => panic!("expected plot outcome, got {other:?}"),
    };
    assert_eq!(std::fs::read(&image_path).unwrap(), b"original-png");
    let initial_requests = seen.lock().unwrap().clone();
    assert_eq!(initial_requests.len(), 1);
    assert_eq!(initial_requests[0].kind, EvalKind::Plot);
    assert_eq!(
        initial_requests[0].plot_params,
        Some(BTreeMap::from([("a".to_string(), 1.0)]))
    );
    assert_close(
        &approx_y(&load_plot_cache(&app.config_dir, entry_id).unwrap()),
        &[-2.0, 0.0, 2.0],
    );

    app.apply_result_card_request(super::super::result_card::ResultCardRequest::OpenPlot {
        entry_id,
    });
    assert!(app.plot_windows.has(entry_id));
    assert_eq!(app.bridge.submitted_count(), 1, "open must not evaluate");
    let entries_before = app.session.entries.clone();
    let selected_before = app.session.selected;

    app.plot_windows
        .set_parameter_value(entry_id, "a", 2.0, 0)
        .unwrap();
    let scheme = app.active_scheme();
    render_plot_windows_test_frame(
        &ctx,
        &mut app.plot_windows,
        &scheme,
        LayoutMode::Desk,
        PLOT_SIZE,
        vec![],
    )
    .drop_without_applying_deltas();
    let pending_output = render_plot_windows_test_frame(
        &ctx,
        &mut app.plot_windows,
        &scheme,
        LayoutMode::Desk,
        PLOT_SIZE,
        vec![],
    );
    let pending_texts = rendered_texts(&pending_output);
    pending_output.drop_without_applying_deltas();
    assert!(
        pending_texts
            .iter()
            .any(|(text, _)| text.contains("Pending")),
        "pending resample must render pending state; texts: {:?}",
        pending_texts
            .iter()
            .map(|(text, _)| text)
            .collect::<Vec<_>>()
    );

    app.poll_bridge_events();
    assert_eq!(seen.lock().unwrap().len(), 1, "not due before debounce");
    app.plot_clock_ms = Some(179);
    app.poll_bridge_events();
    assert_eq!(seen.lock().unwrap().len(), 1);
    app.plot_clock_ms = Some(180);
    app.poll_bridge_events();
    assert_eq!(seen.lock().unwrap().len(), 2);
    let resample_request = seen.lock().unwrap()[1].clone();
    let expected_lowered = app
        .lower_input_active("plot(a*x, x=-2..2)")
        .expect("lowered plot");
    assert_eq!(resample_request.kind, EvalKind::Plot);
    assert_eq!(resample_request.code, expected_lowered.code);
    assert_eq!(resample_request.name, None);
    assert_eq!(resample_request.plot_style, None);
    assert_eq!(
        resample_request.plot_params,
        Some(BTreeMap::from([("a".to_string(), 2.0)]))
    );
    assert!(
        resample_request.id >= RESAMPLE_REQUEST_ID_BASE,
        "resample id {} must be synthetic",
        resample_request.id
    );
    assert_ne!(resample_request.id, entry_id);
    let resample_path = resample_request
        .plot_path
        .clone()
        .expect("resample plot path");
    assert_ne!(resample_path, image_path.to_string_lossy());
    assert!(resample_path.contains(".resample-"));

    // A second poll processes the fake immediate completion.
    app.poll_bridge_events();
    assert!(app.plot_resample_routes.is_empty());
    let window = app.plot_windows.get(entry_id).expect("window stays open");
    assert!(!window.is_pending());
    assert_eq!(window.backend_error, None);
    assert_close(
        &window
            .last_valid_data
            .as_ref()
            .map(approx_y)
            .unwrap_or_default(),
        &[-4.0, 0.0, 4.0],
    );
    assert_close(
        &approx_y(&load_plot_cache(&app.config_dir, entry_id).unwrap()),
        &[-4.0, 0.0, 4.0],
    );
    assert_eq!(std::fs::read(&image_path).unwrap(), b"original-png");
    assert!(
        !Path::new(&resample_path).exists(),
        "temp resample PNG cleaned"
    );
    assert_eq!(app.session.entries, entries_before);
    assert_eq!(app.session.selected, selected_before);
    assert_eq!(app.input, "keep editor");
    assert_eq!(app.session.entries.len(), 1);
    assert_eq!(app.session.entries[0], entry_before);
}

#[test]
fn debounce_coalesce_stale_error_and_close_cleanup_route_resamples() {
    let ctx = egui::Context::default();
    let dir = TestDir::new("resample-routing");
    let mut app = test_app_with_paths(&ctx, &dir, "routing");
    let (bridge, event_tx) = crate::cas::BackendHandle::test_channel();
    app.bridge = bridge;
    let image_path = app.plot_dir.join("1.png");
    write_png(&image_path, b"original-png");
    let entry = plot_entry(1, "plot(a*x, x=-2..2)", &image_path);
    save_plot_cache(&app.config_dir, 1, &data_scaled(1.0, "a*x")).unwrap();
    app.session = Session::new(vec![entry.clone()]);
    app.session.select(Some(1));
    app.input = "keep editing".to_string();
    app.plot_clock_ms = Some(0);
    app.apply_result_card_request(super::super::result_card::ResultCardRequest::OpenPlot {
        entry_id: 1,
    });
    assert!(app.plot_windows.has(1));
    assert_eq!(app.bridge.submitted_count(), 0);
    let entries_before = app.session.entries.clone();

    // Edits debounce and coalesce to the latest value before any request.
    app.plot_windows
        .set_parameter_value(1, "a", 2.0, 0)
        .unwrap();
    app.poll_bridge_events();
    assert_eq!(app.bridge.submitted_count(), 0);
    app.plot_clock_ms = Some(100);
    app.plot_windows
        .set_parameter_value(1, "a", 3.0, 100)
        .unwrap();
    app.plot_clock_ms = Some(279);
    app.poll_bridge_events();
    assert_eq!(app.bridge.submitted_count(), 0);
    app.plot_clock_ms = Some(280);
    app.poll_bridge_events();
    assert_eq!(app.bridge.submitted_count(), 1);
    assert_eq!(app.plot_resample_routes.len(), 1);
    let first_route = app.plot_resample_routes.values().next().unwrap().clone();
    assert!(first_route.request_id >= RESAMPLE_REQUEST_ID_BASE);
    assert_eq!(first_route.entry_id, 1);
    {
        let window = app.plot_windows.get(1).unwrap();
        assert_eq!(window.last_sampling_params.get("a"), Some(&3.0));
        assert!(window.is_pending());
        assert_close(
            &window
                .last_valid_data
                .as_ref()
                .map(approx_y)
                .unwrap_or_default(),
            &[-2.0, 0.0, 2.0],
        );
    }
    assert_eq!(app.session.entries, entries_before);
    assert_eq!(app.session.selected, Some(1));
    assert_eq!(app.input, "keep editing");

    // A newer edit while in flight waits; the old response is stale and
    // discarded, then the latest value is submitted.
    app.plot_clock_ms = Some(300);
    app.plot_windows
        .set_parameter_value(1, "a", 4.0, 300)
        .unwrap();
    app.plot_clock_ms = Some(500);
    app.poll_bridge_events();
    assert_eq!(
        app.bridge.submitted_count(),
        1,
        "one in-flight resample max"
    );
    event_tx
        .send(BackendEvent::Completed {
            id: first_route.request_id,
            outcome: Ok(ok_plot_result(None, Some(data_scaled(3.0, "a*x")))),
        })
        .unwrap();
    app.poll_bridge_events();
    assert_eq!(app.bridge.submitted_count(), 2);
    assert_eq!(app.plot_resample_routes.len(), 1);
    let second_route = app.plot_resample_routes.values().next().unwrap().clone();
    assert_ne!(second_route.request_id, first_route.request_id);
    {
        let window = app.plot_windows.get(1).unwrap();
        assert_eq!(window.last_sampling_params.get("a"), Some(&4.0));
        assert!(window.is_pending());
        assert_close(
            &window
                .last_valid_data
                .as_ref()
                .map(approx_y)
                .unwrap_or_default(),
            &[-2.0, 0.0, 2.0],
        );
    }
    assert_close(
        &approx_y(&load_plot_cache(&app.config_dir, 1).unwrap()),
        &[-2.0, 0.0, 2.0],
    );

    event_tx
        .send(BackendEvent::Completed {
            id: second_route.request_id,
            outcome: Ok(ok_plot_result(None, Some(data_scaled(4.0, "a*x")))),
        })
        .unwrap();
    app.poll_bridge_events();
    assert!(app.plot_resample_routes.is_empty());
    {
        let window = app.plot_windows.get(1).unwrap();
        assert!(!window.is_pending());
        assert_eq!(window.backend_error, None);
        assert_close(
            &window
                .last_valid_data
                .as_ref()
                .map(approx_y)
                .unwrap_or_default(),
            &[-8.0, 0.0, 8.0],
        );
    }
    assert_close(
        &approx_y(&load_plot_cache(&app.config_dir, 1).unwrap()),
        &[-8.0, 0.0, 8.0],
    );

    // Backend error clears geometry, keeps parameters/window open, shows error.
    app.plot_clock_ms = Some(600);
    app.plot_windows
        .set_parameter_value(1, "a", 5.0, 600)
        .unwrap();
    app.plot_clock_ms = Some(780);
    app.poll_bridge_events();
    assert_eq!(app.bridge.submitted_count(), 3);
    let error_route = app.plot_resample_routes.values().next().unwrap().clone();
    event_tx
        .send(BackendEvent::Completed {
            id: error_route.request_id,
            outcome: Ok(BackendResult {
                ok: false,
                latex: None,
                text: None,
                stdout: String::new(),
                stderr: String::new(),
                image_path: None,
                plot_data: None,
                inspect_data: None,
                error: Some(ErrorInfo {
                    kind: "ValueError".to_string(),
                    message: "parameter a must be positive".to_string(),
                }),
            }),
        })
        .unwrap();
    app.poll_bridge_events();
    assert!(app.plot_resample_routes.is_empty());
    {
        let window = app.plot_windows.get(1).unwrap();
        assert_eq!(
            window.backend_error.as_deref(),
            Some("parameter a must be positive")
        );
        assert!(window.last_valid_data.is_none(), "error hides stale curve");
        assert!(!window.is_pending());
        assert_eq!(window.spec.parameters[0].value, 5.0);
    }
    assert_close(
        &approx_y(&load_plot_cache(&app.config_dir, 1).unwrap()),
        &[-8.0, 0.0, 8.0],
    );
    let scheme = app.active_scheme();
    render_plot_windows_test_frame(
        &ctx,
        &mut app.plot_windows,
        &scheme,
        LayoutMode::Desk,
        PLOT_SIZE,
        vec![],
    )
    .drop_without_applying_deltas();
    let error_output = render_plot_windows_test_frame(
        &ctx,
        &mut app.plot_windows,
        &scheme,
        LayoutMode::Desk,
        PLOT_SIZE,
        vec![],
    );
    let error_texts = rendered_texts(&error_output);
    error_output.drop_without_applying_deltas();
    assert!(
        error_texts
            .iter()
            .any(|(text, _)| text.contains("Plot error: parameter a must be positive")),
        "error text missing; texts: {:?}",
        error_texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
    );

    // Closing cleans up pending in-flight resampling and ignores late results.
    app.plot_clock_ms = Some(900);
    app.plot_windows
        .set_parameter_value(1, "a", 6.0, 900)
        .unwrap();
    app.plot_clock_ms = Some(1080);
    app.poll_bridge_events();
    assert_eq!(app.bridge.submitted_count(), 4);
    let close_route = app.plot_resample_routes.values().next().unwrap().clone();
    write_png(&close_route.image_path, b"pending-resample");
    assert!(close_route.image_path.exists());
    app.plot_windows.close(1);
    app.cleanup_closed_plot_windows();
    assert!(app.plot_resample_routes.is_empty());
    assert!(!close_route.image_path.exists());
    assert!(!app.plot_windows.has(1));
    event_tx
        .send(BackendEvent::Completed {
            id: close_route.request_id,
            outcome: Ok(ok_plot_result(None, Some(data_scaled(6.0, "a*x")))),
        })
        .unwrap();
    app.poll_bridge_events();
    assert_close(
        &approx_y(&load_plot_cache(&app.config_dir, 1).unwrap()),
        &[-8.0, 0.0, 8.0],
    );
    assert_eq!(app.session.entries, entries_before);
    assert_eq!(app.session.selected, Some(1));
    assert_eq!(app.input, "keep editing");
    assert_eq!(app.bridge.submitted_count(), 4);
}

#[test]
fn session_assignments_are_excluded_and_resampling_never_adds_history_entries() {
    let ctx = egui::Context::default();
    let dir = TestDir::new("session-isolation");
    let mut app = test_app_with_paths(&ctx, &dir, "session");
    let seen: Arc<Mutex<Vec<BackendRequest>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_closure = seen.clone();
    let behavior = FakeBehavior::immediate(move |request| {
        seen_closure.lock().unwrap().push(request.clone());
        if request.kind == EvalKind::Plot {
            if let Some(path) = &request.plot_path {
                write_png(Path::new(path), b"plot");
            }
            Ok(ok_plot_result(
                request.plot_path.clone(),
                Some(data_scaled(1.0, "plot")),
            ))
        } else {
            Ok(BackendResult {
                ok: true,
                latex: None,
                text: Some("5".to_string()),
                stdout: String::new(),
                stderr: String::new(),
                image_path: None,
                plot_data: None,
                inspect_data: None,
                error: None,
            })
        }
    });
    let (handle, _control) = BackendHandle::fake(FakeConfig::sage().with_behavior(behavior));
    app.bridge = handle;
    app.plot_clock_ms = Some(0);

    app.submit_derived_input("a = 5".to_string());
    app.poll_bridge_events();
    app.submit_derived_input("plot(a*x, x=-2..2)".to_string());
    app.poll_bridge_events();
    app.submit_derived_input("plot(b*x, x=-2..2)".to_string());
    app.poll_bridge_events();

    assert_eq!(app.session.entries.len(), 3);
    assert_eq!(
        app.session.entries[0].kind,
        CalculationKind::Assignment {
            name: "a".to_string()
        }
    );
    assert_eq!(app.session.entries[1].kind, CalculationKind::Plot);
    assert_eq!(app.session.entries[2].kind, CalculationKind::Plot);
    {
        let requests = seen.lock().unwrap().clone();
        assert_eq!(requests.len(), 3);
        assert_eq!(
            requests[1].plot_params, None,
            "session variable a is excluded"
        );
        assert_eq!(
            requests[2].plot_params,
            Some(BTreeMap::from([("b".to_string(), 1.0)]))
        );
    }
    let plot_entry_id = app.session.entries[2].id;
    let entries_before = app.session.entries.clone();
    let selected_before = app.session.selected;
    app.input = "keep".to_string();
    app.apply_result_card_request(super::super::result_card::ResultCardRequest::OpenPlot {
        entry_id: plot_entry_id,
    });
    app.plot_windows
        .set_parameter_value(plot_entry_id, "b", 2.0, 0)
        .unwrap();
    app.plot_clock_ms = Some(180);
    app.poll_bridge_events();
    app.poll_bridge_events();
    {
        let requests = seen.lock().unwrap().clone();
        assert_eq!(requests.len(), 4);
        assert_eq!(
            requests[3].plot_params,
            Some(BTreeMap::from([("b".to_string(), 2.0)]))
        );
        assert_eq!(requests[3].kind, EvalKind::Plot);
    }
    assert_eq!(app.session.entries, entries_before);
    assert_eq!(app.session.selected, selected_before);
    assert_eq!(app.input, "keep");
    assert!(
        !app.session.entries.iter().any(|entry| entry.kind
            == CalculationKind::Assignment {
                name: "b".to_string()
            }),
        "resample parameter must not become a session assignment"
    );
    assert_eq!(
        app.session.entries[0].outcome,
        Outcome::Value {
            latex: None,
            text: "5".to_string(),
            stdout: String::new(),
        }
    );
}

#[test]
fn cache_loads_historical_entries_and_multiple_windows_stay_independent() {
    let ctx = egui::Context::default();
    let dir = TestDir::new("historical-cache");
    let mut app = test_app_with_paths(&ctx, &dir, "historical");
    let image_path = app.plot_dir.join("10.png");
    write_png(&image_path, b"png");
    let first = plot_entry(10, "plot(a*x, x=-2..2)", &image_path);
    let second = plot_entry(11, "plot(b*x, x=-2..2)", &image_path);
    let legacy = plot_entry(12, "plot(sin(x), x=-2..2)", &image_path);
    save_plot_cache(&app.config_dir, 10, &data_scaled(1.0, "a*x")).unwrap();
    save_plot_cache(&app.config_dir, 11, &data_scaled(3.0, "b*x")).unwrap();
    app.session = Session::new(vec![first.clone(), second.clone(), legacy.clone()]);
    app.session.select(Some(10));
    app.input = "keep".to_string();
    app.plot_clock_ms = Some(0);

    let availability = app.plot_open_availability_map();
    assert!(availability.get(&10).unwrap().is_available());
    assert!(availability.get(&11).unwrap().is_available());
    assert!(!availability.get(&12).unwrap().is_available());
    assert!(availability
        .get(&12)
        .unwrap()
        .reason()
        .contains("legacy PNG"));

    app.apply_result_card_request(super::super::result_card::ResultCardRequest::OpenPlot {
        entry_id: 10,
    });
    app.apply_result_card_request(super::super::result_card::ResultCardRequest::OpenPlot {
        entry_id: 11,
    });
    assert!(app.plot_windows.has(10));
    assert!(app.plot_windows.has(11));
    assert_eq!(
        app.plot_windows.get(10).unwrap().spec.parameters[0].name,
        "a"
    );
    assert_eq!(
        app.plot_windows.get(11).unwrap().spec.parameters[0].name,
        "b"
    );
    assert_eq!(
        app.plot_windows
            .get(10)
            .unwrap()
            .png_fallback
            .as_ref()
            .and_then(|f| f.path.clone()),
        Some(image_path.clone())
    );

    app.plot_windows
        .set_parameter_value(10, "a", 2.0, 0)
        .unwrap();
    app.plot_windows.set_grid(10, false).unwrap();
    app.plot_windows.set_grid(11, false).unwrap();
    assert_eq!(
        app.plot_windows.get(10).unwrap().spec.parameters[0].value,
        2.0
    );
    assert_eq!(
        app.plot_windows.get(11).unwrap().spec.parameters[0].value,
        1.0
    );
    assert_close(
        &app.plot_windows
            .get(11)
            .unwrap()
            .last_valid_data
            .as_ref()
            .map(approx_y)
            .unwrap_or_default(),
        &[-6.0, 0.0, 6.0],
    );
    assert_eq!(app.bridge.submitted_count(), 0);
    assert_eq!(
        app.session.entries,
        vec![first.clone(), second.clone(), legacy.clone()]
    );
    assert_eq!(app.session.selected, Some(10));
    assert_eq!(app.input, "keep");

    // Closing one window leaves the other and history/selection/input intact.
    app.plot_windows.close(10);
    app.cleanup_closed_plot_windows();
    assert!(!app.plot_windows.has(10));
    assert!(app.plot_windows.has(11));
    assert!(!app.plot_windows.get(11).unwrap().view.grid);
    assert_eq!(
        app.session.entries,
        vec![first.clone(), second.clone(), legacy.clone()]
    );
    assert_eq!(app.session.selected, Some(10));
    assert_eq!(app.input, "keep");

    // Reopening a closed historical structured plot resets window-local state
    // and loads the cache without touching history/selection/input.
    app.apply_result_card_request(super::super::result_card::ResultCardRequest::OpenPlot {
        entry_id: 10,
    });
    let reopened = app.plot_windows.get(10).expect("reopened window");
    assert_eq!(reopened.spec.parameters[0].value, 1.0);
    assert!(reopened.view.grid);
    assert_eq!(app.bridge.submitted_count(), 0);
    assert_eq!(
        app.session.entries,
        vec![first.clone(), second.clone(), legacy.clone()]
    );
    assert_eq!(app.session.selected, Some(10));
    assert_eq!(app.input, "keep");

    // Legacy entry without cache never opens.
    let err = app.open_plot_entry_window(12).unwrap_err();
    assert!(err.contains("legacy PNG"), "error: {err}");
    assert!(!app.plot_windows.has(12));
}

#[test]
fn result_card_open_action_works_across_layouts_schemes_narrow_and_accessibility() {
    let dir = TestDir::new("layouts-schemes");
    let entries = |app: &LocalCasApp| {
        let image_path = app.plot_dir.join("1.png");
        let entry = plot_entry(1, "plot(a*x, x=-2..2)", &image_path);
        (entry, image_path)
    };

    // Result-card action renders and stays reachable across every scheme,
    // both layouts, and narrow width.
    for scheme in all_schemes() {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            for size in [STANDARD_SIZE, NARROW_SIZE] {
                let ctx = egui::Context::default();
                apply_visuals(&ctx, scheme);
                let mut app = test_app_with_paths(&ctx, &dir, scheme.id);
                app.settings.color_scheme = scheme.id.to_string();
                app.settings.layout = layout;
                let (entry, image_path) = entries(&app);
                write_png(&image_path, b"png");
                save_plot_cache(&app.config_dir, 1, &data_scaled(1.0, "a*x")).unwrap();
                app.session = Session::new(vec![entry]);
                app.session.select(Some(1));
                let texts = render_layout_texts(&ctx, &mut app, layout, size, vec![]);
                let rect = texts
                    .iter()
                    .find(|(text, _)| text == "Open interactive plot")
                    .map(|(_, rect)| *rect)
                    .unwrap_or_else(|| {
                        panic!(
                            "{} {layout:?} {size:?}: missing open action; texts: {:?}",
                            scheme.id,
                            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
                        )
                    });
                assert!(
                    rect.min.x >= -1.0 && rect.max.x <= size.x + 1.0,
                    "{} {layout:?} {size:?}: action {rect:?} outside width {}",
                    scheme.id,
                    size.x
                );
                assert!(app.plot_windows.is_empty());
            }
        }
    }

    // Accessible button label is exposed to AccessKit.
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let scheme = scheme_by_id("white_paper");
    apply_visuals(&ctx, &scheme);
    let mut app = test_app_with_paths(&ctx, &dir, "accesskit");
    let (entry, image_path) = entries(&app);
    write_png(&image_path, b"png");
    save_plot_cache(&app.config_dir, 1, &data_scaled(1.0, "a*x")).unwrap();
    app.session = Session::new(vec![entry]);
    app.session.select(Some(1));
    let output = render_layout_output(&ctx, &mut app, LayoutMode::Desk, STANDARD_SIZE, vec![]);
    let update = output
        .platform_output
        .accesskit_update
        .clone()
        .expect("accesskit update");
    output.drop_without_applying_deltas();
    let found = update.nodes.iter().any(|(_, node)| {
        node.role() == egui::accesskit::Role::Button
            && node.label() == Some("Open interactive plot")
    });
    assert!(
        found,
        "Open interactive plot missing from accessibility tree"
    );

    // Open plot windows render live across schemes/layouts without losing state.
    app.apply_result_card_request(super::super::result_card::ResultCardRequest::OpenPlot {
        entry_id: 1,
    });
    app.plot_windows
        .set_parameter_value(1, "a", 2.0, 0)
        .unwrap();
    app.plot_windows.set_grid(1, false).unwrap();
    let state_before = app.plot_windows.get(1).unwrap().clone();
    for scheme in all_schemes() {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            let output = render_plot_windows_test_frame(
                &ctx,
                &mut app.plot_windows,
                scheme,
                layout,
                PLOT_SIZE,
                vec![],
            );
            output.drop_without_applying_deltas();
            let state_after = app.plot_windows.get(1).unwrap();
            assert_eq!(state_after.spec, state_before.spec);
            assert_eq!(state_after.view, state_before.view);
            assert_eq!(
                state_after.series_visibility,
                state_before.series_visibility
            );
        }
    }
    assert_eq!(app.plot_windows.get(1).unwrap().spec, state_before.spec);
    assert!(!app.plot_windows.get(1).unwrap().view.grid);
    assert_eq!(app.bridge.submitted_count(), 0);
    assert_eq!(app.session.selected, Some(1));
}

#[test]
fn copy_actions_in_result_card_and_plot_window_never_submit_or_mutate() {
    let ctx = egui::Context::default();
    let dir = TestDir::new("copy-actions");
    let mut app = test_app_with_paths(&ctx, &dir, "copy");
    let image_path = app.plot_dir.join("1.png");
    write_png(&image_path, b"png");
    let mut entry = plot_entry(1, "plot(a*x, x=-2..2)", &image_path);
    entry.sage_display = "plot(a*x, (x, -2, 2))".to_string();
    save_plot_cache(&app.config_dir, 1, &data_scaled(1.0, "a*x")).unwrap();
    app.session = Session::new(vec![entry.clone()]);
    app.session.select(Some(1));
    app.input = "keep".to_string();
    app.apply_result_card_request(super::super::result_card::ResultCardRequest::OpenPlot {
        entry_id: 1,
    });
    let _ = app.plot_windows.take_raise_request(1);
    let entries_before = app.session.entries.clone();
    let selected_before = app.session.selected;
    let input_before = app.input.clone();
    let window_state_before = app.plot_windows.get(1).unwrap().clone();

    let result_commands =
        click_layout_text(&ctx, &mut app, LayoutMode::Desk, STANDARD_SIZE, "Copy Sage");
    assert!(
        result_commands.iter().any(|command| matches!(
            command,
            egui::OutputCommand::CopyText(text) if text == "plot(a*x, (x, -2, 2))"
        )),
        "result card Copy Sage changed: {result_commands:?}"
    );

    let scheme = app.active_scheme();
    let summary_commands = click_plot_window_text(
        &ctx,
        &mut app.plot_windows,
        &scheme,
        LayoutMode::Desk,
        "Copy summary",
    );
    assert!(
        summary_commands.iter().any(|command| matches!(
            command,
            egui::OutputCommand::CopyText(text)
                if text == "plot(a*x, x=-2..2) (a = 1)"
        )),
        "copy summary commands: {summary_commands:?}"
    );
    let csv_commands = click_plot_window_text(
        &ctx,
        &mut app.plot_windows,
        &scheme,
        LayoutMode::Desk,
        "Copy CSV",
    );
    let csv = csv_commands
        .iter()
        .find_map(|command| match command {
            egui::OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        })
        .expect("copy CSV command");
    assert!(csv.starts_with("series,x,y\n"), "csv: {csv}");
    assert!(csv.contains("a*x"), "csv: {csv}");
    let png_commands = click_plot_window_text(
        &ctx,
        &mut app.plot_windows,
        &scheme,
        LayoutMode::Desk,
        "Copy PNG fallback",
    );
    let expected_path = image_path.to_string_lossy().into_owned();
    assert!(
        png_commands.iter().any(|command| matches!(
            command,
            egui::OutputCommand::CopyText(text) if *text == expected_path
        )),
        "copy PNG commands: {png_commands:?}"
    );

    assert_eq!(app.bridge.submitted_count(), 0);
    assert!(app.plot_resample_routes.is_empty());
    assert_eq!(app.session.entries, entries_before);
    assert_eq!(app.session.selected, selected_before);
    assert_eq!(app.input, input_before);
    assert_eq!(app.plot_windows.get(1).unwrap(), &window_state_before);
    assert_eq!(
        app.plot_windows.get(1).unwrap().spec.parameters[0].value,
        1.0
    );
}

#[test]
fn backend_switch_cancels_pending_resample_and_preserves_history() {
    let ctx = egui::Context::default();
    let dir = TestDir::new("backend-switch");
    let mut app = test_app_with_paths(&ctx, &dir, "switch");
    let (bridge, _event_tx) = crate::cas::BackendHandle::test_channel();
    app.bridge = bridge;
    let image_path = app.plot_dir.join("1.png");
    write_png(&image_path, b"png");
    let entry = plot_entry(1, "plot(a*x, x=-2..2)", &image_path);
    save_plot_cache(&app.config_dir, 1, &data_scaled(1.0, "a*x")).unwrap();
    app.session = Session::new(vec![entry.clone()]);
    app.session.select(Some(1));
    app.input = "keep".to_string();
    app.plot_clock_ms = Some(0);
    app.apply_result_card_request(super::super::result_card::ResultCardRequest::OpenPlot {
        entry_id: 1,
    });
    app.plot_windows
        .set_parameter_value(1, "a", 2.0, 0)
        .unwrap();
    app.plot_clock_ms = Some(180);
    app.poll_bridge_events();
    assert_eq!(app.plot_resample_routes.len(), 1);
    let route = app.plot_resample_routes.values().next().unwrap().clone();
    write_png(&route.image_path, b"temp");
    assert!(app.plot_windows.get(1).unwrap().is_pending());

    let (new_handle, _control) = BackendHandle::fake(FakeConfig::sage());
    app.switch_backend(BackendId::Sage, new_handle);
    assert!(app.plot_resample_routes.is_empty());
    assert!(!route.image_path.exists());
    assert!(app.plot_windows.has(1));
    let window = app.plot_windows.get(1).unwrap();
    assert!(!window.is_pending());
    assert_eq!(window.in_flight_generation(), None);
    assert_eq!(window.spec.parameters[0].value, 2.0);
    assert_eq!(window.parameter_text("a"), Some("2"));
    assert!(
        window.last_valid_data.is_none(),
        "backend switch must not leave the old a=1 curve under a=2 params"
    );
    assert_eq!(
        window.backend_error.as_deref(),
        Some(crate::plot::CANCELLED_ERROR)
    );
    assert_eq!(app.session.entries, vec![entry]);
    assert_eq!(app.session.selected, Some(1));
    assert_eq!(app.input, "keep");
    assert!(plot_cache_dir(&app.config_dir).is_dir());
}

#[test]
fn resample_cancelled_event_hides_stale_geometry_and_cleans_route() {
    let ctx = egui::Context::default();
    let dir = TestDir::new("resample-cancelled");
    let mut app = test_app_with_paths(&ctx, &dir, "cancel");
    let (bridge, event_tx) = crate::cas::BackendHandle::test_channel();
    app.bridge = bridge;
    let image_path = app.plot_dir.join("1.png");
    write_png(&image_path, b"png");
    let entry = plot_entry(1, "plot(a*x, x=-2..2)", &image_path);
    save_plot_cache(&app.config_dir, 1, &data_scaled(1.0, "a*x")).unwrap();
    app.session = Session::new(vec![entry]);
    app.session.select(Some(1));
    app.input = "keep".to_string();
    app.plot_clock_ms = Some(0);
    app.apply_result_card_request(super::super::result_card::ResultCardRequest::OpenPlot {
        entry_id: 1,
    });
    app.plot_windows
        .set_parameter_value(1, "a", 2.0, 0)
        .unwrap();
    app.plot_clock_ms = Some(180);
    app.poll_bridge_events();
    assert_eq!(app.plot_resample_routes.len(), 1);
    let route = app.plot_resample_routes.values().next().unwrap().clone();
    write_png(&route.image_path, b"temp");
    let entries_before = app.session.entries.clone();

    event_tx
        .send(BackendEvent::Cancelled {
            id: route.request_id,
        })
        .unwrap();
    app.poll_bridge_events();
    assert!(app.plot_resample_routes.is_empty());
    assert!(!route.image_path.exists());
    let window = app.plot_windows.get(1).unwrap();
    assert!(!window.is_pending());
    assert_eq!(
        window.backend_error.as_deref(),
        Some(crate::plot::CANCELLED_ERROR)
    );
    assert!(window.last_valid_data.is_none());
    assert_eq!(window.spec.parameters[0].value, 2.0);
    assert_eq!(app.session.entries, entries_before);
    assert_close(
        &approx_y(&load_plot_cache(&app.config_dir, 1).unwrap()),
        &[-2.0, 0.0, 2.0],
    );
}
