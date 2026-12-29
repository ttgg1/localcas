use super::*;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

struct TestDir(PathBuf);

impl TestDir {
    fn new(name: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "localcas-tour-test-{}-{}-{}",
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

fn viewport_800() -> egui::Rect {
    egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))
}

#[test]
fn state_transitions_bounds_progress_and_finish_on_last() {
    let mut tour = TourState::default();
    assert!(!tour.active);
    assert_eq!(tour.step, 0);
    assert_eq!(tour.current(), None);
    assert!(
        !tour.skip(),
        "inactive skip needs no completion persistence"
    );
    assert!(!tour.finish(), "inactive finish needs no persistence");

    tour.start();
    assert!(tour.active);
    assert_eq!(tour.step, 0);
    assert_eq!(tour.current(), Some(0));
    assert_eq!(tour.progress_label(7), "1 / 7");

    // Back is bounded at the first step.
    tour.back();
    assert_eq!(tour.step, 0);

    assert!(!tour.next(7));
    assert_eq!(tour.step, 1);
    assert_eq!(tour.current(), Some(1));
    assert_eq!(tour.progress_label(7), "2 / 7");

    tour.back();
    assert_eq!(tour.step, 0);

    // Walking forward reaches the last step, and Next there finishes.
    for expected in 1..7 {
        assert!(!tour.next(7));
        assert_eq!(tour.step, expected);
    }
    assert_eq!(tour.progress_label(7), "7 / 7");
    assert!(tour.next(7), "Next on the last step reports completion");
    assert!(!tour.active);
    assert_eq!(tour.step, 0);
    assert_eq!(tour.current(), None);

    // Skip and Finish also deactivate and report completion.
    tour.start();
    tour.next(3);
    assert!(tour.skip());
    assert!(!tour.active);
    assert_eq!(tour.step, 0);

    tour.start();
    tour.next(3);
    assert!(tour.finish());
    assert!(!tour.active);
    assert_eq!(tour.step, 0);

    // start resets to step 0 even from a stale step.
    tour.step = 5;
    tour.start();
    assert!(tour.active);
    assert_eq!(tour.step, 0);

    // Clamping adapts to a shorter/empty step list safely.
    tour.step = 6;
    tour.clamp(4);
    assert_eq!(tour.step, 3);
    assert!(tour.active);
    tour.clamp(0);
    assert!(!tour.active);
    assert_eq!(tour.step, 0);
}

