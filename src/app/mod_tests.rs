use super::*;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[test]
fn status_text_matches_bridge_states() {
    assert_eq!(status_text(&BridgeStatus::Starting), "Starting…");
    assert_eq!(
        status_text(&BridgeStatus::Ready {
            version: "10.10".to_string()
        }),
        "● SageMath 10.10"
    );
    assert_eq!(
        status_text(&BridgeStatus::Ready {
            version: String::new()
        }),
        "● SageMath"
    );
    assert_eq!(
        status_text_for_backend(
            BackendId::SymPy,
            &BackendStatus::Ready {
                version: "1.14.0".to_string()
            }
        ),
        "● SymPy 1.14.0"
    );
    assert_eq!(
        status_text_for_backend(
            BackendId::SymPy,
            &BackendStatus::Ready {
                version: "SymPy 1.14.0".to_string()
            }
        ),
        "● SymPy 1.14.0"
    );
    assert_eq!(status_text(&BridgeStatus::Restarting), "Restarting…");
    assert_eq!(
        status_text(&BridgeStatus::Error(
            "no Python interpreter able to import sage.all was found; tried: ...".to_string()
        )),
        "SageMath not found — check Settings"
    );
    assert_eq!(
        status_text_for_backend(
            BackendId::SymPy,
            &BackendStatus::Error(
                "no Python interpreter able to import sympy was found; tried: ...".to_string()
            )
        ),
        "SymPy not found — check Settings"
    );
    let error = BridgeStatus::Error("full probe details".to_string());
    assert_eq!(
        status_text(&error),
        "SageMath error — check Settings",
        "non-discovery errors also stay concise"
    );
    assert_eq!(
        status_text_for_backend(BackendId::SymPy, &error),
        "SymPy error — check Settings"
    );
    assert_eq!(status_detail(&error), Some("full probe details"));
    assert_eq!(status_detail(&BridgeStatus::Starting), None);
}

#[test]
fn help_panel_auto_collapses_when_narrow_but_stays_toggleable() {
    assert!(help_panel_visible(true, 1100.0, false));
    assert!(!help_panel_visible(true, 700.0, false));
    assert!(help_panel_visible(true, 700.0, true));

    // Narrow + auto-collapsed: first explicit toggle opens it.
    let (open, explicit) = toggle_help_state(true, false, 700.0);
    assert_eq!((open, explicit), (true, true));
    assert!(help_panel_visible(open, 700.0, explicit));
    // Second explicit toggle closes it.
    let (open, explicit) = toggle_help_state(open, explicit, 700.0);
    assert_eq!((open, explicit), (false, false));
    // Wide + open: toggle closes.
    assert_eq!(toggle_help_state(true, false, 1100.0), (false, false));
    // Wide + closed: toggle opens.
    assert_eq!(toggle_help_state(false, false, 1100.0), (true, false));

    // Narrow explicit opens use the overlay drawer; wide opens stay docked.
    assert_eq!(
        help_presentation(true, 720.0, true),
        HelpPresentation::Drawer
    );
    assert_eq!(
        help_presentation(true, 899.0, true),
        HelpPresentation::Drawer
    );
    assert_eq!(
        help_presentation(true, 720.0, false),
        HelpPresentation::Hidden
    );
    assert_eq!(
        help_presentation(true, 900.0, false),
        HelpPresentation::Docked
    );
    assert_eq!(
        help_presentation(true, 1100.0, false),
        HelpPresentation::Docked
    );
    assert_eq!(help_drawer_width(720.0), HELP_DRAWER_MAX_WIDTH);
    assert_eq!(help_drawer_width(360.0), HELP_DRAWER_MAX_WIDTH);
    assert!(help_drawer_width(200.0) < 200.0);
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

fn has_header_notices(app: &LocalCasApp) -> bool {
    app.settings_error.is_some()
        || app.replay_warning.is_some()
        || !app.registry.user_errors().is_empty()
}

fn render_header(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> Vec<(String, egui::Rect)> {
    if events.is_empty() && has_header_notices(app) {
        let warm = ctx.run_ui(raw_input(size, vec![]), |ui| {
            egui::Panel::top("header").show(ui, |ui| app.header_ui(ui));
        });
        warm.drop_without_applying_deltas();
    }
    let output = ctx.run_ui(raw_input(size, events), |ui| {
        egui::Panel::top("header").show(ui, |ui| app.header_ui(ui));
    });
    let texts = rendered_texts(&output);
    output.drop_without_applying_deltas();
    texts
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

fn render_rail(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> Vec<(String, egui::Rect)> {
    let output = ctx.run_ui(raw_input(size, events), |ui| {
        egui::CentralPanel::default().show(ui, |ui| app.rail_view(ui));
    });
    let texts = rendered_texts(&output);
    output.drop_without_applying_deltas();
    texts
}

fn render_help_rail(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> Vec<(String, egui::Rect)> {
    let output = ctx.run_ui(raw_input(size, events), |ui| {
        egui::Panel::right("test_help_rail")
            .default_size(320.0)
            .show(ui, |ui| app.help_rail_ui(ui));
    });
    let texts = rendered_texts(&output);
    output.drop_without_applying_deltas();
    texts
}

#[derive(Debug, Clone)]
struct RenderedAppText {
    text: String,
    rect: egui::Rect,
    color: egui::Color32,
}

#[derive(Debug, Clone, Copy)]
struct AppRectFill {
    rect: egui::Rect,
    fill: egui::Color32,
}

#[derive(Debug, Clone, Copy)]
struct AppRectStroke {
    rect: egui::Rect,
    color: egui::Color32,
    width: f32,
}

fn collect_rendered_app_texts(shape: &egui::Shape, out: &mut Vec<RenderedAppText>) {
    match shape {
        egui::Shape::Text(text) => {
            let section = text.galley.job.sections.first();
            let section_color = section
                .map(|section| section.format.color)
                .filter(|color| *color != egui::Color32::PLACEHOLDER);
            let color = text
                .override_text_color
                .or(section_color)
                .unwrap_or(text.fallback_color);
            out.push(RenderedAppText {
                text: text.galley.text().to_string(),
                rect: text.visual_bounding_rect(),
                color,
            });
        }
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_rendered_app_texts(shape, out);
            }
        }
        _ => {}
    }
}

fn collect_app_rect_fills(shape: &egui::Shape, out: &mut Vec<AppRectFill>) {
    match shape {
        egui::Shape::Rect(rect) => out.push(AppRectFill {
            rect: rect.rect,
            fill: rect.fill,
        }),
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_app_rect_fills(shape, out);
            }
        }
        _ => {}
    }
}

fn collect_app_rect_strokes(shape: &egui::Shape, out: &mut Vec<AppRectStroke>) {
    match shape {
        egui::Shape::Rect(rect) => {
            if rect.stroke.width > 0.0 && rect.stroke.color.a() > 0 {
                out.push(AppRectStroke {
                    rect: rect.rect,
                    color: rect.stroke.color,
                    width: rect.stroke.width,
                });
            }
        }
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_app_rect_strokes(shape, out);
            }
        }
        _ => {}
    }
}

fn rendered_app_text_and_fills(
    output: &egui::FullOutput,
) -> (Vec<RenderedAppText>, Vec<AppRectFill>) {
    let mut texts = Vec::new();
    for clipped in &output.shapes {
        collect_rendered_app_texts(&clipped.shape, &mut texts);
    }
    let mut fills = Vec::new();
    for clipped in &output.shapes {
        collect_app_rect_fills(&clipped.shape, &mut fills);
    }
    (texts, fills)
}

fn render_chrome_rich_focused(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> (
    Vec<RenderedAppText>,
    Vec<AppRectFill>,
    Vec<AppRectStroke>,
    Option<egui::Id>,
) {
    let output = ctx.run_ui(raw_input(size, events), |ui| {
        let available_width = ui.ctx().content_rect().width();
        app.chrome_ui(ui, available_width);
    });
    let mut texts = Vec::new();
    let mut fills = Vec::new();
    let mut strokes = Vec::new();
    for clipped in &output.shapes {
        collect_rendered_app_texts(&clipped.shape, &mut texts);
        collect_app_rect_fills(&clipped.shape, &mut fills);
        collect_app_rect_strokes(&clipped.shape, &mut strokes);
    }
    let focused = ctx.memory(|memory| memory.focused());
    output.drop_without_applying_deltas();
    (texts, fills, strokes, focused)
}

fn render_rich_for_layout(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    layout: LayoutMode,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> (Vec<RenderedAppText>, Vec<AppRectFill>) {
    let output = ctx.run_ui(raw_input(size, events), |ui| {
        egui::CentralPanel::default().show(ui, |ui| match layout {
            LayoutMode::Rail => app.rail_view(ui),
            LayoutMode::Desk => app.desk_view(ui),
        });
    });
    let rendered = rendered_app_text_and_fills(&output);
    output.drop_without_applying_deltas();
    rendered
}

fn render_rich_header(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> (Vec<RenderedAppText>, Vec<AppRectFill>) {
    if events.is_empty() && has_header_notices(app) {
        let warm = ctx.run_ui(raw_input(size, vec![]), |ui| {
            egui::Panel::top("header").show(ui, |ui| app.header_ui(ui));
        });
        warm.drop_without_applying_deltas();
    }
    let output = ctx.run_ui(raw_input(size, events), |ui| {
        egui::Panel::top("header").show(ui, |ui| app.header_ui(ui));
    });
    let rendered = rendered_app_text_and_fills(&output);
    output.drop_without_applying_deltas();
    rendered
}

fn app_fill_at_point(fills: &[AppRectFill], point: egui::Pos2) -> Option<egui::Color32> {
    fills
        .iter()
        .filter(|fill| fill.rect.contains(point) && fill.fill != egui::Color32::TRANSPARENT)
        .min_by(|a, b| a.rect.area().total_cmp(&b.rect.area()))
        .map(|fill| fill.fill)
}

fn find_app_text<'a>(texts: &'a [RenderedAppText], needle: &str) -> &'a RenderedAppText {
    texts
        .iter()
        .find(|text| text.text == needle)
        .unwrap_or_else(|| {
            panic!(
                "text {needle:?} was not rendered; got {:?}",
                texts.iter().map(|text| &text.text).collect::<Vec<_>>()
            )
        })
}

fn find_app_text_prefix<'a>(texts: &'a [RenderedAppText], prefix: &str) -> &'a RenderedAppText {
    texts
        .iter()
        .find(|text| text.text.starts_with(prefix))
        .unwrap_or_else(|| {
            panic!(
                "text starting with {prefix:?} was not rendered; got {:?}",
                texts.iter().map(|text| &text.text).collect::<Vec<_>>()
            )
        })
}

fn wcag_channel_luminance(channel: u8) -> f32 {
    let value = f32::from(channel) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn wcag_contrast_ratio(a: egui::Color32, b: egui::Color32) -> f32 {
    let luminance = |color: egui::Color32| {
        0.2126 * wcag_channel_luminance(color.r())
            + 0.7152 * wcag_channel_luminance(color.g())
            + 0.0722 * wcag_channel_luminance(color.b())
    };
    let first = luminance(a);
    let second = luminance(b);
    let (lighter, darker) = if first >= second {
        (first, second)
    } else {
        (second, first)
    };
    (lighter + 0.05) / (darker + 0.05)
}

fn assert_rendered_text_contrast(
    texts: &[RenderedAppText],
    fills: &[AppRectFill],
    label: &str,
    expected_text_color: egui::Color32,
    expected_fill: egui::Color32,
    context: &str,
) {
    let rendered = find_app_text(texts, label);
    assert_eq!(
        rendered.color, expected_text_color,
        "{context}: `{label}` rendered text color changed"
    );
    let fill = app_fill_at_point(fills, rendered.rect.center()).unwrap_or_else(|| {
        panic!(
            "{context}: no backing rect fill for `{label}` at {:?}; fills: {fills:?}",
            rendered.rect.center()
        )
    });
    assert_eq!(
        fill, expected_fill,
        "{context}: `{label}` expected backing fill {expected_fill:?}, got {fill:?}"
    );
    let ratio = wcag_contrast_ratio(rendered.color, fill);
    assert!(
        ratio >= 4.5,
        "{context}: `{label}` contrast {ratio:.2} < 4.5 (text {:?} on fill {:?})",
        rendered.color,
        fill
    );
}

fn assert_quick_fix_button_contrast(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    label: &str,
    expected_text_color: egui::Color32,
    expected_fill: egui::Color32,
    context: &str,
) -> egui::Pos2 {
    let size = egui::vec2(1100.0, 760.0);
    let (texts, fills) = render_rich_for_layout(ctx, app, LayoutMode::Desk, size, vec![]);
    let rendered = find_app_text(&texts, label);
    assert_eq!(
        rendered.color, expected_text_color,
        "{context}: `{label}` rendered text color changed"
    );
    let center = rendered.rect.center();
    let fill = app_fill_at_point(&fills, center).unwrap_or_else(|| {
        panic!("{context}: no backing rect fill for `{label}` at {center:?}; fills: {fills:?}")
    });
    assert_eq!(
        fill, expected_fill,
        "{context}: `{label}` expected backing fill {expected_fill:?}, got {fill:?}"
    );
    let ratio = wcag_contrast_ratio(rendered.color, fill);
    assert!(
        ratio >= 4.5,
        "{context}: `{label}` contrast {ratio:.2} < 4.5 (text {:?} on fill {:?})",
        rendered.color,
        fill
    );
    center
}

#[allow(clippy::too_many_arguments)]
fn assert_quick_fix_button_states(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    label: &str,
    expected_text_color: egui::Color32,
    resting_fill: egui::Color32,
    hover_fill: egui::Color32,
    active_fill: egui::Color32,
    context: &str,
) {
    let size = egui::vec2(1100.0, 760.0);
    let center = assert_quick_fix_button_contrast(
        ctx,
        app,
        label,
        expected_text_color,
        resting_fill,
        &format!("{context} resting"),
    );
    let hover_events = vec![egui::Event::PointerMoved(center)];
    let _ = render_rich_for_layout(ctx, app, LayoutMode::Desk, size, hover_events.clone());
    let (hover_texts, hover_fills) =
        render_rich_for_layout(ctx, app, LayoutMode::Desk, size, hover_events);
    let hover_text = find_app_text(&hover_texts, label);
    assert_eq!(
        hover_text.color, expected_text_color,
        "{context}: `{label}` hovered text color changed"
    );
    let hover_point = hover_text.rect.center();
    let hovered_fill = app_fill_at_point(&hover_fills, hover_point).unwrap_or_else(|| {
        panic!(
            "{context}: no hovered backing rect fill for `{label}` at {hover_point:?}; fills: {hover_fills:?}"
        )
    });
    assert_eq!(
        hovered_fill, hover_fill,
        "{context}: `{label}` expected hovered fill {hover_fill:?}, got {hovered_fill:?}"
    );
    let hover_ratio = wcag_contrast_ratio(hover_text.color, hovered_fill);
    assert!(
        hover_ratio >= 4.5,
        "{context}: hovered `{label}` contrast {hover_ratio:.2} < 4.5"
    );

    let press_events = vec![
        egui::Event::PointerMoved(hover_point),
        egui::Event::PointerButton {
            pos: hover_point,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
    ];
    let _ = render_rich_for_layout(ctx, app, LayoutMode::Desk, size, press_events.clone());
    let (active_texts, active_fills) =
        render_rich_for_layout(ctx, app, LayoutMode::Desk, size, press_events);
    let active_text = find_app_text(&active_texts, label);
    assert_eq!(
        active_text.color, expected_text_color,
        "{context}: `{label}` active text color changed"
    );
    let active_point = active_text.rect.center();
    let pressed_fill = app_fill_at_point(&active_fills, active_point).unwrap_or_else(|| {
        panic!(
            "{context}: no active backing rect fill for `{label}` at {active_point:?}; fills: {active_fills:?}"
        )
    });
    assert_eq!(
        pressed_fill, active_fill,
        "{context}: `{label}` expected active fill {active_fill:?}, got {pressed_fill:?}"
    );
    let active_ratio = wcag_contrast_ratio(active_text.color, pressed_fill);
    assert!(
        active_ratio >= 4.5,
        "{context}: active `{label}` contrast {active_ratio:.2} < 4.5"
    );
}

fn expand_help_details_in_rail(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    size: egui::Vec2,
) -> Vec<(String, egui::Rect)> {
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    let texts = render_help_rail(ctx, app, size, vec![]);
    assert!(
        !texts
            .iter()
            .any(|(text, _)| text.starts_with("Active backend:")),
        "capability note must stay inside Details until expanded: {:?}",
        texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
    );
    let context = app.current_help_context(ctx);
    let entry = crate::help::entry(context.key).unwrap_or_else(crate::help::quick_start);
    let meta = super::compact_meta_line(entry.category, &app.active_display_name());
    assert!(
        texts.iter().any(|(text, _)| text == &meta),
        "compact Help meta line {meta:?} missing; texts: {:?}",
        texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
    );
    if !app.help_details.expanded() {
        let pos = texts
            .iter()
            .find(|(text, _)| text == "Details")
            .unwrap_or_else(|| {
                panic!(
                    "Details disclosure missing in help rail; texts: {:?}",
                    texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
                )
            })
            .1
            .center();
        for events in click_positions(egui::PointerButton::Primary, pos) {
            let _ = render_help_rail(ctx, app, size, events);
        }
        assert!(
            app.help_details.expanded(),
            "clicking Details must expand the help rail disclosure"
        );
    }
    let expanded = render_help_rail(ctx, app, size, vec![]);
    let note_count = expanded
        .iter()
        .filter(|(text, _)| text.starts_with("Active backend:"))
        .count();
    assert_eq!(
        note_count,
        1,
        "expanded Help must contain exactly one capability note; texts: {:?}",
        expanded.iter().map(|(text, _)| text).collect::<Vec<_>>()
    );
    expanded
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

#[test]
fn header_has_one_help_button_no_question_mark_and_f1_tooltip() {
    let ctx = egui::Context::default();
    ctx.all_styles_mut(|style| {
        style.interaction.tooltip_delay = 0.0;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let mut app = LocalCasApp::test_app(&ctx);
    let size = egui::vec2(1100.0, 760.0);
    let texts = render_header(&ctx, &mut app, size, vec![]);
    let help_texts: Vec<_> = texts.iter().filter(|(text, _)| text == "Help").collect();
    assert_eq!(
        help_texts.len(),
        1,
        "header must show exactly one Help button"
    );
    assert!(
        !texts.iter().any(|(text, _)| text.trim() == "?"),
        "header must not show a duplicate `?` button"
    );

    // Hover the Help button and verify its tooltip mentions F1.
    let help_pos = help_texts[0].1.center();
    let mut tooltip_texts = Vec::new();
    for _ in 0..3 {
        let texts = render_header(
            &ctx,
            &mut app,
            size,
            vec![egui::Event::PointerMoved(help_pos)],
        );
        tooltip_texts.extend(texts.into_iter().map(|(text, _)| text));
    }
    assert!(
        tooltip_texts
            .iter()
            .any(|text| text.contains("F1") && text.to_ascii_lowercase().contains("help")),
        "Help tooltip must mention F1; saw {tooltip_texts:?}"
    );
}

#[test]
fn desk_heading_has_no_duplicate_question_mark_button() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let texts = render_desk(&ctx, &mut app, egui::vec2(1100.0, 760.0), vec![]);
    assert!(
        texts.iter().any(|(text, _)| text == "Calculator desk"),
        "desk heading should render"
    );
    assert!(
        !texts.iter().any(|(text, _)| text.trim() == "?"),
        "desk heading must not show a duplicate `?` button"
    );
}

#[test]
fn header_help_button_toggles_help_state() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let size = egui::vec2(1100.0, 760.0);
    assert!(app.help_open);

    for expected_open in [false, true] {
        let texts = render_header(&ctx, &mut app, size, vec![]);
        let pos = texts
            .iter()
            .find(|(text, _)| text == "Help")
            .map(|(_, rect)| rect.center())
            .expect("Help button");
        for events in click_positions(egui::PointerButton::Primary, pos) {
            let _ = render_header(&ctx, &mut app, size, events);
        }
        assert_eq!(app.help_open, expected_open);
    }
}

#[test]
fn f1_toggles_help_state() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let size = egui::vec2(1100.0, 760.0);
    assert!(app.help_open);

    for expected_open in [false, true] {
        let output = ctx.run_ui(
            raw_input(
                size,
                vec![egui::Event::Key {
                    key: egui::Key::F1,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            ),
            |ui| {
                app.handle_global_shortcuts(ui.ctx());
            },
        );
        output.drop_without_applying_deltas();
        assert_eq!(app.help_open, expected_open);
    }
}

fn collect_image_meshes(shape: &egui::Shape, out: &mut Vec<(egui::TextureId, egui::Rect)>) {
    match shape {
        egui::Shape::Mesh(mesh) => {
            let mut rect = egui::Rect::NOTHING;
            for vertex in &mesh.vertices {
                rect.extend_with(vertex.pos);
            }
            if !rect.is_negative() && rect.is_finite() {
                out.push((mesh.texture_id, rect));
            }
        }
        egui::Shape::Rect(rect) => {
            if let Some(brush) = &rect.brush {
                if brush.uv != egui::Rect::ZERO {
                    out.push((brush.fill_texture_id, rect.rect));
                }
            }
        }
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_image_meshes(shape, out);
            }
        }
        _ => {}
    }
}

fn rendered_image_meshes(output: &egui::FullOutput) -> Vec<(egui::TextureId, egui::Rect)> {
    let mut meshes = Vec::new();
    for clipped in &output.shapes {
        collect_image_meshes(&clipped.shape, &mut meshes);
    }
    meshes
}

#[test]
fn header_draws_dedicated_mark_texture_at_26_logical_px() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let mark = app
        .header_mark_texture
        .as_ref()
        .expect("test app should load the header mark texture");
    let mark_id = mark.id();
    let expected_resolution = branding::header_mark_color_image()
        .expect("header mark color image")
        .resolution();
    assert_eq!(mark.resolution(), expected_resolution);
    assert_eq!(expected_resolution, [128, 128]);
    assert!(
        (24.0..=28.0).contains(&HEADER_MARK_SIZE),
        "header mark size {HEADER_MARK_SIZE} must be 24-28 logical px"
    );

    let size = egui::vec2(1100.0, 760.0);
    let output = ctx.run_ui(raw_input(size, vec![]), |ui| {
        egui::Panel::top("header").show(ui, |ui| app.header_ui(ui));
    });
    let meshes = rendered_image_meshes(&output);
    output.drop_without_applying_deltas();
    let (_, mark_rect) = meshes
        .iter()
        .find(|(texture_id, _)| *texture_id == mark_id)
        .unwrap_or_else(|| {
            panic!(
                "header must draw the dedicated mark texture {mark_id:?}; rendered meshes: {meshes:?}"
            )
        });
    assert!((mark_rect.width() - HEADER_MARK_SIZE).abs() < 0.01);
    assert!((mark_rect.height() - HEADER_MARK_SIZE).abs() < 0.01);
}

#[test]
fn header_mark_falls_back_to_logo_then_nothing() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.header_mark_texture = None;
    app.logo_texture = Some(branding::load_logo_texture(&ctx).expect("logo texture"));
    assert_eq!(
        app.header_brand_texture()
            .expect("fallback logo texture")
            .resolution(),
        [256, 256]
    );
    app.logo_texture = None;
    assert!(app.header_brand_texture().is_none());
}

#[test]
fn rail_desk_narrow_and_scheme_layouts_render_without_panicking() {
    let sizes = [
        ("standard", egui::vec2(1100.0, 760.0)),
        ("minimum", egui::vec2(720.0, 520.0)),
    ];
    for scheme in crate::app::scheme::all_schemes() {
        let ctx = egui::Context::default();
        apply_visuals(&ctx, scheme);
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let mut app = LocalCasApp::test_app(&ctx);
        set_test_scheme(&ctx, &mut app, scheme.id);
        app.help_open = true;
        app.help_explicit_narrow = true;
        app.session = Session::new(vec![error_result_entry(
            130,
            "5 m to s",
            "cannot convert length to time",
        )]);
        app.session.select(Some(130));
        set_editor_input_at(&mut app, "2 + 2", "2 + 2".len());
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            app.settings.layout = layout;
            for (size_label, size) in sizes {
                app.tour_targets.clear();
                let warm = ctx.run_ui(raw_input(size, vec![]), |ui| {
                    let available_width = ui.ctx().content_rect().width();
                    app.chrome_ui(ui, available_width);
                });
                warm.drop_without_applying_deltas();
                let output = ctx.run_ui(raw_input(size, vec![]), |ui| {
                    let available_width = ui.ctx().content_rect().width();
                    app.chrome_ui(ui, available_width);
                });
                let texts = rendered_texts(&output);
                output.drop_without_applying_deltas();
                let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
                let context = format!("{} {layout:?} {size_label}", scheme.id);
                for needle in ["2 + 2", "Details"] {
                    assert!(
                        all.contains(&needle),
                        "{context}: missing `{needle}` (input/help); texts: {all:?}"
                    );
                }
                match layout {
                    LayoutMode::Rail => {
                        assert!(
                            all.contains(&"cannot convert length to time"),
                            "{context}: missing Rail result card; texts: {all:?}"
                        );
                    }
                    LayoutMode::Desk => {
                        assert!(
                            all.contains(&"Result")
                                && all.iter().filter(|text| **text == "5 m to s").count() >= 2,
                            "{context}: missing Desk result card; texts: {all:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn rendered_quick_fix_input_card_meets_wcag_aa_across_all_schemes() {
    for scheme in crate::app::scheme::all_schemes() {
        let ctx = egui::Context::default();
        apply_visuals(&ctx, scheme);
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let visuals = ctx.global_style().visuals.clone();
        let accent = visuals.hyperlink_color;
        let error = visuals.error_fg_color;
        let weak = visuals.weak_text_color();
        let resting_fill = visuals.widgets.inactive.bg_fill;
        let hover_fill = visuals.widgets.hovered.bg_fill;
        let active_fill = visuals.widgets.active.bg_fill;
        let surface = crate::app::scheme::color32(scheme.ui.surface);
        assert_eq!(visuals.faint_bg_color, surface);

        let mut app = app_with_assist_constants(&ctx);
        set_test_scheme(&ctx, &mut app, scheme.id);
        app.settings.layout = LayoutMode::Desk;
        app.help_open = false;
        set_editor_input_at(&mut app, "unit(fot)", "unit(fot)".len());
        app.diagnostic_submitted = true;
        let size = egui::vec2(1100.0, 760.0);
        let _ = render_rich_for_layout(&ctx, &mut app, LayoutMode::Desk, size, vec![]);
        let _ = render_rich_for_layout(&ctx, &mut app, LayoutMode::Desk, size, vec![]);
        let (texts, fills) = render_rich_for_layout(&ctx, &mut app, LayoutMode::Desk, size, vec![]);

        let error_text = find_app_text_prefix(&texts, "Error:");
        assert_eq!(
            error_text.color, error,
            "scheme {}: diagnostic error text color",
            scheme.id
        );
        let error_fill = app_fill_at_point(&fills, error_text.rect.center()).unwrap_or_else(|| {
            panic!(
                "scheme {}: no backing rect fill for diagnostic error text",
                scheme.id
            )
        });
        assert_eq!(
            error_fill, surface,
            "scheme {}: diagnostic error text must sit on surface",
            scheme.id
        );
        assert!(
            wcag_contrast_ratio(error_text.color, error_fill) >= 4.5,
            "scheme {}: diagnostic error contrast {:.2} < 4.5",
            scheme.id,
            wcag_contrast_ratio(error_text.color, error_fill)
        );

        assert_rendered_text_contrast(
            &texts,
            &fills,
            "Enter evaluate · Ctrl+Space assist · Tab accept when open · F1 help · Esc dismiss/clear",
            weak,
            surface,
            &format!("scheme {} input footer", scheme.id),
        );
        assert_rendered_text_contrast(
            &texts,
            &fills,
            "Tab/Shift+Tab move focus when assist closed · Up/Down select/history",
            weak,
            surface,
            &format!("scheme {} input footer", scheme.id),
        );

        assert_quick_fix_button_states(
            &ctx,
            &mut app,
            "Replace fot with ft",
            accent,
            resting_fill,
            hover_fill,
            active_fill,
            &format!("scheme {} input quick fix", scheme.id),
        );
    }
}

#[test]
fn input_footer_hint_documents_ctrl_space_open_popup_tab_and_closed_popup_focus() {
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let mut app = app_with_assist_constants(&ctx);
        app.settings.layout = layout;
        app.help_open = false;
        let size = egui::vec2(1100.0, 760.0);
        let _ = render_rich_for_layout(&ctx, &mut app, layout, size, vec![]);
        let (texts, _fills) = render_rich_for_layout(&ctx, &mut app, layout, size, vec![]);
        let rendered = texts
            .iter()
            .map(|text| text.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        for needle in [
            "Enter evaluate",
            "Ctrl+Space assist",
            "Tab accept when open",
            "F1 help",
            "Esc dismiss/clear",
            "Tab/Shift+Tab move focus when assist closed",
            "Up/Down select/history",
        ] {
            assert!(
                rendered.contains(needle),
                "{layout:?} input footer hint missing `{needle}`: {rendered}"
            );
        }
        for stale in [
            "Tab opens",
            "Tab/click",
            "Tab accept ·",
            "Up/Down history when no popup",
        ] {
            assert!(
                !rendered.contains(stale),
                "{layout:?} input footer hint still contains stale wording `{stale}`: {rendered}"
            );
        }
    }
}

#[test]
fn rendered_error_result_card_meets_wcag_aa_across_all_schemes() {
    for scheme in crate::app::scheme::all_schemes() {
        let ctx = egui::Context::default();
        apply_visuals(&ctx, scheme);
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let visuals = ctx.global_style().visuals.clone();
        let accent = visuals.hyperlink_color;
        let error = visuals.error_fg_color;
        let warning = visuals.warn_fg_color;
        let weak = visuals.weak_text_color();
        let resting_fill = visuals.widgets.inactive.bg_fill;
        let hover_fill = visuals.widgets.hovered.bg_fill;
        let active_fill = visuals.widgets.active.bg_fill;
        let input_bg = crate::app::scheme::color32(scheme.ui.input_bg);
        let background = crate::app::scheme::color32(scheme.ui.background);
        assert_eq!(visuals.extreme_bg_color, input_bg);
        assert_eq!(visuals.panel_fill, background);

        let mut app = app_with_assist_constants(&ctx);
        set_test_scheme(&ctx, &mut app, scheme.id);
        app.settings.layout = LayoutMode::Desk;
        app.help_open = false;
        app.session = Session::new(vec![error_result_entry(
            130,
            "5 m to s",
            "cannot convert length to time",
        )]);
        app.session.select(Some(130));
        app.input.clear();
        app.diagnostics.clear();
        let size = egui::vec2(1100.0, 760.0);
        let _ = render_rich_for_layout(&ctx, &mut app, LayoutMode::Desk, size, vec![]);
        let _ = render_rich_for_layout(&ctx, &mut app, LayoutMode::Desk, size, vec![]);
        let (texts, fills) = render_rich_for_layout(&ctx, &mut app, LayoutMode::Desk, size, vec![]);

        assert_rendered_text_contrast(
            &texts,
            &fills,
            "cannot convert length to time",
            error,
            input_bg,
            &format!("scheme {} error result message", scheme.id),
        );
        assert_rendered_text_contrast(
            &texts,
            &fills,
            "Templates:",
            weak,
            background,
            &format!("scheme {} desk weak label", scheme.id),
        );
        for label in ["Replace s with m", "Replace s with km", "Replace s with cm"] {
            assert_quick_fix_button_contrast(
                &ctx,
                &mut app,
                label,
                accent,
                resting_fill,
                &format!("scheme {} error result quick fix", scheme.id),
            );
        }
        assert_quick_fix_button_states(
            &ctx,
            &mut app,
            "Replace s with km",
            accent,
            resting_fill,
            hover_fill,
            active_fill,
            &format!("scheme {} error result quick fix", scheme.id),
        );

        app.replay_warning = Some("stale replay warning".to_string());
        app.settings_error = Some("settings save failed".to_string());
        let _ = render_rich_header(&ctx, &mut app, size, vec![]);
        let (header_texts, header_fills) = render_rich_header(&ctx, &mut app, size, vec![]);
        assert_rendered_text_contrast(
            &header_texts,
            &header_fills,
            "Session state partially restored",
            warning,
            background,
            &format!("scheme {} header warning", scheme.id),
        );
        assert_rendered_text_contrast(
            &header_texts,
            &header_fills,
            "settings save failed",
            error,
            background,
            &format!("scheme {} header error", scheme.id),
        );
    }
}

#[test]
fn guided_tour_button_replays_from_first_step_without_changing_help_state() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let size = egui::vec2(1100.0, 760.0);
    app.help_open = true;

    let texts = render_help_rail(&ctx, &mut app, size, vec![]);
    let pos = texts
        .iter()
        .find(|(text, _)| text == "Guided tour")
        .map(|(_, rect)| rect.center())
        .expect("Guided tour button in shared help panel");
    for events in click_positions(egui::PointerButton::Primary, pos) {
        let _ = render_help_rail(&ctx, &mut app, size, events);
    }
    assert!(app.tour.active, "Guided tour button should start the tour");
    assert_eq!(app.tour.step, 0);
    assert!(app.help_open, "replaying the tour must preserve help state");
}

fn chrome_texts(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    size: egui::Vec2,
) -> Vec<(String, egui::Rect)> {
    if has_header_notices(app) {
        let warm = ctx.run_ui(raw_input(size, vec![]), |ui| {
            let available_width = ui.ctx().content_rect().width();
            app.chrome_ui(ui, available_width);
        });
        warm.drop_without_applying_deltas();
    }
    let output = ctx.run_ui(raw_input(size, vec![]), |ui| {
        let available_width = ui.ctx().content_rect().width();
        app.chrome_ui(ui, available_width);
    });
    let texts = rendered_texts(&output);
    output.drop_without_applying_deltas();
    texts
}

fn terminal_entry(id: u64) -> HistoryEntry {
    HistoryEntry {
        id,
        backend: crate::cas::BackendId::Sage,
        input: "2 + 5".to_string(),
        latex: Some("2 + 5".to_string()),
        sage_display: "2 + 5".to_string(),
        kind: crate::mathlang::CalculationKind::Expression,
        outcome: Outcome::Value {
            latex: Some("7".to_string()),
            text: "7".to_string(),
            stdout: String::new(),
        },
        created_at_secs: id,
    }
}

fn pending_entry(id: u64) -> HistoryEntry {
    HistoryEntry {
        outcome: Outcome::Pending,
        ..terminal_entry(id)
    }
}

fn test_output_dir(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "localcas-app-export-test-{}-{}-{}",
        std::process::id(),
        name,
        nanos
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn header_has_single_export_button_in_both_layouts() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        app.settings.layout = layout;
        app.help_open = false;
        let texts = chrome_texts(&ctx, &mut app, egui::vec2(1100.0, 760.0));
        let export_count = texts.iter().filter(|(text, _)| text == "Export").count();
        assert_eq!(
            export_count,
            1,
            "{layout:?} layout must show exactly one Export button; texts: {:?}",
            texts.iter().map(|(t, _)| t).collect::<Vec<_>>()
        );
    }
}

#[test]
fn export_button_is_disabled_without_terminal_history() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let size = egui::vec2(1100.0, 760.0);
    for entries in [Vec::new(), vec![pending_entry(1)]] {
        app.session = Session::new(entries);
        let texts = render_header(&ctx, &mut app, size, vec![]);
        let pos = texts
            .iter()
            .find(|(text, _)| text == "Export")
            .map(|(_, rect)| rect.center())
            .expect("Export button");
        for events in click_positions(egui::PointerButton::Primary, pos) {
            let _ = render_header(&ctx, &mut app, size, events);
        }
        assert!(!app.export.is_running());
        assert!(app.export.last_result().is_none());
    }
}

#[test]
fn export_click_runs_in_background_and_reports_saved_path_without_mutating_session() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let dir = test_output_dir("success");
    let downloads = dir.join("downloads");
    let fallback = dir.join("data");
    app.export_output = ExportOutputConfig {
        downloads_dir: Some(downloads.clone()),
        fallback_dir: fallback,
        timestamp_override: Some(4242),
    };
    app.settings.export_format = ExportFormat::Latex;
    app.session = Session::new(vec![terminal_entry(1)]);
    app.session.select(Some(1));
    app.input = "keep me".to_string();
    let snapshot = app.session.clone();

    let size = egui::vec2(1100.0, 760.0);
    let texts = render_header(&ctx, &mut app, size, vec![]);
    let pos = texts
        .iter()
        .find(|(text, _)| text == "Export")
        .map(|(_, rect)| rect.center())
        .expect("Export button");
    for events in click_positions(egui::PointerButton::Primary, pos) {
        let _ = render_header(&ctx, &mut app, size, events);
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        app.export.poll();
        if !app.export.is_running() && app.export.last_result().is_some() {
            break;
        }
        assert!(Instant::now() < deadline, "export did not finish");
        std::thread::sleep(Duration::from_millis(10));
    }
    let expected = downloads.join("localcas-history-4242.tex");
    assert!(expected.exists());
    app.help_open = false;
    let texts = chrome_texts(&ctx, &mut app, size);
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(all.contains("Exported to"), "header notice missing: {all}");
    assert!(
        all.contains(expected.to_str().unwrap()),
        "saved path missing: {all}"
    );
    assert_eq!(app.session.entries, snapshot.entries);
    assert_eq!(app.session.selected, snapshot.selected);
    assert_eq!(app.input, "keep me");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn export_busy_state_blocks_second_export_and_cancel_recovers() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let dir = test_output_dir("busy");
    app.export_output = ExportOutputConfig {
        downloads_dir: Some(dir.join("downloads")),
        fallback_dir: dir.join("data"),
        timestamp_override: Some(4243),
    };
    app.settings.export_format = ExportFormat::Typst;
    let hanging = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/hanging-pandoc")
        .to_string_lossy()
        .into_owned();
    app.settings.pandoc = Some(hanging);
    app.session = Session::new(vec![terminal_entry(1)]);

    let size = egui::vec2(1100.0, 760.0);
    let texts = render_header(&ctx, &mut app, size, vec![]);
    let pos = texts
        .iter()
        .find(|(text, _)| text == "Export")
        .map(|(_, rect)| rect.center())
        .expect("Export button");
    for events in click_positions(egui::PointerButton::Primary, pos) {
        let _ = render_header(&ctx, &mut app, size, events);
    }
    assert!(app.export.is_running());
    let texts = render_header(&ctx, &mut app, size, vec![]);
    assert!(
        texts.iter().any(|(text, _)| text == "Exporting…"),
        "busy label missing: {:?}",
        texts.iter().map(|(t, _)| t).collect::<Vec<_>>()
    );
    assert!(!texts.iter().any(|(text, _)| text == "Export"));
    let requests =
        ExportRequest::from_settings(&app.session, &app.settings, app.export_output.clone());
    assert!(
        !app.export.start(&ctx, requests),
        "concurrent export rejected"
    );

    app.export.cancel();
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        app.export.poll();
        if !app.export.is_running() {
            break;
        }
        assert!(Instant::now() < deadline, "cancel did not stop export");
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn export_running_notice_cancel_is_visible_accessible_and_reports_cancel_at_narrow_sizes() {
    let hanging = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/hanging-pandoc")
        .to_string_lossy()
        .into_owned();
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut app = LocalCasApp::test_app(&ctx);
        let dir = test_output_dir("cancel-ui");
        app.export_output = ExportOutputConfig {
            downloads_dir: Some(dir.join("downloads")),
            fallback_dir: dir.join("data"),
            timestamp_override: Some(4245),
        };
        app.settings.export_format = ExportFormat::Typst;
        app.settings.pandoc = Some(hanging.clone());
        app.session = Session::new(vec![terminal_entry(301)]);
        app.session.select(Some(301));
        app.input = "keep me".to_string();
        app.help_open = false;
        app.settings.layout = layout;
        let size = egui::vec2(720.0, 520.0);
        for _ in 0..2 {
            let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
        }
        let session_before = app.session.clone();
        let input_before = app.input.clone();
        let (_, texts, _, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
        let pos = texts
            .iter()
            .find(|text| text.text == "Export")
            .map(|text| text.rect.center())
            .unwrap_or_else(|| panic!("{layout:?}: Export button missing"));
        for events in click_positions(egui::PointerButton::Primary, pos) {
            let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, events);
        }
        assert!(app.export.is_running(), "{layout:?}: export did not start");

        let (update, texts, _, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let cancel_text = find_app_text(&texts, "Cancel");
        assert!(
            screen.contains_rect(cancel_text.rect),
            "{layout:?}: Cancel outside narrow window: {:?}",
            cancel_text.rect
        );
        let (cancel_id, cancel_node) =
            find_app_accesskit_node(&update, egui::accesskit::Role::Button, "Cancel");
        assert!(
            cancel_node.supports_action(egui::accesskit::Action::Focus)
                && cancel_node.supports_action(egui::accesskit::Action::Click),
            "{layout:?}: Cancel must be keyboard/accessibly actionable"
        );

        let _ = render_chrome_accesskit_frame(
            &ctx,
            &mut app,
            size,
            vec![accesskit_action_event(
                egui::accesskit::Action::Click,
                cancel_id,
            )],
        );
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            app.export.poll();
            if !app.export.is_running() {
                break;
            }
            assert!(Instant::now() < deadline, "cancel did not stop export");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(app.export.last_was_cancelled());

        let (update, texts, _, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
        let cancelled = find_app_text(&texts, "Export cancelled.");
        assert!(
            screen.contains_rect(cancelled.rect),
            "{layout:?}: cancellation notice outside narrow window: {:?}",
            cancelled.rect
        );
        assert!(
            texts
                .iter()
                .all(|text| text.text != "Export failed: Export cancelled."),
            "{layout:?}: cancellation reported as failure"
        );
        let (_, export_node) =
            find_app_accesskit_node(&update, egui::accesskit::Role::Button, "Export");
        assert!(
            !export_node.is_disabled(),
            "{layout:?}: Export must be re-enabled after cancellation"
        );
        assert_eq!(app.session.entries, session_before.entries);
        assert_eq!(app.session.selected, session_before.selected);
        assert_eq!(app.input, input_before);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn result_error_and_plot_copy_actions_confirm_visibly_and_accessible_without_side_effects() {
    let size = egui::vec2(1100.0, 760.0);
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        for card in ["result", "error", "plot"] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            let mut app = LocalCasApp::test_app(&ctx);
            set_test_scheme(&ctx, &mut app, "high_contrast");
            app.help_open = false;
            app.settings.layout = layout;
            let id = 411;
            let entry = match card {
                "result" => {
                    let mut entry = terminal_entry(id);
                    entry.input = "x^2".to_string();
                    entry.latex = Some("x^2".to_string());
                    entry.sage_display = "sage: x^2".to_string();
                    entry.outcome = Outcome::Value {
                        latex: Some("x^2".to_string()),
                        text: "x^2".to_string(),
                        stdout: String::new(),
                    };
                    entry
                }
                "error" => HistoryEntry {
                    input: "x + 1".to_string(),
                    latex: None,
                    sage_display: "sage: x + 1".to_string(),
                    outcome: Outcome::Error {
                        message: "runtime failure".to_string(),
                    },
                    ..terminal_entry(id)
                },
                _ => HistoryEntry {
                    input: "plot(x^2)".to_string(),
                    latex: None,
                    sage_display: "sage: plot(x^2)".to_string(),
                    outcome: Outcome::Plot {
                        image_path: "missing-confirm-plot.png".into(),
                        background: [0, 0, 0],
                    },
                    ..terminal_entry(id)
                },
            };
            app.session = Session::new(vec![entry]);
            app.session.select(Some(id));
            app.typst.set_ready_for_test(id, "x^2", "x^2");
            set_editor_input_at(&mut app, "keep me", "keep me".len());
            for _ in 0..4 {
                let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
            }
            let session_before = app.session.clone();
            let input_before = app.input.clone();
            let focus_before = ctx.memory(|memory| memory.focused());

            let actions: &[(&str, &str)] = match card {
                "result" => &[
                    ("Copy LaTeX", "Copied LaTeX."),
                    ("Copy Typst", "Copied Typst."),
                    ("Copy Sage", "Copied Sage."),
                    ("Copy text", "Copied text."),
                ],
                _ => &[("Copy Sage", "Copied Sage.")],
            };
            for (label, expected) in actions {
                let (_, texts, _, _, _) =
                    render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
                let pos = texts
                    .iter()
                    .find(|text| text.text == *label)
                    .map(|text| text.rect.center())
                    .unwrap_or_else(|| {
                        panic!(
                            "{layout:?} {card}: missing `{label}`; texts: {:?}",
                            texts.iter().map(|text| &text.text).collect::<Vec<_>>()
                        )
                    });
                for events in click_positions(egui::PointerButton::Primary, pos) {
                    let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, events);
                }
                let (update, texts, _, _, _) =
                    render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
                let confirmation = find_app_text(&texts, expected);
                assert!(
                    confirmation.rect.width() > 0.0 && confirmation.rect.height() > 0.0,
                    "{layout:?} {card}: `{expected}` not visible"
                );
                let (_, node) =
                    find_app_accesskit_node(&update, egui::accesskit::Role::Status, expected);
                assert!(
                    !node.is_hidden(),
                    "{layout:?} {card}: `{expected}` hidden from accessibility"
                );
                assert_eq!(app.session.entries, session_before.entries);
                assert_eq!(app.session.selected, session_before.selected);
                assert_eq!(app.input, input_before);
                assert_eq!(
                    ctx.memory(|memory| memory.focused()),
                    focus_before,
                    "{layout:?} {card}: copy `{label}` moved focus"
                );
            }
        }
    }
}

#[test]
fn export_failure_is_reported_inline_in_shared_header() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let dir = test_output_dir("failure");
    app.export_output = ExportOutputConfig {
        downloads_dir: Some(dir.join("downloads")),
        fallback_dir: dir.join("data"),
        timestamp_override: Some(4244),
    };
    app.settings.export_format = ExportFormat::Typst;
    app.settings.pandoc = Some("/nonexistent/localcas-pandoc".to_string());
    app.session = Session::new(vec![terminal_entry(1)]);
    let snapshot = app.session.clone();

    let size = egui::vec2(1100.0, 760.0);
    let texts = render_header(&ctx, &mut app, size, vec![]);
    let pos = texts
        .iter()
        .find(|(text, _)| text == "Export")
        .map(|(_, rect)| rect.center())
        .expect("Export button");
    for events in click_positions(egui::PointerButton::Primary, pos) {
        let _ = render_header(&ctx, &mut app, size, events);
    }
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        app.export.poll();
        if !app.export.is_running() {
            break;
        }
        assert!(Instant::now() < deadline, "failed export did not finish");
        std::thread::sleep(Duration::from_millis(10));
    }
    let texts = chrome_texts(&ctx, &mut app, size);
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(all.contains("Export failed"), "error missing: {all}");
    assert!(all.contains("pandoc"), "underlying error missing: {all}");
    assert_eq!(app.session.entries, snapshot.entries);
    assert!(
        !dir.join("downloads").exists()
            || std::fs::read_dir(dir.join("downloads"))
                .unwrap()
                .next()
                .is_none()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_dialog_renders_export_fields_and_cancel_restores_drafts() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.settings_open = true;
    let size = egui::vec2(1000.0, 1200.0);
    let render = |app: &mut LocalCasApp, events: Vec<egui::Event>| {
        let output = ctx.run_ui(raw_input(size, events), |ui| {
            app.settings_dialog_ui(ui.ctx());
        });
        let texts = rendered_texts(&output);
        output.drop_without_applying_deltas();
        texts
    };
    let _ = render(&mut app, vec![]);
    let texts = render(&mut app, vec![]);
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    for needle in [
        "Export format",
        "PDF",
        "Typst",
        "LaTeX",
        "Typst template",
        "LaTeX preamble",
        "Clean export (typeset only)",
        "LOCALCAS_HISTORY_BODY",
        "template text. Leave blank",
        "preamble prefix. Leave blank",
        "does not invoke a compiler",
    ] {
        assert!(all.contains(needle), "settings missing {needle:?}: {all}");
    }
    assert!(
        !all.contains("text.  ") && !all.contains("prefix.  "),
        "settings explanation contains collapsed-looking long gaps: {all}"
    );

    let typst_pos = texts
        .iter()
        .find(|(text, _)| text == "Typst")
        .map(|(_, rect)| rect.center())
        .expect("Typst radio");
    for events in click_positions(egui::PointerButton::Primary, typst_pos) {
        let _ = render(&mut app, events);
    }
    assert_eq!(app.settings_export_format, ExportFormat::Typst);

    let clean_pos = {
        let texts = render(&mut app, vec![]);
        let _ = render(&mut app, vec![]);
        let texts2 = render(&mut app, vec![]);
        let _ = texts;
        texts2
            .iter()
            .find(|(text, _)| text == "Clean export (typeset only)")
            .map(|(_, rect)| rect.center())
            .expect("Clean export checkbox")
    };
    for events in click_positions(egui::PointerButton::Primary, clean_pos) {
        let _ = render(&mut app, events);
    }
    let _ = render(&mut app, vec![]);
    assert!(app.settings_export_clean, "checkbox should update draft");

    let cancel_pos = {
        let texts = render(&mut app, vec![]);
        texts
            .iter()
            .find(|(text, _)| text == "Cancel")
            .map(|(_, rect)| rect.center())
            .expect("Cancel button")
    };
    for events in click_positions(egui::PointerButton::Primary, cancel_pos) {
        let _ = render(&mut app, events);
    }
    assert!(!app.settings_open);
    assert_eq!(app.settings.export_format, ExportFormat::Pdf);
    assert!(!app.settings.export_clean);
    assert_eq!(app.settings_export_format, ExportFormat::Pdf);
    assert!(!app.settings_export_clean);
}

#[test]
fn settings_keyboard_open_focuses_dialog_control_and_traps_tab_cycle() {
    let ctx = egui::Context::default();
    let size = egui::vec2(1100.0, 760.0);
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = true;
    app.help_explicit_narrow = false;
    for _ in 0..2 {
        let _ = full_app_frame(&ctx, &mut app, size, vec![]);
    }
    assert!(input_has_focus(&ctx), "editor should start focused");

    let (_, focused) = full_app_frame(
        &ctx,
        &mut app,
        size,
        vec![assist_key(egui::Key::Comma, egui::Modifiers::COMMAND)],
    );
    assert!(app.settings_open, "Ctrl+, should open Settings");
    let initial = focused.expect("Settings should focus a dialog control immediately");
    assert_ne!(initial, input::input_id());
    let modal_layer = egui::Modal::default_area(egui::Id::unique("localcas_settings")).layer();
    let initial_response = focused_response(&ctx, Some(initial)).expect("focused dialog response");
    assert_eq!(
        initial_response.layer_id, modal_layer,
        "initial focus {initial_response:?} must be in dialog layer"
    );

    // Tab cycles only through dialog-layer controls (wrapping back to the start).
    let mut cycle = vec![initial];
    let mut current = initial;
    for _ in 0..80 {
        let (_, focused) = full_app_frame(
            &ctx,
            &mut app,
            size,
            vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
        );
        let Some(id) = focused else {
            continue;
        };
        assert_ne!(id, input::input_id());
        let response = focused_response(&ctx, Some(id)).expect("focused response");
        assert_eq!(
            response.layer_id, modal_layer,
            "Tab focus {response:?} must stay in dialog, not obscured background"
        );
        if id != current {
            current = id;
            if id == initial {
                break;
            }
            cycle.push(id);
        }
    }
    assert!(
        cycle.len() >= 3,
        "Tab did not cycle through dialog controls: {cycle:?}"
    );
    assert_eq!(
        current, initial,
        "Tab should wrap around to the initial dialog control; cycle {cycle:?}"
    );

    // Shift+Tab from the initial control wraps to another dialog control.
    let (_, focused) = full_app_frame(
        &ctx,
        &mut app,
        size,
        vec![assist_key(egui::Key::Tab, egui::Modifiers::SHIFT)],
    );
    let previous = focused.unwrap_or_else(|| {
        full_app_frame(&ctx, &mut app, size, vec![])
            .1
            .expect("Shift+Tab should focus a dialog control")
    });
    assert_ne!(previous, input::input_id());
    let response = focused_response(&ctx, Some(previous)).expect("focused response");
    assert_eq!(
        response.layer_id, modal_layer,
        "Shift+Tab focus {response:?} must stay in dialog, not obscured background"
    );
}

#[test]
fn settings_escape_closes_and_returns_focus_to_editor() {
    let ctx = egui::Context::default();
    let size = egui::vec2(1100.0, 760.0);
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    set_editor_input_at(&mut app, "2 + 5", 5);
    for _ in 0..2 {
        let _ = full_app_frame(&ctx, &mut app, size, vec![]);
    }
    assert!(input_has_focus(&ctx), "editor should start focused");

    let _ = full_app_frame(
        &ctx,
        &mut app,
        size,
        vec![assist_key(egui::Key::Comma, egui::Modifiers::COMMAND)],
    );
    assert!(app.settings_open);
    assert!(!input_has_focus(&ctx), "editor focus should move to dialog");

    let _ = full_app_frame(
        &ctx,
        &mut app,
        size,
        vec![assist_key(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert!(!app.settings_open, "Esc should close Settings");
    assert_eq!(app.input, "2 + 5", "Esc must not clear editor input");
    assert!(
        input_has_focus(&ctx),
        "closing Settings should return focus to the editor"
    );
    let (_, focused) = full_app_frame(&ctx, &mut app, size, vec![]);
    assert_eq!(focused, Some(input::input_id()));
    assert!(input_has_focus(&ctx));
    assert_eq!(app.input, "2 + 5");
}

#[test]
fn settings_modal_exposes_dialog_name_and_labelled_backend_control() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let size = egui::vec2(1100.0, 760.0);
    let mut app = LocalCasApp::test_app(&ctx);
    app.open_settings(&ctx);
    let mut update = None;
    for _ in 0..2 {
        let output = ctx.run_ui(raw_input(size, vec![]), |ui| {
            app.settings_dialog_ui(ui.ctx());
        });
        update = output.platform_output.accesskit_update.clone();
        output.drop_without_applying_deltas();
    }
    let update = update.expect("accesskit update");
    let (_, dialog) = find_app_accesskit_node(&update, egui::accesskit::Role::Dialog, "Settings");
    assert_eq!(dialog.role(), egui::accesskit::Role::Dialog);
    let (_, combo) = update
        .nodes
        .iter()
        .find(|(_, node)| {
            node.role() == egui::accesskit::Role::ComboBox && !node.labelled_by().is_empty()
        })
        .expect("CAS backend combo should be labelled by its visible label");
    assert!(
        combo
            .labelled_by()
            .iter()
            .all(|id| update.nodes.iter().any(|(node_id, _)| node_id == id)),
        "combo labelled_by must reference existing nodes"
    );
}

#[test]
fn settings_modal_keeps_save_cancel_reachable_and_save_persists_export_fields() {
    for size in [egui::vec2(1100.0, 760.0), egui::vec2(720.0, 520.0)] {
        let ctx = egui::Context::default();
        let dir = test_output_dir("settings-save");
        let config = dir.join("config");
        let mut app = LocalCasApp::test_app(&ctx);
        app.config_dir = config.clone();
        app.settings_open = true;
        let render = |app: &mut LocalCasApp, events: Vec<egui::Event>| {
            let output = ctx.run_ui(raw_input(size, events), |ui| {
                app.settings_dialog_ui(ui.ctx());
            });
            let texts = rendered_texts(&output);
            output.drop_without_applying_deltas();
            texts
        };
        let _ = render(&mut app, vec![]);
        let texts = render(&mut app, vec![]);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let find_rect = |label: &str| {
            texts
                .iter()
                .find(|(text, _)| text == label)
                .map(|(_, rect)| *rect)
                .unwrap_or_else(|| {
                    panic!(
                        "missing {label:?} at {size:?}; texts: {:?}",
                        texts.iter().map(|(t, _)| t).collect::<Vec<_>>()
                    )
                })
        };
        let save_rect = find_rect("Save");
        let cancel_rect = find_rect("Cancel");
        for (label, rect) in [("Save", save_rect), ("Cancel", cancel_rect)] {
            assert!(
                rect.width() > 1.0
                    && rect.height() > 1.0
                    && rect.min.x >= screen.min.x - 0.5
                    && rect.min.y >= screen.min.y - 0.5
                    && rect.max.x <= screen.max.x + 0.5
                    && rect.max.y <= screen.max.y + 0.5,
                "{label} not reachable at {size:?}: rect {rect:?}, screen {screen:?}"
            );
        }

        // Cancel is clickable and does not persist drafts/file.
        for events in click_positions(egui::PointerButton::Primary, cancel_rect.center()) {
            let _ = render(&mut app, events);
        }
        assert!(!app.settings_open, "Cancel click failed at {size:?}");
        assert!(!config.join("settings.json").exists());

        // Set drafts and click Save; all export fields must persist to settings.json.
        app.settings_open = true;
        let template = "// SAVE_TEMPLATE\n// LOCALCAS_HISTORY_BODY";
        let preamble = "\\documentclass{article}\n% SAVE_PREAMBLE";
        app.settings_export_format = ExportFormat::Typst;
        app.settings_export_typst_template = template.to_string();
        app.settings_export_latex_preamble = preamble.to_string();
        app.settings_export_clean = true;
        let _ = render(&mut app, vec![]);
        let texts = render(&mut app, vec![]);
        let save_pos = texts
            .iter()
            .find(|(text, _)| text == "Save")
            .map(|(_, rect)| rect.center())
            .unwrap_or_else(|| {
                panic!(
                    "Save button missing at {size:?}; texts: {:?}",
                    texts.iter().map(|(t, _)| t).collect::<Vec<_>>()
                )
            });
        for events in click_positions(egui::PointerButton::Primary, save_pos) {
            let _ = render(&mut app, events);
        }
        assert!(!app.settings_open, "Save click failed at {size:?}");
        assert_eq!(app.settings.export_format, ExportFormat::Typst);
        assert_eq!(
            app.settings.export_typst_template.as_deref(),
            Some(template)
        );
        assert_eq!(
            app.settings.export_latex_preamble.as_deref(),
            Some(preamble)
        );
        assert!(app.settings.export_clean);

        let settings_path = config.join("settings.json");
        assert!(
            settings_path.is_file(),
            "settings.json not written at {size:?}"
        );
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&settings_path).unwrap()).unwrap();
        assert_eq!(saved["export_format"], "Typst");
        assert_eq!(saved["export_typst_template"], template);
        assert_eq!(saved["export_latex_preamble"], preamble);
        assert_eq!(saved["export_clean"], true);
        let loaded = load_settings(&config);
        assert_eq!(loaded.export_format, ExportFormat::Typst);
        assert_eq!(loaded.export_typst_template.as_deref(), Some(template));
        assert_eq!(loaded.export_latex_preamble.as_deref(), Some(preamble));
        assert!(loaded.export_clean);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

fn constants_test_catalog() -> crate::constants::ConstantsCatalog {
    use crate::sage::protocol::{ConstantEntry, Response};
    let response = Response::Constants {
        id: 1,
        ok: true,
        available: true,
        codata: Some("CODATA 2022".into()),
        entries: vec![ConstantEntry {
            name: "speed_of_light_in_vacuum".into(),
            title: "speed of light in vacuum".into(),
            aliases: vec!["c".into(), "speed_of_light".into()],
            scipy_key: "speed of light in vacuum".into(),
            value: "299792458.0".into(),
            unit: "m s^-1".into(),
            uncertainty: "0.0".into(),
            relative_uncertainty: "0.0".into(),
        }],
        error: None,
    };
    crate::constants::ConstantsCatalog::from_response(response).expect("fixture catalog")
}

fn render_chrome_frame(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> Vec<(String, egui::Rect)> {
    let output = ctx.run_ui(raw_input(size, events), |ui| {
        let available_width = ui.ctx().content_rect().width();
        app.chrome_ui(ui, available_width);
    });
    let texts = rendered_texts(&output);
    output.drop_without_applying_deltas();
    texts
}

fn render_chrome_with_shortcuts(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> Vec<(String, egui::Rect)> {
    let output = ctx.run_ui(raw_input(size, events), |ui| {
        let available_width = app.handle_global_shortcuts(ui.ctx());
        app.chrome_ui(ui, available_width);
    });
    let texts = rendered_texts(&output);
    output.drop_without_applying_deltas();
    texts
}

fn expand_help_details_in_chrome(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    size: egui::Vec2,
) -> Vec<(String, egui::Rect)> {
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    let texts = render_chrome_frame(ctx, app, size, vec![]);
    if !app.help_details.expanded() {
        let pos = texts
            .iter()
            .find(|(text, _)| text == "Details")
            .unwrap_or_else(|| {
                panic!(
                    "Details disclosure missing in chrome; texts: {:?}",
                    texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
                )
            })
            .1
            .center();
        for events in click_positions(egui::PointerButton::Primary, pos) {
            let _ = render_chrome_frame(ctx, app, size, events);
        }
        assert!(
            app.help_details.expanded(),
            "clicking Details must expand the help panel disclosure"
        );
    }
    render_chrome_frame(ctx, app, size, vec![])
}

#[test]
fn header_examples_tooltip_mentions_constants_and_opens_examples_tab() {
    let ctx = egui::Context::default();
    ctx.all_styles_mut(|style| {
        style.interaction.tooltip_delay = 0.0;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let mut app = LocalCasApp::test_app(&ctx);
    let size = egui::vec2(1100.0, 760.0);
    let texts = render_header(&ctx, &mut app, size, vec![]);
    let examples_pos = texts
        .iter()
        .find(|(text, _)| text == "Examples")
        .map(|(_, rect)| rect.center())
        .expect("Examples button");
    let mut tooltip_texts = Vec::new();
    for _ in 0..3 {
        let texts = render_header(
            &ctx,
            &mut app,
            size,
            vec![egui::Event::PointerMoved(examples_pos)],
        );
        tooltip_texts.extend(texts.into_iter().map(|(text, _)| text));
    }
    assert!(
        tooltip_texts
            .iter()
            .any(|text| text.to_ascii_lowercase().contains("constants")),
        "Examples tooltip must mention constants; saw {tooltip_texts:?}"
    );
    for events in click_positions(egui::PointerButton::Primary, examples_pos) {
        let _ = render_header(&ctx, &mut app, size, events);
    }
    assert!(app.browser.open);
    assert_eq!(app.browser.tab, BrowserTab::Examples);
}

#[test]
fn help_constants_catalog_button_opens_constants_tab_in_rail_and_desk() {
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        app.settings.layout = layout;
        app.help_open = true;
        app.help_explicit_narrow = false;
        let size = egui::vec2(1280.0, 9000.0);
        let _ = render_chrome_frame(&ctx, &mut app, size, vec![]);
        let texts = expand_help_details_in_chrome(&ctx, &mut app, size);
        let pos = texts
            .iter()
            .find(|(text, _)| text == "Constants catalog")
            .map(|(_, rect)| rect.center())
            .unwrap_or_else(|| {
                panic!(
                    "{layout:?} layout help panel missing Constants catalog button; texts: {:?}",
                    texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
                )
            });
        for events in click_positions(egui::PointerButton::Primary, pos) {
            let _ = render_chrome_frame(&ctx, &mut app, size, events);
        }
        assert!(
            app.browser.open,
            "{layout:?} layout Constants catalog button must open the browser"
        );
        assert_eq!(
            app.browser.tab,
            BrowserTab::Constants,
            "{layout:?} layout Constants catalog button must select the Constants tab"
        );
    }
}

#[test]
fn guide_reference_help_button_opens_guide_tab_in_rail_and_desk() {
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        app.settings.layout = layout;
        app.help_open = true;
        app.help_explicit_narrow = false;
        let size = egui::vec2(1280.0, 9000.0);
        let _ = render_chrome_frame(&ctx, &mut app, size, vec![]);
        let texts = expand_help_details_in_chrome(&ctx, &mut app, size);
        let pos = texts
            .iter()
            .find(|(text, _)| text == "Guide & reference")
            .map(|(_, rect)| rect.center())
            .unwrap_or_else(|| {
                panic!(
                    "{layout:?} layout help panel missing Guide & reference button; texts: {:?}",
                    texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
                )
            });
        for events in click_positions(egui::PointerButton::Primary, pos) {
            let _ = render_chrome_frame(&ctx, &mut app, size, events);
        }
        assert!(
            app.browser.open,
            "{layout:?} layout Guide & reference button must open the browser"
        );
        assert_eq!(
            app.browser.tab,
            BrowserTab::Guide,
            "{layout:?} layout Guide & reference button must select the Guide tab"
        );
    }
}

#[test]
fn applying_guide_example_action_loads_input_without_running_or_auto_focus_loss() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let example = crate::help::all_guide_examples()
        .into_iter()
        .next()
        .expect("at least one guide example");
    app.browser.open_guide();
    app.input = "old guide draft".into();
    app.focus_input = false;
    app.pending_cursor = None;
    app.apply_browser_action(load_guide_example_action(example));
    assert_eq!(app.input, example.input);
    assert!(!app.browser.open);
    assert!(
        app.session.entries.is_empty(),
        "Guide example must not auto-run"
    );
    assert!(app.focus_input, "Guide example must focus the input");
    assert_eq!(app.pending_cursor, Some(example.input.len()));
    assert!(app.compiled_input.is_some());
    assert!(app.diagnostics.is_empty());
}

#[test]
fn bridge_constants_events_populate_browser_and_restart_clears_scipy_entries() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let (bridge, event_tx) = BridgeHandle::test_channel();
    app.bridge = bridge;
    assert_eq!(app.browser.constants_status, ConstantsLoadState::Loading);
    assert_eq!(app.browser.constants_catalog.sage_entries().count(), 12);

    event_tx
        .send(BridgeEvent::ConstantsLoaded {
            outcome: Ok(constants_test_catalog()),
        })
        .unwrap();
    app.poll_bridge_events();
    assert_eq!(app.browser.constants_status, ConstantsLoadState::Ready);
    assert_eq!(app.browser.constants_catalog.sage_entries().count(), 12);
    assert_eq!(app.browser.constants_catalog.scipy_entries().count(), 1);
    assert!(app
        .browser
        .select_constant("scipy:speed_of_light_in_vacuum"));

    // Worker restart clears SciPy entries and SciPy selection; Sage remains.
    event_tx
        .send(BridgeEvent::Status(BridgeStatus::Restarting))
        .unwrap();
    app.poll_bridge_events();
    assert_eq!(app.browser.constants_status, ConstantsLoadState::Loading);
    assert_eq!(app.browser.constants_catalog.sage_entries().count(), 12);
    assert_eq!(app.browser.constants_catalog.scipy_entries().count(), 0);
    assert!(app.browser.selected_constant_id.is_none());

    // The next generation's automatic load repopulates the physical catalog.
    event_tx
        .send(BridgeEvent::ConstantsLoaded {
            outcome: Ok(constants_test_catalog()),
        })
        .unwrap();
    app.poll_bridge_events();
    assert_eq!(app.browser.constants_status, ConstantsLoadState::Ready);
    assert_eq!(app.browser.constants_catalog.scipy_entries().count(), 1);

    // A transport/protocol error keeps Sage entries but reports an error with
    // a Retry state.
    event_tx
        .send(BridgeEvent::ConstantsLoaded {
            outcome: Err("transport failed without network".into()),
        })
        .unwrap();
    app.poll_bridge_events();
    assert_eq!(
        app.browser.constants_status,
        ConstantsLoadState::Error("transport failed without network".into())
    );
    assert_eq!(app.browser.constants_catalog.sage_entries().count(), 12);
    assert_eq!(app.browser.constants_catalog.scipy_entries().count(), 0);

    // A bridge status error also surfaces in the constants state while Sage
    // mathematical constants stay usable.
    event_tx
        .send(BridgeEvent::Status(BridgeStatus::Error(
            "worker boom".into(),
        )))
        .unwrap();
    app.poll_bridge_events();
    assert_eq!(
        app.browser.constants_status,
        ConstantsLoadState::Error("worker boom".into())
    );
    assert_eq!(app.browser.constants_catalog.sage_entries().count(), 12);
    assert_eq!(app.browser.constants_catalog.scipy_entries().count(), 0);

    event_tx
        .send(BridgeEvent::Status(BridgeStatus::Starting))
        .unwrap();
    app.poll_bridge_events();
    assert_eq!(app.browser.constants_status, ConstantsLoadState::Loading);
    assert_eq!(app.browser.constants_catalog.sage_entries().count(), 12);
}

#[test]
fn applying_browser_insert_action_loads_constant_without_running_or_auto_focus_loss() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.browser.open_constants();
    app.input = "old draft".into();
    app.focus_input = false;
    app.pending_cursor = None;
    app.apply_browser_action(BrowserAction {
        load_input: Some("#c".into()),
        close: true,
        refresh_constants: false,
        formula_calculation: None,
    });
    assert_eq!(app.input, "#c");
    assert!(!app.browser.open);
    assert!(app.session.entries.is_empty(), "Insert must not auto-run");
    assert!(app.focus_input, "Insert must focus the input");
    assert_eq!(app.pending_cursor, Some(2));
    assert!(app.compiled_input.is_some());
    assert!(app.diagnostics.is_empty());

    app.browser.open_constants();
    app.focus_input = false;
    app.apply_browser_action(BrowserAction {
        load_input: Some("golden_ratio".into()),
        close: true,
        refresh_constants: false,
        formula_calculation: None,
    });
    assert_eq!(app.input, "golden_ratio");
    assert!(!app.browser.open);
    assert!(app.session.entries.is_empty(), "Insert must not auto-run");
    assert!(app.focus_input);
    assert_eq!(app.pending_cursor, Some("golden_ratio".len()));

    // A refresh-only action preserves the open browser and input draft.
    app.browser.open_constants();
    app.input = "keep draft".into();
    app.apply_browser_action(BrowserAction {
        refresh_constants: true,
        ..Default::default()
    });
    assert_eq!(app.input, "keep draft");
    assert!(app.browser.open);
    assert_eq!(app.browser.tab, BrowserTab::Constants);
}

fn integral_value_entry(id: u64, input: &str) -> HistoryEntry {
    HistoryEntry {
        id,
        backend: crate::cas::BackendId::Sage,
        input: input.to_string(),
        latex: Some(r"\int x^{2}\,dx".to_string()),
        sage_display: "integrate(x**2, x)".to_string(),
        kind: crate::mathlang::CalculationKind::Expression,
        outcome: Outcome::Value {
            latex: Some(r"\frac{1}{3} \, x^{3}".to_string()),
            text: "1/3*x^3".to_string(),
            stdout: String::new(),
        },
        created_at_secs: id,
    }
}

#[test]
fn show_steps_ui_is_hidden_for_non_integrals_and_existing_steps_input() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    for (input, outcome) in [
        (
            "sin(x)",
            Outcome::Value {
                latex: Some("sin(x)".to_string()),
                text: "sin(x)".to_string(),
                stdout: String::new(),
            },
        ),
        (
            "steps(int x^2 dx)",
            Outcome::Value {
                latex: Some("x^3/3".to_string()),
                text: "x^3/3".to_string(),
                stdout: String::new(),
            },
        ),
        ("int x^2 dx", Outcome::Pending),
        ("int x^2 dx", Outcome::Cancelled),
    ] {
        let mut entry = integral_value_entry(40, input);
        entry.outcome = outcome;
        let id = entry.id;
        app.session = Session::new(vec![entry]);
        app.session.select(Some(id));
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            app.settings.layout = layout;
            let size = egui::vec2(1100.0, 760.0);
            let texts = match layout {
                LayoutMode::Rail => render_rail(&ctx, &mut app, size, vec![]),
                LayoutMode::Desk => render_desk(&ctx, &mut app, size, vec![]),
            };
            assert!(
                texts.iter().all(|(text, _)| text != "Show steps"),
                "{layout:?} displayed Show steps for {input:?}: {:?}",
                texts.iter().map(|(t, _)| t).collect::<Vec<_>>()
            );
        }
    }
}

fn next_steps_entry(id: u64, input: &str) -> HistoryEntry {
    HistoryEntry {
        id,
        backend: crate::cas::BackendId::Sage,
        input: input.to_string(),
        latex: None,
        sage_display: format!("sage_display_{id}"),
        kind: crate::mathlang::CalculationKind::Expression,
        outcome: Outcome::Value {
            latex: None,
            text: "result".to_string(),
            stdout: String::new(),
        },
        created_at_secs: id,
    }
}

fn submit_next_step_actions(input: &str) -> Vec<(crate::assist::NextStepKind, String)> {
    crate::assist::next_step_actions(input)
        .into_iter()
        .filter_map(|action| match action {
            crate::assist::NextStepAction::Submit { kind, input, .. } => Some((kind, input)),
            crate::assist::NextStepAction::Convert { .. } => None,
        })
        .collect()
}

fn button_center(texts: &[(String, egui::Rect)], label: &str) -> egui::Pos2 {
    texts
        .iter()
        .find(|(text, _)| text == label)
        .map(|(_, rect)| rect.center())
        .unwrap_or_else(|| {
            panic!(
                "missing `{label}`; texts: {:?}",
                texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
            )
        })
}

fn render_settings_dialog(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> Vec<(String, egui::Rect)> {
    let output = ctx.run_ui(raw_input(size, events), |ui| {
        app.settings_dialog_ui(ui.ctx());
    });
    let texts = rendered_texts(&output);
    output.drop_without_applying_deltas();
    texts
}

fn backend_selector_label(registry: &BackendRegistry, id: BackendId) -> String {
    let name = registry.display_name(id);
    if id == BackendId::Sage {
        format!("{name} (default)")
    } else {
        name
    }
}

fn find_backend_option(
    texts: &[(String, egui::Rect)],
    label: &str,
) -> Option<(String, egui::Rect)> {
    let prefix = format!("{label} — ");
    texts
        .iter()
        .find(|(text, _)| text.starts_with(&prefix))
        .cloned()
}

fn open_backend_dropdown(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    size: egui::Vec2,
) -> Vec<(String, egui::Rect)> {
    let _ = render_settings_dialog(ctx, app, size, vec![]);
    let texts = render_settings_dialog(ctx, app, size, vec![]);
    let any_other_option = app
        .registry
        .manifests()
        .into_iter()
        .filter_map(|manifest| manifest.backend_id())
        .filter(|id| *id != app.settings_backend)
        .any(|id| {
            find_backend_option(&texts, &backend_selector_label(&app.registry, id)).is_some()
        });
    if any_other_option {
        return texts;
    }
    let label = backend_selector_label(&app.registry, app.settings_backend);
    let selected = find_backend_option(&texts, &label).unwrap_or_else(|| {
        panic!(
            "missing backend dropdown `{label}`; texts: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        )
    });
    for events in click_positions(egui::PointerButton::Primary, selected.1.center()) {
        let _ = render_settings_dialog(ctx, app, size, events);
    }
    let _ = render_settings_dialog(ctx, app, size, vec![]);
    let texts = render_settings_dialog(ctx, app, size, vec![]);
    assert!(
        app.registry
            .manifests()
            .into_iter()
            .filter_map(|manifest| manifest.backend_id())
            .filter(|id| *id != app.settings_backend)
            .any(|id| {
                find_backend_option(&texts, &backend_selector_label(&app.registry, id)).is_some()
            }),
        "backend dropdown did not open; texts: {:?}",
        texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
    );
    texts
}

fn select_backend_option(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    size: egui::Vec2,
    label: &str,
) -> Vec<(String, egui::Rect)> {
    let texts = open_backend_dropdown(ctx, app, size);
    let option = find_backend_option(&texts, label).unwrap_or_else(|| {
        panic!(
            "missing backend option `{label}`; texts: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        )
    });
    for events in click_positions(egui::PointerButton::Primary, option.1.center()) {
        let _ = render_settings_dialog(ctx, app, size, events);
    }
    let _ = render_settings_dialog(ctx, app, size, vec![]);
    render_settings_dialog(ctx, app, size, vec![])
}

#[test]
fn next_steps_render_expected_submit_actions_across_layouts_schemes_and_sizes() {
    let cases: [(&str, &[&str]); 6] = [
        (
            "x^2 - 1",
            &["Plot", "Differentiate", "Integrate", "Solve = 0"],
        ),
        ("x + y", &[]),
        ("5 m + 2 s", &[]),
        ("[1,2;3,4]", &["det", "inverse", "eigenvalues", "transpose"]),
        (
            "[[1,2],[3,4]]",
            &["det", "inverse", "eigenvalues", "transpose"],
        ),
        ("[1;2;3]", &["transpose"]),
    ];
    let sizes = [
        ("standard", egui::vec2(1100.0, 760.0)),
        ("minimum", egui::vec2(720.0, 520.0)),
        ("narrow", egui::vec2(360.0, 520.0)),
    ];
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            for (size_label, size) in sizes {
                for (input, expected) in cases {
                    let ctx = egui::Context::default();
                    let scheme = scheme_by_id(scheme_id);
                    apply_visuals(&ctx, &scheme);
                    let mut app = LocalCasApp::test_app(&ctx);
                    app.help_open = false;
                    app.settings.layout = layout;
                    app.session = Session::new(vec![next_steps_entry(70, input)]);
                    app.session.select(Some(70));
                    let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
                    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
                    let context = format!("{scheme_id} {layout:?} {size_label} `{input}`");
                    assert!(
                        !all.contains(&"Convert to…"),
                        "{context}: Convert must be deferred to Task 3; texts: {all:?}"
                    );
                    if expected.is_empty() {
                        assert!(
                            !all.contains(&"Next steps"),
                            "{context}: Next steps row must be hidden; texts: {all:?}"
                        );
                        continue;
                    }
                    assert!(
                        all.contains(&"Next steps"),
                        "{context}: missing Next steps label; texts: {all:?}"
                    );
                    for label in expected {
                        assert_eq!(
                            all.iter().filter(|text| **text == *label).count(),
                            1,
                            "{context}: expected one `{label}`; texts: {all:?}"
                        );
                    }
                    for label in ["Plot", "Differentiate", "Integrate", "Solve = 0"] {
                        if !expected.contains(&label) {
                            assert!(
                                !all.contains(&label),
                                "{context}: unexpected `{label}`; texts: {all:?}"
                            );
                        }
                    }
                    for label in ["det", "inverse", "eigenvalues", "transpose"] {
                        if !expected.contains(&label) {
                            assert!(
                                !all.contains(&label),
                                "{context}: unexpected `{label}`; texts: {all:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn next_steps_hide_for_unsupported_outcomes_kinds_and_no_action_entries() {
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        app.help_open = false;
        app.settings.layout = layout;
        let size = egui::vec2(1100.0, 760.0);

        for outcome in [
            Outcome::Pending,
            Outcome::Cancelled,
            Outcome::Error {
                message: "failed".to_string(),
            },
            Outcome::Plot {
                image_path: "missing.png".into(),
                background: [0, 0, 0],
            },
        ] {
            let mut entry = next_steps_entry(71, "x^2 - 1");
            entry.outcome = outcome;
            app.session = Session::new(vec![entry]);
            app.session.select(Some(71));
            let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            assert!(
                texts.iter().all(|(text, _)| text != "Next steps"),
                "{layout:?}: Next steps shown for hidden outcome; texts: {:?}",
                texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
            );
        }

        for kind in [
            crate::mathlang::CalculationKind::RawSage,
            crate::mathlang::CalculationKind::Plot,
        ] {
            let mut entry = next_steps_entry(72, "x^2 - 1");
            entry.kind = kind;
            app.session = Session::new(vec![entry]);
            app.session.select(Some(72));
            let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            assert!(
                texts.iter().all(|(text, _)| text != "Next steps"),
                "{layout:?}: Next steps shown for hidden kind; texts: {:?}",
                texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
            );
        }

        for input in ["x + y", "5 m + 2 s", "5 m^-1"] {
            app.session = Session::new(vec![next_steps_entry(73, input)]);
            app.session.select(Some(73));
            let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            assert!(
                texts.iter().all(|(text, _)| text != "Next steps"),
                "{layout:?}: Next steps shown for `{input}`; texts: {:?}",
                texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
            );
        }
    }
}

#[test]
fn next_steps_click_submits_each_derived_action_without_editing_editor_state() {
    let size = egui::vec2(1100.0, 760.0);
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            for input in ["x^2 - 1", "[1,2;3,4]", "[1;2;3]"] {
                let labels = crate::assist::next_step_actions(input)
                    .into_iter()
                    .filter_map(|action| match action {
                        crate::assist::NextStepAction::Submit { label, .. } => Some(label),
                        crate::assist::NextStepAction::Convert { .. } => None,
                    })
                    .collect::<Vec<_>>();
                for (action_index, label) in labels.into_iter().enumerate() {
                    let ctx = egui::Context::default();
                    let scheme = scheme_by_id(scheme_id);
                    apply_visuals(&ctx, &scheme);
                    let mut app = LocalCasApp::test_app(&ctx);
                    app.help_open = false;
                    app.settings.layout = layout;
                    app.session = Session::new(vec![next_steps_entry(80, input)]);
                    app.session.select(Some(80));
                    app.input = "keep editing x^".to_string();
                    app.refresh_diagnostics();
                    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
                    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
                    assert!(
                        input_has_focus(&ctx),
                        "{scheme_id} {layout:?} `{input}` `{label}`: editor should start focused"
                    );
                    let input_before = app.input.clone();
                    let diagnostics_before = app.diagnostics.clone();
                    let focus_input_before = app.focus_input;
                    let pending_cursor_before = app.pending_cursor;
                    let submitted_before = app.bridge.submitted_count();
                    assert_eq!(
                        app.bridge.submitted_count(),
                        submitted_before,
                        "render alone must not submit"
                    );
                    assert_eq!(submitted_before, 0, "no bridge call before click");

                    let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
                    let pos = button_center(&texts, label);
                    for events in click_positions(egui::PointerButton::Primary, pos) {
                        let _ = render_for_layout(&ctx, &mut app, layout, size, events);
                    }

                    let derived_actions = submit_next_step_actions(input);
                    let (expected_kind, expected_input) = &derived_actions[action_index];
                    let expected_compiled = crate::mathlang::compile(expected_input)
                        .unwrap_or_else(|errors| panic!("{expected_input}: {errors:?}"));
                    assert_eq!(
                        app.session.entries.len(),
                        2,
                        "{scheme_id} {layout:?} `{input}` `{label}`"
                    );
                    let entry = app.session.entries.last().expect("derived pending entry");
                    let context =
                        format!("{scheme_id} {layout:?} `{input}` `{label}` -> `{expected_input}`");
                    assert_eq!(entry.input, *expected_input, "{context}");
                    assert_eq!(
                        entry.sage_display, expected_compiled.sage_display,
                        "{context}"
                    );
                    assert_eq!(entry.kind, expected_compiled.kind, "{context}");
                    assert_eq!(
                        entry.kind,
                        match expected_kind {
                            crate::assist::NextStepKind::Plot => {
                                crate::mathlang::CalculationKind::Plot
                            }
                            _ => crate::mathlang::CalculationKind::Expression,
                        },
                        "{context}"
                    );
                    assert_eq!(entry.outcome, Outcome::Pending, "{context}");
                    assert_eq!(app.session.selected, Some(entry.id), "{context}");
                    assert_eq!(
                        app.bridge.submitted_count(),
                        1,
                        "{context}: exactly one bridge submission"
                    );
                    assert_eq!(app.input, input_before, "{context}: editor input changed");
                    assert_eq!(
                        app.diagnostics, diagnostics_before,
                        "{context}: diagnostics changed"
                    );
                    assert_eq!(
                        app.focus_input, focus_input_before,
                        "{context}: focus request changed"
                    );
                    assert_eq!(
                        app.pending_cursor, pending_cursor_before,
                        "{context}: pending cursor changed"
                    );
                    assert!(input_has_focus(&ctx), "{context}: editor focus changed");
                    assert!(
                        app.assist_popup.is_none(),
                        "{context}: assist popup changed"
                    );
                }
            }
        }
    }
}

#[test]
fn next_steps_click_works_when_row_wraps_in_narrow_rail_and_desk() {
    let size = egui::vec2(360.0, 900.0);
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            let ctx = egui::Context::default();
            let scheme = scheme_by_id(scheme_id);
            apply_visuals(&ctx, &scheme);
            let mut app = LocalCasApp::test_app(&ctx);
            app.help_open = false;
            app.settings.layout = layout;
            app.session = Session::new(vec![next_steps_entry(81, "x^2 - 1")]);
            app.session.select(Some(81));
            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let pos = button_center(&texts, "Solve = 0");
            for events in click_positions(egui::PointerButton::Primary, pos) {
                let _ = render_for_layout(&ctx, &mut app, layout, size, events);
            }
            assert_eq!(
                app.session.entries.len(),
                2,
                "{scheme_id} {layout:?}: wrapped action not clickable"
            );
            assert_eq!(app.session.entries[1].input, "x^2 - 1 == 0");
            assert_eq!(app.session.entries[1].outcome, Outcome::Pending);
            assert_eq!(app.bridge.submitted_count(), 1);
        }
    }
}

fn collect_clipped_texts(
    shape: &egui::Shape,
    clip_rect: egui::Rect,
    out: &mut Vec<(String, egui::Rect, egui::Rect)>,
) {
    match shape {
        egui::Shape::Text(text) => out.push((
            text.galley.text().to_string(),
            text.visual_bounding_rect(),
            clip_rect,
        )),
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_clipped_texts(shape, clip_rect, out);
            }
        }
        _ => {}
    }
}

#[test]
fn rail_fixed_height_does_not_clip_wrapped_next_steps_worst_case() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    app.settings.layout = LayoutMode::Rail;
    let id = 85;
    let tall_latex = r"\begin{pmatrix} 1 \\ 2 \\ 3 \\ 4 \\ 5 \\ 6 \\ 7 \\ 8 \end{pmatrix}";
    let mut entry = next_steps_entry(id, "x^2 - 1");
    entry.latex = Some(tall_latex.to_string());
    entry.outcome = Outcome::Value {
        latex: Some(tall_latex.to_string()),
        text: "x^2 - 1".to_string(),
        stdout: String::new(),
    };
    app.session = Session::new(vec![entry]);
    app.session.select(Some(id));
    app.typst
        .set_pandoc(Some("/nonexistent/localcas-pandoc".to_string()));
    app.typst.request(&ctx, id, tall_latex);
    let math_style = super::scheme::math_style(&app.active_scheme(), ctx.pixels_per_point());
    app.renderer.request(tall_latex, &math_style);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        app.typst.poll(&ctx);
        app.renderer.poll(&ctx);
        let typst_done = matches!(
            app.typst.status(id, tall_latex),
            Some(super::typst::TypstStatus::Failed(_))
        );
        let math_done = matches!(
            app.renderer.request(tall_latex, &math_style),
            crate::render::MathTextureState::Ready(_)
        );
        if typst_done && math_done {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for Typst/math render"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    let size = egui::vec2(360.0, 1000.0);
    let _ = render_rail(&ctx, &mut app, size, vec![]);
    let output = ctx.run_ui(raw_input(size, vec![]), |ui| {
        egui::CentralPanel::default().show(ui, |ui| app.rail_view(ui));
    });
    let mut texts = Vec::new();
    for clipped in &output.shapes {
        collect_clipped_texts(&clipped.shape, clipped.clip_rect, &mut texts);
    }
    output.drop_without_applying_deltas();
    for label in [
        "Next steps",
        "Plot",
        "Differentiate",
        "Integrate",
        "Solve = 0",
        "Copy Typst failed:",
    ] {
        let matches: Vec<_> = texts
            .iter()
            .filter(|(text, _, _)| {
                text == label || (label.ends_with(':') && text.starts_with(label))
            })
            .collect();
        assert!(
            !matches.is_empty(),
            "missing `{label}`; texts: {:?}",
            texts.iter().map(|(text, _, _)| text).collect::<Vec<_>>()
        );
        for (text, rect, clip) in matches {
            assert!(
                rect.min.y >= clip.min.y - 0.5
                    && rect.max.y <= clip.max.y + 0.5
                    && rect.min.x >= clip.min.x - 0.5
                    && rect.max.x <= clip.max.x + 0.5,
                "`{text}` clipped: rect {rect:?} vs clip {clip:?}"
            );
        }
    }
}

#[test]
fn desk_value_math_is_not_height_capped_while_rail_value_math_stays_bounded() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    let tall_latex = r"\begin{pmatrix} 1 \\ 2 \\ 3 \\ 4 \\ 5 \\ 6 \\ 7 \\ 8 \\ 9 \\ 10 \\ 11 \\ 12 \\ 13 \\ 14 \\ 15 \\ 16 \end{pmatrix}";
    let mut entry = next_steps_entry(88, "x^2 - 1");
    entry.latex = Some(tall_latex.to_string());
    entry.outcome = Outcome::Value {
        latex: Some(tall_latex.to_string()),
        text: "x^2 - 1".to_string(),
        stdout: String::new(),
    };
    app.session = Session::new(vec![entry]);
    app.session.select(Some(88));
    let math_style = super::scheme::math_style(&app.active_scheme(), ctx.pixels_per_point());
    app.renderer.request(tall_latex, &math_style);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        app.renderer.poll(&ctx);
        if matches!(
            app.renderer.request(tall_latex, &math_style),
            crate::render::MathTextureState::Ready(_)
        ) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for math render"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    let max_mesh_height = |output: &egui::FullOutput| -> f32 {
        rendered_image_meshes(output)
            .iter()
            .map(|(_, rect)| rect.height())
            .fold(0.0_f32, f32::max)
    };

    app.settings.layout = LayoutMode::Desk;
    let desk_size = egui::vec2(1100.0, 1400.0);
    let _ = render_desk(&ctx, &mut app, desk_size, vec![]);
    let output = ctx.run_ui(raw_input(desk_size, vec![]), |ui| {
        egui::CentralPanel::default().show(ui, |ui| app.desk_view(ui));
    });
    let desk_height = max_mesh_height(&output);
    output.drop_without_applying_deltas();
    assert!(
        desk_height > 320.0,
        "Desk result math must not be capped at the plot height limit; got {desk_height}"
    );

    app.settings.layout = LayoutMode::Rail;
    let rail_size = egui::vec2(360.0, 1400.0);
    let _ = render_rail(&ctx, &mut app, rail_size, vec![]);
    let output = ctx.run_ui(raw_input(rail_size, vec![]), |ui| {
        egui::CentralPanel::default().show(ui, |ui| app.rail_view(ui));
    });
    let rail_height = max_mesh_height(&output);
    output.drop_without_applying_deltas();
    assert!(
        rail_height > 0.0 && rail_height <= 100.5,
        "Rail result math must stay bounded to the compact row cap; got {rail_height}"
    );
    assert!(
        desk_height > rail_height,
        "Desk result math ({desk_height}) should be taller than bounded Rail math ({rail_height})"
    );
}

#[test]
fn typeset_math_preview_exposes_accessible_alt_text_and_tooltip() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let style = super::scheme::math_style(&super::scheme::default_scheme(), ctx.pixels_per_point());
    let mut renderer = crate::render::MathRenderer::new(&ctx);
    let with_fallback = "x^2";
    let fallback = "x squared";
    let without_fallback = r"\frac{1}{2}";
    for latex in [with_fallback, without_fallback] {
        renderer.request(latex, &style);
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            renderer.poll(&ctx);
            if matches!(
                renderer.request(latex, &style),
                crate::render::MathTextureState::Ready(_)
            ) {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for math render"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    let mut render = |max_height: f32| {
        ctx.run_ui(raw_input(egui::vec2(400.0, 240.0), vec![]), |ui| {
            super::preview::math_or_fallback_limited(
                ui,
                &mut renderer,
                with_fallback,
                fallback,
                &style,
                max_height,
            );
            super::preview::math_or_fallback(ui, &mut renderer, without_fallback, "   ", &style);
        })
    };
    let warm = render(120.0);
    warm.drop_without_applying_deltas();
    let output = render(120.0);
    let update = output
        .platform_output
        .accesskit_update
        .clone()
        .expect("accesskit update");
    output.drop_without_applying_deltas();

    let images: Vec<_> = update
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == egui::accesskit::Role::Image)
        .collect();
    for expected in [fallback, without_fallback] {
        let (_, node) = images
            .iter()
            .find(|(_, node)| node.label() == Some(expected))
            .unwrap_or_else(|| {
                panic!(
                    "missing accessible math image label `{expected}`; labels: {:?}",
                    images
                        .iter()
                        .filter_map(|(_, node)| node.label())
                        .collect::<Vec<_>>()
                )
            });
        assert_eq!(
            node.description(),
            Some(expected),
            "math image tooltip/accessible description must match its alt text"
        );
    }
}

#[test]
fn next_steps_click_preserves_editor_focus_diagnostics_and_assist_popup() {
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 1400.0);
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    app.settings.layout = layout;
    app.session = Session::new(vec![next_steps_entry(86, "x^2 - 1")]);
    app.session.select(Some(86));
    app.input = "5 m to ".to_string();
    app.pending_cursor = Some("5 m to ".len());
    app.refresh_diagnostics();
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
    let popup = crate::assist::popup_for_input(
        "5 m to ",
        "5 m to ".len(),
        &app.browser.constants_catalog,
        &[],
        false,
    );
    assert!(popup.is_some());
    app.assist_popup = popup;
    let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
    assert!(
        input_has_focus(&ctx),
        "editor should be focused after warmup"
    );
    let input_before = app.input.clone();
    let diagnostics_before = app.diagnostics.clone();
    let popup_before = app.assist_popup.clone();
    let focus_input_before = app.focus_input;
    let cursor_before = editor_char_cursor_state(&ctx);
    let pos = button_center(&texts, "Plot");
    for events in click_positions(egui::PointerButton::Primary, pos) {
        let _ = render_for_layout(&ctx, &mut app, layout, size, events);
    }
    assert_eq!(app.session.entries.len(), 2);
    assert_eq!(app.session.entries[1].input, "plot(x^2 - 1, x=-5..5)");
    assert_eq!(app.input, input_before);
    assert_eq!(app.diagnostics, diagnostics_before);
    assert_eq!(app.assist_popup, popup_before);
    assert!(app.assist_popup.is_some());
    assert_eq!(app.focus_input, focus_input_before);
    assert_eq!(editor_char_cursor_state(&ctx), cursor_before);
    assert!(
        input_has_focus(&ctx),
        "clicking Next steps must keep editor focus"
    );
}

#[test]
fn next_steps_tooltips_and_action_order_match_derived_actions_and_keep_show_steps() {
    let size = egui::vec2(1100.0, 760.0);
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| {
            style.interaction.tooltip_delay = 0.0;
            style.interaction.show_tooltips_only_when_still = false;
        });
        let mut app = LocalCasApp::test_app(&ctx);
        app.help_open = false;
        app.settings.layout = layout;
        app.session = Session::new(vec![next_steps_entry(82, "x^2 - 1")]);
        app.session.select(Some(82));
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let labels: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        let position = |needle: &str| {
            labels
                .iter()
                .position(|text| *text == needle)
                .unwrap_or_else(|| panic!("{layout:?}: missing `{needle}` in {labels:?}"))
        };
        let copy_latex = position("Copy LaTeX");
        let copy_sage = position("Copy Sage");
        let copy_text = position("Copy text");
        let next_steps = position("Next steps");
        let plot = position("Plot");
        let differentiate = position("Differentiate");
        let integrate = position("Integrate");
        let solve = position("Solve = 0");
        assert!(copy_latex < copy_sage && copy_sage < copy_text);
        assert!(copy_text < next_steps);
        assert!(next_steps < plot && plot < differentiate && differentiate < integrate);
        assert!(integrate < solve);

        let actions = crate::assist::next_step_actions("x^2 - 1");
        for action in &actions {
            let text_render = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let pos = button_center(&text_render, action.label());
            let mut tooltip_texts = Vec::new();
            for _ in 0..3 {
                let texts = render_for_layout(
                    &ctx,
                    &mut app,
                    layout,
                    size,
                    vec![egui::Event::PointerMoved(pos)],
                );
                tooltip_texts.extend(texts.into_iter().map(|(text, _)| text));
            }
            let tooltip = action.tooltip();
            assert!(
                tooltip_texts.iter().any(|text| text.contains(&tooltip)),
                "{layout:?}: missing tooltip `{tooltip}` for `{}`; saw {tooltip_texts:?}",
                action.label()
            );
        }
    }

    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        app.help_open = false;
        app.settings.layout = layout;
        app.session = Session::new(vec![integral_value_entry(83, "int x^2 dx")]);
        app.session.select(Some(83));
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        assert!(
            texts.iter().any(|(text, _)| text == "Show steps"),
            "{layout:?}: Show steps disappeared"
        );
    }
}

#[test]
fn switching_rail_and_desk_preserves_next_steps_row_for_same_entry() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    app.session = Session::new(vec![next_steps_entry(84, "x^2 - 1")]);
    app.session.select(Some(84));
    let size = egui::vec2(1100.0, 760.0);
    for layout in [LayoutMode::Rail, LayoutMode::Desk, LayoutMode::Rail] {
        app.settings.layout = layout;
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        for label in [
            "Next steps",
            "Plot",
            "Differentiate",
            "Integrate",
            "Solve = 0",
        ] {
            assert!(
                texts.iter().any(|(text, _)| text == label),
                "{layout:?}: missing `{label}`"
            );
        }
    }
}

#[test]
fn submit_derived_input_trims_ignores_invalid_and_preserves_editor_state() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.input = "keep editing x^".to_string();
    app.refresh_diagnostics();
    let diagnostics_before = app.diagnostics.clone();
    app.focus_input = false;
    let pending_cursor_before = Some(3);
    app.pending_cursor = pending_cursor_before;
    let popup = crate::assist::popup_for_input(
        "5 m to ",
        "5 m to ".len(),
        &app.browser.constants_catalog,
        &[],
        false,
    );
    app.assist_popup = popup.clone();

    app.submit_derived_input("   ".to_string());
    app.submit_derived_input("x^2 -".to_string());
    assert!(app.session.entries.is_empty());
    assert_eq!(app.bridge.submitted_count(), 0);

    app.submit_derived_input("  x^2 - 1  ".to_string());
    assert_eq!(app.session.entries.len(), 1);
    let entry = app.session.entries.last().expect("derived entry");
    assert_eq!(entry.input, "x^2 - 1");
    assert_eq!(entry.outcome, Outcome::Pending);
    assert_eq!(app.session.selected, Some(entry.id));
    assert_eq!(app.bridge.submitted_count(), 1);
    assert_eq!(app.input, "keep editing x^");
    assert_eq!(app.diagnostics, diagnostics_before);
    assert!(!app.focus_input);
    assert_eq!(app.pending_cursor, pending_cursor_before);
    assert_eq!(app.assist_popup, popup);
}

#[test]
fn show_steps_click_submits_pending_steps_entry_without_editing_input() {
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        app.help_open = false;
        app.settings.layout = layout;
        let entry = integral_value_entry(50, "int x^2 dx");
        app.session = Session::new(vec![entry]);
        app.session.select(Some(50));
        app.input = "keep editing sin(x)".to_string();
        app.compiled_input = None;
        app.diagnostics.clear();
        let size = egui::vec2(1100.0, 760.0);

        let texts = match layout {
            LayoutMode::Rail => render_rail(&ctx, &mut app, size, vec![]),
            LayoutMode::Desk => render_desk(&ctx, &mut app, size, vec![]),
        };
        let pos = texts
            .iter()
            .find(|(text, _)| text == "Show steps")
            .map(|(_, rect)| rect.center())
            .unwrap_or_else(|| {
                panic!(
                    "{layout:?} missing Show steps button; texts: {:?}",
                    texts.iter().map(|(t, _)| t).collect::<Vec<_>>()
                )
            });
        for events in click_positions(egui::PointerButton::Primary, pos) {
            let _ = match layout {
                LayoutMode::Rail => render_rail(&ctx, &mut app, size, events),
                LayoutMode::Desk => render_desk(&ctx, &mut app, size, events),
            };
        }

        let expected = crate::mathlang::compile("steps(int x^2 dx)").expect("steps compile");
        assert_eq!(app.session.entries.len(), 2, "{layout:?}");
        let entry = app.session.entries.last().expect("steps entry");
        assert_eq!(entry.input, "steps(int x^2 dx)", "{layout:?}");
        assert_eq!(entry.sage_display, expected.sage_display, "{layout:?}");
        assert_eq!(entry.kind, expected.kind, "{layout:?}");
        assert_eq!(entry.outcome, Outcome::Pending, "{layout:?}");
        assert_eq!(app.session.selected, Some(entry.id), "{layout:?}");
        assert_eq!(
            app.input, "keep editing sin(x)",
            "{layout:?}: Show steps must not edit the current input"
        );
    }
}

fn unit_row_label(row: &crate::assist::AssistRow) -> String {
    if row.detail.is_empty() {
        row.display.clone()
    } else {
        format!("{}  —  {}", row.display, row.detail)
    }
}

fn open_unit_picker_for_layout(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    layout: LayoutMode,
    size: egui::Vec2,
) {
    let texts = render_for_layout(ctx, app, layout, size, vec![]);
    let pos = button_center(&texts, "Convert to…");
    for events in click_positions(egui::PointerButton::Primary, pos) {
        let _ = render_for_layout(ctx, app, layout, size, events);
    }
    // Settle the foreground popup sizing pass before inspecting or clicking rows.
    let _ = render_for_layout(ctx, app, layout, size, vec![]);
    let _ = render_for_layout(ctx, app, layout, size, vec![]);
}

fn assert_picker_text_within_screen(
    texts: &[(String, egui::Rect)],
    screen: egui::Rect,
    needle: &str,
    context: &str,
) -> bool {
    let mut found = false;
    for (text, rect) in texts {
        if text == needle || text.starts_with(needle) {
            found = true;
            assert!(
                rect.min.x >= screen.min.x - 0.5
                    && rect.max.x <= screen.max.x + 0.5
                    && rect.min.y >= screen.min.y - 0.5
                    && rect.max.y <= screen.max.y + 0.5,
                "{context}: `{text}` at {rect:?} outside screen {screen:?}"
            );
        }
    }
    found
}

#[test]
fn result_card_convert_to_button_appears_for_compatible_quantities() {
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        for scheme_id in ["dark_laboratory", "white_paper"] {
            let ctx = egui::Context::default();
            let scheme = scheme_by_id(scheme_id);
            apply_visuals(&ctx, &scheme);
            let mut app = LocalCasApp::test_app(&ctx);
            app.help_open = false;
            app.settings.layout = layout;
            let size = egui::vec2(1100.0, 760.0);

            for input in ["5 m", "100 km/h", "25 °C"] {
                app.session = Session::new(vec![next_steps_entry(74, input)]);
                app.session.select(Some(74));
                let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
                let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
                assert!(
                    all.contains(&"Next steps"),
                    "{scheme_id} {layout:?} `{input}`: missing Next steps; texts: {all:?}"
                );
                assert!(
                    all.contains(&"Convert to…"),
                    "{scheme_id} {layout:?} `{input}`: missing Convert to…; texts: {all:?}"
                );
            }

            for input in ["x + y", "5 m + 2 s", "5 m^-1"] {
                app.session = Session::new(vec![next_steps_entry(75, input)]);
                app.session.select(Some(75));
                let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
                let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
                assert!(
                    !all.contains(&"Next steps") && !all.contains(&"Convert to…"),
                    "{scheme_id} {layout:?} `{input}`: unexpected conversion action; texts: {all:?}"
                );
            }
        }
    }
}

#[test]
fn result_unit_picker_lists_compatible_units_and_click_submits_conversion() {
    let size = egui::vec2(1100.0, 760.0);
    let expected_length =
        crate::assist::unit_picker_rows("", Some(crate::mathlang::units::UnitDimension::LENGTH));
    let expected_labels: Vec<String> = expected_length.iter().map(unit_row_label).collect();
    let position_of = |needle: &str| {
        expected_labels
            .iter()
            .position(|label| label.starts_with(needle))
            .unwrap_or_else(|| panic!("missing `{needle}` in {expected_labels:?}"))
    };
    assert!(position_of("m  —") < position_of("km  —"));
    assert!(position_of("km  —") < position_of("cm  —"));
    assert!(position_of("cm  —") < position_of("ft  —"));
    assert!(position_of("ft  —") < position_of("in  —"));

    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            let ctx = egui::Context::default();
            ctx.all_styles_mut(|style| {
                style.interaction.tooltip_delay = 0.0;
                style.interaction.show_tooltips_only_when_still = false;
            });
            let scheme = scheme_by_id(scheme_id);
            apply_visuals(&ctx, &scheme);
            let mut app = LocalCasApp::test_app(&ctx);
            app.help_open = false;
            app.settings.layout = layout;
            app.session = Session::new(vec![next_steps_entry(90, "5 m")]);
            app.session.select(Some(90));
            app.input = "5 m".to_string();
            app.pending_cursor = Some("5 m".len());
            app.refresh_diagnostics();
            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            assert!(input_has_focus(&ctx));
            let input_before = app.input.clone();
            let diagnostics_before = app.diagnostics.clone();
            let popup_before = app.assist_popup.clone();
            assert_eq!(app.bridge.submitted_count(), 0);

            open_unit_picker_for_layout(&ctx, &mut app, layout, size);
            let context = format!("{scheme_id} {layout:?}");
            let picker = app
                .result_unit_picker
                .as_ref()
                .unwrap_or_else(|| panic!("{context}: picker did not open"));
            assert_eq!(picker.entry_id, 90, "{context}");
            assert_eq!(picker.source, "5 m", "{context}");
            assert_eq!(
                picker.dimension,
                crate::mathlang::units::UnitDimension::LENGTH,
                "{context}"
            );
            assert_eq!(picker.query, "", "{context}");
            assert_eq!(picker.selected, 0, "{context}");
            assert_eq!(app.session.entries.len(), 1, "{context}");
            assert_eq!(app.bridge.submitted_count(), 0, "{context}");
            assert_eq!(app.input, input_before, "{context}");
            assert_eq!(app.diagnostics, diagnostics_before, "{context}");
            assert_eq!(app.assist_popup, popup_before, "{context}");
            assert!(
                super::result_unit_picker::search_has_focus(&ctx),
                "{context}: opening picker must focus its search field"
            );

            let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
            for label in [
                "Convert to",
                "Length",
                "m  —  Length (metre)",
                "km  —  Length (kilometre)",
                "cm  —  Length (centimetre)",
                "ft  —  Length (foot)",
                "in  —  Length (inch)",
            ] {
                assert!(
                    all.contains(&label),
                    "{context}: missing picker text `{label}`; texts: {all:?}"
                );
            }
            for forbidden in [
                "s  —  Time (second)",
                "kg  —  Mass (kilogram)",
                "J  —  Energy (joule)",
            ] {
                assert!(
                    all.iter().all(|text| *text != forbidden),
                    "{context}: incompatible unit `{forbidden}` shown; texts: {all:?}"
                );
            }
            let order = |label: &str| {
                texts
                    .iter()
                    .position(|(text, _)| text == label)
                    .unwrap_or_else(|| panic!("{context}: missing `{label}`"))
            };
            assert!(order("m  —  Length (metre)") < order("km  —  Length (kilometre)"));
            assert!(order("km  —  Length (kilometre)") < order("cm  —  Length (centimetre)"));
            assert!(order("cm  —  Length (centimetre)") < order("ft  —  Length (foot)"));
            assert!(order("ft  —  Length (foot)") < order("in  —  Length (inch)"));

            // Hovering a row shows its description and example metadata.
            let ft_pos = find_row_rect(&texts, "ft  —").center();
            let mut hover_texts = Vec::new();
            for _ in 0..3 {
                let hovered = render_for_layout(
                    &ctx,
                    &mut app,
                    layout,
                    size,
                    vec![egui::Event::PointerMoved(ft_pos)],
                );
                hover_texts.extend(hovered.into_iter().map(|(text, _)| text));
            }
            assert!(
                hover_texts
                    .iter()
                    .any(|text| text.contains("Length (foot)")),
                "{context}: hover description missing; texts: {hover_texts:?}"
            );
            assert!(
                hover_texts
                    .iter()
                    .any(|text| text.contains("Example: 5 ft")),
                "{context}: hover example missing; texts: {hover_texts:?}"
            );
            assert!(
                hover_texts
                    .iter()
                    .any(|text| text.contains("Signature: ft")),
                "{context}: hover signature missing; texts: {hover_texts:?}"
            );

            // Selecting `ft` submits derived input without touching editor state.
            let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let pos = find_row_rect(&texts, "ft  —").center();
            for events in click_positions(egui::PointerButton::Primary, pos) {
                let _ = render_for_layout(&ctx, &mut app, layout, size, events);
            }
            let derived =
                crate::mathlang::compile("5 m to ft").expect("derived conversion compiles");
            assert!(
                app.result_unit_picker.is_none(),
                "{context}: picker stayed open after selection"
            );
            assert_eq!(app.session.entries.len(), 2, "{context}");
            let entry = app.session.entries.last().expect("derived conversion");
            assert_eq!(entry.input, "5 m to ft", "{context}");
            assert_eq!(entry.sage_display, derived.sage_display, "{context}");
            assert_eq!(entry.kind, derived.kind, "{context}");
            assert_eq!(entry.outcome, Outcome::Pending, "{context}");
            assert_eq!(app.session.selected, Some(entry.id), "{context}");
            assert_eq!(app.bridge.submitted_count(), 1, "{context}");
            assert_eq!(app.input, "5 m", "{context}: editor input changed");
            assert_eq!(app.diagnostics, diagnostics_before, "{context}");
            assert_eq!(app.assist_popup, popup_before, "{context}");
            assert!(input_has_focus(&ctx), "{context}: editor focus lost");
        }
    }
}

#[test]
fn result_unit_picker_search_filters_ranks_and_keyboard_selects() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    app.settings.layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);
    app.session = Session::new(vec![next_steps_entry(91, "5 m")]);
    app.session.select(Some(91));
    app.input = "5 m".to_string();
    app.refresh_diagnostics();
    let _ = render_for_layout(&ctx, &mut app, LayoutMode::Rail, size, vec![]);
    let _ = render_for_layout(&ctx, &mut app, LayoutMode::Rail, size, vec![]);
    open_unit_picker_for_layout(&ctx, &mut app, LayoutMode::Rail, size);
    assert_eq!(app.bridge.submitted_count(), 0);
    assert!(
        super::result_unit_picker::search_has_focus(&ctx),
        "opening picker must focus search without a pointer click"
    );

    // Pure filtered ordering for the picker rows.
    let feet = crate::assist::unit_picker_rows(
        "feet",
        Some(crate::mathlang::units::UnitDimension::LENGTH),
    );
    assert_eq!(feet.first().map(|row| row.insert_text.as_str()), Some("ft"));
    assert!(feet.iter().all(|row| row.insert_text == "ft"));

    // Type a query without clicking the search field and verify only matching rows remain.
    let _ = render_for_layout(
        &ctx,
        &mut app,
        LayoutMode::Rail,
        size,
        vec![assist_text("feet")],
    );
    assert_eq!(
        app.result_unit_picker
            .as_ref()
            .map(|picker| picker.query.as_str()),
        Some("feet")
    );
    assert_eq!(app.bridge.submitted_count(), 0);
    let texts = render_for_layout(&ctx, &mut app, LayoutMode::Rail, size, vec![]);
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    assert!(all.contains(&"ft  —  Length (foot)"), "texts: {all:?}");
    assert!(
        !all.contains(&"m  —  Length (metre)"),
        "search did not filter metre row: {all:?}"
    );

    // Enter accepts the highlighted row using picker keyboard routing.
    let _ = render_for_layout(
        &ctx,
        &mut app,
        LayoutMode::Rail,
        size,
        vec![assist_key(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert!(app.result_unit_picker.is_none());
    assert_eq!(app.session.entries.len(), 2);
    assert_eq!(app.session.entries[1].input, "5 m to ft");
    assert_eq!(app.session.entries[1].outcome, Outcome::Pending);
    assert_eq!(app.bridge.submitted_count(), 1);
    assert!(
        input_has_focus(&ctx),
        "accepting a unit must restore editor focus"
    );
}

#[test]
fn result_unit_picker_speed_and_temperature_compatibility() {
    let size = egui::vec2(1100.0, 760.0);
    for (input, id, expected, forbidden) in [
        (
            "100 km/h",
            92,
            vec![
                "m/s  —  Speed (metre per second)",
                "km/h  —  Speed (kilometre per hour)",
                "mph  —  Speed (mile per hour)",
            ],
            vec!["m  —  Length (metre)", "kg  —  Mass (kilogram)"],
        ),
        (
            "25 °C",
            93,
            vec![
                "degC  —  Temperature (degree Celsius)",
                "degF  —  Temperature (degree Fahrenheit)",
                "K  —  Temperature (kelvin)",
            ],
            vec!["m  —  Length (metre)", "J  —  Energy (joule)"],
        ),
    ] {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        app.help_open = false;
        app.settings.layout = LayoutMode::Rail;
        app.session = Session::new(vec![next_steps_entry(id, input)]);
        app.session.select(Some(id));
        let _ = render_for_layout(&ctx, &mut app, LayoutMode::Rail, size, vec![]);
        let _ = render_for_layout(&ctx, &mut app, LayoutMode::Rail, size, vec![]);
        open_unit_picker_for_layout(&ctx, &mut app, LayoutMode::Rail, size);
        let texts = render_for_layout(&ctx, &mut app, LayoutMode::Rail, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        for label in expected {
            assert!(
                all.contains(&label),
                "`{input}` missing `{label}`; texts: {all:?}"
            );
        }
        for label in forbidden {
            assert!(
                !all.contains(&label),
                "`{input}` showed incompatible `{label}`; texts: {all:?}"
            );
        }
    }
}

#[test]
fn result_unit_picker_escape_closes_picker_only_without_clearing_input() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    app.settings.layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 900.0);
    app.session = Session::new(vec![next_steps_entry(94, "5 m")]);
    app.session.select(Some(94));
    app.input = "5 m to ".to_string();
    app.pending_cursor = Some("5 m to ".len());
    app.refresh_diagnostics();
    let _ = render_for_layout(&ctx, &mut app, LayoutMode::Rail, size, vec![]);
    let _ = render_for_layout(&ctx, &mut app, LayoutMode::Rail, size, vec![]);
    let popup = crate::assist::popup_for_input(
        "5 m to ",
        "5 m to ".len(),
        &app.browser.constants_catalog,
        &[],
        false,
    )
    .expect("assist unit popup");
    app.assist_popup = Some(popup.clone());
    let _ = render_for_layout(&ctx, &mut app, LayoutMode::Rail, size, vec![]);

    open_unit_picker_for_layout(&ctx, &mut app, LayoutMode::Rail, size);
    assert!(app.result_unit_picker.is_some());
    assert_eq!(app.input, "5 m to ");
    assert_eq!(app.assist_popup, Some(popup.clone()));

    // First Escape closes only the result picker.
    let _ = render_for_layout(
        &ctx,
        &mut app,
        LayoutMode::Rail,
        size,
        vec![assist_key(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert!(app.result_unit_picker.is_none());
    assert!(
        input_has_focus(&ctx),
        "Esc closing the picker must restore editor focus"
    );
    assert_eq!(app.input, "5 m to ", "Esc must not clear editor input");
    assert_eq!(
        app.assist_popup,
        Some(popup),
        "Esc for the result picker must not dismiss the editor assist popup"
    );
    assert_eq!(app.session.entries.len(), 1);
    assert_eq!(app.bridge.submitted_count(), 0);

    // The editor assist popup keeps its normal Esc-first behavior afterwards.
    let _ = render_for_layout(
        &ctx,
        &mut app,
        LayoutMode::Rail,
        size,
        vec![assist_key(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert!(app.assist_popup.is_none());
    assert_eq!(app.input, "5 m to ");
    let _ = render_for_layout(
        &ctx,
        &mut app,
        LayoutMode::Rail,
        size,
        vec![assist_key(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert_eq!(app.input, "", "second editor Esc still clears input");

    // Without an assist popup open, Esc dismisses the picker without clearing.
    app.input = "5 m".to_string();
    app.pending_cursor = Some("5 m".len());
    app.refresh_diagnostics();
    let _ = render_for_layout(&ctx, &mut app, LayoutMode::Rail, size, vec![]);
    let _ = render_for_layout(&ctx, &mut app, LayoutMode::Rail, size, vec![]);
    open_unit_picker_for_layout(&ctx, &mut app, LayoutMode::Rail, size);
    assert!(app.result_unit_picker.is_some());
    let _ = render_for_layout(
        &ctx,
        &mut app,
        LayoutMode::Rail,
        size,
        vec![assist_key(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert!(app.result_unit_picker.is_none());
    assert_eq!(app.input, "5 m");
}

#[test]
fn result_unit_picker_toggles_outside_click_and_stale_entry_closes() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    app.settings.layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);
    app.session = Session::new(vec![next_steps_entry(95, "5 m")]);
    app.session.select(Some(95));
    let _ = render_for_layout(&ctx, &mut app, LayoutMode::Rail, size, vec![]);
    let _ = render_for_layout(&ctx, &mut app, LayoutMode::Rail, size, vec![]);

    // Convert toggles the picker closed when clicked again.
    open_unit_picker_for_layout(&ctx, &mut app, LayoutMode::Rail, size);
    let texts = render_for_layout(&ctx, &mut app, LayoutMode::Rail, size, vec![]);
    let pos = button_center(&texts, "Convert to…");
    for events in click_positions(egui::PointerButton::Primary, pos) {
        let _ = render_for_layout(&ctx, &mut app, LayoutMode::Rail, size, events);
    }
    assert!(app.result_unit_picker.is_none());
    assert_eq!(app.session.entries.len(), 1);
    assert_eq!(app.bridge.submitted_count(), 0);

    // Clicking outside the popup (and not on a Next steps button) closes it.
    open_unit_picker_for_layout(&ctx, &mut app, LayoutMode::Rail, size);
    assert!(app.result_unit_picker.is_some());
    let texts = render_for_layout(&ctx, &mut app, LayoutMode::Rail, size, vec![]);
    let outside = find_row_rect(&texts, "Next steps").center();
    for events in click_positions(egui::PointerButton::Primary, outside) {
        let _ = render_for_layout(&ctx, &mut app, LayoutMode::Rail, size, events);
    }
    assert!(app.result_unit_picker.is_none());
    assert_eq!(app.bridge.submitted_count(), 0);

    // An entry that becomes invalid closes the picker.
    open_unit_picker_for_layout(&ctx, &mut app, LayoutMode::Rail, size);
    assert!(app.result_unit_picker.is_some());
    app.session.entries[0].outcome = Outcome::Pending;
    let _ = render_for_layout(&ctx, &mut app, LayoutMode::Rail, size, vec![]);
    assert!(app.result_unit_picker.is_none());

    // An entry that disappears closes the picker too.
    app.session.entries[0].outcome = Outcome::Value {
        latex: None,
        text: "result".to_string(),
        stdout: String::new(),
    };
    open_unit_picker_for_layout(&ctx, &mut app, LayoutMode::Rail, size);
    assert!(app.result_unit_picker.is_some());
    app.session = Session::new(Vec::new());
    let _ = render_for_layout(&ctx, &mut app, LayoutMode::Rail, size, vec![]);
    assert!(app.result_unit_picker.is_none());
}

#[test]
fn result_unit_picker_closes_when_new_input_submits_or_selected_card_changes() {
    // Submitting a new editor input while the picker is open retires the
    // picker for the previously selected result card in both layouts.
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        app.help_open = false;
        app.settings.layout = layout;
        let size = egui::vec2(1100.0, 760.0);
        app.session = Session::new(vec![next_steps_entry(98, "5 m")]);
        app.session.select(Some(98));
        app.input = "2 + 2".to_string();
        app.pending_cursor = Some(app.input.len());
        app.refresh_diagnostics();
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        assert!(
            input_has_focus(&ctx),
            "{layout:?}: editor should start focused"
        );

        open_unit_picker_for_layout(&ctx, &mut app, layout, size);
        assert!(
            app.result_unit_picker.is_some(),
            "{layout:?}: picker did not open"
        );
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let stale_ft_pos = find_row_rect(&texts, "ft  —").center();

        // Focus the editor and press Enter to submit new input while the picker
        // is open (the picker normally focuses its own search field on open).
        ctx.memory_mut(|memory| memory.request_focus(super::input::input_id()));
        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        let context = format!("{layout:?}");
        assert!(
            app.result_unit_picker.is_none(),
            "{context}: picker stayed open after new submission"
        );
        assert_eq!(app.session.entries.len(), 2, "{context}");
        let submitted = app.session.entries.last().expect("new submission");
        assert_eq!(submitted.input, "2 + 2", "{context}");
        assert_eq!(app.session.selected, Some(submitted.id), "{context}");
        assert_eq!(app.bridge.submitted_count(), 1, "{context}");

        // The popup is gone on the next frame, and clicking where its `ft` row
        // used to be must not submit a stale conversion for the hidden entry.
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            !all.iter().any(|text| *text == "Convert to"
                || text.contains("Search compatible units")
                || text.starts_with("ft  —")),
            "{context}: picker still rendered; texts: {all:?}"
        );
        if layout == LayoutMode::Desk {
            for events in click_positions(egui::PointerButton::Primary, stale_ft_pos) {
                let _ = render_for_layout(&ctx, &mut app, layout, size, events);
            }
            assert_eq!(app.session.entries.len(), 2, "{context}");
            assert_eq!(
                app.session.entries[1].input, "2 + 2",
                "{context}: stale conversion submitted"
            );
            assert_eq!(app.bridge.submitted_count(), 1, "{context}");
            assert!(
                app.session
                    .entries
                    .iter()
                    .all(|entry| entry.input != "5 m to ft"),
                "{context}: stale conversion entry created"
            );
            assert!(app.result_unit_picker.is_none(), "{context}");
        }
    }

    // In Desk, the picker is also invalid once its entry is no longer the
    // rendered (selected) result card.
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    app.settings.layout = LayoutMode::Desk;
    let size = egui::vec2(1100.0, 760.0);
    app.session = Session::new(vec![
        next_steps_entry(99, "5 m"),
        next_steps_entry(100, "x^2 - 1"),
    ]);
    app.session.select(Some(99));
    let _ = render_for_layout(&ctx, &mut app, LayoutMode::Desk, size, vec![]);
    let _ = render_for_layout(&ctx, &mut app, LayoutMode::Desk, size, vec![]);
    open_unit_picker_for_layout(&ctx, &mut app, LayoutMode::Desk, size);
    assert!(app.result_unit_picker.is_some());
    app.session.select(Some(100));
    let _ = render_for_layout(&ctx, &mut app, LayoutMode::Desk, size, vec![]);
    assert!(
        app.result_unit_picker.is_none(),
        "Desk picker must close when its entry is no longer the selected card"
    );

    // Non-Convert result-card actions also retire an open picker.
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    app.settings.layout = LayoutMode::Desk;
    app.session = Session::new(vec![next_steps_entry(101, "5 m")]);
    app.session.select(Some(101));
    let _ = render_for_layout(&ctx, &mut app, LayoutMode::Desk, size, vec![]);
    let _ = render_for_layout(&ctx, &mut app, LayoutMode::Desk, size, vec![]);
    open_unit_picker_for_layout(&ctx, &mut app, LayoutMode::Desk, size);
    assert!(app.result_unit_picker.is_some());
    let plot_input = crate::assist::next_step_actions("x^2 - 1")
        .into_iter()
        .find_map(|action| match action {
            crate::assist::NextStepAction::Submit {
                label: "Plot",
                input,
                ..
            } => Some(input),
            _ => None,
        })
        .expect("Plot next step");
    app.apply_result_card_request(super::result_card::ResultCardRequest::NextStep(
        plot_input.clone(),
    ));
    assert!(app.result_unit_picker.is_none());
    assert_eq!(app.session.entries.len(), 2);
    assert_eq!(app.session.entries[1].input, plot_input);
    assert_eq!(app.bridge.submitted_count(), 1);
}

#[test]
fn result_unit_picker_persists_across_rail_desk_and_constrained_in_narrow_windows() {
    for scheme_id in ["dark_laboratory", "white_paper"] {
        let ctx = egui::Context::default();
        let scheme = scheme_by_id(scheme_id);
        apply_visuals(&ctx, &scheme);
        let mut app = LocalCasApp::test_app(&ctx);
        app.help_open = false;
        app.settings.layout = LayoutMode::Rail;
        let id = 96;
        app.session = Session::new(vec![next_steps_entry(id, "5 m")]);
        app.session.select(Some(id));
        let size = egui::vec2(360.0, 900.0);

        open_unit_picker_for_layout(&ctx, &mut app, LayoutMode::Rail, size);
        assert!(app.result_unit_picker.is_some());
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            app.settings.layout = layout;
            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            assert!(
                app.result_unit_picker.is_some(),
                "{scheme_id} {layout:?}: picker did not persist across frame/layout change"
            );
            let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            let popup_rect = super::result_unit_picker::stored_picker_rect(&ctx)
                .unwrap_or_else(|| panic!("{scheme_id} {layout:?}: missing picker rect"));
            assert!(
                popup_rect.min.x >= screen.min.x - 0.5
                    && popup_rect.max.x <= screen.max.x + 0.5
                    && popup_rect.min.y >= screen.min.y - 0.5
                    && popup_rect.max.y <= screen.max.y + 0.5,
                "{scheme_id} {layout:?}: popup {popup_rect:?} outside {screen:?}"
            );
            let context = format!("{scheme_id} {layout:?}");
            assert!(assert_picker_text_within_screen(
                &texts,
                screen,
                "Convert to",
                &context
            ));
            assert!(assert_picker_text_within_screen(
                &texts,
                screen,
                "m  —  Length (metre)",
                &context
            ));
            assert!(assert_picker_text_within_screen(
                &texts,
                screen,
                "ft  —  Length (foot)",
                &context
            ));
        }
    }

    // Also clamp a synthetic anchor near the bottom-right of a narrow window.
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        app.help_open = false;
        app.settings.layout = layout;
        let id = 97;
        app.session = Session::new(vec![next_steps_entry(id, "5 m")]);
        app.session.select(Some(id));
        let size = egui::vec2(360.0, 520.0);
        app.result_unit_picker = Some(crate::app::ResultUnitPickerState {
            entry_id: id,
            source: "5 m".to_string(),
            dimension: crate::mathlang::units::UnitDimension::LENGTH,
            query: String::new(),
            selected: 0,
            anchor: egui::Rect::from_min_size(egui::pos2(300.0, 480.0), egui::vec2(60.0, 24.0)),
        });
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let popup_rect = super::result_unit_picker::stored_picker_rect(&ctx)
            .unwrap_or_else(|| panic!("{layout:?}: missing synthetic picker rect"));
        assert!(
            popup_rect.min.x >= screen.min.x - 0.5
                && popup_rect.max.x <= screen.max.x + 0.5
                && popup_rect.min.y >= screen.min.y - 0.5
                && popup_rect.max.y <= screen.max.y + 0.5,
            "{layout:?}: synthetic popup {popup_rect:?} outside {screen:?}"
        );
    }
}

#[test]
fn result_unit_picker_keyboard_workflow_from_open_filters_and_accepts_without_pointer() {
    let size = egui::vec2(1100.0, 760.0);
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        app.help_open = false;
        app.settings.layout = layout;
        app.session = Session::new(vec![next_steps_entry(200, "5 m")]);
        app.session.select(Some(200));
        app.input = "5 m".to_string();
        app.pending_cursor = Some(app.input.len());
        app.refresh_diagnostics();
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        assert!(
            input_has_focus(&ctx),
            "{layout:?}: editor should start focused"
        );

        // Open the picker without a pointer click, as keyboard activation of
        // Convert to… does.
        app.apply_result_card_request(super::result_card::ResultCardRequest::Convert {
            entry_id: 200,
            source: "5 m".to_string(),
            dimension: crate::mathlang::units::UnitDimension::LENGTH,
            anchor: egui::Rect::from_min_size(egui::pos2(60.0, 120.0), egui::vec2(80.0, 24.0)),
        });
        assert!(app.result_unit_picker.is_some(), "{layout:?}");
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        assert!(
            super::result_unit_picker::search_has_focus(&ctx),
            "{layout:?}: search must receive focus on open"
        );

        // Type to filter, move selection, and accept entirely from keyboard.
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("feet")]);
        assert_eq!(
            app.result_unit_picker
                .as_ref()
                .map(|picker| picker.query.as_str()),
            Some("feet"),
            "{layout:?}"
        );
        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::ArrowDown, egui::Modifiers::NONE)],
        );
        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        assert!(
            app.result_unit_picker.is_none(),
            "{layout:?}: picker should close after accept"
        );
        assert_eq!(app.session.entries.len(), 2, "{layout:?}");
        assert_eq!(app.session.entries[1].input, "5 m to ft", "{layout:?}");
        assert_eq!(
            app.session.entries[1].outcome,
            Outcome::Pending,
            "{layout:?}"
        );
        assert_eq!(app.bridge.submitted_count(), 1, "{layout:?}");
        assert_eq!(app.input, "5 m", "{layout:?}: editor input changed");
        assert!(
            input_has_focus(&ctx),
            "{layout:?}: editor focus must be restored after accept"
        );
    }
}

#[test]
fn result_unit_picker_keyboard_selection_scrolls_long_list_into_view_with_metadata_visible() {
    let rows =
        crate::assist::unit_picker_rows("", Some(crate::mathlang::units::UnitDimension::LENGTH));
    assert!(
        rows.len() > 8,
        "expected a long length-unit list: {}",
        rows.len()
    );
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        for size in [egui::vec2(720.0, 520.0), egui::vec2(360.0, 520.0)] {
            let ctx = egui::Context::default();
            let mut app = LocalCasApp::test_app(&ctx);
            app.help_open = false;
            app.settings.layout = layout;
            app.session = Session::new(vec![next_steps_entry(201, "5 m")]);
            app.session.select(Some(201));
            app.input = "5 m".to_string();
            app.pending_cursor = Some(app.input.len());
            app.refresh_diagnostics();
            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            app.apply_result_card_request(super::result_card::ResultCardRequest::Convert {
                entry_id: 201,
                source: "5 m".to_string(),
                dimension: crate::mathlang::units::UnitDimension::LENGTH,
                anchor: egui::Rect::from_min_size(egui::pos2(40.0, 60.0), egui::vec2(80.0, 24.0)),
            });
            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            let context = format!("{layout:?} {size:?}");
            assert!(
                super::result_unit_picker::search_has_focus(&ctx),
                "{context}: search not focused"
            );

            for (step, row) in rows.iter().enumerate().skip(1) {
                let _ = render_for_layout(
                    &ctx,
                    &mut app,
                    layout,
                    size,
                    vec![assist_key(egui::Key::ArrowDown, egui::Modifiers::NONE)],
                );
                let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
                assert_eq!(
                    app.result_unit_picker
                        .as_ref()
                        .map(|picker| picker.selected),
                    Some(step),
                    "{context}: selection did not move to {step}"
                );
                let label = unit_row_label(row);
                let row_rect = texts
                    .iter()
                    .find(|(text, _)| text == &label)
                    .map(|(_, rect)| *rect)
                    .unwrap_or_else(|| panic!("{context}: missing selected row {label:?}"));
                let popup_rect = super::result_unit_picker::stored_picker_rect(&ctx)
                    .unwrap_or_else(|| panic!("{context}: missing picker rect"));
                assert!(
                    row_rect.min.y >= popup_rect.min.y - 0.5
                        && row_rect.max.y <= popup_rect.max.y + 0.5
                        && row_rect.min.x >= screen.min.x - 0.5
                        && row_rect.max.x <= screen.max.x + 0.5,
                    "{context}: selected row {label:?} at {row_rect:?} outside popup {popup_rect:?}/screen {screen:?}"
                );
            }

            // Selected-row metadata stays visible outside the scrolling list.
            let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let popup_rect = super::result_unit_picker::stored_picker_rect(&ctx)
                .unwrap_or_else(|| panic!("{context}: missing picker rect"));
            let metadata_rect = texts
                .iter()
                .find(|(text, _)| text.starts_with("Signature: "))
                .map(|(_, rect)| *rect)
                .unwrap_or_else(|| panic!("{context}: missing selected metadata"));
            assert!(
                metadata_rect.min.y >= popup_rect.min.y - 0.5
                    && metadata_rect.max.y <= popup_rect.max.y + 0.5
                    && metadata_rect.min.x >= screen.min.x - 0.5
                    && metadata_rect.max.x <= screen.max.x + 0.5,
                "{context}: metadata {metadata_rect:?} outside popup {popup_rect:?}/screen {screen:?}"
            );

            // The scrolled highlighted row remains clickable and submits its unit.
            let last = rows.last().expect("rows");
            let last_label = unit_row_label(last);
            let row_rect = texts
                .iter()
                .find(|(text, _)| text == &last_label)
                .map(|(_, rect)| *rect)
                .unwrap_or_else(|| panic!("{context}: missing last row"));
            for events in click_positions(egui::PointerButton::Primary, row_rect.center()) {
                let _ = render_for_layout(&ctx, &mut app, layout, size, events);
            }
            assert!(
                app.result_unit_picker.is_none(),
                "{context}: click did not close"
            );
            assert_eq!(app.session.entries.len(), 2, "{context}");
            assert_eq!(
                app.session.entries[1].input,
                format!("5 m to {}", last.insert_text),
                "{context}"
            );
            assert_eq!(app.input, "5 m", "{context}: editor input changed");
        }
    }
}

#[test]
fn result_unit_picker_search_exposes_persistent_accessible_name_and_description() {
    let size = egui::vec2(720.0, 520.0);
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut app = LocalCasApp::test_app(&ctx);
        app.help_open = false;
        app.settings.layout = layout;
        app.session = Session::new(vec![next_steps_entry(202, "5 m")]);
        app.session.select(Some(202));
        let render = |app: &mut LocalCasApp, events: Vec<egui::Event>| {
            let output = ctx.run_ui(raw_input(size, events), |ui| {
                egui::CentralPanel::default().show(ui, |ui| match layout {
                    LayoutMode::Rail => app.rail_view(ui),
                    LayoutMode::Desk => app.desk_view(ui),
                });
            });
            let update = output
                .platform_output
                .accesskit_update
                .clone()
                .expect("accesskit update");
            output.drop_without_applying_deltas();
            update
        };
        let _ = render(&mut app, vec![]);
        let _ = render(&mut app, vec![]);
        app.apply_result_card_request(super::result_card::ResultCardRequest::Convert {
            entry_id: 202,
            source: "5 m".to_string(),
            dimension: crate::mathlang::units::UnitDimension::LENGTH,
            anchor: egui::Rect::from_min_size(egui::pos2(40.0, 60.0), egui::vec2(80.0, 24.0)),
        });
        let _ = render(&mut app, vec![]);
        let update = render(&mut app, vec![]);
        let search = update
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == egui::accesskit::Role::TextInput
                    && node.label() == Some("Search compatible units")
            })
            .map(|(_, node)| node)
            .unwrap_or_else(|| {
                let nodes: Vec<(egui::accesskit::Role, Option<String>)> = update
                    .nodes
                    .iter()
                    .map(|(_, node)| (node.role(), node.label().map(str::to_string)))
                    .collect();
                panic!("{layout:?}: missing named search node; nodes: {nodes:?}")
            });
        assert!(
            search
                .description()
                .is_some_and(|description| description.contains("Up/Down")
                    && description.contains("Enter")
                    && description.contains("Esc")),
            "{layout:?}: missing search description: {:?}",
            search.description()
        );
        assert_eq!(
            search.placeholder(),
            Some("Search compatible units…"),
            "{layout:?}"
        );

        // Typing filters the query while the accessible name/description persist.
        let _ = render(&mut app, vec![assist_text("feet")]);
        let update = render(&mut app, vec![]);
        let search = update
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == egui::accesskit::Role::TextInput
                    && node.label() == Some("Search compatible units")
            })
            .map(|(_, node)| node)
            .unwrap_or_else(|| panic!("{layout:?}: search lost name after typing"));
        assert!(
            search
                .description()
                .is_some_and(|description| description.contains("Up/Down")),
            "{layout:?}: search lost description after typing"
        );
        assert_eq!(search.value(), Some("feet"), "{layout:?}");
    }
}

#[test]
fn assist_popup_keyboard_selection_scrolls_long_list_into_view_with_metadata_visible() {
    let expected_rows = crate::assist::unit_picker_rows("", None);
    assert!(
        expected_rows.len() > 15,
        "expected a long unit list: {}",
        expected_rows.len()
    );
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        for size in [egui::vec2(720.0, 520.0), egui::vec2(360.0, 520.0)] {
            let ctx = egui::Context::default();
            let mut app = LocalCasApp::test_app(&ctx);
            app.help_open = false;
            app.settings.layout = layout;
            warm_assist_input(&ctx, &mut app, layout, size);
            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("unit(")]);
            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let rows = app.assist_popup.as_ref().expect("unit( popup").rows.clone();
            assert!(rows.len() > 15, "{layout:?} {size:?}: short list");
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            let context = format!("{layout:?} {size:?}");

            for (step, expected_row) in rows.iter().enumerate().skip(1) {
                let _ = render_for_layout(
                    &ctx,
                    &mut app,
                    layout,
                    size,
                    vec![assist_key(egui::Key::ArrowDown, egui::Modifiers::NONE)],
                );
                let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
                let state = app.assist_popup.as_ref().expect("popup stays open");
                assert_eq!(state.selected, step, "{context}: selection step {step}");
                let row = &state.rows[step];
                assert_eq!(row, expected_row, "{context}: row mismatch");
                let label = if row.detail.is_empty() {
                    row.display.clone()
                } else {
                    format!("{}  —  {}", row.display, row.detail)
                };
                let row_rect = texts
                    .iter()
                    .find(|(text, _)| text == &label)
                    .map(|(_, rect)| *rect)
                    .unwrap_or_else(|| panic!("{context}: missing selected row {label:?}"));
                let popup_rect = super::assist_popup::stored_popup_rect(&ctx)
                    .unwrap_or_else(|| panic!("{context}: missing popup rect"));
                assert!(
                    row_rect.min.y >= popup_rect.min.y - 0.5
                        && row_rect.max.y <= popup_rect.max.y + 0.5
                        && row_rect.min.x >= screen.min.x - 0.5
                        && row_rect.max.x <= screen.max.x + 0.5,
                    "{context}: selected row {label:?} at {row_rect:?} outside popup {popup_rect:?}/screen {screen:?}"
                );
            }

            // Selected-row metadata stays visible outside the scrolling list.
            let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let popup_rect = super::assist_popup::stored_popup_rect(&ctx)
                .unwrap_or_else(|| panic!("{context}: missing popup rect"));
            let metadata_rect = texts
                .iter()
                .find(|(text, _)| text.starts_with("Signature: "))
                .map(|(_, rect)| *rect)
                .unwrap_or_else(|| panic!("{context}: missing selected metadata"));
            assert!(
                metadata_rect.min.y >= popup_rect.min.y - 0.5
                    && metadata_rect.max.y <= popup_rect.max.y + 0.5
                    && metadata_rect.min.x >= screen.min.x - 0.5
                    && metadata_rect.max.x <= screen.max.x + 0.5,
                "{context}: metadata {metadata_rect:?} outside popup {popup_rect:?}/screen {screen:?}"
            );

            // The scrolled highlighted row remains clickable and accepts without
            // auto-evaluating.
            let state = app.assist_popup.as_ref().expect("popup stays open");
            let row = &state.rows[state.selected];
            let label = if row.detail.is_empty() {
                row.display.clone()
            } else {
                format!("{}  —  {}", row.display, row.detail)
            };
            let row_rect = texts
                .iter()
                .find(|(text, _)| text == &label)
                .map(|(_, rect)| *rect)
                .unwrap_or_else(|| panic!("{context}: missing selected row"));
            for events in click_positions(egui::PointerButton::Primary, row_rect.center()) {
                let _ = render_for_layout(&ctx, &mut app, layout, size, events);
            }
            assert!(
                app.assist_popup.is_none(),
                "{context}: click did not accept"
            );
            assert_ne!(app.input, "unit(", "{context}: click did not insert a unit");
            assert!(
                app.session.entries.is_empty(),
                "{context}: accepting must not auto-evaluate"
            );
        }
    }
}

fn assist_key(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

fn assist_ctrl_space() -> egui::Event {
    assist_key(egui::Key::Space, egui::Modifiers::CTRL)
}

fn assist_text(text: &str) -> egui::Event {
    egui::Event::Text(text.to_string())
}

fn render_for_layout(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    layout: LayoutMode,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> Vec<(String, egui::Rect)> {
    match layout {
        LayoutMode::Rail => render_rail(ctx, app, size, events),
        LayoutMode::Desk => render_desk(ctx, app, size, events),
    }
}

/// Warm up two frames so the input card's initial focus request is active.
fn warm_assist_input(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    layout: LayoutMode,
    size: egui::Vec2,
) {
    let _ = render_for_layout(ctx, app, layout, size, vec![]);
    let _ = render_for_layout(ctx, app, layout, size, vec![]);
    assert!(!app.focus_input, "input focus should have been requested");
}

fn app_with_assist_constants(ctx: &egui::Context) -> LocalCasApp {
    let mut app = LocalCasApp::test_app(ctx);
    app.browser
        .set_constants_outcome(Ok(constants_test_catalog()));
    app
}

fn find_row_rect(texts: &[(String, egui::Rect)], prefix: &str) -> egui::Rect {
    texts
        .iter()
        .find(|(text, _)| text.starts_with(prefix))
        .map(|(_, rect)| *rect)
        .unwrap_or_else(|| {
            panic!(
                "missing popup row {prefix:?}; texts: {:?}",
                texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
            )
        })
}

#[test]
fn assist_constants_hash_opens_filters_and_tab_inserts_short_alias() {
    let ctx = egui::Context::default();
    let mut app = app_with_assist_constants(&ctx);
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);
    warm_assist_input(&ctx, &mut app, layout, size);

    // Typing `#` opens the constants picker immediately.
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("#")]);
    assert_eq!(app.input, "#");
    let popup = app
        .assist_popup
        .as_ref()
        .expect("`#` opens constants popup");
    assert_eq!(popup.mode, crate::assist::PopupMode::Constants);
    assert_eq!(popup.replace_start, 0);
    assert!(popup.rows.iter().any(|row| row.insert_text == "#c"));

    // Continuing to type filters the open picker.
    let texts = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("spe")]);
    assert_eq!(app.input, "#spe");
    let popup = app.assist_popup.as_ref().expect("#spe popup");
    assert_eq!(popup.query, "spe");
    let selected = popup.selected_row().expect("selected row");
    assert_eq!(selected.insert_text, "#c");
    assert!(selected
        .description
        .to_lowercase()
        .contains("speed of light"));
    let joined = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        joined.contains("#c  —  speed of light in vacuum"),
        "{joined}"
    );
    assert!(joined.contains("Signature: #c"), "{joined}");
    assert!(joined.contains("Example: #c"), "{joined}");
    assert!(joined.contains("299792458.0"), "{joined}");
    assert!(joined.contains("SciPy · CODATA 2022"), "{joined}");

    // Tab accepts the highlighted row without submitting; focus/cursor stay
    // usable for continued typing.
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    assert_eq!(app.input, "#c");
    assert!(app.assist_popup.is_none());
    assert!(app.session.entries.is_empty(), "accepting must not submit");
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text(" + 1")]);
    assert_eq!(app.input, "#c + 1", "accept keeps focus and cursor");
    assert!(app.session.entries.is_empty());
}

#[test]
fn assist_constants_click_inserts_selected_row_and_specific_alias() {
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);

    // Clicking the highlighted primary row inserts `#c`.
    {
        let ctx = egui::Context::default();
        let mut app = app_with_assist_constants(&ctx);
        warm_assist_input(&ctx, &mut app, layout, size);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("#spe")]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let pos = find_row_rect(&texts, "#c  —").center();
        for events in click_positions(egui::PointerButton::Primary, pos) {
            let _ = render_for_layout(&ctx, &mut app, layout, size, events);
        }
        assert_eq!(app.input, "#c");
        assert!(app.assist_popup.is_none());
        assert!(app.session.entries.is_empty());
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text(" + 1")]);
        assert_eq!(app.input, "#c + 1", "click accept keeps focus and cursor");
    }

    // Clicking an explicit alias row inserts that alias.
    {
        let ctx = egui::Context::default();
        let mut app = app_with_assist_constants(&ctx);
        warm_assist_input(&ctx, &mut app, layout, size);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("#spe")]);
        assert!(app
            .assist_popup
            .as_ref()
            .expect("alias popup")
            .rows
            .iter()
            .any(|row| row.insert_text == "#speed_of_light"));
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let pos = find_row_rect(&texts, "#speed_of_light  —").center();
        for events in click_positions(egui::PointerButton::Primary, pos) {
            let _ = render_for_layout(&ctx, &mut app, layout, size, events);
        }
        assert_eq!(app.input, "#speed_of_light");
        assert!(app.assist_popup.is_none());
        assert!(app.session.entries.is_empty());
    }
}

#[test]
fn assist_constants_unavailable_keeps_static_rows_and_friendly_note() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);
    warm_assist_input(&ctx, &mut app, layout, size);

    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("#")]);
    let popup = app.assist_popup.as_ref().expect("unavailable `#` popup");
    assert_eq!(popup.mode, crate::assist::PopupMode::Constants);
    assert!(popup
        .note
        .as_deref()
        .is_some_and(|note| note.contains("SciPy")));
    assert!(popup.rows.iter().any(|row| row.insert_text == "pi"));
    assert!(popup
        .rows
        .iter()
        .any(|row| row.insert_text == "golden_ratio"));
    assert!(!popup
        .rows
        .iter()
        .any(|row| row.insert_text.starts_with('#')));

    let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
    let joined = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(joined.contains("pi  —"), "static rows missing: {joined}");
    assert!(
        joined.contains("SciPy"),
        "unavailable note missing: {joined}"
    );
    assert!(joined.contains("Sage · exact"), "{joined}");

    // Static constants stay selectable even when SciPy is unavailable.
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    assert_eq!(app.input, "pi");
    assert!(app.assist_popup.is_none());
    assert!(app.session.entries.is_empty());
}

#[test]
fn assist_conversion_target_filters_length_units_and_click_inserts_ft() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);
    warm_assist_input(&ctx, &mut app, layout, size);

    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("5 m to ")]);
    let popup = app.assist_popup.as_ref().expect("conversion target popup");
    assert_eq!(popup.mode, crate::assist::PopupMode::Units);
    assert_eq!(popup.replace_start, 7);
    for unit in ["ft", "in", "km"] {
        assert!(
            popup.rows.iter().any(|row| row.insert_text == unit),
            "missing length unit `{unit}`"
        );
    }
    assert!(!popup.rows.iter().any(|row| row.insert_text == "s"));
    assert!(popup
        .rows
        .iter()
        .all(|row| row.group.as_deref() == Some("Length")));
    assert!(popup.rows.iter().any(|row| row.meta.contains("Length")));

    let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
    let joined = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(joined.contains("Length"), "group heading missing: {joined}");
    assert!(
        joined.contains("Meta: Length"),
        "unit metadata missing: {joined}"
    );

    let pos = find_row_rect(&texts, "ft  —").center();
    for events in click_positions(egui::PointerButton::Primary, pos) {
        let _ = render_for_layout(&ctx, &mut app, layout, size, events);
    }
    assert_eq!(app.input, "5 m to ft");
    assert!(app.assist_popup.is_none());
    assert!(app.session.entries.is_empty(), "accepting must not submit");
}

#[test]
fn assist_arrow_navigation_and_tab_inserts_ft() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let layout = LayoutMode::Desk;
    let size = egui::vec2(1100.0, 760.0);
    warm_assist_input(&ctx, &mut app, layout, size);

    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("5 m to ")]);
    assert!(app.assist_popup.is_some());
    for _ in 0..12 {
        if app
            .assist_popup
            .as_ref()
            .and_then(|popup| popup.selected_row())
            .is_some_and(|row| row.insert_text == "ft")
        {
            break;
        }
        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::ArrowDown, egui::Modifiers::NONE)],
        );
    }
    assert_eq!(
        app.assist_popup
            .as_ref()
            .and_then(|popup| popup.selected_row())
            .map(|row| row.insert_text.as_str()),
        Some("ft")
    );
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    assert_eq!(app.input, "5 m to ft");
    assert!(app.assist_popup.is_none());
    assert!(app.session.entries.is_empty());
}

#[test]
fn assist_speed_units_unit_call_and_tab_unit_picker_filter() {
    // Speed conversion target lists velocity units.
    {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        let layout = LayoutMode::Rail;
        let size = egui::vec2(1100.0, 760.0);
        warm_assist_input(&ctx, &mut app, layout, size);
        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_text("100 km/h to ")],
        );
        let popup = app.assist_popup.as_ref().expect("speed popup");
        assert_eq!(popup.mode, crate::assist::PopupMode::Units);
        for unit in ["m/s", "km/h", "mph"] {
            assert!(
                popup.rows.iter().any(|row| row.insert_text == unit),
                "missing speed unit `{unit}`"
            );
        }
        assert!(!popup.rows.iter().any(|row| row.insert_text == "kg"));
    }

    // `unit(` opens the all-units picker and typed filtering narrows it.
    {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        let layout = LayoutMode::Rail;
        let size = egui::vec2(1100.0, 760.0);
        warm_assist_input(&ctx, &mut app, layout, size);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("unit(")]);
        let popup = app.assist_popup.as_ref().expect("unit( popup");
        assert_eq!(popup.mode, crate::assist::PopupMode::Units);
        assert_eq!(popup.replace_start, 5);
        let all_len = popup.rows.len();
        assert!(all_len > 20);
        let groups: std::collections::HashSet<&str> = popup
            .rows
            .iter()
            .filter_map(|row| row.group.as_deref())
            .collect();
        assert!(groups.len() > 2, "all units should be grouped");

        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("k")]);
        assert_eq!(app.input, "unit(k");
        let filtered = app.assist_popup.as_ref().expect("filtered unit popup");
        assert_eq!(filtered.query, "k");
        assert!(filtered.rows.len() < all_len);
        assert!(filtered.rows.len() > 1);
        assert!(filtered.rows.iter().any(|row| row.insert_text == "kg"));
        assert!(filtered
            .rows
            .iter()
            .all(|row| row.insert_text.to_lowercase().contains('k')
                || row.description.to_lowercase().contains('k')
                || row.meta.to_lowercase().contains('k')));
    }

    // `9.81 ` alone never opens a popup; explicit Ctrl+Space opens the unit picker.
    {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        let layout = LayoutMode::Rail;
        let size = egui::vec2(1100.0, 760.0);
        warm_assist_input(&ctx, &mut app, layout, size);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("9.81 ")]);
        assert_eq!(app.input, "9.81 ");
        assert!(app.assist_popup.is_none());
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
        let popup = app
            .assist_popup
            .as_ref()
            .expect("Ctrl+Space opens unit picker");
        assert_eq!(popup.mode, crate::assist::PopupMode::Units);
        assert_eq!(popup.replace_start, 5);
        assert_eq!(popup.query, "");
        assert!(popup.rows.iter().any(|row| row.insert_text == "m"));
    }
}

#[test]
fn assist_ordinary_typing_never_opens_popup_and_typing_closes_completion() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);
    warm_assist_input(&ctx, &mut app, layout, size);

    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("5 m")]);
    assert_eq!(app.input, "5 m");
    assert!(
        app.assist_popup.is_none(),
        "ordinary typing must not open popup"
    );

    // Explicit Ctrl+Space opens completion; typing within the word filters it, then
    // typing a space closes it when the word/trigger is gone.
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
    let popup = app
        .assist_popup
        .as_ref()
        .expect("Ctrl+Space completion popup");
    assert_eq!(popup.mode, crate::assist::PopupMode::Completion);
    assert_eq!(popup.query, "m");
    assert_eq!(popup.replace_start, 2);

    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("e")]);
    assert_eq!(app.input, "5 me");
    let popup = app
        .assist_popup
        .as_ref()
        .expect("filtered completion popup");
    assert_eq!(popup.query, "me");
    assert!(popup
        .rows
        .iter()
        .all(|row| row.insert_text.starts_with("me")));

    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text(" ")]);
    assert_eq!(app.input, "5 me ");
    assert!(app.assist_popup.is_none());

    // Clear, then verify deleting an automatic trigger closes its picker.
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert_eq!(app.input, "");
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("unit(")]);
    assert!(app.assist_popup.is_some());
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Backspace, egui::Modifiers::NONE)],
    );
    assert_eq!(app.input, "unit");
    assert!(app.assist_popup.is_none());

    // A single completion match still requires explicit Ctrl+Space to open,
    // then Tab accepts it (no auto-accept/cycling).
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert_eq!(app.input, "");
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("pi")]);
    assert!(app.assist_popup.is_none());
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
    let popup = app
        .assist_popup
        .as_ref()
        .expect("single candidate popup opens");
    assert!(popup.rows.iter().any(|row| row.insert_text == "pi"));
    assert_eq!(app.input, "pi");
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    assert_eq!(app.input, "pi");
    assert!(app.assist_popup.is_none());
    assert!(app.session.entries.is_empty());
}

#[test]
fn assist_open_completion_popup_closes_when_word_deleted_to_empty() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);
    warm_assist_input(&ctx, &mut app, layout, size);

    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("si")]);
    assert!(app.assist_popup.is_none(), "typing must not auto-open");
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
    let popup = app
        .assist_popup
        .as_ref()
        .expect("Ctrl+Space opens completion");
    assert_eq!(popup.mode, crate::assist::PopupMode::Completion);
    assert_eq!(popup.query, "si");

    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Backspace, egui::Modifiers::NONE)],
    );
    assert_eq!(app.input, "s");
    let popup = app
        .assist_popup
        .as_ref()
        .expect("filtering within the word keeps completion open");
    assert_eq!(popup.query, "s");

    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Backspace, egui::Modifiers::NONE)],
    );
    assert_eq!(app.input, "");
    assert!(
        app.assist_popup.is_none(),
        "deleting the word to empty must close the completion popup"
    );

    // Explicit Ctrl+Space on empty input still opens the full completion list and it
    // remains open across a no-change frame.
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
    let popup = app
        .assist_popup
        .as_ref()
        .expect("explicit Ctrl+Space on empty opens completion list");
    assert_eq!(popup.mode, crate::assist::PopupMode::Completion);
    assert_eq!(popup.query, "");
    assert!(popup.rows.iter().any(|row| row.insert_text == "sin"));
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
    assert!(
        app.assist_popup.is_some(),
        "explicit empty-word completion popup persists"
    );
}

#[test]
fn assist_explicit_tab_unit_picker_filters_on_typing_and_does_not_reopen() {
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);

    // Typing filters the explicit Ctrl+Space `9.81 ` unit picker, and Tab accepts
    // into the suffix span.
    {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        warm_assist_input(&ctx, &mut app, layout, size);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("9.81 ")]);
        assert!(app.assist_popup.is_none());
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
        let all_len = app
            .assist_popup
            .as_ref()
            .expect("Ctrl+Space opens unit picker")
            .rows
            .len();

        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("k")]);
        assert_eq!(app.input, "9.81 k");
        let filtered = app
            .assist_popup
            .as_ref()
            .expect("typing keeps explicit unit picker open");
        assert_eq!(filtered.mode, crate::assist::PopupMode::Units);
        assert_eq!(filtered.replace_start, 5);
        assert_eq!(filtered.query, "k");
        assert!(filtered.rows.len() < all_len);
        assert!(filtered.rows.iter().any(|row| row.insert_text == "kg"));
        assert!(filtered.rows.iter().any(|row| row.insert_text == "km"));

        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("g")]);
        assert_eq!(app.input, "9.81 kg");
        let narrowed = app
            .assist_popup
            .as_ref()
            .expect("further typing narrows unit picker");
        assert_eq!(narrowed.mode, crate::assist::PopupMode::Units);
        assert_eq!(narrowed.replace_start, 5);
        assert_eq!(narrowed.query, "kg");
        assert!(narrowed.rows.iter().any(|row| row.insert_text == "kg"));
        let selected = narrowed
            .selected_row()
            .expect("selected row")
            .insert_text
            .clone();

        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
        );
        assert_eq!(app.input, format!("9.81 {selected}"));
        assert!(app.assist_popup.is_none());
        assert!(app.session.entries.is_empty());
    }

    // Dismissing the explicit picker must not reopen it on later typing.
    {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        warm_assist_input(&ctx, &mut app, layout, size);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("9.81 ")]);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
        assert!(app.assist_popup.is_some());
        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::Escape, egui::Modifiers::NONE)],
        );
        assert!(app.assist_popup.is_none());
        assert_eq!(app.input, "9.81 ");

        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("k")]);
        assert_eq!(app.input, "9.81 k");
        assert!(
            app.assist_popup.is_none(),
            "dismissed explicit unit picker must not reopen on ordinary typing"
        );
    }

    // Deleting the trigger space closes the picker and typing it again does
    // not reopen the explicit picker.
    {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        warm_assist_input(&ctx, &mut app, layout, size);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("9.81 ")]);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("k")]);
        assert!(app.assist_popup.is_some());
        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::Backspace, egui::Modifiers::NONE)],
        );
        assert_eq!(app.input, "9.81 ");
        assert!(
            app.assist_popup.is_some(),
            "clearing the query keeps the picker on the same trigger span"
        );
        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::Backspace, egui::Modifiers::NONE)],
        );
        assert_eq!(app.input, "9.81");
        assert!(app.assist_popup.is_none());

        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text(" ")]);
        assert_eq!(app.input, "9.81 ");
        assert!(
            app.assist_popup.is_none(),
            "ordinary typing after deleting the trigger must not reopen popup"
        );
    }
}

#[test]
fn assist_cursor_movement_and_focus_loss_close_or_refresh_popup() {
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);

    // Left away from `5 m to ` closes the popup; Tab cannot accept into the
    // stale trigger span and corrupt the input.
    {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        warm_assist_input(&ctx, &mut app, layout, size);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("5 m to ")]);
        assert!(app.assist_popup.is_some());
        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::ArrowLeft, egui::Modifiers::NONE)],
        );
        assert!(
            app.assist_popup.is_none(),
            "Left away from conversion trigger closes popup"
        );
        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
        );
        assert_eq!(
            app.input, "5 m to ",
            "Tab after cursor moved left must not accept into stale span"
        );
    }

    // Home away from the same trigger closes the popup; moving the cursor
    // back to the trigger without typing does not auto-open it.
    {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        warm_assist_input(&ctx, &mut app, layout, size);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("5 m to ")]);
        assert!(app.assist_popup.is_some());
        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::Home, egui::Modifiers::NONE)],
        );
        assert!(app.assist_popup.is_none());
        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::End, egui::Modifiers::NONE)],
        );
        assert!(
            app.assist_popup.is_none(),
            "cursor-only movement back to trigger must not auto-open popup"
        );
    }

    // Right and End away from a mid-input conversion trigger close its popup.
    for (key, expected_input) in [
        (egui::Key::ArrowRight, "5 m to ft + 2"),
        (egui::Key::End, "5 m to ft + 2"),
    ] {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        warm_assist_input(&ctx, &mut app, layout, size);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("5 m to ft")]);
        let popup = app.assist_popup.as_ref().expect("conversion target popup");
        assert_eq!(popup.mode, crate::assist::PopupMode::Units);
        assert_eq!(popup.replace_start, 7);
        assert_eq!(popup.query, "ft");

        app.input = "5 m to ft + 2".to_string();
        app.pending_cursor = Some(9);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        assert!(
            app.assist_popup.is_some(),
            "cursor still in trigger span keeps popup"
        );
        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(key, egui::Modifiers::NONE)],
        );
        assert_eq!(app.input, expected_input);
        assert!(
            app.assist_popup.is_none(),
            "{key:?} away from trigger closes popup"
        );
    }

    // Moving within the `#` token refreshes the picker query.
    {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        warm_assist_input(&ctx, &mut app, layout, size);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("#spe")]);
        assert_eq!(app.assist_popup.as_ref().unwrap().query, "spe");
        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::ArrowLeft, egui::Modifiers::NONE)],
        );
        let refreshed = app.assist_popup.as_ref().expect("still in # trigger span");
        assert_eq!(refreshed.mode, crate::assist::PopupMode::Constants);
        assert_eq!(refreshed.replace_start, 0);
        assert_eq!(refreshed.query, "sp");
        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::Home, egui::Modifiers::NONE)],
        );
        assert!(
            app.assist_popup.is_none(),
            "Home leaving # trigger span closes popup"
        );
    }

    // Focus loss closes the popup and later Tab cannot corrupt the input or
    // reopen/refocus the editor.
    {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        warm_assist_input(&ctx, &mut app, layout, size);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("5 m to ")]);
        assert!(app.assist_popup.is_some());
        ctx.memory_mut(|memory| memory.surrender_focus(input::input_id()));
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        assert!(app.assist_popup.is_none(), "focus loss closes popup");
        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
        );
        assert_eq!(
            app.input, "5 m to ",
            "Tab after focus loss must not accept into stale span"
        );
    }
}

#[test]
fn assist_completion_popup_renders_selected_metadata_and_contextual_ranking() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);
    warm_assist_input(&ctx, &mut app, layout, size);

    // Explicit Ctrl+Space opens a completion popup with enriched metadata.
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("si")]);
    assert!(app.assist_popup.is_none());
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
    let popup = app.assist_popup.as_ref().expect("completion popup");
    assert_eq!(popup.mode, crate::assist::PopupMode::Completion);
    let selected = popup.selected_row().expect("selected completion").clone();
    assert!(!selected.signature.is_empty());
    assert!(!selected.description.is_empty());
    assert!(!selected.example.is_empty());
    let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
    let joined = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        joined.contains(&format!("Signature: {}", selected.signature)),
        "signature missing: {joined}"
    );
    assert!(
        joined.contains(&selected.description),
        "description missing: {joined}"
    );
    assert!(
        joined.contains(&format!("Example: {}", selected.example)),
        "example missing: {joined}"
    );
    assert!(
        joined.contains(&format!("Meta: {}", selected.meta)),
        "meta missing: {joined}"
    );

    // Unit-position completion ranks unit rows ahead of functions.
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    warm_assist_input(&ctx, &mut app, layout, size);
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("9.81 m")]);
    assert!(app.assist_popup.is_none());
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
    let popup = app.assist_popup.as_ref().expect("unit position completion");
    assert_eq!(popup.mode, crate::assist::PopupMode::Completion);
    let unit_pos = popup
        .rows
        .iter()
        .position(|row| row.insert_text == "m")
        .expect("unit m");
    let function_pos = popup
        .rows
        .iter()
        .position(|row| row.insert_text == "mean")
        .expect("function mean");
    assert!(
        unit_pos < function_pos,
        "unit-position completion should rank units ahead of functions"
    );
}

#[test]
fn assist_up_down_navigate_popup_not_history_then_history_when_closed() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let mut old_one = terminal_entry(1);
    old_one.input = "9 + 9".into();
    let mut old_two = terminal_entry(2);
    old_two.input = "2 + 5".into();
    app.session = Session::new(vec![old_one, old_two]);
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);
    warm_assist_input(&ctx, &mut app, layout, size);

    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("5 m to ")]);
    let popup = app.assist_popup.as_ref().expect("unit popup");
    let len = popup.rows.len();
    assert_eq!(popup.selected, 0);

    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::ArrowDown, egui::Modifiers::NONE)],
    );
    assert_eq!(app.assist_popup.as_ref().unwrap().selected, 1);
    assert_eq!(app.input, "5 m to ", "Down must not recall history");
    assert!(app.history_cursor.is_none());

    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::ArrowUp, egui::Modifiers::NONE)],
    );
    assert_eq!(app.assist_popup.as_ref().unwrap().selected, 0);
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::ArrowUp, egui::Modifiers::NONE)],
    );
    assert_eq!(app.assist_popup.as_ref().unwrap().selected, len - 1);
    assert_eq!(app.input, "5 m to ", "Up must not recall history");
    assert!(app.history_cursor.is_none());

    // Escape dismisses the popup; Up/Down now recall history again.
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert!(app.assist_popup.is_none());
    assert_eq!(app.input, "5 m to ");
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::ArrowUp, egui::Modifiers::NONE)],
    );
    assert_eq!(app.input, "2 + 5");
    assert_eq!(app.history_cursor, Some(1));
}

#[test]
fn assist_escape_dismisses_popup_first_then_clears_input() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);
    warm_assist_input(&ctx, &mut app, layout, size);

    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("#spe")]);
    assert!(app.assist_popup.is_some());
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert!(app.assist_popup.is_none());
    assert_eq!(app.input, "#spe", "first Esc dismisses popup only");

    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert!(app.assist_popup.is_none());
    assert_eq!(app.input, "", "second Esc clears input");
}

#[test]
fn assist_selection_never_submits_and_enter_evaluates_with_popup_open() {
    // Selection/click never adds a session entry or bridge submission.
    {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        let layout = LayoutMode::Rail;
        let size = egui::vec2(1100.0, 760.0);
        warm_assist_input(&ctx, &mut app, layout, size);
        app.session = Session::new(vec![terminal_entry(1)]);
        app.session.select(Some(1));
        let snapshot = app.session.clone();
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("5 m")]);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
        assert!(app.assist_popup.is_some());
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let pos = find_row_rect(&texts, "mm  —").center();
        for events in click_positions(egui::PointerButton::Primary, pos) {
            let _ = render_for_layout(&ctx, &mut app, layout, size, events);
        }
        assert_eq!(app.input, "5 mm");
        assert!(app.assist_popup.is_none());
        assert_eq!(
            app.session, snapshot,
            "click selection must not submit or touch history/selection"
        );
    }

    // Enter with a popup open submits exactly once and clears input.
    {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        let layout = LayoutMode::Rail;
        let size = egui::vec2(1100.0, 760.0);
        warm_assist_input(&ctx, &mut app, layout, size);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("5 m")]);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
        assert!(app.assist_popup.is_some());
        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        assert!(app.assist_popup.is_none());
        assert_eq!(app.input, "");
        assert_eq!(app.session.entries.len(), 1, "Enter submits once");
        let entry = app.session.entries.last().expect("pending entry");
        assert_eq!(entry.input, "5 m");
        assert_eq!(entry.outcome, Outcome::Pending);
        assert_eq!(app.session.selected, Some(entry.id));

        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        assert_eq!(
            app.session.entries.len(),
            1,
            "empty Enter must not submit again"
        );
    }
}

#[test]
fn assist_popup_renders_across_layout_schemes_and_window_sizes() {
    let size_cases = [
        ("normal", egui::vec2(1100.0, 760.0)),
        ("narrow", egui::vec2(720.0, 520.0)),
    ];
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            for (size_label, size) in size_cases {
                let ctx = egui::Context::default();
                let scheme = scheme_by_id(scheme_id);
                apply_visuals(&ctx, &scheme);
                let mut app = app_with_assist_constants(&ctx);
                app.settings.layout = layout;
                warm_assist_input(&ctx, &mut app, layout, size);

                let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("#spe")]);
                assert!(
                    app.assist_popup.is_some(),
                    "{scheme_id} {layout:?} {size_label}: popup missing"
                );
                let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
                let row_rect = find_row_rect(&texts, "#c  —");
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                assert!(
                    row_rect.min.x >= screen.min.x - 1.0
                        && row_rect.min.y >= screen.min.y - 1.0
                        && row_rect.max.x <= screen.max.x + 1.0
                        && row_rect.max.y <= screen.max.y + 1.0,
                    "{scheme_id} {layout:?} {size_label}: popup row overflowed screen: {row_rect:?} in {screen:?}"
                );

                let pos = row_rect.center();
                for events in click_positions(egui::PointerButton::Primary, pos) {
                    let _ = render_for_layout(&ctx, &mut app, layout, size, events);
                }
                assert_eq!(
                    app.input, "#c",
                    "{scheme_id} {layout:?} {size_label}: popup row not clickable"
                );
                assert!(app.session.entries.is_empty());
            }
        }
    }
}

const INLINE_MEAN_LINE: &str = "mean(list) — arithmetic mean · example: mean([1, 2, 3, 4])";
const INLINE_NORMAL_LINE: &str =
    "normal(mu, sigma, x) — normal probability density · example: normal(0, 1, x)";
const INLINE_C_LINE: &str = "#c — speed of light in vacuum · 299792458 m s^-1";
const INLINE_M_LINE: &str = "m — length (metre) · prefixable unit";

fn inline_text_rect(texts: &[(String, egui::Rect)], wanted: &str) -> Option<egui::Rect> {
    texts
        .iter()
        .find(|(text, _)| text == wanted)
        .map(|(_, rect)| *rect)
}

fn collect_text_details(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect, bool, String)>) {
    match shape {
        egui::Shape::Text(text) => {
            let rendered = text
                .galley
                .rows
                .iter()
                .map(|row| row.row.text())
                .collect::<String>();
            out.push((
                text.galley.text().to_string(),
                text.visual_bounding_rect(),
                text.galley.elided,
                rendered,
            ));
        }
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_text_details(shape, out);
            }
        }
        _ => {}
    }
}

fn set_editor_input_at(app: &mut LocalCasApp, input: &str, cursor_byte: usize) {
    app.input = input.to_string();
    app.pending_cursor = Some(cursor_byte);
    app.refresh_diagnostics();
}

fn editor_char_cursor_state(ctx: &egui::Context) -> Option<(usize, usize)> {
    egui::TextEdit::load_state(ctx, input::input_id())
        .and_then(|state| state.cursor.char_range())
        .map(|range| (range.primary.index.0, range.secondary.index.0))
}

fn input_has_focus(ctx: &egui::Context) -> bool {
    ctx.memory(|memory| memory.has_focus(input::input_id()))
}

#[test]
fn inline_help_strip_follows_recognized_tokens_across_layouts_and_schemes() {
    let cases: [(&str, usize, usize, &str); 5] = [
        ("mean([1, 2, 3, 4])", 2, 5, INLINE_MEAN_LINE),
        ("normal(0, 1, x)", 3, 7, INLINE_NORMAL_LINE),
        ("#c ", 2, 3, INLINE_C_LINE),
        ("5 m", 3, 1, INLINE_M_LINE),
        ("m ", 1, 2, INLINE_M_LINE),
    ];
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            let ctx = egui::Context::default();
            let scheme = scheme_by_id(scheme_id);
            apply_visuals(&ctx, &scheme);
            let mut app = app_with_assist_constants(&ctx);
            app.settings.layout = layout;
            let size = egui::vec2(1100.0, 760.0);
            warm_assist_input(&ctx, &mut app, layout, size);

            for (input, on_cursor, off_cursor, expected) in cases {
                set_editor_input_at(&mut app, input, on_cursor);
                let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
                assert!(
                    inline_text_rect(&texts, expected).is_some(),
                    "{scheme_id} {layout:?} `{input}` cursor {on_cursor}: missing {expected:?}; texts: {:?}",
                    texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
                );

                set_editor_input_at(&mut app, input, off_cursor);
                let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
                assert!(
                    inline_text_rect(&texts, expected).is_none(),
                    "{scheme_id} {layout:?} `{input}` cursor {off_cursor}: strip should hide off token"
                );
            }
        }
    }
}

#[test]
fn inline_help_strip_updates_on_cursor_movement_and_typing() {
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        let mut app = app_with_assist_constants(&ctx);
        let size = egui::vec2(1100.0, 760.0);
        warm_assist_input(&ctx, &mut app, layout, size);

        set_editor_input_at(&mut app, "  mean", 6);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        assert!(
            inline_text_rect(&texts, INLINE_MEAN_LINE).is_some(),
            "{layout:?}: strip should show at token end"
        );

        // ArrowLeft stays inside `mean`.
        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::ArrowLeft, egui::Modifiers::NONE)],
        );
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        assert!(
            inline_text_rect(&texts, INLINE_MEAN_LINE).is_some(),
            "{layout:?}: strip should stay while cursor moves within token"
        );

        // Home leaves the token on leading whitespace.
        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::Home, egui::Modifiers::NONE)],
        );
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        assert!(
            inline_text_rect(&texts, INLINE_MEAN_LINE).is_none(),
            "{layout:?}: strip should hide off token"
        );

        // End returns to the token end.
        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::End, egui::Modifiers::NONE)],
        );
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        assert!(
            inline_text_rect(&texts, INLINE_MEAN_LINE).is_some(),
            "{layout:?}: strip should return when cursor moves back on token"
        );

        // Typing a trailing space moves the cursor off the token.
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text(" ")]);
        assert_eq!(app.input, "  mean ");
        assert!(
            inline_text_rect(&texts, INLINE_MEAN_LINE).is_none(),
            "{layout:?}: strip should hide after typing off token"
        );
    }
}

#[test]
fn inline_help_strip_truncates_on_one_line_within_card_across_layouts_schemes_and_sizes() {
    let prefix = "normal(mu, sigma, x) — normal probability density";
    let size_cases = [
        ("narrow", egui::vec2(720.0, 520.0), false),
        ("very_narrow", egui::vec2(360.0, 520.0), true),
    ];
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            for (size_label, size, must_truncate) in size_cases {
                let ctx = egui::Context::default();
                let scheme = scheme_by_id(scheme_id);
                apply_visuals(&ctx, &scheme);
                let mut app = app_with_assist_constants(&ctx);
                app.settings.layout = layout;
                warm_assist_input(&ctx, &mut app, layout, size);

                set_editor_input_at(&mut app, "normal(0, 1, x)", 3);
                let output = ctx.run_ui(raw_input(size, vec![]), |ui| {
                    egui::CentralPanel::default().show(ui, |ui| match layout {
                        LayoutMode::Rail => app.rail_view(ui),
                        LayoutMode::Desk => app.desk_view(ui),
                    });
                });
                let mut details = Vec::new();
                for clipped in &output.shapes {
                    collect_text_details(&clipped.shape, &mut details);
                }
                output.drop_without_applying_deltas();
                let (strip_text, strip_rect, strip_elided, strip_rendered) = details
                    .iter()
                    .find(|(text, _, _, _)| text.starts_with(prefix) && text.contains('—'))
                    .map(|(text, rect, elided, rendered)| {
                        (text.clone(), *rect, *elided, rendered.clone())
                    })
                    .unwrap_or_else(|| {
                        panic!(
                            "{scheme_id} {layout:?} {size_label}: strip missing; texts: {:?}",
                            details.iter().map(|(text, ..)| text).collect::<Vec<_>>()
                        )
                    });
                let card_rect = app
                    .tour_targets
                    .get(&tour::TourTarget::InputCard)
                    .copied()
                    .expect("input card rect");
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                assert!(
                    strip_rect.min.x >= screen.min.x - 1.0
                        && strip_rect.min.y >= screen.min.y - 1.0
                        && strip_rect.max.x <= screen.max.x + 1.0
                        && strip_rect.max.y <= screen.max.y + 1.0,
                    "{scheme_id} {layout:?} {size_label}: strip overflowed screen: {strip_rect:?} in {screen:?}"
                );
                assert!(
                    strip_rect.min.x >= card_rect.min.x - 1.0
                        && strip_rect.min.y >= card_rect.min.y - 1.0
                        && strip_rect.max.x <= card_rect.max.x + 1.0
                        && strip_rect.max.y <= card_rect.max.y + 1.0,
                    "{scheme_id} {layout:?} {size_label}: strip overflowed input card: {strip_rect:?} in {card_rect:?}"
                );
                assert!(
                    strip_rect.height() <= 24.0,
                    "{scheme_id} {layout:?} {size_label}: strip wrapped onto multiple lines: {strip_rect:?}"
                );
                if must_truncate {
                    assert!(
                        strip_elided,
                        "{scheme_id} {layout:?} {size_label}: expected elided strip"
                    );
                    assert!(
                        strip_rendered.ends_with('…'),
                        "{scheme_id} {layout:?} {size_label}: expected ellipsis, got {strip_rendered:?}"
                    );
                    assert_ne!(strip_rendered, INLINE_NORMAL_LINE);
                    assert!(
                        strip_rendered.chars().count() < strip_text.chars().count(),
                        "{scheme_id} {layout:?} {size_label}: rendered text was not shortened"
                    );
                }
            }
        }
    }
}

#[test]
fn inline_help_strip_is_read_only_and_never_steals_focus_or_submits() {
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        let mut app = app_with_assist_constants(&ctx);
        let size = egui::vec2(1100.0, 760.0);
        app.session = Session::new(vec![terminal_entry(1)]);
        app.session.select(Some(1));
        warm_assist_input(&ctx, &mut app, layout, size);

        set_editor_input_at(&mut app, "mean([1, 2, 3, 4])", 2);
        // Settle one frame before capturing the strip geometry.
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let strip_rect = inline_text_rect(&texts, INLINE_MEAN_LINE)
            .unwrap_or_else(|| panic!("{layout:?}: strip missing before interaction"));
        let snapshot = app.session.clone();
        let input_before = app.input.clone();
        let cursor_before = editor_char_cursor_state(&ctx).expect("editor cursor state");
        assert!(
            input_has_focus(&ctx),
            "{layout:?}: input should start focused"
        );

        // Hovering the strip changes nothing.
        for events in [vec![egui::Event::PointerMoved(strip_rect.center())], vec![]] {
            let _ = render_for_layout(&ctx, &mut app, layout, size, events);
            assert!(input_has_focus(&ctx), "{layout:?}: hover stole focus");
            assert_eq!(app.input, input_before, "{layout:?}: hover edited input");
            assert_eq!(
                editor_char_cursor_state(&ctx),
                Some(cursor_before),
                "{layout:?}: hover moved cursor/selection"
            );
            assert_eq!(app.session, snapshot, "{layout:?}: hover submitted");
        }

        // Clicking the strip changes nothing and never submits.
        for events in click_positions(egui::PointerButton::Primary, strip_rect.center()) {
            let _ = render_for_layout(&ctx, &mut app, layout, size, events);
            assert!(
                input_has_focus(&ctx),
                "{layout:?}: clicking strip stole input focus"
            );
            assert_eq!(
                app.input, input_before,
                "{layout:?}: clicking strip edited input"
            );
            assert_eq!(
                editor_char_cursor_state(&ctx),
                Some(cursor_before),
                "{layout:?}: clicking strip moved cursor/selection"
            );
            assert_eq!(
                app.session, snapshot,
                "{layout:?}: clicking strip submitted or touched history"
            );
            assert!(
                app.assist_popup.is_none(),
                "{layout:?}: clicking strip opened a popup"
            );
        }
    }
}

#[test]
fn inline_help_strip_keeps_f1_and_contextual_help_intact() {
    let ctx = egui::Context::default();
    let mut app = app_with_assist_constants(&ctx);
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);
    warm_assist_input(&ctx, &mut app, layout, size);

    set_editor_input_at(&mut app, "mean([1, 2, 3, 4])", 2);
    let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
    assert!(
        inline_text_rect(&texts, INLINE_MEAN_LINE).is_some(),
        "strip should be visible before help checks"
    );

    // Contextual Help still resolves from the same input/cursor position.
    let context = app.current_help_context(&ctx);
    assert_eq!(
        context,
        HelpContext::new(context_key_for("mean([1, 2, 3, 4])", Some(2)))
    );
    let entry = crate::help::entry(context.key).expect("contextual help entry");
    let help_size = egui::vec2(1100.0, 12000.0);
    let help_texts = render_help_rail(&ctx, &mut app, help_size, vec![]);
    assert!(
        help_texts.iter().any(|(text, _)| text == entry.title),
        "Help panel title missing: {:?}",
        help_texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
    );
    assert!(
        help_texts.iter().any(|(text, _)| text == entry.summary),
        "Help panel summary missing for {}",
        entry.key
    );
    assert!(
        help_texts
            .iter()
            .any(|(text, _)| text == entry.examples[0].input),
        "Help panel primary example missing for {}",
        entry.key
    );
    assert!(
        !help_texts.iter().any(|(text, _)| text == entry.syntax[0]),
        "Help panel syntax should be collapsed by default for {}",
        entry.key
    );

    let help_texts = expand_help_details_in_rail(&ctx, &mut app, help_size);
    assert!(
        help_texts.iter().any(|(text, _)| text == entry.syntax[0]),
        "Help panel syntax missing for {} after expanding Details",
        entry.key
    );

    // F1 still toggles Help while the inline strip is visible.
    assert!(app.help_open);
    for expected_open in [false, true] {
        let output = ctx.run_ui(
            raw_input(size, vec![assist_key(egui::Key::F1, egui::Modifiers::NONE)]),
            |ui| {
                let width = app.handle_global_shortcuts(ui.ctx());
                app.chrome_ui(ui, width);
            },
        );
        let chrome_texts = rendered_texts(&output);
        output.drop_without_applying_deltas();
        assert_eq!(app.help_open, expected_open, "F1 should toggle Help");
        assert!(
            inline_text_rect(&chrome_texts, INLINE_MEAN_LINE).is_some(),
            "strip should remain visible after F1 toggle"
        );
    }
    assert!(
        !app.help_details.expanded(),
        "closing and reopening Help must reset Details collapsed"
    );
}

fn set_test_scheme(ctx: &egui::Context, app: &mut LocalCasApp, scheme_id: &str) {
    let scheme = scheme_by_id(scheme_id);
    app.settings.color_scheme = scheme_id.to_string();
    app.settings_scheme = scheme_id.to_string();
    app.last_scheme_id = scheme_id.to_string();
    apply_visuals(ctx, &scheme);
}

fn expected_char_cursor(input: &str, byte: usize) -> (usize, usize) {
    let char_index = input[..byte].chars().count();
    (char_index, char_index)
}

fn click_quick_fix(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    layout: LayoutMode,
    size: egui::Vec2,
    label: &str,
) {
    let _ = render_for_layout(ctx, app, layout, size, vec![]);
    let texts = render_for_layout(ctx, app, layout, size, vec![]);
    let pos = button_center(&texts, label);
    for events in click_positions(egui::PointerButton::Primary, pos) {
        let _ = render_for_layout(ctx, app, layout, size, events);
    }
}

#[test]
fn inline_quick_fix_unit_fot_rewrites_to_ft_focuses_and_refreshes_without_submit_or_history() {
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        let size = egui::vec2(1100.0, 760.0);
        let mut app = app_with_assist_constants(&ctx);
        app.settings.layout = layout;
        app.session = Session::new(vec![terminal_entry(74)]);
        app.session.select(Some(74));
        set_editor_input_at(&mut app, "unit(fot)", "unit(fot)".len());
        assert!(
            !app.diagnostics.is_empty(),
            "{layout:?}: `unit(fot)` should produce a parser diagnostic"
        );
        app.diagnostic_submitted = true;
        app.history_cursor = Some(0);
        let snapshot = app.session.clone();

        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        assert!(
            input_has_focus(&ctx),
            "{layout:?}: editor should start focused"
        );
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        assert!(
            texts.iter().any(|(text, _)| text == "Replace fot with ft"),
            "{layout:?}: missing quick-fix button; texts: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        );
        let pos = button_center(&texts, "Replace fot with ft");
        for events in click_positions(egui::PointerButton::Primary, pos) {
            let _ = render_for_layout(&ctx, &mut app, layout, size, events);
        }

        assert_eq!(
            app.input, "unit(ft)",
            "{layout:?}: click did not rewrite input"
        );
        assert!(
            app.diagnostics.is_empty(),
            "{layout:?}: diagnostics not refreshed: {:?}",
            app.diagnostics
        );
        assert!(!app.diagnostic_submitted, "{layout:?}: stale error tone");
        let (compiled_text, compiled_result) = app
            .compiled_input
            .as_ref()
            .unwrap_or_else(|| panic!("{layout:?}: live preview missing"));
        assert_eq!(
            compiled_text, "unit(ft)",
            "{layout:?}: preview not refreshed"
        );
        assert!(
            compiled_result.is_ok(),
            "{layout:?}: preview should compile rewritten input"
        );
        assert_eq!(
            editor_char_cursor_state(&ctx),
            Some(expected_char_cursor("unit(ft)", 7)),
            "{layout:?}: cursor should follow replacement end"
        );
        assert!(
            input_has_focus(&ctx),
            "{layout:?}: editor should be refocused after click"
        );
        assert_eq!(app.history_cursor, None, "{layout:?}: history-cursor stale");
        assert_eq!(app.assist_popup, None, "{layout:?}: popup stale");
        assert_eq!(app.session, snapshot, "{layout:?}: session changed");
        assert_eq!(app.session.entries.len(), 1, "{layout:?}: history changed");
        assert_eq!(
            app.session.selected,
            Some(74),
            "{layout:?}: selection changed"
        );
        assert_eq!(
            app.bridge.submitted_count(),
            0,
            "{layout:?}: bridge submitted"
        );
    }
}

#[test]
fn inline_quick_fix_equation_operator_rewrites_to_double_equals() {
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        let size = egui::vec2(1100.0, 760.0);
        let mut app = app_with_assist_constants(&ctx);
        app.settings.layout = layout;
        set_editor_input_at(&mut app, "x^2 = 4", "x^2 = 4".len());
        let snapshot = app.session.clone();

        click_quick_fix(&ctx, &mut app, layout, size, "Use == to solve");

        assert_eq!(app.input, "x^2 == 4", "{layout:?}");
        assert!(
            app.diagnostics.is_empty(),
            "{layout:?}: {:?}",
            app.diagnostics
        );
        let (compiled_text, compiled_result) = app
            .compiled_input
            .as_ref()
            .unwrap_or_else(|| panic!("{layout:?}: live preview missing"));
        assert_eq!(compiled_text, "x^2 == 4", "{layout:?}");
        assert!(
            compiled_result.is_ok(),
            "{layout:?}: rewrite should compile"
        );
        assert_eq!(
            editor_char_cursor_state(&ctx),
            Some(expected_char_cursor("x^2 == 4", 6)),
            "{layout:?}: cursor should follow `==`"
        );
        assert!(input_has_focus(&ctx), "{layout:?}: editor should refocus");
        assert_eq!(app.session, snapshot, "{layout:?}: session changed");
        assert_eq!(
            app.bridge.submitted_count(),
            0,
            "{layout:?}: bridge submitted"
        );
    }
}

#[test]
fn inline_quick_fix_buttons_hidden_for_valid_input_and_unrelated_diagnostics() {
    let cases = ["x = 4", "1 +", "(2]"];
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            for input in cases {
                let ctx = egui::Context::default();
                let size = egui::vec2(1100.0, 760.0);
                let mut app = app_with_assist_constants(&ctx);
                set_test_scheme(&ctx, &mut app, scheme_id);
                app.settings.layout = layout;
                set_editor_input_at(&mut app, input, input.len());
                let fixes = crate::assist::quick_fixes_for_diagnostics(
                    input,
                    &app.diagnostics,
                    &app.browser.constants_catalog,
                );
                assert!(
                    fixes.is_empty(),
                    "{scheme_id} {layout:?} `{input}`: unexpected fixes {fixes:?}"
                );
                if input == "x = 4" {
                    assert!(app.diagnostics.is_empty(), "valid assignment compiles");
                } else {
                    assert!(
                        !app.diagnostics.is_empty(),
                        "{input} should produce an unrelated diagnostic"
                    );
                }
                let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
                let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
                let labels: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
                assert!(
                    !labels.iter().any(|text| {
                        text.starts_with("Replace ")
                            || *text == "Use == to solve"
                            || *text == "Add )"
                            || *text == "Add ]"
                            || *text == "Remove )"
                            || *text == "Remove ]"
                    }),
                    "{scheme_id} {layout:?} `{input}`: unexpected quick-fix button: {labels:?}"
                );
                assert_eq!(app.session.entries.len(), 0);
                assert_eq!(app.bridge.submitted_count(), 0);
            }
        }
    }
}

#[test]
fn inline_quick_fix_delimiter_repairs_apply_add_and_remove() {
    let cases = [
        ("(2 + 3", "Add )", "(2 + 3)", 7),
        ("[1, 2", "Add ]", "[1, 2]", 6),
        ("2)", "Remove )", "2", 1),
        ("[1, 2]]", "Remove ]", "[1, 2]", 6),
    ];
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        for (input, label, expected, cursor) in cases {
            let ctx = egui::Context::default();
            let size = egui::vec2(1100.0, 760.0);
            let mut app = app_with_assist_constants(&ctx);
            app.settings.layout = layout;
            set_editor_input_at(&mut app, input, input.len());
            let snapshot = app.session.clone();

            click_quick_fix(&ctx, &mut app, layout, size, label);

            let context = format!("{layout:?} `{input}` -> `{expected}`");
            assert_eq!(app.input, expected, "{context}");
            assert!(
                app.diagnostics.is_empty(),
                "{context}: {:?}",
                app.diagnostics
            );
            let (compiled_text, compiled_result) = app
                .compiled_input
                .as_ref()
                .unwrap_or_else(|| panic!("{context}: live preview missing"));
            assert_eq!(compiled_text, expected, "{context}");
            assert!(compiled_result.is_ok(), "{context}: preview should compile");
            assert_eq!(
                editor_char_cursor_state(&ctx),
                Some(expected_char_cursor(expected, cursor)),
                "{context}: cursor"
            );
            assert!(input_has_focus(&ctx), "{context}: editor should refocus");
            assert_eq!(app.session, snapshot, "{context}: session changed");
            assert_eq!(
                app.bridge.submitted_count(),
                0,
                "{context}: bridge submitted"
            );
        }
    }
}

#[test]
fn inline_quick_fix_layouts_schemes_and_narrow_windows_keep_buttons_clickable() {
    let cases = [
        ("unit(fot)", "Replace fot with ft", "unit(ft)", 7),
        ("5 m to fot", "Replace fot with ft", "5 m to ft", 9),
        ("x^2 = 4", "Use == to solve", "x^2 == 4", 6),
        ("(2 + 3", "Add )", "(2 + 3)", 7),
    ];
    let sizes = [
        ("standard", egui::vec2(1100.0, 760.0)),
        ("minimum", egui::vec2(720.0, 520.0)),
        ("narrow", egui::vec2(360.0, 520.0)),
    ];
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            for (size_label, size) in sizes {
                for (input, label, expected, cursor) in cases {
                    let ctx = egui::Context::default();
                    let mut app = app_with_assist_constants(&ctx);
                    set_test_scheme(&ctx, &mut app, scheme_id);
                    app.settings.layout = layout;
                    app.help_open = false;
                    set_editor_input_at(&mut app, input, input.len());

                    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
                    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
                    assert!(
                        input_has_focus(&ctx),
                        "{scheme_id} {layout:?} {size_label} `{input}`: editor not focused"
                    );
                    let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
                    let context =
                        format!("{scheme_id} {layout:?} {size_label} `{input}` `{label}`");
                    let button_rect = inline_text_rect(&texts, label).unwrap_or_else(|| {
                        panic!(
                            "{context}: missing button; texts: {:?}",
                            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
                        )
                    });
                    let card_rect = app
                        .tour_targets
                        .get(&tour::TourTarget::InputCard)
                        .copied()
                        .unwrap_or_else(|| panic!("{context}: input card rect missing"));
                    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                    assert!(
                        button_rect.min.x >= card_rect.min.x - 1.0
                            && button_rect.min.y >= card_rect.min.y - 1.0
                            && button_rect.max.x <= card_rect.max.x + 1.0
                            && button_rect.max.y <= card_rect.max.y + 1.0,
                        "{context}: button overflowed input card: {button_rect:?} in {card_rect:?}"
                    );
                    assert!(
                        button_rect.min.x >= screen.min.x - 1.0
                            && button_rect.min.y >= screen.min.y - 1.0
                            && button_rect.max.x <= screen.max.x + 1.0
                            && button_rect.max.y <= screen.max.y + 1.0,
                        "{context}: button overflowed screen: {button_rect:?} in {screen:?}"
                    );
                    let pos = button_rect.center();
                    for events in click_positions(egui::PointerButton::Primary, pos) {
                        let _ = render_for_layout(&ctx, &mut app, layout, size, events);
                    }
                    assert_eq!(app.input, expected, "{context}: click failed");
                    assert!(app.diagnostics.is_empty(), "{context}: diagnostics stale");
                    let (compiled_text, compiled_result) = app
                        .compiled_input
                        .as_ref()
                        .unwrap_or_else(|| panic!("{context}: preview missing"));
                    assert_eq!(compiled_text, expected, "{context}");
                    assert!(compiled_result.is_ok(), "{context}");
                    assert_eq!(
                        editor_char_cursor_state(&ctx),
                        Some(expected_char_cursor(expected, cursor)),
                        "{context}: cursor"
                    );
                    assert!(input_has_focus(&ctx), "{context}: editor focus lost");
                    assert_eq!(app.bridge.submitted_count(), 0, "{context}: submitted");
                }
            }
        }
    }
}

#[test]
fn inline_quick_fix_tooltip_and_scipy_unavailable_constant_filtering() {
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| {
            style.interaction.tooltip_delay = 0.0;
            style.interaction.show_tooltips_only_when_still = false;
        });
        let size = egui::vec2(1100.0, 760.0);
        let mut app = app_with_assist_constants(&ctx);
        app.settings.layout = layout;
        set_editor_input_at(&mut app, "#spe", 4);
        let expected_fix = crate::assist::quick_fixes_for_diagnostics(
            "#spe",
            &app.diagnostics,
            &app.browser.constants_catalog,
        )
        .into_iter()
        .next()
        .expect("available catalog should offer a constant fix");
        assert_eq!(expected_fix.label, "Replace with #c");

        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let pos = button_center(&texts, "Replace with #c");
        let mut tooltip_texts = Vec::new();
        for _ in 0..3 {
            let texts = render_for_layout(
                &ctx,
                &mut app,
                layout,
                size,
                vec![egui::Event::PointerMoved(pos)],
            );
            tooltip_texts.extend(texts.into_iter().map(|(text, _)| text));
        }
        assert!(
            tooltip_texts
                .iter()
                .any(|text| text.contains(&expected_fix.tooltip)),
            "{layout:?}: missing quick-fix tooltip `{}`; saw {tooltip_texts:?}",
            expected_fix.tooltip
        );

        for events in click_positions(egui::PointerButton::Primary, pos) {
            let _ = render_for_layout(&ctx, &mut app, layout, size, events);
        }
        assert_eq!(app.input, "#c", "{layout:?}");
        assert!(
            app.diagnostics.is_empty(),
            "{layout:?}: {:?}",
            app.diagnostics
        );
        assert_eq!(
            editor_char_cursor_state(&ctx),
            Some(expected_char_cursor("#c", 2)),
            "{layout:?}: cursor"
        );

        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        app.settings.layout = layout;
        app.browser.set_constants_outcome(Err(
            "SciPy is not available in the configured Sage Python; physical constants are unavailable."
                .to_string(),
        ));
        set_editor_input_at(&mut app, "#spe", 4);
        assert!(
            !app.diagnostics.is_empty(),
            "{layout:?}: #spe should diagnose"
        );
        assert!(
            crate::assist::quick_fixes_for_diagnostics(
                "#spe",
                &app.diagnostics,
                &app.browser.constants_catalog,
            )
            .is_empty(),
            "{layout:?}: unavailable SciPy catalog must hide constant fixes"
        );
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        assert!(
            !texts.iter().any(|(text, _)| text.starts_with("Replace ")),
            "{layout:?}: constant quick-fix button leaked without SciPy; texts: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        );
    }
}

#[test]
fn apply_quick_fix_edit_clears_stale_popup_history_and_keeps_session_unchanged() {
    let ctx = egui::Context::default();
    let size = egui::vec2(1100.0, 760.0);
    let mut app = app_with_assist_constants(&ctx);
    app.settings.layout = LayoutMode::Rail;
    app.session = Session::new(vec![terminal_entry(75)]);
    app.session.select(Some(75));
    let snapshot = app.session.clone();
    app.input = "x^2 = 4".to_string();
    app.refresh_diagnostics();
    assert!(!app.diagnostics.is_empty());
    app.diagnostic_submitted = true;
    app.history_cursor = Some(0);
    app.assist_popup =
        crate::assist::popup_for_input("5 m to ", 7, &app.browser.constants_catalog, &[], false);
    assert!(app.assist_popup.is_some(), "stale popup fixture missing");

    app.apply_quick_fix_edit("x^2 == 4", 6);

    assert_eq!(app.input, "x^2 == 4");
    assert!(app.diagnostics.is_empty());
    assert!(!app.diagnostic_submitted);
    assert_eq!(app.history_cursor, None);
    assert_eq!(app.assist_popup, None);
    assert_eq!(app.pending_cursor, Some(6));
    assert!(app.focus_input);
    let (compiled_text, compiled_result) =
        app.compiled_input.as_ref().expect("live preview refreshed");
    assert_eq!(compiled_text, "x^2 == 4");
    assert!(compiled_result.is_ok());
    assert_eq!(app.session, snapshot);
    assert_eq!(app.bridge.submitted_count(), 0);

    let _ = render_for_layout(&ctx, &mut app, LayoutMode::Rail, size, vec![]);
    let _ = render_for_layout(&ctx, &mut app, LayoutMode::Rail, size, vec![]);
    assert_eq!(
        editor_char_cursor_state(&ctx),
        Some(expected_char_cursor("x^2 == 4", 6))
    );
    assert!(input_has_focus(&ctx));
    assert_eq!(app.session, snapshot);
    assert_eq!(app.bridge.submitted_count(), 0);
}

#[test]
fn inline_quick_fix_row_wraps_multiple_buttons_in_narrow_windows() {
    let input = "kgg + fot + kgg";
    let size = egui::vec2(360.0, 520.0);
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            let ctx = egui::Context::default();
            let mut app = app_with_assist_constants(&ctx);
            set_test_scheme(&ctx, &mut app, scheme_id);
            app.settings.layout = layout;
            app.help_open = false;
            app.input = input.to_string();
            app.pending_cursor = Some(input.len());
            app.diagnostics = vec![
                Diagnostic {
                    span: crate::mathlang::diagnostics::Span::new(0, 3),
                    message: "unknown unit `kgg`".to_string(),
                    hint: None,
                },
                Diagnostic {
                    span: crate::mathlang::diagnostics::Span::new(6, 9),
                    message: "unknown unit `fot`".to_string(),
                    hint: None,
                },
                Diagnostic {
                    span: crate::mathlang::diagnostics::Span::new(12, 15),
                    message: "unknown unit `kgg`".to_string(),
                    hint: None,
                },
            ];

            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let context = format!("{scheme_id} {layout:?}");
            let kgg_rects: Vec<egui::Rect> = texts
                .iter()
                .filter(|(text, _)| text == "Replace kgg with kg")
                .map(|(_, rect)| *rect)
                .collect();
            assert_eq!(kgg_rects.len(), 2, "{context}: kgg buttons missing");
            let fot_rect = inline_text_rect(&texts, "Replace fot with ft")
                .unwrap_or_else(|| panic!("{context}: fot button missing"));
            let card_rect = app
                .tour_targets
                .get(&tour::TourTarget::InputCard)
                .copied()
                .expect("input card rect");
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            let all_rects = [kgg_rects[0], kgg_rects[1], fot_rect];
            for rect in all_rects {
                assert!(
                    rect.min.x >= card_rect.min.x - 1.0
                        && rect.min.y >= card_rect.min.y - 1.0
                        && rect.max.x <= card_rect.max.x + 1.0
                        && rect.max.y <= card_rect.max.y + 1.0,
                    "{context}: wrapped button overflowed card: {rect:?} in {card_rect:?}"
                );
                assert!(
                    rect.min.x >= screen.min.x - 1.0
                        && rect.min.y >= screen.min.y - 1.0
                        && rect.max.x <= screen.max.x + 1.0
                        && rect.max.y <= screen.max.y + 1.0,
                    "{context}: wrapped button overflowed screen: {rect:?} in {screen:?}"
                );
            }
            let min_y = all_rects
                .iter()
                .map(|rect| rect.min.y)
                .fold(f32::INFINITY, f32::min);
            let max_y = all_rects
                .iter()
                .map(|rect| rect.min.y)
                .fold(f32::NEG_INFINITY, f32::max);
            assert!(
                max_y > min_y + 1.0,
                "{context}: expected quick-fix buttons to wrap; rects {all_rects:?}"
            );

            let pos = fot_rect.center();
            for events in click_positions(egui::PointerButton::Primary, pos) {
                let _ = render_for_layout(&ctx, &mut app, layout, size, events);
            }
            let expected = "kgg + ft + kgg";
            assert_eq!(app.input, expected, "{context}: wrapped click failed");
            assert!(app.diagnostics.is_empty(), "{context}: diagnostics stale");
            assert_eq!(
                editor_char_cursor_state(&ctx),
                Some(expected_char_cursor(expected, 8)),
                "{context}: cursor"
            );
            assert!(input_has_focus(&ctx), "{context}: editor focus lost");
            assert_eq!(app.bridge.submitted_count(), 0, "{context}: submitted");
        }
    }
}

fn error_result_entry(id: u64, input: &str, message: &str) -> HistoryEntry {
    HistoryEntry {
        id,
        backend: crate::cas::BackendId::Sage,
        input: input.to_string(),
        latex: None,
        sage_display: format!("sage_display_{id}"),
        kind: crate::mathlang::CalculationKind::Expression,
        outcome: Outcome::Error {
            message: message.to_string(),
        },
        created_at_secs: id,
    }
}

fn error_quick_fix_constant_catalog() -> crate::constants::ConstantsCatalog {
    use crate::sage::protocol::{ConstantEntry, Response};
    let entry =
        |name: &str, title: &str, aliases: &[&str], value: &str, unit: &str| ConstantEntry {
            name: name.into(),
            title: title.into(),
            aliases: aliases.iter().map(|alias| (*alias).to_string()).collect(),
            scipy_key: title.into(),
            value: value.into(),
            unit: unit.into(),
            uncertainty: "0.0".into(),
            relative_uncertainty: "0.0".into(),
        };
    let response = Response::Constants {
        id: 9,
        ok: true,
        available: true,
        codata: Some("CODATA 2022".into()),
        entries: vec![
            entry(
                "speed_of_light_in_vacuum",
                "speed of light in vacuum",
                &["c", "speed_of_light"],
                "299792458.0",
                "m s^-1",
            ),
            entry("foo_bar", "Foo bar constant", &["foo_b"], "42.0", ""),
        ],
        error: None,
    };
    crate::constants::ConstantsCatalog::from_response(response).expect("error quick-fix catalog")
}

#[test]
fn error_card_conversion_quick_fix_rewrites_editor_focuses_without_submit_or_history() {
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            let ctx = egui::Context::default();
            let size = egui::vec2(1100.0, 760.0);
            let mut app = app_with_assist_constants(&ctx);
            set_test_scheme(&ctx, &mut app, scheme_id);
            app.help_open = false;
            app.settings.layout = layout;
            let id = 130;
            app.session = Session::new(vec![error_result_entry(
                id,
                "5 m to s",
                "cannot convert length to time",
            )]);
            app.session.select(Some(id));
            let snapshot = app.session.clone();
            let fixes = crate::assist::quick_fixes_for_error(
                "5 m to s",
                &app.browser.constants_catalog,
                &session_var_names(&app.session.entries),
            );
            let labels: Vec<&str> = fixes.iter().map(|fix| fix.label.as_str()).collect();
            assert_eq!(
                labels,
                vec!["Replace s with m", "Replace s with km", "Replace s with cm"],
                "{scheme_id} {layout:?}"
            );
            let target = fixes
                .iter()
                .find(|fix| fix.replacement == "km")
                .expect("km replacement");

            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
            assert!(
                all.contains(&"Copy Sage"),
                "{scheme_id} {layout:?}: {all:?}"
            );
            assert!(
                all.contains(&"cannot convert length to time"),
                "{scheme_id} {layout:?}: error text changed; {all:?}"
            );
            for label in &labels {
                assert!(
                    all.contains(label),
                    "{scheme_id} {layout:?}: missing `{label}`; {all:?}"
                );
            }
            assert!(
                !all.contains(&"Next steps"),
                "{scheme_id} {layout:?}: Next steps must stay hidden for errors; {all:?}"
            );

            click_quick_fix(&ctx, &mut app, layout, size, &target.label);
            let context = format!("{scheme_id} {layout:?}");
            assert_eq!(app.input, target.new_input, "{context}");
            assert_eq!(app.input, "5 m to km", "{context}");
            assert_eq!(
                editor_char_cursor_state(&ctx),
                Some(expected_char_cursor(&target.new_input, target.cursor)),
                "{context}: cursor"
            );
            assert!(input_has_focus(&ctx), "{context}: editor should refocus");
            let (compiled_text, compiled_result) = app
                .compiled_input
                .as_ref()
                .unwrap_or_else(|| panic!("{context}: live preview missing"));
            assert_eq!(compiled_text, &target.new_input, "{context}");
            assert!(compiled_result.is_ok(), "{context}: preview should compile");
            assert_eq!(app.session, snapshot, "{context}: session changed");
            assert_eq!(
                app.bridge.submitted_count(),
                0,
                "{context}: bridge submitted"
            );
            assert!(app.result_unit_picker.is_none(), "{context}: picker opened");
        }
    }
}

#[test]
fn error_card_solve_for_unknowns_rewrites_exact_solve_calls() {
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            for (label, expected_input) in [
                ("Solve for x", "solve(x + y == 3, x)"),
                ("Solve for y", "solve(x + y == 3, y)"),
            ] {
                let ctx = egui::Context::default();
                let size = egui::vec2(1100.0, 760.0);
                let mut app = app_with_assist_constants(&ctx);
                set_test_scheme(&ctx, &mut app, scheme_id);
                app.help_open = false;
                app.settings.layout = layout;
                let id = 131;
                app.session = Session::new(vec![error_result_entry(
                    id,
                    "x + y == 3",
                    "solve returned multiple unknowns",
                )]);
                app.session.select(Some(id));
                let snapshot = app.session.clone();
                let fixes = crate::assist::quick_fixes_for_error(
                    "x + y == 3",
                    &app.browser.constants_catalog,
                    &session_var_names(&app.session.entries),
                );
                assert_eq!(
                    fixes
                        .iter()
                        .map(|fix| fix.label.as_str())
                        .collect::<Vec<_>>(),
                    vec!["Solve for x", "Solve for y"],
                    "{scheme_id} {layout:?}"
                );

                let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
                let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
                let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
                assert!(
                    all.contains(&"Copy Sage"),
                    "{scheme_id} {layout:?}: {all:?}"
                );
                assert!(
                    all.contains(&"Solve for x"),
                    "{scheme_id} {layout:?}: {all:?}"
                );
                assert!(
                    all.contains(&"Solve for y"),
                    "{scheme_id} {layout:?}: {all:?}"
                );
                assert!(
                    all.iter().position(|text| *text == "Solve for x")
                        < all.iter().position(|text| *text == "Solve for y"),
                    "{scheme_id} {layout:?}: solve order changed; {all:?}"
                );
                assert!(
                    !all.contains(&"Next steps"),
                    "{scheme_id} {layout:?}: Next steps leaked; {all:?}"
                );

                click_quick_fix(&ctx, &mut app, layout, size, label);
                let context = format!("{scheme_id} {layout:?} `{label}`");
                assert_eq!(app.input, expected_input, "{context}");
                assert_eq!(
                    editor_char_cursor_state(&ctx),
                    Some(expected_char_cursor(expected_input, expected_input.len())),
                    "{context}: cursor"
                );
                assert!(input_has_focus(&ctx), "{context}: editor should refocus");
                let (compiled_text, compiled_result) = app
                    .compiled_input
                    .as_ref()
                    .unwrap_or_else(|| panic!("{context}: live preview missing"));
                assert_eq!(compiled_text, expected_input, "{context}");
                assert!(compiled_result.is_ok(), "{context}: preview should compile");
                assert_eq!(app.session, snapshot, "{context}: session changed");
                assert_eq!(
                    app.bridge.submitted_count(),
                    0,
                    "{context}: bridge submitted"
                );
            }
        }
    }
}

#[test]
fn error_card_function_typo_quick_fix_rewrites_simplify() {
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            let ctx = egui::Context::default();
            let size = egui::vec2(1100.0, 760.0);
            let mut app = app_with_assist_constants(&ctx);
            set_test_scheme(&ctx, &mut app, scheme_id);
            app.help_open = false;
            app.settings.layout = layout;
            let id = 132;
            app.session = Session::new(vec![error_result_entry(
                id,
                "simplfy(x)",
                "name 'simplfy' is not defined",
            )]);
            app.session.select(Some(id));
            let snapshot = app.session.clone();

            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
            assert!(
                all.contains(&"Copy Sage"),
                "{scheme_id} {layout:?}: {all:?}"
            );
            assert!(
                all.contains(&"Replace simplfy with simplify"),
                "{scheme_id} {layout:?}: {all:?}"
            );

            click_quick_fix(
                &ctx,
                &mut app,
                layout,
                size,
                "Replace simplfy with simplify",
            );
            let context = format!("{scheme_id} {layout:?}");
            assert_eq!(app.input, "simplify(x)", "{context}");
            assert_eq!(
                editor_char_cursor_state(&ctx),
                Some(expected_char_cursor("simplify(x)", "simplify".len())),
                "{context}: cursor"
            );
            assert!(input_has_focus(&ctx), "{context}: editor should refocus");
            assert_eq!(app.session, snapshot, "{context}: session changed");
            assert_eq!(
                app.bridge.submitted_count(),
                0,
                "{context}: bridge submitted"
            );
        }
    }
}

#[test]
fn error_card_unknown_constant_quick_fix_uses_loaded_catalog_only() {
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            let ctx = egui::Context::default();
            let size = egui::vec2(1100.0, 760.0);
            let mut app = LocalCasApp::test_app(&ctx);
            set_test_scheme(&ctx, &mut app, scheme_id);
            app.browser
                .set_constants_outcome(Ok(error_quick_fix_constant_catalog()));
            app.help_open = false;
            app.settings.layout = layout;
            let id = 133;
            app.session = Session::new(vec![error_result_entry(
                id,
                "#foo",
                "unknown physical constant #foo",
            )]);
            app.session.select(Some(id));
            let snapshot = app.session.clone();
            let fixes = crate::assist::quick_fixes_for_error(
                "#foo",
                &app.browser.constants_catalog,
                &session_var_names(&app.session.entries),
            );
            assert_eq!(fixes.len(), 1, "{scheme_id} {layout:?}: {fixes:?}");
            assert_eq!(fixes[0].label, "Replace with #foo_bar");
            assert_eq!(fixes[0].new_input, "#foo_bar");

            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
            assert!(
                all.contains(&"Copy Sage"),
                "{scheme_id} {layout:?}: {all:?}"
            );
            assert!(
                all.contains(&"Replace with #foo_bar"),
                "{scheme_id} {layout:?}: {all:?}"
            );

            click_quick_fix(&ctx, &mut app, layout, size, "Replace with #foo_bar");
            let context = format!("{scheme_id} {layout:?}");
            assert_eq!(app.input, "#foo_bar", "{context}");
            assert_eq!(
                editor_char_cursor_state(&ctx),
                Some(expected_char_cursor("#foo_bar", "#foo_bar".len())),
                "{context}: cursor"
            );
            assert!(input_has_focus(&ctx), "{context}: editor should refocus");
            assert_eq!(app.session, snapshot, "{context}: session changed");
            assert_eq!(
                app.bridge.submitted_count(),
                0,
                "{context}: bridge submitted"
            );
        }
    }

    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            let ctx = egui::Context::default();
            let mut app = LocalCasApp::test_app(&ctx);
            set_test_scheme(&ctx, &mut app, scheme_id);
            let id = 134;
            app.session = Session::new(vec![error_result_entry(
                id,
                "#foo",
                "unknown physical constant #foo",
            )]);
            app.session.select(Some(id));
            app.browser.set_constants_outcome(Err(
                "SciPy is not available in the configured Sage Python; physical constants are unavailable."
                    .to_string(),
            ));
            assert!(
                crate::assist::quick_fixes_for_error(
                    "#foo",
                    &app.browser.constants_catalog,
                    &session_var_names(&app.session.entries),
                )
                .is_empty(),
                "unavailable catalog must not suggest physical constants"
            );
            app.settings.layout = layout;
            app.help_open = false;
            let size = egui::vec2(1100.0, 760.0);
            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
            assert!(
                all.contains(&"Copy Sage"),
                "{scheme_id} {layout:?}: {all:?}"
            );
            assert!(
                all.iter().all(|text| !text.starts_with("Replace with #")),
                "{scheme_id} {layout:?}: constant quick fix leaked without catalog; {all:?}"
            );
        }
    }
}

#[test]
fn error_card_quick_fixes_hidden_for_zero_unknown_equations_raw_sage_and_unrelated_errors() {
    let cases = [
        ("1 + 2 == 3", "no free variables"),
        ("x^2 == 4", "single unknown auto-solve"),
        ("sage: simplfy(x)", "sage returned an error"),
        ("  sage: x + y == 3", "sage returned an error"),
        ("x + 1", "division by zero"),
        ("foo(x)", "unrelated runtime error"),
    ];
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            for (input, message) in cases {
                let ctx = egui::Context::default();
                let size = egui::vec2(1100.0, 760.0);
                let mut app = app_with_assist_constants(&ctx);
                set_test_scheme(&ctx, &mut app, scheme_id);
                app.help_open = false;
                app.settings.layout = layout;
                let id = 135;
                app.session = Session::new(vec![error_result_entry(id, input, message)]);
                app.session.select(Some(id));
                let fixes = crate::assist::quick_fixes_for_error(
                    input,
                    &app.browser.constants_catalog,
                    &session_var_names(&app.session.entries),
                );
                assert!(
                    fixes.is_empty(),
                    "{scheme_id} {layout:?} `{input}`: unexpected fixes {fixes:?}"
                );

                let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
                let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
                let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
                assert!(
                    all.contains(&"Copy Sage"),
                    "{scheme_id} {layout:?}: {all:?}"
                );
                assert!(
                    all.contains(&message),
                    "{scheme_id} {layout:?} `{input}`: error text missing; {all:?}"
                );
                assert!(
                    all.iter().all(|text| !text.starts_with("Replace ")
                        && !text.starts_with("Solve for ")
                        && *text != "Use == to solve"
                        && *text != "Add )"
                        && *text != "Add ]"
                        && *text != "Remove )"
                        && *text != "Remove ]"),
                    "{scheme_id} {layout:?} `{input}`: unexpected quick-fix button; {all:?}"
                );
                assert!(
                    !all.contains(&"Next steps"),
                    "{scheme_id} {layout:?} `{input}`: Next steps leaked; {all:?}"
                );
            }
        }
    }
}

#[test]
fn error_card_quick_fix_actions_wrap_and_remain_clickable_in_narrow_rail_and_desk() {
    let size = egui::vec2(360.0, 900.0);
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            let ctx = egui::Context::default();
            let mut app = app_with_assist_constants(&ctx);
            set_test_scheme(&ctx, &mut app, scheme_id);
            app.help_open = false;
            app.settings.layout = layout;
            let id = 136;
            app.session = Session::new(vec![error_result_entry(
                id,
                "5 m to s",
                "cannot convert length to time",
            )]);
            app.session.select(Some(id));
            let snapshot = app.session.clone();
            let fixes = crate::assist::quick_fixes_for_error(
                "5 m to s",
                &app.browser.constants_catalog,
                &session_var_names(&app.session.entries),
            );
            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            let context = format!("{scheme_id} {layout:?}");

            let mut action_rects = Vec::new();
            for label in ["Copy Sage"]
                .into_iter()
                .chain(fixes.iter().map(|fix| fix.label.as_str()))
            {
                let rect = inline_text_rect(&texts, label).unwrap_or_else(|| {
                    panic!(
                        "{context}: missing `{label}`; texts: {:?}",
                        texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
                    )
                });
                assert!(
                    rect.min.x >= screen.min.x - 1.0
                        && rect.min.y >= screen.min.y - 1.0
                        && rect.max.x <= screen.max.x + 1.0
                        && rect.max.y <= screen.max.y + 1.0,
                    "{context}: `{label}` at {rect:?} escaped narrow screen {screen:?}"
                );
                action_rects.push(rect);
            }
            let min_y = action_rects
                .iter()
                .map(|rect| rect.min.y)
                .fold(f32::INFINITY, f32::min);
            let max_y = action_rects
                .iter()
                .map(|rect| rect.min.y)
                .fold(f32::NEG_INFINITY, f32::max);
            assert!(
                max_y - min_y >= 8.0,
                "{context}: error quick-fix row should wrap in narrow layout; {action_rects:?}"
            );

            let target = fixes
                .iter()
                .find(|fix| fix.replacement == "km")
                .expect("km replacement");
            let pos = button_center(&texts, &target.label);
            for events in click_positions(egui::PointerButton::Primary, pos) {
                let _ = render_for_layout(&ctx, &mut app, layout, size, events);
            }
            assert_eq!(app.input, target.new_input, "{context}");
            assert_eq!(
                editor_char_cursor_state(&ctx),
                Some(expected_char_cursor(&target.new_input, target.cursor)),
                "{context}: cursor"
            );
            assert!(input_has_focus(&ctx), "{context}: editor focus lost");
            assert_eq!(app.session, snapshot, "{context}: session changed");
            assert_eq!(app.bridge.submitted_count(), 0, "{context}: submitted");
        }
    }
}

#[test]
fn rail_fixed_height_does_not_clip_wrapped_error_quick_fix_actions() {
    let ctx = egui::Context::default();
    let mut app = app_with_assist_constants(&ctx);
    app.help_open = false;
    app.settings.layout = LayoutMode::Rail;
    let id = 137;
    app.session = Session::new(vec![error_result_entry(
        id,
        "5 m to s",
        "cannot convert length to time",
    )]);
    app.session.select(Some(id));
    let fixes = crate::assist::quick_fixes_for_error(
        "5 m to s",
        &app.browser.constants_catalog,
        &session_var_names(&app.session.entries),
    );
    let size = egui::vec2(360.0, 520.0);
    let _ = render_rail(&ctx, &mut app, size, vec![]);
    let output = ctx.run_ui(raw_input(size, vec![]), |ui| {
        egui::CentralPanel::default().show(ui, |ui| app.rail_view(ui));
    });
    let mut texts = Vec::new();
    for clipped in &output.shapes {
        collect_clipped_texts(&clipped.shape, clipped.clip_rect, &mut texts);
    }
    output.drop_without_applying_deltas();
    for label in ["Copy Sage"]
        .into_iter()
        .chain(fixes.iter().map(|fix| fix.label.as_str()))
    {
        let matches: Vec<_> = texts.iter().filter(|(text, _, _)| text == label).collect();
        assert!(
            !matches.is_empty(),
            "missing `{label}`; texts: {:?}",
            texts.iter().map(|(text, _, _)| text).collect::<Vec<_>>()
        );
        for (text, rect, clip) in matches {
            assert!(
                rect.min.y >= clip.min.y - 0.5
                    && rect.max.y <= clip.max.y + 0.5
                    && rect.min.x >= clip.min.x - 0.5
                    && rect.max.x <= clip.max.x + 0.5,
                "`{text}` clipped: rect {rect:?} vs clip {clip:?}"
            );
        }
    }
}

#[test]
fn settings_backend_selection_cancel_save_persists_and_swaps_backend() {
    use crate::cas::fake::FakeConfig;
    use std::sync::{Arc, Mutex};

    let ctx = egui::Context::default();
    let dir = test_output_dir("settings-backend-swap");
    let config = dir.join("config");
    let mut app = LocalCasApp::test_app(&ctx);
    app.config_dir = config.clone();
    type SpawnRecord = (
        BackendId,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
    );
    let spawns: Arc<Mutex<Vec<SpawnRecord>>> = Arc::new(Mutex::new(Vec::new()));
    let spawns_clone = spawns.clone();
    app.backend_factory = Arc::new(
        move |id: BackendId, overrides: &std::collections::BTreeMap<String, String>| {
            spawns_clone.lock().unwrap().push((
                id,
                overrides.get("sage_python").cloned(),
                overrides.get("sympy_python").cloned(),
                overrides.get("maxima_path").cloned(),
                overrides.get("qalc_path").cloned(),
                overrides.get("gp_path").cloned(),
            ));
            BackendHandle::fake(FakeConfig::new(id)).0
        },
    );

    let size = egui::vec2(1000.0, 1000.0);
    let render = |app: &mut LocalCasApp, events: Vec<egui::Event>| {
        let output = ctx.run_ui(raw_input(size, events), |ui| {
            app.settings_dialog_ui(ui.ctx());
        });
        let texts = rendered_texts(&output);
        output.drop_without_applying_deltas();
        texts
    };

    app.open_settings(&ctx);
    let texts = open_backend_dropdown(&ctx, &mut app, size);
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    for needle in [
        "CAS backend",
        "SageMath (default) — ",
        "SymPy — ",
        "Maxima — ",
        "Qalculate! — ",
        "PARI/GP — ",
        "GNU Octave — ",
        "Julia — ",
        "Refresh",
        "SymPy Python interpreter",
        "Sage Python interpreter",
        "Maxima executable",
        "Qalculate! executable",
        "PARI/GP executable",
        "GNU Octave executable",
        "Julia executable",
        "Active: Starting…",
        "Auto-detected at startup",
        "Refresh re-probes",
        "overrides take precedence",
    ] {
        assert!(all.contains(needle), "settings missing {needle:?}: {all}");
    }

    // Selecting SymPy updates the draft and shows its capability summary.
    let _ = select_backend_option(&ctx, &mut app, size, "SymPy");
    assert_eq!(app.settings_backend, BackendId::SymPy);
    let texts = render(&mut app, vec![]);
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(all.contains("SymPy supports:"), "{all}");
    assert!(all.contains("Unavailable in SymPy:"), "{all}");
    assert!(all.contains("units and conversions"), "{all}");
    assert!(all.contains("SageMath in Settings"), "{all}");
    assert!(
        all.contains("Save switches the active backend to SymPy."),
        "{all}"
    );

    // Cancel restores drafts and leaves settings/backend untouched.
    let cancel_pos = button_center(&texts, "Cancel");
    for events in click_positions(egui::PointerButton::Primary, cancel_pos) {
        let _ = render(&mut app, events);
    }
    assert!(!app.settings_open);
    assert_eq!(app.settings.backend, BackendId::Sage);
    assert_eq!(app.settings_backend, BackendId::Sage);
    assert_eq!(app.active_backend, BackendId::Sage);
    assert_eq!(app.bridge.id(), BackendId::Sage);
    assert!(spawns.lock().unwrap().is_empty());

    // Save applies backend + SymPy interpreter draft, persists them, and spawns
    // the selected backend with its override.
    app.open_settings(&ctx);
    app.settings_backend = BackendId::SymPy;
    app.settings_overrides.insert(
        "sympy_python".to_string(),
        "/custom/sympy-python".to_string(),
    );
    app.status = BackendStatus::Error("full probe details".to_string());
    let _ = render(&mut app, vec![]);
    let texts = render(&mut app, vec![]);
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(all.contains("full probe details"), "{all}");
    assert!(all.contains("SageMath error — check Settings"), "{all}");
    let save_pos = button_center(&texts, "Save");
    for events in click_positions(egui::PointerButton::Primary, save_pos) {
        let _ = render(&mut app, events);
    }
    assert!(!app.settings_open);
    assert_eq!(app.settings.backend, BackendId::SymPy);
    assert_eq!(
        app.settings.sympy_python.as_deref(),
        Some("/custom/sympy-python")
    );
    assert_eq!(app.active_backend, BackendId::SymPy);
    assert_eq!(app.bridge.id(), BackendId::SymPy);
    assert_eq!(
        spawns.lock().unwrap().as_slice(),
        &[(
            BackendId::SymPy,
            None,
            Some("/custom/sympy-python".to_string()),
            None,
            None,
            None
        )]
    );
    let loaded = load_settings(&config);
    assert_eq!(loaded.backend, BackendId::SymPy);
    assert_eq!(loaded.sympy_python.as_deref(), Some("/custom/sympy-python"));

    app.poll_bridge_events();
    assert_eq!(
        app.status,
        BackendStatus::Ready {
            version: "1.14.0".to_string()
        }
    );
    let header = render_header(&ctx, &mut app, size, vec![]);
    assert!(
        header.iter().any(|(text, _)| text == "● SymPy 1.14.0"),
        "header: {:?}",
        header.iter().map(|(text, _)| text).collect::<Vec<_>>()
    );

    // Saving a changed active interpreter restarts the active backend.
    app.open_settings(&ctx);
    app.settings_overrides.insert(
        "sympy_python".to_string(),
        "/second/sympy-python".to_string(),
    );
    let _ = render(&mut app, vec![]);
    let texts = render(&mut app, vec![]);
    let save_pos = button_center(&texts, "Save");
    for events in click_positions(egui::PointerButton::Primary, save_pos) {
        let _ = render(&mut app, events);
    }
    assert_eq!(spawns.lock().unwrap().len(), 2);
    assert_eq!(
        spawns.lock().unwrap().last().cloned(),
        Some((
            BackendId::SymPy,
            None,
            Some("/second/sympy-python".to_string()),
            None,
            None,
            None
        ))
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn status_header_shows_active_backend_name_version_and_error_states() {
    let ctx = egui::Context::default();
    let size = egui::vec2(1100.0, 760.0);
    for (backend, status, expected) in [
        (
            BackendId::Sage,
            BackendStatus::Ready {
                version: "10.10".to_string(),
            },
            "● SageMath 10.10",
        ),
        (
            BackendId::SymPy,
            BackendStatus::Ready {
                version: "1.14.0".to_string(),
            },
            "● SymPy 1.14.0",
        ),
        (
            BackendId::Sage,
            BackendStatus::Error(
                "no Python interpreter able to import sage.all was found; tried: ...".to_string(),
            ),
            "SageMath not found — check Settings",
        ),
        (
            BackendId::SymPy,
            BackendStatus::Error("worker crashed".to_string()),
            "SymPy error — check Settings",
        ),
        (
            BackendId::Sage,
            BackendStatus::Error("full probe details".to_string()),
            "SageMath error — check Settings",
        ),
        (
            BackendId::Maxima,
            BackendStatus::Ready {
                version: "Maxima 5.50.0".to_string(),
            },
            "● Maxima 5.50.0",
        ),
        (
            BackendId::Maxima,
            BackendStatus::Error(
                "failed to find a Maxima interpreter: install Maxima or set the Maxima executable path in Settings".to_string(),
            ),
            "Maxima not found — check Settings",
        ),
        (
            BackendId::Qalculate,
            BackendStatus::Ready {
                version: "Qalculate! 5.13.1".to_string(),
            },
            "● Qalculate! 5.13.1",
        ),
        (
            BackendId::Qalculate,
            BackendStatus::Error(
                "failed to find a Qalculate! interpreter: install Qalculate! or set the Qalculate! executable path in Settings".to_string(),
            ),
            "Qalculate! not found — check Settings",
        ),
        (
            BackendId::Qalculate,
            BackendStatus::Error("worker crashed".to_string()),
            "Qalculate! error — check Settings",
        ),
        (
            BackendId::PariGp,
            BackendStatus::Ready {
                version: "PARI/GP 2.19.1".to_string(),
            },
            "● PARI/GP 2.19.1",
        ),
        (
            BackendId::PariGp,
            BackendStatus::Error(
                "failed to find a PARI/GP interpreter: install PARI/GP or set the PARI/GP executable path in Settings".to_string(),
            ),
            "PARI/GP not found — check Settings",
        ),
        (
            BackendId::PariGp,
            BackendStatus::Error("failed to start PARI/GP proxy worker: detail".to_string()),
            "PARI/GP error — check Settings",
        ),
        (
            BackendId::custom("octave").unwrap(),
            BackendStatus::Ready {
                version: "GNU Octave 11.3.0".to_string(),
            },
            "● GNU Octave 11.3.0",
        ),
        (
            BackendId::custom("octave").unwrap(),
            BackendStatus::Error(
                "failed to find a GNU Octave interpreter: GNU Octave not found — check Settings (GNU Octave executable); install GNU Octave or set an override path in Settings".to_string(),
            ),
            "GNU Octave not found — check Settings",
        ),
        (
            BackendId::custom("octave").unwrap(),
            BackendStatus::Error("failed to start GNU Octave proxy worker: detail".to_string()),
            "GNU Octave error — check Settings",
        ),
        (
            BackendId::custom("julia").unwrap(),
            BackendStatus::Ready {
                version: "Julia 1.12.3".to_string(),
            },
            "● Julia 1.12.3",
        ),
        (
            BackendId::custom("julia").unwrap(),
            BackendStatus::Error(
                "failed to find a Julia interpreter: Julia not found — check Settings (Julia executable); install Julia or set an override path in Settings".to_string(),
            ),
            "Julia not found — check Settings",
        ),
        (
            BackendId::custom("julia").unwrap(),
            BackendStatus::Error("failed to start Julia proxy worker: detail".to_string()),
            "Julia error — check Settings",
        ),
    ] {
        let mut app = LocalCasApp::test_app(&ctx);
        app.active_backend = backend;
        app.status = status;
        let texts = render_header(&ctx, &mut app, size, vec![]);
        assert!(
            texts.iter().any(|(text, _)| text == expected),
            "{backend:?}: missing {expected:?}; texts: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        );
    }
}

#[test]
fn history_provenance_badges_render_for_mixed_backends_in_all_surfaces() {
    use crate::cas::fake::FakeConfig;

    let size = egui::vec2(520.0, 3200.0);
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            let ctx = egui::Context::default();
            let mut app = LocalCasApp::test_app(&ctx);
            set_test_scheme(&ctx, &mut app, scheme_id);
            app.help_open = false;
            app.settings.layout = layout;
            let mut sage = terminal_entry(1);
            sage.input = "2 + 5".to_string();
            let mut sympy = terminal_entry(2);
            sympy.backend = BackendId::SymPy;
            sympy.input = "x^2".to_string();
            let mut maxima = terminal_entry(3);
            maxima.backend = BackendId::Maxima;
            maxima.input = "x^3".to_string();
            let mut qalculate = terminal_entry(4);
            qalculate.backend = BackendId::Qalculate;
            qalculate.input = "x^4".to_string();
            let mut octave = terminal_entry(5);
            octave.backend = BackendId::custom("octave").unwrap();
            octave.input = "sin(pi/6)".to_string();
            let mut julia = terminal_entry(6);
            julia.backend = BackendId::custom("julia").unwrap();
            julia.input = "1/3".to_string();
            app.session = Session::new(vec![sage, sympy, maxima, qalculate, octave, julia]);
            app.session.select(Some(4));
            // Switching the active backend must not erase per-entry badges.
            let handle = BackendHandle::fake(FakeConfig::sympy()).0;
            app.switch_backend(BackendId::SymPy, handle);

            let _ = chrome_texts(&ctx, &mut app, size);
            let texts = chrome_texts(&ctx, &mut app, size);
            let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
            assert!(
                all.contains(&"SageMath"),
                "{scheme_id} {layout:?}: missing SageMath badge; texts: {all:?}"
            );
            assert!(
                all.contains(&"SymPy"),
                "{scheme_id} {layout:?}: missing SymPy badge; texts: {all:?}"
            );
            assert!(
                all.contains(&"Maxima"),
                "{scheme_id} {layout:?}: missing Maxima badge; texts: {all:?}"
            );
            assert!(
                all.contains(&"Qalculate!"),
                "{scheme_id} {layout:?}: missing Qalculate! badge; texts: {all:?}"
            );
            assert!(
                all.contains(&"Copy Qalculate"),
                "{scheme_id} {layout:?}: missing Copy Qalculate label; texts: {all:?}"
            );
            assert!(
                all.contains(&"GNU Octave"),
                "{scheme_id} {layout:?}: missing GNU Octave badge; texts: {all:?}"
            );
            assert!(
                all.contains(&"Julia"),
                "{scheme_id} {layout:?}: missing Julia badge; texts: {all:?}"
            );
        }
    }
}

#[test]
fn switching_backend_preserves_history_cancels_pending_and_uses_new_lowering() {
    use crate::cas::fake::{FakeBehavior, FakeConfig};

    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let (old_handle, old_control) =
        BackendHandle::fake(FakeConfig::sage().with_behavior(FakeBehavior::manual_ok()));
    app.bridge = old_handle;
    app.bridge.submit(crate::cas::BackendRequest {
        id: 99,
        kind: crate::cas::EvalKind::Expression,
        code: "1".to_string(),
        name: None,
        plot_path: None,
        plot_style: None,
        plot_params: None,
    });

    let mut completed_sage = terminal_entry(1);
    completed_sage.backend = BackendId::Sage;
    completed_sage.input = "2 + 5".to_string();
    let mut pending_sage = pending_entry(2);
    pending_sage.backend = BackendId::Sage;
    let mut completed_sympy = terminal_entry(3);
    completed_sympy.backend = BackendId::SymPy;
    completed_sympy.input = "x^2".to_string();
    app.session = Session::new(vec![
        completed_sage.clone(),
        pending_sage.clone(),
        completed_sympy.clone(),
    ]);
    app.session.select(Some(2));
    app.replay_warning = Some("stale replay warning".to_string());
    app.browser
        .set_constants_outcome(Ok(constants_test_catalog()));
    assert!(app
        .browser
        .select_constant("scipy:speed_of_light_in_vacuum"));
    app.result_unit_picker = Some(crate::app::ResultUnitPickerState {
        entry_id: 1,
        source: "5 m".to_string(),
        dimension: crate::mathlang::units::UnitDimension::LENGTH,
        query: String::new(),
        selected: 0,
        anchor: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(20.0, 10.0)),
    });
    set_editor_input_at(&mut app, "int x dx", 8);
    let sage_compiled = app
        .compiled_input
        .as_ref()
        .expect("compiled")
        .1
        .as_ref()
        .expect("ok");
    assert_eq!(sage_compiled.sage_display, "integrate(x, x)");

    let (new_handle, _new_control) = BackendHandle::fake(FakeConfig::sympy());
    app.switch_backend(BackendId::SymPy, new_handle);
    assert_eq!(app.active_backend, BackendId::SymPy);
    assert_eq!(app.bridge.id(), BackendId::SymPy);
    assert_eq!(app.status, BackendStatus::Starting);
    assert_eq!(app.session.entries.len(), 3);
    assert_eq!(app.session.entries[0], completed_sage);
    assert_eq!(app.session.entries[1].backend, BackendId::Sage);
    assert_eq!(app.session.entries[1].outcome, Outcome::Cancelled);
    assert_eq!(app.session.entries[2], completed_sympy);
    assert_eq!(app.session.selected, Some(2));
    assert_eq!(app.replay_warning, None);
    assert_eq!(app.browser.constants_status, ConstantsLoadState::Loading);
    assert_eq!(app.browser.constants_catalog.scipy_entries().count(), 0);
    assert_eq!(app.browser.constants_catalog.sage_entries().count(), 12);
    assert!(app.browser.selected_constant_id.is_none());
    assert!(app.result_unit_picker.is_none());
    assert!(
        !old_control.complete_running(Err("late".to_string())),
        "old backend worker must be shut down on switch"
    );

    // The live preview is re-lowered for the new active backend.
    let sympy_compiled = app
        .compiled_input
        .as_ref()
        .expect("compiled")
        .1
        .as_ref()
        .expect("ok");
    assert_eq!(sympy_compiled.sage_display, "integrate(x, var('x'))");

    app.poll_bridge_events();
    assert_eq!(
        app.status,
        BackendStatus::Ready {
            version: "1.14.0".to_string()
        }
    );

    // New submissions use the active SymPy lowering and stamp provenance.
    app.submit_derived_input("int y dy".to_string());
    assert_eq!(app.session.entries.len(), 4);
    let submitted = app.session.entries.last().expect("submitted");
    assert_eq!(submitted.backend, BackendId::SymPy);
    assert_eq!(submitted.input, "int y dy");
    assert_eq!(submitted.sage_display, "integrate(y, var('y'))");
    assert_eq!(submitted.outcome, Outcome::Pending);
    assert_eq!(app.bridge.submitted_count(), 1);
    app.poll_bridge_events();
    assert!(matches!(
        app.session.entries.last().map(|entry| &entry.outcome),
        Some(Outcome::Value { .. })
    ));
}

#[test]
fn constants_catalog_reloads_and_falls_back_for_active_backend_after_switch() {
    use crate::cas::fake::{FakeConfig, FakeConstants};

    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.browser
        .set_constants_outcome(Ok(constants_test_catalog()));
    assert_eq!(app.browser.constants_status, ConstantsLoadState::Ready);
    assert_eq!(app.browser.constants_catalog.scipy_entries().count(), 1);
    assert!(app
        .browser
        .select_constant("scipy:speed_of_light_in_vacuum"));

    // Switching to a SymPy worker with its own catalog clears the old Sage
    // worker's SciPy entries and loads the new active catalog.
    let sympy_entry = crate::cas::ConstantEntry {
        name: "electron_mass".into(),
        title: "electron mass".into(),
        aliases: vec!["m_e".into()],
        scipy_key: "electron mass".into(),
        value: "9.1093837015e-31".into(),
        unit: "kg".into(),
        uncertainty: "0.0".into(),
        relative_uncertainty: "0.0".into(),
    };
    let sympy_ready = FakeConfig::sympy()
        .with_constants(FakeConstants::available("CODATA SymPy", vec![sympy_entry]));
    let handle = BackendHandle::fake(sympy_ready).0;
    app.switch_backend(BackendId::SymPy, handle);
    assert_eq!(app.browser.constants_status, ConstantsLoadState::Loading);
    assert_eq!(app.browser.constants_catalog.scipy_entries().count(), 0);
    assert!(app.browser.selected_constant_id.is_none());
    app.poll_bridge_events();
    assert_eq!(app.browser.constants_status, ConstantsLoadState::Ready);
    assert_eq!(app.browser.constants_catalog.scipy_entries().count(), 1);
    let ids: Vec<&str> = app
        .browser
        .constants_catalog
        .scipy_entries()
        .map(|constant| constant.id.as_str())
        .collect();
    assert_eq!(ids, vec!["scipy:electron_mass"]);
    assert!(app.browser.constants_catalog.codata.as_deref() == Some("CODATA SymPy"));

    // Offline fallback: unavailable SciPy keeps static constants and reports a
    // friendly unavailable state naming the active SymPy backend's Python.
    let fallback = FakeConfig::sympy().with_constants(FakeConstants::unavailable(
        "SciPy is not available in the configured SymPy Python; physical constants are unavailable.",
    ));
    let handle = BackendHandle::fake(fallback).0;
    app.switch_backend(BackendId::SymPy, handle);
    app.poll_bridge_events();
    assert_eq!(app.browser.constants_catalog.scipy_entries().count(), 0);
    assert_eq!(app.browser.constants_catalog.sage_entries().count(), 12);
    match &app.browser.constants_status {
        ConstantsLoadState::Unavailable(message) => {
            assert!(message.contains("SymPy Python"), "{message}");
            assert!(message.contains("SciPy"), "{message}");
        }
        other => panic!("expected unavailable constants state, got {other:?}"),
    }
}

#[test]
fn unsupported_sympy_features_report_friendly_input_diagnostics_without_worker_calls() {
    use crate::cas::fake::FakeConfig;

    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let handle = BackendHandle::fake(FakeConfig::sympy()).0;
    app.switch_backend(BackendId::SymPy, handle);
    app.help_open = false;
    app.settings.layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);

    for (input, feature) in [
        ("5 m", "units and conversions"),
        ("5 m to ft", "units and conversions"),
        ("plot x^2 0 2", "plots"),
        ("sage: 1 + 1", "raw backend code"),
        ("steps(int x^2 dx)", "advanced Sage-only helpers"),
    ] {
        set_editor_input_at(&mut app, input, input.len());
        app.diagnostic_submitted = false;
        let _ = render_for_layout(&ctx, &mut app, LayoutMode::Rail, size, vec![]);
        let _ = render_for_layout(&ctx, &mut app, LayoutMode::Rail, size, vec![]);
        let _ = render_for_layout(
            &ctx,
            &mut app,
            LayoutMode::Rail,
            size,
            vec![assist_key(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        assert_eq!(
            app.bridge.submitted_count(),
            0,
            "`{input}` must not call worker"
        );
        assert!(
            app.session.entries.is_empty(),
            "`{input}` must not create history"
        );
        assert_eq!(app.input, input, "`{input}` editor input must stay intact");
        assert!(
            app.diagnostic_submitted,
            "`{input}` must show submitted error tone"
        );
        let diagnostic = app
            .diagnostics
            .first()
            .unwrap_or_else(|| panic!("`{input}` missing diagnostics"));
        let message = &diagnostic.message;
        assert!(
            message.contains("unsupported by SymPy backend"),
            "`{input}`: {message}"
        );
        assert!(message.contains(feature), "`{input}`: {message}");
        assert!(message.contains("SageMath"), "`{input}`: {message}");
        assert!(message.contains("Settings"), "`{input}`: {message}");
        assert!(!message.contains("Traceback"), "`{input}`: {message}");
        assert!(!message.contains("eval("), "`{input}`: {message}");
    }
}

#[test]
fn sympy_capability_notes_in_next_steps_unit_picker_and_convert_picker() {
    use crate::cas::fake::FakeConfig;

    let size = egui::vec2(1100.0, 760.0);
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        let handle = BackendHandle::fake(FakeConfig::sympy()).0;
        app.switch_backend(BackendId::SymPy, handle);
        app.help_open = false;
        app.settings.layout = layout;
        app.session = Session::new(vec![next_steps_entry(110, "5 m")]);
        app.session.select(Some(110));
        warm_assist_input(&ctx, &mut app, layout, size);

        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            !all.contains(&"Convert to…"),
            "{layout:?}: Convert action must be omitted for SymPy; texts: {all:?}"
        );
        let note = texts
            .iter()
            .map(|(text, _)| text.as_str())
            .find(|text| text.contains("unsupported by SymPy backend"))
            .unwrap_or_else(|| panic!("{layout:?}: missing capability note; texts: {all:?}"));
        assert!(note.contains("units and conversions"), "{note}");
        assert!(note.contains("SageMath"), "{note}");
        assert!(note.contains("Settings"), "{note}");

        // Editor unit picker still opens with an explicit capability note.
        app.input.clear();
        app.assist_popup = None;
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("unit(")]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let popup = app
            .assist_popup
            .as_ref()
            .unwrap_or_else(|| panic!("{layout:?}: unit picker did not open"));
        assert_eq!(popup.mode, crate::assist::PopupMode::Units);
        assert!(
            popup.rows.is_empty(),
            "{layout:?}: units should be unavailable"
        );
        assert!(popup
            .note
            .as_deref()
            .is_some_and(|note| note.contains("SymPy") && note.contains("Settings")));
        assert!(
            texts
                .iter()
                .any(|(text, _)| text.contains("unsupported by SymPy backend")
                    && text.contains("units and conversions")),
            "{layout:?}: popup note missing; texts: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        );

        // The result-card Convert-to picker surface also names the limitation.
        app.assist_popup = None;
        app.result_unit_picker = Some(crate::app::ResultUnitPickerState {
            entry_id: 110,
            source: "5 m".to_string(),
            dimension: crate::mathlang::units::UnitDimension::LENGTH,
            query: String::new(),
            selected: 0,
            anchor: egui::Rect::from_min_size(egui::pos2(40.0, 60.0), egui::vec2(80.0, 24.0)),
        });
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            all.iter().any(|text| text.contains("Convert to")),
            "{layout:?}: picker header missing; texts: {all:?}"
        );
        assert!(
            all.iter()
                .any(|text| text.contains("unsupported by SymPy backend")
                    && text.contains("SageMath")
                    && text.contains("Settings")),
            "{layout:?}: Convert picker note missing; texts: {all:?}"
        );
        assert!(
            all.contains(&"No compatible units available in this backend."),
            "{layout:?}: Convert picker unavailable message missing; texts: {all:?}"
        );
        assert!(
            !all.iter().any(|text| text.starts_with("ft  —")),
            "{layout:?}: unsupported unit rows should not be listed; texts: {all:?}"
        );
    }
}

#[test]
fn help_panel_shows_active_backend_limitations_and_keeps_sage_help() {
    use crate::cas::fake::FakeConfig;

    let ctx = egui::Context::default();
    let size = egui::vec2(360.0, 12000.0);
    let mut sage_app = LocalCasApp::test_app(&ctx);
    let collapsed = render_help_rail(&ctx, &mut sage_app, size, vec![]);
    let collapsed_all: Vec<&str> = collapsed.iter().map(|(text, _)| text.as_str()).collect();
    assert!(
        collapsed_all.contains(&"Getting started · SageMath"),
        "concise Sage meta line missing: {collapsed_all:?}"
    );
    assert!(
        !collapsed_all
            .iter()
            .any(|text| text.contains("Active backend:")),
        "capability note must live inside Details: {collapsed_all:?}"
    );
    assert!(
        !collapsed_all.contains(&"Sage:"),
        "verbose Sage equivalent must live inside Details: {collapsed_all:?}"
    );
    let texts = expand_help_details_in_rail(&ctx, &mut sage_app, size);
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    let sage_notes: Vec<_> = all
        .iter()
        .filter(|text| {
            text.contains("Active backend: SageMath") && text.contains("all localcas features")
        })
        .collect();
    assert_eq!(
        sage_notes.len(),
        1,
        "Sage help note missing or duplicated: {all:?}"
    );
    assert!(all.contains(&"Sage:"), "Sage help content removed: {all:?}");

    let mut sympy_app = LocalCasApp::test_app(&ctx);
    let handle = BackendHandle::fake(FakeConfig::sympy()).0;
    sympy_app.switch_backend(BackendId::SymPy, handle);
    let collapsed = render_help_rail(&ctx, &mut sympy_app, size, vec![]);
    let collapsed_all: Vec<&str> = collapsed.iter().map(|(text, _)| text.as_str()).collect();
    assert!(
        collapsed_all.contains(&"Getting started · SymPy"),
        "concise SymPy meta line missing: {collapsed_all:?}"
    );
    assert!(
        !collapsed_all
            .iter()
            .any(|text| text.contains("Active backend: SymPy")),
        "capability note must live inside Details: {collapsed_all:?}"
    );
    let texts = expand_help_details_in_rail(&ctx, &mut sympy_app, size);
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    let notes: Vec<_> = all
        .iter()
        .filter(|text| text.contains("Active backend: SymPy"))
        .collect();
    assert_eq!(
        notes.len(),
        1,
        "SymPy help note missing or duplicated: {all:?}"
    );
    let note = notes[0];
    assert!(note.contains("units and conversions"), "{note}");
    assert!(note.contains("plots"), "{note}");
    assert!(note.contains("SageMath in Settings"), "{note}");
    assert!(
        all.contains(&"Sage:"),
        "Sage help content must remain: {all:?}"
    );
}

#[test]
fn help_details_state_persists_across_layouts_and_resets_on_entry_change() {
    let ctx = egui::Context::default();
    let size = egui::vec2(1280.0, 12000.0);
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = true;
    app.help_explicit_narrow = false;
    let initial = render_chrome_frame(&ctx, &mut app, size, vec![]);
    assert!(!app.help_details.expanded(), "first open starts collapsed");
    assert!(initial.iter().any(|(text, _)| text == "Quick Start"));
    assert!(
        !initial.iter().any(|(text, _)| text == "Syntax"),
        "first open must hide expanded Details content"
    );

    let expanded = expand_help_details_in_chrome(&ctx, &mut app, size);
    assert!(app.help_details.expanded());
    assert!(expanded.iter().any(|(text, _)| text == "Syntax"));
    assert!(expanded
        .iter()
        .any(|(text, _)| text.starts_with("Active backend:")));

    app.settings.layout = LayoutMode::Desk;
    let desk = render_chrome_frame(&ctx, &mut app, size, vec![]);
    assert!(
        app.help_details.expanded(),
        "expanded Details must survive a Rail-to-Desk layout switch"
    );
    assert!(
        desk.iter().any(|(text, _)| text == "Syntax"),
        "Desk help must keep expanded Details content visible"
    );
    app.settings.layout = LayoutMode::Rail;
    let _ = render_chrome_frame(&ctx, &mut app, size, vec![]);
    let rail = render_chrome_frame(&ctx, &mut app, size, vec![]);
    assert!(
        app.help_details.expanded(),
        "expanded Details must persist across frames for the same entry"
    );
    assert!(
        rail.iter().any(|(text, _)| text == "Syntax"),
        "Rail help must keep expanded Details content visible"
    );

    set_editor_input_at(&mut app, "int x^2 dx", 2);
    let _ = render_chrome_frame(&ctx, &mut app, size, vec![]);
    let changed = render_chrome_frame(&ctx, &mut app, size, vec![]);
    let entry = crate::help::entry("int").expect("int entry");
    assert_eq!(
        app.current_help_context(&ctx),
        HelpContext::new("int"),
        "contextual entry should change to the integral entry"
    );
    assert!(
        !app.help_details.expanded(),
        "changing contextual Help entry must reset Details collapsed"
    );
    assert!(changed.iter().any(|(text, _)| text == entry.title));
    assert!(
        !changed.iter().any(|(text, _)| text == "Syntax"),
        "changed contextual entry must hide verbose Details content"
    );
}

#[test]
fn help_details_resets_on_close_reopen_and_f1_opens_contextual_entry() {
    let ctx = egui::Context::default();
    let size = egui::vec2(1100.0, 2400.0);
    let mut app = LocalCasApp::test_app(&ctx);
    app.settings.layout = LayoutMode::Rail;
    app.help_open = true;
    app.help_explicit_narrow = false;
    set_editor_input_at(&mut app, "2 + 3", 5);

    let first_open = render_chrome_frame(&ctx, &mut app, size, vec![]);
    assert!(app.help_open);
    assert!(
        !app.help_details.expanded(),
        "first Help open starts collapsed"
    );
    assert!(first_open.iter().any(|(text, _)| text == "Quick Start"));
    assert!(!first_open.iter().any(|(text, _)| text == "Syntax"));

    let expanded = expand_help_details_in_chrome(&ctx, &mut app, size);
    assert!(app.help_details.expanded());
    assert!(expanded.iter().any(|(text, _)| text == "Syntax"));

    let texts = render_chrome_frame(&ctx, &mut app, size, vec![]);
    let help_pos = texts
        .iter()
        .find(|(text, _)| text == "Help")
        .expect("header Help button")
        .1
        .center();
    for events in click_positions(egui::PointerButton::Primary, help_pos) {
        let _ = render_chrome_frame(&ctx, &mut app, size, events);
    }
    assert!(!app.help_open, "header Help button must close Help");
    assert!(
        !app.help_details.expanded(),
        "closing Help must reset Details collapsed"
    );

    set_editor_input_at(&mut app, "int x^2 dx", 2);
    let _ = render_chrome_frame(&ctx, &mut app, size, vec![]);
    let reopened = render_chrome_with_shortcuts(
        &ctx,
        &mut app,
        size,
        vec![assist_key(egui::Key::F1, egui::Modifiers::NONE)],
    );
    let settled = render_chrome_frame(&ctx, &mut app, size, vec![]);
    assert!(app.help_open, "F1 must reopen Help");
    assert_eq!(
        app.current_help_context(&ctx),
        HelpContext::new("int"),
        "F1 must open the contextual Help entry for the editor input"
    );
    assert!(
        !app.help_details.expanded(),
        "reopening Help with F1 must reset Details collapsed"
    );
    for texts in [&reopened, &settled] {
        assert!(
            texts.iter().any(|(text, _)| text == "Integral"),
            "F1 must open the Integral entry; texts: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        );
        assert!(texts.iter().any(|(text, _)| text == "Calculus · SageMath"));
        assert!(
            !texts.iter().any(|(text, _)| text == "Syntax"),
            "reopened F1 Help must keep Details collapsed"
        );
    }
}

#[test]
fn help_details_resets_after_narrow_auto_hide_then_wide_or_f1_reopen() {
    let ctx = egui::Context::default();
    let wide = egui::vec2(1100.0, 2400.0);
    let narrow = egui::vec2(720.0, 1200.0);
    let mut app = LocalCasApp::test_app(&ctx);
    app.settings.layout = LayoutMode::Rail;
    app.help_open = true;
    app.help_explicit_narrow = false;
    let _ = render_chrome_frame(&ctx, &mut app, wide, vec![]);
    let _ = expand_help_details_in_chrome(&ctx, &mut app, wide);
    assert!(app.help_details.expanded());

    // Width below auto-collapse hides Help without changing help_open.
    let hidden = render_chrome_frame(&ctx, &mut app, narrow, vec![]);
    assert!(app.help_open);
    assert!(!app.help_explicit_narrow);
    assert!(!help_panel_visible(
        app.help_open,
        narrow.x,
        app.help_explicit_narrow
    ));
    assert!(
        !app.help_details.expanded(),
        "auto-hidden Help must reset Details collapsed"
    );
    assert!(!hidden.iter().any(|(text, _)| text == "Details"));

    // Returning to wide width must show Details collapsed, not restore old expansion.
    let reopened_wide = render_chrome_frame(&ctx, &mut app, wide, vec![]);
    assert!(!app.help_details.expanded());
    assert!(reopened_wide.iter().any(|(text, _)| text == "Details"));
    assert!(reopened_wide.iter().any(|(text, _)| text == "Quick Start"));
    assert!(!reopened_wide.iter().any(|(text, _)| text == "Syntax"));

    // Same for explicit narrow F1 reopen after auto-hide.
    let _ = expand_help_details_in_chrome(&ctx, &mut app, wide);
    assert!(app.help_details.expanded());
    let _ = render_chrome_frame(&ctx, &mut app, narrow, vec![]);
    assert!(!app.help_details.expanded());
    let _ = render_chrome_with_shortcuts(
        &ctx,
        &mut app,
        narrow,
        vec![assist_key(egui::Key::F1, egui::Modifiers::NONE)],
    );
    assert!(app.help_open);
    assert!(
        app.help_explicit_narrow,
        "F1 narrow reopen must be explicit"
    );
    assert!(help_panel_visible(
        app.help_open,
        narrow.x,
        app.help_explicit_narrow
    ));
    // The overlay drawer sizes on its first visible pass; its contents paint
    // on the following frame.
    let reopened_narrow = render_chrome_frame(&ctx, &mut app, narrow, vec![]);
    assert!(
        !app.help_details.expanded(),
        "narrow F1 reopen after auto-hide must keep Details collapsed"
    );
    assert!(reopened_narrow
        .iter()
        .any(|(text, _)| text == "Help drawer"));
    assert!(reopened_narrow.iter().any(|(text, _)| text == "Close Help"));
    assert!(reopened_narrow.iter().any(|(text, _)| text == "Details"));
    assert!(reopened_narrow
        .iter()
        .any(|(text, _)| text == "Quick Start"));
    assert!(!reopened_narrow.iter().any(|(text, _)| text == "Syntax"));
}

#[test]
fn help_panel_actions_load_examples_and_insert_templates_without_history_or_worker() {
    let size = egui::vec2(1280.0, 12000.0);
    let entry = crate::help::entry("quick_start").expect("quick_start entry");
    for (example_index, needs_details) in [(0usize, false), (1, false), (2, true)] {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        app.settings.layout = LayoutMode::Rail;
        app.help_open = true;
        app.help_explicit_narrow = false;
        set_editor_input_at(&mut app, "old draft", 9);
        let session_before = app.session.clone();
        let _ = render_chrome_frame(&ctx, &mut app, size, vec![]);
        let texts = if needs_details {
            expand_help_details_in_chrome(&ctx, &mut app, size)
        } else {
            render_chrome_frame(&ctx, &mut app, size, vec![])
        };
        let example = entry.examples[example_index].input;
        let pos = texts
            .iter()
            .find(|(text, _)| text == example)
            .map(|(_, rect)| rect.center())
            .unwrap_or_else(|| {
                panic!(
                    "missing Help example button {example:?} (needs_details={needs_details}); texts: {:?}",
                    texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
                )
            });
        for events in click_positions(egui::PointerButton::Primary, pos) {
            let _ = render_chrome_frame(&ctx, &mut app, size, events);
        }
        let _ = render_chrome_frame(&ctx, &mut app, size, vec![]);
        assert_eq!(app.input, example);
        assert_eq!(
            app.compiled_input.as_ref().map(|(text, _)| text.as_str()),
            Some(example),
            "example load must refresh the live preview"
        );
        assert_eq!(
            app.session, session_before,
            "example load must not change history or selection"
        );
        assert_eq!(
            app.bridge.submitted_count(),
            0,
            "example load must not submit or call a worker"
        );
        assert!(app.help_open);
        assert!(
            input_has_focus(&ctx),
            "example load must focus the editor without submitting"
        );
        assert_eq!(
            editor_char_cursor_state(&ctx),
            Some(expected_char_cursor(example, example.len())),
            "example load must put the cursor at the end"
        );
    }

    // Template button inside expanded Details inserts at the editor cursor.
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.settings.layout = LayoutMode::Rail;
    app.help_open = true;
    app.help_explicit_narrow = false;
    set_editor_input_at(&mut app, "x+", 2);
    let session_before = app.session.clone();
    let _ = render_chrome_frame(&ctx, &mut app, size, vec![]);
    let texts = expand_help_details_in_chrome(&ctx, &mut app, size);
    let template = &crate::help::templates()[0];
    let pos = texts
        .iter()
        .find(|(text, _)| text == template.label)
        .map(|(_, rect)| rect.center())
        .unwrap_or_else(|| {
            panic!(
                "missing Help template button {:?}; texts: {:?}",
                template.label,
                texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
            )
        });
    for events in click_positions(egui::PointerButton::Primary, pos) {
        let _ = render_chrome_frame(&ctx, &mut app, size, events);
    }
    let _ = render_chrome_frame(&ctx, &mut app, size, vec![]);
    assert_eq!(app.input, "x+int  dx");
    assert_eq!(
        app.compiled_input.as_ref().map(|(text, _)| text.as_str()),
        Some("x+int  dx"),
        "template insertion must refresh the live preview"
    );
    assert_eq!(
        editor_char_cursor_state(&ctx),
        Some(expected_char_cursor("x+int  dx", 6)),
        "template insertion must place the cursor between before/after text"
    );
    assert_eq!(
        app.session, session_before,
        "template insertion must not change history or selection"
    );
    assert_eq!(
        app.bridge.submitted_count(),
        0,
        "template insertion must not submit or call a worker"
    );
    assert!(
        input_has_focus(&ctx),
        "template insertion must focus the editor without submitting"
    );
}

#[test]
fn help_panel_browse_examples_and_formula_collection_actions_in_rail_and_desk() {
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        for (label, expected_tab) in [
            ("Browse examples", BrowserTab::Examples),
            ("Formula collection", BrowserTab::Formulas),
        ] {
            let ctx = egui::Context::default();
            let mut app = LocalCasApp::test_app(&ctx);
            app.settings.layout = layout;
            app.help_open = true;
            app.help_explicit_narrow = false;
            let size = egui::vec2(1280.0, 12000.0);
            let _ = render_chrome_frame(&ctx, &mut app, size, vec![]);
            let texts = expand_help_details_in_chrome(&ctx, &mut app, size);
            let pos = texts
                .iter()
                .find(|(text, _)| text == label)
                .map(|(_, rect)| rect.center())
                .unwrap_or_else(|| {
                    panic!(
                        "{layout:?} layout help panel missing {label:?}; texts: {:?}",
                        texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
                    )
                });
            for events in click_positions(egui::PointerButton::Primary, pos) {
                let _ = render_chrome_frame(&ctx, &mut app, size, events);
            }
            assert!(
                app.browser.open,
                "{layout:?} layout {label:?} must open the browser"
            );
            assert_eq!(
                app.browser.tab, expected_tab,
                "{layout:?} layout {label:?} must select the matching browser tab"
            );
            assert_eq!(app.bridge.submitted_count(), 0);
        }
    }
}

#[test]
fn help_panel_shortcuts_esc_f1_and_editor_focus_stay_unchanged() {
    let ctx = egui::Context::default();
    let size = egui::vec2(1100.0, 760.0);
    let mut app = LocalCasApp::test_app(&ctx);
    app.settings.layout = LayoutMode::Rail;
    app.help_open = true;
    app.help_explicit_narrow = false;
    set_editor_input_at(&mut app, "2 + 3", 5);
    let _ = render_chrome_frame(&ctx, &mut app, size, vec![]);
    let _ = render_chrome_frame(&ctx, &mut app, size, vec![]);
    assert!(input_has_focus(&ctx), "editor should start focused");

    let _ = expand_help_details_in_chrome(&ctx, &mut app, size);
    app.focus_input = true;
    let _ = render_chrome_frame(&ctx, &mut app, size, vec![]);
    let _ = render_chrome_frame(&ctx, &mut app, size, vec![]);
    assert!(input_has_focus(&ctx), "editor should be refocused");
    assert!(app.help_details.expanded());
    for _ in 0..3 {
        let _ = render_chrome_frame(&ctx, &mut app, size, vec![]);
        assert!(
            input_has_focus(&ctx),
            "rendering expanded Help must not steal editor focus"
        );
    }

    let _ = render_chrome_with_shortcuts(
        &ctx,
        &mut app,
        size,
        vec![assist_key(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert_eq!(
        app.input, "",
        "Esc must still clear the focused editor input"
    );
    assert!(app.help_open, "Esc must not close Help");
    assert!(
        app.help_details.expanded(),
        "Esc with the same contextual entry must preserve expanded Details"
    );

    let _ = render_chrome_with_shortcuts(
        &ctx,
        &mut app,
        size,
        vec![assist_key(egui::Key::F1, egui::Modifiers::NONE)],
    );
    assert!(!app.help_open, "F1 must still close Help");
    assert!(!app.help_details.expanded());
    assert!(
        input_has_focus(&ctx),
        "F1 must not steal focus from the editor"
    );

    let reopened = render_chrome_with_shortcuts(
        &ctx,
        &mut app,
        size,
        vec![assist_key(egui::Key::F1, egui::Modifiers::NONE)],
    );
    assert!(app.help_open, "F1 must still reopen Help");
    assert!(
        !app.help_details.expanded(),
        "F1 reopen must reset Details collapsed"
    );
    assert!(input_has_focus(&ctx));
    assert!(
        reopened.iter().any(|(text, _)| text == "Quick Start"),
        "reopened Help must show the contextual entry"
    );
    assert!(!reopened.iter().any(|(text, _)| text == "Syntax"));
}

#[test]
fn help_panel_narrow_layouts_and_schemes_keep_primary_content_readable_and_unclipped() {
    let size_cases = [
        ("360x520", egui::vec2(360.0, 520.0)),
        ("720x520", egui::vec2(720.0, 520.0)),
        ("1100x760", egui::vec2(1100.0, 760.0)),
    ];
    let entry = crate::help::entry("quick_start").expect("quick_start entry");
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            for (size_label, size) in size_cases {
                let ctx = egui::Context::default();
                let mut app = LocalCasApp::test_app(&ctx);
                set_test_scheme(&ctx, &mut app, scheme_id);
                app.settings.layout = layout;
                app.help_open = true;
                app.help_explicit_narrow = size.x < HELP_AUTO_COLLAPSE_WIDTH;
                let _ = render_chrome_frame(&ctx, &mut app, size, vec![]);
                let output = ctx.run_ui(raw_input(size, vec![]), |ui| {
                    let available_width = ui.ctx().content_rect().width();
                    app.chrome_ui(ui, available_width);
                });
                let mut clipped_texts = Vec::new();
                for clipped in &output.shapes {
                    collect_clipped_texts(&clipped.shape, clipped.clip_rect, &mut clipped_texts);
                }
                let mut detailed_texts = Vec::new();
                for clipped in &output.shapes {
                    collect_text_details(&clipped.shape, &mut detailed_texts);
                }
                output.drop_without_applying_deltas();
                let meta = compact_meta_line(entry.category, &app.active_display_name());
                // Narrow Help uses an overlay drawer in both layouts, so its
                // controls must fit horizontally even at 360 px.
                for label in [
                    entry.title,
                    meta.as_str(),
                    entry.summary,
                    "Guided tour",
                    entry.examples[0].input,
                    entry.examples[1].input,
                    "Details",
                ] {
                    let matches: Vec<_> = clipped_texts
                        .iter()
                        .filter(|(text, _, _)| text == label)
                        .collect();
                    assert!(
                        !matches.is_empty(),
                        "{scheme_id} {layout:?} {size_label}: missing Help text {label:?}; texts: {:?}",
                        clipped_texts
                            .iter()
                            .map(|(text, _, _)| text)
                            .collect::<Vec<_>>()
                    );
                    for (text, rect, clip) in matches {
                        let inside_y =
                            rect.min.y >= clip.min.y - 0.5 && rect.max.y <= clip.max.y + 0.5;
                        let inside_x =
                            rect.min.x >= clip.min.x - 0.5 && rect.max.x <= clip.max.x + 0.5;
                        assert!(
                            inside_y && inside_x,
                            "{scheme_id} {layout:?} {size_label}: `{text}` clipped: rect {rect:?} vs clip {clip:?}"
                        );
                    }
                }
                let summary = detailed_texts
                    .iter()
                    .find(|(text, _, _, _)| text == entry.summary)
                    .expect("rendered summary");
                assert!(
                    !summary.2,
                    "{scheme_id} {layout:?} {size_label}: summary must wrap, not elide"
                );
                assert!(
                    clipped_texts
                        .iter()
                        .all(|(text, _, _)| !text.contains("Active backend:")),
                    "{scheme_id} {layout:?} {size_label}: capability note must stay in Details"
                );
            }
        }
    }
}

#[test]
fn narrow_explicit_help_drawer_keeps_rail_desk_and_center_readable_and_toggleable() {
    let sizes = [
        ("720x520", egui::vec2(720.0, 520.0)),
        ("899x760", egui::vec2(899.0, 760.0)),
        ("900x760", egui::vec2(900.0, 760.0)),
        ("1100x760", egui::vec2(1100.0, 760.0)),
    ];
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            for (size_label, size) in sizes {
                let ctx = egui::Context::default();
                ctx.all_styles_mut(|style| style.animation_time = 0.0);
                let mut app = LocalCasApp::test_app(&ctx);
                set_test_scheme(&ctx, &mut app, scheme_id);
                app.settings.layout = layout;
                app.help_open = true;
                app.help_explicit_narrow = false;
                app.session = Session::new(vec![integral_value_entry(89, "int x^2 dx")]);
                app.session.select(Some(89));
                set_editor_input_at(&mut app, "int x^2 dx", "int x^2 dx".len());
                let narrow = size.x < HELP_AUTO_COLLAPSE_WIDTH;
                let context = format!("{scheme_id} {layout:?} {size_label}");

                let initial = render_chrome_frame(&ctx, &mut app, size, vec![]);
                if narrow {
                    assert!(app.help_open && !app.help_explicit_narrow);
                    assert!(
                        !initial.iter().any(|(text, _)| text == "Details"),
                        "{context}: narrow Help must auto-collapse before explicit open"
                    );
                    let _ = render_chrome_with_shortcuts(
                        &ctx,
                        &mut app,
                        size,
                        vec![assist_key(egui::Key::F1, egui::Modifiers::NONE)],
                    );
                    assert!(
                        app.help_open && app.help_explicit_narrow,
                        "{context}: F1 must explicitly open narrow Help"
                    );
                    // Overlay areas size on their first visible pass and paint on the next.
                    let opened = render_chrome_frame(&ctx, &mut app, size, vec![]);
                    assert!(
                        opened.iter().any(|(text, _)| text == "Help drawer"),
                        "{context}: narrow Help drawer affordance missing; texts: {:?}",
                        opened.iter().map(|(text, _)| text).collect::<Vec<_>>()
                    );
                    assert!(
                        opened.iter().any(|(text, _)| text == "Close Help"),
                        "{context}: narrow Help Close Help control missing"
                    );
                    let _ = render_chrome_frame(&ctx, &mut app, size, vec![]);
                } else {
                    assert!(
                        initial.iter().any(|(text, _)| text == "Details"),
                        "{context}: wide Help must stay docked and visible"
                    );
                    assert!(
                        !initial.iter().any(|(text, _)| text == "Help drawer")
                            && !initial.iter().any(|(text, _)| text == "Close Help"),
                        "{context}: wide Help must not render the narrow drawer"
                    );
                }

                let output = ctx.run_ui(raw_input(size, vec![]), |ui| {
                    let available_width = ui.ctx().content_rect().width();
                    app.chrome_ui(ui, available_width);
                });
                let mut clipped = Vec::new();
                for clipped_shape in &output.shapes {
                    collect_clipped_texts(
                        &clipped_shape.shape,
                        clipped_shape.clip_rect,
                        &mut clipped,
                    );
                }
                output.drop_without_applying_deltas();

                let mut required = vec![
                    "int x^2 dx",
                    "Copy Sage",
                    "Show steps",
                    "Details",
                    "Guided tour",
                ];
                if layout == LayoutMode::Desk {
                    required.push("Result");
                }
                if narrow {
                    required.extend(["Help drawer", "Close Help"]);
                }
                for label in required {
                    let matches: Vec<_> = clipped
                        .iter()
                        .filter(|(text, _, _)| text == label)
                        .collect();
                    assert!(
                        !matches.is_empty(),
                        "{context}: missing `{label}`; texts: {:?}",
                        clipped.iter().map(|(text, _, _)| text).collect::<Vec<_>>()
                    );
                    for (text, rect, clip) in matches {
                        let inside_x =
                            rect.min.x >= clip.min.x - 0.5 && rect.max.x <= clip.max.x + 0.5;
                        let inside_y =
                            rect.min.y >= clip.min.y - 0.5 && rect.max.y <= clip.max.y + 0.5;
                        assert!(
                            inside_x && inside_y,
                            "{context}: `{text}` clipped: rect {rect:?} vs clip {clip:?}"
                        );
                        assert!(
                            rect.min.x >= -0.5
                                && rect.max.x <= size.x + 0.5
                                && rect.min.y >= -0.5
                                && rect.max.y <= size.y + 0.5,
                            "{context}: `{text}` escaped window: rect {rect:?}"
                        );
                    }
                }

                if layout == LayoutMode::Desk {
                    let history = *app
                        .tour_targets
                        .get(&tour::TourTarget::DeskHistory)
                        .expect("Desk history target");
                    let input = *app
                        .tour_targets
                        .get(&tour::TourTarget::InputCard)
                        .expect("Desk input target");
                    let result = *app
                        .tour_targets
                        .get(&tour::TourTarget::DeskResult)
                        .expect("Desk result target");
                    let help = *app
                        .tour_targets
                        .get(&tour::TourTarget::HelpPanel)
                        .expect("Help panel target");
                    let center_left = history.max.x;
                    let center_right = if narrow { size.x } else { help.min.x };
                    let center_width = center_right - center_left;
                    assert!(
                        center_width >= DESK_CENTER_MIN_WIDTH - 1.0,
                        "{context}: Desk center width {center_width} < {DESK_CENTER_MIN_WIDTH}                          (history {history:?}, help {help:?})"
                    );
                    for (name, rect) in [("input", input), ("result", result)] {
                        assert!(
                            rect.min.x >= center_left - 1.0 && rect.max.x <= center_right + 1.0,
                            "{context}: Desk {name} {rect:?} escaped center                              [{center_left}, {center_right}]"
                        );
                    }
                }
                if narrow {
                    let help = *app
                        .tour_targets
                        .get(&tour::TourTarget::HelpPanel)
                        .expect("narrow Help panel target");
                    assert!(
                        help.min.x >= -0.5 && help.max.x <= size.x + 0.5,
                        "{context}: narrow Help drawer {help:?} escaped window width {}",
                        size.x
                    );
                }

                if narrow {
                    let frame = render_chrome_frame(&ctx, &mut app, size, vec![]);
                    let close_pos = button_center(&frame, "Close Help");
                    for events in click_positions(egui::PointerButton::Primary, close_pos) {
                        let _ = render_chrome_frame(&ctx, &mut app, size, events);
                    }
                    assert!(
                        !app.help_open && !app.help_explicit_narrow,
                        "{context}: Close Help must close the narrow drawer"
                    );
                    assert!(!help_panel_visible(
                        app.help_open,
                        size.x,
                        app.help_explicit_narrow
                    ));
                    let closed = render_chrome_frame(&ctx, &mut app, size, vec![]);
                    assert!(!closed.iter().any(|(text, _)| text == "Close Help"));
                    assert!(!closed.iter().any(|(text, _)| text == "Details"));

                    let help_pos = button_center(&frame, "Help");
                    for events in click_positions(egui::PointerButton::Primary, help_pos) {
                        let _ = render_chrome_frame(&ctx, &mut app, size, events);
                    }
                    assert!(
                        app.help_open && app.help_explicit_narrow,
                        "{context}: header Help must reopen the narrow drawer"
                    );
                    let reopened = render_chrome_frame(&ctx, &mut app, size, vec![]);
                    assert!(reopened.iter().any(|(text, _)| text == "Close Help"));
                    assert!(reopened.iter().any(|(text, _)| text == "Details"));

                    let _ = render_chrome_with_shortcuts(
                        &ctx,
                        &mut app,
                        size,
                        vec![assist_key(egui::Key::F1, egui::Modifiers::NONE)],
                    );
                    assert!(
                        !app.help_open,
                        "{context}: F1 must close the narrow Help drawer"
                    );
                } else {
                    let frame = render_chrome_frame(&ctx, &mut app, size, vec![]);
                    let help_pos = button_center(&frame, "Help");
                    for events in click_positions(egui::PointerButton::Primary, help_pos) {
                        let _ = render_chrome_frame(&ctx, &mut app, size, events);
                    }
                    assert!(!app.help_open, "{context}: Help button must close Help");
                    let closed = render_chrome_frame(&ctx, &mut app, size, vec![]);
                    assert!(!closed.iter().any(|(text, _)| text == "Details"));
                    for events in click_positions(egui::PointerButton::Primary, help_pos) {
                        let _ = render_chrome_frame(&ctx, &mut app, size, events);
                    }
                    assert!(app.help_open, "{context}: Help button must reopen Help");
                    let reopened = render_chrome_frame(&ctx, &mut app, size, vec![]);
                    assert!(reopened.iter().any(|(text, _)| text == "Details"));
                    assert!(!reopened.iter().any(|(text, _)| text == "Close Help"));
                }
            }
        }
    }
}

#[test]
fn desk_history_tooltip_uses_entry_backend_code_label() {
    let size = egui::vec2(1100.0, 760.0);
    for (backend, expected, leaked) in [
        (BackendId::Sage, "Sage: x**2", "SymPy code: x**2"),
        (BackendId::SymPy, "SymPy code: x**2", "Sage: x**2"),
        (
            BackendId::Maxima,
            "Maxima code: x**2",
            "Qalculate! code: x**2",
        ),
        (
            BackendId::Qalculate,
            "Qalculate! code: x**2",
            "Maxima code: x**2",
        ),
        (
            BackendId::PariGp,
            "PARI/GP code: x**2",
            "Qalculate! code: x**2",
        ),
        (
            BackendId::custom("octave").unwrap(),
            "Octave code: x**2",
            "Sage: x**2",
        ),
        (
            BackendId::custom("julia").unwrap(),
            "Julia code: x**2",
            "Sage: x**2",
        ),
    ] {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| {
            style.interaction.tooltip_delay = 0.0;
            style.interaction.show_tooltips_only_when_still = false;
        });
        let mut app = LocalCasApp::test_app(&ctx);
        app.help_open = false;
        app.settings.layout = LayoutMode::Desk;
        let mut entry = terminal_entry(201);
        entry.backend = backend;
        entry.input = "x^2".to_string();
        entry.sage_display = "x**2".to_string();
        app.session = Session::new(vec![entry]);
        app.session.select(Some(201));

        let _ = chrome_texts(&ctx, &mut app, size);
        let texts = chrome_texts(&ctx, &mut app, size);
        let pos = texts
            .iter()
            .filter(|(text, _)| text == "x^2")
            .min_by(|a, b| a.1.min.x.total_cmp(&b.1.min.x))
            .map(|(_, rect)| rect.center())
            .unwrap_or_else(|| {
                panic!(
                    "{backend:?}: missing history row text; texts: {:?}",
                    texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
                )
            });

        let mut hovered = Vec::new();
        for _ in 0..3 {
            let output = ctx.run_ui(
                raw_input(size, vec![egui::Event::PointerMoved(pos)]),
                |ui| {
                    let available_width = ui.ctx().content_rect().width();
                    app.chrome_ui(ui, available_width);
                },
            );
            hovered.extend(rendered_texts(&output).into_iter().map(|(text, _)| text));
            output.drop_without_applying_deltas();
        }
        assert!(
            hovered.iter().any(|text| text.contains(expected)),
            "{backend:?}: missing history tooltip `{expected}`; saw {hovered:?}"
        );
        assert!(
            hovered.iter().all(|text| !text.contains(leaked)),
            "{backend:?}: history tooltip leaked `{leaked}`; saw {hovered:?}"
        );
    }
}

#[test]
fn maxima_backend_selection_saves_path_persists_and_uses_maxima_lowering() {
    use crate::cas::fake::FakeConfig;
    use std::sync::{Arc, Mutex};

    let ctx = egui::Context::default();
    let dir = test_output_dir("settings-maxima-swap");
    let config = dir.join("config");
    let mut app = LocalCasApp::test_app(&ctx);
    app.config_dir = config.clone();
    type SpawnRecord = (
        BackendId,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
    );
    let spawns: Arc<Mutex<Vec<SpawnRecord>>> = Arc::new(Mutex::new(Vec::new()));
    let spawns_clone = spawns.clone();
    app.backend_factory = Arc::new(
        move |id: BackendId, overrides: &std::collections::BTreeMap<String, String>| {
            spawns_clone.lock().unwrap().push((
                id,
                overrides.get("sage_python").cloned(),
                overrides.get("sympy_python").cloned(),
                overrides.get("maxima_path").cloned(),
                overrides.get("qalc_path").cloned(),
                overrides.get("gp_path").cloned(),
            ));
            BackendHandle::fake(FakeConfig::new(id)).0
        },
    );

    let size = egui::vec2(1000.0, 1000.0);
    let render = |app: &mut LocalCasApp, events: Vec<egui::Event>| {
        let output = ctx.run_ui(raw_input(size, events), |ui| {
            app.settings_dialog_ui(ui.ctx());
        });
        let texts = rendered_texts(&output);
        output.drop_without_applying_deltas();
        texts
    };

    app.open_settings(&ctx);
    app.settings_backend = BackendId::Maxima;
    app.settings_overrides
        .insert("maxima_path".to_string(), "/custom/maxima".to_string());
    let _ = render(&mut app, vec![]);
    let texts = render(&mut app, vec![]);
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(all.contains("Maxima supports:"), "{all}");
    assert!(all.contains("Unavailable in Maxima:"), "{all}");
    assert!(all.contains("physical constants catalog"), "{all}");
    assert!(
        all.contains("Save switches the active backend to Maxima."),
        "{all}"
    );
    let save_pos = button_center(&texts, "Save");
    for events in click_positions(egui::PointerButton::Primary, save_pos) {
        let _ = render(&mut app, events);
    }
    assert_eq!(app.settings.backend, BackendId::Maxima);
    assert_eq!(app.settings.maxima_path.as_deref(), Some("/custom/maxima"));
    assert_eq!(app.active_backend, BackendId::Maxima);
    assert_eq!(app.bridge.id(), BackendId::Maxima);
    assert_eq!(
        spawns.lock().unwrap().as_slice(),
        &[(
            BackendId::Maxima,
            None,
            None,
            Some("/custom/maxima".to_string()),
            None,
            None
        )]
    );
    let loaded = load_settings(&config);
    assert_eq!(loaded.backend, BackendId::Maxima);
    assert_eq!(loaded.maxima_path.as_deref(), Some("/custom/maxima"));

    app.poll_bridge_events();
    assert_eq!(
        app.status,
        BackendStatus::Ready {
            version: "Maxima 5.50.0".to_string()
        }
    );
    let header = render_header(&ctx, &mut app, size, vec![]);
    assert!(
        header.iter().any(|(text, _)| text == "● Maxima 5.50.0"),
        "header: {:?}",
        header.iter().map(|(text, _)| text).collect::<Vec<_>>()
    );

    app.submit_derived_input("int x dx".to_string());
    let submitted = app.session.entries.last().expect("submitted");
    assert_eq!(submitted.backend, BackendId::Maxima);
    assert_eq!(submitted.sage_display, "block([x], integrate(x, x))");
    app.poll_bridge_events();
    assert!(matches!(
        app.session.entries.last().map(|entry| &entry.outcome),
        Some(Outcome::Value { .. })
    ));

    // Saving a changed Maxima executable restarts the active Maxima worker
    // and persists the new override; saving it unchanged does not respawn.
    app.open_settings(&ctx);
    app.settings_overrides
        .insert("maxima_path".to_string(), "  /second/maxima  ".to_string());
    let _ = render(&mut app, vec![]);
    let texts = render(&mut app, vec![]);
    let save_pos = button_center(&texts, "Save");
    for events in click_positions(egui::PointerButton::Primary, save_pos) {
        let _ = render(&mut app, events);
    }
    assert_eq!(app.active_backend, BackendId::Maxima);
    assert_eq!(spawns.lock().unwrap().len(), 2);
    assert_eq!(
        spawns.lock().unwrap().last().cloned(),
        Some((
            BackendId::Maxima,
            None,
            None,
            Some("/second/maxima".to_string()),
            None,
            None
        ))
    );
    assert_eq!(
        load_settings(&config).maxima_path.as_deref(),
        Some("/second/maxima")
    );

    app.open_settings(&ctx);
    let _ = render(&mut app, vec![]);
    let texts = render(&mut app, vec![]);
    let save_pos = button_center(&texts, "Save");
    for events in click_positions(egui::PointerButton::Primary, save_pos) {
        let _ = render(&mut app, events);
    }
    assert_eq!(
        spawns.lock().unwrap().len(),
        2,
        "saving an unchanged Maxima executable must not respawn"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn maxima_capability_notes_in_constants_units_pickers_next_steps_and_help() {
    use crate::cas::fake::FakeConfig;

    let size = egui::vec2(1100.0, 760.0);
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        let handle = BackendHandle::fake(FakeConfig::maxima()).0;
        app.switch_backend(BackendId::Maxima, handle);
        app.poll_bridge_events();
        app.help_open = false;
        app.settings.layout = layout;
        assert_eq!(
            app.status,
            BackendStatus::Ready {
                version: "Maxima 5.50.0".to_string()
            }
        );
        assert!(app.browser.constants_catalog.entries.is_empty());
        assert!(matches!(
            app.browser.constants_status,
            ConstantsLoadState::Unavailable(_)
        ));

        app.session = Session::new(vec![next_steps_entry(110, "5 m")]);
        app.session.select(Some(110));
        warm_assist_input(&ctx, &mut app, layout, size);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            !all.contains(&"Convert to…"),
            "{layout:?}: Convert action must be omitted for Maxima; texts: {all:?}"
        );
        let note = texts
            .iter()
            .map(|(text, _)| text.as_str())
            .find(|text| text.contains("unsupported by Maxima backend"))
            .unwrap_or_else(|| panic!("{layout:?}: missing capability note; texts: {all:?}"));
        assert!(note.contains("units and conversions"), "{note}");
        assert!(note.contains("SageMath"), "{note}");
        assert!(note.contains("Settings"), "{note}");

        // Editor unit picker opens empty with an explicit Maxima capability note.
        app.input.clear();
        app.assist_popup = None;
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("unit(")]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let popup = app
            .assist_popup
            .as_ref()
            .unwrap_or_else(|| panic!("{layout:?}: unit picker did not open"));
        assert_eq!(popup.mode, crate::assist::PopupMode::Units);
        assert!(popup.rows.is_empty());
        assert!(popup.note.as_deref().is_some_and(|note| {
            note.contains("Maxima") && note.contains("SageMath") && note.contains("Settings")
        }));
        assert!(
            texts
                .iter()
                .any(|(text, _)| text.contains("unsupported by Maxima backend")
                    && text.contains("units and conversions")),
            "{layout:?}: popup note missing; texts: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        );

        // Constants `#` picker stays empty and explains the limitation instead
        // of leaking stale Sage/SciPy rows.
        app.input.clear();
        app.assist_popup = None;
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("#")]);
        let popup = app
            .assist_popup
            .as_ref()
            .unwrap_or_else(|| panic!("{layout:?}: constants picker did not open"));
        assert_eq!(popup.mode, crate::assist::PopupMode::Constants);
        assert!(popup.rows.is_empty());
        let constants_note = popup.note.clone().unwrap_or_default();
        assert!(
            constants_note.contains("Maxima")
                && constants_note.contains("SageMath")
                && constants_note.contains("Settings"),
            "{layout:?}: constants note missing: {constants_note}"
        );
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        assert!(
            texts.iter().any(|(text, _)| text.contains(&constants_note)),
            "{layout:?}: constants note not rendered; texts: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        );

        // Inline `#c` help names the physical-constants limitation.
        app.assist_popup = None;
        set_editor_input_at(&mut app, "#c", 2);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            all.iter()
                .any(|text| text.contains("unsupported by Maxima backend")
                    && text.contains("physical constants")),
            "{layout:?}: inline constants note missing; texts: {all:?}"
        );
        assert!(
            !all.contains(&INLINE_C_LINE),
            "{layout:?}: stale Sage constant inline help leaked; texts: {all:?}"
        );

        // The result-card Convert-to picker surface also names Maxima's limit.
        app.input.clear();
        app.assist_popup = None;
        app.diagnostics.clear();
        app.result_unit_picker = Some(crate::app::ResultUnitPickerState {
            entry_id: 110,
            source: "5 m".to_string(),
            dimension: crate::mathlang::units::UnitDimension::LENGTH,
            query: String::new(),
            selected: 0,
            anchor: egui::Rect::from_min_size(egui::pos2(40.0, 60.0), egui::vec2(80.0, 24.0)),
        });
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            all.iter().any(|text| text.contains("Convert to")),
            "{layout:?}: picker header missing; texts: {all:?}"
        );
        assert!(
            all.iter()
                .any(|text| text.contains("unsupported by Maxima backend")
                    && text.contains("SageMath")
                    && text.contains("Settings")),
            "{layout:?}: Convert picker note missing; texts: {all:?}"
        );
        assert!(
            all.contains(&"No compatible units available in this backend."),
            "{layout:?}: Convert picker unavailable message missing; texts: {all:?}"
        );
        assert!(
            !all.iter().any(|text| text.starts_with("ft  —")),
            "{layout:?}: unsupported unit rows should not be listed; texts: {all:?}"
        );
    }

    // Help rail note names Maxima's unavailable families and keeps Sage help.
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let handle = BackendHandle::fake(FakeConfig::maxima()).0;
    app.switch_backend(BackendId::Maxima, handle);
    let size = egui::vec2(360.0, 12000.0);
    let texts = expand_help_details_in_rail(&ctx, &mut app, size);
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    let note = all
        .iter()
        .find(|text| text.contains("Active backend: Maxima"))
        .unwrap_or_else(|| panic!("Maxima help note missing: {all:?}"));
    assert!(note.contains("units and conversions"), "{note}");
    assert!(note.contains("plots"), "{note}");
    assert!(note.contains("physical constants"), "{note}");
    assert!(note.contains("SageMath in Settings"), "{note}");
    assert!(
        all.contains(&"Sage:"),
        "Sage help content must remain: {all:?}"
    );
}

#[test]
fn maxima_sage_switching_preserves_provenance_cancels_pending_and_renders_all_layouts() {
    use crate::cas::fake::{FakeBehavior, FakeConfig};

    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    app.settings.layout = LayoutMode::Rail;

    // Start on Sage and complete one Sage entry.
    app.submit_derived_input("2 + 5".to_string());
    app.poll_bridge_events();
    let sage_done = app.session.entries.last().expect("sage entry");
    assert_eq!(sage_done.backend, BackendId::Sage);
    assert_eq!(sage_done.sage_display, "2+5");
    assert!(matches!(sage_done.outcome, Outcome::Value { .. }));

    // Switch to Maxima with a fake manual worker; history survives and new
    // submissions are lowered for Maxima.
    let (maxima_handle, _maxima_control) =
        BackendHandle::fake(FakeConfig::maxima().with_behavior(FakeBehavior::manual_ok()));
    app.switch_backend(BackendId::Maxima, maxima_handle);
    app.poll_bridge_events();
    assert_eq!(
        app.status,
        BackendStatus::Ready {
            version: "Maxima 5.50.0".to_string()
        }
    );
    assert_eq!(app.session.entries.len(), 1);
    assert_eq!(app.session.entries[0].backend, BackendId::Sage);
    assert!(matches!(
        app.session.entries[0].outcome,
        Outcome::Value { .. }
    ));

    app.submit_derived_input("int y dy".to_string());
    let pending = app.session.entries.last().expect("pending Maxima entry");
    assert_eq!(pending.backend, BackendId::Maxima);
    assert_eq!(pending.sage_display, "block([y], integrate(y, y))");
    assert_eq!(pending.outcome, Outcome::Pending);
    assert_eq!(app.bridge.submitted_count(), 1);
    app.poll_bridge_events();
    let (pending_id, pending_display) = {
        let entry = app.session.entries.last().expect("pending Maxima entry");
        assert_eq!(entry.outcome, Outcome::Pending);
        (entry.id, entry.sage_display.clone())
    };
    assert_eq!(pending_display, "block([y], integrate(y, y))");

    // Cancelling the running pending entry routes through the fake worker's
    // cancellation/restart path and marks only that entry cancelled.
    app.bridge.cancel(pending_id);
    app.poll_bridge_events();
    let cancelled = app
        .session
        .entries
        .iter()
        .find(|entry| entry.id == pending_id)
        .expect("cancelled entry");
    assert_eq!(cancelled.backend, BackendId::Maxima);
    assert_eq!(cancelled.outcome, Outcome::Cancelled);
    assert_eq!(app.session.entries.len(), 2);
    assert!(matches!(
        app.session.entries[0].outcome,
        Outcome::Value { .. }
    ));

    // Switch back to Sage: both historical entries keep their producing
    // backend, and new submissions use Sage lowering again.
    let (sage_handle, _sage_control) = BackendHandle::fake(FakeConfig::sage());
    app.switch_backend(BackendId::Sage, sage_handle);
    app.poll_bridge_events();
    assert_eq!(app.active_backend, BackendId::Sage);
    assert_eq!(app.session.entries.len(), 2);
    assert_eq!(app.session.entries[0].backend, BackendId::Sage);
    assert_eq!(app.session.entries[1].backend, BackendId::Maxima);
    assert_eq!(app.session.entries[1].outcome, Outcome::Cancelled);

    app.submit_derived_input("x^2".to_string());
    let sage_pending = app.session.entries.last().expect("new Sage entry");
    assert_eq!(sage_pending.backend, BackendId::Sage);
    assert_eq!(sage_pending.sage_display, "x**2");
    app.poll_bridge_events();
    assert!(matches!(
        app.session.entries.last().map(|entry| &entry.outcome),
        Some(Outcome::Value { .. })
    ));
    app.session
        .select(app.session.entries.last().map(|entry| entry.id));

    // Rail/Desk across schemes and narrow/wide viewports render without panic
    // while history carries mixed Sage/Maxima provenance badges.
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            let ctx = egui::Context::default();
            set_test_scheme(&ctx, &mut app, scheme_id);
            app.settings.layout = layout;
            for (size, check_badges) in [
                (egui::vec2(1100.0, 900.0), true),
                (egui::vec2(720.0, 520.0), false),
            ] {
                let _ = chrome_texts(&ctx, &mut app, size);
                let texts = chrome_texts(&ctx, &mut app, size);
                if check_badges {
                    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
                    assert!(
                        all.contains(&"SageMath"),
                        "{scheme_id} {layout:?}: missing SageMath badge; texts: {all:?}"
                    );
                    assert!(
                        all.contains(&"Maxima"),
                        "{scheme_id} {layout:?}: missing Maxima badge; texts: {all:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn qalculate_backend_selection_saves_path_persists_and_uses_qalculate_lowering() {
    use crate::cas::fake::FakeConfig;
    use std::sync::{Arc, Mutex};

    let ctx = egui::Context::default();
    let dir = test_output_dir("settings-qalculate-swap");
    let config = dir.join("config");
    let mut app = LocalCasApp::test_app(&ctx);
    app.config_dir = config.clone();
    type SpawnRecord = (
        BackendId,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
    );
    let spawns: Arc<Mutex<Vec<SpawnRecord>>> = Arc::new(Mutex::new(Vec::new()));
    let spawns_clone = spawns.clone();
    app.backend_factory = Arc::new(
        move |id: BackendId, overrides: &std::collections::BTreeMap<String, String>| {
            spawns_clone.lock().unwrap().push((
                id,
                overrides.get("sage_python").cloned(),
                overrides.get("sympy_python").cloned(),
                overrides.get("maxima_path").cloned(),
                overrides.get("qalc_path").cloned(),
                overrides.get("gp_path").cloned(),
            ));
            BackendHandle::fake(FakeConfig::new(id)).0
        },
    );

    let size = egui::vec2(1000.0, 1000.0);
    let render = |app: &mut LocalCasApp, events: Vec<egui::Event>| {
        let output = ctx.run_ui(raw_input(size, events), |ui| {
            app.settings_dialog_ui(ui.ctx());
        });
        let texts = rendered_texts(&output);
        output.drop_without_applying_deltas();
        texts
    };

    app.open_settings(&ctx);
    let _ = render(&mut app, vec![]);
    let texts = render(&mut app, vec![]);
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(all.contains("Qalculate!"), "{all}");
    assert!(all.contains("Qalculate! executable"), "{all}");

    app.settings_backend = BackendId::Qalculate;
    app.settings_overrides
        .insert("qalc_path".to_string(), "  /custom/qalc  ".to_string());
    let _ = render(&mut app, vec![]);
    let texts = render(&mut app, vec![]);
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(all.contains("Qalculate! supports:"), "{all}");
    assert!(all.contains("Unavailable in Qalculate!:"), "{all}");
    assert!(all.contains("units and conversions"), "{all}");
    assert!(
        !all.contains("Unavailable in Qalculate!: units and conversions"),
        "{all}"
    );
    assert!(all.contains("physical constants catalog"), "{all}");
    assert!(
        all.contains("Save switches the active backend to Qalculate!."),
        "{all}"
    );
    let save_pos = button_center(&texts, "Save");
    for events in click_positions(egui::PointerButton::Primary, save_pos) {
        let _ = render(&mut app, events);
    }
    assert_eq!(app.settings.backend, BackendId::Qalculate);
    assert_eq!(app.settings.qalc_path.as_deref(), Some("/custom/qalc"));
    assert_eq!(app.active_backend, BackendId::Qalculate);
    assert_eq!(app.bridge.id(), BackendId::Qalculate);
    assert_eq!(
        spawns.lock().unwrap().as_slice(),
        &[(
            BackendId::Qalculate,
            None,
            None,
            None,
            Some("/custom/qalc".to_string()),
            None
        )]
    );
    let loaded = load_settings(&config);
    assert_eq!(loaded.backend, BackendId::Qalculate);
    assert_eq!(loaded.qalc_path.as_deref(), Some("/custom/qalc"));

    app.poll_bridge_events();
    assert_eq!(
        app.status,
        BackendStatus::Ready {
            version: "Qalculate! 5.13.1".to_string()
        }
    );
    let header = render_header(&ctx, &mut app, size, vec![]);
    assert!(
        header.iter().any(|(text, _)| text == "● Qalculate! 5.13.1"),
        "header: {:?}",
        header.iter().map(|(text, _)| text).collect::<Vec<_>>()
    );

    app.submit_derived_input("int x dx".to_string());
    let submitted = app.session.entries.last().expect("submitted");
    assert_eq!(submitted.backend, BackendId::Qalculate);
    assert_eq!(submitted.sage_display, "integrate(x)");
    app.poll_bridge_events();
    assert!(matches!(
        app.session.entries.last().map(|entry| &entry.outcome),
        Some(Outcome::Value { .. })
    ));

    // Saving a changed Qalculate executable restarts the active worker; saving
    // it unchanged does not respawn.
    app.open_settings(&ctx);
    app.settings_overrides
        .insert("qalc_path".to_string(), "  /second/qalc  ".to_string());
    let _ = render(&mut app, vec![]);
    let texts = render(&mut app, vec![]);
    let save_pos = button_center(&texts, "Save");
    for events in click_positions(egui::PointerButton::Primary, save_pos) {
        let _ = render(&mut app, events);
    }
    assert_eq!(spawns.lock().unwrap().len(), 2);
    assert_eq!(
        spawns.lock().unwrap().last().cloned(),
        Some((
            BackendId::Qalculate,
            None,
            None,
            None,
            Some("/second/qalc".to_string()),
            None
        ))
    );
    assert_eq!(
        load_settings(&config).qalc_path.as_deref(),
        Some("/second/qalc")
    );
    app.open_settings(&ctx);
    let _ = render(&mut app, vec![]);
    let texts = render(&mut app, vec![]);
    let save_pos = button_center(&texts, "Save");
    for events in click_positions(egui::PointerButton::Primary, save_pos) {
        let _ = render(&mut app, events);
    }
    assert_eq!(
        spawns.lock().unwrap().len(),
        2,
        "saving an unchanged Qalculate executable must not respawn"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn qalculate_capability_units_constants_pickers_next_steps_inline_help_and_quick_fixes() {
    use crate::cas::fake::FakeConfig;

    let size = egui::vec2(1100.0, 760.0);
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        app.help_open = false;
        app.settings.layout = layout;
        let handle = BackendHandle::fake(FakeConfig::qalculate()).0;
        app.switch_backend(BackendId::Qalculate, handle);
        app.poll_bridge_events();
        assert_eq!(
            app.status,
            BackendStatus::Ready {
                version: "Qalculate! 5.13.1".to_string()
            }
        );
        assert_eq!(
            app.browser
                .constants_catalog
                .qalculate_catalog_entries()
                .count(),
            24
        );
        assert_eq!(app.browser.constants_catalog.sage_entries().count(), 0);
        assert_eq!(app.browser.constants_catalog.scipy_entries().count(), 0);
        assert_eq!(app.browser.constants_status, ConstantsLoadState::Ready);

        // Scalar next steps keep Differentiate/Integrate/Solve = 0 and omit Plot.
        let mut scalar = next_steps_entry(110, "x^2 - 1");
        scalar.backend = BackendId::Qalculate;
        app.session = Session::new(vec![scalar]);
        app.session.select(Some(110));
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        for label in [
            "Next steps",
            "Differentiate",
            "Integrate",
            "Solve = 0",
            "Copy Qalculate",
        ] {
            assert!(
                all.contains(&label),
                "{layout:?}: missing `{label}`; texts: {all:?}"
            );
        }
        assert!(
            !all.contains(&"Plot"),
            "{layout:?}: Plot must be omitted for Qalculate!; texts: {all:?}"
        );

        // Matrix next steps are filtered out because matrices are disabled.
        let mut matrix = next_steps_entry(111, "[1,2;3,4]");
        matrix.backend = BackendId::Qalculate;
        app.session = Session::new(vec![matrix]);
        app.session.select(Some(111));
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            !all.contains(&"Next steps"),
            "{layout:?}: matrix next steps must be absent; texts: {all:?}"
        );
        for label in ["det", "inverse", "eigenvalues", "transpose"] {
            assert!(
                !all.contains(&label),
                "{layout:?}: unexpected matrix action {label}; texts: {all:?}"
            );
        }

        // Units capabilities keep next steps conversion and the Convert picker usable.
        let mut quantity = next_steps_entry(112, "5 m");
        quantity.backend = BackendId::Qalculate;
        app.session = Session::new(vec![quantity]);
        app.session.select(Some(112));
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            all.contains(&"Next steps") && all.contains(&"Convert to…"),
            "{layout:?}: missing conversion action; texts: {all:?}"
        );
        app.result_unit_picker = Some(crate::app::ResultUnitPickerState {
            entry_id: 112,
            source: "5 m".to_string(),
            dimension: crate::mathlang::units::UnitDimension::LENGTH,
            query: String::new(),
            selected: 0,
            anchor: egui::Rect::from_min_size(egui::pos2(40.0, 60.0), egui::vec2(80.0, 24.0)),
        });
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            all.contains(&"Convert to"),
            "{layout:?}: picker header missing"
        );
        assert!(
            all.iter().any(|text| text.starts_with("ft  —")),
            "{layout:?}: compatible unit rows missing; texts: {all:?}"
        );
        assert!(
            !all.iter()
                .any(|text| text.contains("unsupported by Qalculate! backend")),
            "{layout:?}: units should be supported; texts: {all:?}"
        );
        app.result_unit_picker = None;
        app.input.clear();
        app.assist_popup = None;
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        warm_assist_input(&ctx, &mut app, layout, size);

        // `unit(` picker opens with rows because units/conversions are supported.
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("unit(")]);
        let popup = app
            .assist_popup
            .as_ref()
            .unwrap_or_else(|| panic!("{layout:?}: unit picker did not open"));
        assert_eq!(popup.mode, crate::assist::PopupMode::Units);
        assert!(!popup.rows.is_empty());
        assert!(popup.rows.iter().any(|row| row.insert_text == "m"));
        assert!(
            !popup
                .note
                .as_deref()
                .is_some_and(|note| note.contains("unsupported by Qalculate! backend")),
            "{layout:?}: unexpected unit capability note: {:?}",
            popup.note
        );

        // `#` picker lists the built-in Qalculate! catalog and aliases, with no
        // stale Sage/SciPy rows.
        app.input.clear();
        app.assist_popup = None;
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("#")]);
        let popup = app
            .assist_popup
            .as_ref()
            .unwrap_or_else(|| panic!("{layout:?}: constants picker did not open"));
        assert_eq!(popup.mode, crate::assist::PopupMode::Constants);
        assert!(popup.rows.iter().any(|row| row.insert_text == "#c"));
        assert!(popup.rows.iter().any(|row| row.insert_text == "pi"));
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("spe")]);
        let popup = app.assist_popup.as_ref().expect("#spe filtered picker");
        assert_eq!(popup.query, "spe");
        assert!(popup.rows.iter().any(|row| row.insert_text == "#c"));
        assert!(popup
            .rows
            .iter()
            .any(|row| row.insert_text == "#speed_of_light"));
        let joined = texts
            .iter()
            .map(|(text, _)| text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            joined.contains("Qalculate! built-in catalog"),
            "{layout:?}: missing Qalculate catalog provenance; texts: {joined}"
        );
        assert!(!joined.contains("Sage · exact"), "{layout:?}: {joined}");
        assert!(!joined.contains("SciPy · CODATA"), "{layout:?}: {joined}");

        // Inline `#c` help uses the Qalculate! entry and units/description.
        app.assist_popup = None;
        set_editor_input_at(&mut app, "#c", 2);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            all.iter().any(|text| {
                text.contains("#c — Speed of light in vacuum, exact in SI")
                    && text.contains("299792458 m/s")
            }),
            "{layout:?}: missing Qalculate inline help; texts: {all:?}"
        );
        assert!(
            !all.contains(&INLINE_C_LINE),
            "{layout:?}: stale Sage/SciPy inline help leaked; texts: {all:?}"
        );

        // Unsupported lowering diagnostics stay friendly in the editor card.
        set_editor_input_at(&mut app, "factor(x^2 - 1)", "factor(x^2 - 1)".len());
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            all.iter()
                .any(|text| text.contains("unsupported by Qalculate! backend")
                    && text.contains("factor")
                    && text.contains("SageMath")
                    && text.contains("Settings")),
            "{layout:?}: missing friendly lowering diagnostic; texts: {all:?}"
        );

        // Quick fixes for constants and units work with the Qalculate! catalog.
        set_editor_input_at(&mut app, "#spe", 4);
        assert!(
            crate::assist::quick_fixes_for_diagnostics(
                "#spe",
                &app.diagnostics,
                &app.browser.constants_catalog,
            )
            .iter()
            .any(|fix| fix.label == "Replace with #c"),
            "{layout:?}: missing #c quick fix; diagnostics: {:?}",
            app.diagnostics
        );
        click_quick_fix(&ctx, &mut app, layout, size, "Replace with #c");
        assert_eq!(app.input, "#c", "{layout:?}");
        assert!(
            app.diagnostics.is_empty(),
            "{layout:?}: {:?}",
            app.diagnostics
        );

        set_editor_input_at(&mut app, "unit(fot)", "unit(fot)".len());
        click_quick_fix(&ctx, &mut app, layout, size, "Replace fot with ft");
        assert_eq!(app.input, "unit(ft)", "{layout:?}");
        assert!(
            app.diagnostics.is_empty(),
            "{layout:?}: {:?}",
            app.diagnostics
        );
        assert_eq!(app.bridge.submitted_count(), 0, "{layout:?}");
    }
}

#[test]
fn qalculate_sage_switching_preserves_provenance_resets_constants_and_renders_all_layouts() {
    use crate::cas::fake::{FakeBehavior, FakeConfig};

    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    app.settings.layout = LayoutMode::Rail;

    // Start on Sage and complete one Sage entry.
    app.submit_derived_input("2 + 5".to_string());
    app.poll_bridge_events();
    let sage_done = app.session.entries.last().expect("sage entry");
    assert_eq!(sage_done.backend, BackendId::Sage);
    assert_eq!(sage_done.sage_display, "2+5");
    assert!(matches!(sage_done.outcome, Outcome::Value { .. }));

    // Switch to Qalculate! with a fake worker; history survives, constants
    // reset to the built-in Qalculate! catalog with no Sage/SciPy rows, and
    // new submissions use Qalculate! lowering.
    let handle = BackendHandle::fake(FakeConfig::qalculate()).0;
    app.switch_backend(BackendId::Qalculate, handle);
    app.poll_bridge_events();
    assert_eq!(
        app.status,
        BackendStatus::Ready {
            version: "Qalculate! 5.13.1".to_string()
        }
    );
    assert_eq!(app.session.entries.len(), 1);
    assert_eq!(app.session.entries[0].backend, BackendId::Sage);
    assert_eq!(
        app.browser
            .constants_catalog
            .qalculate_catalog_entries()
            .count(),
        24
    );
    assert_eq!(app.browser.constants_catalog.sage_entries().count(), 0);
    assert_eq!(app.browser.constants_catalog.scipy_entries().count(), 0);
    assert_eq!(app.browser.constants_status, ConstantsLoadState::Ready);

    app.browser.reset_constants_for_restart();
    assert_eq!(app.browser.constants_status, ConstantsLoadState::Ready);
    assert_eq!(
        app.browser
            .constants_catalog
            .qalculate_catalog_entries()
            .count(),
        24
    );
    assert_eq!(app.browser.constants_catalog.sage_entries().count(), 0);
    app.browser
        .set_constants_bridge_error("Qalculate! worker failed".to_string());
    assert_eq!(
        app.browser
            .constants_catalog
            .qalculate_catalog_entries()
            .count(),
        24
    );
    assert_eq!(app.browser.constants_catalog.sage_entries().count(), 0);
    assert_eq!(app.browser.constants_catalog.scipy_entries().count(), 0);
    assert!(matches!(
        app.browser.constants_status,
        ConstantsLoadState::Error(_)
    ));
    app.browser.reset_constants_for_restart();
    assert_eq!(app.browser.constants_status, ConstantsLoadState::Ready);

    app.submit_derived_input("int y dy".to_string());
    let (qid, q_display) = {
        let pending = app.session.entries.last().expect("pending Qalculate entry");
        assert_eq!(pending.backend, BackendId::Qalculate);
        assert_eq!(pending.sage_display, "integrate(y)");
        (pending.id, pending.sage_display.clone())
    };
    assert_eq!(q_display, "integrate(y)");
    app.poll_bridge_events();
    let q_done = app
        .session
        .entries
        .iter()
        .find(|entry| entry.id == qid)
        .expect("completed Qalculate entry");
    assert_eq!(q_done.backend, BackendId::Qalculate);
    assert!(matches!(q_done.outcome, Outcome::Value { .. }));

    // Switch back to Sage: historical provenance is preserved and new
    // submissions use Sage lowering again.
    let (sage_handle, _sage_control) =
        BackendHandle::fake(FakeConfig::sage().with_behavior(FakeBehavior::manual_ok()));
    app.switch_backend(BackendId::Sage, sage_handle);
    app.poll_bridge_events();
    assert_eq!(app.active_backend, BackendId::Sage);
    assert_eq!(app.session.entries.len(), 2);
    assert_eq!(app.session.entries[0].backend, BackendId::Sage);
    assert_eq!(app.session.entries[1].backend, BackendId::Qalculate);
    app.submit_derived_input("x^2".to_string());
    let sage_pending = app.session.entries.last().expect("new Sage entry");
    assert_eq!(sage_pending.backend, BackendId::Sage);
    assert_eq!(sage_pending.sage_display, "x**2");
    app.bridge.cancel(sage_pending.id);
    app.poll_bridge_events();
    app.session.select(Some(qid));

    // Rail/Desk across schemes and narrow/wide viewports render without panic
    // while history carries mixed Sage/Qalculate! provenance.
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            let ctx = egui::Context::default();
            set_test_scheme(&ctx, &mut app, scheme_id);
            app.settings.layout = layout;
            for (size, check_badges) in [
                (egui::vec2(1100.0, 900.0), true),
                (egui::vec2(720.0, 520.0), false),
            ] {
                let _ = chrome_texts(&ctx, &mut app, size);
                let texts = chrome_texts(&ctx, &mut app, size);
                if check_badges {
                    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
                    assert!(
                        all.contains(&"SageMath"),
                        "{scheme_id} {layout:?}: missing SageMath badge; texts: {all:?}"
                    );
                    assert!(
                        all.contains(&"Qalculate!"),
                        "{scheme_id} {layout:?}: missing Qalculate! badge; texts: {all:?}"
                    );
                    assert!(
                        all.contains(&"Copy Qalculate"),
                        "{scheme_id} {layout:?}: missing Copy Qalculate; texts: {all:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn pari_gp_backend_selection_saves_path_persists_and_uses_pari_gp_lowering() {
    use crate::cas::fake::FakeConfig;
    use std::sync::{Arc, Mutex};

    let ctx = egui::Context::default();
    let dir = test_output_dir("settings-pari-gp-swap");
    let config = dir.join("config");
    let mut app = LocalCasApp::test_app(&ctx);
    app.config_dir = config.clone();
    type SpawnRecord = (
        BackendId,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
    );
    let spawns: Arc<Mutex<Vec<SpawnRecord>>> = Arc::new(Mutex::new(Vec::new()));
    let spawns_clone = spawns.clone();
    app.backend_factory = Arc::new(
        move |id: BackendId, overrides: &std::collections::BTreeMap<String, String>| {
            spawns_clone.lock().unwrap().push((
                id,
                overrides.get("sage_python").cloned(),
                overrides.get("sympy_python").cloned(),
                overrides.get("maxima_path").cloned(),
                overrides.get("qalc_path").cloned(),
                overrides.get("gp_path").cloned(),
            ));
            BackendHandle::fake(FakeConfig::new(id)).0
        },
    );

    let size = egui::vec2(1000.0, 1000.0);
    let render = |app: &mut LocalCasApp, events: Vec<egui::Event>| {
        let output = ctx.run_ui(raw_input(size, events), |ui| {
            app.settings_dialog_ui(ui.ctx());
        });
        let texts = rendered_texts(&output);
        output.drop_without_applying_deltas();
        texts
    };

    app.open_settings(&ctx);
    let _ = render(&mut app, vec![]);
    let texts = render(&mut app, vec![]);
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(all.contains("PARI/GP"), "{all}");
    assert!(all.contains("PARI/GP executable"), "{all}");

    app.settings_backend = BackendId::PariGp;
    app.settings_overrides
        .insert("gp_path".to_string(), "  /custom/gp  ".to_string());
    let _ = render(&mut app, vec![]);
    let texts = render(&mut app, vec![]);
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(all.contains("PARI/GP supports:"), "{all}");
    assert!(all.contains("Unavailable in PARI/GP:"), "{all}");
    assert!(all.contains("matrices"), "{all}");
    assert!(!all.contains("Unavailable in PARI/GP: matrices"), "{all}");
    assert!(all.contains("calculus"), "{all}");
    assert!(
        all.contains("Save switches the active backend to PARI/GP."),
        "{all}"
    );
    let save_pos = button_center(&texts, "Save");
    for events in click_positions(egui::PointerButton::Primary, save_pos) {
        let _ = render(&mut app, events);
    }
    assert_eq!(app.settings.backend, BackendId::PariGp);
    assert_eq!(app.settings.gp_path.as_deref(), Some("/custom/gp"));
    assert_eq!(app.active_backend, BackendId::PariGp);
    assert_eq!(app.bridge.id(), BackendId::PariGp);
    assert_eq!(
        spawns.lock().unwrap().as_slice(),
        &[(
            BackendId::PariGp,
            None,
            None,
            None,
            None,
            Some("/custom/gp".to_string())
        )]
    );
    let loaded = load_settings(&config);
    assert_eq!(loaded.backend, BackendId::PariGp);
    assert_eq!(loaded.gp_path.as_deref(), Some("/custom/gp"));

    app.poll_bridge_events();
    assert_eq!(
        app.status,
        BackendStatus::Ready {
            version: "PARI/GP 2.19.1".to_string()
        }
    );
    assert_eq!(
        app.browser.constants_status,
        ConstantsLoadState::Unavailable(
            crate::cas::pari_gp::constants_unavailable_message().to_string()
        )
    );
    assert!(app.browser.constants_catalog.entries.is_empty());
    let header = render_header(&ctx, &mut app, size, vec![]);
    assert!(
        header.iter().any(|(text, _)| text == "● PARI/GP 2.19.1"),
        "header: {:?}",
        header.iter().map(|(text, _)| text).collect::<Vec<_>>()
    );

    app.submit_derived_input("x^2 + 1".to_string());
    let submitted = app.session.entries.last().expect("submitted");
    assert_eq!(submitted.backend, BackendId::PariGp);
    assert_eq!(submitted.sage_display, "x^2+1");
    app.poll_bridge_events();
    assert!(matches!(
        app.session.entries.last().map(|entry| &entry.outcome),
        Some(Outcome::Value { .. })
    ));

    // Saving a changed PARI/GP executable restarts the active worker; saving
    // it unchanged does not respawn.
    app.open_settings(&ctx);
    app.settings_overrides
        .insert("gp_path".to_string(), "  /second/gp  ".to_string());
    let _ = render(&mut app, vec![]);
    let texts = render(&mut app, vec![]);
    let save_pos = button_center(&texts, "Save");
    for events in click_positions(egui::PointerButton::Primary, save_pos) {
        let _ = render(&mut app, events);
    }
    assert_eq!(spawns.lock().unwrap().len(), 2);
    assert_eq!(
        spawns.lock().unwrap().last().cloned(),
        Some((
            BackendId::PariGp,
            None,
            None,
            None,
            None,
            Some("/second/gp".to_string())
        ))
    );
    assert_eq!(
        load_settings(&config).gp_path.as_deref(),
        Some("/second/gp")
    );
    app.open_settings(&ctx);
    let _ = render(&mut app, vec![]);
    let texts = render(&mut app, vec![]);
    let save_pos = button_center(&texts, "Save");
    for events in click_positions(egui::PointerButton::Primary, save_pos) {
        let _ = render(&mut app, events);
    }
    assert_eq!(
        spawns.lock().unwrap().len(),
        2,
        "saving an unchanged PARI/GP executable must not respawn"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pari_gp_capability_pickers_next_steps_inline_help_and_quick_fixes() {
    use crate::cas::fake::FakeConfig;

    let size = egui::vec2(1100.0, 760.0);
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        app.help_open = false;
        app.settings.layout = layout;
        let handle = BackendHandle::fake(FakeConfig::pari_gp()).0;
        app.switch_backend(BackendId::PariGp, handle);
        app.poll_bridge_events();
        assert_eq!(
            app.status,
            BackendStatus::Ready {
                version: "PARI/GP 2.19.1".to_string()
            }
        );
        assert_eq!(
            app.browser.constants_status,
            ConstantsLoadState::Unavailable(
                crate::cas::pari_gp::constants_unavailable_message().to_string()
            )
        );
        assert!(app.browser.constants_catalog.entries.is_empty());
        assert_eq!(app.browser.constants_catalog.sage_entries().count(), 0);

        // Scalar next steps map to calculus/solve/plots, all unavailable for
        // PARI/GP, so the row is hidden and Convert is absent.
        let mut scalar = next_steps_entry(110, "x^2 - 1");
        scalar.backend = BackendId::PariGp;
        app.session = Session::new(vec![scalar]);
        app.session.select(Some(110));
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            !all.contains(&"Next steps"),
            "{layout:?}: scalar PARI/GP next steps must be hidden; texts: {all:?}"
        );
        for label in [
            "Plot",
            "Differentiate",
            "Integrate",
            "Solve = 0",
            "Convert to…",
        ] {
            assert!(
                !all.contains(&label),
                "{layout:?}: unexpected scalar action {label}; texts: {all:?}"
            );
        }

        // Square matrices offer det/inverse/eigenvalues/transpose; non-square
        // matrices offer transpose only.
        let mut matrix = next_steps_entry(111, "[1,2;3,4]");
        matrix.backend = BackendId::PariGp;
        app.session = Session::new(vec![matrix]);
        app.session.select(Some(111));
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        for label in [
            "Next steps",
            "det",
            "inverse",
            "eigenvalues",
            "transpose",
            "Copy PARI/GP",
        ] {
            assert!(
                all.contains(&label),
                "{layout:?}: missing `{label}`; texts: {all:?}"
            );
        }
        let mut rect = next_steps_entry(112, "[1;2;3]");
        rect.backend = BackendId::PariGp;
        app.session = Session::new(vec![rect]);
        app.session.select(Some(112));
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            all.contains(&"Next steps") && all.contains(&"transpose"),
            "{layout:?}: non-square matrix must offer transpose; texts: {all:?}"
        );
        for label in ["det", "inverse", "eigenvalues"] {
            assert!(
                !all.contains(&label),
                "{layout:?}: non-square matrix must not offer {label}; texts: {all:?}"
            );
        }

        // Units quantities keep no Convert action and explain the limitation.
        let mut quantity = next_steps_entry(113, "5 m");
        quantity.backend = BackendId::PariGp;
        app.session = Session::new(vec![quantity]);
        app.session.select(Some(113));
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            !all.contains(&"Convert to…") && !all.contains(&"Next steps"),
            "{layout:?}: PARI/GP units next steps must be gated; texts: {all:?}"
        );
        assert!(
            all.iter()
                .any(|text| text.contains("unsupported by PARI/GP backend")
                    && text.contains("units and conversions")
                    && text.contains("SageMath")
                    && text.contains("Settings")),
            "{layout:?}: missing units capability note; texts: {all:?}"
        );

        // Result-card Convert picker surface names the PARI/GP limitation and
        // lists no unit rows.
        app.result_unit_picker = Some(crate::app::ResultUnitPickerState {
            entry_id: 113,
            source: "5 m".to_string(),
            dimension: crate::mathlang::units::UnitDimension::LENGTH,
            query: String::new(),
            selected: 0,
            anchor: egui::Rect::from_min_size(egui::pos2(40.0, 60.0), egui::vec2(80.0, 24.0)),
        });
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            all.iter().any(|text| text.contains("Convert to")),
            "{layout:?}: picker header missing; texts: {all:?}"
        );
        assert!(
            all.iter()
                .any(|text| text.contains("unsupported by PARI/GP backend")
                    && text.contains("SageMath")
                    && text.contains("Settings")),
            "{layout:?}: Convert picker note missing; texts: {all:?}"
        );
        assert!(
            all.contains(&"No compatible units available in this backend."),
            "{layout:?}: Convert picker unavailable message missing; texts: {all:?}"
        );
        assert!(
            !all.iter().any(|text| text.starts_with("ft  —")),
            "{layout:?}: unsupported unit rows should not be listed; texts: {all:?}"
        );
        app.result_unit_picker = None;

        // Editor unit picker opens empty with an explicit PARI/GP capability
        // note.
        app.session = Session::new(Vec::new());
        app.input.clear();
        app.assist_popup = None;
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        warm_assist_input(&ctx, &mut app, layout, size);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("unit(")]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let popup = app
            .assist_popup
            .as_ref()
            .unwrap_or_else(|| panic!("{layout:?}: unit picker did not open"));
        assert_eq!(popup.mode, crate::assist::PopupMode::Units);
        assert!(popup.rows.is_empty());
        assert!(popup.note.as_deref().is_some_and(|note| {
            note.contains("PARI/GP") && note.contains("SageMath") && note.contains("Settings")
        }));
        assert!(
            texts
                .iter()
                .any(|(text, _)| text.contains("unsupported by PARI/GP backend")
                    && text.contains("units and conversions")),
            "{layout:?}: popup note missing; texts: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        );

        // Constants `#` picker stays empty with the unavailable note and no
        // stale Sage/SciPy rows.
        app.input.clear();
        app.assist_popup = None;
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("#")]);
        let popup = app
            .assist_popup
            .as_ref()
            .unwrap_or_else(|| panic!("{layout:?}: constants picker did not open"));
        assert_eq!(popup.mode, crate::assist::PopupMode::Constants);
        assert!(popup.rows.is_empty());
        let constants_note = popup.note.clone().unwrap_or_default();
        assert!(
            constants_note.contains("PARI/GP")
                && constants_note.contains("SageMath")
                && constants_note.contains("Settings"),
            "{layout:?}: constants note missing: {constants_note}"
        );
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let joined = texts
            .iter()
            .map(|(text, _)| text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            joined.contains(&constants_note),
            "{layout:?}: constants note not rendered; texts: {joined}"
        );
        assert!(!joined.contains("golden_ratio"), "{layout:?}: {joined}");
        assert!(!joined.contains("SciPy · CODATA"), "{layout:?}: {joined}");

        // Inline `#c` help names the physical-constants limitation and does not
        // leak stale Sage/SciPy constant text.
        app.assist_popup = None;
        set_editor_input_at(&mut app, "#c", 2);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            all.iter()
                .any(|text| text.contains("unsupported by PARI/GP backend")
                    && text.contains("physical constants")),
            "{layout:?}: inline constants note missing; texts: {all:?}"
        );
        assert!(
            !all.contains(&INLINE_C_LINE),
            "{layout:?}: stale Sage constant inline help leaked; texts: {all:?}"
        );

        // Constant/unit quick fixes are gated when those families are absent.
        set_editor_input_at(&mut app, "#spe", 4);
        assert!(
            crate::assist::quick_fixes_for_diagnostics(
                "#spe",
                &app.diagnostics,
                &app.browser.constants_catalog,
            )
            .iter()
            .all(|fix| fix.kind != crate::assist::QuickFixKind::UnknownConstant),
            "{layout:?}: constant quick fixes must be gated; diagnostics: {:?}",
            app.diagnostics
        );
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        assert!(
            !texts
                .iter()
                .any(|(text, _)| text.starts_with("Replace with #")),
            "{layout:?}: constant quick fix button leaked; texts: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        );
        set_editor_input_at(&mut app, "unit(fot)", "unit(fot)".len());
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        assert!(
            !texts.iter().any(|(text, _)| text == "Replace fot with ft"),
            "{layout:?}: unit quick fix button leaked; texts: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        );

        // Unsupported lowering inputs stay as friendly PARI/GP diagnostics in
        // the editor and never submit to the bridge or create history.
        for (input, feature) in [
            ("5 m", "units and conversions"),
            ("x^2 == 4", "solving equations"),
            ("plot x^2 0 2", "plots"),
            ("plot(sin(x), x=0..1)", "plots"),
        ] {
            app.session = Session::new(Vec::new());
            set_editor_input_at(&mut app, input, input.len());
            app.diagnostic_submitted = false;
            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let _ = render_for_layout(
                &ctx,
                &mut app,
                layout,
                size,
                vec![assist_key(egui::Key::Enter, egui::Modifiers::NONE)],
            );
            assert_eq!(
                app.bridge.submitted_count(),
                0,
                "{layout:?}: `{input}` must not call worker"
            );
            assert!(
                app.session.entries.is_empty(),
                "{layout:?}: `{input}` must not create history"
            );
            assert_eq!(app.input, input, "{layout:?}: editor input changed");
            assert!(
                app.diagnostic_submitted,
                "{layout:?}: `{input}` must show submitted error tone"
            );
            let message = app
                .diagnostics
                .first()
                .map(|diagnostic| diagnostic.message.clone())
                .unwrap_or_default();
            assert!(
                message.contains("unsupported by PARI/GP backend"),
                "{layout:?}: `{input}`: {message}"
            );
            assert!(
                message.contains(feature),
                "{layout:?}: `{input}`: {message}"
            );
            assert!(
                message.contains("SageMath"),
                "{layout:?}: `{input}`: {message}"
            );
            assert!(
                message.contains("Settings"),
                "{layout:?}: `{input}`: {message}"
            );
            assert!(
                !message.contains("Traceback"),
                "{layout:?}: `{input}`: {message}"
            );
        }
    }

    // Help rail note names PARI/GP unavailable families and keeps Sage help.
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let handle = BackendHandle::fake(FakeConfig::pari_gp()).0;
    app.switch_backend(BackendId::PariGp, handle);
    let size = egui::vec2(360.0, 12000.0);
    let texts = expand_help_details_in_rail(&ctx, &mut app, size);
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    let note = all
        .iter()
        .find(|text| text.contains("Active backend: PARI/GP"))
        .unwrap_or_else(|| panic!("PARI/GP help note missing: {all:?}"));
    assert!(note.contains("calculus"), "{note}");
    assert!(note.contains("solving equations"), "{note}");
    assert!(note.contains("units and conversions"), "{note}");
    assert!(note.contains("physical constants catalog"), "{note}");
    assert!(note.contains("plots"), "{note}");
    assert!(note.contains("raw backend code"), "{note}");
    assert!(note.contains("SageMath in Settings"), "{note}");
    assert!(!note.contains("matrices"), "{note}");
    assert!(
        all.contains(&"Sage:"),
        "Sage help content must remain: {all:?}"
    );
}

#[test]
fn pari_gp_sage_switching_preserves_provenance_live_preview_and_renders_all_layouts() {
    use crate::cas::fake::FakeConfig;

    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    app.settings.layout = LayoutMode::Rail;

    // Start on Sage and complete one Sage entry.
    app.submit_derived_input("2 + 5".to_string());
    app.poll_bridge_events();
    let sage_done = app.session.entries.last().expect("sage entry");
    assert_eq!(sage_done.backend, BackendId::Sage);
    assert_eq!(sage_done.sage_display, "2+5");
    assert!(matches!(sage_done.outcome, Outcome::Value { .. }));

    // Switch to PARI/GP with a fake worker; history survives, constants are
    // gated empty, and the live preview re-lowers for PARI/GP.
    let handle = BackendHandle::fake(FakeConfig::pari_gp()).0;
    app.switch_backend(BackendId::PariGp, handle);
    app.poll_bridge_events();
    assert_eq!(
        app.status,
        BackendStatus::Ready {
            version: "PARI/GP 2.19.1".to_string()
        }
    );
    assert_eq!(app.session.entries.len(), 1);
    assert_eq!(app.session.entries[0].backend, BackendId::Sage);
    assert_eq!(app.session.entries[0].sage_display, "2+5");
    assert!(app.browser.constants_catalog.entries.is_empty());
    assert_eq!(
        app.browser.constants_status,
        ConstantsLoadState::Unavailable(
            crate::cas::pari_gp::constants_unavailable_message().to_string()
        )
    );

    set_editor_input_at(&mut app, "x^2 + 1", "x^2 + 1".len());
    let (_, compiled) = app.compiled_input.as_ref().expect("PARI/GP live preview");
    let lowered = compiled.as_ref().expect("PARI/GP preview lowers");
    assert_eq!(lowered.sage_display, "x^2+1");

    // New submissions use PARI/GP lowering and stamp provenance.
    app.submit_derived_input("x^2 + 1".to_string());
    let submitted = app.session.entries.last().expect("PARI/GP submission");
    assert_eq!(submitted.backend, BackendId::PariGp);
    assert_eq!(submitted.input, "x^2 + 1");
    assert_eq!(submitted.sage_display, "x^2+1");
    assert_eq!(submitted.outcome, Outcome::Pending);
    app.poll_bridge_events();
    assert!(matches!(
        app.session.entries.last().map(|entry| &entry.outcome),
        Some(Outcome::Value { .. })
    ));
    assert_eq!(app.session.entries.len(), 2);
    assert_eq!(app.session.entries[0].backend, BackendId::Sage);
    assert_eq!(app.session.entries[1].backend, BackendId::PariGp);

    // Switch back to Sage: historical provenance survives, the live preview
    // re-lowers for Sage, and new entries are stamped Sage.
    let handle = BackendHandle::fake(FakeConfig::sage()).0;
    app.switch_backend(BackendId::Sage, handle);
    app.poll_bridge_events();
    set_editor_input_at(&mut app, "x^2 + 1", "x^2 + 1".len());
    let (_, compiled) = app.compiled_input.as_ref().expect("Sage live preview");
    let lowered = compiled.as_ref().expect("Sage preview lowers");
    assert_eq!(lowered.sage_display, "x**2+1");
    app.session.select(Some(app.session.entries[1].id));
    assert_eq!(app.session.entries.len(), 2);
    assert_eq!(app.session.entries[0].backend, BackendId::Sage);
    assert_eq!(app.session.entries[1].backend, BackendId::PariGp);
    assert!(matches!(
        app.session.entries[1].outcome,
        Outcome::Value { .. }
    ));

    // Rail/Desk across light/dark schemes and narrow/wide viewports render
    // without panic while history carries mixed Sage/PARI/GP provenance.
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            let ctx = egui::Context::default();
            set_test_scheme(&ctx, &mut app, scheme_id);
            app.settings.layout = layout;
            for (size, check_badges) in [
                (egui::vec2(1100.0, 900.0), true),
                (egui::vec2(720.0, 520.0), false),
            ] {
                let _ = chrome_texts(&ctx, &mut app, size);
                let texts = chrome_texts(&ctx, &mut app, size);
                if check_badges {
                    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
                    assert!(
                        all.contains(&"SageMath"),
                        "{scheme_id} {layout:?}: missing SageMath badge; texts: {all:?}"
                    );
                    assert!(
                        all.contains(&"PARI/GP"),
                        "{scheme_id} {layout:?}: missing PARI/GP badge; texts: {all:?}"
                    );
                    assert!(
                        all.contains(&"Copy PARI/GP"),
                        "{scheme_id} {layout:?}: missing Copy PARI/GP; texts: {all:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn octave_manifest_settings_discovery_override_persistence_and_status() {
    use crate::cas::fake::{FakeConfig, FakeConstants};
    use crate::cas::ManifestProbe;
    use std::collections::BTreeMap;
    use std::sync::{Arc, Mutex};

    let ctx = egui::Context::default();
    let dir = test_output_dir("octave-settings-discovery");
    let config = dir.join("config");
    let octave = BackendId::custom("octave").unwrap();
    let constants_message = "Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants.";
    let unavailable_message = "failed to find a GNU Octave interpreter at `/bad/octave-cli`: not executable; GNU Octave not found — check Settings (GNU Octave executable); install GNU Octave or set a valid override path in Settings";

    type CallLog = Arc<Mutex<Vec<(BackendId, Option<String>)>>>;
    let calls: CallLog = Arc::new(Mutex::new(Vec::new()));
    let calls_probe = calls.clone();
    let probe: DiscoveryProbe = Arc::new(move |id, override_exe| {
        calls_probe.lock().unwrap().push((id, override_exe.clone()));
        if id == octave {
            match override_exe.as_deref() {
                Some("/bad/octave-cli") => Err(unavailable_message.to_string()),
                Some(path) => Ok(ManifestProbe {
                    version: Some("GNU Octave 11.3.0".to_string()),
                    detail: Some(format!(
                        "Python 3 available: python3; GNU Octave target `{path}` (GNU Octave 11.3.0)"
                    )),
                }),
                None => Ok(ManifestProbe {
                    version: Some("GNU Octave 11.3.0".to_string()),
                    detail: Some(
                        "Python 3 available: python3; GNU Octave target `octave-cli` (GNU Octave 11.3.0)"
                            .to_string(),
                    ),
                }),
            }
        } else {
            let suffix = override_exe
                .as_deref()
                .map(|value| format!("@{value}"))
                .unwrap_or_else(|| "@auto".to_string());
            Ok(ManifestProbe {
                version: Some(format!("{} probe{suffix}", id.display_name())),
                detail: Some(format!("detail for {}", id.as_str())),
            })
        }
    });
    let mut app = LocalCasApp::test_app_with_probe(&ctx, probe);
    app.config_dir = config.clone();
    wait_for_app_discovery(&mut app);

    assert_eq!(app.registry.len(), 7);
    let order: Vec<String> = app
        .registry
        .manifests()
        .iter()
        .map(|manifest| manifest.backend.id.clone())
        .collect();
    assert_eq!(
        order,
        vec![
            "sage",
            "sympy",
            "maxima",
            "qalculate",
            "pari_gp",
            "octave",
            "julia"
        ]
    );
    assert_eq!(
        app.availability_for(octave, None),
        BackendAvailability::Available {
            version: Some("GNU Octave 11.3.0".to_string()),
            detail: Some(
                "Python 3 available: python3; GNU Octave target `octave-cli` (GNU Octave 11.3.0)"
                    .to_string()
            ),
        }
    );

    type SpawnRecord = (BackendId, BTreeMap<String, String>);
    let spawns: Arc<Mutex<Vec<SpawnRecord>>> = Arc::new(Mutex::new(Vec::new()));
    let spawns_clone = spawns.clone();
    app.backend_factory = Arc::new(move |id: BackendId, overrides: &BTreeMap<String, String>| {
        spawns_clone.lock().unwrap().push((id, overrides.clone()));
        let fake = if id == octave {
            FakeConfig::octave().with_constants(FakeConstants::unavailable(constants_message))
        } else {
            FakeConfig::new(id)
        };
        BackendHandle::fake(fake).0
    });

    let size = egui::vec2(1000.0, 1200.0);
    app.open_settings(&ctx);
    wait_for_app_discovery(&mut app);
    let texts = open_backend_dropdown(&ctx, &mut app, size);
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    assert!(
        all.contains(&"GNU Octave — GNU Octave 11.3.0"),
        "dropdown missing GNU Octave with version/status: {all:?}"
    );

    let texts = select_backend_option(&ctx, &mut app, size, "GNU Octave");
    assert_eq!(app.settings_backend, octave);
    assert_eq!(app.settings.backend, BackendId::Sage);
    assert_eq!(app.active_backend, BackendId::Sage);
    assert!(spawns.lock().unwrap().is_empty());
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    let joined = all.join("\n");
    assert!(all.contains(&"GNU Octave executable"), "{all:?}");
    assert!(
        joined.contains("GNU Octave supports:"),
        "capability summary missing: {joined}"
    );
    for needle in [
        "numeric evaluation",
        "matrices",
        "vectors",
        "complex numbers",
        "session assignments",
        "session replay after cancel or restart",
        "Unavailable in GNU Octave:",
        "symbolic evaluation",
        "calculus",
        "solving equations",
        "units and conversions",
        "physical constants catalog",
        "plots",
        "raw backend code",
        "SageMath in Settings",
        "Save switches the active backend to GNU Octave.",
    ] {
        assert!(
            joined.contains(needle),
            "GNU Octave settings missing {needle:?}: {joined}"
        );
    }

    // Selecting the backend only changed the draft; saving persists the
    // octave_path override and spawns the active backend with that override.
    app.settings_overrides
        .insert("octave_path".to_string(), "  /opt/octave-cli  ".to_string());
    let _ = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let texts = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let save_pos = button_center(&texts, "Save");
    for events in click_positions(egui::PointerButton::Primary, save_pos) {
        let _ = render_settings_dialog(&ctx, &mut app, size, events);
    }
    assert!(!app.settings_open);
    assert_eq!(app.settings.backend, octave);
    assert_eq!(app.active_backend, octave);
    assert_eq!(app.bridge.id(), octave);
    assert_eq!(
        app.settings.effective_override("octave_path").as_deref(),
        Some("/opt/octave-cli")
    );
    let recorded = spawns.lock().unwrap().clone();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].0, octave);
    assert_eq!(
        recorded[0].1.get("octave_path").map(String::as_str),
        Some("/opt/octave-cli")
    );
    let loaded = load_settings(&config);
    assert_eq!(loaded.backend, octave);
    assert_eq!(
        loaded.effective_override("octave_path").as_deref(),
        Some("/opt/octave-cli")
    );
    assert_eq!(
        loaded.override_accessor("octave_path").as_deref(),
        Some("/opt/octave-cli")
    );

    app.poll_bridge_events();
    assert_eq!(
        app.status,
        BackendStatus::Ready {
            version: "GNU Octave 11.3.0".to_string()
        }
    );
    assert_eq!(
        app.browser.constants_status,
        ConstantsLoadState::Unavailable(constants_message.to_string())
    );
    assert!(app.browser.constants_catalog.entries.is_empty());
    assert_eq!(app.browser.constants_catalog.sage_entries().count(), 0);
    let header = render_header(&ctx, &mut app, egui::vec2(1100.0, 760.0), vec![]);
    let header_texts: Vec<&str> = header.iter().map(|(text, _)| text.as_str()).collect();
    assert!(
        header_texts.contains(&"● GNU Octave 11.3.0"),
        "header: {header_texts:?}"
    );

    // A missing/error startup message also maps to the concise status pill.
    let missing = "failed to find a GNU Octave interpreter: GNU Octave not found — check Settings (GNU Octave executable); install GNU Octave or set an override path in Settings";
    let error_handle = BackendHandle::fake(FakeConfig::octave().with_startup_error(missing)).0;
    app.switch_backend(octave, error_handle);
    app.poll_bridge_events();
    assert!(matches!(app.status, BackendStatus::Error(_)));
    let header = render_header(&ctx, &mut app, egui::vec2(1100.0, 760.0), vec![]);
    let header_texts: Vec<&str> = header.iter().map(|(text, _)| text.as_str()).collect();
    assert!(
        header_texts.contains(&"GNU Octave not found — check Settings"),
        "header: {header_texts:?}"
    );

    // An unavailable override probes through DiscoveryManager and surfaces in
    // the dropdown and selected detail line.
    app.open_settings(&ctx);
    wait_for_app_discovery(&mut app);
    app.settings_overrides
        .insert("octave_path".to_string(), "/bad/octave-cli".to_string());
    app.refresh_discovery();
    wait_for_app_discovery(&mut app);
    assert!(calls.lock().unwrap().iter().any(|(id, override_exe)| {
        *id == octave && override_exe.as_deref() == Some("/bad/octave-cli")
    }));
    assert_eq!(
        app.availability_for(octave, Some("/bad/octave-cli")),
        BackendAvailability::Unavailable {
            message: unavailable_message.to_string()
        }
    );
    let _ = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let texts = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    assert!(
        all.contains(&"GNU Octave — Unavailable"),
        "unavailable override dropdown status missing: {all:?}"
    );
    let detail = format!("Unavailable — {unavailable_message}");
    assert!(
        all.contains(&detail.as_str()),
        "unavailable override detail missing: {all:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn octave_manifest_capability_diagnostics_pickers_quick_fixes_and_layouts() {
    use crate::cas::fake::{FakeConfig, FakeConstants};

    let constants_message = "Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants.";
    let octave = BackendId::custom("octave").unwrap();
    let size = egui::vec2(1100.0, 760.0);
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        app.help_open = false;
        app.settings.layout = layout;
        let handle = BackendHandle::fake(
            FakeConfig::octave().with_constants(FakeConstants::unavailable(constants_message)),
        )
        .0;
        app.switch_backend(octave, handle);
        app.poll_bridge_events();
        assert_eq!(
            app.status,
            BackendStatus::Ready {
                version: "GNU Octave 11.3.0".to_string()
            }
        );
        assert_eq!(
            app.browser.constants_status,
            ConstantsLoadState::Unavailable(constants_message.to_string())
        );
        assert!(!app.browser.constants_supported());
        assert!(app.browser.constants_catalog.entries.is_empty());
        assert_eq!(app.browser.constants_catalog.sage_entries().count(), 0);
        assert_eq!(app.browser.constants_catalog.scipy_entries().count(), 0);
        assert_eq!(
            app.browser
                .constants_catalog
                .qalculate_catalog_entries()
                .count(),
            0
        );
        assert_eq!(
            app.browser
                .constants_catalog
                .manifest_catalog_entries()
                .count(),
            0
        );

        // Scalar next steps map to calculus/solve/plots, all unavailable for
        // GNU Octave, so the row is hidden and Convert is absent.
        let mut scalar = next_steps_entry(110, "x^2 - 1");
        scalar.backend = octave;
        app.session = Session::new(vec![scalar]);
        app.session.select(Some(110));
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            !all.contains(&"Next steps"),
            "{layout:?}: scalar GNU Octave next steps must be hidden; texts: {all:?}"
        );
        for label in [
            "Plot",
            "Differentiate",
            "Integrate",
            "Solve = 0",
            "Convert to…",
        ] {
            assert!(
                !all.contains(&label),
                "{layout:?}: unexpected scalar action {label}; texts: {all:?}"
            );
        }
        assert!(
            all.contains(&"Copy Octave"),
            "{layout:?}: missing Copy Octave; texts: {all:?}"
        );

        // Matrices remain a supported family: square matrices offer matrix
        // actions and non-square matrices offer transpose only.
        let mut matrix = next_steps_entry(111, "[1,2;3,4]");
        matrix.backend = octave;
        app.session = Session::new(vec![matrix]);
        app.session.select(Some(111));
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        for label in [
            "Next steps",
            "det",
            "inverse",
            "eigenvalues",
            "transpose",
            "Copy Octave",
        ] {
            assert!(
                all.contains(&label),
                "{layout:?}: missing `{label}`; texts: {all:?}"
            );
        }
        let mut rectangle = next_steps_entry(112, "[1;2;3]");
        rectangle.backend = octave;
        app.session = Session::new(vec![rectangle]);
        app.session.select(Some(112));
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            all.contains(&"Next steps") && all.contains(&"transpose"),
            "{layout:?}: non-square matrix must offer transpose; texts: {all:?}"
        );
        for label in ["det", "inverse", "eigenvalues"] {
            assert!(
                !all.contains(&label),
                "{layout:?}: non-square matrix must not offer {label}; texts: {all:?}"
            );
        }

        // Units quantities keep no Convert action and explain the limitation.
        let mut quantity = next_steps_entry(113, "5 m");
        quantity.backend = octave;
        app.session = Session::new(vec![quantity]);
        app.session.select(Some(113));
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            !all.contains(&"Convert to…") && !all.contains(&"Next steps"),
            "{layout:?}: GNU Octave units next steps must be gated; texts: {all:?}"
        );
        assert!(
            all.iter()
                .any(|text| text.contains("unsupported by GNU Octave backend")
                    && text.contains("units and conversions")
                    && text.contains("SageMath")
                    && text.contains("Settings")),
            "{layout:?}: missing units capability note; texts: {all:?}"
        );

        // Result-card Convert picker surface names the GNU Octave limitation
        // and lists no unit rows.
        app.result_unit_picker = Some(crate::app::ResultUnitPickerState {
            entry_id: 113,
            source: "5 m".to_string(),
            dimension: crate::mathlang::units::UnitDimension::LENGTH,
            query: String::new(),
            selected: 0,
            anchor: egui::Rect::from_min_size(egui::pos2(40.0, 60.0), egui::vec2(80.0, 24.0)),
        });
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            all.iter().any(|text| text.contains("Convert to")),
            "{layout:?}: picker header missing; texts: {all:?}"
        );
        assert!(
            all.iter()
                .any(|text| text.contains("unsupported by GNU Octave backend")
                    && text.contains("SageMath")
                    && text.contains("Settings")),
            "{layout:?}: Convert picker note missing; texts: {all:?}"
        );
        assert!(
            all.contains(&"No compatible units available in this backend."),
            "{layout:?}: Convert picker unavailable message missing; texts: {all:?}"
        );
        assert!(
            !all.iter().any(|text| text.starts_with("ft  —")),
            "{layout:?}: unsupported unit rows should not be listed; texts: {all:?}"
        );
        app.result_unit_picker = None;

        // Editor unit picker opens empty with an explicit GNU Octave note.
        app.session = Session::new(Vec::new());
        app.input.clear();
        app.assist_popup = None;
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        warm_assist_input(&ctx, &mut app, layout, size);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("unit(")]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let popup = app
            .assist_popup
            .as_ref()
            .unwrap_or_else(|| panic!("{layout:?}: unit picker did not open"));
        assert_eq!(popup.mode, crate::assist::PopupMode::Units);
        assert!(popup.rows.is_empty());
        assert!(popup.note.as_deref().is_some_and(|note| {
            note.contains("GNU Octave") && note.contains("SageMath") && note.contains("Settings")
        }));
        assert!(
            texts.iter().any(
                |(text, _)| text.contains("unsupported by GNU Octave backend")
                    && text.contains("units and conversions")
            ),
            "{layout:?}: popup note missing; texts: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        );

        // Constants `#` picker stays empty with the unavailable note and no
        // stale Sage/SciPy rows.
        app.input.clear();
        app.assist_popup = None;
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("#")]);
        let popup = app
            .assist_popup
            .as_ref()
            .unwrap_or_else(|| panic!("{layout:?}: constants picker did not open"));
        assert_eq!(popup.mode, crate::assist::PopupMode::Constants);
        assert!(popup.rows.is_empty());
        let constants_note = popup.note.clone().unwrap_or_default();
        assert!(
            constants_note.contains("GNU Octave")
                && constants_note.contains("SageMath")
                && constants_note.contains("Settings"),
            "{layout:?}: constants note missing: {constants_note}"
        );
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let joined = texts
            .iter()
            .map(|(text, _)| text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            joined.contains(&constants_note),
            "{layout:?}: constants note not rendered; texts: {joined}"
        );
        assert!(!joined.contains("golden_ratio"), "{layout:?}: {joined}");
        assert!(!joined.contains("SciPy · CODATA"), "{layout:?}: {joined}");

        // Inline `#c` help names the physical-constants limitation and does not
        // leak stale Sage/SciPy constant text.
        app.assist_popup = None;
        set_editor_input_at(&mut app, "#c", 2);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            all.iter()
                .any(|text| text.contains("unsupported by GNU Octave backend")
                    && text.contains("physical constants")),
            "{layout:?}: inline constants note missing; texts: {all:?}"
        );
        assert!(
            !all.contains(&INLINE_C_LINE),
            "{layout:?}: stale Sage constant inline help leaked; texts: {all:?}"
        );

        // Constant/unit quick fixes are gated when those families are absent.
        set_editor_input_at(&mut app, "#spe", 4);
        assert!(
            crate::assist::quick_fixes_for_diagnostics_with_prefix(
                "#spe",
                &app.diagnostics,
                &app.browser.constants_catalog,
                "octave:",
            )
            .iter()
            .all(|fix| fix.kind != crate::assist::QuickFixKind::UnknownConstant),
            "{layout:?}: constant quick fixes must be gated; diagnostics: {:?}",
            app.diagnostics
        );
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        assert!(
            !texts
                .iter()
                .any(|(text, _)| text.starts_with("Replace with #")),
            "{layout:?}: constant quick fix button leaked; texts: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        );
        set_editor_input_at(&mut app, "unit(fot)", "unit(fot)".len());
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        assert!(
            !texts.iter().any(|(text, _)| text == "Replace fot with ft"),
            "{layout:?}: unit quick fix button leaked; texts: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        );

        // Unsupported lowering inputs stay as friendly GNU Octave diagnostics
        // in the editor and never submit to the bridge or create history.
        for (input, feature) in [
            ("phi = const", "symbolic evaluation"),
            ("int x dx", "calculus"),
            ("5 m", "units and conversions"),
            ("#c", "physical constants catalog"),
            ("plot x^2 0 2", "plots"),
            ("octave: 1 + 1", "raw backend code"),
        ] {
            app.session = Session::new(Vec::new());
            set_editor_input_at(&mut app, input, input.len());
            app.diagnostic_submitted = false;
            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let _ = render_for_layout(
                &ctx,
                &mut app,
                layout,
                size,
                vec![assist_key(egui::Key::Enter, egui::Modifiers::NONE)],
            );
            assert_eq!(
                app.bridge.submitted_count(),
                0,
                "{layout:?}: `{input}` must not call worker"
            );
            assert!(
                app.session.entries.is_empty(),
                "{layout:?}: `{input}` must not create history"
            );
            assert_eq!(app.input, input, "{layout:?}: editor input changed");
            assert!(
                app.diagnostic_submitted,
                "{layout:?}: `{input}` must show submitted error tone"
            );
            let message = app
                .diagnostics
                .first()
                .map(|diagnostic| diagnostic.message.clone())
                .unwrap_or_default();
            assert!(
                message.contains("unsupported by GNU Octave backend"),
                "{layout:?}: `{input}`: {message}"
            );
            assert!(
                message.contains(feature),
                "{layout:?}: `{input}`: {message}"
            );
            assert!(
                message.contains("SageMath"),
                "{layout:?}: `{input}`: {message}"
            );
            assert!(
                message.contains("Settings"),
                "{layout:?}: `{input}`: {message}"
            );
            assert!(
                !message.contains("Traceback"),
                "{layout:?}: `{input}`: {message}"
            );
        }
    }

    // Help rail note names GNU Octave unavailable families and keeps Sage help.
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let handle = BackendHandle::fake(
        FakeConfig::octave().with_constants(FakeConstants::unavailable(constants_message)),
    )
    .0;
    app.switch_backend(octave, handle);
    let size = egui::vec2(360.0, 12000.0);
    let texts = expand_help_details_in_rail(&ctx, &mut app, size);
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    let note = all
        .iter()
        .find(|text| text.contains("Active backend: GNU Octave"))
        .unwrap_or_else(|| panic!("GNU Octave help note missing: {all:?}"));
    for needle in [
        "calculus",
        "solving equations",
        "units and conversions",
        "physical constants catalog",
        "plots",
        "raw backend code",
        "SageMath in Settings",
    ] {
        assert!(note.contains(needle), "{note}");
    }
    assert!(!note.contains("matrices"), "{note}");
    assert!(!note.contains("vectors"), "{note}");
    assert!(!note.contains("complex numbers"), "{note}");
    assert!(
        all.contains(&"Sage:"),
        "Sage help content must remain: {all:?}"
    );
}

#[test]
fn octave_sage_switching_preserves_provenance_live_preview_and_renders_all_layouts() {
    use crate::cas::fake::{FakeConfig, FakeConstants};

    let constants_message = "Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants.";
    let octave = BackendId::custom("octave").unwrap();
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    app.settings.layout = LayoutMode::Rail;

    // Start on Sage and complete one Sage entry.
    app.submit_derived_input("2 + 5".to_string());
    app.poll_bridge_events();
    let sage_done = app.session.entries.last().expect("sage entry");
    assert_eq!(sage_done.backend, BackendId::Sage);
    assert_eq!(sage_done.sage_display, "2+5");
    assert!(matches!(sage_done.outcome, Outcome::Value { .. }));

    // Switch to GNU Octave with a fake worker; history survives, constants are
    // gated empty, and the live preview re-lowers for GNU Octave.
    let handle = BackendHandle::fake(
        FakeConfig::octave().with_constants(FakeConstants::unavailable(constants_message)),
    )
    .0;
    app.switch_backend(octave, handle);
    app.poll_bridge_events();
    assert_eq!(
        app.status,
        BackendStatus::Ready {
            version: "GNU Octave 11.3.0".to_string()
        }
    );
    assert_eq!(app.active_display_name(), "GNU Octave");
    assert_eq!(app.active_code_label(), "Octave");
    assert_eq!(app.active_raw_prefix(), "octave:");
    assert_eq!(app.session.entries.len(), 1);
    assert_eq!(app.session.entries[0].backend, BackendId::Sage);
    assert_eq!(app.session.entries[0].sage_display, "2+5");
    assert!(!app.browser.constants_supported());
    assert!(app.browser.constants_catalog.entries.is_empty());
    assert_eq!(
        app.browser.constants_status,
        ConstantsLoadState::Unavailable(constants_message.to_string())
    );

    set_editor_input_at(&mut app, "x^2 + 1", "x^2 + 1".len());
    let (_, compiled) = app
        .compiled_input
        .as_ref()
        .expect("GNU Octave live preview");
    let lowered = compiled.as_ref().expect("GNU Octave preview lowers");
    assert_eq!(lowered.input, "x^2 + 1");
    assert_eq!(lowered.sage_display, "x^2+1");
    assert_eq!(lowered.sage_code, "x^2+1");
    assert!(lowered.latex.is_some());

    // New submissions use GNU Octave lowering and stamp provenance.
    app.submit_derived_input("2 + 3*4".to_string());
    let submitted = app.session.entries.last().expect("GNU Octave submission");
    assert_eq!(submitted.backend, octave);
    assert_eq!(submitted.input, "2 + 3*4");
    assert_eq!(submitted.sage_display, "2+3*4");
    assert_eq!(submitted.outcome, Outcome::Pending);
    app.poll_bridge_events();
    match &app
        .session
        .entries
        .last()
        .expect("completed octave entry")
        .outcome
    {
        Outcome::Value { text, .. } => assert_eq!(text, "2+3*4"),
        other => panic!("unexpected GNU Octave outcome: {other:?}"),
    }
    assert_eq!(app.session.entries.len(), 2);
    assert_eq!(app.session.entries[0].backend, BackendId::Sage);
    assert_eq!(app.session.entries[1].backend, octave);

    // Switch back to Sage: historical provenance survives, the live preview
    // re-lowers for Sage, and new entries are stamped Sage.
    let handle = BackendHandle::fake(FakeConfig::sage()).0;
    app.switch_backend(BackendId::Sage, handle);
    app.poll_bridge_events();
    set_editor_input_at(&mut app, "x^2 + 1", "x^2 + 1".len());
    let (_, compiled) = app.compiled_input.as_ref().expect("Sage live preview");
    let lowered = compiled.as_ref().expect("Sage preview lowers");
    assert_eq!(lowered.sage_display, "x**2+1");
    app.session.select(Some(app.session.entries[1].id));
    assert_eq!(app.session.entries.len(), 2);
    assert_eq!(app.session.entries[0].backend, BackendId::Sage);
    assert_eq!(app.session.entries[1].backend, octave);
    assert!(matches!(
        app.session.entries[1].outcome,
        Outcome::Value { .. }
    ));

    // Rail/Desk across light/dark schemes and narrow/wide viewports render
    // without panic while history carries mixed Sage/GNU Octave provenance.
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            let ctx = egui::Context::default();
            set_test_scheme(&ctx, &mut app, scheme_id);
            app.settings.layout = layout;
            for (size, check_badges) in [
                (egui::vec2(1100.0, 900.0), true),
                (egui::vec2(720.0, 520.0), false),
            ] {
                let _ = chrome_texts(&ctx, &mut app, size);
                let texts = chrome_texts(&ctx, &mut app, size);
                if check_badges {
                    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
                    assert!(
                        all.contains(&"SageMath"),
                        "{scheme_id} {layout:?}: missing SageMath badge; texts: {all:?}"
                    );
                    assert!(
                        all.contains(&"GNU Octave"),
                        "{scheme_id} {layout:?}: missing GNU Octave badge; texts: {all:?}"
                    );
                    assert!(
                        all.contains(&"Copy Octave"),
                        "{scheme_id} {layout:?}: missing Copy Octave; texts: {all:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn octave_preview_raw_badge_uses_manifest_code_label() {
    use crate::mathlang::{CalculationKind, CompiledCalculation};

    let ctx = egui::Context::default();
    let style = crate::app::scheme::math_style(&crate::app::scheme::default_scheme(), 1.0);
    let mut renderer = crate::render::MathRenderer::new(&ctx);
    let compiled = CompiledCalculation {
        input: "octave: 1 + 1".to_string(),
        latex: None,
        sage_display: "1 + 1".to_string(),
        sage_code: "1 + 1".to_string(),
        kind: CalculationKind::RawSage,
    };
    let output = ctx.run_ui(raw_input(egui::vec2(600.0, 200.0), vec![]), |ui| {
        super::preview::show_input_preview_with_label(
            ui,
            &mut renderer,
            Some(&Ok(compiled.clone())),
            &style,
            "Octave",
        );
    });
    let texts: Vec<String> = rendered_texts(&output)
        .into_iter()
        .map(|(text, _)| text)
        .collect();
    output.drop_without_applying_deltas();
    assert!(texts.iter().any(|text| text == "Octave"), "{texts:?}");
    assert!(texts.iter().all(|text| text != "Sage"), "{texts:?}");
    let output = ctx.run_ui(raw_input(egui::vec2(600.0, 200.0), vec![]), |ui| {
        super::preview::show_large_input_preview_with_label(
            ui,
            &mut renderer,
            Some(&Ok(compiled.clone())),
            &style,
            "Octave",
        );
    });
    let texts: Vec<String> = rendered_texts(&output)
        .into_iter()
        .map(|(text, _)| text)
        .collect();
    output.drop_without_applying_deltas();
    assert!(texts.iter().any(|text| text == "Octave"), "{texts:?}");
    assert!(texts.iter().all(|text| text != "Sage"), "{texts:?}");
}

#[test]
fn julia_manifest_settings_discovery_override_persistence_and_status() {
    use crate::cas::fake::{FakeConfig, FakeConstants};
    use crate::cas::ManifestProbe;
    use std::collections::BTreeMap;
    use std::sync::{Arc, Mutex};

    let ctx = egui::Context::default();
    let dir = test_output_dir("julia-settings-discovery");
    let config = dir.join("config");
    let julia = BackendId::custom("julia").unwrap();
    let constants_message = "Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants.";
    let unavailable_message = "failed to find a Julia interpreter at `/bad/julia`: not executable; Julia not found — check Settings (Julia executable); install Julia or set a valid override path in Settings";

    type CallLog = Arc<Mutex<Vec<(BackendId, Option<String>)>>>;
    let calls: CallLog = Arc::new(Mutex::new(Vec::new()));
    let calls_probe = calls.clone();
    let probe: DiscoveryProbe = Arc::new(move |id, override_exe| {
        calls_probe.lock().unwrap().push((id, override_exe.clone()));
        if id == julia {
            match override_exe.as_deref() {
                Some("/bad/julia") => Err(unavailable_message.to_string()),
                Some(path) => Ok(ManifestProbe {
                    version: Some("Julia 1.12.3".to_string()),
                    detail: Some(format!(
                        "Python 3 available: python3; Julia target `{path}` (Julia 1.12.3)"
                    )),
                }),
                None => Ok(ManifestProbe {
                    version: Some("Julia 1.12.3".to_string()),
                    detail: Some(
                        "Python 3 available: python3; Julia target `julia` (Julia 1.12.3)"
                            .to_string(),
                    ),
                }),
            }
        } else {
            let suffix = override_exe
                .as_deref()
                .map(|value| format!("@{value}"))
                .unwrap_or_else(|| "@auto".to_string());
            Ok(ManifestProbe {
                version: Some(format!("{} probe{suffix}", id.display_name())),
                detail: Some(format!("detail for {}", id.as_str())),
            })
        }
    });
    let mut app = LocalCasApp::test_app_with_probe(&ctx, probe);
    app.config_dir = config.clone();
    wait_for_app_discovery(&mut app);

    assert_eq!(app.registry.len(), 7);
    let order: Vec<String> = app
        .registry
        .manifests()
        .iter()
        .map(|manifest| manifest.backend.id.clone())
        .collect();
    assert_eq!(
        order,
        vec![
            "sage",
            "sympy",
            "maxima",
            "qalculate",
            "pari_gp",
            "octave",
            "julia"
        ]
    );
    assert_eq!(
        app.availability_for(julia, None),
        BackendAvailability::Available {
            version: Some("Julia 1.12.3".to_string()),
            detail: Some(
                "Python 3 available: python3; Julia target `julia` (Julia 1.12.3)".to_string()
            ),
        }
    );

    type SpawnRecord = (BackendId, BTreeMap<String, String>);
    let spawns: Arc<Mutex<Vec<SpawnRecord>>> = Arc::new(Mutex::new(Vec::new()));
    let spawns_clone = spawns.clone();
    app.backend_factory = Arc::new(move |id: BackendId, overrides: &BTreeMap<String, String>| {
        spawns_clone.lock().unwrap().push((id, overrides.clone()));
        let fake = if id == julia {
            FakeConfig::julia().with_constants(FakeConstants::unavailable(constants_message))
        } else {
            FakeConfig::new(id)
        };
        BackendHandle::fake(fake).0
    });

    let size = egui::vec2(1000.0, 1200.0);
    app.open_settings(&ctx);
    wait_for_app_discovery(&mut app);
    let texts = open_backend_dropdown(&ctx, &mut app, size);
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    assert!(
        all.contains(&"Julia — Julia 1.12.3"),
        "dropdown missing Julia with version/status: {all:?}"
    );

    let texts = select_backend_option(&ctx, &mut app, size, "Julia");
    assert_eq!(app.settings_backend, julia);
    assert_eq!(app.settings.backend, BackendId::Sage);
    assert_eq!(app.active_backend, BackendId::Sage);
    assert!(spawns.lock().unwrap().is_empty());
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    let joined = all.join("\n");
    assert!(all.contains(&"Julia executable"), "{all:?}");
    assert!(
        joined.contains("Julia supports:"),
        "capability summary missing: {joined}"
    );
    for needle in [
        "numeric evaluation",
        "exact rationals",
        "matrices",
        "vectors",
        "complex numbers",
        "combinatorics",
        "session assignments",
        "session replay after cancel or restart",
        "Unavailable in Julia:",
        "symbolic evaluation",
        "calculus",
        "solving equations",
        "units and conversions",
        "physical constants catalog",
        "plots",
        "raw backend code",
        "SageMath in Settings",
        "Save switches the active backend to Julia.",
    ] {
        assert!(
            joined.contains(needle),
            "Julia settings missing {needle:?}: {joined}"
        );
    }

    // Selecting the backend only changed the draft; saving persists the
    // julia_path override and spawns the active backend with that override.
    app.settings_overrides
        .insert("julia_path".to_string(), "  /opt/julia  ".to_string());
    let _ = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let texts = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let save_pos = button_center(&texts, "Save");
    for events in click_positions(egui::PointerButton::Primary, save_pos) {
        let _ = render_settings_dialog(&ctx, &mut app, size, events);
    }
    assert!(!app.settings_open);
    assert_eq!(app.settings.backend, julia);
    assert_eq!(app.active_backend, julia);
    assert_eq!(app.bridge.id(), julia);
    assert_eq!(
        app.settings.effective_override("julia_path").as_deref(),
        Some("/opt/julia")
    );
    let recorded = spawns.lock().unwrap().clone();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].0, julia);
    assert_eq!(
        recorded[0].1.get("julia_path").map(String::as_str),
        Some("/opt/julia")
    );
    let loaded = load_settings(&config);
    assert_eq!(loaded.backend, julia);
    assert_eq!(
        loaded.effective_override("julia_path").as_deref(),
        Some("/opt/julia")
    );
    assert_eq!(
        loaded.override_accessor("julia_path").as_deref(),
        Some("/opt/julia")
    );

    app.poll_bridge_events();
    assert_eq!(
        app.status,
        BackendStatus::Ready {
            version: "Julia 1.12.3".to_string()
        }
    );
    assert_eq!(
        app.browser.constants_status,
        ConstantsLoadState::Unavailable(constants_message.to_string())
    );
    assert!(app.browser.constants_catalog.entries.is_empty());
    assert_eq!(app.browser.constants_catalog.sage_entries().count(), 0);
    let header = render_header(&ctx, &mut app, egui::vec2(1100.0, 760.0), vec![]);
    let header_texts: Vec<&str> = header.iter().map(|(text, _)| text.as_str()).collect();
    assert!(
        header_texts.contains(&"● Julia 1.12.3"),
        "header: {header_texts:?}"
    );

    // Saving a changed active override restarts the active Julia backend with
    // the new executable path.
    app.open_settings(&ctx);
    app.settings_overrides
        .insert("julia_path".to_string(), "/second/julia".to_string());
    let _ = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let texts = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let save_pos = button_center(&texts, "Save");
    for events in click_positions(egui::PointerButton::Primary, save_pos) {
        let _ = render_settings_dialog(&ctx, &mut app, size, events);
    }
    let recorded = spawns.lock().unwrap().clone();
    assert_eq!(recorded.len(), 2);
    assert_eq!(recorded[1].0, julia);
    assert_eq!(
        recorded[1].1.get("julia_path").map(String::as_str),
        Some("/second/julia")
    );
    app.poll_bridge_events();

    // A missing/error startup message also maps to the concise status pill.
    let missing = "failed to find a Julia interpreter: Julia not found — check Settings (Julia executable); install Julia or set an override path in Settings";
    let error_handle = BackendHandle::fake(FakeConfig::julia().with_startup_error(missing)).0;
    app.switch_backend(julia, error_handle);
    app.poll_bridge_events();
    assert!(matches!(app.status, BackendStatus::Error(_)));
    let header = render_header(&ctx, &mut app, egui::vec2(1100.0, 760.0), vec![]);
    let header_texts: Vec<&str> = header.iter().map(|(text, _)| text.as_str()).collect();
    assert!(
        header_texts.contains(&"Julia not found — check Settings"),
        "header: {header_texts:?}"
    );

    // An unavailable override probes through DiscoveryManager and surfaces in
    // the dropdown and selected detail line.
    app.open_settings(&ctx);
    wait_for_app_discovery(&mut app);
    app.settings_overrides
        .insert("julia_path".to_string(), "/bad/julia".to_string());
    app.refresh_discovery();
    wait_for_app_discovery(&mut app);
    assert!(calls.lock().unwrap().iter().any(|(id, override_exe)| {
        *id == julia && override_exe.as_deref() == Some("/bad/julia")
    }));
    assert_eq!(
        app.availability_for(julia, Some("/bad/julia")),
        BackendAvailability::Unavailable {
            message: unavailable_message.to_string()
        }
    );
    let _ = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let texts = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    assert!(
        all.contains(&"Julia — Unavailable"),
        "unavailable override dropdown status missing: {all:?}"
    );
    let detail = format!("Unavailable — {unavailable_message}");
    assert!(
        all.contains(&detail.as_str()),
        "unavailable override detail missing: {all:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn julia_manifest_capability_diagnostics_pickers_quick_fixes_and_layouts() {
    use crate::cas::fake::{FakeConfig, FakeConstants};

    let constants_message = "Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants.";
    let julia = BackendId::custom("julia").unwrap();
    let size = egui::vec2(1100.0, 760.0);
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        let mut app = LocalCasApp::test_app(&ctx);
        app.help_open = false;
        app.settings.layout = layout;
        let handle = BackendHandle::fake(
            FakeConfig::julia().with_constants(FakeConstants::unavailable(constants_message)),
        )
        .0;
        app.switch_backend(julia, handle);
        app.poll_bridge_events();
        assert_eq!(
            app.status,
            BackendStatus::Ready {
                version: "Julia 1.12.3".to_string()
            }
        );
        assert_eq!(
            app.browser.constants_status,
            ConstantsLoadState::Unavailable(constants_message.to_string())
        );
        assert!(!app.browser.constants_supported());
        assert!(app.browser.constants_catalog.entries.is_empty());
        assert_eq!(app.browser.constants_catalog.sage_entries().count(), 0);
        assert_eq!(app.browser.constants_catalog.scipy_entries().count(), 0);
        assert_eq!(
            app.browser
                .constants_catalog
                .qalculate_catalog_entries()
                .count(),
            0
        );
        assert_eq!(
            app.browser
                .constants_catalog
                .manifest_catalog_entries()
                .count(),
            0
        );

        // Scalar next steps map to calculus/solve/plots, all unavailable for
        // Julia, so the row is hidden and Convert is absent.
        let mut scalar = next_steps_entry(110, "x^2 - 1");
        scalar.backend = julia;
        app.session = Session::new(vec![scalar]);
        app.session.select(Some(110));
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            !all.contains(&"Next steps"),
            "{layout:?}: scalar Julia next steps must be hidden; texts: {all:?}"
        );
        for label in [
            "Plot",
            "Differentiate",
            "Integrate",
            "Solve = 0",
            "Convert to…",
        ] {
            assert!(
                !all.contains(&label),
                "{layout:?}: unexpected scalar action {label}; texts: {all:?}"
            );
        }
        assert!(
            all.contains(&"Copy Julia"),
            "{layout:?}: missing Copy Julia; texts: {all:?}"
        );

        // Matrices remain a supported family: square matrices offer matrix
        // actions and non-square matrices offer transpose only.
        let mut matrix = next_steps_entry(111, "[1,2;3,4]");
        matrix.backend = julia;
        app.session = Session::new(vec![matrix]);
        app.session.select(Some(111));
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        for label in [
            "Next steps",
            "det",
            "inverse",
            "eigenvalues",
            "transpose",
            "Copy Julia",
        ] {
            assert!(
                all.contains(&label),
                "{layout:?}: missing `{label}`; texts: {all:?}"
            );
        }
        let mut rectangle = next_steps_entry(112, "[1;2;3]");
        rectangle.backend = julia;
        app.session = Session::new(vec![rectangle]);
        app.session.select(Some(112));
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            all.contains(&"Next steps") && all.contains(&"transpose"),
            "{layout:?}: non-square matrix must offer transpose; texts: {all:?}"
        );
        for label in ["det", "inverse", "eigenvalues"] {
            assert!(
                !all.contains(&label),
                "{layout:?}: non-square matrix must not offer {label}; texts: {all:?}"
            );
        }

        // Units quantities keep no Convert action and explain the limitation.
        let mut quantity = next_steps_entry(113, "5 m");
        quantity.backend = julia;
        app.session = Session::new(vec![quantity]);
        app.session.select(Some(113));
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            !all.contains(&"Convert to…") && !all.contains(&"Next steps"),
            "{layout:?}: Julia units next steps must be gated; texts: {all:?}"
        );
        assert!(
            all.iter()
                .any(|text| text.contains("unsupported by Julia backend")
                    && text.contains("units and conversions")
                    && text.contains("SageMath")
                    && text.contains("Settings")),
            "{layout:?}: missing units capability note; texts: {all:?}"
        );

        // Result-card Convert picker surface names the Julia limitation
        // and lists no unit rows.
        app.result_unit_picker = Some(crate::app::ResultUnitPickerState {
            entry_id: 113,
            source: "5 m".to_string(),
            dimension: crate::mathlang::units::UnitDimension::LENGTH,
            query: String::new(),
            selected: 0,
            anchor: egui::Rect::from_min_size(egui::pos2(40.0, 60.0), egui::vec2(80.0, 24.0)),
        });
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            all.iter().any(|text| text.contains("Convert to")),
            "{layout:?}: picker header missing; texts: {all:?}"
        );
        assert!(
            all.iter()
                .any(|text| text.contains("unsupported by Julia backend")
                    && text.contains("SageMath")
                    && text.contains("Settings")),
            "{layout:?}: Convert picker note missing; texts: {all:?}"
        );
        assert!(
            all.contains(&"No compatible units available in this backend."),
            "{layout:?}: Convert picker unavailable message missing; texts: {all:?}"
        );
        assert!(
            !all.iter().any(|text| text.starts_with("ft  —")),
            "{layout:?}: unsupported unit rows should not be listed; texts: {all:?}"
        );
        app.result_unit_picker = None;

        // Editor unit picker opens empty with an explicit Julia note.
        app.session = Session::new(Vec::new());
        app.input.clear();
        app.assist_popup = None;
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        warm_assist_input(&ctx, &mut app, layout, size);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("unit(")]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let popup = app
            .assist_popup
            .as_ref()
            .unwrap_or_else(|| panic!("{layout:?}: unit picker did not open"));
        assert_eq!(popup.mode, crate::assist::PopupMode::Units);
        assert!(popup.rows.is_empty());
        assert!(popup.note.as_deref().is_some_and(|note| {
            note.contains("Julia") && note.contains("SageMath") && note.contains("Settings")
        }));
        assert!(
            texts
                .iter()
                .any(|(text, _)| text.contains("unsupported by Julia backend")
                    && text.contains("units and conversions")),
            "{layout:?}: popup note missing; texts: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        );

        // Constants `#` picker stays empty with the unavailable note and no
        // stale Sage/SciPy rows.
        app.input.clear();
        app.assist_popup = None;
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("#")]);
        let popup = app
            .assist_popup
            .as_ref()
            .unwrap_or_else(|| panic!("{layout:?}: constants picker did not open"));
        assert_eq!(popup.mode, crate::assist::PopupMode::Constants);
        assert!(popup.rows.is_empty());
        let constants_note = popup.note.clone().unwrap_or_default();
        assert!(
            constants_note.contains("Julia")
                && constants_note.contains("SageMath")
                && constants_note.contains("Settings"),
            "{layout:?}: constants note missing: {constants_note}"
        );
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let joined = texts
            .iter()
            .map(|(text, _)| text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            joined.contains(&constants_note),
            "{layout:?}: constants note not rendered; texts: {joined}"
        );
        assert!(!joined.contains("golden_ratio"), "{layout:?}: {joined}");
        assert!(!joined.contains("SciPy · CODATA"), "{layout:?}: {joined}");

        // Inline `#c` help names the physical-constants limitation and does not
        // leak stale Sage/SciPy constant text.
        app.assist_popup = None;
        set_editor_input_at(&mut app, "#c", 2);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(
            all.iter()
                .any(|text| text.contains("unsupported by Julia backend")
                    && text.contains("physical constants")),
            "{layout:?}: inline constants note missing; texts: {all:?}"
        );
        assert!(
            !all.contains(&INLINE_C_LINE),
            "{layout:?}: stale Sage constant inline help leaked; texts: {all:?}"
        );

        // Constant/unit quick fixes are gated when those families are absent.
        set_editor_input_at(&mut app, "#spe", 4);
        assert!(
            crate::assist::quick_fixes_for_diagnostics_with_prefix(
                "#spe",
                &app.diagnostics,
                &app.browser.constants_catalog,
                "julia:",
            )
            .iter()
            .all(|fix| fix.kind != crate::assist::QuickFixKind::UnknownConstant),
            "{layout:?}: constant quick fixes must be gated; diagnostics: {:?}",
            app.diagnostics
        );
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        assert!(
            !texts
                .iter()
                .any(|(text, _)| text.starts_with("Replace with #")),
            "{layout:?}: constant quick fix button leaked; texts: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        );
        set_editor_input_at(&mut app, "unit(fot)", "unit(fot)".len());
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        assert!(
            !texts.iter().any(|(text, _)| text == "Replace fot with ft"),
            "{layout:?}: unit quick fix button leaked; texts: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        );

        // Unsupported lowering inputs stay as friendly Julia diagnostics
        // in the editor and never submit to the bridge or create history.
        for (input, feature) in [
            ("phi = const", "symbolic evaluation"),
            ("int x dx", "calculus"),
            ("5 m", "units and conversions"),
            ("#c", "physical constants catalog"),
            ("plot x^2 0 2", "plots"),
            ("julia: 1 + 1", "raw backend code"),
        ] {
            app.session = Session::new(Vec::new());
            set_editor_input_at(&mut app, input, input.len());
            app.diagnostic_submitted = false;
            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
            let _ = render_for_layout(
                &ctx,
                &mut app,
                layout,
                size,
                vec![assist_key(egui::Key::Enter, egui::Modifiers::NONE)],
            );
            assert_eq!(
                app.bridge.submitted_count(),
                0,
                "{layout:?}: `{input}` must not call worker"
            );
            assert!(
                app.session.entries.is_empty(),
                "{layout:?}: `{input}` must not create history"
            );
            assert_eq!(app.input, input, "{layout:?}: editor input changed");
            assert!(
                app.diagnostic_submitted,
                "{layout:?}: `{input}` must show submitted error tone"
            );
            let message = app
                .diagnostics
                .first()
                .map(|diagnostic| diagnostic.message.clone())
                .unwrap_or_default();
            assert!(
                message.contains("unsupported by Julia backend"),
                "{layout:?}: `{input}`: {message}"
            );
            assert!(
                message.contains(feature),
                "{layout:?}: `{input}`: {message}"
            );
            assert!(
                message.contains("SageMath"),
                "{layout:?}: `{input}`: {message}"
            );
            assert!(
                message.contains("Settings"),
                "{layout:?}: `{input}`: {message}"
            );
            assert!(
                !message.contains("Traceback"),
                "{layout:?}: `{input}`: {message}"
            );
        }

        // Supported exact rationals and combinatorics lower through the
        // generic manifest engine while unsupported families stay gated.
        app.session = Session::new(Vec::new());
        set_editor_input_at(&mut app, "1/3", "1/3".len());
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let (_, compiled) = app
            .compiled_input
            .as_ref()
            .expect("Julia exact-rational live preview");
        let lowered = compiled.as_ref().expect("Julia exact rational lowers");
        assert_eq!(lowered.sage_display, "1//3");
        assert_eq!(lowered.sage_code, "1//3");
        set_editor_input_at(&mut app, "5!", "5!".len());
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let (_, compiled) = app
            .compiled_input
            .as_ref()
            .expect("Julia combinatorics live preview");
        let lowered = compiled.as_ref().expect("Julia combinatorics lowers");
        assert_eq!(lowered.sage_code, "factorial(big(5))");
    }

    // Help rail note names Julia unavailable families and keeps Sage help.
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let handle = BackendHandle::fake(
        FakeConfig::julia().with_constants(FakeConstants::unavailable(constants_message)),
    )
    .0;
    app.switch_backend(julia, handle);
    let size = egui::vec2(360.0, 12000.0);
    let texts = expand_help_details_in_rail(&ctx, &mut app, size);
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    let note = all
        .iter()
        .find(|text| text.contains("Active backend: Julia"))
        .unwrap_or_else(|| panic!("Julia help note missing: {all:?}"));
    for needle in [
        "symbolic evaluation",
        "calculus",
        "solving equations",
        "units and conversions",
        "physical constants catalog",
        "plots",
        "raw backend code",
        "advanced Sage-only helpers",
        "SageMath in Settings",
    ] {
        assert!(note.contains(needle), "{note}");
    }
    assert!(!note.contains("exact rationals"), "{note}");
    assert!(!note.contains("matrices"), "{note}");
    assert!(!note.contains("vectors"), "{note}");
    assert!(!note.contains("complex numbers"), "{note}");
    assert!(!note.contains("combinatorics"), "{note}");
    assert!(
        all.contains(&"Sage:"),
        "Sage help content must remain: {all:?}"
    );
}

#[test]
fn julia_sage_switching_preserves_provenance_live_preview_and_renders_all_layouts() {
    use crate::cas::fake::{FakeConfig, FakeConstants};

    let constants_message = "Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants.";
    let julia = BackendId::custom("julia").unwrap();
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    app.settings.layout = LayoutMode::Rail;

    // Start on Sage and complete one Sage entry.
    app.submit_derived_input("2 + 5".to_string());
    app.poll_bridge_events();
    let sage_done = app.session.entries.last().expect("sage entry");
    assert_eq!(sage_done.backend, BackendId::Sage);
    assert_eq!(sage_done.sage_display, "2+5");
    assert!(matches!(sage_done.outcome, Outcome::Value { .. }));

    // Switch to Julia with a fake worker; history survives, constants are
    // gated empty, and the live preview re-lowers for Julia.
    let handle = BackendHandle::fake(
        FakeConfig::julia().with_constants(FakeConstants::unavailable(constants_message)),
    )
    .0;
    app.switch_backend(julia, handle);
    app.poll_bridge_events();
    assert_eq!(
        app.status,
        BackendStatus::Ready {
            version: "Julia 1.12.3".to_string()
        }
    );
    assert_eq!(app.active_display_name(), "Julia");
    assert_eq!(app.active_code_label(), "Julia");
    assert_eq!(app.active_raw_prefix(), "julia:");
    assert_eq!(app.session.entries.len(), 1);
    assert_eq!(app.session.entries[0].backend, BackendId::Sage);
    assert_eq!(app.session.entries[0].sage_display, "2+5");
    assert!(!app.browser.constants_supported());
    assert!(app.browser.constants_catalog.entries.is_empty());
    assert_eq!(
        app.browser.constants_status,
        ConstantsLoadState::Unavailable(constants_message.to_string())
    );

    set_editor_input_at(&mut app, "1/3", "1/3".len());
    let (_, compiled) = app.compiled_input.as_ref().expect("Julia live preview");
    let lowered = compiled.as_ref().expect("Julia preview lowers");
    assert_eq!(lowered.input, "1/3");
    assert_eq!(lowered.sage_display, "1//3");
    assert_eq!(lowered.sage_code, "1//3");
    assert!(lowered.latex.is_some());

    // New submissions use Julia lowering and stamp provenance.
    app.submit_derived_input("1/3".to_string());
    let submitted = app.session.entries.last().expect("Julia submission");
    assert_eq!(submitted.backend, julia);
    assert_eq!(submitted.input, "1/3");
    assert_eq!(submitted.sage_display, "1//3");
    assert_eq!(submitted.outcome, Outcome::Pending);
    app.poll_bridge_events();
    match &app
        .session
        .entries
        .last()
        .expect("completed julia entry")
        .outcome
    {
        Outcome::Value { text, .. } => assert_eq!(text, "1//3"),
        other => panic!("unexpected Julia outcome: {other:?}"),
    }
    assert_eq!(app.session.entries.len(), 2);
    assert_eq!(app.session.entries[0].backend, BackendId::Sage);
    assert_eq!(app.session.entries[1].backend, julia);

    // Switch back to Sage: historical provenance survives, the live preview
    // re-lowers for Sage, and new entries are stamped Sage.
    let handle = BackendHandle::fake(FakeConfig::sage()).0;
    app.switch_backend(BackendId::Sage, handle);
    app.poll_bridge_events();
    set_editor_input_at(&mut app, "x^2 + 1", "x^2 + 1".len());
    let (_, compiled) = app.compiled_input.as_ref().expect("Sage live preview");
    let lowered = compiled.as_ref().expect("Sage preview lowers");
    assert_eq!(lowered.sage_display, "x**2+1");
    app.session.select(Some(app.session.entries[1].id));
    assert_eq!(app.session.entries.len(), 2);
    assert_eq!(app.session.entries[0].backend, BackendId::Sage);
    assert_eq!(app.session.entries[1].backend, julia);
    assert!(matches!(
        app.session.entries[1].outcome,
        Outcome::Value { .. }
    ));

    // Rail/Desk across light/dark schemes and narrow/wide viewports render
    // without panic while history carries mixed Sage/Julia provenance.
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            let ctx = egui::Context::default();
            set_test_scheme(&ctx, &mut app, scheme_id);
            app.settings.layout = layout;
            for (size, check_badges) in [
                (egui::vec2(1100.0, 900.0), true),
                (egui::vec2(720.0, 520.0), false),
            ] {
                let _ = chrome_texts(&ctx, &mut app, size);
                let texts = chrome_texts(&ctx, &mut app, size);
                if check_badges {
                    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
                    assert!(
                        all.contains(&"SageMath"),
                        "{scheme_id} {layout:?}: missing SageMath badge; texts: {all:?}"
                    );
                    assert!(
                        all.contains(&"Julia"),
                        "{scheme_id} {layout:?}: missing Julia badge; texts: {all:?}"
                    );
                    assert!(
                        all.contains(&"Copy Julia"),
                        "{scheme_id} {layout:?}: missing Copy Julia; texts: {all:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn julia_preview_raw_badge_uses_manifest_code_label() {
    use crate::mathlang::{CalculationKind, CompiledCalculation};

    let ctx = egui::Context::default();
    let style = crate::app::scheme::math_style(&crate::app::scheme::default_scheme(), 1.0);
    let mut renderer = crate::render::MathRenderer::new(&ctx);
    let compiled = CompiledCalculation {
        input: "julia: 1 + 1".to_string(),
        latex: None,
        sage_display: "1 + 1".to_string(),
        sage_code: "1 + 1".to_string(),
        kind: CalculationKind::RawSage,
    };
    let output = ctx.run_ui(raw_input(egui::vec2(600.0, 200.0), vec![]), |ui| {
        super::preview::show_input_preview_with_label(
            ui,
            &mut renderer,
            Some(&Ok(compiled.clone())),
            &style,
            "Julia",
        );
    });
    let texts: Vec<String> = rendered_texts(&output)
        .into_iter()
        .map(|(text, _)| text)
        .collect();
    output.drop_without_applying_deltas();
    assert!(texts.iter().any(|text| text == "Julia"), "{texts:?}");
    assert!(texts.iter().all(|text| text != "Sage"), "{texts:?}");
    let output = ctx.run_ui(raw_input(egui::vec2(600.0, 200.0), vec![]), |ui| {
        super::preview::show_large_input_preview_with_label(
            ui,
            &mut renderer,
            Some(&Ok(compiled.clone())),
            &style,
            "Julia",
        );
    });
    let texts: Vec<String> = rendered_texts(&output)
        .into_iter()
        .map(|(text, _)| text)
        .collect();
    output.drop_without_applying_deltas();
    assert!(texts.iter().any(|text| text == "Julia"), "{texts:?}");
    assert!(texts.iter().all(|text| text != "Sage"), "{texts:?}");
}

#[test]
fn julia_history_and_removed_julia_manifest_stay_readable() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    app.settings.layout = LayoutMode::Desk;
    let julia = BackendId::custom("julia").unwrap();
    let removed = BackendId::custom("removed_julia").unwrap();
    let mut julia_entry = terminal_entry(501);
    julia_entry.backend = julia;
    julia_entry.input = "1/3".to_string();
    julia_entry.sage_display = "1//3".to_string();
    let mut removed_entry = terminal_entry(502);
    removed_entry.backend = removed;
    removed_entry.input = "2 + 2".to_string();
    removed_entry.sage_display = "2+2".to_string();
    app.session = Session::new(vec![julia_entry, removed_entry]);
    app.session.select(Some(501));

    let _ = chrome_texts(&ctx, &mut app, egui::vec2(1100.0, 760.0));
    let texts = chrome_texts(&ctx, &mut app, egui::vec2(1100.0, 760.0));
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    assert!(all.contains(&"Julia"), "{all:?}");
    assert!(all.contains(&"Copy Julia"), "{all:?}");
    assert!(all.contains(&"removed_julia"), "{all:?}");
    app.session.select(Some(502));
    let _ = chrome_texts(&ctx, &mut app, egui::vec2(1100.0, 760.0));
    let texts = chrome_texts(&ctx, &mut app, egui::vec2(1100.0, 760.0));
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    assert!(all.contains(&"Julia"), "{all:?}");
    assert!(all.contains(&"removed_julia"), "{all:?}");
    assert!(all.contains(&"Copy removed_julia"), "{all:?}");

    // Built-in Julia metadata is readable; an unknown/removed Julia-like
    // custom id falls back to its raw id and empty registry behavior.
    assert_eq!(
        crate::cas::registry::builtin_registry().display_name(julia),
        "Julia"
    );
    let missing = crate::cas::BackendRegistry::default();
    assert_eq!(missing.display_name(julia), "julia");
    assert_eq!(missing.display_name(removed), "removed_julia");

    let dir = test_output_dir("julia-history-persist");
    let data = dir.join("data");
    save_history(&data, &app.session.entries).unwrap();
    let loaded = load_history(&data);
    assert_eq!(loaded.len(), 2);
    assert_eq!(loaded[0].backend, julia);
    assert_eq!(loaded[0].backend.as_str(), "julia");
    assert_eq!(loaded[1].backend, removed);
    assert_eq!(loaded[1].backend.as_str(), "removed_julia");
    let _ = std::fs::remove_dir_all(&dir);
}

fn custom_manifest_toml() -> String {
    r##"schema_version = 2

[backend]
id = "toy_cas"
display_name = "Toy CAS"
code_label = "Toy"
error_label = "Toy CAS error"
raw_code_label = "raw toy code"
thread_prefix = "toy"
override_key = "toy_path"
override_env = "TOY_CAS_PATH"

[discovery]
mode = "direct"

[discovery.target]
program_candidates = ["/nonexistent/toy-cas"]
version_args = ["--version"]
version_marker = "Toy CAS"
program_env = "TOY_CAS_PATH"
version_env = "TOY_CAS_VERSION"
missing_error = "failed to find Toy CAS: {failures}"

[worker]
protocol = "json_lines"
startup_timeout_secs = 5
command = ["/bin/true"]
args = []

[capabilities]
cancellation_strategy = "none"
symbolic_evaluation = true
numeric_evaluation = false
exact_rationals = true
calculus = false
matrices = false
solve = false
odes = false
pdes = false
vectors = false
complex = false
combinatorics = false
distributions = false
statistics = false
transforms = false
units_conversions = false
physical_constants = true
plots = false
raw_code = true
session_assignments = true
replay = false
advanced_helpers = false

[catalog]
kind = "inline"

[[catalog.constants]]
slug = "c"
token = "#c"
title = "Toy speed of light"
description = "Toy physical constant from the manifest."
value = "299792458"
units = "m s^-1"
physical = true
aliases = ["speed_of_light"]
provenance = "Toy manifest constants"

[[catalog.constants]]
slug = "golden_ratio"
token = "golden_ratio"
title = "Toy golden ratio"
description = "Toy mathematical constant from the manifest."
value = "1.618033988749895"
aliases = ["phi_toy"]

[syntax]
raw_prefix = "toy:"
assignment_template = "{name} := {value}"
constant_template = "const('{name}')"
call_template = "{name}({args})"
equation_operator = "=="
add_operator = "+"
subtract_operator = "-"
multiply_operator = "*"
divide_operator = "/"
power_operator = "^"
cross_template = "cross({lhs}, {rhs})"
factorial_template = "fact({expr})"
physical_constant_template = "const('{name}')"

[syntax.constants]

[syntax.functions]
"##
    .to_string()
}

fn write_user_manifest(config_dir: &Path, file: &str, source: &str) -> PathBuf {
    let manifests = config_dir.join("manifests");
    std::fs::create_dir_all(&manifests).unwrap();
    let path = manifests.join(file);
    std::fs::write(&path, source).unwrap();
    path
}

fn load_app_registry(config_dir: &Path) -> std::sync::Arc<BackendRegistry> {
    std::sync::Arc::new(BackendRegistry::load_from_config_dir(config_dir).expect("registry"))
}

#[test]
fn custom_manifest_backend_settings_persistence_provenance_constants_and_layouts() {
    use crate::cas::fake::{FakeBehavior, FakeConfig};
    use crate::cas::BackendResult;
    use std::collections::BTreeMap;
    use std::sync::{Arc, Mutex};

    let ctx = egui::Context::default();
    let dir = test_output_dir("custom-manifest-app");
    let config = dir.join("config");
    write_user_manifest(&config, "toy_cas.toml", &custom_manifest_toml());
    let registry = load_app_registry(&config);
    let manifest = registry
        .get(BackendId::custom("toy_cas").unwrap())
        .unwrap()
        .clone();
    let custom = BackendId::custom("toy_cas").unwrap();

    let mut app = LocalCasApp::test_app(&ctx);
    app.config_dir = config.clone();
    app.registry = registry;
    app.browser.set_active_manifest(&manifest);

    type SpawnRecord = (BackendId, BTreeMap<String, String>);
    let spawns: Arc<Mutex<Vec<SpawnRecord>>> = Arc::new(Mutex::new(Vec::new()));
    let spawns_clone = spawns.clone();
    app.backend_factory = Arc::new(move |id: BackendId, overrides: &BTreeMap<String, String>| {
        spawns_clone.lock().unwrap().push((id, overrides.clone()));
        let behavior = FakeBehavior::immediate(|request| {
            if request.code.contains("bad") {
                Ok(BackendResult {
                    ok: false,
                    latex: None,
                    text: None,
                    stdout: String::new(),
                    stderr: String::new(),
                    image_path: None,
                    plot_data: None,
                    inspect_data: None,
                    error: None,
                })
            } else {
                Ok(BackendResult {
                    ok: true,
                    latex: None,
                    text: Some(format!("toy:{}", request.code)),
                    stdout: String::new(),
                    stderr: String::new(),
                    image_path: None,
                    plot_data: None,
                    inspect_data: None,
                    error: None,
                })
            }
        });
        BackendHandle::fake(
            FakeConfig::new(id)
                .with_version("toy 1.2")
                .with_behavior(behavior),
        )
        .0
    });

    let size = egui::vec2(1000.0, 1000.0);
    let render_settings = |app: &mut LocalCasApp, events: Vec<egui::Event>| {
        let output = ctx.run_ui(raw_input(size, events), |ui| {
            app.settings_dialog_ui(ui.ctx());
        });
        let texts = rendered_texts(&output);
        output.drop_without_applying_deltas();
        texts
    };

    app.open_settings(&ctx);
    let _ = render_settings(&mut app, vec![]);
    let texts = render_settings(&mut app, vec![]);
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(all.contains("Toy CAS"), "{all}");
    assert!(all.contains("Toy CAS executable"), "{all}");

    app.settings_backend = custom;
    app.settings_overrides
        .insert("toy_path".to_string(), "  /opt/toy  ".to_string());
    let _ = render_settings(&mut app, vec![]);
    let texts = render_settings(&mut app, vec![]);
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(all.contains("Toy CAS supports:"), "{all}");
    assert!(all.contains("Unavailable in Toy CAS:"), "{all}");
    assert!(all.contains("units and conversions"), "{all}");
    assert!(
        all.contains("Save switches the active backend to Toy CAS."),
        "{all}"
    );
    let save_pos = button_center(&texts, "Save");
    for events in click_positions(egui::PointerButton::Primary, save_pos) {
        let _ = render_settings(&mut app, events);
    }
    assert!(!app.settings_open);
    assert_eq!(app.settings.backend, custom);
    assert_eq!(app.active_backend, custom);
    assert_eq!(app.bridge.id(), custom);
    assert_eq!(
        app.settings
            .backend_overrides
            .get("toy_path")
            .map(String::as_str),
        Some("/opt/toy")
    );
    assert_eq!(
        spawns.lock().unwrap().as_slice(),
        &[(custom, {
            let mut map = BTreeMap::new();
            map.insert("toy_path".to_string(), "/opt/toy".to_string());
            map
        })]
    );
    let loaded = load_settings(&config);
    assert_eq!(loaded.backend, custom);
    assert_eq!(
        loaded.effective_override("toy_path").as_deref(),
        Some("/opt/toy")
    );

    app.poll_bridge_events();
    assert_eq!(
        app.status,
        BackendStatus::Ready {
            version: "toy 1.2".to_string()
        }
    );
    let header = render_header(&ctx, &mut app, egui::vec2(1100.0, 760.0), vec![]);
    assert!(
        header.iter().any(|(text, _)| text == "● Toy CAS toy 1.2"),
        "header: {:?}",
        header.iter().map(|(text, _)| text).collect::<Vec<_>>()
    );

    // Manifest metadata drives capabilities, inline catalog, and assist rows.
    assert!(app
        .active_capabilities()
        .supports(BackendFeature::PhysicalConstants));
    assert!(!app
        .active_capabilities()
        .supports(BackendFeature::UnitsConversions));
    let unsupported = app.active_unsupported_message(BackendFeature::UnitsConversions);
    assert!(
        unsupported.contains("unsupported by Toy CAS backend"),
        "{unsupported}"
    );
    assert!(!unsupported.contains("toy_cas"), "{unsupported}");

    // UI capability notes also use the manifest display name.
    app.input.clear();
    app.assist_popup = None;
    let assist_size = egui::vec2(1100.0, 760.0);
    warm_assist_input(&ctx, &mut app, LayoutMode::Rail, assist_size);
    let _ = render_for_layout(
        &ctx,
        &mut app,
        LayoutMode::Rail,
        assist_size,
        vec![assist_text("unit(")],
    );
    let _ = render_for_layout(&ctx, &mut app, LayoutMode::Rail, assist_size, vec![]);
    let popup_note = app
        .assist_popup
        .as_ref()
        .and_then(|popup| popup.note.clone())
        .expect("unit capability note");
    assert!(
        popup_note.contains("unsupported by Toy CAS backend"),
        "{popup_note}"
    );
    assert!(!popup_note.contains("toy_cas"), "{popup_note}");
    app.input.clear();
    app.assist_popup = None;
    assert!(app.browser.constants_supported());
    assert_eq!(
        app.browser
            .constants_catalog
            .manifest_catalog_entries()
            .count(),
        2
    );
    assert_eq!(app.browser.constants_catalog.sage_entries().count(), 0);
    let rows = crate::assist::constant_picker_rows(&app.browser.constants_catalog, "Toy");
    assert!(rows.iter().any(|row| row.insert_text == "#c"), "{rows:?}");
    let help = crate::assist::inline_help("#c", 1, &app.browser.constants_catalog)
        .expect("manifest constant inline help");
    assert!(help.text.contains("299792458"), "{}", help.text);

    // Manifest lowering evaluates through the injected backend and stamps
    // custom backend provenance; a bare worker error uses the manifest error
    // label.
    app.submit_derived_input("2 + 3".to_string());
    app.poll_bridge_events();
    let entry = app.session.entries.last().expect("custom entry").clone();
    assert_eq!(entry.backend, custom);
    assert_eq!(entry.sage_display, "2+3");
    assert!(
        matches!(entry.outcome, Outcome::Value { .. }),
        "{:?}",
        entry.outcome
    );

    app.submit_derived_input("bad".to_string());
    app.poll_bridge_events();
    let error_entry = app.session.entries.last().expect("error entry").clone();
    assert_eq!(error_entry.backend, custom);
    assert_eq!(
        error_entry.outcome,
        Outcome::Error {
            message: "Toy CAS error".to_string()
        }
    );

    // Raw prefix/labels come from the manifest.
    set_editor_input_at(&mut app, "toy: 1 + 1", 9);
    let _ = render_rail(&ctx, &mut app, egui::vec2(760.0, 600.0), vec![]);
    let texts = render_rail(&ctx, &mut app, egui::vec2(760.0, 600.0), vec![]);
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    assert!(all.contains(&"Toy"), "{all:?}");
    assert!(
        app.compiled_input
            .as_ref()
            .is_some_and(|(_, result)| matches!(result, Ok(compiled) if matches!(compiled.kind, crate::mathlang::CalculationKind::RawSage))),
        "{:?}",
        app.compiled_input
    );

    // Help rail note uses manifest metadata and mentions the manifest catalog.
    app.help_open = true;
    let texts = expand_help_details_in_rail(&ctx, &mut app, egui::vec2(360.0, 12000.0));
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    assert!(
        all.iter()
            .any(|text| text.contains("Active backend: Toy CAS")),
        "{all:?}"
    );
    assert!(
        all.iter()
            .any(|text| text.contains("units and conversions")),
        "{all:?}"
    );
    assert!(
        all.iter()
            .any(|text| text.contains("manifest-defined catalog for Toy CAS")),
        "{all:?}"
    );

    // Custom provenance badges/labels render across Rail/Desk, dark/light, and
    // narrow/wide layouts without stale built-in backend labels.
    app.help_open = false;
    app.input.clear();
    app.compiled_input = None;
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            set_test_scheme(&ctx, &mut app, scheme_id);
            app.settings.layout = layout;
            app.session
                .select(app.session.entries.last().map(|entry| entry.id));
            for (size, check_labels) in [
                (egui::vec2(1100.0, 900.0), true),
                (egui::vec2(720.0, 520.0), false),
            ] {
                let _ = chrome_texts(&ctx, &mut app, size);
                let texts = chrome_texts(&ctx, &mut app, size);
                if check_labels {
                    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
                    assert!(
                        all.contains(&"Toy CAS"),
                        "{scheme_id} {layout:?}: missing Toy CAS badge; texts: {all:?}"
                    );
                    assert!(
                        all.contains(&"Copy Toy"),
                        "{scheme_id} {layout:?}: missing Copy Toy label; texts: {all:?}"
                    );
                    assert!(
                        !all.contains(&"Copy Sage"),
                        "{scheme_id} {layout:?}: leaked Sage copy label; texts: {all:?}"
                    );
                }
            }
        }
    }

    // Saving a changed custom override restarts with the updated map.
    app.open_settings(&ctx);
    app.settings_overrides
        .insert("toy_path".to_string(), "/second/toy".to_string());
    let _ = render_settings(&mut app, vec![]);
    let texts = render_settings(&mut app, vec![]);
    let save_pos = button_center(&texts, "Save");
    for events in click_positions(egui::PointerButton::Primary, save_pos) {
        let _ = render_settings(&mut app, events);
    }
    assert_eq!(spawns.lock().unwrap().len(), 2);
    assert_eq!(
        spawns
            .lock()
            .unwrap()
            .last()
            .and_then(|(_, map)| map.get("toy_path").cloned()),
        Some("/second/toy".to_string())
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn desk_history_tooltip_and_unknown_custom_backend_display_raw_id() {
    let size = egui::vec2(1100.0, 760.0);
    let ctx = egui::Context::default();
    ctx.all_styles_mut(|style| {
        style.interaction.tooltip_delay = 0.0;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    app.settings.layout = LayoutMode::Desk;
    let unknown = BackendId::custom("ghost_backend").unwrap();
    let mut entry = terminal_entry(301);
    entry.backend = unknown;
    entry.input = "x^2".to_string();
    entry.sage_display = "x**2".to_string();
    app.session = Session::new(vec![entry]);
    app.session.select(Some(301));

    let _ = chrome_texts(&ctx, &mut app, size);
    let texts = chrome_texts(&ctx, &mut app, size);
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    assert!(all.contains(&"ghost_backend"), "{all:?}");
    assert!(all.contains(&"Copy ghost_backend"), "{all:?}");

    let pos = texts
        .iter()
        .filter(|(text, _)| text == "x^2")
        .min_by(|a, b| a.1.min.x.total_cmp(&b.1.min.x))
        .map(|(_, rect)| rect.center())
        .expect("history row");
    let mut hovered = Vec::new();
    for _ in 0..3 {
        let output = ctx.run_ui(
            raw_input(size, vec![egui::Event::PointerMoved(pos)]),
            |ui| {
                let available_width = ui.ctx().content_rect().width();
                app.chrome_ui(ui, available_width);
            },
        );
        hovered.extend(rendered_texts(&output).into_iter().map(|(text, _)| text));
        output.drop_without_applying_deltas();
    }
    assert!(
        hovered
            .iter()
            .any(|text| text.contains("Backend: ghost_backend")
                && text.contains("ghost_backend code: x**2")),
        "hovered: {hovered:?}"
    );
}

#[test]
fn user_manifest_load_errors_surface_in_header_settings_and_help_without_blocking_builtins() {
    let ctx = egui::Context::default();
    let dir = test_output_dir("manifest-errors-ui");
    let config = dir.join("config");
    let bad_path = write_user_manifest(
        &config,
        "broken.toml",
        "schema_version = 2\n[backend]\nid = \"broken\"\n",
    );
    let registry = load_app_registry(&config);
    assert_eq!(registry.user_errors().len(), 1);
    assert_eq!(registry.len(), 7, "valid builtins remain available");

    let mut app = LocalCasApp::test_app(&ctx);
    app.config_dir = config.clone();
    app.registry = registry;
    let size = egui::vec2(1100.0, 760.0);
    let _ = render_header(&ctx, &mut app, size, vec![]);
    let header = render_header(&ctx, &mut app, size, vec![]);
    let all: Vec<&str> = header.iter().map(|(text, _)| text.as_str()).collect();
    assert!(
        all.iter().any(|text| text.contains("Manifest errors (1)")),
        "{all:?}"
    );
    assert!(
        all.contains(&"● SageMath 10.10")
            || all.iter().any(|text| text.contains("Starting"))
            || app.status == BackendStatus::Starting,
        "builtins still usable"
    );

    app.open_settings(&ctx);
    let render_settings = |app: &mut LocalCasApp| {
        let output = ctx.run_ui(raw_input(egui::vec2(1000.0, 1000.0), vec![]), |ui| {
            app.settings_dialog_ui(ui.ctx());
        });
        let texts = rendered_texts(&output);
        output.drop_without_applying_deltas();
        texts
    };
    let _ = render_settings(&mut app);
    let settings_texts = render_settings(&mut app);
    let all: Vec<&str> = settings_texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect();
    assert!(
        all.iter()
            .any(|text| text.contains("Manifest load errors (1)")),
        "{all:?}"
    );
    assert!(
        all.iter()
            .any(|text| text.contains(bad_path.file_name().unwrap().to_str().unwrap())),
        "{all:?}"
    );
    assert!(
        all.iter()
            .any(|text| text.contains("backend.id") || text.contains("missing")),
        "{all:?}"
    );
    app.close_settings(&ctx);

    app.help_open = true;
    let help = render_help_rail(&ctx, &mut app, egui::vec2(360.0, 900.0), vec![]);
    let all: Vec<&str> = help.iter().map(|(text, _)| text.as_str()).collect();
    assert!(
        all.iter()
            .any(|text| text.contains("Manifest load error:") && text.contains("broken.toml")),
        "{all:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn production_manifest_spawn_runs_custom_user_external_worker() {
    use crate::cas::{BackendEvent, BackendRequest, EvalKind};
    use std::collections::BTreeMap;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    let dir = test_output_dir("custom-external-worker");
    let config = dir.join("config");
    let manifest_source = custom_manifest_toml().replace(
        "command = [\"/bin/true\"]",
        "external_script = \"worker.sh\"",
    );
    let manifest_path = write_user_manifest(&config, "toy_cas.toml", &manifest_source);
    let target_path = manifest_path.parent().unwrap().join("target.sh");
    std::fs::write(
        &target_path,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then printf 'Toy CAS 1.2.3\\n'; exit 0; fi\nexit 1\n",
    )
    .unwrap();
    let script = r#"#!/bin/sh
while IFS= read -r line; do
  case "$line" in
    *'"type":"ping"'*)
      printf '%s\n' '{"type":"pong","id":18446744073709551615,"sage_version":"toy 1.2"}'
      ;;
    *'"type":"eval"'*)
      id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
      printf '%s\n' "{\"type\":\"result\",\"id\":$id,\"ok\":true,\"latex\":null,\"text\":\"toy-ok:$TOY_CAS_PATH\",\"stdout\":\"\",\"stderr\":\"\"}"
      ;;
  esac
done
"#;
    let script_path = manifest_path.parent().unwrap().join("worker.sh");
    std::fs::write(&script_path, script).unwrap();
    for path in [&target_path, &script_path] {
        let mut perms = std::fs::metadata(path).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(path, perms).unwrap();
    }

    let registry = load_app_registry(&config);
    let custom = BackendId::custom("toy_cas").unwrap();
    let mut overrides = BTreeMap::new();
    overrides.insert("toy_path".to_string(), target_path.display().to_string());
    let notify: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
    let handle = spawn_manifest_backend(&registry, custom, &overrides, dir.join("plots"), notify);
    assert_eq!(handle.id(), custom);

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut ready = false;
    while Instant::now() < deadline {
        while let Ok(event) = handle.events().try_recv() {
            if let BackendEvent::Status(BackendStatus::Ready { version }) = event {
                assert_eq!(version, "toy 1.2");
                ready = true;
            }
        }
        if ready {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(ready, "generic manifest worker did not become ready");

    handle.submit(BackendRequest {
        id: 7,
        kind: EvalKind::Expression,
        code: "2+3".to_string(),
        name: None,
        plot_path: None,
        plot_style: None,
        plot_params: None,
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut completed = None;
    while Instant::now() < deadline {
        while let Ok(event) = handle.events().try_recv() {
            if let BackendEvent::Completed { id: 7, outcome } = event {
                completed = Some(outcome);
            }
        }
        if completed.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let result = completed.expect("worker result").expect("worker ok result");
    assert!(result.ok);
    assert_eq!(
        result.text.as_deref(),
        Some(format!("toy-ok:{}", target_path.display()).as_str())
    );
    handle.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn custom_manifest_status_uses_manifest_display_name() {
    let ctx = egui::Context::default();
    let dir = test_output_dir("custom-status-ui");
    let config = dir.join("config");
    write_user_manifest(&config, "toy_cas.toml", &custom_manifest_toml());
    let registry = load_app_registry(&config);
    let custom = BackendId::custom("toy_cas").unwrap();
    let mut app = LocalCasApp::test_app(&ctx);
    app.registry = registry;
    app.active_backend = custom;
    app.status = BackendStatus::Error("worker crashed".to_string());
    let header = render_header(&ctx, &mut app, egui::vec2(1100.0, 760.0), vec![]);
    let all: Vec<&str> = header.iter().map(|(text, _)| text.as_str()).collect();
    assert!(all.contains(&"Toy CAS error — check Settings"), "{all:?}");
    app.status = BackendStatus::Error("failed to find a Toy CAS interpreter".to_string());
    let header = render_header(&ctx, &mut app, egui::vec2(1100.0, 760.0), vec![]);
    let all: Vec<&str> = header.iter().map(|(text, _)| text.as_str()).collect();
    assert!(
        all.contains(&"Toy CAS not found — check Settings"),
        "{all:?}"
    );
    app.status = BackendStatus::Ready {
        version: "toy 1.2".to_string(),
    };
    let header = render_header(&ctx, &mut app, egui::vec2(1100.0, 760.0), vec![]);
    let all: Vec<&str> = header.iter().map(|(text, _)| text.as_str()).collect();
    assert!(all.contains(&"● Toy CAS toy 1.2"), "{all:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn registry_backed_custom_manifest_lowers_through_app_dispatch_path() {
    let ctx = egui::Context::default();
    let dir = test_output_dir("custom-manifest-app-lowering");
    let config = dir.join("config");
    write_user_manifest(&config, "toy_cas.toml", &custom_manifest_toml());
    let registry = load_app_registry(&config);
    let custom = BackendId::custom("toy_cas").unwrap();

    let mut app = LocalCasApp::test_app(&ctx);
    app.config_dir = config;
    app.registry = registry;
    app.active_backend = custom;
    assert_eq!(
        app.active_manifest()
            .map(|manifest| manifest.backend.id.as_str()),
        Some("toy_cas")
    );

    let lowered = app
        .lower_input_active(" 2 + 3*4 ")
        .expect("registry-backed manifest lowers through app dispatch");
    assert_eq!(lowered.input, "2 + 3*4");
    assert_eq!(lowered.code, "2+3*4");
    assert_eq!(lowered.display, "2+3*4");
    assert_eq!(lowered.kind, crate::mathlang::CalculationKind::Expression);
    assert!(lowered.latex.is_some());

    let raw = app
        .lower_input_active("toy: 1 + 1")
        .expect("app dispatch honors custom raw prefix");
    assert_eq!(raw.code, "1 + 1");
    assert_eq!(raw.kind, crate::mathlang::CalculationKind::RawSage);

    let diagnostics = app
        .lower_input_active("5 m")
        .expect_err("app dispatch enforces manifest capability gating");
    assert!(diagnostics[0]
        .message
        .contains("unsupported by Toy CAS backend"));
    assert!(diagnostics[0].message.contains("units and conversions"));
    assert!(diagnostics[0].message.contains("SageMath"));
    assert!(diagnostics[0].message.contains("Settings"));

    let manifest = app.registry.get(custom).unwrap().clone();
    let direct = lower_input_for_backend(custom, Some(&manifest), "2 + 3")
        .expect("lower_input_for_backend uses loaded manifest syntax");
    assert_eq!(direct.code, "2+3");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn custom_manifest_plot_production_path_submits_plot_and_maps_plot_outcome() {
    use crate::cas::fake::{FakeBehavior, FakeConfig};
    use crate::cas::{BackendRequest, BackendResult, EvalKind};
    use std::sync::{Arc, Mutex};

    let ctx = egui::Context::default();
    let dir = test_output_dir("custom-manifest-plot");
    let config = dir.join("config");
    let manifest_source = custom_manifest_toml()
        .replace("plots = false", "plots = true")
        .replace(
            "physical_constant_template = \"const('{name}')\"",
            "physical_constant_template = \"const('{name}')\"\nplot_template = \"plot({expr}, {var}, {lower}, {upper})\"",
        )
        .replace(
            "[syntax.functions]",
            "[syntax.functions]\nsin = \"sin({args})\"",
        );
    write_user_manifest(&config, "toy_cas.toml", &manifest_source);
    let registry = load_app_registry(&config);
    let custom = BackendId::custom("toy_cas").unwrap();

    let captured: Arc<Mutex<Option<BackendRequest>>> = Arc::new(Mutex::new(None));
    let captured_eval = captured.clone();
    let behavior = FakeBehavior::immediate(move |request| {
        *captured_eval.lock().unwrap() = Some(request.clone());
        Ok(BackendResult {
            ok: true,
            latex: None,
            text: Some("plot-ok".to_string()),
            stdout: String::new(),
            stderr: String::new(),
            image_path: request.plot_path.clone(),
            plot_data: None,
            inspect_data: None,
            error: None,
        })
    });

    let mut app = LocalCasApp::test_app(&ctx);
    app.registry = registry;
    app.active_backend = custom;
    app.plot_dir = dir.join("plots");
    app.bridge = BackendHandle::fake(
        FakeConfig::new(custom)
            .with_version("toy 1.2")
            .with_behavior(behavior),
    )
    .0;
    let plot_input = "plot(sin(x), x=-5..5)";
    let lowered = app
        .lower_input_active(plot_input)
        .expect("custom manifest plot lowers");
    assert_eq!(lowered.kind, crate::mathlang::CalculationKind::Plot);
    assert_eq!(lowered.code, "plot(sin(x), x, -5, 5)");

    app.submit_derived_input(plot_input.to_string());
    app.poll_bridge_events();

    let request = captured
        .lock()
        .unwrap()
        .clone()
        .expect("plot request submitted");
    assert_eq!(request.kind, EvalKind::Plot);
    assert_eq!(request.code, "plot(sin(x), x, -5, 5)");
    assert!(request.plot_style.is_some());
    let plot_path = request.plot_path.clone().expect("plot path");
    assert!(plot_path.ends_with(".png"), "{plot_path}");

    let entry = app.session.entries.last().expect("plot entry");
    assert_eq!(entry.backend, custom);
    assert_eq!(entry.kind, crate::mathlang::CalculationKind::Plot);
    assert_eq!(
        entry.outcome,
        Outcome::Plot {
            image_path: std::path::PathBuf::from(plot_path),
            background: plot_style(&app.active_scheme()).background,
        }
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn custom_manifest_python_probe_without_target_labels_override_as_python_interpreter() {
    let ctx = egui::Context::default();
    let dir = test_output_dir("python-probe-label");
    let config = dir.join("config");
    let manifest = r#"schema_version = 2

[backend]
id = "toy_py_probe"
display_name = "Toy Py Probe"
code_label = "ToyPy"
error_label = "Toy Py Probe error"
raw_code_label = "raw Toy Py Probe code"
thread_prefix = "toy_py_probe"
override_key = "toy_py_probe_python"
override_env = "TOY_PY_PROBE_PATH"

[discovery]
mode = "python_probe"
probe = "import toyprobe"
missing_interpreter_error = "missing toy python: {failures}"
discovery_error = "failed to find Toy Py Probe interpreter: {err}"

[[discovery.candidates]]
program = "/nonexistent/toy-python"

[worker]
protocol = "json_lines"
startup_timeout_secs = 5
external_script = "worker.py"

[capabilities]
cancellation_strategy = "none"
symbolic_evaluation = true
numeric_evaluation = false
exact_rationals = false
calculus = false
matrices = false
solve = false
odes = false
pdes = false
vectors = false
complex = false
combinatorics = false
distributions = false
statistics = false
transforms = false
units_conversions = false
physical_constants = false
plots = false
raw_code = false
session_assignments = true
replay = false
advanced_helpers = false

[catalog]
kind = "none"

[syntax]
raw_prefix = "toypy:"
assignment_template = "{name} := {value}"
constant_template = "const('{name}')"
call_template = "{name}({args})"
equation_operator = "=="
add_operator = "+"
subtract_operator = "-"
multiply_operator = "*"
divide_operator = "/"
power_operator = "^"
cross_template = "cross({lhs}, {rhs})"
factorial_template = "fact({expr})"
physical_constant_template = "const('{name}')"

[syntax.constants]

[syntax.functions]
"#;
    write_user_manifest(&config, "toy_py_probe.toml", manifest);
    let registry = load_app_registry(&config);
    assert!(
        registry.user_errors().is_empty(),
        "{:?}",
        registry.user_errors()
    );
    let mut app = LocalCasApp::test_app(&ctx);
    app.registry = registry;
    let size = egui::vec2(1000.0, 1000.0);
    app.open_settings(&ctx);
    let render = |app: &mut LocalCasApp| {
        let output = ctx.run_ui(raw_input(size, vec![]), |ui| {
            app.settings_dialog_ui(ui.ctx());
        });
        let texts = rendered_texts(&output);
        output.drop_without_applying_deltas();
        texts
    };
    let _ = render(&mut app);
    let texts = render(&mut app);
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(all.contains("ToyPy Python interpreter"), "{all}");
    assert!(all.contains("import toyprobe"), "{all}");
    assert!(all.contains("TOY_PY_PROBE_PATH is also honored."), "{all}");
    assert!(!all.contains("Toy Py Probe executable"), "{all}");
    let _ = std::fs::remove_dir_all(&dir);
}

fn add_backend_fixture_manifest_toml(id: &str, override_key: &str, script: &str) -> String {
    r##"schema_version = 2

[backend]
id = "__ID__"
display_name = "Toy Fixture"
code_label = "ToyFixture"
error_label = "ToyFixture error"
raw_code_label = "raw ToyFixture code"
thread_prefix = "toy_fixture"
override_key = "__OVERRIDE__"
override_env = ""

[discovery]
mode = "direct"

[worker]
protocol = "json_lines"
external_script = "__SCRIPT__"
startup_timeout_secs = 5
args = []

[capabilities]
cancellation_strategy = "kill_and_replay"
symbolic_evaluation = true
numeric_evaluation = true
exact_rationals = true
calculus = false
matrices = false
solve = false
odes = false
pdes = false
vectors = false
complex = false
combinatorics = false
distributions = false
statistics = false
transforms = false
units_conversions = false
physical_constants = true
plots = false
raw_code = false
session_assignments = true
replay = true
advanced_helpers = false

[catalog]
kind = "inline"

[[catalog.constants]]
slug = "c"
token = "#c"
title = "Toy speed of light"
description = "Toy physical constant from the manifest."
value = "299792458"
units = "m s^-1"
physical = true
aliases = ["speed_of_light"]
provenance = "ToyFixture manifest catalog"

[[catalog.constants]]
slug = "golden_ratio"
token = "golden_ratio"
title = "Toy golden ratio"
description = "Toy mathematical constant from the manifest."
value = "1.618033988749895"
aliases = ["phi_toy"]

[syntax]
lowering = "manifest"
raw_prefix = "toyfixture:"
assignment_template = "{name} := {value}"
constant_template = "toyconst('{name}')"
call_template = "{name}({args})"
equation_operator = "=="
add_operator = "+"
subtract_operator = "-"
multiply_operator = "*"
divide_operator = "/"
power_operator = "^"
cross_template = "cross({lhs}, {rhs})"
factorial_template = "fact({expr})"
physical_constant_template = "toyconst('{name}')"

[syntax.constants]
pi = "PI"

[syntax.functions]
sin = "sin({args})"
"##
    .replace("__ID__", id)
    .replace("__OVERRIDE__", override_key)
    .replace("__SCRIPT__", script)
}

fn add_backend_fixture_script(log: &Path) -> String {
    format!(
        r#"#!/bin/sh
while IFS= read -r line; do
  printf '%s\n' "$line" >> '{log}'
  case "$line" in
    *'"type":"ping"'*)
      printf '%s\n' '{{"type":"pong","id":18446744073709551615,"sage_version":"ToyFixture 2.1"}}'
      ;;
    *'"type":"constants"'*)
      printf '%s\n' '{{"type":"constants","id":18446744073709551615,"ok":true,"available":false,"entries":[]}}'
      ;;
    *'"type":"eval"'*)
      id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
      case "$line" in
        *'"code":"crash"'*)
          exit 1
          ;;
        *'"code":"fail"'*)
          printf '%s\n' "{{\"type\":\"result\",\"id\":$id,\"ok\":false,\"error\":{{\"kind\":\"ToyError\",\"message\":\"toy failure\"}}}}"
          ;;
        *'"code":"barefail"'*)
          printf '%s\n' "{{\"type\":\"result\",\"id\":$id,\"ok\":false}}"
          ;;
        *'"kind":"assignment"'*)
          printf '%s\n' "{{\"type\":\"result\",\"id\":$id,\"ok\":true,\"text\":\"assigned\"}}"
          ;;
        *)
          printf '%s\n' "{{\"type\":\"result\",\"id\":$id,\"ok\":true,\"text\":\"toy-ok\"}}"
          ;;
      esac
      ;;
  esac
done
"#,
        log = log.display()
    )
}

fn wait_app_ready(app: &mut LocalCasApp, label: &str) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        app.poll_bridge_events();
        match &app.status {
            BackendStatus::Ready { .. } => return,
            BackendStatus::Error(message) => {
                panic!("{label}: backend error: {message}");
            }
            _ => {}
        }
        assert!(
            Instant::now() < deadline,
            "{label}: timed out waiting for Ready; status={:?}",
            app.status
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn wait_app_entry_terminal(app: &mut LocalCasApp, expected_entries: usize, label: &str) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        app.poll_bridge_events();
        if app.session.entries.len() >= expected_entries
            && app
                .session
                .entries
                .last()
                .is_some_and(|entry| !matches!(entry.outcome, Outcome::Pending))
        {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{label}: timed out waiting for terminal entry; entries={:?}",
            app.session.entries
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn add_backend_toml_fixture_end_to_end_without_rust_changes() {
    use crate::cas::{BackendEvent, BackendRequest};
    use std::collections::BTreeMap;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Arc;

    let ctx = egui::Context::default();
    let dir = test_output_dir("add-backend-fixture");
    let config = dir.join("config");
    let manifests = config.join("manifests");
    std::fs::create_dir_all(&manifests).unwrap();
    let log = manifests.join("toy_fixture_requests.log");
    let script_path = manifests.join("toy_worker.sh");
    std::fs::write(&script_path, add_backend_fixture_script(&log)).unwrap();
    let mut permissions = std::fs::metadata(&script_path).unwrap().permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&script_path, permissions).unwrap();
    let manifest_path = manifests.join("toy_fixture.toml");
    std::fs::write(
        &manifest_path,
        add_backend_fixture_manifest_toml("toy_fixture", "toy_fixture_path", "toy_worker.sh"),
    )
    .unwrap();

    // Registry loading discovers the user manifest without executing it.
    let registry = load_app_registry(&config);
    assert!(
        registry.user_errors().is_empty(),
        "{:?}",
        registry.user_errors()
    );
    let custom = BackendId::custom("toy_fixture").unwrap();
    let manifest = registry.get(custom).expect("custom manifest").clone();
    assert_eq!(manifest.backend.display_name, "Toy Fixture");
    assert_eq!(
        registry.manifest_source(custom),
        Some(manifest_path.as_path())
    );
    assert_eq!(registry.code_label(custom), "ToyFixture");
    assert_eq!(registry.error_label(custom), "ToyFixture error");
    assert!(registry
        .capabilities(custom)
        .expect("custom capabilities")
        .supports(BackendFeature::PhysicalConstants));

    // Manifest lowering and capability gating work before spawn.
    let lowered =
        lower_input_for_backend(custom, Some(&manifest), "2 + 3*4").expect("manifest lowering");
    assert_eq!(lowered.code, "2+3*4");
    let assignment = lower_input_for_backend(custom, Some(&manifest), "x = 7")
        .expect("manifest assignment lowering");
    assert_eq!(assignment.display, "x := 7");
    assert_eq!(assignment.code, "7");
    let constant = lower_input_for_backend(custom, Some(&manifest), "#c")
        .expect("manifest physical constant lowering");
    assert_eq!(constant.code, "toyconst('c')");
    assert_eq!(constant.display, "toyconst('c')");
    let unsupported = lower_input_for_backend(custom, Some(&manifest), "int x dx")
        .expect_err("disabled capability must fail before spawn");
    assert!(
        unsupported[0]
            .message
            .contains("unsupported by Toy Fixture backend"),
        "{unsupported:?}"
    );

    // Build the real app with the config-dir registry and production factory.
    let mut app = LocalCasApp::test_app(&ctx);
    app.config_dir = config.clone();
    app.registry = registry.clone();
    let plot_dir = dir.join("plots");
    let factory_registry = registry.clone();
    let factory_plot_dir = plot_dir.clone();
    app.backend_factory = Arc::new(move |id, overrides| {
        spawn_manifest_backend(
            &factory_registry,
            id,
            overrides,
            factory_plot_dir.clone(),
            Arc::new(|| {}),
        )
    });

    let render_settings = |app: &mut LocalCasApp, events: Vec<egui::Event>| {
        let output = ctx.run_ui(raw_input(egui::vec2(1000.0, 1000.0), events), |ui| {
            app.settings_dialog_ui(ui.ctx());
        });
        let texts = rendered_texts(&output);
        output.drop_without_applying_deltas();
        texts
    };
    app.open_settings(&ctx);
    let texts = open_backend_dropdown(&ctx, &mut app, egui::vec2(1000.0, 1000.0));
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(all.contains("Toy Fixture — "), "{all}");
    assert!(
        !all.contains("Toy Fixture executable"),
        "direct discovery without a target must not show an executable override: {all}"
    );

    app.settings_backend = custom;
    // A stale override for a hidden direct-manifest field must be cleared,
    // persisted nowhere, and never passed to runtime discovery.
    app.settings_overrides.insert(
        "toy_fixture_path".to_string(),
        " /tmp/toy-fixture ".to_string(),
    );
    let _ = render_settings(&mut app, vec![]);
    let texts = render_settings(&mut app, vec![]);
    let save_pos = button_center(&texts, "Save");
    for events in click_positions(egui::PointerButton::Primary, save_pos) {
        let _ = render_settings(&mut app, events);
    }
    assert!(!app.settings_open);
    assert_eq!(app.settings.backend, custom);
    assert_eq!(app.active_backend, custom);
    assert_eq!(app.bridge.id(), custom);
    let persisted = load_settings(&config);
    assert_eq!(persisted.backend, custom);
    assert_eq!(persisted.effective_override("toy_fixture_path"), None);
    wait_app_ready(&mut app, "initial fixture worker");
    assert_eq!(
        app.status,
        BackendStatus::Ready {
            version: "ToyFixture 2.1".to_string()
        }
    );

    // Inline manifest constants feed the browser catalog and inline lookup.
    assert_eq!(
        app.browser
            .constants_catalog
            .manifest_catalog_entries()
            .count(),
        2
    );
    assert_eq!(app.browser.constants_catalog.sage_entries().count(), 0);
    let help = crate::assist::inline_help("#c", 1, &app.browser.constants_catalog)
        .expect("manifest constant inline help");
    assert!(help.text.contains("299792458"), "{}", help.text);
    assert!(
        help.text
            .contains("Toy physical constant from the manifest"),
        "{}",
        help.text
    );

    let mut expected_entries = 0;
    let mut submit = |app: &mut LocalCasApp, input: &str| {
        expected_entries += 1;
        app.submit_derived_input(input.to_string());
        wait_app_entry_terminal(app, expected_entries, input);
        app.session.entries.last().expect("entry").clone()
    };

    // Expression evaluation, assignment, and physical constant requests run
    // through the real generic launcher and script.
    let eval_entry = submit(&mut app, "2 + 3*4");
    assert_eq!(eval_entry.backend, custom);
    assert_eq!(eval_entry.sage_display, "2+3*4");
    assert_eq!(
        eval_entry.outcome,
        Outcome::Value {
            latex: None,
            text: "toy-ok".to_string(),
            stdout: String::new(),
        }
    );
    let assign_entry = submit(&mut app, "x = 7");
    assert_eq!(assign_entry.backend, custom);
    assert_eq!(assign_entry.sage_display, "x := 7");
    assert_eq!(
        assign_entry.outcome,
        Outcome::Value {
            latex: None,
            text: "assigned".to_string(),
            stdout: String::new(),
        }
    );
    let const_entry = submit(&mut app, "#c");
    assert_eq!(const_entry.backend, custom);
    assert_eq!(
        const_entry.outcome,
        Outcome::Value {
            latex: None,
            text: "toy-ok".to_string(),
            stdout: String::new(),
        }
    );
    let log_text = std::fs::read_to_string(&log).unwrap();
    assert!(log_text.contains(r#""code":"2+3*4""#), "{log_text}");
    assert!(
        log_text.contains(r#""kind":"assignment""#)
            && log_text.contains(r#""name":"x""#)
            && log_text.contains(r#""code":"7""#),
        "{log_text}"
    );
    assert!(log_text.contains(r#""code":"toyconst('c')""#), "{log_text}");
    assert!(log_text.contains(r#""type":"constants""#), "{log_text}");

    // Manifest error label and structured error text flow into history.
    let fail_entry = submit(&mut app, "fail");
    assert_eq!(
        fail_entry.outcome,
        Outcome::Error {
            message: "toy failure".to_string()
        }
    );
    let bare_fail_entry = submit(&mut app, "barefail");
    assert_eq!(
        bare_fail_entry.outcome,
        Outcome::Error {
            message: "ToyFixture error".to_string()
        }
    );

    // Provenance drives the badge and copy label in the UI.
    app.help_open = false;
    app.settings.layout = LayoutMode::Rail;
    let chrome = chrome_texts(&ctx, &mut app, egui::vec2(1100.0, 900.0));
    let all: Vec<&str> = chrome.iter().map(|(text, _)| text.as_str()).collect();
    assert!(all.contains(&"Toy Fixture"), "{all:?}");
    assert!(all.contains(&"Copy ToyFixture"), "{all:?}");

    // Worker crash restarts the generic worker and replays the assignment.
    let crash_entry = submit(&mut app, "crash");
    assert!(matches!(crash_entry.outcome, Outcome::Error { .. }));
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        app.poll_bridge_events();
        let log_text = std::fs::read_to_string(&log).unwrap_or_default();
        let restarted = log_text.matches(r#""type":"ping""#).count() >= 2
            && log_text.lines().any(|line| {
                line.contains(r#""replay":true"#)
                    && line.contains(r#""kind":"assignment""#)
                    && line.contains(r#""name":"x""#)
            });
        if restarted
            && matches!(
                &app.status,
                BackendStatus::Ready { version } if version == "ToyFixture 2.1"
            )
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for worker restart; status={:?}, log={log_text}",
            app.status
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let after_crash = submit(&mut app, "2 + 3*4");
    assert!(matches!(after_crash.outcome, Outcome::Value { .. }));
    let log_text = std::fs::read_to_string(&log).unwrap();
    assert!(
        log_text
            .lines()
            .any(|line| line.contains(r#""replay":true"#)
                && line.contains(r#""kind":"assignment""#)
                && line.contains(r#""name":"x""#)),
        "assignment was not replayed after crash: {log_text}"
    );
    assert!(
        log_text.matches(r#""type":"ping""#).count() >= 2,
        "worker did not restart: {log_text}"
    );

    // History persists custom provenance and unknown/removed custom ids.
    let data = dir.join("data");
    save_history(&data, &app.session.entries).unwrap();
    let loaded = load_history(&data);
    assert!(loaded.iter().any(|entry| entry.backend == custom));
    let mut unknown = loaded[0].clone();
    unknown.id = 9999;
    unknown.backend = BackendId::custom("removed_toy").unwrap();
    let mut with_unknown = loaded.clone();
    with_unknown.push(unknown);
    save_history(&data, &with_unknown).unwrap();
    let reloaded = load_history(&data);
    let last = reloaded.last().expect("unknown history entry");
    assert_eq!(last.backend, BackendId::custom("removed_toy").unwrap());
    assert_eq!(last.backend.as_str(), "removed_toy");

    // Removing the manifest makes the persisted backend cleanly unavailable.
    let missing_config = dir.join("empty-config");
    let missing_registry = load_app_registry(&missing_config);
    assert!(missing_registry.user_errors().is_empty());
    assert_eq!(missing_registry.get(custom), None);
    assert_eq!(missing_registry.display_name(custom), "toy_fixture");
    let overrides: BTreeMap<String, String> = persisted.effective_overrides();
    let unavailable = spawn_manifest_backend(
        &missing_registry,
        custom,
        &overrides,
        plot_dir.clone(),
        Arc::new(|| {}),
    );
    match unavailable
        .events()
        .recv_timeout(Duration::from_secs(2))
        .expect("unavailable backend status")
    {
        BackendEvent::Status(BackendStatus::Error(message)) => {
            assert!(
                message.contains("is not available in loaded manifests"),
                "{message}"
            );
        }
        other => panic!("unexpected unavailable event: {other:?}"),
    }
    let lowered_missing =
        lower_input_for_backend(custom, None, "1 + 1").expect_err("missing manifest cannot lower");
    assert!(
        lowered_missing[0].message.contains("no manifest is loaded"),
        "{:?}",
        lowered_missing[0]
    );
    assert_eq!(
        load_settings(&config).backend,
        custom,
        "unknown custom settings id remains persisted"
    );
    assert_eq!(
        load_history(&data)
            .iter()
            .filter(|entry| entry.backend == custom)
            .count(),
        loaded
            .iter()
            .filter(|entry| entry.backend == custom)
            .count()
    );
    // A submitted request against the missing manifest errors cleanly instead
    // of panicking.
    unavailable.submit(BackendRequest {
        id: 42,
        kind: crate::cas::EvalKind::Expression,
        code: "1+1".to_string(),
        name: None,
        plot_path: None,
        plot_style: None,
        plot_params: None,
    });
    match unavailable
        .events()
        .recv_timeout(Duration::from_secs(2))
        .expect("unavailable submit outcome")
    {
        BackendEvent::Completed { id: 42, outcome } => {
            assert!(outcome
                .expect_err("unavailable backend must error")
                .contains("is not available in loaded manifests"));
        }
        other => panic!("unexpected unavailable completion: {other:?}"),
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn add_backend_config_dir_reports_per_file_errors_and_rejects_unsafe_scripts() {
    use crate::cas::BackendEvent;
    use std::collections::BTreeMap;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Arc;

    let dir = test_output_dir("add-backend-security");
    let config = dir.join("config");
    let manifests = config.join("manifests");
    std::fs::create_dir_all(&manifests).unwrap();
    std::fs::write(
        manifests.join("toy_fixture.toml"),
        add_backend_fixture_manifest_toml("toy_fixture", "toy_fixture_path", "worker.sh"),
    )
    .unwrap();
    std::fs::write(
        manifests.join("a_bad_toml.toml"),
        "schema_version = 2\n[backend",
    )
    .unwrap();
    std::fs::write(
        manifests.join("b_reserved.toml"),
        add_backend_fixture_manifest_toml("sage", "reserved_toy_path", "worker.sh"),
    )
    .unwrap();
    std::fs::write(
        manifests.join("c_escape.toml"),
        add_backend_fixture_manifest_toml("toy_escape", "toy_escape_path", "../escape.sh"),
    )
    .unwrap();
    std::fs::write(
        manifests.join("d_absolute.toml"),
        add_backend_fixture_manifest_toml(
            "toy_absolute",
            "toy_absolute_path",
            "/tmp/localcas-toy-escape.sh",
        ),
    )
    .unwrap();
    std::fs::write(
        manifests.join("e_command_dot.toml"),
        add_backend_fixture_manifest_toml("toy_dot_command", "toy_dot_path", "worker.sh")
            .replace("external_script = \"worker.sh\"", "command = [\".\"]"),
    )
    .unwrap();
    std::fs::write(
        manifests.join("f_command_control.toml"),
        add_backend_fixture_manifest_toml("toy_control_command", "toy_control_path", "worker.sh")
            .replace(
                "external_script = \"worker.sh\"",
                "command = [\"/bin/sh\", \"bad\\u0007arg\"]",
            ),
    )
    .unwrap();

    let registry = load_app_registry(&config);
    let error_files: Vec<String> = registry
        .user_errors()
        .iter()
        .map(|error| {
            error
                .file
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(
        error_files,
        vec![
            "a_bad_toml.toml",
            "b_reserved.toml",
            "c_escape.toml",
            "d_absolute.toml",
            "e_command_dot.toml",
            "f_command_control.toml"
        ]
    );
    let errors = registry.user_errors();
    assert!(
        errors[0].errors[0].message.contains("malformed TOML"),
        "{:?}",
        errors[0]
    );
    assert!(errors[1]
        .errors
        .iter()
        .any(|error| error.path == "backend.id"
            && error.message.contains("reserved by a built-in manifest")));
    assert!(errors[2]
        .errors
        .iter()
        .any(|error| error.path == "worker.external_script"
            && error.message.contains("current, parent, or root")));
    assert!(errors[3]
        .errors
        .iter()
        .any(|error| error.path == "worker.external_script"
            && error.message.contains("must be a relative path")));
    assert!(errors[4]
        .errors
        .iter()
        .any(|error| error.path == "worker.command[0]"
            && error.message.contains("must not be `.` or `..`")));
    assert!(errors[5]
        .errors
        .iter()
        .any(|error| error.path == "worker.command[1]"
            && error.message.contains("without control characters")));
    assert_eq!(
        registry.len(),
        8,
        "valid builtins and fixture remain loaded"
    );
    assert!(registry
        .get(BackendId::custom("toy_fixture").unwrap())
        .is_some());
    for rejected in [
        "toy_escape",
        "toy_absolute",
        "toy_dot_command",
        "toy_control_command",
    ] {
        assert!(registry.get(BackendId::custom(rejected).unwrap()).is_none());
    }

    // Runtime path checks reject a symlink escape and a non-executable script
    // before launching anything.
    let outside = dir.join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    let marker = outside.join("executed");
    let outside_script = outside.join("escape.sh");
    std::fs::write(
        &outside_script,
        format!("#!/bin/sh\ntouch '{}'\n", marker.display()),
    )
    .unwrap();
    let mut permissions = std::fs::metadata(&outside_script).unwrap().permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&outside_script, permissions).unwrap();

    let runtime_config = dir.join("runtime-config");
    let runtime_manifests = runtime_config.join("manifests");
    std::fs::create_dir_all(&runtime_manifests).unwrap();
    std::os::unix::fs::symlink(&outside_script, runtime_manifests.join("linked.sh")).unwrap();
    std::fs::write(
        runtime_manifests.join("toy_symlink.toml"),
        add_backend_fixture_manifest_toml("toy_symlink", "toy_symlink_path", "linked.sh"),
    )
    .unwrap();
    std::fs::write(runtime_manifests.join("nonexec.sh"), "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::write(
        runtime_manifests.join("toy_nonexec.toml"),
        add_backend_fixture_manifest_toml("toy_nonexec", "toy_nonexec_path", "nonexec.sh"),
    )
    .unwrap();
    let runtime_registry = load_app_registry(&runtime_config);
    assert!(runtime_registry.user_errors().is_empty());

    let symlink = spawn_manifest_backend(
        &runtime_registry,
        BackendId::custom("toy_symlink").unwrap(),
        &BTreeMap::new(),
        dir.join("plots"),
        Arc::new(|| {}),
    );
    match symlink
        .events()
        .recv_timeout(Duration::from_secs(2))
        .expect("symlink rejection status")
    {
        BackendEvent::Status(BackendStatus::Error(message)) => {
            assert!(
                message.contains("escapes the manifest directory"),
                "{message}"
            );
        }
        other => panic!("unexpected symlink event: {other:?}"),
    }
    assert!(!marker.exists(), "outside script must never execute");

    let nonexec = spawn_manifest_backend(
        &runtime_registry,
        BackendId::custom("toy_nonexec").unwrap(),
        &BTreeMap::new(),
        dir.join("plots"),
        Arc::new(|| {}),
    );
    match nonexec
        .events()
        .recv_timeout(Duration::from_secs(2))
        .expect("non-executable rejection status")
    {
        BackendEvent::Status(BackendStatus::Error(message)) => {
            assert!(message.contains("not executable"), "{message}");
        }
        other => panic!("unexpected non-executable event: {other:?}"),
    }

    let _ = std::fs::remove_dir_all(&dir);
}

fn wait_for_app_discovery(app: &mut LocalCasApp) {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        app.poll_discovery();
        if !app.discovery.has_in_flight() {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "discovery did not settle within timeout"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

type DiscoveryCallLog = std::sync::Mutex<Vec<(BackendId, Option<String>)>>;

fn recording_discovery_probe(calls: &Arc<DiscoveryCallLog>) -> DiscoveryProbe {
    let calls = calls.clone();
    Arc::new(move |id, override_exe| {
        calls.lock().unwrap().push((id, override_exe.clone()));
        let suffix = override_exe
            .as_deref()
            .map(|value| format!("@{value}"))
            .unwrap_or_else(|| "@auto".to_string());
        Ok(crate::cas::ManifestProbe {
            version: Some(format!("{} probe{suffix}", id.display_name())),
            detail: Some(format!("detail for {}", id.as_str())),
        })
    })
}

#[test]
fn discovery_startup_probes_all_registered_backends_and_polls_results() {
    use std::sync::{Arc, Mutex};

    let ctx = egui::Context::default();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let probe = recording_discovery_probe(&calls);
    let mut app = LocalCasApp::test_app_with_probe(&ctx, probe);

    // Requests start immediately in Checking state for every registered id.
    for manifest in app.registry.manifests() {
        let id = manifest.backend_id().unwrap();
        assert_eq!(
            app.discovery.availability(id, None),
            BackendAvailability::Checking
        );
    }
    assert_eq!(app.discovery.generation(), 1);

    wait_for_app_discovery(&mut app);
    let mut recorded = calls.lock().unwrap().clone();
    recorded.sort_by_key(|(id, _)| *id);
    let mut expected_ids: Vec<BackendId> = app
        .registry
        .manifests()
        .into_iter()
        .filter_map(|manifest| manifest.backend_id())
        .collect();
    expected_ids.sort();
    assert_eq!(
        recorded,
        expected_ids
            .into_iter()
            .map(|id| (id, None))
            .collect::<Vec<_>>()
    );
    assert_eq!(app.discovery.generation(), 1);
    assert_eq!(
        app.availability_for(BackendId::SymPy, None),
        BackendAvailability::Available {
            version: Some("SymPy probe@auto".to_string()),
            detail: Some("detail for sympy".to_string()),
        }
    );
    // The active backend overlays live status (Starting here), not probe cache.
    assert_eq!(
        app.availability_for(BackendId::Sage, None),
        BackendAvailability::Checking
    );
}

#[test]
fn opening_settings_refreshes_discovery_with_current_overrides() {
    use std::sync::{Arc, Mutex};

    let ctx = egui::Context::default();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let probe = recording_discovery_probe(&calls);
    let mut app = LocalCasApp::test_app_with_probe(&ctx, probe);
    wait_for_app_discovery(&mut app);
    assert_eq!(calls.lock().unwrap().len(), app.registry.len());

    app.settings
        .set_override("sage_python", Some("/saved/sage-python"));
    app.settings
        .set_override("maxima_path", Some("/saved/maxima"));
    app.open_settings(&ctx);
    assert_eq!(app.discovery.generation(), 2);
    wait_for_app_discovery(&mut app);

    let recorded = calls.lock().unwrap().clone();
    let refreshed = &recorded[app.registry.len()..];
    let mut refreshed_sorted = refreshed.to_vec();
    refreshed_sorted.sort_by_key(|(id, _)| *id);
    let by_id = |id: BackendId| {
        refreshed_sorted
            .iter()
            .find(|(recorded_id, _)| *recorded_id == id)
            .map(|(_, override_exe)| override_exe.clone())
            .unwrap()
    };
    assert_eq!(
        by_id(BackendId::Sage),
        Some("/saved/sage-python".to_string())
    );
    assert_eq!(by_id(BackendId::Maxima), Some("/saved/maxima".to_string()));
    assert_eq!(by_id(BackendId::SymPy), None);
    assert_eq!(by_id(BackendId::Qalculate), None);
    assert_eq!(by_id(BackendId::PariGp), None);
    assert_eq!(
        app.availability_for(BackendId::Maxima, Some("/saved/maxima")),
        BackendAvailability::Available {
            version: Some("Maxima probe@/saved/maxima".to_string()),
            detail: Some("detail for maxima".to_string()),
        }
    );
}

#[test]
fn override_edit_invalidates_discovery_and_refresh_uses_new_override() {
    use std::sync::{Arc, Mutex};

    let ctx = egui::Context::default();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let probe = recording_discovery_probe(&calls);
    let mut app = LocalCasApp::test_app_with_probe(&ctx, probe);
    wait_for_app_discovery(&mut app);
    assert_eq!(
        app.availability_for(BackendId::SymPy, None),
        BackendAvailability::Available {
            version: Some("SymPy probe@auto".to_string()),
            detail: Some("detail for sympy".to_string()),
        }
    );

    app.open_settings(&ctx);
    wait_for_app_discovery(&mut app);
    let calls_after_open = calls.lock().unwrap().len();

    let size = egui::vec2(1000.0, 1000.0);
    let render_settings = |app: &mut LocalCasApp, events: Vec<egui::Event>| {
        let output = ctx.run_ui(raw_input(size, events), |ui| {
            app.settings_dialog_ui(ui.ctx());
        });
        let texts = rendered_texts(&output);
        output.drop_without_applying_deltas();
        texts
    };
    let _ = render_settings(&mut app, vec![]);
    let editor_id = egui::Id::unique(("localcas_backend_override", "sympy"));
    ctx.memory_mut(|memory| memory.request_focus(editor_id));
    let _ = render_settings(&mut app, vec![]);
    let _ = render_settings(&mut app, vec![egui::Event::Text("/new/sympy".to_string())]);
    assert_eq!(
        app.settings_overrides
            .get("sympy_python")
            .map(String::as_str),
        Some("/new/sympy")
    );
    // Editing the draft invalidates the old key without launching a probe.
    assert_eq!(
        app.availability_for(BackendId::SymPy, Some("/new/sympy")),
        BackendAvailability::Unknown
    );
    assert_eq!(calls.lock().unwrap().len(), calls_after_open);
    wait_for_app_discovery(&mut app);

    // Refresh bumps generation and probes the new draft override.
    let generation_before = app.discovery.generation();
    app.refresh_discovery();
    assert_eq!(app.discovery.generation(), generation_before + 1);
    wait_for_app_discovery(&mut app);
    let recorded = calls.lock().unwrap().clone();
    assert!(recorded.iter().any(|(id, override_exe)| {
        *id == BackendId::SymPy && override_exe.as_deref() == Some("/new/sympy")
    }));
    assert_eq!(
        app.availability_for(BackendId::SymPy, Some("/new/sympy")),
        BackendAvailability::Available {
            version: Some("SymPy probe@/new/sympy".to_string()),
            detail: Some("detail for sympy".to_string()),
        }
    );
}

#[test]
fn active_backend_live_status_overlay_and_unknown_id_fallback() {
    use std::sync::{Arc, Mutex};

    let ctx = egui::Context::default();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let probe = recording_discovery_probe(&calls);
    let mut app = LocalCasApp::test_app_with_probe(&ctx, probe);
    wait_for_app_discovery(&mut app);

    app.status = BackendStatus::Starting;
    assert_eq!(
        app.availability_for(BackendId::Sage, None),
        BackendAvailability::Checking
    );
    app.status = BackendStatus::Restarting;
    assert_eq!(
        app.availability_for(BackendId::Sage, None),
        BackendAvailability::Checking
    );
    app.status = BackendStatus::Ready {
        version: "11.1".to_string(),
    };
    assert_eq!(
        app.availability_for(BackendId::Sage, None),
        BackendAvailability::Available {
            version: Some("11.1".to_string()),
            detail: None,
        }
    );
    app.status = BackendStatus::Error("worker boom".to_string());
    assert_eq!(
        app.availability_for(BackendId::Sage, None),
        BackendAvailability::Unavailable {
            message: "worker boom".to_string(),
        }
    );

    // A differing draft override uses discovery cache instead of live status.
    assert_eq!(
        app.availability_for(BackendId::Sage, Some("/draft/sage")),
        BackendAvailability::Unknown
    );
    // Draft comparison trims and matches saved override, so live status wins.
    app.settings
        .set_override("sage_python", Some("/saved/sage"));
    assert_eq!(
        app.availability_for(BackendId::Sage, Some("  /saved/sage  ")),
        BackendAvailability::Unavailable {
            message: "worker boom".to_string(),
        }
    );

    // Non-active backends come from the discovery cache.
    assert_eq!(
        app.availability_for(BackendId::SymPy, None),
        BackendAvailability::Available {
            version: Some("SymPy probe@auto".to_string()),
            detail: Some("detail for sympy".to_string()),
        }
    );

    // Unknown custom ids fail cleanly without probing.
    let missing = BackendId::from_stable_id("unknown_manifest").unwrap();
    assert_eq!(
        app.availability_for(missing, None),
        BackendAvailability::Unavailable {
            message: super::manifest_unavailable_message(missing),
        }
    );
    let production_probe = production_discovery_probe(Arc::new(
        BackendRegistry::builtins().expect("builtin registry"),
    ));
    let err = production_probe(missing, None).expect_err("missing manifest probe error");
    assert!(err.contains("backend `unknown_manifest` is not available in loaded manifests"));
}

#[test]
fn refresh_never_spawns_workers_or_mutates_history_and_selection() {
    use std::sync::{Arc, Mutex};

    let ctx = egui::Context::default();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let probe = recording_discovery_probe(&calls);
    let mut app = LocalCasApp::test_app_with_probe(&ctx, probe);
    wait_for_app_discovery(&mut app);

    let spawns: Arc<Mutex<Vec<BackendId>>> = Arc::new(Mutex::new(Vec::new()));
    let spawns_clone = spawns.clone();
    app.backend_factory = Arc::new(
        move |id: BackendId, _overrides: &BTreeMap<String, String>| {
            spawns_clone.lock().unwrap().push(id);
            BackendHandle::fake(crate::cas::fake::FakeConfig::new(id)).0
        },
    );
    app.session.entries.clear();
    app.session.selected = None;

    app.open_settings(&ctx);
    wait_for_app_discovery(&mut app);
    app.refresh_discovery();
    wait_for_app_discovery(&mut app);

    assert!(spawns.lock().unwrap().is_empty());
    assert_eq!(app.active_backend, BackendId::Sage);
    assert_eq!(app.bridge.id(), BackendId::Sage);
    assert!(app.session.entries.is_empty());
    assert_eq!(app.session.selected, None);
    assert_eq!(app.settings.backend, BackendId::Sage);
    assert_eq!(calls.lock().unwrap().len(), app.registry.len() * 3);
}

#[test]
fn settings_dropdown_lists_builtins_and_custom_manifest_with_statuses() {
    use crate::cas::ManifestProbe;
    use std::sync::{Arc, Mutex};

    let ctx = egui::Context::default();
    let dir = test_output_dir("settings-dropdown-population");
    let config = dir.join("config");
    write_user_manifest(&config, "toy_cas.toml", &custom_manifest_toml());
    let registry = load_app_registry(&config);
    let calls = Arc::new(Mutex::new(Vec::new()));
    let calls_probe = calls.clone();
    let probe: DiscoveryProbe = Arc::new(move |id, override_exe| {
        calls_probe.lock().unwrap().push((id, override_exe));
        match id {
            BackendId::Sage => Ok(ManifestProbe {
                version: Some("SageMath 10.10".to_string()),
                detail: Some("sage probe detail".to_string()),
            }),
            BackendId::SymPy => Ok(ManifestProbe {
                version: Some("SymPy 1.14.0".to_string()),
                detail: Some("sympy probe detail".to_string()),
            }),
            BackendId::Maxima => Ok(ManifestProbe {
                version: None,
                detail: Some("Maxima Python probe detail".to_string()),
            }),
            BackendId::Qalculate => Ok(ManifestProbe {
                version: Some("Qalculate! 5.13.1".to_string()),
                detail: Some("qalculate probe detail".to_string()),
            }),
            BackendId::PariGp => Err("failed to find PARI/GP: install pari-gp".to_string()),
            BackendId::Custom("octave") => Ok(ManifestProbe {
                version: Some("GNU Octave 11.3.0".to_string()),
                detail: Some("octave probe detail".to_string()),
            }),
            BackendId::Custom("julia") => Ok(ManifestProbe {
                version: Some("Julia 1.12.3".to_string()),
                detail: Some("julia probe detail".to_string()),
            }),
            _ => Ok(ManifestProbe {
                version: Some("Toy CAS 2.5".to_string()),
                detail: Some("toy probe detail".to_string()),
            }),
        }
    });
    let mut app = LocalCasApp::test_app_with_probe(&ctx, probe);
    app.config_dir = config.clone();
    app.registry = registry;
    app.browser
        .set_active_manifest(app.registry.get(BackendId::Sage).unwrap());
    app.refresh_discovery();
    wait_for_app_discovery(&mut app);
    // The active backend row uses live worker status, not the probe cache.
    app.status = BackendStatus::Ready {
        version: "SageMath 10.11".to_string(),
    };

    let size = egui::vec2(1000.0, 1000.0);
    app.open_settings(&ctx);
    wait_for_app_discovery(&mut app);
    let texts = open_backend_dropdown(&ctx, &mut app, size);
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    for expected in [
        "SageMath (default) — SageMath 10.11",
        "SymPy — SymPy 1.14.0",
        "Maxima — Available",
        "Qalculate! — Qalculate! 5.13.1",
        "PARI/GP — Unavailable",
        "GNU Octave — GNU Octave 11.3.0",
        "Julia — Julia 1.12.3",
        "Toy CAS — Toy CAS 2.5",
    ] {
        assert!(
            all.contains(&expected),
            "dropdown missing option {expected:?}; texts: {all:?}"
        );
    }
    let position = |label: &str| {
        all.iter()
            .position(|text| text.starts_with(label))
            .unwrap_or_else(|| panic!("missing dropdown option {label:?}; texts: {all:?}"))
    };
    assert!(position("SageMath (default)") < position("SymPy"));
    assert!(position("SymPy") < position("Maxima"));
    assert!(position("Maxima") < position("Qalculate!"));
    assert!(position("Qalculate!") < position("PARI/GP"));
    assert!(position("PARI/GP") < position("GNU Octave"));
    assert!(position("GNU Octave") < position("Julia"));
    assert!(position("Julia") < position("Toy CAS"));
    assert!(
        texts.iter().any(|(text, _)| text == "SageMath 10.11"),
        "selected active availability detail line missing: {all:?}"
    );
    assert!(
        calls
            .lock()
            .unwrap()
            .iter()
            .any(|(id, _)| *id == BackendId::custom("toy_cas").unwrap()),
        "custom manifest backend must be discovered with the registry entries"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_refresh_button_reprobes_and_updates_versions_and_errors() {
    use crate::cas::ManifestProbe;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    let ctx = egui::Context::default();
    let counts: Arc<Mutex<HashMap<BackendId, usize>>> = Arc::new(Mutex::new(HashMap::new()));
    let counts_probe = counts.clone();
    let probe: DiscoveryProbe = Arc::new(move |id, _override_exe| {
        let mut counts = counts_probe.lock().unwrap();
        let count = counts.entry(id).or_insert(0);
        let call = *count;
        *count += 1;
        match (id, call) {
            (BackendId::Maxima, 0..=1) => Ok(ManifestProbe {
                version: Some("Maxima 5.50.0".to_string()),
                detail: Some("old Maxima".to_string()),
            }),
            (BackendId::Maxima, _) => Ok(ManifestProbe {
                version: Some("Maxima 5.60.0".to_string()),
                detail: Some("new Maxima".to_string()),
            }),
            (BackendId::Qalculate, 0..=1) => Ok(ManifestProbe {
                version: Some("Qalculate! 5.13.1".to_string()),
                detail: Some("old Qalculate!".to_string()),
            }),
            (BackendId::Qalculate, _) => {
                Err("Qalculate! disappeared after refresh: install qalc".to_string())
            }
            _ => Ok(ManifestProbe {
                version: Some(format!("{} ready", id.display_name())),
                detail: Some(format!("detail for {}", id.as_str())),
            }),
        }
    });
    let mut app = LocalCasApp::test_app_with_probe(&ctx, probe);
    wait_for_app_discovery(&mut app);
    app.status = BackendStatus::Ready {
        version: "SageMath 10.10".to_string(),
    };
    assert_eq!(
        app.availability_for(BackendId::Maxima, None),
        BackendAvailability::Available {
            version: Some("Maxima 5.50.0".to_string()),
            detail: Some("old Maxima".to_string()),
        }
    );
    assert_eq!(app.discovery.generation(), 1);
    let total_calls = |counts: &Arc<Mutex<HashMap<BackendId, usize>>>| -> usize {
        counts.lock().unwrap().values().sum()
    };
    assert_eq!(total_calls(&counts), app.registry.len());

    // Opening Settings probes again while keeping the startup results.
    app.open_settings(&ctx);
    wait_for_app_discovery(&mut app);
    assert_eq!(app.discovery.generation(), 2);
    assert_eq!(total_calls(&counts), app.registry.len() * 2);
    assert_eq!(
        app.availability_for(BackendId::Maxima, None),
        BackendAvailability::Available {
            version: Some("Maxima 5.50.0".to_string()),
            detail: Some("old Maxima".to_string()),
        }
    );

    let size = egui::vec2(1000.0, 1000.0);
    let _ = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let texts = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let refresh_pos = button_center(&texts, "Refresh");
    for events in click_positions(egui::PointerButton::Primary, refresh_pos) {
        let _ = render_settings_dialog(&ctx, &mut app, size, events);
    }
    assert_eq!(app.discovery.generation(), 3);
    wait_for_app_discovery(&mut app);
    assert_eq!(total_calls(&counts), app.registry.len() * 3);

    let texts = open_backend_dropdown(&ctx, &mut app, size);
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    assert!(
        all.contains(&"Maxima — Maxima 5.60.0"),
        "refreshed Maxima status missing: {all:?}"
    );
    assert!(
        all.contains(&"Qalculate! — Unavailable"),
        "refreshed Qalculate! error missing: {all:?}"
    );
}

#[test]
fn settings_override_edit_invalidates_and_refresh_button_probes_new_override() {
    use std::sync::{Arc, Mutex};

    let ctx = egui::Context::default();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let probe = recording_discovery_probe(&calls);
    let mut app = LocalCasApp::test_app_with_probe(&ctx, probe);
    wait_for_app_discovery(&mut app);
    app.status = BackendStatus::Ready {
        version: "SageMath 10.10".to_string(),
    };
    app.open_settings(&ctx);
    wait_for_app_discovery(&mut app);
    let size = egui::vec2(1000.0, 1000.0);

    let _ = select_backend_option(&ctx, &mut app, size, "SymPy");
    assert_eq!(app.settings_backend, BackendId::SymPy);
    let calls_after_open = calls.lock().unwrap().len();

    let _ = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let editor_id = egui::Id::unique(("localcas_backend_override", "sympy"));
    ctx.memory_mut(|memory| memory.request_focus(editor_id));
    let _ = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let _ = render_settings_dialog(
        &ctx,
        &mut app,
        size,
        vec![egui::Event::Text("/new/sympy".to_string())],
    );
    assert_eq!(
        app.settings_overrides
            .get("sympy_python")
            .map(String::as_str),
        Some("/new/sympy")
    );
    assert_eq!(
        app.availability_for(BackendId::SymPy, Some("/new/sympy")),
        BackendAvailability::Unknown
    );
    assert_eq!(
        calls.lock().unwrap().len(),
        calls_after_open,
        "editing an override must not spawn a probe per keystroke"
    );
    let _ = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let texts = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    assert!(
        all.contains(&"SymPy — Checking…"),
        "edited override should show stale/checking status: {all:?}"
    );
    assert!(
        all.iter().filter(|text| **text == "Checking…").count() >= 1,
        "selected detail line should show checking: {all:?}"
    );

    let refresh_pos = button_center(&texts, "Refresh");
    for events in click_positions(egui::PointerButton::Primary, refresh_pos) {
        let _ = render_settings_dialog(&ctx, &mut app, size, events);
    }
    wait_for_app_discovery(&mut app);
    assert!(
        calls.lock().unwrap().iter().any(|(id, override_exe)| {
            *id == BackendId::SymPy && override_exe.as_deref() == Some("/new/sympy")
        }),
        "Refresh must probe the edited override"
    );
    assert_eq!(
        app.availability_for(BackendId::SymPy, Some("/new/sympy")),
        BackendAvailability::Available {
            version: Some("SymPy probe@/new/sympy".to_string()),
            detail: Some("detail for sympy".to_string()),
        }
    );
    let texts = open_backend_dropdown(&ctx, &mut app, size);
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    assert!(
        all.contains(&"SymPy — SymPy probe@/new/sympy"),
        "dropdown should show refreshed override result: {all:?}"
    );
    assert!(
        all.contains(&"SymPy probe@/new/sympy — detail for sympy"),
        "selected availability detail line should expose the probe detail: {all:?}"
    );
}

#[test]
fn settings_save_probes_changed_override_with_saved_value() {
    use std::sync::{Arc, Mutex};

    let ctx = egui::Context::default();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let probe = recording_discovery_probe(&calls);
    let mut app = LocalCasApp::test_app_with_probe(&ctx, probe);
    wait_for_app_discovery(&mut app);
    app.open_settings(&ctx);
    wait_for_app_discovery(&mut app);
    let size = egui::vec2(1000.0, 1000.0);

    let _ = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let _ = render_settings_dialog(&ctx, &mut app, size, vec![]);
    app.settings_overrides
        .insert("sympy_python".to_string(), "/saved/sympy".to_string());
    let generation_before = app.discovery.generation();
    let texts = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let save_pos = button_center(&texts, "Save");
    for events in click_positions(egui::PointerButton::Primary, save_pos) {
        let _ = render_settings_dialog(&ctx, &mut app, size, events);
    }
    assert!(!app.settings_open);
    assert_eq!(
        app.settings.effective_override("sympy_python").as_deref(),
        Some("/saved/sympy")
    );
    assert_eq!(
        app.settings_overrides
            .get("sympy_python")
            .map(String::as_str),
        Some("/saved/sympy")
    );
    assert_eq!(app.discovery.generation(), generation_before + 1);
    wait_for_app_discovery(&mut app);
    assert!(
        calls.lock().unwrap().iter().any(|(id, override_exe)| {
            *id == BackendId::SymPy && override_exe.as_deref() == Some("/saved/sympy")
        }),
        "Save must probe the saved override"
    );
    assert_eq!(
        app.availability_for(BackendId::SymPy, Some("/saved/sympy")),
        BackendAvailability::Available {
            version: Some("SymPy probe@/saved/sympy".to_string()),
            detail: Some("detail for sympy".to_string()),
        }
    );
}

#[test]
fn settings_unavailable_backend_is_selectable_shows_detail_and_tooltip() {
    use crate::cas::ManifestProbe;
    use std::sync::Arc;

    let ctx = egui::Context::default();
    ctx.all_styles_mut(|style| {
        style.interaction.tooltip_delay = 0.0;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let message =
        "failed to find Maxima: install maxima or set the Maxima executable override in Settings";
    let probe: DiscoveryProbe = Arc::new(move |id, _override_exe| match id {
        BackendId::Maxima => Err(message.to_string()),
        _ => Ok(ManifestProbe {
            version: Some(format!("{} 1.0", id.display_name())),
            detail: Some(format!("detail for {}", id.as_str())),
        }),
    });
    let mut app = LocalCasApp::test_app_with_probe(&ctx, probe);
    wait_for_app_discovery(&mut app);
    app.status = BackendStatus::Ready {
        version: "SageMath 10.10".to_string(),
    };
    let spawns: Arc<std::sync::Mutex<Vec<BackendId>>> = Arc::new(std::sync::Mutex::new(Vec::new()));
    let spawns_factory = spawns.clone();
    app.backend_factory = Arc::new(move |id, _overrides| {
        spawns_factory.lock().unwrap().push(id);
        BackendHandle::fake(crate::cas::fake::FakeConfig::new(id)).0
    });
    app.open_settings(&ctx);
    wait_for_app_discovery(&mut app);
    let size = egui::vec2(1000.0, 1000.0);
    let texts = open_backend_dropdown(&ctx, &mut app, size);
    let option = find_backend_option(&texts, "Maxima").expect("Maxima option");
    assert_eq!(option.0, "Maxima — Unavailable");

    // Hovering the unavailable option exposes the full actionable message.
    let mut hovered = Vec::new();
    for _ in 0..4 {
        let frame = render_settings_dialog(
            &ctx,
            &mut app,
            size,
            vec![egui::Event::PointerMoved(option.1.center())],
        );
        hovered.extend(frame.into_iter().map(|(text, _)| text));
    }
    assert!(
        hovered.iter().any(|text| text.contains(message)),
        "unavailable option tooltip missing full error: {hovered:?}"
    );

    // Unavailable options remain selectable and update only the draft.
    for events in click_positions(egui::PointerButton::Primary, option.1.center()) {
        let _ = render_settings_dialog(&ctx, &mut app, size, events);
    }
    assert_eq!(app.settings_backend, BackendId::Maxima);
    assert_eq!(app.settings.backend, BackendId::Sage);
    assert_eq!(app.active_backend, BackendId::Sage);
    assert_eq!(app.bridge.id(), BackendId::Sage);
    assert!(spawns.lock().unwrap().is_empty());
    let _ = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let texts = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    assert!(
        all.contains(&"Maxima — Unavailable"),
        "selected dropdown should show unavailable: {all:?}"
    );
    let detail = format!("Unavailable — {message}");
    assert!(
        all.contains(&detail.as_str()),
        "selected unavailable detail line missing: {all:?}"
    );
    assert!(
        all.iter()
            .any(|text| text.contains("Save switches the active backend to Maxima.")),
        "switch note missing: {all:?}"
    );
}

#[test]
fn settings_long_unavailable_error_wraps_and_reaches_detail_line() {
    use crate::cas::ManifestProbe;
    use std::sync::Arc;

    let ctx = egui::Context::default();
    let long_message = "failed to find Qalculate!: install qalculate-gtk or set the Qalculate! executable override in Settings; checked /usr/bin/qalc, /usr/local/bin/qalc, /opt/qalculate/bin/qalc, /snap/bin/qalc, and every PATH candidate without finding a usable Qalculate! interpreter";
    let message = long_message.to_string();
    let probe: DiscoveryProbe = Arc::new(move |id, _override_exe| match id {
        BackendId::Qalculate => Err(message.clone()),
        _ => Ok(ManifestProbe {
            version: Some(format!("{} 1.0", id.display_name())),
            detail: Some(format!("detail for {}", id.as_str())),
        }),
    });
    let mut app = LocalCasApp::test_app_with_probe(&ctx, probe);
    wait_for_app_discovery(&mut app);
    app.status = BackendStatus::Ready {
        version: "SageMath 10.10".to_string(),
    };
    app.open_settings(&ctx);
    wait_for_app_discovery(&mut app);
    let size = egui::vec2(720.0, 520.0);
    let texts = select_backend_option(&ctx, &mut app, size, "Qalculate!");
    let detail = format!("Unavailable — {long_message}");
    let detail_shape = texts
        .iter()
        .find(|(text, _)| text == &detail)
        .or_else(|| texts.iter().find(|(text, _)| text.contains(long_message)))
        .unwrap_or_else(|| {
            panic!(
                "long unavailable detail line missing; texts: {:?}",
                texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
            )
        });
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
    assert!(
        detail_shape.1.min.x >= screen.min.x - 0.5 && detail_shape.1.max.x <= screen.max.x + 0.5,
        "long error escaped narrow screen: {:?} vs {screen:?}",
        detail_shape.1
    );
    assert!(
        detail_shape.1.height() > 20.0,
        "long error should wrap onto multiple lines: {:?}",
        detail_shape.1
    );
}

#[test]
fn settings_dropdown_selection_changes_draft_only_until_save_preserves_history_provenance() {
    use crate::cas::fake::FakeConfig;
    use std::sync::{Arc, Mutex};

    let ctx = egui::Context::default();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let probe = recording_discovery_probe(&calls);
    let mut app = LocalCasApp::test_app_with_probe(&ctx, probe);
    wait_for_app_discovery(&mut app);
    app.status = BackendStatus::Ready {
        version: "SageMath 10.10".to_string(),
    };
    let spawns: Arc<Mutex<Vec<BackendId>>> = Arc::new(Mutex::new(Vec::new()));
    let spawns_factory = spawns.clone();
    app.backend_factory = Arc::new(move |id, _overrides| {
        spawns_factory.lock().unwrap().push(id);
        BackendHandle::fake(FakeConfig::new(id)).0
    });
    let mut sage_entry = terminal_entry(1);
    sage_entry.backend = BackendId::Sage;
    sage_entry.input = "2 + 5".to_string();
    let snapshot = Session::new(vec![sage_entry.clone()]);
    app.session = snapshot.clone();
    app.session.select(Some(1));

    app.open_settings(&ctx);
    wait_for_app_discovery(&mut app);
    let size = egui::vec2(1000.0, 1000.0);
    let texts = select_backend_option(&ctx, &mut app, size, "Maxima");
    assert_eq!(app.settings_backend, BackendId::Maxima);
    assert_eq!(app.settings.backend, BackendId::Sage);
    assert_eq!(app.active_backend, BackendId::Sage);
    assert_eq!(app.bridge.id(), BackendId::Sage);
    assert!(spawns.lock().unwrap().is_empty());
    assert_eq!(app.session.entries, snapshot.entries);
    assert_eq!(app.session.selected, Some(1));
    assert!(texts
        .iter()
        .any(|(text, _)| text.contains("Save switches the active backend to Maxima.")));
    assert!(texts
        .iter()
        .any(|(text, _)| text.contains("Maxima supports:")));

    let _ = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let texts = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let save_pos = button_center(&texts, "Save");
    for events in click_positions(egui::PointerButton::Primary, save_pos) {
        let _ = render_settings_dialog(&ctx, &mut app, size, events);
    }
    assert!(!app.settings_open);
    assert_eq!(app.settings.backend, BackendId::Maxima);
    assert_eq!(app.active_backend, BackendId::Maxima);
    assert_eq!(app.bridge.id(), BackendId::Maxima);
    assert_eq!(spawns.lock().unwrap().as_slice(), &[BackendId::Maxima]);
    assert_eq!(app.session.entries, snapshot.entries);
    assert_eq!(app.session.entries[0].backend, BackendId::Sage);
    assert_eq!(app.session.selected, Some(1));
}

#[test]
fn settings_refresh_button_never_spawns_backends_or_mutates_history() {
    use crate::cas::fake::FakeConfig;
    use std::sync::{Arc, Mutex};

    let ctx = egui::Context::default();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let probe = recording_discovery_probe(&calls);
    let mut app = LocalCasApp::test_app_with_probe(&ctx, probe);
    wait_for_app_discovery(&mut app);
    app.status = BackendStatus::Ready {
        version: "SageMath 10.10".to_string(),
    };
    let spawns: Arc<Mutex<Vec<BackendId>>> = Arc::new(Mutex::new(Vec::new()));
    let spawns_factory = spawns.clone();
    app.backend_factory = Arc::new(move |id, _overrides| {
        spawns_factory.lock().unwrap().push(id);
        BackendHandle::fake(FakeConfig::new(id)).0
    });
    let entry = terminal_entry(7);
    let snapshot = Session::new(vec![entry]);
    app.session = snapshot.clone();
    app.session.select(Some(7));

    app.open_settings(&ctx);
    wait_for_app_discovery(&mut app);
    let calls_before = calls.lock().unwrap().len();
    let generation_before = app.discovery.generation();
    let size = egui::vec2(1000.0, 1000.0);
    let _ = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let texts = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let refresh_pos = button_center(&texts, "Refresh");
    for events in click_positions(egui::PointerButton::Primary, refresh_pos) {
        let _ = render_settings_dialog(&ctx, &mut app, size, events);
    }
    assert_eq!(app.discovery.generation(), generation_before + 1);
    wait_for_app_discovery(&mut app);
    assert_eq!(
        calls.lock().unwrap().len(),
        calls_before + app.registry.len()
    );
    assert!(spawns.lock().unwrap().is_empty());
    assert_eq!(app.active_backend, BackendId::Sage);
    assert_eq!(app.bridge.id(), BackendId::Sage);
    assert_eq!(app.settings.backend, BackendId::Sage);
    assert_eq!(app.session.entries, snapshot.entries);
    assert_eq!(app.session.selected, Some(7));
}

#[test]
fn settings_unknown_custom_backend_shows_warning_selected_fallback_and_persists() {
    use crate::cas::fake::FakeConfig;
    use std::sync::{Arc, Mutex};

    let ctx = egui::Context::default();
    let dir = test_output_dir("settings-unknown-custom");
    let config = dir.join("config");
    let calls = Arc::new(Mutex::new(Vec::new()));
    let probe = recording_discovery_probe(&calls);
    let mut app = LocalCasApp::test_app_with_probe(&ctx, probe);
    wait_for_app_discovery(&mut app);
    app.config_dir = config.clone();
    let spawns: Arc<Mutex<Vec<BackendId>>> = Arc::new(Mutex::new(Vec::new()));
    let spawns_factory = spawns.clone();
    app.backend_factory = Arc::new(move |id, _overrides| {
        spawns_factory.lock().unwrap().push(id);
        BackendHandle::fake(FakeConfig::new(id)).0
    });
    let unknown = BackendId::custom("ghost_backend").unwrap();
    app.open_settings(&ctx);
    wait_for_app_discovery(&mut app);
    app.settings_backend = unknown;
    let size = egui::vec2(1000.0, 1000.0);
    let _ = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let texts = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    assert!(
        all.contains(&"ghost_backend — Unavailable"),
        "unknown custom id must show in selected fallback: {all:?}"
    );
    assert!(
        all.contains(&"Selected backend `ghost_backend` is not available in loaded manifests."),
        "unknown custom warning missing: {all:?}"
    );
    let detail = "Unavailable — backend `ghost_backend` is not available in loaded manifests; check Settings or remove it from settings.json";
    assert!(
        all.contains(&detail),
        "unknown custom actionable detail missing: {all:?}"
    );

    let dropdown = open_backend_dropdown(&ctx, &mut app, size);
    let dropdown_all: Vec<&str> = dropdown.iter().map(|(text, _)| text.as_str()).collect();
    for label in [
        "SageMath (default)",
        "SymPy",
        "Maxima",
        "Qalculate!",
        "PARI/GP",
        "GNU Octave",
        "Julia",
    ] {
        assert!(
            dropdown_all
                .iter()
                .any(|text| text.starts_with(&format!("{label} — "))),
            "known option {label:?} missing from unknown draft dropdown: {dropdown_all:?}"
        );
    }

    // Close the dropdown by clicking its selected button again, then Save
    // keeps the unknown id persisted through the clean switch path.
    let selected =
        find_backend_option(&dropdown, "ghost_backend").expect("unknown selected button");
    for events in click_positions(egui::PointerButton::Primary, selected.1.center()) {
        let _ = render_settings_dialog(&ctx, &mut app, size, events);
    }
    let _ = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let texts = render_settings_dialog(&ctx, &mut app, size, vec![]);
    let save_pos = button_center(&texts, "Save");
    for events in click_positions(egui::PointerButton::Primary, save_pos) {
        let _ = render_settings_dialog(&ctx, &mut app, size, events);
    }
    assert!(!app.settings_open);
    assert_eq!(app.settings.backend, unknown);
    assert_eq!(app.active_backend, unknown);
    assert_eq!(app.bridge.id(), unknown);
    assert_eq!(spawns.lock().unwrap().as_slice(), &[unknown]);
    assert_eq!(load_settings(&config).backend, unknown);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hidden_direct_manifest_override_is_not_passed_to_discovery_probe() {
    use crate::cas::ManifestProbe;
    use std::sync::{Arc, Mutex};

    let ctx = egui::Context::default();
    let dir = test_output_dir("hidden-direct-override-discovery");
    let config = dir.join("config");
    write_user_manifest(
        &config,
        "toy_fixture.toml",
        &add_backend_fixture_manifest_toml("toy_fixture", "toy_fixture_path", "worker.sh"),
    );
    let registry = load_app_registry(&config);
    let custom = BackendId::custom("toy_fixture").unwrap();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let calls_probe = calls.clone();
    let probe: DiscoveryProbe = Arc::new(move |id, override_exe| {
        calls_probe.lock().unwrap().push((id, override_exe));
        Ok(ManifestProbe {
            version: Some("ok 1.0".to_string()),
            detail: None,
        })
    });
    let mut app = LocalCasApp::test_app_with_probe(&ctx, probe);
    app.config_dir = config.clone();
    app.registry = registry;
    app.settings_overrides.insert(
        "toy_fixture_path".to_string(),
        "/stale/override".to_string(),
    );
    app.refresh_discovery();
    wait_for_app_discovery(&mut app);
    let recorded = calls.lock().unwrap().clone();
    assert!(
        recorded
            .iter()
            .any(|(id, override_exe)| *id == custom && override_exe.is_none()),
        "hidden direct override must not reach discovery: {recorded:?}"
    );
    assert!(
        recorded
            .iter()
            .all(|(_, override_exe)| override_exe.as_deref() != Some("/stale/override")),
        "stale hidden override leaked to discovery: {recorded:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn active_direct_manifest_ignores_stale_hidden_persisted_override_for_live_status() {
    use crate::cas::fake::FakeConfig;
    use crate::cas::ManifestProbe;
    use std::sync::Arc;

    let ctx = egui::Context::default();
    let dir = test_output_dir("active-direct-stale-override");
    let config = dir.join("config");
    write_user_manifest(
        &config,
        "toy_fixture.toml",
        &add_backend_fixture_manifest_toml("toy_fixture", "toy_fixture_path", "worker.sh"),
    );
    let registry = load_app_registry(&config);
    let custom = BackendId::custom("toy_fixture").unwrap();
    let probe: DiscoveryProbe = Arc::new(move |_id, _override_exe| {
        Ok(ManifestProbe {
            version: Some("probe 1.0".to_string()),
            detail: None,
        })
    });
    let mut app = LocalCasApp::test_app_with_probe(&ctx, probe);
    app.config_dir = config.clone();
    app.registry = registry;
    app.settings
        .set_override("toy_fixture_path", Some("/stale/override"));
    let handle = BackendHandle::fake(FakeConfig::new(custom)).0;
    app.switch_backend(custom, handle);
    app.status = BackendStatus::Ready {
        version: "live 2.0".to_string(),
    };
    assert_eq!(
        app.availability_for(custom, None),
        BackendAvailability::Available {
            version: Some("live 2.0".to_string()),
            detail: None,
        }
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_dropdown_layouts_schemes_and_narrow_remain_accessible() {
    use crate::cas::ManifestProbe;
    use std::sync::Arc;

    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            for size in [egui::vec2(1100.0, 760.0), egui::vec2(720.0, 520.0)] {
                let ctx = egui::Context::default();
                let probe: DiscoveryProbe = Arc::new(|id, _override_exe| {
                    let version = if id == BackendId::custom("octave").unwrap() {
                        "GNU Octave 11.3.0".to_string()
                    } else if id == BackendId::custom("julia").unwrap() {
                        "Julia 1.12.3".to_string()
                    } else {
                        format!("{} 1.0", id.display_name())
                    };
                    Ok(ManifestProbe {
                        version: Some(version),
                        detail: Some(format!("detail for {}", id.as_str())),
                    })
                });
                let mut app = LocalCasApp::test_app_with_probe(&ctx, probe);
                wait_for_app_discovery(&mut app);
                app.status = BackendStatus::Ready {
                    version: "SageMath 10.10".to_string(),
                };
                set_test_scheme(&ctx, &mut app, scheme_id);
                app.settings.layout = layout;
                app.open_settings(&ctx);
                wait_for_app_discovery(&mut app);
                let texts = open_backend_dropdown(&ctx, &mut app, size);
                let all: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
                for needle in [
                    "CAS backend",
                    "Refresh",
                    "SageMath (default) — SageMath 10.10",
                    "SymPy — SymPy 1.0",
                    "Maxima — Maxima 1.0",
                    "Qalculate! — Qalculate! 1.0",
                    "PARI/GP — PARI/GP 1.0",
                    "GNU Octave — GNU Octave 11.3.0",
                    "Julia — Julia 1.12.3",
                ] {
                    assert!(
                        all.contains(&needle),
                        "{scheme_id} {layout:?} {size:?}: missing {needle:?}; texts: {all:?}"
                    );
                }
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                for label in ["CAS backend", "Refresh"] {
                    let rect = texts
                        .iter()
                        .find(|(text, _)| text == label)
                        .map(|(_, rect)| *rect)
                        .unwrap_or_else(|| {
                            panic!("{scheme_id} {layout:?} {size:?}: missing {label:?}")
                        });
                    assert!(
                        rect.min.x >= screen.min.x - 0.5
                            && rect.max.x <= screen.max.x + 0.5
                            && rect.min.y >= screen.min.y - 0.5
                            && rect.max.y <= screen.max.y + 0.5,
                        "{scheme_id} {layout:?} {size:?}: {label} rect {rect:?} outside {screen:?}"
                    );
                }
            }
        }
    }
}

fn usage_test_app(ctx: &egui::Context, name: &str, now: u64) -> (LocalCasApp, PathBuf) {
    let root = test_output_dir(name);
    let mut app = LocalCasApp::test_app_in_dir(ctx, root.clone());
    app.usage_clock = Some(now);
    (app, root)
}

fn popup_row_position(app: &LocalCasApp, insert: &str) -> usize {
    let popup = app.assist_popup.as_ref().expect("open assist popup");
    popup
        .rows
        .iter()
        .position(|row| row.insert_text == insert)
        .unwrap_or_else(|| {
            panic!(
                "missing `{insert}` in popup rows {:?}",
                popup
                    .rows
                    .iter()
                    .map(|row| row.insert_text.as_str())
                    .collect::<Vec<_>>()
            )
        })
}

fn clear_assist_input_with_escape(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    layout: LayoutMode,
    size: egui::Vec2,
) {
    for _ in 0..4 {
        if app.input.is_empty() && app.assist_popup.is_none() {
            return;
        }
        let _ = render_for_layout(
            ctx,
            app,
            layout,
            size,
            vec![assist_key(egui::Key::Escape, egui::Modifiers::NONE)],
        );
    }
    assert!(app.input.is_empty(), "input did not clear: {:?}", app.input);
    assert!(app.assist_popup.is_none(), "popup did not close");
}

fn select_popup_insert_with_down(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    layout: LayoutMode,
    size: egui::Vec2,
    insert: &str,
) {
    let len = app
        .assist_popup
        .as_ref()
        .map(|popup| popup.rows.len())
        .unwrap_or(0);
    for _ in 0..len.max(1) {
        if app
            .assist_popup
            .as_ref()
            .and_then(|popup| popup.selected_row())
            .is_some_and(|row| row.insert_text == insert)
        {
            return;
        }
        let _ = render_for_layout(
            ctx,
            app,
            layout,
            size,
            vec![assist_key(egui::Key::ArrowDown, egui::Modifiers::NONE)],
        );
    }
    panic!("could not select `{insert}` in completion popup");
}

fn open_typed_completion_popup(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    layout: LayoutMode,
    size: egui::Vec2,
    typed: &str,
) {
    let _ = render_for_layout(ctx, app, layout, size, vec![assist_text(typed)]);
    assert_eq!(app.input, typed);
    assert!(
        app.assist_popup.is_none(),
        "ordinary typing `{typed}` must not auto-open a popup"
    );
    let _ = render_for_layout(ctx, app, layout, size, vec![assist_ctrl_space()]);
    assert_eq!(
        app.assist_popup.as_ref().map(|popup| popup.mode),
        Some(crate::assist::PopupMode::Completion),
        "explicit Ctrl+Space should open completion for `{typed}`"
    );
}

#[allow(clippy::too_many_arguments)]
fn accept_skeleton_at_cursor(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    layout: LayoutMode,
    size: egui::Vec2,
    input: &str,
    cursor: usize,
    expected_text: &str,
    expected_cursor: usize,
) {
    set_editor_input_at(app, input, cursor);
    let _ = render_for_layout(ctx, app, layout, size, vec![]);
    let _ = render_for_layout(ctx, app, layout, size, vec![assist_ctrl_space()]);
    assert!(
        app.assist_popup.is_some(),
        "explicit Ctrl+Space opens popup for `{input}`"
    );
    if app
        .assist_popup
        .as_ref()
        .and_then(|popup| popup.selected_row())
        .map(|row| row.insert_text.as_str())
        != Some("int")
    {
        select_popup_insert_with_down(ctx, app, layout, size, "int");
    }
    let popup = app
        .assist_popup
        .as_ref()
        .expect("explicit Ctrl+Space opens popup");
    assert_eq!(
        popup.selected_row().map(|row| row.insert_text.as_str()),
        Some("int")
    );
    let _ = render_for_layout(
        ctx,
        app,
        layout,
        size,
        vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    assert_eq!(app.input, expected_text);
    let expected = expected_char_cursor(expected_text, expected_cursor);
    assert_eq!(editor_char_cursor_state(ctx), Some(expected));
}

#[test]
fn assist_int_skeleton_tab_and_click_accept_exact_text_cursor_and_usage() {
    let now = 1_000_000;
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);
    let expected_usage = crate::assist::UsageEntry {
        count: 1,
        last_used_secs: now,
    };

    // Keyboard Ctrl+Space open and Tab acceptance at empty input.
    {
        let ctx = egui::Context::default();
        let (mut app, _root) = usage_test_app(&ctx, "assist-int-tab", now);
        warm_assist_input(&ctx, &mut app, layout, size);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
        let popup = app
            .assist_popup
            .as_ref()
            .expect("explicit Ctrl+Space popup");
        assert_eq!(
            popup.selected_row().map(|row| row.insert_text.as_str()),
            Some("int")
        );
        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
        );
        assert_eq!(app.input, "int  dx");
        assert_eq!(
            editor_char_cursor_state(&ctx),
            Some(expected_char_cursor("int  dx", 4))
        );
        assert!(app.assist_popup.is_none());
        assert!(app.session.entries.is_empty());
        assert_eq!(app.bridge.submitted_count(), 0);
        assert_eq!(
            app.usage.entries.get("command:int"),
            Some(&expected_usage),
            "Tab acceptance records usage once"
        );
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("x^2")]);
        assert_eq!(app.input, "int x^2 dx");
        assert_eq!(
            editor_char_cursor_state(&ctx),
            Some(expected_char_cursor("int x^2 dx", 7))
        );
        assert!(input_has_focus(&ctx));
        assert!(app.session.entries.is_empty());
        assert_eq!(app.bridge.submitted_count(), 0);
    }

    // Click acceptance of the same row at empty input is identical.
    {
        let ctx = egui::Context::default();
        let (mut app, _root) = usage_test_app(&ctx, "assist-int-click", now);
        warm_assist_input(&ctx, &mut app, layout, size);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
        assert_eq!(
            app.assist_popup
                .as_ref()
                .and_then(|popup| popup.selected_row())
                .map(|row| row.insert_text.as_str()),
            Some("int")
        );
        let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
        let pos = find_row_rect(&texts, "int  —").center();
        for events in click_positions(egui::PointerButton::Primary, pos) {
            let _ = render_for_layout(&ctx, &mut app, layout, size, events);
        }
        assert_eq!(app.input, "int  dx");
        assert_eq!(
            editor_char_cursor_state(&ctx),
            Some(expected_char_cursor("int  dx", 4))
        );
        assert!(app.assist_popup.is_none());
        assert_eq!(
            app.usage.entries.get("command:int"),
            Some(&expected_usage),
            "click acceptance records usage identically"
        );
        assert!(app.session.entries.is_empty());
        assert_eq!(app.bridge.submitted_count(), 0);
        let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("x^2")]);
        assert_eq!(app.input, "int x^2 dx");
        assert!(input_has_focus(&ctx));
        assert_eq!(app.bridge.submitted_count(), 0);
    }
}

#[test]
fn assist_int_skeleton_preserves_suffix_and_guards_duplicate_dx() {
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);
    for (input, cursor, expected_text, expected_cursor) in [
        ("dx", 0, "int dx", 4),
        (" dx", 0, "int  dx", 4),
        (" +1", 0, "int  dx +1", 4),
        ("dx + 1", 0, "int dx + 1", 4),
        ("int dx", 3, "int  dx", 4),
    ] {
        let ctx = egui::Context::default();
        let (mut app, _root) = usage_test_app(&ctx, "assist-int-suffix", 1_000_000);
        warm_assist_input(&ctx, &mut app, layout, size);
        accept_skeleton_at_cursor(
            &ctx,
            &mut app,
            layout,
            size,
            input,
            cursor,
            expected_text,
            expected_cursor,
        );
        assert!(app.assist_popup.is_none());
        assert!(app.session.entries.is_empty(), "`{input}` must not submit");
        assert_eq!(app.bridge.submitted_count(), 0);
    }
}

#[test]
fn assist_other_skeleton_commands_accept_via_tab() {
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);
    for (typed, command, expected_text, expected_cursor) in [
        ("d", "d/dx", "d/dx ", 5),
        ("sol", "solve", "solve(, x)", 6),
        ("pl", "plot", "plot(, x=-5..5)", 5),
    ] {
        let ctx = egui::Context::default();
        let (mut app, _root) = usage_test_app(&ctx, "assist-skeleton-tab", 1_000_000);
        warm_assist_input(&ctx, &mut app, layout, size);
        open_typed_completion_popup(&ctx, &mut app, layout, size, typed);
        assert_eq!(
            app.assist_popup
                .as_ref()
                .and_then(|popup| popup.selected_row())
                .map(|row| row.insert_text.as_str()),
            Some(command),
            "`{typed}` should select `{command}`"
        );
        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
        );
        assert_eq!(app.input, expected_text, "`{command}`");
        assert_eq!(
            editor_char_cursor_state(&ctx),
            Some(expected_char_cursor(expected_text, expected_cursor)),
            "`{command}` cursor"
        );
        assert!(app.assist_popup.is_none());
        assert!(app.session.entries.is_empty());
        assert_eq!(app.bridge.submitted_count(), 0);
    }

    // Typing into a solve skeleton lands before the existing `, x)` suffix.
    let ctx = egui::Context::default();
    let (mut app, _root) = usage_test_app(&ctx, "assist-solve-typing", 1_000_000);
    warm_assist_input(&ctx, &mut app, layout, size);
    open_typed_completion_popup(&ctx, &mut app, layout, size, "sol");
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_text("x^2 - 4 = 0")],
    );
    assert_eq!(app.input, "solve(x^2 - 4 = 0, x)");
    assert_eq!(
        editor_char_cursor_state(&ctx),
        Some(expected_char_cursor("solve(x^2 - 4 = 0, x)", 17))
    );
}

#[test]
fn assist_usage_acceptance_raises_frequency_ranking_within_tier() {
    let now = 1_000_000;
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);
    let ctx = egui::Context::default();
    let (mut app, root) = usage_test_app(&ctx, "assist-usage-frequency", now);
    app.usage
        .record_use(crate::assist::AssistKind::Function, "sin", now);
    app.usage
        .record_use(crate::assist::AssistKind::Function, "sinh", now);
    warm_assist_input(&ctx, &mut app, layout, size);

    // Equal count/recency ties stay in catalog order: sin before sinh, with
    // the common command still in its higher top-level tier.
    open_typed_completion_popup(&ctx, &mut app, layout, size, "si");
    assert!(popup_row_position(&app, "simplify") < popup_row_position(&app, "sin"));
    assert!(popup_row_position(&app, "sin") < popup_row_position(&app, "sinh"));

    // Accepting sinh once raises its frequency within the function tier.
    select_popup_insert_with_down(&ctx, &mut app, layout, size, "sinh");
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    assert_eq!(app.input, "sinh");
    assert_eq!(
        app.usage.entries.get("function:sinh"),
        Some(&crate::assist::UsageEntry {
            count: 2,
            last_used_secs: now,
        })
    );
    let path = crate::assist::usage_path_in(&root.join("config"));
    assert_eq!(crate::assist::UsageStore::load(&path), app.usage);

    clear_assist_input_with_escape(&ctx, &mut app, layout, size);
    open_typed_completion_popup(&ctx, &mut app, layout, size, "si");
    assert!(
        popup_row_position(&app, "sinh") < popup_row_position(&app, "sin"),
        "accepted usage should rank sinh ahead of sin in the same tier"
    );
    assert!(
        popup_row_position(&app, "simplify") < popup_row_position(&app, "sinh"),
        "usage must not cross the top-level common-command tier"
    );

    // A second acceptance raises frequency again without duplicating rows.
    select_popup_insert_with_down(&ctx, &mut app, layout, size, "sinh");
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    assert_eq!(
        app.usage.entries.get("function:sinh"),
        Some(&crate::assist::UsageEntry {
            count: 3,
            last_used_secs: now,
        })
    );
    clear_assist_input_with_escape(&ctx, &mut app, layout, size);
    open_typed_completion_popup(&ctx, &mut app, layout, size, "si");
    assert!(popup_row_position(&app, "sinh") < popup_row_position(&app, "sin"));
    assert_eq!(
        app.assist_popup
            .as_ref()
            .unwrap()
            .rows
            .iter()
            .filter(|row| row.insert_text == "sinh")
            .count(),
        1
    );
    assert_eq!(app.bridge.submitted_count(), 0);
    assert!(app.session.entries.is_empty());
}

#[test]
fn assist_usage_recency_ranks_recent_then_decays_to_deterministic_tie() {
    let day = 86_400u64;
    let now = 10_000_000u64;
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);
    let ctx = egui::Context::default();
    let (mut app, _root) = usage_test_app(&ctx, "assist-usage-recency", now);
    app.usage.entries.insert(
        crate::assist::usage_key(crate::assist::AssistKind::Function, "sin"),
        crate::assist::UsageEntry {
            count: 1,
            last_used_secs: now - 40 * day,
        },
    );
    app.usage.entries.insert(
        crate::assist::usage_key(crate::assist::AssistKind::Function, "sinh"),
        crate::assist::UsageEntry {
            count: 1,
            last_used_secs: now,
        },
    );
    warm_assist_input(&ctx, &mut app, layout, size);
    open_typed_completion_popup(&ctx, &mut app, layout, size, "si");
    assert!(
        popup_row_position(&app, "sinh") < popup_row_position(&app, "sin"),
        "recent equal-count use ranks first"
    );

    // After enough decay both entries fall into the 0 recency bucket, leaving
    // equal scores and the deterministic catalog fallback (sin before sinh).
    clear_assist_input_with_escape(&ctx, &mut app, layout, size);
    app.usage_clock = Some(now + 40 * day);
    open_typed_completion_popup(&ctx, &mut app, layout, size, "si");
    assert!(popup_row_position(&app, "sin") < popup_row_position(&app, "sinh"));
    let first = app
        .assist_popup
        .as_ref()
        .unwrap()
        .rows
        .iter()
        .map(|row| row.insert_text.clone())
        .collect::<Vec<_>>();
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
    let second = app
        .assist_popup
        .as_ref()
        .unwrap()
        .rows
        .iter()
        .map(|row| row.insert_text.clone())
        .collect::<Vec<_>>();
    assert_eq!(first, second, "decayed tie order is deterministic");
}

#[test]
fn assist_context_tiers_still_win_over_usage() {
    let now = 5_000_000;
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);
    let ctx = egui::Context::default();
    let (mut app, _root) = usage_test_app(&ctx, "assist-usage-context", now);
    for (kind, text) in [
        (crate::assist::AssistKind::Command, "int"),
        (crate::assist::AssistKind::Command, "simplify"),
        (crate::assist::AssistKind::Function, "mean"),
        (crate::assist::AssistKind::Function, "sin"),
        (crate::assist::AssistKind::Unit, "m"),
        (crate::assist::AssistKind::Constant, "pi"),
    ] {
        app.usage.entries.insert(
            crate::assist::usage_key(kind, text),
            crate::assist::UsageEntry {
                count: 100,
                last_used_secs: now,
            },
        );
    }
    warm_assist_input(&ctx, &mut app, layout, size);

    // Unit position: unit rows stay ahead of heavily used functions.
    set_editor_input_at(&mut app, "9.81 m", "9.81 m".len());
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
    assert!(app.assist_popup.is_none());
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
    assert_eq!(
        app.assist_popup.as_ref().map(|popup| popup.mode),
        Some(crate::assist::PopupMode::Completion)
    );
    assert!(
        popup_row_position(&app, "m") < popup_row_position(&app, "mean"),
        "unit position must keep units ahead of boosted functions"
    );
    assert_eq!(
        app.assist_popup
            .as_ref()
            .unwrap()
            .rows
            .first()
            .map(|row| row.kind),
        Some(crate::assist::AssistKind::Unit)
    );
    clear_assist_input_with_escape(&ctx, &mut app, layout, size);

    // `#` constants picker keeps its dedicated mode/catalog order and never
    // mixes completions or reorders by usage.
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("#")]);
    let popup = app.assist_popup.as_ref().expect("# constants popup");
    assert_eq!(popup.mode, crate::assist::PopupMode::Constants);
    assert!(popup
        .rows
        .iter()
        .all(|row| row.kind == crate::assist::AssistKind::Constant));
    assert!(!popup.rows.iter().any(|row| row.insert_text == "mean"));
    assert!(!popup.rows.iter().any(|row| row.insert_text == "int"));
    clear_assist_input_with_escape(&ctx, &mut app, layout, size);

    // After an operator: expression rows outrank boosted commands.
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("x + ")]);
    assert!(
        app.assist_popup.is_none(),
        "ordinary typing must not auto-open"
    );
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
    assert!(
        popup_row_position(&app, "mean") < popup_row_position(&app, "int"),
        "after-operator expression tier beats boosted command"
    );
    assert!(popup_row_position(&app, "pi") < popup_row_position(&app, "int"));
    assert!(popup_row_position(&app, "m") < popup_row_position(&app, "int"));
    clear_assist_input_with_escape(&ctx, &mut app, layout, size);

    // Inside a call: argument values/functions outrank boosted commands.
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("sin(")]);
    assert!(
        app.assist_popup.is_none(),
        "ordinary call typing must not auto-open"
    );
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
    assert!(
        popup_row_position(&app, "pi") < popup_row_position(&app, "mean"),
        "call arguments prioritize constants over functions"
    );
    assert!(
        popup_row_position(&app, "mean") < popup_row_position(&app, "int"),
        "call arguments prioritize functions over commands"
    );
    assert!(popup_row_position(&app, "m") < popup_row_position(&app, "int"));
    assert_eq!(app.bridge.submitted_count(), 0);
    assert!(app.session.entries.is_empty());
}

#[test]
fn assist_capability_filtering_reacts_to_backend_switch_and_restores_on_sage() {
    use crate::cas::fake::FakeConfig;

    let now = 2_000_000;
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);
    let ctx = egui::Context::default();
    let (mut app, _root) = usage_test_app(&ctx, "assist-usage-backend-switch", now);
    for (kind, text) in [
        (crate::assist::AssistKind::Command, "int"),
        (crate::assist::AssistKind::Command, "d/dx"),
        (crate::assist::AssistKind::Command, "solve"),
        (crate::assist::AssistKind::Command, "simplify"),
        (crate::assist::AssistKind::Command, "plot"),
        (crate::assist::AssistKind::Function, "mean"),
        (crate::assist::AssistKind::Function, "normal"),
        (crate::assist::AssistKind::Function, "laplace"),
        (crate::assist::AssistKind::Unit, "m"),
    ] {
        app.usage.entries.insert(
            crate::assist::usage_key(kind, text),
            crate::assist::UsageEntry {
                count: 100,
                last_used_secs: now,
            },
        );
    }
    warm_assist_input(&ctx, &mut app, layout, size);
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
    assert!(app.assist_popup.is_some());
    for visible in ["int", "d/dx", "solve", "simplify", "plot", "mean", "m"] {
        popup_row_position(&app, visible);
    }

    let cases = [
        (
            BackendId::custom("octave").unwrap(),
            FakeConfig::octave(),
            vec![
                "int", "d/dx", "solve", "simplify", "plot", "sage:", "mean", "normal", "laplace",
                "steps", "m", "unit",
            ],
            vec!["sin", "det", "dot"],
        ),
        (
            BackendId::SymPy,
            FakeConfig::sympy(),
            vec![
                "plot", "sage:", "laplace", "steps", "mean", "normal", "m", "unit",
            ],
            vec!["int", "d/dx", "solve", "simplify", "sin", "pi", "det"],
        ),
    ];
    for (backend, config, disabled, supported) in cases {
        let handle = BackendHandle::fake(config).0;
        app.switch_backend(backend, handle);
        let popup = app
            .assist_popup
            .as_ref()
            .unwrap_or_else(|| panic!("{backend:?}: open popup should refresh on switch"));
        for hidden in disabled {
            assert!(
                !popup.rows.iter().any(|row| row.insert_text == hidden),
                "{backend:?}: boosted/disabled `{hidden}` must be absent"
            );
        }
        for visible in supported {
            assert!(
                popup.rows.iter().any(|row| row.insert_text == visible),
                "{backend:?}: supported `{visible}` should remain visible"
            );
        }
        assert!(app.session.entries.is_empty());
        assert_eq!(app.bridge.submitted_count(), 0);

        let (sage_handle, _) = BackendHandle::fake(FakeConfig::sage());
        app.switch_backend(BackendId::Sage, sage_handle);
        let popup = app.assist_popup.as_ref().expect("Sage popup restored");
        for restored in ["int", "d/dx", "solve", "simplify", "plot", "mean", "m"] {
            assert!(
                popup.rows.iter().any(|row| row.insert_text == restored),
                "Sage should restore `{restored}`"
            );
        }
        assert!(app.session.entries.is_empty());
        assert_eq!(app.bridge.submitted_count(), 0);
    }
}

#[test]
fn assist_custom_manifest_backend_completions_follow_capabilities() {
    use crate::cas::fake::FakeConfig;

    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);
    let ctx = egui::Context::default();
    let root = test_output_dir("assist-custom-completions");
    let config = root.join("config");
    write_user_manifest(&config, "toy_cas.toml", &custom_manifest_toml());
    let registry = load_app_registry(&config);
    let custom = BackendId::custom("toy_cas").unwrap();
    let mut app = LocalCasApp::test_app_in_dir(&ctx, root.clone());
    app.usage_clock = Some(3_000_000);
    app.registry = registry.clone();
    let handle = BackendHandle::fake(FakeConfig::new(custom)).0;
    app.switch_backend(custom, handle);
    for (kind, text) in [
        (crate::assist::AssistKind::Command, "int"),
        (crate::assist::AssistKind::Command, "solve"),
        (crate::assist::AssistKind::Function, "mean"),
    ] {
        app.usage.entries.insert(
            crate::assist::usage_key(kind, text),
            crate::assist::UsageEntry {
                count: 100,
                last_used_secs: 3_000_000,
            },
        );
    }
    warm_assist_input(&ctx, &mut app, layout, size);
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
    let popup = app.assist_popup.as_ref().expect("Toy CAS completion popup");
    for hidden in [
        "int", "d/dx", "solve", "plot", "mean", "normal", "laplace", "det", "dot", "unit", "m",
    ] {
        assert!(
            !popup.rows.iter().any(|row| row.insert_text == hidden),
            "Toy CAS capability/usage filter should hide `{hidden}`"
        );
    }
    for visible in [
        "simplify",
        "factor",
        "expand",
        "sin",
        "pi",
        "e",
        "golden_ratio",
    ] {
        assert!(
            popup.rows.iter().any(|row| row.insert_text == visible),
            "Toy CAS should keep `{visible}`"
        );
    }
    assert!(app.session.entries.is_empty());
    assert_eq!(app.bridge.submitted_count(), 0);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn assist_usage_persists_across_restart_and_corrupt_or_missing_files_are_safe() {
    let now = 4_000_000;
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);

    // Missing and corrupt files load as an empty store and accepting rewrites
    // a valid file.
    let ctx = egui::Context::default();
    let root = test_output_dir("assist-usage-corrupt");
    let config = root.join("config");
    {
        let mut app = LocalCasApp::test_app_in_dir(&ctx, root.clone());
        assert!(app.usage.is_empty(), "missing usage file is safe");
        app.usage_clock = Some(now);
        warm_assist_input(&ctx, &mut app, layout, size);
        open_typed_completion_popup(&ctx, &mut app, layout, size, "si");
        assert!(app.assist_popup.is_some());
    }
    std::fs::create_dir_all(&config).unwrap();
    let path = crate::assist::usage_path_in(&config);
    std::fs::write(&path, "{ not valid json").unwrap();
    {
        let mut app = LocalCasApp::test_app_in_dir(&ctx, root.clone());
        assert!(app.usage.is_empty(), "corrupt usage file falls back safely");
        app.usage_clock = Some(now);
        warm_assist_input(&ctx, &mut app, layout, size);
        open_typed_completion_popup(&ctx, &mut app, layout, size, "si");
        select_popup_insert_with_down(&ctx, &mut app, layout, size, "sinh");
        let _ = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
        );
        assert_eq!(app.input, "sinh");
        assert_eq!(
            app.usage.entries.get("function:sinh"),
            Some(&crate::assist::UsageEntry {
                count: 1,
                last_used_secs: now,
            })
        );
        let saved = crate::assist::UsageStore::load(&path);
        assert_eq!(saved, app.usage);
        assert!(
            !saved.is_empty(),
            "corrupt file should be replaced by valid JSON"
        );
    }
    let _ = std::fs::remove_dir_all(&root);

    // Roundtrip across app restart using the same isolated config directory.
    let roundtrip_ctx = egui::Context::default();
    let roundtrip_root = test_output_dir("assist-usage-roundtrip");
    let roundtrip_path = crate::assist::usage_path_in(&roundtrip_root.join("config"));
    let expected_usage = crate::assist::UsageEntry {
        count: 1,
        last_used_secs: now,
    };
    {
        let mut app = LocalCasApp::test_app_in_dir(&roundtrip_ctx, roundtrip_root.clone());
        app.usage_clock = Some(now);
        warm_assist_input(&roundtrip_ctx, &mut app, layout, size);
        open_typed_completion_popup(&roundtrip_ctx, &mut app, layout, size, "si");
        select_popup_insert_with_down(&roundtrip_ctx, &mut app, layout, size, "sinh");
        let _ = render_for_layout(
            &roundtrip_ctx,
            &mut app,
            layout,
            size,
            vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
        );
        assert_eq!(app.input, "sinh");
        assert_eq!(
            app.usage.entries.get("function:sinh"),
            Some(&expected_usage)
        );
        assert!(roundtrip_path.is_file());
        assert!(app.session.entries.is_empty());
        assert_eq!(app.bridge.submitted_count(), 0);
    }
    let restart_ctx = egui::Context::default();
    let mut restarted = LocalCasApp::test_app_in_dir(&restart_ctx, roundtrip_root.clone());
    restarted.usage_clock = Some(now);
    assert_eq!(
        restarted.usage.entries.get("function:sinh"),
        Some(&expected_usage),
        "usage counters roundtrip across restart"
    );
    assert!(!restarted.usage.entries.contains_key("function:sin"));
    warm_assist_input(&restart_ctx, &mut restarted, layout, size);
    open_typed_completion_popup(&restart_ctx, &mut restarted, layout, size, "si");
    assert!(
        popup_row_position(&restarted, "sinh") < popup_row_position(&restarted, "sin"),
        "persisted usage drives ranking after restart"
    );
    assert!(restarted.session.entries.is_empty());
    assert_eq!(restarted.bridge.submitted_count(), 0);
    let _ = std::fs::remove_dir_all(&roundtrip_root);
}

#[test]
fn settings_reset_completion_usage_clears_ranking_memory_file_and_refreshes_popup() {
    let now = 6_000_000;
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);
    let ctx = egui::Context::default();
    let root = test_output_dir("assist-usage-reset");
    let config = root.join("config");
    std::fs::create_dir_all(&config).unwrap();
    let path = crate::assist::usage_path_in(&config);
    let mut seeded = crate::assist::UsageStore::new();
    seeded.record_use(crate::assist::AssistKind::Function, "sinh", now);
    seeded.save(&path).unwrap();
    let mut app = LocalCasApp::test_app_in_dir(&ctx, root.clone());
    app.usage_clock = Some(now);
    assert!(!app.usage.is_empty());
    warm_assist_input(&ctx, &mut app, layout, size);
    open_typed_completion_popup(&ctx, &mut app, layout, size, "si");
    assert!(
        popup_row_position(&app, "sinh") < popup_row_position(&app, "sin"),
        "seeded usage ranks sinh first before reset"
    );
    let input_before = app.input.clone();
    app.settings_error = Some("prior settings error".to_string());
    let session_before = app.session.clone();
    let settings_before = app.settings.clone();
    let layout_draft_before = app.settings_layout;
    let scheme_draft_before = app.settings_scheme.clone();
    let backend_draft_before = app.settings_backend;
    app.open_settings(&ctx);
    let dialog_size = egui::vec2(1000.0, 1200.0);
    let _ = render_settings_dialog(&ctx, &mut app, dialog_size, vec![]);
    let texts = render_settings_dialog(&ctx, &mut app, dialog_size, vec![]);
    let pos = button_center(&texts, "Reset completion usage");
    for events in click_positions(egui::PointerButton::Primary, pos) {
        let _ = render_settings_dialog(&ctx, &mut app, dialog_size, events);
    }
    assert!(app.usage.is_empty(), "reset clears in-memory usage");
    assert!(!path.exists(), "reset removes persisted usage file");
    assert_eq!(app.input, input_before, "reset preserves editor input");
    assert_eq!(
        app.session, session_before,
        "reset preserves history/selection"
    );
    assert_eq!(
        app.settings, settings_before,
        "reset preserves saved settings"
    );
    assert_eq!(app.settings_layout, layout_draft_before);
    assert_eq!(app.settings_scheme, scheme_draft_before);
    assert_eq!(app.settings_backend, backend_draft_before);
    assert!(app.settings_open, "reset keeps Settings open for feedback");
    assert!(
        app.settings_error.is_none(),
        "successful reset clears any stale settings error"
    );
    assert_eq!(app.bridge.submitted_count(), 0);
    let popup = app.assist_popup.as_ref().expect("open popup refreshed");
    let sin_pos = popup
        .rows
        .iter()
        .position(|row| row.insert_text == "sin")
        .expect("sin row");
    let sinh_pos = popup
        .rows
        .iter()
        .position(|row| row.insert_text == "sinh")
        .expect("sinh row");
    assert!(
        sin_pos < sinh_pos,
        "reset refreshes open popup ranking back to catalog order"
    );
    let feedback = render_settings_dialog(&ctx, &mut app, dialog_size, vec![]);
    assert!(
        feedback
            .iter()
            .any(|(text, _)| text.contains("Completion usage reset.")),
        "reset should show feedback: {:?}",
        feedback.iter().map(|(text, _)| text).collect::<Vec<_>>()
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn settings_reset_completion_usage_is_accessible_and_keyboard_activatable() {
    let now = 7_000_000;
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let root = test_output_dir("assist-usage-reset-accesskit");
    let config = root.join("config");
    std::fs::create_dir_all(&config).unwrap();
    let path = crate::assist::usage_path_in(&config);
    let mut seeded = crate::assist::UsageStore::new();
    seeded.record_use(crate::assist::AssistKind::Command, "int", now);
    seeded.save(&path).unwrap();
    let mut app = LocalCasApp::test_app_in_dir(&ctx, root.clone());
    app.usage_clock = Some(now);
    app.open_settings(&ctx);
    let dialog_size = egui::vec2(1000.0, 1200.0);

    let warm = ctx.run_ui(raw_input(dialog_size, vec![]), |ui| {
        app.settings_dialog_ui(ui.ctx());
    });
    warm.drop_without_applying_deltas();
    let output = ctx.run_ui(raw_input(dialog_size, vec![]), |ui| {
        app.settings_dialog_ui(ui.ctx());
    });
    let update = output
        .platform_output
        .accesskit_update
        .clone()
        .expect("accesskit update");
    let button = update.nodes.iter().find_map(|(id, node)| {
        (node.role() == egui::accesskit::Role::Button
            && node.label() == Some("Reset completion usage"))
        .then(|| (*id, node.description().map(str::to_string)))
    });
    let buttons: Vec<(egui::accesskit::Role, String)> = update
        .nodes
        .iter()
        .filter_map(|(_, node)| node.label().map(|label| (node.role(), label.to_string())))
        .collect();
    let node_count = update.nodes.len();
    output.drop_without_applying_deltas();
    let (node_id, description) = button.unwrap_or_else(|| {
        panic!(
            "reset button missing from accessibility tree; nodes {node_count}; labelled nodes: {buttons:?}"
        )
    });
    assert_eq!(
        description.as_deref(),
        Some("Clear learned completion usage counters and remove usage.json")
    );

    // Focus through the accessibility tree and activate with Enter, proving
    // the button is keyboard reachable and labelled.
    let output = ctx.run_ui(
        raw_input(
            dialog_size,
            vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    action: egui::accesskit::Action::Focus,
                    target_tree: egui::accesskit::TreeId::ROOT,
                    target_node: node_id,
                    data: None,
                },
            )],
        ),
        |ui| {
            app.settings_dialog_ui(ui.ctx());
        },
    );
    output.drop_without_applying_deltas();
    let output = ctx.run_ui(
        raw_input(
            dialog_size,
            vec![assist_key(egui::Key::Enter, egui::Modifiers::NONE)],
        ),
        |ui| {
            app.settings_dialog_ui(ui.ctx());
        },
    );
    output.drop_without_applying_deltas();
    assert!(app.usage.is_empty(), "keyboard activation clears usage");
    assert!(!path.exists(), "keyboard activation removes usage file");
    assert_eq!(
        app.settings_usage_status.as_deref(),
        Some("Completion usage reset.")
    );
    assert_eq!(app.bridge.submitted_count(), 0);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn assist_skeleton_acceptance_works_across_layouts_schemes_and_narrow_windows() {
    let size_cases = [
        ("narrow", egui::vec2(720.0, 520.0)),
        ("very_narrow", egui::vec2(360.0, 520.0)),
    ];
    for scheme_id in ["dark_laboratory", "white_paper"] {
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            for (size_label, size) in size_cases {
                let ctx = egui::Context::default();
                let (mut app, _root) = usage_test_app(&ctx, "assist-skeleton-layouts", 1_000_000);
                apply_visuals(&ctx, &scheme_by_id(scheme_id));
                app.settings.layout = layout;
                warm_assist_input(&ctx, &mut app, layout, size);

                // Ordinary typing never auto-opens a popup.
                let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("int")]);
                assert_eq!(app.input, "int");
                assert!(
                    app.assist_popup.is_none(),
                    "{scheme_id} {layout:?} {size_label}: typing must not auto-open popup"
                );
                // Ctrl+Space opens, click accepts the highlighted `int` row.
                let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
                assert_eq!(
                    app.assist_popup
                        .as_ref()
                        .and_then(|popup| popup.selected_row())
                        .map(|row| row.insert_text.as_str()),
                    Some("int"),
                    "{scheme_id} {layout:?} {size_label}: selected int row"
                );
                let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
                let pos = find_row_rect(&texts, "int  —").center();
                for events in click_positions(egui::PointerButton::Primary, pos) {
                    let _ = render_for_layout(&ctx, &mut app, layout, size, events);
                }
                assert_eq!(
                    app.input, "int  dx",
                    "{scheme_id} {layout:?} {size_label}: click accept"
                );
                assert_eq!(
                    editor_char_cursor_state(&ctx),
                    Some(expected_char_cursor("int  dx", 4)),
                    "{scheme_id} {layout:?} {size_label}: click cursor"
                );
                assert!(app.session.entries.is_empty());
                assert_eq!(app.bridge.submitted_count(), 0);
                let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("x^2")]);
                assert_eq!(app.input, "int x^2 dx");
                assert!(
                    input_has_focus(&ctx),
                    "{scheme_id} {layout:?} {size_label}: focus kept after click accept"
                );

                // Escape clears; Ctrl+Space opens and Tab accepts at the same cursor.
                clear_assist_input_with_escape(&ctx, &mut app, layout, size);
                let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
                let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
                let _ = render_for_layout(
                    &ctx,
                    &mut app,
                    layout,
                    size,
                    vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
                );
                assert_eq!(
                    app.input, "int  dx",
                    "{scheme_id} {layout:?} {size_label}: Tab accept"
                );
                assert_eq!(
                    editor_char_cursor_state(&ctx),
                    Some(expected_char_cursor("int  dx", 4)),
                    "{scheme_id} {layout:?} {size_label}: Tab cursor"
                );
                assert!(
                    input_has_focus(&ctx),
                    "{scheme_id} {layout:?} {size_label}: focus kept after Tab accept"
                );
                assert!(app.session.entries.is_empty());
                assert_eq!(app.bridge.submitted_count(), 0);
            }
        }
    }
}

fn full_app_frame(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> (Vec<(String, egui::Rect)>, Option<egui::Id>) {
    if events.is_empty() && has_header_notices(app) {
        let warm = ctx.run_ui(raw_input(size, vec![]), |ui| {
            let available_width = ui.ctx().content_rect().width();
            app.chrome_ui(ui, available_width);
        });
        warm.drop_without_applying_deltas();
    }
    let output = ctx.run_ui(raw_input(size, events), |ui| {
        let available_width = app.handle_global_shortcuts(ui.ctx());
        app.sync_tour_layout();
        app.chrome_ui(ui, available_width);
        let browser_style =
            super::scheme::math_style(&app.active_scheme(), ui.ctx().pixels_per_point());
        let browser_action = super::browser::browser_window_ui(
            ui.ctx(),
            &mut app.browser,
            &mut app.renderer,
            &browser_style,
        );
        app.apply_browser_action(browser_action);
        app.settings_dialog_ui(ui.ctx());
        let overlay_result = super::tour::tour_overlay_ui(
            ui.ctx(),
            &mut app.tour,
            app.settings.layout,
            &app.tour_targets,
            &mut app.tour_callout_size,
        );
        app.apply_tour_overlay_result(ui.ctx(), overlay_result);
    });
    let texts = rendered_texts(&output);
    let focused = ctx.memory(|memory| memory.focused());
    output.drop_without_applying_deltas();
    (texts, focused)
}

fn focused_response(ctx: &egui::Context, focused: Option<egui::Id>) -> Option<egui::Response> {
    let id = focused?;
    ctx.read_response(id).filter(egui::Response::has_focus)
}

#[test]
fn tab_and_shift_tab_leave_editor_when_assist_closed_without_clearing_input() {
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        for shift in [false, true] {
            let ctx = egui::Context::default();
            let size = egui::vec2(1100.0, 760.0);
            let mut app = LocalCasApp::test_app(&ctx);
            app.settings.layout = layout;
            app.help_open = true;
            app.help_explicit_narrow = false;
            app.session = Session::new(vec![terminal_entry(70)]);
            app.session.select(Some(70));
            set_editor_input_at(&mut app, "2 + 3", "2 + 3".len());
            let _ = render_chrome_frame(&ctx, &mut app, size, vec![]);
            let _ = render_chrome_frame(&ctx, &mut app, size, vec![]);
            assert!(
                input_has_focus(&ctx),
                "{layout:?} shift={shift}: editor should start focused"
            );

            let modifiers = if shift {
                egui::Modifiers::SHIFT
            } else {
                egui::Modifiers::NONE
            };
            let _ = render_chrome_frame(
                &ctx,
                &mut app,
                size,
                vec![assist_key(egui::Key::Tab, modifiers)],
            );
            assert_eq!(
                app.input, "2 + 3",
                "{layout:?} shift={shift}: traversal must not clear input"
            );
            assert!(
                app.assist_popup.is_none(),
                "{layout:?} shift={shift}: closed popup must stay closed"
            );
            // Shift+Tab applies egui's previous-focus move on the following
            // frame; Tab may also wrap if the editor is the last focusable.
            let _ = render_chrome_frame(&ctx, &mut app, size, vec![]);
            assert!(
                !input_has_focus(&ctx),
                "{layout:?} shift={shift}: editor must lose focus on Tab/Shift+Tab"
            );
            assert_eq!(
                app.input, "2 + 3",
                "{layout:?} shift={shift}: focus traversal must not edit input"
            );
            assert!(
                ctx.memory(|memory| memory.focused()).is_some(),
                "{layout:?} shift={shift}: traversal must focus another control"
            );
        }
    }
}

#[test]
fn assist_ctrl_space_opens_without_duplicate_and_popup_keys_stay_correct() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);
    warm_assist_input(&ctx, &mut app, layout, size);

    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("si")]);
    assert!(
        app.assist_popup.is_none(),
        "typing alone must not open assist"
    );
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
    let popup = app.assist_popup.as_ref().expect("Ctrl+Space opens assist");
    assert_eq!(popup.mode, crate::assist::PopupMode::Completion);
    assert!(popup.rows.len() >= 2);
    assert_eq!(app.input, "si");
    assert!(input_has_focus(&ctx), "Ctrl+Space must keep editor focus");
    let snapshot = app.assist_popup.clone();

    // Ctrl+Space while already open must not duplicate or reset the popup.
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
    assert_eq!(
        app.assist_popup, snapshot,
        "Ctrl+Space with an open popup must leave it unchanged"
    );
    assert_eq!(app.input, "si");

    // Shift+Tab selects the previous row (wrapping from the first row).
    let len = snapshot.as_ref().unwrap().rows.len();
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Tab, egui::Modifiers::SHIFT)],
    );
    let popup = app
        .assist_popup
        .as_ref()
        .expect("Shift+Tab keeps popup open");
    assert_eq!(popup.selected, len - 1);
    assert_eq!(app.input, "si");
    assert!(input_has_focus(&ctx));

    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::ArrowDown, egui::Modifiers::NONE)],
    );
    assert_eq!(app.assist_popup.as_ref().unwrap().selected, 0);
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::ArrowUp, egui::Modifiers::NONE)],
    );
    assert_eq!(app.assist_popup.as_ref().unwrap().selected, len - 1);

    let expected = app
        .assist_popup
        .as_ref()
        .unwrap()
        .accept("si", 2)
        .expect("selected row accepts");
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    assert_eq!(app.input, expected.0);
    assert!(app.assist_popup.is_none());
    assert!(input_has_focus(&ctx), "Tab accept refocuses editor");
    assert!(app.session.entries.is_empty());
    assert_eq!(app.bridge.submitted_count(), 0);

    // The next Tab must traverse away immediately after the popup closed,
    // without a stale focus-lock frame trapping the editor.
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    assert!(!input_has_focus(&ctx), "closed assist must not trap Tab");
    assert_eq!(app.input, expected.0, "traversal must not clear input");
    assert!(app.assist_popup.is_none());

    // Enter with an open popup submits once; Escape dismisses before clearing.
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    warm_assist_input(&ctx, &mut app, layout, size);
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("5 m")]);
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
    assert!(app.assist_popup.is_some());
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert!(app.assist_popup.is_none());
    assert_eq!(app.input, "5 m", "first Escape dismisses only");
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert_eq!(app.input, "", "second Escape clears input");
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("5 m")]);
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_ctrl_space()]);
    assert!(app.assist_popup.is_some());
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert!(app.assist_popup.is_none());
    assert_eq!(app.input, "");
    assert_eq!(app.session.entries.len(), 1, "Enter submits once");
    assert_eq!(app.bridge.submitted_count(), 1);
}

#[test]
fn assist_tab_filter_handles_first_frame_open_and_close_lag() {
    // Popup opened by typing in frame N captures a Tab in frame N+1.
    let ctx = egui::Context::default();
    let mut app = app_with_assist_constants(&ctx);
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);
    warm_assist_input(&ctx, &mut app, layout, size);
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("#spe")]);
    assert!(app.assist_popup.is_some());
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    assert_eq!(app.input, "#c", "first-frame popup Tab must accept");
    assert!(app.assist_popup.is_none());
    assert!(input_has_focus(&ctx));
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    assert!(
        !input_has_focus(&ctx),
        "Popup close must not leave a stale Tab trap"
    );
    assert_eq!(app.input, "#c");

    // Popup closed by Escape in frame N allows Tab traversal in frame N+1.
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    warm_assist_input(&ctx, &mut app, layout, size);
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("5 m to ")]);
    assert!(app.assist_popup.is_some());
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert!(app.assist_popup.is_none());
    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    assert!(!input_has_focus(&ctx));
    assert_eq!(app.input, "5 m to ", "traversal must not clear input");
}

#[test]
fn escape_gated_to_focused_editor_or_active_popup() {
    let ctx = egui::Context::default();
    let size = egui::vec2(1100.0, 760.0);
    let mut app = LocalCasApp::test_app(&ctx);
    app.settings.layout = LayoutMode::Desk;
    app.help_open = true;
    app.help_explicit_narrow = false;
    app.session = Session::new(vec![terminal_entry(71)]);
    app.session.select(Some(71));
    set_editor_input_at(&mut app, "2 + 3", "2 + 3".len());
    let _ = render_chrome_frame(&ctx, &mut app, size, vec![]);
    let _ = render_chrome_frame(&ctx, &mut app, size, vec![]);
    assert!(input_has_focus(&ctx));

    // Move focus off the editor, then Escape must not clear or steal focus.
    let _ = render_chrome_frame(
        &ctx,
        &mut app,
        size,
        vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    assert!(!input_has_focus(&ctx));
    let _ = render_chrome_frame(
        &ctx,
        &mut app,
        size,
        vec![assist_key(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert_eq!(
        app.input, "2 + 3",
        "unfocused editor without popup must keep input on Escape"
    );
    assert!(app.assist_popup.is_none());
    assert!(
        !input_has_focus(&ctx),
        "unfocused editor Escape must not steal focus back"
    );
    let _ = render_chrome_frame(&ctx, &mut app, size, vec![]);
    assert_eq!(app.input, "2 + 3");
    assert!(!input_has_focus(&ctx));
}

#[test]
fn pointer_popup_click_accept_refocuses_editor_and_next_tab_traverses() {
    let ctx = egui::Context::default();
    let mut app = app_with_assist_constants(&ctx);
    let layout = LayoutMode::Rail;
    let size = egui::vec2(1100.0, 760.0);
    warm_assist_input(&ctx, &mut app, layout, size);

    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![assist_text("#spe")]);
    let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
    let pos = find_row_rect(&texts, "#c  —").center();
    for events in click_positions(egui::PointerButton::Primary, pos) {
        let _ = render_for_layout(&ctx, &mut app, layout, size, events);
    }
    assert_eq!(app.input, "#c");
    assert!(app.assist_popup.is_none());
    assert!(
        input_has_focus(&ctx),
        "popup click accept restores editor focus"
    );

    let _ = render_for_layout(
        &ctx,
        &mut app,
        layout,
        size,
        vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    assert!(
        !input_has_focus(&ctx),
        "Tab after popup click accept must traverse, not refocus"
    );
    assert_eq!(app.input, "#c");
}

#[test]
fn tab_traversal_reaches_header_help_history_quick_fix_result_browser_and_tour_controls() {
    let ctx = egui::Context::default();
    let size = egui::vec2(1400.0, 1200.0);
    let mut app = app_with_assist_constants(&ctx);
    app.settings.layout = LayoutMode::Desk;
    app.help_open = true;
    app.help_explicit_narrow = false;
    let mut selected = terminal_entry(80);
    selected.input = "2 + 5".to_string();
    let mut earlier = terminal_entry(81);
    earlier.input = "9 + 9".to_string();
    app.session = Session::new(vec![earlier, selected]);
    app.session.select(Some(80));
    set_editor_input_at(&mut app, "unit(fot)", "unit(fot)".len());
    app.browser.open_formulas();
    app.browser.formula_query = "Velocity as time derivative".to_string();
    app.start_tour(&ctx);
    let _ = full_app_frame(&ctx, &mut app, size, vec![]);
    let _ = full_app_frame(&ctx, &mut app, size, vec![]);
    let _ = full_app_frame(&ctx, &mut app, size, vec![]);
    assert!(input_has_focus(&ctx), "editor should start focused");

    // (region, rendered control label) pairs representing every interactive
    // area that closed-popup Tab traversal must reach.
    let mut targets = vec![
        ("header", "Settings"),
        ("help", "Guided tour"),
        ("desk history", "9 + 9"),
        ("input quick-fix", "Replace fot with ft"),
        ("result action", "Copy text"),
        ("browser", "Add formula"),
        ("browser row", "Velocity as time derivative"),
        ("tour", "Next"),
    ];
    let mut reached = Vec::new();
    for _ in 0..220 {
        let (texts, focused_id) = full_app_frame(
            &ctx,
            &mut app,
            size,
            vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
        );
        let Some(response) = focused_response(&ctx, focused_id) else {
            continue;
        };
        assert!(
            app.input == "unit(fot)",
            "traversal must not edit editor input"
        );
        assert!(
            app.assist_popup.is_none(),
            "traversal must not open assist popup"
        );
        let mut remaining = Vec::new();
        for (region, label) in targets {
            let label_rect = texts
                .iter()
                .find(|(text, _)| text == label)
                .map(|(_, rect)| *rect);
            let matched = label_rect.is_some_and(|rect| response.rect.contains(rect.center()))
                || (region == "desk history"
                    && label_rect.is_some_and(|rect| response.rect.intersects(rect)));
            if matched {
                reached.push(region);
            } else {
                remaining.push((region, label));
            }
        }
        targets = remaining;
        if targets.is_empty() {
            break;
        }
    }
    assert!(
        targets.is_empty(),
        "Tab traversal did not reach {targets:?}; reached {reached:?}"
    );
    for region in [
        "browser",
        "browser row",
        "desk history",
        "header",
        "help",
        "input quick-fix",
        "result action",
        "tour",
    ] {
        assert!(
            reached.contains(&region),
            "missing traversal region {region:?}; reached {reached:?}"
        );
    }
}

#[test]
fn tour_keyboard_shortcuts_navigate_try_it_finish_and_restore_focus() {
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        let ctx = egui::Context::default();
        let size = egui::vec2(1100.0, 760.0);
        let mut app = LocalCasApp::test_app(&ctx);
        app.settings.layout = layout;
        app.help_open = true;
        app.help_explicit_narrow = false;
        app.start_tour(&ctx);
        for _ in 0..3 {
            let _ = full_app_frame(&ctx, &mut app, size, vec![]);
        }
        assert!(app.tour.active);
        assert_eq!(app.tour.step, 0);
        assert!(input_has_focus(&ctx), "{layout:?}: editor starts focused");

        // Ordinary typing and Enter continue to reach the editor while the
        // tour is active; shortcuts do not take Enter away from evaluation.
        let _ = full_app_frame(&ctx, &mut app, size, vec![assist_text("2+2")]);
        assert_eq!(app.input, "2+2", "{layout:?}: typing passes through");
        assert_eq!(app.tour.step, 0);
        let _ = full_app_frame(
            &ctx,
            &mut app,
            size,
            vec![assist_key(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        assert_eq!(app.session.entries.len(), 1, "{layout:?}: Enter evaluates");
        assert_eq!(app.bridge.submitted_count(), 1);
        assert_eq!(app.tour.step, 0);
        assert!(input_has_focus(&ctx));

        // Alt+Right advances; Alt+T loads the demo only on the demo step;
        // Alt+Left goes back; Alt+Right on the last step finishes.
        let (_, focused) = full_app_frame(
            &ctx,
            &mut app,
            size,
            vec![assist_key(egui::Key::ArrowRight, egui::Modifiers::ALT)],
        );
        assert_eq!(app.tour.step, 1);
        assert_eq!(focused, Some(input::input_id()));
        let _ = full_app_frame(
            &ctx,
            &mut app,
            size,
            vec![assist_key(egui::Key::T, egui::Modifiers::ALT)],
        );
        assert_eq!(app.input, super::tour::TOUR_DEMO_INPUT);
        assert_eq!(app.tour.step, 1);
        assert_eq!(app.bridge.submitted_count(), 1, "Try it must not run");
        assert!(input_has_focus(&ctx));
        let _ = full_app_frame(
            &ctx,
            &mut app,
            size,
            vec![assist_key(egui::Key::ArrowLeft, egui::Modifiers::ALT)],
        );
        assert_eq!(app.tour.step, 0);
        assert!(input_has_focus(&ctx));

        let total = super::tour::steps_for_layout(layout).len();
        for expected in 1..total {
            let _ = full_app_frame(
                &ctx,
                &mut app,
                size,
                vec![assist_key(egui::Key::ArrowRight, egui::Modifiers::ALT)],
            );
            assert_eq!(app.tour.step, expected, "{layout:?}: Alt+Right step");
            assert!(app.tour.active);
            assert!(input_has_focus(&ctx));
        }
        let (_, focused) = full_app_frame(
            &ctx,
            &mut app,
            size,
            vec![assist_key(egui::Key::ArrowRight, egui::Modifiers::ALT)],
        );
        assert!(!app.tour.active, "{layout:?}: Alt+Right finishes");
        assert!(app.settings.tour_completed);
        assert_eq!(focused, Some(input::input_id()));
        assert!(input_has_focus(&ctx));

        // Esc skips from another focused control and returns focus to editor.
        app.start_tour(&ctx);
        let _ = full_app_frame(&ctx, &mut app, size, vec![]);
        let (_, focused) = full_app_frame(
            &ctx,
            &mut app,
            size,
            vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
        );
        assert_ne!(focused, Some(input::input_id()));
        let _ = full_app_frame(
            &ctx,
            &mut app,
            size,
            vec![assist_key(egui::Key::Escape, egui::Modifiers::NONE)],
        );
        assert!(!app.tour.active, "{layout:?}: Esc skips tour");
        assert!(
            input_has_focus(&ctx),
            "{layout:?}: Esc restores editor focus"
        );
        let _ = full_app_frame(&ctx, &mut app, size, vec![]);
        assert!(input_has_focus(&ctx), "{layout:?}: focus stays in editor");
    }
}

#[test]
fn tour_keyboard_navigation_survives_mid_tour_layout_switch_and_narrow_window() {
    let ctx = egui::Context::default();
    let size = egui::vec2(1100.0, 760.0);
    let mut app = LocalCasApp::test_app(&ctx);
    app.settings.layout = LayoutMode::Rail;
    app.help_open = true;
    app.help_explicit_narrow = false;
    app.start_tour(&ctx);
    for _ in 0..3 {
        let _ = full_app_frame(&ctx, &mut app, size, vec![]);
    }
    let total = super::tour::steps_for_layout(LayoutMode::Rail).len();
    for _ in 1..total {
        let _ = full_app_frame(
            &ctx,
            &mut app,
            size,
            vec![assist_key(egui::Key::ArrowRight, egui::Modifiers::ALT)],
        );
    }
    assert_eq!(app.tour.step, total - 1);
    let _ = full_app_frame(
        &ctx,
        &mut app,
        size,
        vec![assist_key(
            egui::Key::L,
            egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
        )],
    );
    assert_eq!(app.settings.layout, LayoutMode::Desk);
    assert!(app.tour.active);
    assert_eq!(app.tour.step, total - 1);
    let (texts, _) = full_app_frame(&ctx, &mut app, size, vec![]);
    assert!(
        texts.iter().any(|(text, _)| text.contains("8 / 8")),
        "Desk callout should show the clamped last step: {texts:?}"
    );
    let _ = full_app_frame(
        &ctx,
        &mut app,
        size,
        vec![assist_key(egui::Key::ArrowLeft, egui::Modifiers::ALT)],
    );
    assert_eq!(app.tour.step, total - 2);
    let _ = full_app_frame(
        &ctx,
        &mut app,
        size,
        vec![assist_key(egui::Key::ArrowRight, egui::Modifiers::ALT)],
    );
    assert_eq!(app.tour.step, total - 1);

    // Narrow fallback (<480 px): callout stays centered and inside the
    // viewport, and keyboard navigation still works there.
    let narrow = egui::vec2(440.0, 600.0);
    let _ = full_app_frame(&ctx, &mut app, narrow, vec![]);
    let (texts, _) = full_app_frame(&ctx, &mut app, narrow, vec![]);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, narrow);
    for label in ["Guided tour", "Finish", "Skip", "Back"] {
        let rect = texts
            .iter()
            .find(|(text, _)| text == label)
            .map(|(_, rect)| *rect)
            .unwrap_or_else(|| panic!("narrow callout missing {label:?}"));
        assert!(
            screen.contains_rect(rect),
            "narrow callout {label:?} {rect:?} outside {screen:?}"
        );
    }
    let progress_rect = texts
        .iter()
        .find(|(text, _)| text.contains("8 / 8"))
        .map(|(_, rect)| *rect)
        .expect("narrow callout progress");
    let callout = super::tour::callout_rect(None, app.tour_callout_size, screen);
    assert!(
        callout.contains_rect(progress_rect),
        "narrow progress {progress_rect:?} should lie in centered callout {callout:?}"
    );
    assert!(
        (callout.center().x - screen.center().x).abs() <= 1.0,
        "narrow callout should be centered: {callout:?} vs {screen:?}"
    );
    let _ = full_app_frame(
        &ctx,
        &mut app,
        narrow,
        vec![assist_key(egui::Key::ArrowLeft, egui::Modifiers::ALT)],
    );
    assert_eq!(app.tour.step, total - 2);
    let _ = full_app_frame(
        &ctx,
        &mut app,
        narrow,
        vec![assist_key(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert!(!app.tour.active);
    assert!(input_has_focus(&ctx));
}

fn desk_history_focus_test_app(ctx: &egui::Context, scheme_id: &str) -> (LocalCasApp, egui::Vec2) {
    let size = egui::vec2(1200.0, 900.0);
    let mut app = LocalCasApp::test_app(ctx);
    set_test_scheme(ctx, &mut app, scheme_id);
    app.settings.layout = LayoutMode::Desk;
    app.help_open = false;
    let mut selected = terminal_entry(80);
    selected.input = "2 + 5".to_string();
    let mut earlier = terminal_entry(81);
    earlier.input = "9 + 9".to_string();
    app.session = Session::new(vec![earlier, selected]);
    app.session.select(Some(80));
    set_editor_input_at(&mut app, "2 + 5", "2 + 5".len());
    for _ in 0..2 {
        let _ = render_chrome_rich_focused(ctx, &mut app, size, vec![]);
    }
    (app, size)
}

fn find_row_focus_stroke(
    strokes: &[AppRectStroke],
    row_text: &RenderedAppText,
    row_height: f32,
) -> Option<AppRectStroke> {
    strokes.iter().copied().find(|stroke| {
        (stroke.width - crate::app::scheme::ROW_FOCUS_STROKE_WIDTH).abs() < 0.01
            && (stroke.rect.height() - row_height).abs() < 0.5
            && stroke.rect.width() > 100.0
            && stroke.rect.contains(row_text.rect.center())
    })
}

#[test]
fn desk_history_rows_paint_focus_stroke_across_schemes_and_preserve_selection() {
    for scheme_id in ["high_contrast", "white_paper", "dark_laboratory"] {
        let scheme = scheme_by_id(scheme_id);
        let ctx = egui::Context::default();
        let (mut app, size) = desk_history_focus_test_app(&ctx, scheme_id);
        let selected_text = crate::app::scheme::selection_text_color(scheme.ui.selection);
        let unselected_text = crate::app::scheme::color32(scheme.ui.text);
        let focus_accent = crate::app::scheme::color32(scheme.ui.accent);
        let mut seen_selected = false;
        let mut seen_unselected = false;
        for _ in 0..200 {
            let (texts, _fills, strokes, focused_id) = render_chrome_rich_focused(
                &ctx,
                &mut app,
                size,
                vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
            );
            let Some(response) = focused_response(&ctx, focused_id) else {
                continue;
            };
            if response.rect.height() > 32.0 {
                continue;
            }
            let row_text = texts.iter().find(|text| {
                (text.text == "2 + 5" || text.text == "9 + 9")
                    && response.rect.contains(text.rect.center())
            });
            let Some(row_text) = row_text else {
                continue;
            };
            let is_selected = row_text.text == "2 + 5";
            let expected_text = if is_selected {
                selected_text
            } else {
                unselected_text
            };
            assert_eq!(
                row_text.color, expected_text,
                "scheme {scheme_id}: focused history row text color changed for {:?}",
                row_text.text
            );
            let stroke = find_row_focus_stroke(&strokes, row_text, 28.0).unwrap_or_else(|| {
                panic!(
                    "scheme {scheme_id}: focused history row {:?} missing focus stroke; strokes: {strokes:?}",
                    row_text.text
                )
            });
            let expected_stroke = if is_selected {
                selected_text
            } else {
                focus_accent
            };
            assert_eq!(
                stroke.color, expected_stroke,
                "scheme {scheme_id}: focused history row {:?} stroke color",
                row_text.text
            );
            let backing = if is_selected {
                crate::app::scheme::color32(scheme.ui.selection)
            } else {
                crate::app::scheme::color32(scheme.ui.background)
            };
            assert!(
                wcag_contrast_ratio(stroke.color, backing) >= 4.5,
                "scheme {scheme_id}: focused history row {:?} stroke contrast too low",
                row_text.text
            );
            if is_selected {
                seen_selected = true;
            } else {
                seen_unselected = true;
            }
            if seen_selected && seen_unselected {
                break;
            }
        }
        assert!(
            seen_selected && seen_unselected,
            "scheme {scheme_id}: Tab traversal did not focus both history rows; selected={seen_selected}, unselected={seen_unselected}"
        );
        assert_eq!(
            app.input, "2 + 5",
            "scheme {scheme_id}: Tab traversal must not edit input"
        );
        assert_eq!(
            selected_entry(&app.session).map(|entry| entry.id),
            Some(80),
            "scheme {scheme_id}: Tab traversal must not select a row"
        );
    }
}

#[test]
fn desk_history_rows_activate_with_space_and_enter_when_focused() {
    for key in [egui::Key::Space, egui::Key::Enter] {
        let ctx = egui::Context::default();
        let (mut app, size) = desk_history_focus_test_app(&ctx, "high_contrast");
        let mut focused_unselected = false;
        for _ in 0..200 {
            let (texts, _fills, _strokes, focused_id) = render_chrome_rich_focused(
                &ctx,
                &mut app,
                size,
                vec![assist_key(egui::Key::Tab, egui::Modifiers::NONE)],
            );
            let Some(response) = focused_response(&ctx, focused_id) else {
                continue;
            };
            if response.rect.height() <= 32.0
                && texts
                    .iter()
                    .any(|text| text.text == "9 + 9" && response.rect.contains(text.rect.center()))
            {
                focused_unselected = true;
                break;
            }
        }
        assert!(
            focused_unselected,
            "{key:?}: Tab traversal did not focus the unselected history row"
        );
        let _ = render_chrome_rich_focused(
            &ctx,
            &mut app,
            size,
            vec![assist_key(key, egui::Modifiers::NONE)],
        );
        assert_eq!(
            app.input, "9 + 9",
            "{key:?} must activate the focused history row"
        );
        assert_eq!(
            selected_entry(&app.session).map(|entry| entry.id),
            Some(81),
            "{key:?} must select the activated history row"
        );
        let _ = render_chrome_rich_focused(&ctx, &mut app, size, vec![]);
        assert!(
            input_has_focus(&ctx),
            "{key:?}: activating a history row must restore editor focus"
        );
    }
}

fn render_chrome_accesskit_frame(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> (
    egui::accesskit::TreeUpdate,
    Vec<RenderedAppText>,
    Vec<AppRectFill>,
    Vec<AppRectStroke>,
    Option<egui::Id>,
) {
    if events.is_empty() && has_header_notices(app) {
        let warm = ctx.run_ui(raw_input(size, vec![]), |ui| {
            let available_width = ui.ctx().content_rect().width();
            app.chrome_ui(ui, available_width);
        });
        warm.drop_without_applying_deltas();
    }
    let output = ctx.run_ui(raw_input(size, events), |ui| {
        let available_width = ui.ctx().content_rect().width();
        app.chrome_ui(ui, available_width);
    });
    let update = output
        .platform_output
        .accesskit_update
        .clone()
        .expect("accesskit update");
    let (texts, fills) = rendered_app_text_and_fills(&output);
    let mut strokes = Vec::new();
    for clipped in &output.shapes {
        collect_app_rect_strokes(&clipped.shape, &mut strokes);
    }
    let focused = ctx.memory(|memory| memory.focused());
    output.drop_without_applying_deltas();
    (update, texts, fills, strokes, focused)
}

fn desk_history_accesskit_app(ctx: &egui::Context) -> (LocalCasApp, egui::Vec2) {
    ctx.enable_accesskit();
    let size = egui::vec2(1200.0, 900.0);
    let mut app = LocalCasApp::test_app(ctx);
    set_test_scheme(ctx, &mut app, "high_contrast");
    app.settings.layout = LayoutMode::Desk;
    app.help_open = false;
    let mut selected = terminal_entry(80);
    selected.input = "2 + 5".to_string();
    selected.sage_display = "2 + 5".to_string();
    let mut earlier = terminal_entry(81);
    earlier.input = "9 + 9".to_string();
    earlier.sage_display = "9 + 9".to_string();
    app.session = Session::new(vec![earlier, selected]);
    app.session.select(Some(80));
    set_editor_input_at(&mut app, "2 + 5", "2 + 5".len());
    for _ in 0..2 {
        let _ = render_chrome_accesskit_frame(ctx, &mut app, size, vec![]);
    }
    (app, size)
}

fn find_app_accesskit_node<'a>(
    update: &'a egui::accesskit::TreeUpdate,
    role: egui::accesskit::Role,
    label: &str,
) -> (egui::accesskit::NodeId, &'a egui::accesskit::Node) {
    update
        .nodes
        .iter()
        .find_map(|(id, node)| {
            (node.role() == role && node.label() == Some(label)).then_some((*id, node))
        })
        .unwrap_or_else(|| {
            let nodes: Vec<(egui::accesskit::Role, Option<String>)> = update
                .nodes
                .iter()
                .map(|(_, node)| (node.role(), node.label().map(str::to_string)))
                .collect();
            panic!("missing accessible {role:?} {label:?}; nodes: {nodes:?}")
        })
}

fn accesskit_action_event(
    action: egui::accesskit::Action,
    target_node: egui::accesskit::NodeId,
) -> egui::Event {
    egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action,
        target_tree: egui::accesskit::TreeId::ROOT,
        target_node,
        data: None,
    })
}

#[test]
fn desk_history_rows_expose_accesskit_semantics_and_hide_visual_labels() {
    let ctx = egui::Context::default();
    let (mut app, size) = desk_history_accesskit_app(&ctx);
    let (update, texts, fills, _strokes, _focused) =
        render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    let scheme = crate::app::scheme::scheme_by_id("high_contrast");
    let selection_fill = crate::app::scheme::color32(scheme.ui.selection);
    assert!(
        fills.iter().any(|fill| {
            fill.fill == selection_fill
                && (fill.rect.height() - 28.0).abs() < 0.5
                && fill.rect.width() > 100.0
        }),
        "selected history row must keep its selection fill"
    );
    assert!(texts.iter().any(|text| text.text == "2 + 5"));
    assert!(texts.iter().any(|text| text.text == "9 + 9"));

    for (label, selected, description) in [
        (
            "2 + 5",
            true,
            "2 + 5\nBackend: SageMath\nSage: 2 + 5\nStatus: Result",
        ),
        (
            "9 + 9",
            false,
            "9 + 9\nBackend: SageMath\nSage: 9 + 9\nStatus: Result",
        ),
    ] {
        let (_, node) = find_app_accesskit_node(&update, egui::accesskit::Role::ListItem, label);
        assert!(
            node.supports_action(egui::accesskit::Action::Focus),
            "history row {label:?} must support Focus"
        );
        assert!(
            node.supports_action(egui::accesskit::Action::Click),
            "history row {label:?} must support Click"
        );
        assert_eq!(node.description(), Some(description));
        assert_eq!(
            node.is_selected(),
            Some(selected),
            "history row {label:?} selected state"
        );
        assert_eq!(
            node.toggled(),
            None,
            "history row {label:?} must use explicit selected, not toggled"
        );
        assert!(
            !node.children().is_empty(),
            "history row {label:?} must own a hidden visual child subtree"
        );
        for child_id in node.children() {
            let child = update
                .nodes
                .iter()
                .find_map(|(node_id, child)| (*node_id == *child_id).then_some(child))
                .unwrap_or_else(|| panic!("history row child {child_id:?} missing"));
            assert!(
                child.is_hidden(),
                "history row {label:?} visual child {child_id:?} must be hidden"
            );
            let mut stack = vec![*child_id];
            let mut labels = Vec::new();
            while let Some(id) = stack.pop() {
                if let Some((_, descendant)) =
                    update.nodes.iter().find(|(node_id, _)| *node_id == id)
                {
                    if descendant.role() == egui::accesskit::Role::Label {
                        labels.push(
                            descendant
                                .value()
                                .or_else(|| descendant.label())
                                .unwrap_or_default()
                                .to_string(),
                        );
                    }
                    stack.extend(descendant.children().iter().copied());
                }
            }
            assert!(
                labels.iter().any(|text| text == label),
                "history row {label:?} hidden subtree must contain its visual label, got {labels:?}"
            );
        }
    }
}

#[test]
fn desk_history_rows_activate_via_accesskit_focus_keys_click_and_text_click() {
    for key in [egui::Key::Space, egui::Key::Enter] {
        let ctx = egui::Context::default();
        let (mut app, size) = desk_history_accesskit_app(&ctx);
        let (update, _, _, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
        let (row_id, _) =
            find_app_accesskit_node(&update, egui::accesskit::Role::ListItem, "9 + 9");
        let (_, texts, _, strokes, focused) = render_chrome_accesskit_frame(
            &ctx,
            &mut app,
            size,
            vec![accesskit_action_event(
                egui::accesskit::Action::Focus,
                row_id,
            )],
        );
        assert_eq!(
            focused.map(|id| id.accesskit_id()),
            Some(row_id),
            "{key:?}: AccessKit Focus must focus the unselected history row"
        );
        let row_text = texts
            .iter()
            .find(|text| text.text == "9 + 9")
            .expect("unselected history row text");
        let stroke = find_row_focus_stroke(&strokes, row_text, 28.0).unwrap_or_else(|| {
            panic!("{key:?}: AccessKit focused history row missing focus stroke")
        });
        let scheme = crate::app::scheme::scheme_by_id("high_contrast");
        assert_eq!(
            stroke.color,
            crate::app::scheme::color32(scheme.ui.accent),
            "{key:?}: focused unselected history row stroke color"
        );
        // Let the editor's recent-lost-focus window from the AccessKit focus
        // transfer elapse before sending the activation key.
        let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
        let _ = render_chrome_accesskit_frame(
            &ctx,
            &mut app,
            size,
            vec![assist_key(key, egui::Modifiers::NONE)],
        );
        assert_eq!(
            app.input, "9 + 9",
            "{key:?} must activate the AccessKit-focused history row"
        );
        assert_eq!(
            selected_entry(&app.session).map(|entry| entry.id),
            Some(81),
            "{key:?} must select the activated history row"
        );
        let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
        assert!(
            input_has_focus(&ctx),
            "{key:?}: activating a history row must restore editor focus"
        );
    }

    let ctx = egui::Context::default();
    let (mut app, size) = desk_history_accesskit_app(&ctx);
    let (update, _, _, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    let (row_id, _) = find_app_accesskit_node(&update, egui::accesskit::Role::ListItem, "9 + 9");
    let _ = render_chrome_accesskit_frame(
        &ctx,
        &mut app,
        size,
        vec![accesskit_action_event(
            egui::accesskit::Action::Click,
            row_id,
        )],
    );
    assert_eq!(
        app.input, "9 + 9",
        "AccessKit Click must activate history row"
    );
    assert_eq!(
        selected_entry(&app.session).map(|entry| entry.id),
        Some(81),
        "AccessKit Click must select history row"
    );

    let ctx = egui::Context::default();
    let (mut app, size) = desk_history_accesskit_app(&ctx);
    let (_, texts, _, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    let pos = texts
        .iter()
        .find(|text| text.text == "9 + 9")
        .map(|text| text.rect.center())
        .expect("unselected history row text position");
    for events in click_positions(egui::PointerButton::Primary, pos) {
        let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, events);
    }
    assert_eq!(
        app.input, "9 + 9",
        "pointer click must activate history row"
    );
    assert_eq!(
        selected_entry(&app.session).map(|entry| entry.id),
        Some(81),
        "pointer click must select history row"
    );
    let selecting = ctx
        .plugin::<egui::text_selection::LabelSelectionState>()
        .lock()
        .has_selection();
    assert!(
        !selecting,
        "pointer click on history row text must not start label selection"
    );
}

fn outcome_status_entry(id: u64, input: &str, outcome: Outcome) -> HistoryEntry {
    HistoryEntry {
        input: input.to_string(),
        sage_display: input.to_string(),
        outcome,
        ..terminal_entry(id)
    }
}

fn outcome_status_entries() -> Vec<HistoryEntry> {
    vec![
        outcome_status_entry(90, "pending input", Outcome::Pending),
        outcome_status_entry(
            91,
            "value input",
            Outcome::Value {
                latex: Some("7".to_string()),
                text: "7".to_string(),
                stdout: String::new(),
            },
        ),
        outcome_status_entry(
            92,
            "plot input",
            Outcome::Plot {
                image_path: "missing-status-plot.png".into(),
                background: [255, 255, 255],
            },
        ),
        outcome_status_entry(
            93,
            "error input",
            Outcome::Error {
                message: "incompatible units".to_string(),
            },
        ),
        outcome_status_entry(94, "cancelled input", Outcome::Cancelled),
    ]
}

#[test]
fn desk_history_rows_expose_accessible_outcome_status_for_every_outcome() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let size = egui::vec2(1200.0, 900.0);
    let mut app = LocalCasApp::test_app(&ctx);
    set_test_scheme(&ctx, &mut app, "high_contrast");
    app.settings.layout = LayoutMode::Desk;
    app.help_open = false;
    app.session = Session::new(outcome_status_entries());
    app.session.select(Some(94));
    set_editor_input_at(&mut app, "cancelled input", "cancelled input".len());
    for _ in 0..2 {
        let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    }
    let (update, _, _, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    for (input, detail) in [
        ("pending input", "Pending"),
        ("value input", "Result"),
        ("plot input", "Plot"),
        ("error input", "Error: incompatible units"),
        ("cancelled input", "Cancelled"),
    ] {
        let (_, node) = find_app_accesskit_node(&update, egui::accesskit::Role::ListItem, input);
        let expected = format!("{input}\nBackend: SageMath\nSage: {input}\nStatus: {detail}");
        assert_eq!(
            node.description(),
            Some(expected.as_str()),
            "history row {input:?} must expose its outcome status"
        );
    }
}

#[test]
fn rail_outcome_cards_expose_accessible_status_for_every_outcome() {
    let cases = [
        ("pending input", Outcome::Pending, "Pending", "Pending"),
        (
            "value input",
            Outcome::Value {
                latex: Some("7".to_string()),
                text: "7".to_string(),
                stdout: String::new(),
            },
            "Result",
            "Result",
        ),
        (
            "plot input",
            Outcome::Plot {
                image_path: "missing-status-plot.png".into(),
                background: [255, 255, 255],
            },
            "Plot",
            "Plot",
        ),
        (
            "error input",
            Outcome::Error {
                message: "incompatible units".to_string(),
            },
            "Error",
            "Error: incompatible units",
        ),
        (
            "cancelled input",
            Outcome::Cancelled,
            "Cancelled",
            "Cancelled",
        ),
    ];
    for (index, (input, outcome, status, detail)) in cases.into_iter().enumerate() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let size = egui::vec2(1200.0, 900.0);
        let mut app = LocalCasApp::test_app(&ctx);
        set_test_scheme(&ctx, &mut app, "high_contrast");
        app.settings.layout = LayoutMode::Rail;
        app.help_open = false;
        let id = 110 + index as u64;
        app.session = Session::new(vec![outcome_status_entry(id, input, outcome)]);
        app.session.select(Some(id));
        set_editor_input_at(&mut app, input, input.len());
        for _ in 0..2 {
            let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
        }
        let (update, _, _, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
        let (_, node) = find_app_accesskit_node(&update, egui::accesskit::Role::Status, status);
        assert_eq!(
            node.description(),
            Some(detail),
            "rail outcome card {input:?} must expose status detail"
        );
        assert!(
            !node.is_hidden(),
            "rail outcome card {input:?} status must not be hidden"
        );
    }
}

#[test]
fn desk_history_and_result_header_render_distinct_status_glyphs_across_schemes_and_sizes() {
    for scheme_id in ["high_contrast", "white_paper", "dark_laboratory"] {
        let scheme = crate::app::scheme::scheme_by_id(scheme_id);
        let colors = crate::app::scheme::status_colors(&scheme);
        let expected = [
            ("…", colors.pending),
            ("●", colors.success),
            ("▲", colors.plot),
            ("×", colors.error),
            ("○", colors.cancelled),
        ];
        for size in [egui::vec2(1100.0, 760.0), egui::vec2(720.0, 520.0)] {
            let ctx = egui::Context::default();
            let mut app = LocalCasApp::test_app(&ctx);
            set_test_scheme(&ctx, &mut app, scheme_id);
            app.settings.layout = LayoutMode::Desk;
            app.help_open = false;
            app.session = Session::new(outcome_status_entries());
            app.session.select(Some(94));
            set_editor_input_at(&mut app, "cancelled input", "cancelled input".len());
            for _ in 0..2 {
                let _ = render_chrome_rich_focused(&ctx, &mut app, size, vec![]);
            }
            let (texts, _, _, _) = render_chrome_rich_focused(&ctx, &mut app, size, vec![]);
            let rendered: std::collections::BTreeSet<&str> = expected
                .iter()
                .filter_map(|(glyph, _)| {
                    texts
                        .iter()
                        .any(|text| text.text == *glyph)
                        .then_some(*glyph)
                })
                .collect();
            assert_eq!(
                rendered.len(),
                expected.len(),
                "scheme {scheme_id} size {size:?}: every distinct outcome glyph must render; got {rendered:?}"
            );
            for (glyph, color) in expected {
                let matching: Vec<&RenderedAppText> =
                    texts.iter().filter(|text| text.text == glyph).collect();
                assert!(
                    matching.iter().any(|text| text.color == color),
                    "scheme {scheme_id} size {size:?}: glyph {glyph:?} missing expected color {color:?}"
                );
                assert!(
                    matching
                        .iter()
                        .all(|text| text.rect.height() <= 28.0 && text.rect.width() > 0.0),
                    "scheme {scheme_id} size {size:?}: glyph {glyph:?} must fit the compact rows"
                );
            }
        }
    }
}

#[test]
fn inline_help_strip_exposes_full_text_via_accesskit_and_tooltip_without_focus_or_wrapping() {
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        for (size_label, size) in [
            ("standard", egui::vec2(1100.0, 760.0)),
            ("minimum", egui::vec2(720.0, 520.0)),
            ("narrow", egui::vec2(360.0, 520.0)),
        ] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            let scheme = scheme_by_id("dark_laboratory");
            apply_visuals(&ctx, &scheme);
            let mut app = app_with_assist_constants(&ctx);
            app.help_open = false;
            app.settings.layout = layout;
            warm_assist_input(&ctx, &mut app, layout, size);
            set_editor_input_at(&mut app, "normal(0, 1, x)", 3);
            for _ in 0..2 {
                let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
            }
            let (update, texts, _, _, _) =
                render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
            let node = update
                .nodes
                .iter()
                .find_map(|(_, node)| {
                    (node.role() == egui::accesskit::Role::Label
                        && node.value() == Some(INLINE_NORMAL_LINE)
                        && node.description() == Some(INLINE_NORMAL_LINE))
                    .then_some(node)
                })
                .unwrap_or_else(|| {
                    panic!(
                        "{layout:?} {size_label}: inline strip missing full AccessKit text/description"
                    )
                });
            assert!(
                !node.supports_action(egui::accesskit::Action::Focus),
                "{layout:?} {size_label}: inline strip must stay inert (no Focus)"
            );
            assert!(
                !node.supports_action(egui::accesskit::Action::Click),
                "{layout:?} {size_label}: inline strip must stay inert (no Click)"
            );
            assert!(
                !node.is_hidden(),
                "{layout:?} {size_label}: inline strip must be exposed to accessibility"
            );
            let strip = texts
                .iter()
                .find(|text| text.text == INLINE_NORMAL_LINE)
                .unwrap_or_else(|| {
                    panic!("{layout:?} {size_label}: inline strip was not rendered")
                });
            assert!(
                strip.rect.height() <= 24.0,
                "{layout:?} {size_label}: inline strip wrapped: {:?}",
                strip.rect
            );
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            assert!(
                strip.rect.min.x >= screen.min.x - 1.0 && strip.rect.max.x <= screen.max.x + 1.0,
                "{layout:?} {size_label}: inline strip escaped screen: {:?} vs {:?}",
                strip.rect,
                screen
            );
        }
    }

    let ctx = egui::Context::default();
    ctx.all_styles_mut(|style| {
        style.interaction.tooltip_delay = 0.0;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let layout = LayoutMode::Rail;
    let size = egui::vec2(360.0, 520.0);
    let mut app = app_with_assist_constants(&ctx);
    app.help_open = false;
    app.settings.layout = layout;
    warm_assist_input(&ctx, &mut app, layout, size);
    set_editor_input_at(&mut app, "normal(0, 1, x)", 3);
    let _ = render_for_layout(&ctx, &mut app, layout, size, vec![]);
    let texts = render_for_layout(&ctx, &mut app, layout, size, vec![]);
    let strip_rect = inline_text_rect(&texts, INLINE_NORMAL_LINE)
        .unwrap_or_else(|| panic!("narrow inline strip missing: {texts:?}"));
    assert!(
        strip_rect.height() <= 24.0,
        "narrow inline strip must keep one row: {strip_rect:?}"
    );
    let mut hover_frames = Vec::new();
    for _ in 0..3 {
        let hovered = render_for_layout(
            &ctx,
            &mut app,
            layout,
            size,
            vec![egui::Event::PointerMoved(strip_rect.center())],
        );
        hover_frames.push(
            hovered
                .into_iter()
                .map(|(text, _)| text)
                .collect::<Vec<_>>(),
        );
    }
    assert!(
        hover_frames.iter().any(|frame| {
            frame
                .iter()
                .filter(|text| text.as_str() == INLINE_NORMAL_LINE)
                .count()
                >= 2
        }),
        "hovering inline strip must show full-text tooltip; frames: {hover_frames:?}"
    );
}

#[test]
fn desk_long_history_and_result_header_inputs_stay_inside_window_with_full_accesskit_text() {
    let long_input = format!("integrate({} + 1, x)", "sin(x)^2 + cos(x)^2 + ".repeat(8));
    let long_code = format!("{} + 1", "sin(x)**2 + cos(x)**2 + ".repeat(8));
    for size in [egui::vec2(1100.0, 760.0), egui::vec2(720.0, 520.0)] {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut app = LocalCasApp::test_app(&ctx);
        set_test_scheme(&ctx, &mut app, "high_contrast");
        app.settings.layout = LayoutMode::Desk;
        app.help_open = false;
        let mut entry = terminal_entry(401);
        entry.input = long_input.clone();
        entry.sage_display = long_code.clone();
        app.session = Session::new(vec![entry]);
        app.session.select(Some(401));
        set_editor_input_at(&mut app, "1 + 1", 5);
        for _ in 0..2 {
            let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
        }
        let (update, texts, _, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
        let expected_description =
            format!("{long_input}\nBackend: SageMath\nSage: {long_code}\nStatus: Result");
        let (_, row) = find_app_accesskit_node(
            &update,
            egui::accesskit::Role::ListItem,
            long_input.as_str(),
        );
        assert_eq!(row.description(), Some(expected_description.as_str()));
        assert_eq!(row.is_selected(), Some(true));
        let header_node = update
            .nodes
            .iter()
            .find_map(|(_, node)| {
                (node.role() == egui::accesskit::Role::Label
                    && node.value() == Some(long_input.as_str())
                    && node.description() == Some(long_input.as_str()))
                .then_some(node)
            })
            .unwrap_or_else(|| {
                panic!(
                    "size {size:?}: result header input missing full AccessKit label/description"
                )
            });
        assert!(
            !header_node.is_hidden(),
            "size {size:?}: result header input must remain exposed"
        );
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        for text in texts
            .iter()
            .filter(|text| text.text == long_input || text.text == "SageMath")
        {
            assert!(
                text.rect.min.x >= screen.min.x - 1.0
                    && text.rect.max.x <= screen.max.x + 1.0
                    && text.rect.min.y >= screen.min.y - 1.0
                    && text.rect.max.y <= screen.max.y + 1.0,
                "size {size:?}: `{}` overflowed window: {:?} vs {:?}",
                text.text,
                text.rect,
                screen
            );
        }
        assert!(
            texts.iter().filter(|text| text.text == "SageMath").count() >= 2,
            "size {size:?}: result header badge must remain rendered; texts: {:?}",
            texts.iter().map(|text| &text.text).collect::<Vec<_>>()
        );
    }
}

#[test]
fn raw_sage_preview_and_rail_history_truncate_with_full_accesskit_and_tooltip_text() {
    let long_code = format!("{} + 1", "integrate(sin(x)^2, x) + ".repeat(6));
    let history_input = format!("sage: {long_code} # history-input");
    let history_display = format!("{long_code} # history-code");
    let preview_input = format!("sage: {long_code} # live-preview");

    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        for size in [egui::vec2(1100.0, 760.0), egui::vec2(720.0, 520.0)] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            let mut app = LocalCasApp::test_app(&ctx);
            set_test_scheme(&ctx, &mut app, "high_contrast");
            app.settings.layout = layout;
            app.help_open = false;
            let mut entry = terminal_entry(402);
            entry.kind = crate::mathlang::CalculationKind::RawSage;
            entry.input = history_input.clone();
            entry.sage_display = history_display.clone();
            entry.latex = None;
            entry.outcome = Outcome::Value {
                latex: None,
                text: "history result".to_string(),
                stdout: String::new(),
            };
            app.session = Session::new(vec![entry]);
            app.session.select(Some(402));
            for _ in 0..2 {
                let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
            }
            set_editor_input_at(&mut app, &preview_input, preview_input.len());
            for _ in 0..2 {
                let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
            }
            let (update, texts, _, _, _) =
                render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
            let compiled_display = app
                .compiled_input
                .as_ref()
                .and_then(|(_, result)| result.as_ref().ok())
                .map(|compiled| {
                    assert!(
                        matches!(compiled.kind, crate::mathlang::CalculationKind::RawSage),
                        "{layout:?} {size:?}: preview fixture must be raw Sage"
                    );
                    compiled.sage_display.clone()
                })
                .unwrap_or_else(|| {
                    panic!("{layout:?} {size:?}: raw Sage preview failed to compile")
                });
            let preview_text = texts
                .iter()
                .find(|text| text.text == compiled_display)
                .unwrap_or_else(|| {
                    panic!(
                        "{layout:?} {size:?}: raw Sage preview text missing; texts: {:?}",
                        texts.iter().map(|text| &text.text).collect::<Vec<_>>()
                    )
                });
            assert!(
                preview_text.rect.height() <= 24.0,
                "{layout:?} {size:?}: raw Sage preview must stay one row: {:?}",
                preview_text.rect
            );
            assert!(
                preview_text.rect.min.x >= -1.0 && preview_text.rect.max.x <= size.x + 1.0,
                "{layout:?} {size:?}: raw Sage preview escaped width: {:?}",
                preview_text.rect
            );
            assert!(
                update.nodes.iter().any(|(_, node)| {
                    node.role() == egui::accesskit::Role::Label
                        && node.value() == Some(compiled_display.as_str())
                        && node.description() == Some(compiled_display.as_str())
                        && !node.is_hidden()
                }),
                "{layout:?} {size:?}: raw Sage preview missing full AccessKit text/description"
            );
            assert!(
                update.nodes.iter().any(|(_, node)| {
                    node.role() == egui::accesskit::Role::Label
                        && node.value() == Some(history_input.as_str())
                        && node.description() == Some(history_input.as_str())
                        && !node.is_hidden()
                }),
                "{layout:?} {size:?}: history input missing full AccessKit text/description"
            );
            if layout == LayoutMode::Rail {
                if let Some(input_text) = texts.iter().find(|text| text.text == history_input) {
                    assert!(
                        input_text.rect.min.x >= -1.0 && input_text.rect.max.x <= size.x + 1.0,
                        "rail history input escaped width: {:?}",
                        input_text.rect
                    );
                }
                assert!(
                    update.nodes.iter().any(|(_, node)| {
                        node.role() == egui::accesskit::Role::Label
                            && node.value() == Some(history_display.as_str())
                            && node.description() == Some(history_display.as_str())
                            && !node.is_hidden()
                    }),
                    "{size:?}: rail raw Sage history display missing full AccessKit text/description"
                );
                if let Some(history_display_text) =
                    texts.iter().find(|text| text.text == history_display)
                {
                    assert!(
                        history_display_text.rect.height() <= 24.0,
                        "rail raw Sage history display must stay one row: {:?}",
                        history_display_text.rect
                    );
                }
            } else {
                let (_, row) = find_app_accesskit_node(
                    &update,
                    egui::accesskit::Role::ListItem,
                    history_input.as_str(),
                );
                let description = row.description().unwrap_or("");
                assert!(
                    description.contains(&history_display)
                        && description.contains("Status: Result"),
                    "{size:?}: desk history row missing full Sage code/status: {description:?}"
                );
            }
        }
    }

    // Hover tooltips remain full text at narrow widths.
    let ctx = egui::Context::default();
    ctx.all_styles_mut(|style| {
        style.interaction.tooltip_delay = 0.0;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let size = egui::vec2(360.0, 900.0);
    let mut app = LocalCasApp::test_app(&ctx);
    app.settings.layout = LayoutMode::Rail;
    app.help_open = false;
    let mut entry = terminal_entry(403);
    entry.kind = crate::mathlang::CalculationKind::RawSage;
    entry.input = history_input.clone();
    entry.sage_display = history_display.clone();
    entry.latex = None;
    entry.outcome = Outcome::Value {
        latex: None,
        text: "history result".to_string(),
        stdout: String::new(),
    };
    app.session = Session::new(vec![entry]);
    app.session.select(Some(403));
    let _ = render_rail(&ctx, &mut app, size, vec![]);
    let _ = render_rail(&ctx, &mut app, size, vec![]);
    set_editor_input_at(&mut app, &preview_input, preview_input.len());
    let _ = render_rail(&ctx, &mut app, size, vec![]);
    let texts = render_rail(&ctx, &mut app, size, vec![]);
    let compiled_display = app
        .compiled_input
        .as_ref()
        .and_then(|(_, result)| result.as_ref().ok())
        .map(|compiled| compiled.sage_display.clone())
        .expect("raw Sage preview fixture");
    let input_rect = texts
        .iter()
        .find(|(text, _)| text == &history_input)
        .map(|(_, rect)| *rect)
        .unwrap_or_else(|| {
            panic!(
                "rail history input text; texts: {:?}",
                texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
            )
        });
    let preview_rect = texts
        .iter()
        .find(|(text, _)| text == &compiled_display)
        .map(|(_, rect)| *rect)
        .expect("raw Sage preview text");
    let mut input_hover_frames = Vec::new();
    for _ in 0..3 {
        let hovered = render_rail(
            &ctx,
            &mut app,
            size,
            vec![egui::Event::PointerMoved(input_rect.center())],
        );
        input_hover_frames.push(
            hovered
                .into_iter()
                .map(|(text, _)| text)
                .collect::<Vec<_>>(),
        );
    }
    assert!(
        input_hover_frames.iter().any(|frame| {
            frame
                .iter()
                .filter(|text| text.as_str() == history_input.as_str())
                .count()
                >= 2
        }),
        "rail history input tooltip must show full input; frames: {input_hover_frames:?}"
    );
    let mut preview_hover_frames = Vec::new();
    for _ in 0..3 {
        let hovered = render_rail(
            &ctx,
            &mut app,
            size,
            vec![egui::Event::PointerMoved(preview_rect.center())],
        );
        preview_hover_frames.push(
            hovered
                .into_iter()
                .map(|(text, _)| text)
                .collect::<Vec<_>>(),
        );
    }
    assert!(
        preview_hover_frames.iter().any(|frame| {
            frame
                .iter()
                .filter(|text| text.as_str() == compiled_display.as_str())
                .count()
                >= 2
        }),
        "raw Sage preview tooltip must show full code; frames: {preview_hover_frames:?}"
    );
}

#[test]
fn error_status_pill_opens_settings_with_pointer_keyboard_and_accesskit() {
    for status in [
        BackendStatus::Error(
            "failed to find a SageMath interpreter: tried python3, python, /usr/bin/python"
                .to_string(),
        ),
        BackendStatus::Error("worker crashed during initialization".to_string()),
    ] {
        let expected_text = crate::app::status_text_for_backend(BackendId::Sage, &status);
        let expected_detail = status_detail(&status).expect("error detail").to_string();
        assert!(
            expected_text.contains("SageMath") && expected_text.contains("check Settings"),
            "unexpected status text: {expected_text}"
        );

        for key in [egui::Key::Space, egui::Key::Enter] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            let size = egui::vec2(720.0, 520.0);
            let mut app = LocalCasApp::test_app(&ctx);
            app.help_open = false;
            app.status = status.clone();
            for _ in 0..2 {
                let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
            }
            let (update, _, _, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
            let (node_id, node) = find_app_accesskit_node(
                &update,
                egui::accesskit::Role::Button,
                expected_text.as_str(),
            );
            assert_eq!(
                node.description(),
                Some(expected_detail.as_str()),
                "error pill {expected_text:?} must expose full detail"
            );
            assert!(
                node.supports_action(egui::accesskit::Action::Focus),
                "error pill {expected_text:?} must support Focus"
            );
            assert!(
                node.supports_action(egui::accesskit::Action::Click),
                "error pill {expected_text:?} must support Click"
            );
            let _ = render_chrome_accesskit_frame(
                &ctx,
                &mut app,
                size,
                vec![accesskit_action_event(
                    egui::accesskit::Action::Focus,
                    node_id,
                )],
            );
            let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
            let _ = render_chrome_accesskit_frame(
                &ctx,
                &mut app,
                size,
                vec![assist_key(key, egui::Modifiers::NONE)],
            );
            assert!(
                app.settings_open,
                "{key:?} on focused error pill {expected_text:?} must open Settings"
            );
        }

        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let size = egui::vec2(720.0, 520.0);
        let mut app = LocalCasApp::test_app(&ctx);
        app.help_open = false;
        app.status = status.clone();
        for _ in 0..2 {
            let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
        }
        let (update, _, _, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
        let (node_id, _) = find_app_accesskit_node(
            &update,
            egui::accesskit::Role::Button,
            expected_text.as_str(),
        );
        let _ = render_chrome_accesskit_frame(
            &ctx,
            &mut app,
            size,
            vec![accesskit_action_event(
                egui::accesskit::Action::Click,
                node_id,
            )],
        );
        assert!(
            app.settings_open,
            "AccessKit Click on error pill {expected_text:?} must open Settings"
        );

        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let size = egui::vec2(720.0, 520.0);
        let mut app = LocalCasApp::test_app(&ctx);
        app.help_open = false;
        app.status = status.clone();
        let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
        let (_, texts, _, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
        let pos = texts
            .iter()
            .find(|text| text.text == expected_text)
            .map(|text| text.rect.center())
            .unwrap_or_else(|| panic!("status pill text {expected_text:?} not rendered"));
        for events in click_positions(egui::PointerButton::Primary, pos) {
            let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, events);
        }
        assert!(
            app.settings_open,
            "pointer click on error pill {expected_text:?} must open Settings"
        );
        assert!(
            app.replay_warning.is_none(),
            "opening Settings from status pill must not alter replay state"
        );
    }
}

#[test]
fn non_error_status_pill_stays_non_actionable_and_exposes_visible_text() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let size = egui::vec2(1100.0, 760.0);
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    app.status = BackendStatus::Ready {
        version: "10.10".to_string(),
    };
    for _ in 0..2 {
        let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    }
    let (update, texts, _, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    assert!(texts.iter().any(|text| text.text == "● SageMath 10.10"));
    let (_, node) =
        find_app_accesskit_node(&update, egui::accesskit::Role::Status, "● SageMath 10.10");
    assert!(
        !node.supports_action(egui::accesskit::Action::Focus),
        "ready status pill must stay non-focusable"
    );
    assert!(
        !node.supports_action(egui::accesskit::Action::Click),
        "ready status pill must stay non-clickable"
    );
    let pos = texts
        .iter()
        .find(|text| text.text == "● SageMath 10.10")
        .map(|text| text.rect.center())
        .expect("ready pill text");
    for events in click_positions(egui::PointerButton::Primary, pos) {
        let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, events);
    }
    assert!(
        !app.settings_open,
        "clicking a ready status pill must not open Settings"
    );
}

#[test]
fn replay_warning_shows_severity_detail_and_dismisses_with_keyboard_and_pointer() {
    let long_warning = "The previous session could not be fully replayed because a pending assignment referenced a deleted backend helper; completed entries remain visible and unchanged";
    for key in [egui::Key::Space, egui::Key::Enter] {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let size = egui::vec2(360.0, 520.0);
        let mut app = LocalCasApp::test_app(&ctx);
        app.help_open = false;
        app.replay_warning = Some(long_warning.to_string());
        for _ in 0..2 {
            let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
        }
        let (update, texts, _, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
        assert!(
            texts.iter().any(|text| text.text.contains("Warning")),
            "{key:?}: replay warning must show visible severity; texts: {:?}",
            texts.iter().map(|text| &text.text).collect::<Vec<_>>()
        );
        assert!(
            texts
                .iter()
                .any(|text| text.text == "Session state partially restored"),
            "{key:?}: replay warning summary missing"
        );
        assert!(
            texts.iter().any(|text| text.text == long_warning),
            "{key:?}: replay warning detail must be visible without hover; texts: {:?}",
            texts.iter().map(|text| &text.text).collect::<Vec<_>>()
        );
        assert!(
            update.nodes.iter().any(|(_, node)| {
                node.role() == egui::accesskit::Role::Label
                    && node.value() == Some(long_warning)
                    && !node.is_hidden()
            }),
            "{key:?}: replay warning detail must be exposed to accesskit"
        );
        let (dismiss_id, dismiss) =
            find_app_accesskit_node(&update, egui::accesskit::Role::Button, "Dismiss");
        assert!(
            dismiss.supports_action(egui::accesskit::Action::Focus),
            "{key:?}: Dismiss must be keyboard focusable"
        );
        assert!(
            dismiss.supports_action(egui::accesskit::Action::Click),
            "{key:?}: Dismiss must support click"
        );
        let _ = render_chrome_accesskit_frame(
            &ctx,
            &mut app,
            size,
            vec![accesskit_action_event(
                egui::accesskit::Action::Focus,
                dismiss_id,
            )],
        );
        let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
        let _ = render_chrome_accesskit_frame(
            &ctx,
            &mut app,
            size,
            vec![assist_key(key, egui::Modifiers::NONE)],
        );
        assert_eq!(
            app.replay_warning, None,
            "{key:?} on focused Dismiss must clear replay warning"
        );
        let (_, after, _, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
        assert!(
            !after
                .iter()
                .any(|text| text.text == "Session state partially restored"),
            "{key:?}: dismissed replay warning must stay hidden"
        );
    }

    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let size = egui::vec2(720.0, 520.0);
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    app.replay_warning = Some(long_warning.to_string());
    let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    let (_, texts, _, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    let pos = texts
        .iter()
        .find(|text| text.text == "Dismiss")
        .map(|text| text.rect.center())
        .expect("Dismiss button text");
    for events in click_positions(egui::PointerButton::Primary, pos) {
        let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, events);
    }
    assert_eq!(
        app.replay_warning, None,
        "pointer click on Dismiss must clear replay warning"
    );
}

#[test]
fn header_notices_wrap_and_stay_inside_narrow_windows_with_full_accesskit_text() {
    let settings_error = "Could not save settings: permission denied while writing /home/example/.config/localcas/settings.json because the directory is read-only and the backup file could not be replaced; check file ownership and available disk space";
    let replay_warning = "The previous session could not be fully replayed because a pending assignment referenced a missing custom backend helper and several dependent assignments were skipped while completed results remain visible";
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        for size in [
            egui::vec2(1100.0, 760.0),
            egui::vec2(720.0, 520.0),
            egui::vec2(360.0, 1000.0),
        ] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            let dir = test_output_dir("header-notices-wrap");
            let config = dir.join("config");
            write_user_manifest(
                &config,
                "broken_manifest_with_a_very_long_file_name_for_header_wrapping.toml",
                "schema_version = 2\n[backend]\nid = \"broken\"\n",
            );
            let registry = load_app_registry(&config);
            let manifest_errors: Vec<String> = registry
                .user_errors()
                .iter()
                .map(|error| error.to_string())
                .collect();
            assert!(!manifest_errors.is_empty());

            let mut app = LocalCasApp::test_app(&ctx);
            set_test_scheme(&ctx, &mut app, "high_contrast");
            app.settings.layout = layout;
            app.help_open = false;
            app.config_dir = config;
            app.registry = registry;
            app.settings_error = Some(settings_error.to_string());
            app.replay_warning = Some(replay_warning.to_string());
            for _ in 0..2 {
                let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
            }
            let (update, texts, _, _, _) =
                render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            for label in ["Settings", "Examples", "Export", "Help", "Dismiss"] {
                let text = texts
                    .iter()
                    .find(|text| text.text == label)
                    .unwrap_or_else(|| {
                        panic!(
                            "{layout:?} {size:?}: missing {label:?}; texts: {:?}",
                            texts.iter().map(|text| &text.text).collect::<Vec<_>>()
                        )
                    });
                assert!(
                    text.rect.min.x >= screen.min.x - 1.0
                        && text.rect.max.x <= screen.max.x + 1.0
                        && text.rect.min.y >= screen.min.y - 1.0
                        && text.rect.max.y <= screen.max.y + 1.0,
                    "{layout:?} {size:?}: {label:?} escaped window: {:?} vs {:?}",
                    text.rect,
                    screen
                );
            }
            for (name, full_text) in [
                ("settings error", settings_error),
                ("replay warning", replay_warning),
            ] {
                let text = texts
                    .iter()
                    .find(|text| text.text == full_text)
                    .unwrap_or_else(|| {
                        panic!(
                            "{layout:?} {size:?}: missing wrapped {name}; texts: {:?}",
                            texts.iter().map(|text| &text.text).collect::<Vec<_>>()
                        )
                    });
                assert!(
                    text.rect.min.x >= screen.min.x - 1.0
                        && text.rect.max.x <= screen.max.x + 1.0
                        && text.rect.min.y >= screen.min.y - 1.0
                        && text.rect.max.y <= screen.max.y + 1.0,
                    "{layout:?} {size:?}: {name} escaped window: {:?}",
                    text.rect
                );
                if size.x < 800.0 {
                    assert!(
                        text.rect.height() > 26.0,
                        "{layout:?} {size:?}: {name} must wrap instead of truncating: {:?}",
                        text.rect
                    );
                }
                assert!(
                    update.nodes.iter().any(|(_, node)| {
                        node.role() == egui::accesskit::Role::Label
                            && node.value() == Some(full_text)
                            && !node.is_hidden()
                    }),
                    "{layout:?} {size:?}: {name} missing full accesskit text"
                );
            }
            for (index, error) in manifest_errors.iter().enumerate() {
                let text = texts
                    .iter()
                    .find(|text| text.text == *error)
                    .unwrap_or_else(|| {
                        panic!(
                            "{layout:?} {size:?}: manifest error {index} must be visible without hover; texts: {:?}",
                            texts.iter().map(|text| &text.text).collect::<Vec<_>>()
                        )
                    });
                assert!(
                    text.rect.min.x >= screen.min.x - 1.0
                        && text.rect.max.x <= screen.max.x + 1.0
                        && text.rect.max.y <= screen.max.y + 1.0,
                    "{layout:?} {size:?}: manifest error escaped window: {:?}",
                    text.rect
                );
                assert!(
                    update.nodes.iter().any(|(_, node)| {
                        node.role() == egui::accesskit::Role::Label
                            && node.value() == Some(error.as_str())
                            && !node.is_hidden()
                    }),
                    "{layout:?} {size:?}: manifest error {index} missing full accesskit text"
                );
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

fn write_plot_resize_test_png(path: &Path, width: u32, height: u32) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    let rgba = vec![80u8, 140, 200, 255]
        .into_iter()
        .cycle()
        .take((width * height * 4) as usize)
        .collect::<Vec<_>>();
    image::save_buffer_with_format(
        path,
        &rgba,
        width,
        height,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .unwrap();
}

fn plot_resize_entry(id: u64, path: &Path) -> HistoryEntry {
    HistoryEntry {
        id,
        backend: BackendId::Sage,
        input: "plot(sin(x), x=-2..2)".to_string(),
        latex: None,
        sage_display: "plot(sin(x), x=-2..2)".to_string(),
        kind: crate::mathlang::CalculationKind::Plot,
        outcome: Outcome::Plot {
            image_path: path.to_path_buf(),
            background: [12, 13, 14],
        },
        created_at_secs: id,
    }
}

fn plot_resize_image_rect(fills: &[AppRectFill]) -> egui::Rect {
    let background = crate::app::scheme::color32([12, 13, 14]);
    fills
        .iter()
        .filter(|fill| {
            fill.fill == background && fill.rect.width() > 20.0 && fill.rect.height() > 20.0
        })
        .max_by(|left, right| left.rect.area().total_cmp(&right.rect.area()))
        .map(|fill| fill.rect)
        .unwrap_or_else(|| panic!("missing plot image background fill; fills: {fills:?}"))
}

fn assert_plot_aspect(rect: egui::Rect, natural: egui::Vec2, context: &str) {
    let expected = natural.x / natural.y;
    let actual = rect.width() / rect.height();
    assert!(
        (actual - expected).abs() < 0.02,
        "{context}: aspect {actual:.3} != expected {expected:.3} (rect {rect:?})"
    );
}

#[test]
fn plot_picture_resize_handle_is_visible_accessible_and_themed_in_rail_and_desk() {
    let dir = test_output_dir("plot-resize-render");
    let image_path = dir.join("plot.png");
    write_plot_resize_test_png(&image_path, 500, 350);
    let natural = egui::vec2(500.0, 350.0);
    let entry = plot_resize_entry(601, &image_path);
    let handle_id = super::plot_image_resize::plot_resize_handle_id(601);

    for scheme in all_schemes() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut app = LocalCasApp::test_app(&ctx);
        app.help_open = false;
        app.session = Session::new(vec![entry.clone()]);
        app.session.select(Some(601));
        set_test_scheme(&ctx, &mut app, scheme.id);
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            app.settings.layout = layout;
            let size = egui::vec2(1100.0, 760.0);
            let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
            let (update, texts, fills, _strokes, _) =
                render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
            let (_, node) = find_app_accesskit_node(
                &update,
                egui::accesskit::Role::Button,
                super::plot_image_resize::PLOT_IMAGE_HANDLE_LABEL,
            );
            assert!(!node.is_hidden(), "{} {layout:?}: handle hidden", scheme.id);
            assert!(
                !node.is_disabled(),
                "{} {layout:?}: handle disabled",
                scheme.id
            );
            assert!(
                node.supports_action(egui::accesskit::Action::Focus),
                "{} {layout:?}: handle must support Focus",
                scheme.id
            );
            let description = node.description().unwrap_or_default();
            assert!(
                description.contains("Current size") && description.contains("arrow keys"),
                "{} {layout:?}: handle description missing size/keyboard hints: {description}",
                scheme.id
            );
            let image_rect = plot_resize_image_rect(&fills);
            assert_plot_aspect(image_rect, natural, &format!("{} {layout:?}", scheme.id));
            let handle_rect = ctx
                .read_response(handle_id)
                .expect("plot resize handle response")
                .rect;
            assert!(
                (handle_rect.max.x - image_rect.max.x).abs() < 1.5
                    && (handle_rect.max.y - image_rect.max.y).abs() < 1.5,
                "{} {layout:?}: handle {handle_rect:?} not at image corner {image_rect:?}",
                scheme.id
            );
            assert!(
                !texts
                    .iter()
                    .any(|text| text.text == super::plot_image_resize::PLOT_IMAGE_RESET_LABEL),
                "{} {layout:?}: reset action must stay hidden at default size",
                scheme.id
            );

            // Focused handle paints a scheme-accent focus stroke, not color-only state.
            ctx.memory_mut(|memory| memory.request_focus(handle_id));
            let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
            let (_, _, _, strokes, focused) =
                render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
            assert_eq!(focused, Some(handle_id));
            let accent = crate::app::scheme::color32(scheme.ui.accent);
            let focused_rect = ctx
                .read_response(handle_id)
                .expect("focused plot resize handle response")
                .rect;
            assert!(
                strokes.iter().any(|stroke| {
                    stroke.color == accent
                        && stroke.width >= 2.0
                        && (stroke.rect.center() - focused_rect.center()).length() < 2.0
                }),
                "{} {layout:?}: missing scheme accent focus stroke on handle {focused_rect:?}",
                scheme.id
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn plot_picture_drag_keyboard_reset_and_narrow_clamp_preserve_history_and_state() {
    let dir = test_output_dir("plot-resize-interaction");
    let image_path = dir.join("plot.png");
    write_plot_resize_test_png(&image_path, 500, 350);
    let natural = egui::vec2(500.0, 350.0);
    let entry = plot_resize_entry(701, &image_path);
    let other = HistoryEntry {
        id: 702,
        input: "2 + 3".to_string(),
        sage_display: "2 + 3".to_string(),
        kind: crate::mathlang::CalculationKind::Expression,
        outcome: Outcome::Value {
            latex: Some("5".to_string()),
            text: "5".to_string(),
            stdout: String::new(),
        },
        ..entry.clone()
    };
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let mut app = LocalCasApp::test_app(&ctx);
    app.help_open = false;
    app.settings.layout = LayoutMode::Desk;
    set_test_scheme(&ctx, &mut app, "high_contrast");
    app.session = Session::new(vec![entry.clone(), other.clone()]);
    app.session.select(Some(701));
    set_editor_input_at(&mut app, "keep draft", "keep draft".len());
    let entries_before = app.session.entries.clone();
    let handle_id = super::plot_image_resize::plot_resize_handle_id(701);
    let size = egui::vec2(1100.0, 1200.0);
    let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    let (_, _, fills, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    let initial_rect = plot_resize_image_rect(&fills);
    assert_plot_aspect(initial_rect, natural, "initial");
    assert!(app.plot_image_resizes.is_empty());
    assert_eq!(app.bridge.submitted_count(), 0);

    // Single click focuses the handle without changing size or state.
    let handle_center = ctx
        .read_response(handle_id)
        .expect("handle response")
        .rect
        .center();
    for events in click_positions(egui::PointerButton::Primary, handle_center) {
        let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, events);
    }
    let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    assert_eq!(ctx.memory(|memory| memory.focused()), Some(handle_id));
    assert!(app.plot_image_resizes.is_empty());
    let (_, _, fills, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    let clicked_rect = plot_resize_image_rect(&fills);
    assert!((clicked_rect.width() - initial_rect.width()).abs() < 1.0);

    // Drag the corner handle +120 points horizontally.
    let start_center = ctx
        .read_response(handle_id)
        .expect("handle response")
        .rect
        .center();
    let _ = render_chrome_accesskit_frame(
        &ctx,
        &mut app,
        size,
        vec![egui::Event::PointerMoved(start_center)],
    );
    let _ = render_chrome_accesskit_frame(
        &ctx,
        &mut app,
        size,
        vec![egui::Event::PointerButton {
            pos: start_center,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    let _ = render_chrome_accesskit_frame(
        &ctx,
        &mut app,
        size,
        vec![egui::Event::PointerMoved(
            start_center + egui::vec2(40.0, 0.0),
        )],
    );
    let _ = render_chrome_accesskit_frame(
        &ctx,
        &mut app,
        size,
        vec![egui::Event::PointerMoved(
            start_center + egui::vec2(120.0, 0.0),
        )],
    );
    let _ = render_chrome_accesskit_frame(
        &ctx,
        &mut app,
        size,
        vec![egui::Event::PointerButton {
            pos: start_center + egui::vec2(120.0, 0.0),
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    let (_, texts, fills, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    let resized_rect = plot_resize_image_rect(&fills);
    let resized_state = app
        .plot_image_resizes
        .get(&701)
        .copied()
        .expect("drag should record session-local resize width");
    assert!(
        (resized_state.width - (initial_rect.width() + 120.0)).abs() < 3.0,
        "dragged width {} vs initial {} + 120",
        resized_state.width,
        initial_rect.width()
    );
    assert!((resized_rect.width() - resized_state.width).abs() < 1.0);
    assert!(resized_rect.width() > initial_rect.width() + 100.0);
    assert_plot_aspect(resized_rect, natural, "after drag");
    assert!(texts
        .iter()
        .any(|text| text.text == super::plot_image_resize::PLOT_IMAGE_RESET_LABEL));
    assert_eq!(app.session.entries, entries_before);
    assert_eq!(app.session.selected, Some(701));
    assert_eq!(app.input, "keep draft");
    assert_eq!(app.bridge.submitted_count(), 0);
    let resized_handle_rect = ctx
        .read_response(handle_id)
        .expect("resized handle response")
        .rect;
    assert!((resized_handle_rect.max.x - resized_rect.max.x).abs() < 1.5);
    assert!((resized_handle_rect.max.y - resized_rect.max.y).abs() < 1.5);

    // Huge drags clamp to the maximum size and stay clamped.
    let drag_handle_huge = |app: &mut LocalCasApp, dx: f32, render_ctx: &egui::Context| {
        // Settle the widget rect after any prior geometry change before reading it.
        let _ = render_chrome_accesskit_frame(render_ctx, app, size, vec![]);
        let _ = render_chrome_accesskit_frame(render_ctx, app, size, vec![]);
        let center = render_ctx
            .read_response(handle_id)
            .expect("handle response")
            .rect
            .center();
        let _ = render_chrome_accesskit_frame(
            render_ctx,
            app,
            size,
            vec![egui::Event::PointerMoved(center)],
        );
        let _ = render_chrome_accesskit_frame(
            render_ctx,
            app,
            size,
            vec![egui::Event::PointerButton {
                pos: center,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        let _ = render_chrome_accesskit_frame(
            render_ctx,
            app,
            size,
            vec![egui::Event::PointerMoved(
                center + egui::vec2(30.0 * dx.signum(), 0.0),
            )],
        );
        let _ = render_chrome_accesskit_frame(
            render_ctx,
            app,
            size,
            vec![egui::Event::PointerMoved(center + egui::vec2(dx, 0.0))],
        );
        let _ = render_chrome_accesskit_frame(
            render_ctx,
            app,
            size,
            vec![egui::Event::PointerButton {
                pos: center + egui::vec2(dx, 0.0),
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        let (_, _, fills, _, _) = render_chrome_accesskit_frame(render_ctx, app, size, vec![]);
        plot_resize_image_rect(&fills)
    };
    let max_rect = drag_handle_huge(&mut app, 5000.0, &ctx);
    let max_width = app.plot_image_resizes.get(&701).unwrap().width;
    assert!(
        max_width <= super::plot_image_resize::PLOT_IMAGE_MAX_WIDTH + 0.1,
        "max width {max_width} exceeds cap"
    );
    assert!(
        max_rect.height() <= super::plot_image_resize::PLOT_IMAGE_MAX_HEIGHT + 0.1,
        "max height {} exceeds cap",
        max_rect.height()
    );
    assert_plot_aspect(max_rect, natural, "max clamp");
    let max_rect_again = drag_handle_huge(&mut app, 5000.0, &ctx);
    assert!((max_rect_again.width() - max_rect.width()).abs() < 1.0);
    assert!((app.plot_image_resizes.get(&701).unwrap().width - max_width).abs() < 0.1);

    let min_rect = drag_handle_huge(&mut app, -5000.0, &ctx);
    let min_width = app.plot_image_resizes.get(&701).unwrap().width;
    assert!(
        (min_width - super::plot_image_resize::PLOT_IMAGE_MIN_WIDTH).abs() < 0.2,
        "min width {min_width} should clamp to minimum"
    );
    assert!((min_rect.width() - min_width).abs() < 1.0);
    assert_plot_aspect(min_rect, natural, "min clamp");

    // Keyboard: focus handle, grow by one step, then Enter restores default.
    let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    ctx.memory_mut(|memory| memory.request_focus(handle_id));
    let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    let before_keyboard = app.plot_image_resizes.get(&701).unwrap().width;
    let _ = render_chrome_accesskit_frame(
        &ctx,
        &mut app,
        size,
        vec![assist_key(egui::Key::ArrowRight, egui::Modifiers::NONE)],
    );
    let after_keyboard = app.plot_image_resizes.get(&701).unwrap().width;
    assert!(
        (after_keyboard - (before_keyboard + super::plot_image_resize::PLOT_IMAGE_RESIZE_STEP))
            .abs()
            < 0.2,
        "ArrowRight resize {before_keyboard} -> {after_keyboard}"
    );
    let _ = render_chrome_accesskit_frame(
        &ctx,
        &mut app,
        size,
        vec![assist_key(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    let (_, texts, fills, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    assert!(
        app.plot_image_resizes.is_empty(),
        "Enter should reset plot size"
    );
    let reset_default_rect = plot_resize_image_rect(&fills);
    assert!((reset_default_rect.width() - initial_rect.width()).abs() < 1.0);
    assert!(!texts
        .iter()
        .any(|text| text.text == super::plot_image_resize::PLOT_IMAGE_RESET_LABEL));

    // Visible Reset plot size button restores the default too.
    let _ = drag_handle_huge(&mut app, 80.0, &ctx);
    let (_, texts, _, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    let reset_pos = find_app_text(&texts, super::plot_image_resize::PLOT_IMAGE_RESET_LABEL)
        .rect
        .center();
    for events in click_positions(egui::PointerButton::Primary, reset_pos) {
        let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, events);
    }
    let (_, _, fills, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    assert!(app.plot_image_resizes.is_empty());
    assert!((plot_resize_image_rect(&fills).width() - initial_rect.width()).abs() < 1.0);

    // Session-local state survives entry reselection and clamps in a narrow layout.
    let _ = drag_handle_huge(&mut app, 120.0, &ctx);
    let stored_width = app.plot_image_resizes.get(&701).unwrap().width;
    app.session.select(Some(702));
    let _ = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    app.session.select(Some(701));
    let (_, _, fills, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    assert!((plot_resize_image_rect(&fills).width() - stored_width).abs() < 1.5);

    let narrow_size = egui::vec2(720.0, 520.0);
    let (_, _, fills, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, narrow_size, vec![]);
    let narrow_rect = plot_resize_image_rect(&fills);
    assert!(
        narrow_rect.width() < stored_width,
        "narrow layout should clamp resized plot picture: {} vs {stored_width}",
        narrow_rect.width()
    );
    assert!(narrow_rect.width() <= narrow_size.x);
    assert_plot_aspect(narrow_rect, natural, "narrow clamp");
    assert!(
        (app.plot_image_resizes.get(&701).unwrap().width - stored_width).abs() < 0.1,
        "responsive clamp must not overwrite requested width"
    );
    let (_, _, fills, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    assert!((plot_resize_image_rect(&fills).width() - stored_width).abs() < 1.5);

    // Layout switch keeps the same session-local size and handle.
    app.settings.layout = LayoutMode::Rail;
    let (_, _, fills, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    let rail_rect = plot_resize_image_rect(&fills);
    assert_plot_aspect(rail_rect, natural, "rail layout");
    app.settings.layout = LayoutMode::Desk;
    let (_, _, fills, _, _) = render_chrome_accesskit_frame(&ctx, &mut app, size, vec![]);
    assert!((plot_resize_image_rect(&fills).width() - stored_width).abs() < 1.5);

    assert_eq!(app.session.entries, entries_before);
    assert_eq!(app.bridge.submitted_count(), 0);
    assert_eq!(app.input, "keep draft");
    let _ = std::fs::remove_dir_all(&dir);
}
