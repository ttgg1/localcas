use super::*;

#[test]
fn status_text_matches_bridge_states() {
    assert_eq!(status_text(&BridgeStatus::Starting), "Starting…");
    assert_eq!(
        status_text(&BridgeStatus::Ready {
            version: "10.10".to_string()
        }),
        "● Sage 10.10"
    );
    assert_eq!(
        status_text(&BridgeStatus::Ready {
            version: String::new()
        }),
        "● Sage"
    );
    assert_eq!(status_text(&BridgeStatus::Restarting), "Restarting…");
    assert_eq!(
        status_text(&BridgeStatus::Error(
            "no Python interpreter able to import sage.all was found; tried: ...".to_string()
        )),
        "Sage not found — check Settings"
    );
    let error = BridgeStatus::Error("full probe details".to_string());
    assert_eq!(
        status_text(&error),
        "Sage error — check Settings",
        "non-discovery errors also stay concise"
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

fn render_header(
    ctx: &egui::Context,
    app: &mut LocalCasApp,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> Vec<(String, egui::Rect)> {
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
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    for scheme_id in ["dark_laboratory", "white_paper"] {
        let scheme = scheme_by_id(scheme_id);
        apply_visuals(&ctx, &scheme);
        for layout in [LayoutMode::Rail, LayoutMode::Desk] {
            app.settings.layout = layout;
            for size in [egui::vec2(1100.0, 760.0), egui::vec2(720.0, 520.0)] {
                app.help_open = true;
                app.help_explicit_narrow = false;
                app.tour_targets.clear();
                let output = ctx.run_ui(raw_input(size, vec![]), |ui| {
                    let available_width = ui.ctx().content_rect().width();
                    app.chrome_ui(ui, available_width);
                });
                output.drop_without_applying_deltas();
            }
        }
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