#[test]
fn layout_steps_cover_required_topics_and_have_unique_ids() {
    assert_eq!(TOUR_DEMO_INPUT, "int 1/(1+x^2) dx");
    assert!(
        crate::mathlang::compile(TOUR_DEMO_INPUT).is_ok(),
        "Try it demo input must compile"
    );

    let rail = steps_for_layout(LayoutMode::Rail);
    let desk = steps_for_layout(LayoutMode::Desk);
    for (layout, steps) in [(LayoutMode::Rail, rail), (LayoutMode::Desk, desk)] {
        assert!(
            (7..=8).contains(&steps.len()),
            "{layout:?} must have 7-8 steps, got {}",
            steps.len()
        );
        let mut ids = std::collections::HashSet::new();
        for step in steps {
            assert!(ids.insert(step.id), "duplicate step id {}", step.id);
            assert!(!step.id.is_empty());
            assert!(!step.title.is_empty(), "empty title in {}", step.id);
            assert!(!step.body.is_empty(), "empty body in {}", step.id);
            assert!(
                TourTarget::ALL.contains(&step.target),
                "unknown target in {}",
                step.id
            );
        }
        let demo_steps: Vec<&TourStep> = steps
            .iter()
            .filter(|step| step.demo_input.is_some())
            .collect();
        assert_eq!(
            demo_steps.len(),
            1,
            "{layout:?} needs exactly one Try it step"
        );
        assert_eq!(demo_steps[0].demo_input, Some(TOUR_DEMO_INPUT));

        let text = steps
            .iter()
            .map(|step| format!("{} {}", step.title, step.body))
            .collect::<Vec<_>>()
            .join(" ")
            .to_ascii_lowercase();
        for needle in [
            "header",
            "logo",
            "status",
            "opens settings",
            "warning severity",
            "dismiss",
            "input card",
            "live typeset preview",
            "enter",
            "ctrl+space",
            "tab",
            "shift+tab",
            "tab or a click accepts",
            "move keyboard focus",
            "up/down",
            "escape",
            "completion popup",
            "history",
            "result",
            "keyboard-focusable",
            "accessible labels",
            "selected state",
            "copy latex",
            "copy typst",
            "copy sage",
            "contextual help",
            "clickable examples",
            "templates",
            "a = 5",
            "phi = const",
            "settings",
            "layout",
            "color scheme",
            "sage",
            "pandoc",
            "examples",
            "formula browser",
            "constants catalog",
            "plots",
            "corner handle",
            "reset plot size",
            "open interactive plot",
            "separate window",
            "pan/zoom",
            "parameter sliders",
            "series visibility",
            "copy actions",
            "raw sage",
            "sage:",
        ] {
            assert!(
                text.contains(needle),
                "{layout:?} tour steps must mention `{needle}`"
            );
        }
        for stale in [
            "tab opens the completion",
            "tab opens the popup",
            "tab opens or accepts",
            "explicit tab",
        ] {
            assert!(
                !text.contains(stale),
                "{layout:?} tour steps still contain stale Tab wording `{stale}`"
            );
        }

        if layout == LayoutMode::Rail {
            for needle in [
                "rail history cards expose accessible outcome status text and detail",
                "no visible glyph or selectable row",
                "browser rows are keyboard-focusable",
            ] {
                assert!(
                    text.contains(needle),
                    "Rail tour steps must mention `{needle}`"
                );
            }
            for overclaim in [
                "outcome shapes",
                "distinct non-color-only",
                "history rows are keyboard-focusable",
                "history and browser rows are keyboard-focusable",
            ] {
                assert!(
                    !text.contains(overclaim),
                    "Rail tour steps must not claim `{overclaim}`"
                );
            }
        } else {
            for needle in [
                "visible distinct non-color-only outcome glyph",
                "accessible status text",
                "desk history rows show visible outcome glyphs",
                "history and browser rows are keyboard-focusable",
            ] {
                assert!(
                    text.contains(needle),
                    "Desk tour steps must mention `{needle}`"
                );
            }
        }
    }

    let rail_targets: Vec<TourTarget> = rail.iter().map(|step| step.target).collect();
    let desk_targets: Vec<TourTarget> = desk.iter().map(|step| step.target).collect();
    for target in [
        TourTarget::Header,
        TourTarget::Preview,
        TourTarget::InputCard,
        TourTarget::SettingsButton,
    ] {
        assert!(rail_targets.contains(&target), "Rail missing {target:?}");
        assert!(desk_targets.contains(&target), "Desk missing {target:?}");
    }
    assert!(rail_targets.contains(&TourTarget::RailHistory));
    assert!(rail_targets.contains(&TourTarget::HelpPanel));
    assert!(desk_targets.contains(&TourTarget::DeskHistory));
    assert!(desk_targets.contains(&TourTarget::DeskResult));
    assert!(desk_targets.contains(&TourTarget::DeskTemplates));
}

#[test]
fn tour_step_text_has_no_question_mark_help_instructions() {
    for layout in [LayoutMode::Rail, LayoutMode::Desk] {
        for step in steps_for_layout(layout) {
            assert!(
                !step.title.contains('?') && !step.body.contains('?'),
                "{layout:?} tour step {} still references a `?` control",
                step.id
            );
        }
    }
}

