use crate::app::inspect_integration::InspectUiState;
use crate::app::scheme::apply_visuals;
use crate::app::{HistoryEntry, LayoutMode, LocalCasApp, Outcome, Session};
use crate::cas::fake::{FakeBehavior, FakeConfig};
use crate::cas::protocol::{PlotDataWire, PlotSeriesWire};
use crate::cas::{BackendHandle, BackendId, BackendRequest, BackendResult};
use crate::inspect::{
    InspectAnalysis, InspectFormWire, InspectRootWire, InspectStationaryWire, InspectStatus,
    InspectTarget, InspectTaylorWire, InspectWire,
};
use crate::mathlang::CalculationKind;
use std::time::{Duration, Instant};

const SIZE: egui::Vec2 = egui::Vec2::new(1100.0, 780.0);
const TALL_SIZE: egui::Vec2 = egui::Vec2::new(1100.0, 4500.0);

fn raw_input(size: egui::Vec2, events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        events,
        ..Default::default()
    }
}

fn collect_shape_texts(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
    match shape {
        egui::Shape::Text(text) => {
            out.push((text.galley.text().to_string(), text.visual_bounding_rect()))
        }
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_shape_texts(shape, out);
            }
        }
        _ => {}
    }
}

fn rendered_texts(output: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
    let mut out = Vec::new();
    for clipped in &output.shapes {
        collect_shape_texts(&clipped.shape, &mut out);
    }
    out
}

fn has_text(texts: &[(String, egui::Rect)], needle: &str) -> bool {
    texts.iter().any(|(text, _)| text == needle)
}

fn button_center(texts: &[(String, egui::Rect)], label: &str) -> egui::Pos2 {
    texts
        .iter()
        .find(|(text, _)| text == label)
        .map(|(_, rect)| rect.center())
        .unwrap_or_else(|| {
            panic!(
                "missing button `{label}`; texts: {:?}",
                texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
            )
        })
}

fn click_events(pos: egui::Pos2) -> [Vec<egui::Event>; 4] {
    [
        vec![egui::Event::PointerMoved(pos)],
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
        vec![],
    ]
}

fn render_desk(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> Vec<(String, egui::Rect)> {
    let output = ctx.run_ui(raw_input(size, events), |ui| {
        egui::CentralPanel::default().show(ui, |ui| app.desk_view(ui));
    });
    let texts = rendered_texts(&output);
    output.drop_without_applying_deltas();
    texts
}

fn render_inspect(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    ctx.run_ui(raw_input(size, events), |ui| {
        app.inspect_window_ui(ui.ctx());
    })
}

fn wait_for_math_latex(
    ctx: &egui::Context,
    renderer: &mut crate::render::MathRenderer,
    latex: &str,
    style: &crate::render::MathStyle,
) {
    renderer.request(latex, style);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        renderer.poll(ctx);
        if matches!(
            renderer.request(latex, style),
            crate::render::MathTextureState::Ready(_)
        ) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for math render of {latex:?}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn collect_image_rects(shape: &egui::Shape, out: &mut Vec<egui::Rect>) {
    match shape {
        egui::Shape::Mesh(mesh) => {
            let mut rect = egui::Rect::NOTHING;
            for vertex in &mesh.vertices {
                rect.extend_with(vertex.pos);
            }
            if !rect.is_negative() && rect.is_finite() {
                out.push(rect);
            }
        }
        egui::Shape::Rect(rect) => {
            if let Some(brush) = &rect.brush {
                if brush.uv != egui::Rect::ZERO {
                    out.push(rect.rect);
                }
            }
        }
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_image_rects(shape, out);
            }
        }
        _ => {}
    }
}

fn rendered_image_rects(output: &egui::FullOutput) -> Vec<egui::Rect> {
    let mut out = Vec::new();
    for clipped in &output.shapes {
        collect_image_rects(&clipped.shape, &mut out);
    }
    out
}

fn scalar_entry(id: u64, input: &str) -> HistoryEntry {
    HistoryEntry {
        id,
        backend: BackendId::Sage,
        input: input.to_string(),
        latex: Some(input.to_string()),
        sage_display: input.to_string(),
        kind: CalculationKind::Expression,
        outcome: Outcome::Value {
            latex: Some(input.to_string()),
            text: input.to_string(),
            stdout: String::new(),
        },
        created_at_secs: 0,
    }
}

fn with_entry(app: &mut LocalCasApp, entry: HistoryEntry) {
    app.session = Session::new(vec![entry]);
    app.session.select(Some(1));
}

fn ok_inspect_result(wire: Option<InspectWire>) -> BackendResult {
    BackendResult {
        ok: true,
        latex: None,
        text: Some("ok".to_string()),
        stdout: String::new(),
        stderr: String::new(),
        image_path: None,
        plot_data: None,
        inspect_data: wire.map(Box::new),
        error: None,
    }
}

