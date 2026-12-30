use super::*;
use crate::app::scheme::{all_schemes, scheme_by_id};
use crate::app::state::LayoutMode;
use crate::plot::{
    plot_spec_from_input, OpenOutcome, PlotData, PlotOpenRequest, PlotPoint, PlotSeries, PlotSpec,
};

const TEST_SIZE: egui::Vec2 = egui::Vec2::new(1100.0, 820.0);

fn spec(input: &str) -> PlotSpec {
    plot_spec_from_input(input, &[]).expect("fixture spec")
}

fn series(label: &str, points: &[(f64, f64)]) -> PlotSeries {
    PlotSeries::new(
        label,
        label,
        points.iter().map(|&(x, y)| PlotPoint { x, y }).collect(),
    )
}

fn open_fixture(
    windows: &mut PlotWindows,
    entry_id: u64,
    input: &str,
    data: PlotData,
) -> OpenOutcome {
    windows
        .open(PlotOpenRequest::new(entry_id, spec(input), Some(data)))
        .expect("open plot window")
}

fn single_fixture(entry_id: u64) -> PlotWindows {
    let mut windows = PlotWindows::new();
    open_fixture(
        &mut windows,
        entry_id,
        "plot(a*x, x=-2..2)",
        PlotData::new(
            "x",
            Some([-2.0, 2.0]),
            vec![series("a*x", &[(-2.0, -2.0), (0.0, 0.0), (2.0, 2.0)])],
        ),
    );
    windows
}

fn multi_fixture(entry_id: u64) -> PlotWindows {
    let mut windows = PlotWindows::new();
    open_fixture(
        &mut windows,
        entry_id,
        "plot([sin(x), cos(x)], x=-2..2)",
        PlotData::new(
            "x",
            Some([-2.0, 2.0]),
            vec![
                series("sin(x)", &[(-2.0, -0.9), (0.0, 0.0), (2.0, 0.9)]),
                series("cos(x)", &[(-2.0, -0.4), (0.0, 1.0), (2.0, -0.4)]),
            ],
        ),
    );
    windows
}

fn parameterized_multi_fixture(entry_id: u64) -> PlotWindows {
    let mut windows = PlotWindows::new();
    open_fixture(
        &mut windows,
        entry_id,
        "plot([a*sin(x), cos(x)], x=-2..2)",
        PlotData::new(
            "x",
            Some([-2.0, 2.0]),
            vec![
                series("a*sin(x)", &[(-2.0, -0.9), (0.0, 0.0), (2.0, 0.9)]),
                series("cos(x)", &[(-2.0, -0.4), (0.0, 1.0), (2.0, -0.4)]),
            ],
        ),
    );
    windows
}

#[derive(Default)]
struct RenderedShapes {
    texts: Vec<(String, egui::Rect)>,
    line_colors: Vec<(egui::Color32, f32)>,
    fills: Vec<(egui::Rect, egui::Color32)>,
    strokes: Vec<(egui::Rect, egui::Color32)>,
}

fn collect_shape(shape: &egui::Shape, out: &mut RenderedShapes) {
    match shape {
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_shape(shape, out);
            }
        }
        egui::Shape::Text(text) => {
            out.texts
                .push((text.galley.text().to_string(), text.visual_bounding_rect()));
        }
        egui::Shape::Path(path) => {
            if let egui::epaint::ColorMode::Solid(color) = path.stroke.color {
                out.line_colors.push((color, path.stroke.width));
            }
        }
        egui::Shape::LineSegment { stroke, .. } => {
            out.line_colors.push((stroke.color, stroke.width));
        }
        egui::Shape::Rect(rect) => {
            out.fills.push((rect.rect, rect.fill));
            out.strokes.push((rect.rect, rect.stroke.color));
        }
        _ => {}
    }
}

fn rendered_shapes(output: &egui::FullOutput) -> RenderedShapes {
    let mut report = RenderedShapes::default();
    for clipped in &output.shapes {
        collect_shape(&clipped.shape, &mut report);
    }
    report
}

fn text_rect(output: &egui::FullOutput, label: &str) -> egui::Rect {
    rendered_shapes(output)
        .texts
        .into_iter()
        .find_map(|(text, rect)| (text == label).then_some(rect))
        .unwrap_or_else(|| panic!("missing rendered text `{label}`"))
}

fn has_text(output: &egui::FullOutput, needle: &str) -> bool {
    rendered_shapes(output)
        .texts
        .iter()
        .any(|(text, _)| text.contains(needle))
}

fn pointer_click_events(pos: egui::Pos2) -> [Vec<egui::Event>; 4] {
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

fn render(
    ctx: &egui::Context,
    windows: &mut PlotWindows,
    scheme: &ColorScheme,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    render_plot_windows_test_frame(ctx, windows, scheme, LayoutMode::Desk, TEST_SIZE, events)
}

fn warm_render(
    ctx: &egui::Context,
    windows: &mut PlotWindows,
    scheme: &ColorScheme,
) -> egui::FullOutput {
    render(ctx, windows, scheme, vec![]).drop_without_applying_deltas();
    render(ctx, windows, scheme, vec![])
}

fn click_text(
    ctx: &egui::Context,
    windows: &mut PlotWindows,
    scheme: &ColorScheme,
    label: &str,
) -> Vec<egui::OutputCommand> {
    let probe = render(ctx, windows, scheme, vec![]);
    let rect = text_rect(&probe, label);
    probe.drop_without_applying_deltas();
    let mut commands = Vec::new();
    for events in pointer_click_events(rect.center()) {
        let output = render(ctx, windows, scheme, events);
        commands.extend(output.platform_output.commands.clone());
        output.drop_without_applying_deltas();
    }
    commands
}

fn accesskit_labels(output: &egui::FullOutput) -> Vec<(egui::accesskit::Role, String)> {
    output
        .platform_output
        .accesskit_update
        .as_ref()
        .expect("accesskit update")
        .nodes
        .iter()
        .filter_map(|(_, node)| node.label().map(|label| (node.role(), label.to_string())))
        .collect()
}

fn find_node_id(
    output: &egui::FullOutput,
    role: egui::accesskit::Role,
    label_contains: &str,
) -> egui::accesskit::NodeId {
    output
        .platform_output
        .accesskit_update
        .as_ref()
        .expect("accesskit update")
        .nodes
        .iter()
        .find_map(|(id, node)| {
            (node.role() == role
                && node
                    .label()
                    .is_some_and(|label| label.contains(label_contains)))
            .then_some(*id)
        })
        .unwrap_or_else(|| {
            let labels: Vec<_> = accesskit_labels(output);
            panic!("missing {role:?} containing `{label_contains}`; labels: {labels:?}")
        })
}

fn focus_request(node_id: egui::accesskit::NodeId) -> egui::Event {
    egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::Focus,
        target_tree: egui::accesskit::TreeId::ROOT,
        target_node: node_id,
        data: None,
    })
}