#[test]
fn callout_geometry_prefers_below_above_clamps_and_centers_fallback() {
    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 800.0));
    let card = egui::vec2(360.0, 200.0);

    // Centered when there is no target.
    let centered = callout_rect(None, card, viewport);
    assert_eq!(centered.size(), card);
    assert!((centered.center().x - viewport.center().x).abs() < 0.01);
    assert!((centered.center().y - viewport.center().y).abs() < 0.01);

    // Off-screen target behaves like no target (centered).
    let offscreen = egui::Rect::from_min_size(egui::pos2(2000.0, 2000.0), egui::vec2(80.0, 40.0));
    assert_eq!(callout_rect(Some(offscreen), card, viewport), centered);

    // Prefers below a visible target, horizontally centered on it.
    let target = egui::Rect::from_min_max(egui::pos2(100.0, 100.0), egui::pos2(300.0, 150.0));
    let below = callout_rect(Some(target), card, viewport);
    assert_eq!(below.min.y, 150.0 + CALLOUT_GAP);
    assert!((below.center().x - target.center().x).abs() < 0.01);

    // Near the bottom it flips above; near the right it clamps inside.
    let low_target = egui::Rect::from_min_max(egui::pos2(100.0, 650.0), egui::pos2(300.0, 700.0));
    let above = callout_rect(Some(low_target), card, viewport);
    assert_eq!(above.max.y, 650.0 - CALLOUT_GAP);
    assert!(viewport.contains_rect(above));

    let right_target = egui::Rect::from_min_max(egui::pos2(800.0, 100.0), egui::pos2(980.0, 150.0));
    let clamped = callout_rect(Some(right_target), card, viewport);
    assert_eq!(clamped.max.x, viewport.max.x - CALLOUT_MARGIN);
    assert!(viewport.contains_rect(clamped));

    // Clamping keeps every placement inside the viewport.
    for (x, y, w, h) in [
        (0.0, 0.0, 50.0, 20.0),
        (900.0, 0.0, 100.0, 20.0),
        (900.0, 760.0, 100.0, 40.0),
        (450.0, 390.0, 100.0, 40.0),
    ] {
        let target = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h));
        let rect = callout_rect(Some(target), card, viewport);
        assert!(viewport.contains_rect(rect), "{rect:?} outside viewport");
    }

    // Narrow viewports center the callout and clamp its width.
    let narrow = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 600.0));
    let narrow_rect = callout_rect(Some(target), card, narrow);
    assert!(
        (narrow_rect.center().x - narrow.center().x).abs() < 0.01,
        "narrow viewport should center callout: {narrow_rect:?}"
    );
    assert!(narrow_rect.width() <= 400.0 - 2.0 * CALLOUT_MARGIN + 0.01);

    // Tiny viewport never panics and stays contained.
    let tiny = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(20.0, 20.0));
    let tiny_rect = callout_rect(Some(target), card, tiny);
    assert!(tiny.contains_rect(tiny_rect));
    let degenerate = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(0.0, 0.0));
    let _ = callout_rect(Some(target), card, degenerate);

    // Highlight only visible targets, clipped to the viewport.
    assert_eq!(highlight_rect(None, viewport), None);
    assert_eq!(highlight_rect(Some(offscreen), viewport), None);
    assert_eq!(highlight_rect(Some(target), viewport), Some(target));
    let partial = egui::Rect::from_min_max(egui::pos2(-50.0, 10.0), egui::pos2(50.0, 40.0));
    let clipped = highlight_rect(Some(partial), viewport).expect("visible sliver");
    assert_eq!(
        clipped,
        egui::Rect::from_min_max(egui::pos2(0.0, 10.0), egui::pos2(50.0, 40.0))
    );
}

#[test]
fn colors_derive_from_visuals_for_light_and_dark_schemes() {
    let dark = crate::app::scheme::scheme_by_id("dark_laboratory");
    let light = crate::app::scheme::scheme_by_id("white_paper");

    let dark_ctx = egui::Context::default();
    crate::app::scheme::apply_visuals(&dark_ctx, &dark);
    let dark_visuals = dark_ctx.global_style().visuals.clone();

    let light_ctx = egui::Context::default();
    crate::app::scheme::apply_visuals(&light_ctx, &light);
    let light_visuals = light_ctx.global_style().visuals.clone();

    let dark_backdrop = backdrop_color(&dark_visuals);
    let light_backdrop = backdrop_color(&light_visuals);
    assert!(dark_backdrop.a() > 0 && dark_backdrop.a() < 255);
    assert!(light_backdrop.a() > 0 && light_backdrop.a() < 255);
    assert_ne!(dark_backdrop, light_backdrop);
    assert_eq!(
        highlight_color(&dark_visuals),
        dark_visuals.selection.bg_fill
    );
    assert_eq!(
        highlight_color(&light_visuals),
        light_visuals.selection.bg_fill
    );
}

#[test]
fn first_run_eligibility_and_persistence_helpers() {
    let defaults = Settings::default();
    assert!(!defaults.tour_completed);
    assert!(should_auto_start(&defaults));

    let completed = Settings {
        tour_completed: true,
        ..Settings::default()
    };
    assert!(!should_auto_start(&completed));

    let dir = TestDir::new("persist");
    let config = dir.path().join("config");
    let mut settings = Settings {
        layout: LayoutMode::Desk,
        color_scheme: "nord".to_string(),
        sage_python: Some("/usr/bin/python".to_string()),
        pandoc: Some("/usr/bin/pandoc".to_string()),
        tour_completed: false,
        ..Settings::default()
    };
    persist_tour_completed(&mut settings, &config).unwrap();
    assert!(settings.tour_completed);
    let loaded = crate::app::load_settings(&config);
    assert!(loaded.tour_completed);
    assert_eq!(loaded.layout, LayoutMode::Desk);
    assert_eq!(loaded.color_scheme, "nord");
    assert_eq!(loaded.sage_python.as_deref(), Some("/usr/bin/python"));
    assert_eq!(loaded.pandoc.as_deref(), Some("/usr/bin/pandoc"));
    assert!(!should_auto_start(&loaded));

    // Save failure still reports completion in memory and returns the error.
    let blocked = dir.path().join("not-a-dir");
    fs::write(&blocked, "file").unwrap();
    let mut failing = Settings::default();
    assert!(persist_tour_completed(&mut failing, &blocked).is_err());
    assert!(failing.tour_completed);
}