fn minimal_wire() -> InspectWire {
    InspectWire {
        var: "x".to_string(),
        simplified: Some("x^2".to_string()),
        forms: vec![InspectFormWire {
            kind: "factored".to_string(),
            label: "Factored form".to_string(),
            expression: "x*x".to_string(),
            preferred: false,
            caveat: None,
            status: "ok".to_string(),
            reason: None,
        }],
        derivative1: Some("2*x".to_string()),
        derivative2: Some("2".to_string()),
        taylor: Some(InspectTaylorWire {
            point: "0".to_string(),
            order: 3,
            polynomial: "x^2".to_string(),
            remainder_note: Some("truncated".to_string()),
        }),
        real_roots: vec![InspectRootWire {
            expression: "0".to_string(),
            numeric: Some(0.0),
            approximation: Some("0".to_string()),
            multiplicity: Some(2),
            interval: None,
        }],
        stationary: vec![InspectStationaryWire {
            x: "0".to_string(),
            x_numeric: Some(0.0),
            y: "0".to_string(),
            y_numeric: Some(0.0),
            classification: "local minimum".to_string(),
            second_derivative: Some("2".to_string()),
            note: None,
        }],
        symmetry: vec!["even".to_string()],
        continuity: Some("Continuous".to_string()),
        plot: Some(PlotDataWire {
            var: "x".to_string(),
            x_range: Some([-5.0, 5.0]),
            series: vec![PlotSeriesWire {
                label: "x^2".to_string(),
                expression: "x^2".to_string(),
                points: vec![[-2.0, 4.0], [-1.0, 1.0], [0.0, 0.0], [1.0, 1.0], [2.0, 4.0]],
            }],
        }),
        ..Default::default()
    }
}

#[test]
fn result_card_inspect_button_opens_view_without_mutating_history_editor_or_selection() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    app.settings.layout = LayoutMode::Desk;
    with_entry(&mut app, scalar_entry(1, "x^2 - 1"));
    app.input = "keep this draft".to_string();
    app.refresh_diagnostics();
    let input_before = app.input.clone();
    let diagnostics_before = app.diagnostics.clone();
    let submitted_before = app.bridge.submitted_count();

    // Warm frame for layout, then click the result card Inspect button.
    let _ = render_desk(&ctx, &mut app, SIZE, vec![]);
    let texts = render_desk(&ctx, &mut app, SIZE, vec![]);
    assert!(
        has_text(&texts, "Inspect"),
        "Inspect action should be visible"
    );
    let pos = button_center(&texts, "Inspect");
    assert_eq!(
        app.bridge.submitted_count(),
        submitted_before,
        "render alone must not submit"
    );
    for events in click_events(pos) {
        let _ = render_desk(&ctx, &mut app, SIZE, events);
    }
    assert!(app.inspect.open, "Inspect view must open");
    assert_eq!(app.bridge.submitted_count(), submitted_before + 1);
    assert_eq!(
        app.session.entries.len(),
        1,
        "Inspect must not add history entries"
    );
    assert_eq!(app.session.selected, Some(1));
    assert_eq!(
        app.input, input_before,
        "Inspect must not change editor input"
    );
    assert_eq!(app.diagnostics, diagnostics_before);

    app.poll_bridge_events();
    let analysis = app.inspect.analysis.as_ref().expect("analysis");
    assert_eq!(analysis.status, InspectStatus::Ready);
    assert_eq!(analysis.expression, "x^2 - 1");
    assert_eq!(analysis.backend, BackendId::Sage);

    let warm = render_inspect(&ctx, &mut app, TALL_SIZE, vec![]);
    warm.drop_without_applying_deltas();
    let output = render_inspect(&ctx, &mut app, TALL_SIZE, vec![]);
    let texts = rendered_texts(&output);
    output.drop_without_applying_deltas();
    for heading in [
        "Inspect",
        "Overview",
        "Alternative and simplified forms",
        "Interactive plot",
        "Derivatives, sign chart & concavity",
        "Taylor / Maclaurin series",
        "Roots and zeroes",
        "Stationary points and extrema",
        "CAS provenance, assumptions & warnings",
    ] {
        assert!(
            has_text(&texts, heading),
            "missing Inspect heading `{heading}`; texts: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        );
    }
}

#[test]
fn result_card_inspect_action_is_absent_for_non_scalar_values() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    app.settings.layout = LayoutMode::Desk;
    with_entry(&mut app, scalar_entry(1, "x + y"));
    let _ = render_desk(&ctx, &mut app, SIZE, vec![]);
    let texts = render_desk(&ctx, &mut app, SIZE, vec![]);
    assert!(!has_text(&texts, "Inspect"));
}