fn key_press(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn renders_single_and_multi_series_with_labels_and_controls() {
    let ctx = egui::Context::default();
    let scheme = scheme_by_id("dark_laboratory");

    let mut windows = single_fixture(1);
    let _ = warm_render(&ctx, &mut windows, &scheme);
    let output = render(&ctx, &mut windows, &scheme, vec![]);
    for expected in [
        "plot(a*x, x=-2..2) (a = 1)",
        "a*x",
        "Reset view",
        "Auto-fit",
        "Equal aspect",
        "Grid",
        "Copy summary",
        "Copy CSV",
        "Close window",
        "a",
        "x",
        "y",
    ] {
        assert!(
            has_text(&output, expected),
            "missing `{expected}`; texts: {:?}",
            rendered_shapes(&output).texts
        );
    }
    let shapes = rendered_shapes(&output);
    assert!(
        shapes
            .line_colors
            .iter()
            .any(|(color, _)| *color == curve_color(&scheme, 0)),
        "single series curve color missing: {:?}",
        shapes.line_colors
    );
    assert!(
        shapes
            .fills
            .iter()
            .any(|(_, fill)| *fill == color32(scheme.plot.background)),
        "plot background fill missing"
    );
    output.drop_without_applying_deltas();

    let mut multi = multi_fixture(2);
    let _ = warm_render(&ctx, &mut multi, &scheme);
    let output = render(&ctx, &mut multi, &scheme, vec![]);
    let shapes = rendered_shapes(&output);
    for (index, label) in [(0, "sin(x)"), (1, "cos(x)")] {
        assert!(has_text(&output, label), "missing series label `{label}`");
        assert!(
            shapes
                .line_colors
                .iter()
                .any(|(color, _)| *color == curve_color(&scheme, index)),
            "series {index} color missing"
        );
    }
    assert!(
        !has_text(&output, "All series hidden"),
        "hint must not render while a series is visible"
    );
    output.drop_without_applying_deltas();

    // Hiding every series shows a readable non-color-only indication.
    multi.set_series_visible(2, 0, false).unwrap();
    multi.set_series_visible(2, 1, false).unwrap();
    let output = render(&ctx, &mut multi, &scheme, vec![]);
    assert!(has_text(
        &output,
        "All series hidden — enable a series to view it."
    ));
    let shapes = rendered_shapes(&output);
    assert!(
        !shapes.line_colors.iter().any(|(color, _)| {
            *color == curve_color(&scheme, 0) || *color == curve_color(&scheme, 1)
        }),
        "hidden series must not draw curves"
    );
    output.drop_without_applying_deltas();
    multi.set_series_visible(2, 0, true).unwrap();
    let output = render(&ctx, &mut multi, &scheme, vec![]);
    assert!(
        !has_text(&output, "All series hidden"),
        "hint must clear once a series is enabled"
    );
    output.drop_without_applying_deltas();
}

#[test]
fn renders_across_all_schemes_and_layouts_with_live_scheme_styles() {
    let ctx = egui::Context::default();
    let mut windows = single_fixture(1);
    let first_bounds = windows.get(1).unwrap().view.bounds;
    let _ = warm_render(&ctx, &mut windows, &scheme_by_id("dark_laboratory"));
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        for scheme in all_schemes() {
            let output = render_plot_windows_test_frame(
                &ctx,
                &mut windows,
                scheme,
                layout,
                TEST_SIZE,
                vec![],
            );
            let shapes = rendered_shapes(&output);
            assert!(
                shapes
                    .fills
                    .iter()
                    .any(|(_, fill)| *fill == color32(scheme.plot.background)),
                "scheme {} missing plot background",
                scheme.id
            );
            assert!(
                shapes
                    .fills
                    .iter()
                    .any(|(_, fill)| *fill == color32(scheme.ui.background)),
                "scheme {} missing window background",
                scheme.id
            );
            assert!(
                shapes
                    .fills
                    .iter()
                    .any(|(_, fill)| *fill == color32(scheme.ui.surface)),
                "scheme {} missing themed control surface",
                scheme.id
            );
            assert!(
                shapes
                    .line_colors
                    .iter()
                    .any(|(color, _)| *color == curve_color(scheme, 0)),
                "scheme {} missing curve color",
                scheme.id
            );
            assert!(
                shapes
                    .line_colors
                    .iter()
                    .any(|(color, _)| *color == color32(scheme.plot.axes)),
                "scheme {} missing axes color",
                scheme.id
            );
            assert!(has_text(&output, "plot(a*x, x=-2..2) (a = 1)"));
            assert!(has_text(&output, "Reset view"));
            output.drop_without_applying_deltas();
        }
    }
    // Live scheme drawing does not mutate pure window state.
    assert_eq!(windows.get(1).unwrap().view.bounds, first_bounds);
}