#[test]
fn escape_is_consumed_only_while_tour_is_active() {
    let raw = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800.0, 600.0),
        )),
        events: vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        ..Default::default()
    };

    let ctx = egui::Context::default();
    let mut active = TourState::default();
    active.start();
    let output = ctx.run_ui(raw(), |ui| {
        assert!(consume_escape(ui.ctx(), &mut active));
        assert!(!active.active);
        assert!(
            !ui.input(|input| input.key_pressed(egui::Key::Escape)),
            "Esc must be consumed by the tour first"
        );
    });
    output.drop_without_applying_deltas();

    let ctx = egui::Context::default();
    let mut inactive = TourState::default();
    let output = ctx.run_ui(raw(), |ui| {
        assert!(!consume_escape(ui.ctx(), &mut inactive));
        assert!(
            ui.input(|input| input.key_pressed(egui::Key::Escape)),
            "Esc remains available for completion popup/input clear"
        );
    });
    output.drop_without_applying_deltas();
}

#[test]
fn keyboard_shortcuts_navigate_try_it_and_finish_only_when_active() {
    let mut tour = TourState::default();
    let ctx = egui::Context::default();
    let key = |key, modifiers| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    fn run(
        ctx: &egui::Context,
        tour: &mut TourState,
        events: Vec<egui::Event>,
    ) -> TourOverlayResult {
        let mut result = TourOverlayResult::default();
        let output = ctx.run_ui(raw_frame(events), |ui| {
            result = consume_shortcuts(ui.ctx(), tour, LayoutMode::Rail);
        });
        output.drop_without_applying_deltas();
        result
    }

    // Inactive tours never consume tour shortcuts.
    assert_eq!(
        run(
            &ctx,
            &mut tour,
            vec![key(egui::Key::ArrowRight, egui::Modifiers::ALT)]
        ),
        TourOverlayResult::default()
    );
    tour.start();
    let next = run(
        &ctx,
        &mut tour,
        vec![key(egui::Key::ArrowRight, egui::Modifiers::ALT)],
    );
    assert!(next.acted);
    assert_eq!(tour.step, 1);

    // Alt+T runs Try it only on a demo step and never advances.
    let try_it = run(
        &ctx,
        &mut tour,
        vec![key(egui::Key::T, egui::Modifiers::ALT)],
    );
    assert!(try_it.try_demo);
    assert!(try_it.acted);
    assert_eq!(tour.step, 1);
    assert!(tour.active);

    let back = run(
        &ctx,
        &mut tour,
        vec![key(egui::Key::ArrowLeft, egui::Modifiers::ALT)],
    );
    assert!(back.acted);
    assert_eq!(tour.step, 0);
    let no_demo = run(
        &ctx,
        &mut tour,
        vec![key(egui::Key::T, egui::Modifiers::ALT)],
    );
    assert!(!no_demo.try_demo);
    assert!(!no_demo.acted);
    assert_eq!(tour.step, 0);

    // Alt+Right on the last step finishes and reports completion.
    tour.step = 7;
    let finish = run(
        &ctx,
        &mut tour,
        vec![key(egui::Key::ArrowRight, egui::Modifiers::ALT)],
    );
    assert!(finish.completed);
    assert!(finish.acted);
    assert!(!tour.active);
}

#[test]
fn overlay_exposes_accessible_step_progress_and_controls() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    let mut tour = TourState::default();
    tour.start();
    let mut size = default_callout_size();
    let targets = TourTargets::new();

    fn run(
        ctx: &egui::Context,
        tour: &mut TourState,
        targets: &TourTargets,
        size: &mut egui::Vec2,
    ) -> egui::accesskit::TreeUpdate {
        let mut update = None;
        for _ in 0..2 {
            let output = ctx.run_ui(raw_frame(vec![]), |ui| {
                let _ = tour_overlay_ui(ui.ctx(), tour, LayoutMode::Rail, targets, size);
            });
            update = output.platform_output.accesskit_update.clone();
            output.drop_without_applying_deltas();
        }
        update.expect("accesskit update")
    }
    let update = run(&ctx, &mut tour, &targets, &mut size);
    let labels: Vec<(egui::accesskit::Role, Option<String>)> = update
        .nodes
        .iter()
        .map(|(_, node)| (node.role(), node.label().map(str::to_string)))
        .collect();
    assert!(
        update.nodes.iter().any(|(_, node)| {
            node.role() == egui::accesskit::Role::Region && node.label() == Some("Guided tour")
        }),
        "callout region missing from accessibility tree: {labels:?}"
    );
    let (_, progress) = update
        .nodes
        .iter()
        .find(|(_, node)| {
            node.role() == egui::accesskit::Role::Status
                && node.label() == Some("Step 1 of 8: Welcome to localcas")
        })
        .unwrap_or_else(|| panic!("step progress missing from accessibility tree: {labels:?}"));
    assert_eq!(progress.role(), egui::accesskit::Role::Status);
    for label in ["Back", "Next", "Skip"] {
        let (_, button) = update
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == egui::accesskit::Role::Button && node.label() == Some(label)
            })
            .unwrap_or_else(|| panic!("missing tour button {label:?}: {labels:?}"));
        assert!(
            button.supports_action(egui::accesskit::Action::Focus),
            "{label} must be keyboard focusable"
        );
    }

    tour.next(8);
    let update = run(&ctx, &mut tour, &targets, &mut size);
    assert!(
        update.nodes.iter().any(|(_, node)| {
            node.role() == egui::accesskit::Role::Status
                && node.label() == Some("Step 2 of 8: Type friendly math, see it typeset")
        }),
        "progress did not update for step 2"
    );
    assert!(
        update.nodes.iter().any(|(_, node)| {
            node.role() == egui::accesskit::Role::Button && node.label() == Some("Try it")
        }),
        "Try it button missing on demo step"
    );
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
    let mut out = Vec::new();
    for clipped in &output.shapes {
        collect_text_shapes(&clipped.shape, &mut out);
    }
    out
}