#[test]
fn inspect_command_entry_runs_same_view_and_never_creates_history() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    app.input = "inspect(x^2 - 1)".to_string();
    app.refresh_diagnostics();
    ctx.run_ui(raw_input(SIZE, vec![]), |ui| app.input_card(ui))
        .drop_without_applying_deltas();
    let output = ctx.run_ui(
        raw_input(
            SIZE,
            vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        ),
        |ui| app.input_card(ui),
    );
    output.drop_without_applying_deltas();
    assert!(
        app.inspect.open,
        "inspect(expr) command should open Inspect"
    );
    assert_eq!(
        app.input, "",
        "submitted command clears the editor like a normal command"
    );
    assert!(
        app.session.entries.is_empty(),
        "Inspect command creates no history entry"
    );
    assert_eq!(app.bridge.submitted_count(), 1);
    app.poll_bridge_events();
    assert_eq!(
        app.inspect.analysis.as_ref().map(|a| &a.status),
        Some(&InspectStatus::Ready)
    );
    // Invalid inspect command leaves input and reports diagnostics instead of submitting.
    app.input = "inspect(x + y)".to_string();
    app.refresh_diagnostics();
    ctx.run_ui(raw_input(SIZE, vec![]), |ui| app.input_card(ui))
        .drop_without_applying_deltas();
    let output = ctx.run_ui(
        raw_input(
            SIZE,
            vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        ),
        |ui| app.input_card(ui),
    );
    output.drop_without_applying_deltas();
    assert_eq!(app.input, "inspect(x + y)");
    assert!(!app.diagnostics.is_empty());
    assert_eq!(app.bridge.submitted_count(), 1);
}

#[test]
fn inspect_pending_cancel_retry_and_stale_responses_are_safe() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    let (handle, control) =
        BackendHandle::fake(FakeConfig::sage().with_behavior(FakeBehavior::manual(
            |_request: &BackendRequest| Ok(ok_inspect_result(Some(minimal_wire()))),
        )));
    app.bridge = handle;
    app.status = crate::cas::BackendStatus::Ready {
        version: "10.10".to_string(),
    };
    app.open_inspect_target(InspectTarget {
        source: "x^2".to_string(),
        variable: "x".to_string(),
    });
    assert!(app.inspect.open);
    assert_eq!(
        app.inspect.analysis.as_ref().map(|a| &a.status),
        Some(&InspectStatus::Pending)
    );
    let pending_request = app
        .inspect
        .analysis
        .as_ref()
        .and_then(|a| a.request_id)
        .expect("request id");

    let warm = render_inspect(&ctx, &mut app, SIZE, vec![]);
    warm.drop_without_applying_deltas();
    let output = render_inspect(&ctx, &mut app, SIZE, vec![]);
    let texts = rendered_texts(&output);
    output.drop_without_applying_deltas();
    assert!(
        has_text(&texts, "Pending — analyzing…")
            || texts.iter().any(|(t, _)| t.contains("Pending")),
        "texts: {:?}",
        texts.iter().map(|(t, _)| t).collect::<Vec<_>>()
    );

    // Cancel via the explicit view action marks the analysis cancelled.
    app.cancel_active_inspect();
    app.poll_bridge_events();
    assert_eq!(
        app.inspect.analysis.as_ref().map(|a| &a.status),
        Some(&InspectStatus::Cancelled)
    );

    // Retry submits a new request; completing it makes the analysis ready.
    app.inspect_retry();
    let retry_request = app
        .inspect
        .analysis
        .as_ref()
        .and_then(|a| a.request_id)
        .expect("retry id");
    assert_ne!(pending_request, retry_request);
    assert!(control.complete_running(Ok(ok_inspect_result(Some(minimal_wire())))));
    app.poll_bridge_events();
    assert_eq!(
        app.inspect.analysis.as_ref().map(|a| &a.status),
        Some(&InspectStatus::Ready)
    );

    // Stale responses: a second explicit control update queues a new request;
    // completing the older in-flight request must not replace the pending state.
    app.inspect.range_lower_text = "-2".to_string();
    app.inspect.range_upper_text = "2".to_string();
    app.apply_inspect_controls();
    app.inspect.range_lower_text = "-3".to_string();
    app.inspect.range_upper_text = "3".to_string();
    app.apply_inspect_controls();
    assert_eq!(
        app.inspect.analysis.as_ref().map(|a| &a.status),
        Some(&InspectStatus::Pending)
    );
    assert!(control.complete_running(Ok(ok_inspect_result(Some(minimal_wire())))));
    app.poll_bridge_events();
    assert_eq!(
        app.inspect.analysis.as_ref().map(|a| &a.status),
        Some(&InspectStatus::Pending),
        "first response belonged to the superseded request and must be discarded"
    );
    assert!(control.complete_running(Ok(ok_inspect_result(Some(minimal_wire())))));
    app.poll_bridge_events();
    assert_eq!(
        app.inspect.analysis.as_ref().map(|a| &a.status),
        Some(&InspectStatus::Ready)
    );

    // Closing the view ignores late responses.
    app.open_inspect_target(InspectTarget {
        source: "x^2".to_string(),
        variable: "x".to_string(),
    });
    app.close_inspect(&ctx);
    assert!(!app.inspect.open);
    assert!(app.inspect.analysis.is_none());
    let _ = control.complete_running(Ok(ok_inspect_result(Some(minimal_wire()))));
    app.poll_bridge_events();
    assert!(
        app.inspect.analysis.is_none(),
        "closed view must not accept late responses"
    );
}