#[test]
fn curve_color_falls_back_deterministically_when_ramp_is_empty() {
    let palette = PlotPalette {
        background: [255, 255, 255],
        grid: [200, 200, 200],
        grid_width: 1,
        axes: [0, 0, 0],
        axes_width: 2,
        axes_label: [0, 0, 0],
        tick_label: [0, 0, 0],
        curve_ramp: &[],
    };
    let first: Vec<_> = (0..8)
        .map(|index| curve_color_from_palette(&palette, index))
        .collect();
    let second: Vec<_> = (0..8)
        .map(|index| curve_color_from_palette(&palette, index))
        .collect();
    assert_eq!(first, second);
    assert_eq!(
        curve_color_from_palette(&palette, 8),
        curve_color_from_palette(&palette, 0)
    );
}

#[test]
fn controls_navigation_toggles_visibility_and_reset_view() {
    let ctx = egui::Context::default();
    let scheme = scheme_by_id("white_paper");
    let mut windows = multi_fixture(3);
    let _ = warm_render(&ctx, &mut windows, &scheme);

    // Grid toggle.
    click_text(&ctx, &mut windows, &scheme, "Grid");
    assert!(!windows.get(3).unwrap().view.grid);
    click_text(&ctx, &mut windows, &scheme, "Grid");
    assert!(windows.get(3).unwrap().view.grid);

    // Equal aspect toggle.
    click_text(&ctx, &mut windows, &scheme, "Equal aspect");
    assert!(windows.get(3).unwrap().view.equal_aspect);
    click_text(&ctx, &mut windows, &scheme, "Equal aspect");
    assert!(!windows.get(3).unwrap().view.equal_aspect);

    // Auto-fit off/on and Reset view.
    click_text(&ctx, &mut windows, &scheme, "Auto-fit");
    assert!(!windows.get(3).unwrap().view.auto_fit);
    let custom = PlotBounds::new(-1.0, 1.0, -0.5, 0.5).unwrap();
    windows.set_view_bounds(3, custom).unwrap();
    assert_eq!(windows.get(3).unwrap().view.bounds, Some(custom));
    click_text(&ctx, &mut windows, &scheme, "Reset view");
    let reset = windows.get(3).unwrap();
    assert!(reset.view.auto_fit);
    assert_eq!(
        reset.view.bounds,
        PlotBounds::from_data(reset.last_valid_data.as_ref().unwrap())
    );

    // Toggle off auto-fit then re-enable it.
    click_text(&ctx, &mut windows, &scheme, "Auto-fit");
    assert!(!windows.get(3).unwrap().view.auto_fit);
    windows
        .set_view_bounds(3, PlotBounds::new(-9.0, 9.0, -9.0, 9.0).unwrap())
        .unwrap();
    click_text(&ctx, &mut windows, &scheme, "Auto-fit");
    let window = windows.get(3).unwrap();
    assert!(window.view.auto_fit);
    assert_eq!(
        window.view.bounds,
        PlotBounds::from_data(window.last_valid_data.as_ref().unwrap())
    );

    // Series visibility checkbox toggles only that series and does not resample.
    let generation = windows.get(3).unwrap().generation;
    click_text(&ctx, &mut windows, &scheme, "sin(x)");
    assert_eq!(windows.get(3).unwrap().series_visibility, vec![false, true]);
    assert_eq!(windows.get(3).unwrap().generation, generation);
    let output = render(&ctx, &mut windows, &scheme, vec![]);
    let shapes = rendered_shapes(&output);
    assert!(!shapes
        .line_colors
        .iter()
        .any(|(color, _)| *color == curve_color(&scheme, 0)));
    assert!(shapes
        .line_colors
        .iter()
        .any(|(color, _)| *color == curve_color(&scheme, 1)));
    output.drop_without_applying_deltas();
    click_text(&ctx, &mut windows, &scheme, "sin(x)");
    assert_eq!(windows.get(3).unwrap().series_visibility, vec![true, true]);
}

#[test]
fn parameter_slider_text_validation_and_reset_ui() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let scheme = scheme_by_id("dark_laboratory");
    let mut windows = single_fixture(4);
    let _ = warm_render(&ctx, &mut windows, &scheme);
    let output = render(&ctx, &mut windows, &scheme, vec![]);
    assert!(has_text(&output, "a"), "parameter label missing");
    assert!(has_text(&output, "Reset a"), "per-parameter reset missing");

    // Invalid numeric text marks inline error and keeps last valid curve.
    windows
        .set_parameter_text(4, "a", "abc", 50)
        .expect("set text");
    let error = windows.get(4).unwrap().parameter_error("a");
    assert_eq!(error, Some(crate::plot::ParameterValueError::InvalidNumber));
    let output = render(&ctx, &mut windows, &scheme, vec![]);
    assert!(has_text(&output, "enter a valid number"));
    let shapes = rendered_shapes(&output);
    assert!(
        shapes
            .strokes
            .iter()
            .any(|(_, color)| *color == ctx.global_style().visuals.error_fg_color),
        "validation frame must use the scheme error color"
    );
    assert!(shapes
        .line_colors
        .iter()
        .any(|(color, _)| *color == curve_color(&scheme, 0)));
    output.drop_without_applying_deltas();

    // Out-of-range numeric value expands the slider bounds and clears the error.
    windows
        .set_parameter_text(4, "a", "12.5", 60)
        .expect("set valid text");
    assert_eq!(windows.get(4).unwrap().spec.parameters[0].value, 12.5);
    assert_eq!(windows.get(4).unwrap().parameter_error("a"), None);
    let output = render(&ctx, &mut windows, &scheme, vec![]);
    assert!(!has_text(&output, "enter a valid number"));
    output.drop_without_applying_deltas();

    // Per-parameter reset restores default text/value.
    click_text(&ctx, &mut windows, &scheme, "Reset a");
    let window = windows.get(4).unwrap();
    assert_eq!(window.spec.parameters[0].value, 1.0);
    assert_eq!(window.parameter_text("a"), Some("1"));
    assert_eq!(window.parameter_error("a"), None);
}