fn raw_frame(events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(viewport_800()),
        events,
        ..Default::default()
    }
}

fn render_overlay_once(
    ctx: &egui::Context,
    tour: &mut TourState,
    layout: LayoutMode,
    targets: &TourTargets,
    size: &mut egui::Vec2,
) -> (TourOverlayResult, Vec<(String, egui::Rect)>) {
    // First frame is egui's invisible area sizing pass; the second frame
    // paints the visible callout.
    let warmup = ctx.run_ui(raw_frame(vec![]), |ui| {
        let _ = tour_overlay_ui(ui.ctx(), tour, layout, targets, size);
    });
    warmup.drop_without_applying_deltas();
    let mut result = TourOverlayResult::default();
    let output = ctx.run_ui(raw_frame(vec![]), |ui| {
        result = tour_overlay_ui(ui.ctx(), tour, layout, targets, size);
    });
    let texts = rendered_texts(&output);
    output.drop_without_applying_deltas();
    (result, texts)
}

#[test]
fn overlay_renders_callout_progress_demo_and_controls() {
    let ctx = egui::Context::default();
    let dark = crate::app::scheme::scheme_by_id("dark_laboratory");
    crate::app::scheme::apply_visuals(&ctx, &dark);
    let mut tour = TourState::default();
    tour.start();
    let mut size = default_callout_size();
    let targets = TourTargets::new();

    // Centered fallback without targets still renders the callout.
    let (result, texts) =
        render_overlay_once(&ctx, &mut tour, LayoutMode::Rail, &targets, &mut size);
    assert!(!result.completed);
    assert!(!result.try_demo);
    let labels: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    assert!(labels.contains(&"Welcome to localcas"), "{labels:?}");
    assert!(
        labels.iter().any(|text| text.contains("1 / 8")),
        "{labels:?}"
    );
    assert!(labels.contains(&"Next"), "{labels:?}");
    assert!(labels.contains(&"Skip"), "{labels:?}");
    assert!(labels.contains(&"Back"), "{labels:?}");
    assert!(!labels.contains(&"Try it"));

    // Second step (demo step) shows Try it and progress 2 / 8.
    tour.next(8);
    let (_, texts) = render_overlay_once(&ctx, &mut tour, LayoutMode::Rail, &targets, &mut size);
    let labels: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    assert!(labels.contains(&"Try it"), "{labels:?}");
    assert!(
        labels.iter().any(|text| text.contains("2 / 8")),
        "{labels:?}"
    );

    // Last step swaps Next for Finish.
    tour.step = 7;
    let (_, texts) = render_overlay_once(&ctx, &mut tour, LayoutMode::Desk, &targets, &mut size);
    let labels: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
    assert!(labels.contains(&"Finish"), "{labels:?}");
    assert!(
        labels.iter().any(|text| text.contains("8 / 8")),
        "{labels:?}"
    );
    assert!(!labels.contains(&"Next"), "{labels:?}");
}