#[test]
fn unsupported_backend_and_sympy_plot_capability_notes_are_honest_without_extra_requests() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;

    // Maxima: Inspect opens immediately with an overview and unsupported sections;
    // no worker request is submitted.
    app.active_backend = BackendId::Maxima;
    let (maxima, _maxima_control) = BackendHandle::fake(FakeConfig::maxima());
    app.bridge = maxima;
    let submitted = app.bridge.submitted_count();
    app.open_inspect_target(InspectTarget {
        source: "x^2".to_string(),
        variable: "x".to_string(),
    });
    assert_eq!(app.bridge.submitted_count(), submitted);
    let analysis = app.inspect.analysis.as_ref().expect("unsupported analysis");
    assert_eq!(analysis.status, InspectStatus::Ready);
    assert!(analysis.overview.is_ready());
    assert!(matches!(
        analysis.forms,
        crate::inspect::Section::Unsupported(ref reason)
            if reason.contains("SageMath or SymPy")
    ));
    let warm = render_inspect(&ctx, &mut app, TALL_SIZE, vec![]);
    warm.drop_without_applying_deltas();
    let output = render_inspect(&ctx, &mut app, TALL_SIZE, vec![]);
    let texts = rendered_texts(&output);
    output.drop_without_applying_deltas();
    let joined = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        joined.contains("Unsupported:") && joined.contains("SageMath or SymPy"),
        "texts: {texts:?}"
    );

    // SymPy: symbolic sections are supported, plot is explicitly unsupported with a capability note.
    app.active_backend = BackendId::SymPy;
    let (sympy, control) =
        BackendHandle::fake(FakeConfig::sympy().with_behavior(FakeBehavior::manual(
            |_request: &BackendRequest| Ok(ok_inspect_result(Some(minimal_wire()))),
        )));
    app.bridge = sympy;
    app.open_inspect_target(InspectTarget {
        source: "x^2".to_string(),
        variable: "x".to_string(),
    });
    assert!(app
        .inspect
        .analysis
        .as_ref()
        .and_then(|a| a.request_id)
        .is_some());
    assert!(control.complete_running(Ok(ok_inspect_result(Some(minimal_wire())))));
    app.poll_bridge_events();
    let analysis = app.inspect.analysis.as_ref().expect("sympy analysis");
    assert_eq!(analysis.status, InspectStatus::Ready);
    assert!(analysis.derivatives.is_ready());
    assert!(matches!(
        analysis.plot,
        crate::inspect::Section::Unsupported(ref reason) if reason.contains("SageMath")
    ));
    let warm = render_inspect(&ctx, &mut app, TALL_SIZE, vec![]);
    warm.drop_without_applying_deltas();
    let output = render_inspect(&ctx, &mut app, TALL_SIZE, vec![]);
    let texts = rendered_texts(&output);
    output.drop_without_applying_deltas();
    let joined = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        joined.contains("Unsupported:") && joined.contains("plots"),
        "texts: {texts:?}"
    );
    assert!(has_text(&texts, "Derivatives, sign chart & concavity"));
}