#[test]
fn slider_keyboard_and_text_input_are_focusable() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    let scheme = scheme_by_id("dark_laboratory");
    let mut windows = single_fixture(5);
    let _ = warm_render(&ctx, &mut windows, &scheme);

    let output = render(&ctx, &mut windows, &scheme, vec![]);
    let slider_id = find_node_id(&output, egui::accesskit::Role::Slider, "Parameter a slider");
    let input_id = find_node_id(
        &output,
        egui::accesskit::Role::TextInput,
        "Parameter a numeric value",
    );
    let slider_node = output
        .platform_output
        .accesskit_update
        .as_ref()
        .unwrap()
        .nodes
        .iter()
        .find_map(|(id, node)| (*id == slider_id).then_some(node))
        .unwrap();
    assert!(slider_node.supports_action(egui::accesskit::Action::Focus));
    assert!(slider_node.supports_action(egui::accesskit::Action::Increment));
    assert!(slider_node.supports_action(egui::accesskit::Action::Decrement));
    let input_node = output
        .platform_output
        .accesskit_update
        .as_ref()
        .unwrap()
        .nodes
        .iter()
        .find_map(|(id, node)| (*id == input_id).then_some(node))
        .unwrap();
    assert!(input_node.supports_action(egui::accesskit::Action::Focus));
    output.drop_without_applying_deltas();

    // Focus the slider and press ArrowRight to step by 0.1.
    let output = render(&ctx, &mut windows, &scheme, vec![focus_request(slider_id)]);
    output.drop_without_applying_deltas();
    let output = render(
        &ctx,
        &mut windows,
        &scheme,
        vec![key_press(egui::Key::ArrowRight)],
    );
    output.drop_without_applying_deltas();
    render(&ctx, &mut windows, &scheme, vec![]).drop_without_applying_deltas();
    let value = windows.get(5).unwrap().spec.parameters[0].value;
    assert!(
        (value - 1.1).abs() < 1e-9,
        "ArrowRight should step parameter value to 1.1, got {value}"
    );

    // Focus numeric input and type an invalid suffix.
    let output = render(&ctx, &mut windows, &scheme, vec![]);
    let input_id = find_node_id(
        &output,
        egui::accesskit::Role::TextInput,
        "Parameter a numeric value",
    );
    output.drop_without_applying_deltas();
    let output = render(&ctx, &mut windows, &scheme, vec![focus_request(input_id)]);
    output.drop_without_applying_deltas();
    let output = render(
        &ctx,
        &mut windows,
        &scheme,
        vec![egui::Event::Text("x".to_string())],
    );
    output.drop_without_applying_deltas();
    let window = windows.get(5).unwrap();
    assert!(
        window.parameter_error("a").is_some(),
        "invalid typed text should set inline error; draft {:?}",
        window.parameter_text("a")
    );
    assert_eq!(window.spec.parameters[0].value, value);
}

#[test]
fn pending_error_retry_reset_and_legacy_png_fallback_ui() {
    let ctx = egui::Context::default();
    let scheme = scheme_by_id("dark_laboratory");
    let mut windows = PlotWindows::new();
    let fallback = PngFallbackStatus::ready("/tmp/localcas-legacy.png");
    windows
        .open(
            PlotOpenRequest::new(
                6,
                spec("plot(a*x, x=-2..2)"),
                Some(PlotData::new(
                    "x",
                    Some([-2.0, 2.0]),
                    vec![series("a*x", &[(-2.0, -2.0), (0.0, 0.0), (2.0, 2.0)])],
                )),
            )
            .with_png_fallback(fallback),
        )
        .unwrap();
    let _ = warm_render(&ctx, &mut windows, &scheme);

    // Pending indicator while a valid parameter edit awaits debounce.
    windows.set_parameter_text(6, "a", "2", 0).unwrap();
    let output = render(&ctx, &mut windows, &scheme, vec![]);
    assert!(has_text(&output, "Pending"));
    assert!(has_text(&output, "Legacy PNG fallback"));
    assert!(has_text(&output, "/tmp/localcas-legacy.png"));
    output.drop_without_applying_deltas();

    let request = windows.begin_resample(6, 200).expect("due resample");
    assert_eq!(
        windows.apply_resample_error(6, request.generation, "parameter a broke plot"),
        crate::plot::ResampleApplyOutcome::Failed
    );
    let output = render(&ctx, &mut windows, &scheme, vec![]);
    assert!(has_text(&output, "Plot error: parameter a broke plot"));
    for control in ["Retry", "Reset", "Reset view", "Grid"] {
        assert!(
            has_text(&output, control),
            "missing `{control}` in error UI"
        );
    }
    let shapes = rendered_shapes(&output);
    assert!(
        !shapes
            .line_colors
            .iter()
            .any(|(color, _)| *color == curve_color(&scheme, 0)),
        "error must hide the stale curve"
    );
    output.drop_without_applying_deltas();

    // Retry schedules a new resample.
    click_text(&ctx, &mut windows, &scheme, "Retry");
    assert!(windows.get(6).unwrap().is_pending());

    // Reset restores defaults and view; unavailable fallback message is shown.
    windows
        .get_mut(6)
        .unwrap()
        .set_png_fallback(Some(PngFallbackStatus::unavailable("legacy PNG missing")));
    render(&ctx, &mut windows, &scheme, vec![]).drop_without_applying_deltas();
    click_text(&ctx, &mut windows, &scheme, "Reset");
    let window = windows.get(6).unwrap();
    assert_eq!(window.spec.parameters[0].value, 1.0);
    assert!(window.view.auto_fit);
    let output = render(&ctx, &mut windows, &scheme, vec![]);
    assert!(has_text(&output, "legacy PNG missing"));
    output.drop_without_applying_deltas();
}