fn click_overlay_label(
    ctx: &egui::Context,
    tour: &mut TourState,
    layout: LayoutMode,
    targets: &TourTargets,
    size: &mut egui::Vec2,
    label: &str,
) -> TourOverlayResult {
    let (_, texts) = render_overlay_once(ctx, tour, layout, targets, size);
    let pos = texts
        .iter()
        .find(|(text, _)| text == label)
        .map(|(_, rect)| rect.center())
        .unwrap_or_else(|| panic!("{label} button"));
    let mut combined = TourOverlayResult::default();
    for events in [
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
    ] {
        let output = ctx.run_ui(raw_frame(events), |ui| {
            let frame = tour_overlay_ui(ui.ctx(), tour, layout, targets, size);
            combined.completed |= frame.completed;
            combined.try_demo |= frame.try_demo;
            combined.acted |= frame.acted;
        });
        output.drop_without_applying_deltas();
    }
    combined
}

#[test]
fn overlay_click_navigation_skip_finish_and_try_it() {
    let ctx = egui::Context::default();
    let mut tour = TourState::default();
    tour.start();
    let mut size = default_callout_size();
    let targets = TourTargets::new();

    let _ = click_overlay_label(
        &ctx,
        &mut tour,
        LayoutMode::Rail,
        &targets,
        &mut size,
        "Next",
    );
    assert_eq!(tour.step, 1, "Next advances to the demo step");
    assert!(tour.active);

    let _ = click_overlay_label(
        &ctx,
        &mut tour,
        LayoutMode::Rail,
        &targets,
        &mut size,
        "Back",
    );
    assert_eq!(tour.step, 0, "Back returns to the previous step");
    let _ = click_overlay_label(
        &ctx,
        &mut tour,
        LayoutMode::Rail,
        &targets,
        &mut size,
        "Next",
    );
    assert_eq!(tour.step, 1);

    // Try it: reports demo action without advancing or auto-running.
    let try_result = click_overlay_label(
        &ctx,
        &mut tour,
        LayoutMode::Rail,
        &targets,
        &mut size,
        "Try it",
    );
    assert!(try_result.try_demo, "Try it reports demo input");
    assert_eq!(tour.step, 1, "Try it does not advance the step");
    assert!(tour.active);

    // Skip: completes and deactivates.
    let skip_result = click_overlay_label(
        &ctx,
        &mut tour,
        LayoutMode::Rail,
        &targets,
        &mut size,
        "Skip",
    );
    assert!(skip_result.completed, "Skip reports completion");
    assert!(!tour.active);

    // Finish on the last step: completes and deactivates.
    tour.start();
    tour.step = 7;
    let finish_result = click_overlay_label(
        &ctx,
        &mut tour,
        LayoutMode::Desk,
        &targets,
        &mut size,
        "Finish",
    );
    assert!(finish_result.completed, "Finish reports completion");
    assert!(!tour.active);
}

#[test]
fn overlay_result_reports_state_changes_for_focus_and_repaint() {
    let none = TourOverlayResult::default();
    assert!(!none.changed_state());
    assert!(TourOverlayResult {
        acted: true,
        ..Default::default()
    }
    .changed_state());
    assert!(TourOverlayResult {
        completed: true,
        ..Default::default()
    }
    .changed_state());
    assert!(TourOverlayResult {
        try_demo: true,
        ..Default::default()
    }
    .changed_state());
}

#[test]
fn overlay_click_action_requests_repaint() {
    let ctx = egui::Context::default();
    let mut tour = TourState::default();
    tour.start();
    let mut size = default_callout_size();
    let targets = TourTargets::new();

    let (_, texts) = render_overlay_once(&ctx, &mut tour, LayoutMode::Rail, &targets, &mut size);
    let pos = texts
        .iter()
        .find(|(text, _)| text == "Next")
        .map(|(_, rect)| rect.center())
        .expect("Next button");
    let mut saw_change = false;
    for events in [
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
    ] {
        let mut result = TourOverlayResult::default();
        let output = ctx.run_ui(raw_frame(events), |ui| {
            result = tour_overlay_ui(ui.ctx(), &mut tour, LayoutMode::Rail, &targets, &mut size);
        });
        let requested = ctx.requested_repaint_last_pass();
        output.drop_without_applying_deltas();
        if result.changed_state() {
            saw_change = true;
            assert!(requested, "overlay state mutation must request a repaint");
        }
    }
    assert!(saw_change, "Next click should report a state change");
    assert_eq!(tour.step, 1, "Next click advanced the tour");
}

fn repaint_delay(output: &egui::FullOutput) -> std::time::Duration {
    output.viewport_output[&egui::ViewportId::ROOT].repaint_delay
}

fn raw_frame_at(time: f64, events: Vec<egui::Event>) -> egui::RawInput {
    let mut frame = raw_frame(events);
    frame.time = Some(time);
    frame
}

/// Advance headless time so egui area fade-in animations finish normally.
fn advance_time(time: &mut f64) -> f64 {
    *time += 0.25;
    *time
}