#[test]
fn inspect_copy_insert_controls_and_accessibility_are_explicit_and_safe() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let scheme = crate::app::scheme::scheme_by_id("dark_laboratory");
    apply_visuals(&ctx, &scheme);
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    let mut analysis = InspectAnalysis::pending(
        &InspectTarget {
            source: "x^2 - 1".to_string(),
            variable: "x".to_string(),
        },
        BackendId::Sage,
        "SageMath",
        [-5.0, 5.0],
        "0",
        3,
        1,
    );
    analysis.status = InspectStatus::Ready;
    let target = InspectTarget {
        source: "x^2 - 1".to_string(),
        variable: "x".to_string(),
    };
    let built = crate::inspect::analysis_from_wire(
        &target,
        BackendId::Sage,
        "SageMath",
        &crate::cas::BackendCapabilities::sage(),
        [-5.0, 5.0],
        "0",
        3,
        Some(1),
        1,
        minimal_wire(),
    );
    app.inspect = InspectUiState::default();
    app.inspect.open = true;
    app.inspect.analysis = Some(built);
    app.session = Session::new(vec![scalar_entry(1, "x^2 - 1")]);
    app.input = "keep me".to_string();
    app.refresh_diagnostics();

    // Warm frame to settle Window sizing, then inspect accesskit semantics.
    let warm = render_inspect(&ctx, &mut app, TALL_SIZE, vec![]);
    warm.drop_without_applying_deltas();
    let output = render_inspect(&ctx, &mut app, TALL_SIZE, vec![]);
    let texts = rendered_texts(&output);
    let access_update = output.platform_output.accesskit_update.clone();
    output.drop_without_applying_deltas();
    assert!(
        has_text(&texts, "Inspect"),
        "texts: {:?}",
        texts.iter().map(|(t, _)| t).collect::<Vec<_>>()
    );
    assert!(has_text(&texts, "Close Inspect"));
    assert!(has_text(&texts, "Update range"));
    assert!(
        has_text(&texts, "Update series"),
        "texts: {:?}",
        texts.iter().map(|(t, _)| t).collect::<Vec<_>>()
    );
    assert!(has_text(&texts, "Copy CSV"));
    let update = access_update.as_ref().expect("accesskit update");
    let labels: Vec<_> = update
        .nodes
        .iter()
        .filter_map(|(_, node)| node.label().map(|label| label.to_string()))
        .collect();
    for needle in [
        "Close Inspect",
        "Inspect plot x lower bound",
        "Inspect series expansion point",
        "Inspect series order",
        "Copy series polynomial",
        "Insert series polynomial into input",
    ] {
        assert!(
            labels.iter().any(|label| label.contains(needle)),
            "missing accessible label `{needle}`; labels: {labels:?}"
        );
    }
    assert!(update.nodes.iter().any(|(_, node)| {
        node.role() == egui::accesskit::Role::Status
            && node.label().is_some_and(|label| label.contains("Ready"))
    }));

    // Typing in control text fields must not submit a worker request.
    let submitted_before = app.bridge.submitted_count();
    render_inspect(
        &ctx,
        &mut app,
        SIZE,
        vec![egui::Event::Text("-2".to_string())],
    )
    .drop_without_applying_deltas();
    assert_eq!(app.bridge.submitted_count(), submitted_before);

    // Explicit copy produces a clipboard command and an accessible confirmation.
    let output = render_inspect(&ctx, &mut app, TALL_SIZE, vec![]);
    let pos = button_center(&rendered_texts(&output), "Copy");
    output.drop_without_applying_deltas();
    let mut clipboard_commands = Vec::new();
    for events in click_events(pos) {
        let output = render_inspect(&ctx, &mut app, TALL_SIZE, events);
        clipboard_commands.extend(output.platform_output.commands.clone());
        output.drop_without_applying_deltas();
    }
    assert!(app.inspect.copy_confirmation.is_some());
    assert!(
        clipboard_commands
            .iter()
            .any(|command| matches!(command, egui::OutputCommand::CopyText(_))),
        "copy action must use clipboard output: {clipboard_commands:?}"
    );

    // Insert edits the editor only and never evaluates or mutates history.
    let submitted_before = app.bridge.submitted_count();
    let entries_before = app.session.entries.len();
    app.inspect_insert_expression(&ctx, "x^2 - 1");
    assert_eq!(app.input, "x^2 - 1");
    assert_eq!(app.session.entries.len(), entries_before);
    assert_eq!(app.bridge.submitted_count(), submitted_before);
}

#[test]
fn inspect_view_renders_markers_and_wraps_across_schemes_and_narrow_sizes() {
    let target = InspectTarget {
        source: "x^3 - 3*x".to_string(),
        variable: "x".to_string(),
    };
    let mut wire = minimal_wire();
    wire.derivative2 = Some("6*x".to_string());
    wire.inflection_points = vec![crate::inspect::InspectPointWire {
        expression: "0".to_string(),
        numeric: Some(0.0),
        y: Some(0.0),
        classification: "inflection point".to_string(),
    }];
    wire.asymptotes = vec![crate::inspect::InspectAsymptoteWire {
        kind: "vertical".to_string(),
        location: "x = 1".to_string(),
        detail: "pole".to_string(),
        numeric: Some(1.0),
    }];
    wire.limits = vec![crate::inspect::InspectLimitWire {
        target: "oo".to_string(),
        direction: String::new(),
        value: "oo".to_string(),
        kind: "infinite".to_string(),
    }];
    for scheme_id in ["dark_laboratory", "white_paper", "high_contrast"] {
        for (layout, size) in [
            (LayoutMode::Desk, egui::vec2(1100.0, 3200.0)),
            (LayoutMode::Rail, egui::vec2(720.0, 3200.0)),
        ] {
            let ctx = egui::Context::default();
            let scheme = crate::app::scheme::scheme_by_id(scheme_id);
            apply_visuals(&ctx, &scheme);
            let mut app = LocalCasApp::test_app(&ctx);
            app.help_open = false;
            app.settings.layout = layout;
            let analysis = crate::inspect::analysis_from_wire(
                &target,
                BackendId::Sage,
                "SageMath",
                &crate::cas::BackendCapabilities::sage(),
                [-5.0, 5.0],
                "0",
                3,
                Some(1),
                1,
                wire.clone(),
            );
            app.inspect = InspectUiState::default();
            app.inspect.open = true;
            app.inspect.analysis = Some(analysis);

            let warm = render_inspect(&ctx, &mut app, size, vec![]);
            warm.drop_without_applying_deltas();
            let output = render_inspect(&ctx, &mut app, size, vec![]);
            let texts = rendered_texts(&output);
            output.drop_without_applying_deltas();
            for heading in [
                "Overview",
                "Alternative and simplified forms",
                "Interactive plot",
                "Derivatives, sign chart & concavity",
                "Taylor / Maclaurin series",
                "Roots and zeroes",
                "Stationary points and extrema",
                "Multivariable analysis",
                "Domain, limits & asymptotes",
                "Monotonicity, symmetry & periodicity",
                "Additional useful analysis",
                "CAS provenance, assumptions & warnings",
            ] {
                assert!(
                    has_text(&texts, heading),
                    "{scheme_id} {layout:?}: missing `{heading}`"
                );
            }
            assert!(
                texts.iter().any(|(text, _)| text.contains("◆")),
                "{scheme_id} {layout:?}: root marker glyph missing"
            );
            assert!(
                texts
                    .iter()
                    .any(|(text, _)| text.contains("Vertical asymptote")),
                "{scheme_id} {layout:?}: vertical asymptote marker missing"
            );
            // No rendered text should spill far beyond the narrow viewport width.
            let max_right = texts
                .iter()
                .map(|(_, rect)| rect.max.x)
                .fold(0.0_f32, f32::max);
            assert!(
                max_right <= size.x + 60.0,
                "{scheme_id} {layout:?}: content spills past narrow width ({max_right} > {})",
                size.x
            );
        }
    }
}