#[test]
fn copy_actions_are_clipboard_only_and_respect_series_visibility() {
    let ctx = egui::Context::default();
    let scheme = scheme_by_id("white_paper");
    let mut windows = PlotWindows::new();
    windows
        .open(
            PlotOpenRequest::new(
                7,
                spec("plot([sin(x), cos(x)], x=-2..2)"),
                Some(PlotData::new(
                    "x",
                    Some([-2.0, 2.0]),
                    vec![
                        series("sin(x)", &[(-2.0, -0.9), (0.0, 0.0), (2.0, 0.9)]),
                        series("cos(x)", &[(-2.0, -0.4), (0.0, 1.0), (2.0, -0.4)]),
                    ],
                )),
            )
            .with_png_fallback(PngFallbackStatus::ready("/tmp/localcas-copy.png")),
        )
        .unwrap();
    let _ = warm_render(&ctx, &mut windows, &scheme);
    let before = windows.get(7).unwrap().clone();
    windows.set_series_visible(7, 0, false).unwrap();
    let after_toggle = windows.get(7).unwrap().clone();

    let commands = click_text(&ctx, &mut windows, &scheme, "Copy summary");
    assert!(commands.iter().any(|command| matches!(
        command,
        egui::OutputCommand::CopyText(text)
            if text == "plot([sin(x), cos(x)], x=-2..2)"
    )));

    let commands = click_text(&ctx, &mut windows, &scheme, "Copy CSV");
    let csv = commands
        .iter()
        .find_map(|command| match command {
            egui::OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        })
        .expect("CSV copy command");
    assert!(csv.starts_with("series,x,y\n"));
    assert!(csv.contains("cos(x),-2,-0.4"));
    assert!(
        !csv.contains("sin(x)"),
        "hidden series omitted from CSV: {csv}"
    );

    let commands = click_text(&ctx, &mut windows, &scheme, "Copy PNG fallback");
    assert!(commands.iter().any(|command| matches!(
        command,
        egui::OutputCommand::CopyText(text) if text == "/tmp/localcas-copy.png"
    )));

    // Copying mutates no window state and never resamples.
    assert_eq!(windows.get(7).unwrap().generation, after_toggle.generation);
    assert_eq!(
        windows.get(7).unwrap().series_visibility,
        after_toggle.series_visibility
    );
    assert_eq!(
        windows.get(7).unwrap().last_valid_data,
        after_toggle.last_valid_data
    );
    assert_eq!(before.view, after_toggle.view);
    assert!(!windows.get(7).unwrap().is_pending());
}

#[test]
fn accessibility_labels_focus_states_and_keyboard_toggle() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    let scheme = scheme_by_id("high_contrast");
    let mut windows = parameterized_multi_fixture(8);
    let _ = warm_render(&ctx, &mut windows, &scheme);
    let output = render(&ctx, &mut windows, &scheme, vec![]);
    let labels = accesskit_labels(&output);
    for expected in [
        "Close window",
        "Reset view",
        "Auto-fit",
        "Equal aspect",
        "Grid",
        "Copy summary",
        "Copy CSV",
        "Reset all parameters",
        "Plot x lower bound",
        "Plot x upper bound",
        "a*sin(x)",
        "cos(x)",
    ] {
        assert!(
            labels.iter().any(|(_, label)| label.as_str() == expected),
            "missing accessible label `{expected}`; labels: {labels:?}"
        );
    }
    let update = output
        .platform_output
        .accesskit_update
        .as_ref()
        .expect("accesskit");
    let button = update.nodes.iter().find_map(|(_, node)| {
        (node.role() == egui::accesskit::Role::Button && node.label() == Some("Reset view"))
            .then_some(node)
    });
    let button = button.expect("Reset view button node");
    assert!(button.supports_action(egui::accesskit::Action::Focus));
    assert!(button.supports_action(egui::accesskit::Action::Click));

    let checkbox_id = find_node_id(&output, egui::accesskit::Role::CheckBox, "a*sin(x)");
    let checkbox_node = update
        .nodes
        .iter()
        .find_map(|(id, node)| (*id == checkbox_id).then_some(node))
        .unwrap();
    assert_eq!(
        checkbox_node.toggled(),
        Some(egui::accesskit::Toggled::True)
    );
    assert!(checkbox_node.supports_action(egui::accesskit::Action::Focus));
    let slider_id = find_node_id(&output, egui::accesskit::Role::Slider, "Parameter");
    let text_input_id = find_node_id(&output, egui::accesskit::Role::TextInput, "Parameter");
    assert_ne!(slider_id, text_input_id);
    output.drop_without_applying_deltas();

    // Focus first series checkbox and toggle with Space.
    let output = render(
        &ctx,
        &mut windows,
        &scheme,
        vec![focus_request(checkbox_id)],
    );
    output.drop_without_applying_deltas();
    let output = render(
        &ctx,
        &mut windows,
        &scheme,
        vec![key_press(egui::Key::Space)],
    );
    output.drop_without_applying_deltas();
    render(&ctx, &mut windows, &scheme, vec![]).drop_without_applying_deltas();
    assert_eq!(windows.get(8).unwrap().series_visibility, vec![false, true]);

    let output = render(&ctx, &mut windows, &scheme, vec![]);
    let update = output
        .platform_output
        .accesskit_update
        .as_ref()
        .expect("accesskit");
    let checkbox_node = update
        .nodes
        .iter()
        .find_map(|(id, node)| (*id == checkbox_id).then_some(node))
        .unwrap();
    assert_eq!(
        checkbox_node.toggled(),
        Some(egui::accesskit::Toggled::False),
        "hidden series must expose toggled off state"
    );
}