fn run_overlay_frame(
    ctx: &egui::Context,
    tour: &mut TourState,
    layout: LayoutMode,
    targets: &TourTargets,
    size: &mut egui::Vec2,
    time: &mut f64,
) -> (
    TourOverlayResult,
    std::time::Duration,
    Vec<(String, egui::Rect)>,
    bool,
) {
    let mut result = TourOverlayResult::default();
    let output = ctx.run_ui(raw_frame_at(advance_time(time), vec![]), |ui| {
        result = tour_overlay_ui(ui.ctx(), tour, layout, targets, size);
    });
    let delay = repaint_delay(&output);
    let requested_prev_pass = ctx.requested_repaint_last_pass();
    let texts = rendered_texts(&output);
    output.drop_without_applying_deltas();
    (result, delay, texts, requested_prev_pass)
}

fn size_changed(before: egui::Vec2, after: egui::Vec2) -> bool {
    (after.x - before.x).abs() > 0.5 || (after.y - before.y).abs() > 0.5
}

/// Let egui's automatic repaint chain run to completion with no input events,
/// then run one extra idle frame to prove the stable size requests no further
/// repaint. Returns the settled size and the final painted text shapes.
fn settle_overlay_without_input(
    ctx: &egui::Context,
    tour: &mut TourState,
    layout: LayoutMode,
    targets: &TourTargets,
    size: &mut egui::Vec2,
    time: &mut f64,
) -> (egui::Vec2, Vec<(String, egui::Rect)>) {
    let mut frames = 0;
    loop {
        let (result, delay, _, _) = run_overlay_frame(ctx, tour, layout, targets, size, time);
        assert!(!result.changed_state());
        frames += 1;
        assert!(frames <= 8, "callout repaint loop did not settle");

        if delay == std::time::Duration::MAX {
            let stable_before = *size;
            let (result, stable_delay, texts, requested_prev_pass) =
                run_overlay_frame(ctx, tour, layout, targets, size, time);
            assert!(!result.changed_state());
            assert_eq!(*size, stable_before, "stable frame must not change size");
            assert_eq!(
                stable_delay,
                std::time::Duration::MAX,
                "stable callout size {stable_before:?} must not request a repaint"
            );
            assert!(
                !requested_prev_pass,
                "a settled callout pass must not have requested a repaint"
            );
            return (*size, texts);
        }
    }
}

fn assert_painted_callout_uses_size(
    texts: &[(String, egui::Rect)],
    settled_size: egui::Vec2,
    untouched_size: egui::Vec2,
) -> egui::Rect {
    let viewport = viewport_800();
    let settled_rect = callout_rect(None, settled_size, viewport);
    let untouched_rect = callout_rect(None, untouched_size, viewport);
    assert!(
        (settled_rect.min.y - untouched_rect.min.y).abs() > 1.0,
        "test needs a meaningful vertical position change: old {untouched_rect:?}, settled {settled_rect:?}"
    );
    let painted = texts
        .iter()
        .fold(egui::Rect::NOTHING, |rect, (_, text_rect)| {
            rect.union(*text_rect)
        });
    assert!(
        settled_rect.expand(2.0).contains_rect(painted),
        "painted callout {painted:?} should lie inside settled rect {settled_rect:?}"
    );
    let top_offset = painted.min.y - settled_rect.min.y;
    assert!(
        (0.0..30.0).contains(&top_offset),
        "callout content should start near the settled top, got offset {top_offset}"
    );
    settled_rect
}