#[test]
fn inspect_controls_validate_inline_and_rerun_explicitly() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    app.inspect.open = true;
    let target = InspectTarget {
        source: "x^2".to_string(),
        variable: "x".to_string(),
    };
    app.inspect.analysis = Some(crate::inspect::analysis_from_wire(
        &target,
        BackendId::Sage,
        "SageMath",
        &crate::cas::BackendCapabilities::sage(),
        [-5.0, 5.0],
        "0",
        3,
        Some(1),
        1,
        minimal_wire(),
    ));
    let submitted_before = app.bridge.submitted_count();
    app.inspect.range_lower_text = "bad".to_string();
    app.apply_inspect_controls();
    assert!(app
        .inspect
        .range_error
        .as_ref()
        .unwrap()
        .message()
        .contains("finite number"));
    assert_eq!(
        app.bridge.submitted_count(),
        submitted_before,
        "invalid controls must not submit"
    );
    app.inspect.range_lower_text = "-2".to_string();
    app.inspect.range_upper_text = "2".to_string();
    app.inspect.taylor_point_text = "x".to_string();
    app.apply_inspect_controls();
    assert!(app
        .inspect
        .series_error
        .as_deref()
        .unwrap()
        .contains("constant expression"));
    assert_eq!(app.bridge.submitted_count(), submitted_before);
    app.inspect.taylor_point_text = "0".to_string();
    app.inspect.taylor_order_text = "5".to_string();
    app.apply_inspect_controls();
    assert!(app.inspect.range_error.is_none());
    assert!(app.inspect.series_error.is_none());
    let analysis = app.inspect.analysis.as_ref().expect("pending analysis");
    assert_eq!(analysis.range, [-2.0, 2.0]);
    assert_eq!(analysis.taylor_order, 5);
    assert_eq!(analysis.status, InspectStatus::Pending);
    assert_eq!(app.bridge.submitted_count(), submitted_before + 1);
}

#[test]
fn inspect_escape_closes_restores_focus_and_backend_switch_clears_stale_view() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    app.open_inspect_target(InspectTarget {
        source: "x^2".to_string(),
        variable: "x".to_string(),
    });
    app.poll_bridge_events();
    assert!(app.inspect.open);
    let escape = egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    ctx.run_ui(raw_input(SIZE, vec![escape]), |_ui| {
        app.handle_global_shortcuts(&ctx);
    })
    .drop_without_applying_deltas();
    assert!(!app.inspect.open, "Escape must close the Inspect view");
    assert!(app.inspect.analysis.is_none());
    assert!(
        app.focus_input,
        "closing Inspect restores editor focus intent"
    );
    assert!(app.inspect_routes.is_empty());

    // Reopen, then switch backends: stale Inspect data must not survive.
    app.open_inspect_target(InspectTarget {
        source: "x^2".to_string(),
        variable: "x".to_string(),
    });
    app.poll_bridge_events();
    assert!(app.inspect.open);
    let (sympy, _control) = BackendHandle::fake(FakeConfig::sympy());
    app.switch_backend(BackendId::SymPy, sympy);
    assert!(!app.inspect.open);
    assert!(app.inspect.analysis.is_none());
    assert!(app.inspect_routes.is_empty());
}