#[test]
fn multiple_windows_stay_independent_and_close_requested_cleans_up() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let scheme = scheme_by_id("dark_laboratory");
    let mut windows = multi_fixture(9);
    let _ = warm_render(&ctx, &mut windows, &scheme);
    let other_id = 10;
    open_fixture(
        &mut windows,
        other_id,
        "plot(b*x, x=-1..1)",
        PlotData::new(
            "x",
            Some([-1.0, 1.0]),
            vec![series("b*x", &[(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)])],
        ),
    );
    assert_ne!(plot_viewport_id(9), plot_viewport_id(10));
    assert_eq!(plot_window_title(9, "plot(sin(x))"), "Plot — plot(sin(x))");
    assert_eq!(plot_window_title(9, "  "), "Plot — entry 9");
    windows.request_raise(9).unwrap();
    windows.request_raise(10).unwrap();

    render(&ctx, &mut windows, &scheme, vec![]).drop_without_applying_deltas();
    let first = render(&ctx, &mut windows, &scheme, vec![]);
    assert!(has_text(&first, "plot([sin(x), cos(x)], x=-2..2)"));
    assert!(has_text(&first, "plot(b*x, x=-1..1) (b = 1)"));
    assert!(
        !windows.take_raise_request(9),
        "render consumes pending raise/focus request"
    );
    assert!(!windows.take_raise_request(10));
    let checkbox_id = find_node_id(&first, egui::accesskit::Role::CheckBox, "sin(x)");
    first.drop_without_applying_deltas();

    let output = render(
        &ctx,
        &mut windows,
        &scheme,
        vec![focus_request(checkbox_id)],
    );
    output.drop_without_applying_deltas();
    let output = render(
        &ctx,
        &mut windows,
        &scheme,
        vec![key_press(egui::Key::Space)],
    );
    output.drop_without_applying_deltas();
    render(&ctx, &mut windows, &scheme, vec![]).drop_without_applying_deltas();
    assert_eq!(windows.get(9).unwrap().series_visibility, vec![false, true]);
    assert_eq!(windows.get(10).unwrap().series_visibility, vec![true]);

    // Window close event removes only that window; state is gone for late responses.
    let custom_windows = {
        let mut raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, TEST_SIZE)),
            ..Default::default()
        };
        let mut viewport = egui::ViewportInfo::default();
        viewport.events.push(egui::ViewportEvent::Close);
        raw.viewports.insert(egui::ViewportId::ROOT, viewport);
        let output = ctx.run_ui(raw, |ui| {
            show_plot_windows(ui.ctx(), &mut windows, &scheme, 0);
        });
        output.drop_without_applying_deltas();
        windows
    };
    assert!(
        custom_windows.is_empty(),
        "close_requested cleans up window state"
    );
}

#[test]
fn plot_variable_range_controls_validate_update_and_reset() {
    use crate::plot::{PlotRangeBound, RangeEditOutcome};

    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let scheme = scheme_by_id("white_paper");
    let mut windows = single_fixture(20);
    let _ = warm_render(&ctx, &mut windows, &scheme);
    let output = render(&ctx, &mut windows, &scheme, vec![]);
    for expected in [
        "Plot variable and range",
        "Plot variable",
        "x range",
        "-2",
        "2",
    ] {
        assert!(
            has_text(&output, expected),
            "missing range UI `{expected}`; texts: {:?}",
            rendered_shapes(&output).texts
        );
    }
    let lower_id = find_node_id(
        &output,
        egui::accesskit::Role::TextInput,
        "Plot x lower bound",
    );
    let upper_id = find_node_id(
        &output,
        egui::accesskit::Role::TextInput,
        "Plot x upper bound",
    );
    assert_ne!(lower_id, upper_id);
    output.drop_without_applying_deltas();

    assert!(windows.get(20).unwrap().range_editable);
    assert_eq!(windows.get(20).unwrap().range_lower_text, "-2");
    assert_eq!(windows.get(20).unwrap().range_upper_text, "2");

    assert!(matches!(
        windows.set_range_text(20, PlotRangeBound::Lower, "0", 0),
        Ok(RangeEditOutcome::Scheduled { .. })
    ));
    assert_eq!(windows.get(20).unwrap().spec.input, "plot(a*x, x=0..2)");
    assert!(windows.get(20).unwrap().summary().contains("x=0..2"));

    assert_eq!(
        windows.set_range_text(20, PlotRangeBound::Upper, "-1", 0),
        Ok(RangeEditOutcome::Invalid)
    );
    let window = windows.get(20).unwrap();
    assert!(window.range_order_error);
    assert_eq!(window.spec.input, "plot(a*x, x=0..2)");
    let output = render(&ctx, &mut windows, &scheme, vec![]);
    assert!(has_text(
        &output,
        "Lower bound must be less than upper bound for x."
    ));
    output.drop_without_applying_deltas();

    assert_eq!(
        windows.set_range_text(20, PlotRangeBound::Upper, "abc", 0),
        Ok(RangeEditOutcome::Invalid)
    );
    let window = windows.get(20).unwrap();
    assert!(!window.range_order_error);
    assert!(window.range_upper_error.is_some());
    assert_eq!(window.spec.input, "plot(a*x, x=0..2)");
    let output = render(&ctx, &mut windows, &scheme, vec![]);
    assert!(has_text(&output, "enter a valid number"));
    assert!(rendered_shapes(&output)
        .line_colors
        .iter()
        .any(|(color, _)| *color == curve_color(&scheme, 0)));
    output.drop_without_applying_deltas();

    assert!(matches!(
        windows.set_range_text(20, PlotRangeBound::Upper, "4", 0),
        Ok(RangeEditOutcome::Scheduled { .. })
    ));
    assert_eq!(windows.get(20).unwrap().spec.input, "plot(a*x, x=0..4)");
    let output = render(&ctx, &mut windows, &scheme, vec![]);
    assert!(has_text(&output, "Reset range"));
    output.drop_without_applying_deltas();
    click_text(&ctx, &mut windows, &scheme, "Reset range");
    let window = windows.get(20).unwrap();
    assert_eq!(window.spec.input, "plot(a*x, x=-2..2)");
    assert_eq!(window.range_lower_text, "-2");
    assert_eq!(window.range_upper_text, "2");
    assert!(!window.range_is_modified());

    // Default bounds are editable; symbolic bounds stay read-only with a note.
    let mut default_windows = PlotWindows::new();
    open_fixture(
        &mut default_windows,
        21,
        "plot(sin(x))",
        PlotData::new("x", None, vec![series("sin(x)", &[(0.0, 0.0)])]),
    );
    let default_window = default_windows.get(21).unwrap();
    assert!(default_window.range_editable);
    assert_eq!(default_window.range_lower_text, "-5");
    assert_eq!(default_window.range_upper_text, "5");

    let mut symbolic_windows = PlotWindows::new();
    open_fixture(
        &mut symbolic_windows,
        22,
        "plot(a*sin(x), x=-c..c)",
        PlotData::new(
            "x",
            Some([-1.0, 1.0]),
            vec![series("a*sin(x)", &[(-1.0, -1.0), (1.0, 1.0)])],
        ),
    );
    assert!(!symbolic_windows.get(22).unwrap().range_editable);
    let _ = warm_render(&ctx, &mut symbolic_windows, &scheme);
    let output = render(&ctx, &mut symbolic_windows, &scheme, vec![]);
    assert!(has_text(
        &output,
        "(symbolic bounds; edit the plot expression to change)"
    ));
    assert!(has_text(&output, "-c"));
    let labels = accesskit_labels(&output);
    assert!(
        !labels
            .iter()
            .any(|(_, label)| label == "Plot x lower bound"),
        "symbolic range must not expose editable bound fields"
    );
    output.drop_without_applying_deltas();
}