#[test]
fn overlay_size_settling_requests_repaint_without_input() {
    let ctx = egui::Context::default();
    let dark = crate::app::scheme::scheme_by_id("dark_laboratory");
    crate::app::scheme::apply_visuals(&ctx, &dark);
    let mut time = 0.0;

    // Drain egui's initial startup passes so the overlay is the only source
    // of repaint requests once its own area fade/sizing has finished.
    for _ in 0..4 {
        let output = ctx.run_ui(raw_frame_at(advance_time(&mut time), vec![]), |_ui| {});
        output.drop_without_applying_deltas();
    }
    let idle = ctx.run_ui(raw_frame_at(advance_time(&mut time), vec![]), |_ui| {});
    let idle_delay = repaint_delay(&idle);
    idle.drop_without_applying_deltas();
    assert_eq!(
        idle_delay,
        std::time::Duration::MAX,
        "context should be idle"
    );
    assert!(!ctx.requested_repaint_last_pass());

    let mut tour = TourState::default();
    tour.start();
    let targets = TourTargets::new();
    let mut size = default_callout_size();
    let initial_size = size;

    // Initial tour layout also settles automatically without pointer input.
    let before_first = size;
    let (result, _, _, _) = run_overlay_frame(
        &ctx,
        &mut tour,
        LayoutMode::Rail,
        &targets,
        &mut size,
        &mut time,
    );
    assert!(!result.changed_state());
    assert!(
        size_changed(before_first, size),
        "first callout layout should measure a size change: {before_first:?} -> {:?}",
        size
    );

    let (settled_size, settled_texts) = settle_overlay_without_input(
        &ctx,
        &mut tour,
        LayoutMode::Rail,
        &targets,
        &mut size,
        &mut time,
    );
    assert!(size_changed(initial_size, settled_size));
    assert!(
        !settled_texts.is_empty(),
        "settled frame should paint the callout"
    );
    let settled_rect = assert_painted_callout_uses_size(&settled_texts, settled_size, initial_size);

    // Restart the tour like start_tour does (reset step and callout size)
    // while the callout area is warm and the context is idle. The first
    // layout frame measures a different height and must request its own
    // repaint so it settles without any input event.
    tour.start();
    size = default_callout_size();
    let before_restart = size;
    let (result, delay, _, _) = run_overlay_frame(
        &ctx,
        &mut tour,
        LayoutMode::Rail,
        &targets,
        &mut size,
        &mut time,
    );
    assert!(!result.changed_state());
    assert!(
        size_changed(before_restart, size),
        "restart layout should measure a size change: {before_restart:?} -> {:?}",
        size
    );
    assert_eq!(
        delay,
        std::time::Duration::ZERO,
        "restart layout size change {before_restart:?} -> {:?} must request a repaint",
        size
    );
    let (restart_size, restart_texts) = settle_overlay_without_input(
        &ctx,
        &mut tour,
        LayoutMode::Rail,
        &targets,
        &mut size,
        &mut time,
    );
    assert_painted_callout_uses_size(&restart_texts, restart_size, before_restart);

    // Step change from idle: the new step measures a different height from
    // the layout used that frame, so it must request a repaint and settle on
    // its own without any pointer events.
    assert!(!tour.next(8));
    assert_eq!(tour.step, 1);
    let before_step = size;
    let (result, delay, _, _) = run_overlay_frame(
        &ctx,
        &mut tour,
        LayoutMode::Rail,
        &targets,
        &mut size,
        &mut time,
    );
    assert!(!result.changed_state());
    assert!(
        size_changed(before_step, size),
        "step change should measure a size change: {before_step:?} -> {:?}",
        size
    );
    assert_eq!(
        delay,
        std::time::Duration::ZERO,
        "step layout size change {before_step:?} -> {:?} must request a repaint",
        size
    );

    let (step_size, step_texts) = settle_overlay_without_input(
        &ctx,
        &mut tour,
        LayoutMode::Rail,
        &targets,
        &mut size,
        &mut time,
    );
    assert!(
        size_changed(settled_size, step_size),
        "second step should have a different settled height: {settled_size:?} -> {step_size:?}"
    );
    let step_rect = assert_painted_callout_uses_size(&step_texts, step_size, settled_size);
    assert!(
        (step_rect.min.y - settled_rect.min.y).abs() > 1.0,
        "settled step geometry should move with the updated size"
    );
}

#[test]
fn overlay_backdrop_does_not_block_clicks_underneath() {
    let ctx = egui::Context::default();
    let mut tour = TourState::default();
    tour.start();
    let mut size = default_callout_size();
    let mut targets = TourTargets::new();
    // Put the target in the top-left so the centered callout doesn't cover
    // the button we click underneath.
    targets.insert(
        TourTarget::Header,
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(100.0, 40.0)),
    );
    let mut clicked = false;

    let render = |ctx: &egui::Context,
                  tour: &mut TourState,
                  size: &mut egui::Vec2,
                  clicked: &mut bool,
                  events: Vec<egui::Event>| {
        let output = ctx.run_ui(raw_frame(events), |ui| {
            let button_rect =
                egui::Rect::from_min_size(egui::pos2(20.0, 540.0), egui::vec2(120.0, 32.0));
            let response = ui.put(button_rect, egui::Button::new("Cancel"));
            if response.clicked() {
                *clicked = true;
            }
            let _ = tour_overlay_ui(ui.ctx(), tour, LayoutMode::Rail, &targets, size);
        });
        output.drop_without_applying_deltas();
    };

    render(&ctx, &mut tour, &mut size, &mut clicked, vec![]);
    let pos = egui::pos2(80.0, 556.0);
    render(
        &ctx,
        &mut tour,
        &mut size,
        &mut clicked,
        vec![egui::Event::PointerMoved(pos)],
    );
    render(
        &ctx,
        &mut tour,
        &mut size,
        &mut clicked,
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    render(
        &ctx,
        &mut tour,
        &mut size,
        &mut clicked,
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(
        clicked,
        "underlying button must stay clickable through backdrop"
    );
}