#[test]
fn inspect_results_reuse_bounded_memory_cache_until_session_invalidation() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    let (handle, control) =
        BackendHandle::fake(FakeConfig::sage().with_behavior(FakeBehavior::manual(
            |_request: &BackendRequest| Ok(ok_inspect_result(Some(minimal_wire()))),
        )));
    app.bridge = handle;
    app.status = crate::cas::BackendStatus::Ready {
        version: "10.10".to_string(),
    };
    let target = InspectTarget {
        source: "x^2".to_string(),
        variable: "x".to_string(),
    };
    app.open_inspect_target(target.clone());
    assert_eq!(app.bridge.submitted_count(), 1);
    assert!(control.complete_running(Ok(ok_inspect_result(Some(minimal_wire())))));
    app.poll_bridge_events();
    assert_eq!(
        app.inspect.analysis.as_ref().map(|a| &a.status),
        Some(&InspectStatus::Ready)
    );
    app.close_inspect(&ctx);
    let submitted = app.bridge.submitted_count();
    app.open_inspect_target(target.clone());
    assert_eq!(
        app.bridge.submitted_count(),
        submitted,
        "identical completed Inspect target must reuse the memory cache"
    );
    assert_eq!(
        app.inspect.analysis.as_ref().map(|a| &a.status),
        Some(&InspectStatus::Ready)
    );
    app.invalidate_result_cache();
    app.open_inspect_target(target);
    assert_eq!(
        app.bridge.submitted_count(),
        submitted + 1,
        "session invalidation must clear the Inspect cache"
    );
    assert_eq!(
        app.inspect.analysis.as_ref().map(|a| &a.status),
        Some(&InspectStatus::Pending)
    );
}

#[test]
fn inspect_ui_shows_per_result_provenance_and_explicit_not_computed_gaps() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    let target = InspectTarget {
        source: "x^2".to_string(),
        variable: "x".to_string(),
    };
    let mut wire = minimal_wire();
    wire.gaps = vec!["Plot overlays are not computed in Inspect.".to_string()];
    wire.definite_integral = Some("1.5 on [0, 1]".to_string());
    let analysis = crate::inspect::analysis_from_wire(
        &target,
        BackendId::Sage,
        "SageMath",
        &crate::cas::BackendCapabilities::sage(),
        [-5.0, 5.0],
        "0",
        3,
        Some(1),
        1,
        wire,
    );
    app.inspect = InspectUiState::default();
    app.inspect.open = true;
    app.inspect.analysis = Some(analysis);
    let warm = render_inspect(&ctx, &mut app, TALL_SIZE, vec![]);
    warm.drop_without_applying_deltas();
    let output = render_inspect(&ctx, &mut app, TALL_SIZE, vec![]);
    let texts = rendered_texts(&output);
    output.drop_without_applying_deltas();
    let joined = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(joined.contains("Per-result provenance"), "texts: {joined}");
    assert!(
        joined.contains("Not computed: Plot overlays are not computed in Inspect."),
        "texts: {joined}"
    );
    assert!(
        joined.contains("Definite integral") && joined.contains("Provenance: numeric"),
        "texts: {joined}"
    );
}

#[test]
fn inspect_plot_window_reuses_shared_controls_and_raises_existing_viewport() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    let target = InspectTarget {
        source: "x^2".to_string(),
        variable: "x".to_string(),
    };
    let analysis = crate::inspect::analysis_from_wire(
        &target,
        BackendId::Sage,
        "SageMath",
        &crate::cas::BackendCapabilities::sage(),
        [-5.0, 5.0],
        "0",
        3,
        Some(1),
        1,
        minimal_wire(),
    );
    app.inspect = InspectUiState::default();
    app.inspect.open = true;
    app.inspect.analysis = Some(analysis);
    app.inspect.full_plot_open = true;
    app.inspect.full_plot_raise = true;
    let warm = render_inspect(&ctx, &mut app, SIZE, vec![]);
    warm.drop_without_applying_deltas();
    assert!(
        !app.inspect.full_plot_raise,
        "raising an already-open plot window is consumed on render"
    );
    let output = render_inspect(&ctx, &mut app, TALL_SIZE, vec![]);
    let texts = rendered_texts(&output);
    output.drop_without_applying_deltas();
    let joined = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    for needle in [
        "Plot variable: x",
        "Reset range",
        "Update range",
        "Reset view",
        "Auto-fit",
        "Equal aspect",
        "Grid",
        "Copy CSV",
        "Copy summary",
    ] {
        assert!(
            joined.contains(needle),
            "full Inspect plot window missing shared control `{needle}`; texts: {joined}"
        );
    }
    app.inspect.full_plot_open = false;
}