#[test]
fn narrow_window_wraps_controls_within_width() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let scheme = scheme_by_id("white_paper");
    let mut windows = parameterized_multi_fixture(11);
    let size = egui::vec2(320.0, 900.0);
    render_plot_windows_test_frame(&ctx, &mut windows, &scheme, LayoutMode::Rail, size, vec![])
        .drop_without_applying_deltas();
    let output =
        render_plot_windows_test_frame(&ctx, &mut windows, &scheme, LayoutMode::Rail, size, vec![]);
    let shapes = rendered_shapes(&output);
    let controls: Vec<(String, egui::Rect)> = ["Reset view", "Auto-fit", "Equal aspect", "Grid"]
        .into_iter()
        .map(|label| {
            let rect = shapes
                .texts
                .iter()
                .find_map(|(text, rect)| (text == label).then_some(*rect))
                .unwrap_or_else(|| panic!("missing control `{label}`"));
            (label.to_string(), rect)
        })
        .collect();
    for (label, rect) in &controls {
        assert!(
            rect.min.x >= -1.0 && rect.max.x <= size.x + 1.0,
            "`{label}` at {rect:?} should stay within narrow width {}",
            size.x
        );
    }
    let min_y = controls
        .iter()
        .map(|(_, rect)| rect.min.y)
        .fold(f32::INFINITY, f32::min);
    let max_y = controls
        .iter()
        .map(|(_, rect)| rect.max.y)
        .fold(f32::NEG_INFINITY, f32::max);
    assert!(
        max_y - min_y > 10.0,
        "narrow controls should span multiple rows: {controls:?}"
    );
    assert!(has_text(&output, "a*sin(x)"));
    assert!(has_text(&output, "cos(x)"));
    output.drop_without_applying_deltas();
}