#[test]
fn inspect_math_typesets_parseable_formulas_and_falls_back_for_unparseable_text() {
    let ctx = egui::Context::default();
    let scheme = crate::app::scheme::default_scheme();
    let style = crate::app::scheme::math_style(&scheme, ctx.pixels_per_point());
    let mut renderer = crate::render::MathRenderer::new(&ctx);

    let parseable = "x^2 - 1";
    let unparseable = "unparseable formula marker (( with words";
    let latex = super::InspectMath::formula_latex(parseable, None)
        .expect("parseable formula should produce LaTeX");
    assert!(!latex.trim().is_empty());
    assert!(
        super::InspectMath::formula_latex(unparseable, None).is_none(),
        "unparseable formula must not be typeset"
    );
    assert!(super::InspectMath::formula_latex("", None).is_none());
    assert!(super::InspectMath::formula_latex("   ", None).is_none());

    wait_for_math_latex(&ctx, &mut renderer, &latex, &style);
    let narrow = egui::vec2(180.0, 220.0);
    let output = ctx.run_ui(raw_input(narrow, vec![]), |ui| {
        let mut math = super::InspectMath::new(&mut renderer, style.clone());
        math.formula(ui, parseable, None);
    });
    let texts = rendered_texts(&output);
    let images = rendered_image_rects(&output);
    output.drop_without_applying_deltas();
    assert!(
        !has_text(&texts, "Typesetting…"),
        "ready math must not show the typesetting placeholder"
    );
    assert!(
        !images.is_empty(),
        "parseable Inspect formula should render as a typeset image"
    );
    assert!(
        !texts.iter().any(|(text, _)| text == parseable),
        "parseable Inspect formula should not render as monospace fallback text"
    );
    assert!(
        images
            .iter()
            .all(|rect| rect.max.x <= narrow.x + 1.0 && rect.width() <= narrow.x),
        "typeset image overflowed the narrow width: {images:?}"
    );

    let output = ctx.run_ui(raw_input(narrow, vec![]), |ui| {
        let mut math = super::InspectMath::new(&mut renderer, style.clone());
        math.formula(ui, unparseable, None);
    });
    let texts = rendered_texts(&output);
    let images = rendered_image_rects(&output);
    output.drop_without_applying_deltas();
    assert!(
        images.is_empty(),
        "unparseable Inspect formula must not render an image"
    );
    assert!(
        texts
            .iter()
            .any(|(text, _)| text.contains("unparseable formula marker")),
        "unparseable Inspect formula should fall back to raw text; texts: {texts:?}"
    );
    assert!(
        texts.iter().all(|(_, rect)| rect.max.x <= narrow.x + 1.0),
        "unparseable fallback text overflowed the narrow width: {texts:?}"
    );
}

#[test]
fn inspect_narrow_window_renders_typeset_and_unparseable_formulas_without_overflow() {
    let ctx = egui::Context::default();
    let scheme = crate::app::scheme::default_scheme();
    apply_visuals(&ctx, &scheme);
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    let target = InspectTarget {
        source: "x^3 - 3*x + 2".to_string(),
        variable: "x".to_string(),
    };
    let unparseable = "unparseable formula (( marker with enough words to wrap in a narrow window";
    let mut wire = minimal_wire();
    wire.forms.push(InspectFormWire {
        kind: "expanded".to_string(),
        label: "Unparseable form".to_string(),
        expression: unparseable.to_string(),
        preferred: false,
        caveat: Some("kept visible for review".to_string()),
        status: "ok".to_string(),
        reason: None,
    });
    let analysis = crate::inspect::analysis_from_wire(
        &target,
        BackendId::Sage,
        "SageMath",
        &crate::cas::BackendCapabilities::sage(),
        [-5.0, 5.0],
        "0",
        3,
        Some(1),
        1,
        wire,
    );
    app.inspect = InspectUiState::default();
    app.inspect.open = true;
    app.inspect.analysis = Some(analysis);
    let math_style = crate::app::scheme::math_style(&scheme, ctx.pixels_per_point());
    let header_latex = super::InspectMath::formula_latex(&target.source, None)
        .expect("target expression should typeset");
    wait_for_math_latex(&ctx, &mut app.renderer, &header_latex, &math_style);
    let simplified_latex =
        super::InspectMath::formula_latex("x^2", None).expect("simplified form should typeset");
    wait_for_math_latex(&ctx, &mut app.renderer, &simplified_latex, &math_style);

    let size = egui::vec2(420.0, 2400.0);
    let warm = render_inspect(&ctx, &mut app, size, vec![]);
    warm.drop_without_applying_deltas();
    let output = render_inspect(&ctx, &mut app, size, vec![]);
    let texts = rendered_texts(&output);
    let images = rendered_image_rects(&output);
    output.drop_without_applying_deltas();

    assert!(has_text(&texts, "Overview"));
    assert!(has_text(&texts, "Unparseable form"));
    assert!(
        texts
            .iter()
            .any(|(text, _)| text.contains("unparseable formula (( marker")),
        "unparseable form should remain visible as monospace text; texts: {:?}",
        texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
    );
    assert!(
        !images.is_empty(),
        "parseable Inspect formulas should render as typeset images"
    );
    let max_right = texts
        .iter()
        .map(|(_, rect)| rect.max.x)
        .chain(images.iter().map(|rect| rect.max.x))
        .fold(0.0_f32, f32::max);
    assert!(
        max_right <= size.x + 60.0,
        "narrow Inspect window content overflowed ({max_right} > {}): texts: {:?}",
        size.x + 60.0,
        texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
    );
}