#[test]
fn pan_drag_updates_view_bounds_and_reset_view_restores_data_bounds() {
    let ctx = egui::Context::default();
    let scheme = scheme_by_id("dark_laboratory");
    let mut windows = single_fixture(12);
    render(&ctx, &mut windows, &scheme, vec![]).drop_without_applying_deltas();
    let output = render(&ctx, &mut windows, &scheme, vec![]);
    let shapes = rendered_shapes(&output);
    let plot_rect = shapes
        .fills
        .iter()
        .filter(|(rect, fill)| {
            *fill == color32(scheme.plot.background)
                && rect.width() > 100.0
                && rect.height() > 100.0
        })
        .max_by(|(a, _), (b, _)| (a.width() * a.height()).total_cmp(&(b.width() * b.height())))
        .map(|(rect, _)| *rect)
        .expect("plot background rect");
    output.drop_without_applying_deltas();

    let start = plot_rect.center();
    let end = start + egui::vec2(60.0, 30.0);
    let frames = [
        vec![egui::Event::PointerMoved(start)],
        vec![egui::Event::PointerButton {
            pos: start,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        vec![egui::Event::PointerMoved(end)],
        vec![egui::Event::PointerButton {
            pos: end,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
        vec![],
    ];
    for events in frames {
        render(&ctx, &mut windows, &scheme, events).drop_without_applying_deltas();
    }
    let panned = windows.get(12).unwrap().clone();
    assert!(!panned.view.auto_fit, "pan drag disables auto-fit");
    assert_ne!(
        panned.view.bounds,
        PlotBounds::from_data(panned.last_valid_data.as_ref().unwrap())
    );
    assert!(panned.view.bounds.is_some());

    click_text(&ctx, &mut windows, &scheme, "Reset view");
    let reset = windows.get(12).unwrap();
    assert!(reset.view.auto_fit);
    assert_eq!(
        reset.view.bounds,
        PlotBounds::from_data(reset.last_valid_data.as_ref().unwrap())
    );
}

#[test]
fn hover_readout_formats_coordinates_and_nearest_point() {
    let nearest = NearestPoint {
        series_index: 0,
        point_index: 1,
        label: "sin(x)".to_string(),
        x: 1.0,
        y: 0.5,
        distance: 0.25,
    };
    let with_point = format_hover_readout("t", [1.0, 0.5], Some(&nearest));
    assert!(with_point.contains("t = 1"));
    assert!(with_point.contains("y = 0.5"));
    assert!(with_point.contains("nearest sin(x) (1, 0.5)"));
    let without = format_hover_readout("t", [2.0, 3.0], None);
    assert!(without.contains("no series point"));

    // Hovering over the plot updates the text readout in the rendered frame.
    let ctx = egui::Context::default();
    let scheme = scheme_by_id("dark_laboratory");
    let mut windows = single_fixture(13);
    let _ = warm_render(&ctx, &mut windows, &scheme);
    let plot_rect = |output: &egui::FullOutput| {
        rendered_shapes(output)
            .fills
            .iter()
            .filter(|(rect, fill)| {
                *fill == color32(scheme.plot.background)
                    && rect.width() > 100.0
                    && rect.height() > 100.0
            })
            .max_by(|(a, _), (b, _)| (a.width() * a.height()).total_cmp(&(b.width() * b.height())))
            .map(|(rect, _)| *rect)
            .expect("plot rect")
    };
    // Scroll down until the readout below the plot canvas is inside the
    // scroll viewport (the grouped controls above the canvas are scrollable).
    let scroll = vec![
        egui::Event::PointerMoved(egui::pos2(TEST_SIZE.x / 2.0, 300.0)),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -140.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        },
    ];
    let mut visible_rect = None;
    for _ in 0..12 {
        let output = render(&ctx, &mut windows, &scheme, scroll.clone());
        let readout_visible = rendered_shapes(&output)
            .texts
            .iter()
            .any(|(text, _)| text.starts_with("Hover over the plot"));
        if readout_visible {
            visible_rect = Some(plot_rect(&output));
        }
        output.drop_without_applying_deltas();
        if visible_rect.is_some() {
            break;
        }
    }
    let plot_rect = visible_rect.expect("plot hover readout should be reachable by scrolling");
    let output = render(
        &ctx,
        &mut windows,
        &scheme,
        vec![egui::Event::PointerMoved(plot_rect.center())],
    );
    assert!(
        rendered_shapes(&output)
            .texts
            .iter()
            .any(|(text, _)| text.starts_with("Hover: x =")),
        "hover readout missing; texts: {:?}",
        rendered_shapes(&output).texts
    );
    output.drop_without_applying_deltas();
}

#[test]
fn reset_range_is_available_for_blank_invalid_and_reversed_drafts() {
    use crate::plot::{PlotRangeBound, RangeEditOutcome};

    let ctx = egui::Context::default();
    let scheme = scheme_by_id("white_paper");
    let mut windows = single_fixture(30);
    let _ = warm_render(&ctx, &mut windows, &scheme);
    for (bound, text) in [
        (PlotRangeBound::Lower, ""),
        (PlotRangeBound::Upper, "abc"),
        (PlotRangeBound::Upper, "-3"),
    ] {
        assert_eq!(
            windows.set_range_text(30, bound, text, 0),
            Ok(RangeEditOutcome::Invalid)
        );
        let window = windows.get(30).unwrap();
        assert!(
            window.range_can_reset(),
            "draft {text:?} should be resettable"
        );
        let output = render(&ctx, &mut windows, &scheme, vec![]);
        assert!(has_text(&output, "Reset range"), "draft {text:?}");
        output.drop_without_applying_deltas();

        click_text(&ctx, &mut windows, &scheme, "Reset range");
        let window = windows.get(30).unwrap();
        assert_eq!(window.range_lower_text, "-2");
        assert_eq!(window.range_upper_text, "2");
        assert!(window.range_lower_error.is_none());
        assert!(window.range_upper_error.is_none());
        assert!(!window.range_order_error);
        assert!(!window.range_can_reset());
        assert_eq!(window.spec.input, "plot(a*x, x=-2..2)");
    }
}

#[test]
fn minimum_window_size_scrolls_controls_and_canvas_into_view() {
    let ctx = egui::Context::default();
    let scheme = scheme_by_id("white_paper");
    let mut windows = parameterized_multi_fixture(31);
    let size = egui::vec2(PLOT_WINDOW_MIN_SIZE[0], PLOT_WINDOW_MIN_SIZE[1]);
    for _ in 0..2 {
        render_plot_windows_test_frame(&ctx, &mut windows, &scheme, LayoutMode::Desk, size, vec![])
            .drop_without_applying_deltas();
    }
    let before =
        render_plot_windows_test_frame(&ctx, &mut windows, &scheme, LayoutMode::Desk, size, vec![]);
    assert!(has_text(&before, "Close window"));
    assert!(
        !has_text(&before, "Copy summary"),
        "controls below the minimum height are initially scrolled out of view"
    );
    before.drop_without_applying_deltas();

    let scroll = vec![
        egui::Event::PointerMoved(egui::pos2(size.x / 2.0, size.y / 2.0)),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -140.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        },
    ];
    let mut saw_copy = false;
    let mut saw_canvas = false;
    for _ in 0..24 {
        let output = render_plot_windows_test_frame(
            &ctx,
            &mut windows,
            &scheme,
            LayoutMode::Desk,
            size,
            scroll.clone(),
        );
        if !saw_copy && has_text(&output, "Copy summary") {
            for label in ["Copy summary", "Copy PNG fallback"] {
                let rect = text_rect(&output, label);
                assert!(
                    rect.min.x >= -1.0 && rect.max.x <= size.x + 1.0,
                    "`{label}` at {rect:?} should fit minimum width {}",
                    size.x
                );
                assert!(
                    rect.min.y >= -1.0 && rect.max.y <= size.y + 1.0,
                    "`{label}` at {rect:?} should fit minimum height {}",
                    size.y
                );
            }
            saw_copy = true;
        }
        if !saw_canvas {
            saw_canvas = rendered_shapes(&output).fills.iter().any(|(rect, fill)| {
                *fill == color32(scheme.plot.background)
                    && rect.width() > 100.0
                    && rect.height() > 100.0
            });
        }
        output.drop_without_applying_deltas();
        if saw_copy && saw_canvas {
            break;
        }
    }
    assert!(
        saw_copy,
        "scrolling must reach clipboard controls at minimum height"
    );
    assert!(
        saw_canvas,
        "scrolling must reach the plot canvas at minimum height"
    );
}
