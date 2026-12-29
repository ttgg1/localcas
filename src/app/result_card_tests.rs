use super::*;
use crate::mathlang::CalculationKind;
use std::time::{Duration, Instant};

fn sample_entry(id: u64) -> HistoryEntry {
    HistoryEntry {
        id,
        backend: crate::cas::BackendId::Sage,
        input: "x".to_string(),
        latex: Some("x".to_string()),
        sage_display: "sage:x".to_string(),
        kind: CalculationKind::Expression,
        outcome: Outcome::Value {
            latex: Some("x".to_string()),
            text: "x".to_string(),
            stdout: String::new(),
        },
        created_at_secs: 1,
    }
}

fn collect_texts(shape: &egui::Shape, out: &mut Vec<String>) {
    match shape {
        egui::Shape::Text(text) => out.push(text.galley.text().to_string()),
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_texts(shape, out);
            }
        }
        _ => {}
    }
}

fn render_actions(
    ctx: &egui::Context,
    entry: &HistoryEntry,
    latex: Option<&str>,
    typst: &mut TypstManager,
) -> Vec<String> {
    let output = ctx.run_ui(Default::default(), |ui| {
        copy_actions(
            ui,
            entry,
            latex,
            "fallback",
            "out",
            typst,
            false,
            false,
            crate::cas::registry::builtin_registry(),
        );
    });
    let mut texts = Vec::new();
    for clipped in &output.shapes {
        collect_texts(&clipped.shape, &mut texts);
    }
    output.drop_without_applying_deltas();
    texts
}

fn collect_text_rows(shape: &egui::Shape, out: &mut Vec<(String, usize)>) {
    match shape {
        egui::Shape::Text(text) => {
            out.push((text.galley.text().to_string(), text.galley.rows.len()))
        }
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_text_rows(shape, out);
            }
        }
        _ => {}
    }
}

fn render_action_rows(
    ctx: &egui::Context,
    entry: &HistoryEntry,
    latex: Option<&str>,
    typst: &mut TypstManager,
    width: f32,
    compact_failure: bool,
) -> Vec<(String, usize)> {
    let output = ctx.run_ui(Default::default(), |ui| {
        ui.set_width(width);
        copy_actions(
            ui,
            entry,
            latex,
            "fallback",
            "out",
            typst,
            compact_failure,
            false,
            crate::cas::registry::builtin_registry(),
        );
    });
    let mut rows = Vec::new();
    for clipped in &output.shapes {
        collect_text_rows(&clipped.shape, &mut rows);
    }
    output.drop_without_applying_deltas();
    rows
}

#[test]
fn copy_typst_button_appears_after_copy_latex_only_with_non_empty_latex() {
    let ctx = egui::Context::default();
    let entry = sample_entry(1);
    let mut typst = TypstManager::new();

    let texts = render_actions(&ctx, &entry, Some(r"\frac{1}{2}"), &mut typst);
    let position = |needle: &str| {
        texts
            .iter()
            .position(|text| text == needle)
            .unwrap_or_else(|| panic!("missing `{needle}` in {texts:?}"))
    };
    let latex_pos = position("Copy LaTeX");
    let typst_pos = position("Copy Typst");
    let sage_pos = position("Copy Sage");
    assert!(
        latex_pos < typst_pos && typst_pos < sage_pos,
        "unexpected order in {texts:?}"
    );

    let texts = render_actions(&ctx, &entry, None, &mut typst);
    assert!(
        texts.iter().all(|text| text != "Copy Typst"),
        "texts: {texts:?}"
    );
    assert!(texts.iter().any(|text| text == "Copy LaTeX"));

    let texts = render_actions(&ctx, &entry, Some("   "), &mut typst);
    assert!(
        texts.iter().all(|text| text != "Copy Typst"),
        "texts: {texts:?}"
    );
}

#[test]
fn copy_typst_button_is_hidden_for_raw_sage_entries() {
    let ctx = egui::Context::default();
    let raw = HistoryEntry {
        kind: CalculationKind::RawSage,
        ..sample_entry(4)
    };
    let mut typst = TypstManager::new();

    let texts = render_actions(&ctx, &raw, Some("x^2"), &mut typst);
    assert!(
        texts.iter().all(|text| text != "Copy Typst"),
        "texts: {texts:?}"
    );
    assert!(
        texts.iter().any(|text| text == "Copy LaTeX"),
        "texts: {texts:?}"
    );
}

#[test]
fn copy_typst_shows_converting_while_pending_then_failed_error() {
    let ctx = egui::Context::default();
    let entry = sample_entry(2);
    let mut typst = TypstManager::new();
    typst.request(&ctx, entry.id, r"\frac{1}{2}");

    let texts = render_actions(&ctx, &entry, Some(r"\frac{1}{2}"), &mut typst);
    assert!(
        texts.iter().any(|text| text == "Converting…"),
        "texts: {texts:?}"
    );
    assert!(
        texts.iter().all(|text| text != "Copy Typst"),
        "texts: {texts:?}"
    );
    assert!(
        texts.iter().any(|text| text == "Copy LaTeX"),
        "texts: {texts:?}"
    );

    let ctx = egui::Context::default();
    let entry = sample_entry(3);
    let mut typst = TypstManager::new();
    typst.set_pandoc(Some("/nonexistent/localcas-pandoc".to_string()));
    typst.request(&ctx, entry.id, "x^2");
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        typst.poll(&ctx);
        if matches!(typst.status(entry.id, "x^2"), Some(TypstStatus::Failed(_))) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for Typst failure"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    let texts = render_actions(&ctx, &entry, Some("x^2"), &mut typst);
    assert!(
        texts.iter().any(|text| text == "Copy LaTeX"),
        "texts: {texts:?}"
    );
    assert!(
        texts.iter().any(|text| text == "Copy Typst"),
        "texts: {texts:?}"
    );
    let error = texts
        .iter()
        .find(|text| text.starts_with("Copy Typst failed: "))
        .unwrap_or_else(|| panic!("missing failure label in {texts:?}"));
    assert!(
        error.contains("/nonexistent/localcas-pandoc"),
        "error: {error}"
    );
}

#[test]
fn compact_rail_failure_label_stays_single_row_while_desk_wraps() {
    let ctx = egui::Context::default();
    let entry = sample_entry(21);
    let mut typst = TypstManager::new();
    typst.set_pandoc(Some("/nonexistent/localcas-pandoc".to_string()));
    typst.request(&ctx, entry.id, "x^2");
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        typst.poll(&ctx);
        if matches!(typst.status(entry.id, "x^2"), Some(TypstStatus::Failed(_))) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for Typst failure"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    let compact = render_action_rows(&ctx, &entry, Some("x^2"), &mut typst, 180.0, true);
    let (compact_text, compact_rows) = compact
        .iter()
        .find(|(text, _)| text.starts_with("Copy Typst failed: "))
        .unwrap_or_else(|| panic!("missing compact failure label in {compact:?}"));
    assert!(
        compact_text.contains("/nonexistent/localcas-pandoc"),
        "compact text: {compact_text}"
    );
    assert_eq!(
        *compact_rows, 1,
        "compact failure label must stay on one row"
    );

    let desk = render_action_rows(&ctx, &entry, Some("x^2"), &mut typst, 180.0, false);
    let (_, desk_rows) = desk
        .iter()
        .find(|(text, _)| text.starts_with("Copy Typst failed: "))
        .unwrap_or_else(|| panic!("missing desk failure label in {desk:?}"));
    assert!(
        *desk_rows > 1,
        "desk failure label should wrap at a narrow width, rows={desk_rows}"
    );

    // All action controls remain rendered alongside the compact failure.
    for control in ["Copy LaTeX", "Copy Typst", "Copy Sage", "Copy text"] {
        assert!(
            compact.iter().any(|(text, _)| text == control),
            "missing `{control}` in {compact:?}"
        );
    }
}

#[test]
fn compact_rail_failure_exposes_full_error_via_accesskit_and_tooltip() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    ctx.all_styles_mut(|style| {
        style.interaction.tooltip_delay = 0.0;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let entry = sample_entry(22);
    let mut typst = TypstManager::new();
    typst.set_pandoc(Some("/nonexistent/localcas-pandoc".to_string()));
    typst.request(&ctx, entry.id, "x^2");
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        typst.poll(&ctx);
        if matches!(typst.status(entry.id, "x^2"), Some(TypstStatus::Failed(_))) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for Typst failure"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    let width = 180.0;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 300.0));
    let output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ui| {
            ui.set_width(width);
            copy_actions(
                ui,
                &entry,
                Some("x^2"),
                "fallback",
                "out",
                &mut typst,
                true,
                false,
                crate::cas::registry::builtin_registry(),
            );
        },
    );
    let mut texts = Vec::new();
    for clipped in &output.shapes {
        collect_error_action_texts(&clipped.shape, &mut texts);
    }
    let (full, rect, elided) = texts
        .iter()
        .find(|(text, ..)| text.starts_with("Copy Typst failed: "))
        .cloned()
        .unwrap_or_else(|| panic!("missing compact failure label; texts: {texts:?}"));
    assert!(elided, "narrow compact failure label must elide: {full:?}");
    assert!(
        full.contains("/nonexistent/localcas-pandoc"),
        "full error label: {full:?}"
    );
    assert!(
        rect.min.x >= screen.min.x - 1.0 && rect.max.x <= screen.max.x + 1.0,
        "compact failure label escaped narrow row: {rect:?} vs {screen:?}"
    );
    let update = output
        .platform_output
        .accesskit_update
        .clone()
        .expect("accesskit update");
    let node = update
        .nodes
        .iter()
        .find_map(|(_, node)| {
            (node.role() == egui::accesskit::Role::Label && node.value() == Some(full.as_str()))
                .then_some(node)
        })
        .unwrap_or_else(|| panic!("missing full compact failure label in accesskit tree"));
    assert_eq!(node.description(), Some(full.as_str()));
    output.drop_without_applying_deltas();

    let pos = rect.center();
    let mut hover_frames = Vec::new();
    for _ in 0..3 {
        let hovered = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                events: vec![egui::Event::PointerMoved(pos)],
                ..Default::default()
            },
            |ui| {
                ui.set_width(width);
                copy_actions(
                    ui,
                    &entry,
                    Some("x^2"),
                    "fallback",
                    "out",
                    &mut typst,
                    true,
                    false,
                    crate::cas::registry::builtin_registry(),
                );
            },
        );
        let mut visible = Vec::new();
        for clipped in &hovered.shapes {
            collect_error_action_texts(&clipped.shape, &mut visible);
        }
        hovered.drop_without_applying_deltas();
        hover_frames.push(
            visible
                .into_iter()
                .map(|(text, _, _)| text)
                .collect::<Vec<_>>(),
        );
    }
    assert!(
        hover_frames.iter().any(|frame| {
            frame
                .iter()
                .filter(|text| text.as_str() == full.as_str())
                .count()
                >= 2
        }),
        "hovering compact failure must show full error tooltip; frames: {hover_frames:?}"
    );
}

#[test]
fn show_steps_action_is_limited_to_completed_value_integrals() {
    let mut entry = sample_entry(30);
    entry.input = "int x^2 dx".to_string();
    assert_eq!(
        show_steps_input(&entry),
        Some("steps(int x^2 dx)".to_string())
    );
    entry.input = "  int 0..1 x^2 sin(x) dx  ".to_string();
    assert_eq!(
        show_steps_input(&entry),
        Some("steps(int 0..1 x^2 sin(x) dx)".to_string())
    );
    entry.input = "int(x^2) dx".to_string();
    assert_eq!(
        show_steps_input(&entry),
        Some("steps(int(x^2) dx)".to_string())
    );

    entry.input = "steps(int x^2 dx)".to_string();
    assert_eq!(show_steps_input(&entry), None);
    entry.input = "sin(x)".to_string();
    assert_eq!(show_steps_input(&entry), None);
    entry.input = "a = int x^2 dx".to_string();
    assert_eq!(show_steps_input(&entry), None);

    entry.input = "int x^2 dx".to_string();
    entry.kind = CalculationKind::RawSage;
    assert_eq!(show_steps_input(&entry), None);
    entry.kind = CalculationKind::Plot;
    assert_eq!(show_steps_input(&entry), None);
    entry.kind = CalculationKind::Expression;

    for outcome in [
        Outcome::Pending,
        Outcome::Cancelled,
        Outcome::Error {
            message: "failed".to_string(),
        },
        Outcome::Plot {
            image_path: "plot.png".into(),
            background: [0, 0, 0],
        },
    ] {
        entry.outcome = outcome;
        assert_eq!(show_steps_input(&entry), None);
    }
}

fn submit_labels(actions: &[NextStepAction]) -> Vec<&'static str> {
    actions
        .iter()
        .filter_map(|action| match action {
            NextStepAction::Submit { label, .. } => Some(*label),
            NextStepAction::Convert { .. } => None,
        })
        .collect()
}

#[test]
fn next_step_actions_for_entry_uses_input_ast_and_filters_invalid_states() {
    let mut entry = sample_entry(40);
    entry.input = "x^2 - 1".to_string();
    entry.outcome = Outcome::Value {
        latex: Some("unrelated result".to_string()),
        text: "unrelated result".to_string(),
        stdout: String::new(),
    };
    assert_eq!(
        submit_labels(&next_step_actions_for_entry(&entry)),
        vec!["Plot", "Differentiate", "Integrate", "Solve = 0"]
    );

    entry.input = "x + y".to_string();
    entry.outcome = Outcome::Value {
        latex: Some("x^2 - 1".to_string()),
        text: "x^2 - 1".to_string(),
        stdout: String::new(),
    };
    assert!(next_step_actions_for_entry(&entry).is_empty());
    entry.input = "5 m + 2 s".to_string();
    assert!(next_step_actions_for_entry(&entry).is_empty());
    entry.input = "5 m".to_string();
    assert_eq!(
        next_step_actions_for_entry(&entry),
        vec![NextStepAction::Convert {
            source: "5 m".to_string(),
            dimension: crate::mathlang::units::UnitDimension::LENGTH,
        }]
    );
    entry.input = "5 m^-1".to_string();
    assert!(next_step_actions_for_entry(&entry).is_empty());

    for input in ["[1,2;3,4]", "[[1,2],[3,4]]"] {
        entry.input = input.to_string();
        assert_eq!(
            submit_labels(&next_step_actions_for_entry(&entry)),
            vec!["det", "inverse", "eigenvalues", "transpose"],
            "{input}"
        );
    }
    entry.input = "[1;2;3]".to_string();
    assert_eq!(
        submit_labels(&next_step_actions_for_entry(&entry)),
        vec!["transpose"]
    );

    entry.input = "x^2 - 1".to_string();
    for kind in [CalculationKind::RawSage, CalculationKind::Plot] {
        entry.kind = kind;
        assert!(next_step_actions_for_entry(&entry).is_empty());
    }
    entry.kind = CalculationKind::Expression;
    for outcome in [
        Outcome::Pending,
        Outcome::Cancelled,
        Outcome::Error {
            message: "failed".to_string(),
        },
        Outcome::Plot {
            image_path: "plot.png".into(),
            background: [0, 0, 0],
        },
    ] {
        entry.outcome = outcome;
        assert!(next_step_actions_for_entry(&entry).is_empty());
    }
}

#[test]
fn show_steps_button_renders_in_action_row_only_when_requested() {
    let ctx = egui::Context::default();
    let entry = sample_entry(31);
    let mut typst = TypstManager::new();

    let texts = render_actions(&ctx, &entry, Some("x"), &mut typst);
    assert!(
        texts.iter().all(|text| text != "Show steps"),
        "texts: {texts:?}"
    );

    let output = ctx.run_ui(Default::default(), |ui| {
        copy_actions(
            ui,
            &entry,
            Some("x"),
            "x",
            "",
            &mut typst,
            false,
            true,
            crate::cas::registry::builtin_registry(),
        );
    });
    let mut texts = Vec::new();
    for clipped in &output.shapes {
        collect_texts(&clipped.shape, &mut texts);
    }
    output.drop_without_applying_deltas();
    assert!(
        texts.iter().any(|text| text == "Show steps"),
        "texts: {texts:?}"
    );
    for control in ["Copy LaTeX", "Copy Sage", "Copy text"] {
        assert!(
            texts.iter().any(|text| text == control),
            "missing `{control}` in {texts:?}"
        );
    }
}

fn error_entry(input: &str, message: &str) -> HistoryEntry {
    HistoryEntry {
        input: input.to_string(),
        outcome: Outcome::Error {
            message: message.to_string(),
        },
        ..sample_entry(60)
    }
}

fn empty_catalog() -> ConstantsCatalog {
    ConstantsCatalog {
        available: false,
        codata: None,
        entries: Vec::new(),
        error: None,
    }
}

fn collect_error_action_texts(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect, bool)>) {
    match shape {
        egui::Shape::Text(text) => out.push((
            text.galley.text().to_string(),
            text.visual_bounding_rect(),
            text.galley.elided,
        )),
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_error_action_texts(shape, out);
            }
        }
        _ => {}
    }
}

#[test]
fn error_actions_render_copy_sage_and_runtime_quick_fixes() {
    let catalog = empty_catalog();
    for (input, expected_labels) in [
        (
            "5 m to s",
            vec![
                "Replace s with m".to_string(),
                "Replace s with km".to_string(),
                "Replace s with cm".to_string(),
            ],
        ),
        (
            "x + y == 3",
            vec!["Solve for x".to_string(), "Solve for y".to_string()],
        ),
        (
            "simplfy(x)",
            vec!["Replace simplfy with simplify".to_string()],
        ),
        ("1 + 2 == 3", Vec::new()),
        ("x^2 == 4", Vec::new()),
        ("sage: simplfy(x)", Vec::new()),
        ("  sage: x + y == 3", Vec::new()),
        ("x + 1", Vec::new()),
    ] {
        let fixes = quick_fixes_for_error(input, &catalog, &[]);
        let labels: Vec<String> = fixes.iter().map(|fix| fix.label.clone()).collect();
        assert_eq!(
            labels, expected_labels,
            "helper fixtures for `{input}` should be deterministic"
        );

        let ctx = egui::Context::default();
        let entry = error_entry(input, "runtime failure");
        let output = ctx.run_ui(Default::default(), |ui| {
            let _ = error_actions(ui, &entry, &catalog, &[]);
        });
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            collect_error_action_texts(&clipped.shape, &mut texts);
        }
        output.drop_without_applying_deltas();
        let visible: Vec<&str> = texts.iter().map(|(text, _, _)| text.as_str()).collect();
        assert!(
            visible.contains(&"Copy Sage"),
            "`{input}`: Copy Sage must stay present; texts: {visible:?}"
        );
        for label in &labels {
            assert!(
                visible.contains(&label.as_str()),
                "`{input}`: missing quick-fix label `{label}`; texts: {visible:?}"
            );
        }
        if labels.is_empty() {
            assert!(
                visible
                    .iter()
                    .all(|text| !text.starts_with("Replace ") && !text.starts_with("Solve for ")),
                "`{input}`: unexpected quick-fix button; texts: {visible:?}"
            );
        }
    }
}

#[test]
fn error_quick_fix_row_wraps_without_truncation_and_exposes_accessible_labels_and_tooltips() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    ctx.all_styles_mut(|style| {
        style.interaction.tooltip_delay = 0.0;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let width = 180.0;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 300.0));
    let entry = error_entry("5 m to s", "incompatible units");
    let catalog = empty_catalog();
    let fixes = quick_fixes_for_error("5 m to s", &catalog, &[]);
    assert_eq!(
        fixes.len(),
        3,
        "fixture should offer three compatible targets"
    );

    let output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ui| {
            ui.set_width(width);
            let _ = error_actions(ui, &entry, &catalog, &[]);
        },
    );

    let mut texts = Vec::new();
    for clipped in &output.shapes {
        collect_error_action_texts(&clipped.shape, &mut texts);
    }
    for label in ["Copy Sage"]
        .into_iter()
        .chain(fixes.iter().map(|fix| fix.label.as_str()))
    {
        let (_, rect, elided) = texts
            .iter()
            .find(|(text, _, _)| text == label)
            .unwrap_or_else(|| panic!("missing `{label}`; texts: {texts:?}"));
        assert!(!elided, "`{label}` must not be elided");
        assert!(
            rect.min.x >= screen.min.x - 1.0 && rect.max.x <= screen.max.x + 1.0,
            "`{label}` at {rect:?} should remain within narrow row {screen:?}"
        );
    }
    let action_rects: Vec<egui::Rect> = ["Copy Sage"]
        .into_iter()
        .chain(fixes.iter().map(|fix| fix.label.as_str()))
        .map(|label| {
            texts
                .iter()
                .find(|(text, _, _)| text == label)
                .map(|(_, rect, _)| *rect)
                .expect("label rect")
        })
        .collect();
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
        "narrow error action row should wrap across rows: {action_rects:?}"
    );

    let update = output
        .platform_output
        .accesskit_update
        .clone()
        .expect("accesskit update");
    let buttons: Vec<(String, Option<String>)> = update
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == egui::accesskit::Role::Button)
        .filter_map(|(_, node)| {
            node.label()
                .map(|label| (label.to_string(), node.description().map(str::to_string)))
        })
        .collect();
    assert!(
        buttons.iter().any(|(label, _)| label == "Copy Sage"),
        "Copy Sage missing from accessibility tree: {buttons:?}"
    );
    for fix in &fixes {
        let (_, description) = buttons
            .iter()
            .find(|(label, _)| label == &fix.label)
            .unwrap_or_else(|| {
                panic!(
                    "quick-fix button `{}` missing from accessibility tree: {buttons:?}",
                    fix.label
                )
            });
        assert_eq!(
            description.as_deref(),
            Some(fix.tooltip.as_str()),
            "quick-fix tooltip should be the accessible description for `{}`",
            fix.label
        );
    }
    output.drop_without_applying_deltas();

    // Hovering the first quick-fix button shows its explanatory tooltip.
    let label = fixes[0].label.as_str();
    let pos = texts
        .iter()
        .find(|(text, _, _)| text == label)
        .map(|(_, rect, _)| rect.center())
        .expect("first quick-fix button position");
    let mut hovered_texts = Vec::new();
    for _ in 0..3 {
        let hovered = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                events: vec![egui::Event::PointerMoved(pos)],
                ..Default::default()
            },
            |ui| {
                ui.set_width(width);
                let _ = error_actions(ui, &entry, &catalog, &[]);
            },
        );
        let mut visible = Vec::new();
        for clipped in &hovered.shapes {
            collect_error_action_texts(&clipped.shape, &mut visible);
        }
        hovered.drop_without_applying_deltas();
        hovered_texts.extend(visible.into_iter().map(|(text, _, _)| text));
    }
    assert!(
        hovered_texts
            .iter()
            .any(|text| text.contains(&fixes[0].tooltip)),
        "missing tooltip `{}`; saw {hovered_texts:?}",
        fixes[0].tooltip
    );
}

fn click_action_copies(
    entry: &HistoryEntry,
    label: &str,
    expected_code: &str,
    render: impl Fn(&mut egui::Ui, &HistoryEntry),
) {
    let ctx = egui::Context::default();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 300.0));
    let positioned = |output: &egui::FullOutput| {
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            collect_error_action_texts(&clipped.shape, &mut texts);
        }
        texts
    };
    let output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ui| render(ui, entry),
    );
    let texts = positioned(&output);
    let visible: Vec<&str> = texts.iter().map(|(text, _, _)| text.as_str()).collect();
    assert!(
        visible.contains(&label),
        "missing `{label}`; texts: {visible:?}"
    );
    let pos = texts
        .iter()
        .find(|(text, _, _)| text == label)
        .map(|(_, rect, _)| rect.center())
        .expect("copy button center");
    output.drop_without_applying_deltas();

    let mut copied = false;
    let steps = [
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
    ];
    for events in steps {
        let output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ui| render(ui, entry),
        );
        copied |= output.platform_output.commands.iter().any(|command| {
            matches!(
                command,
                egui::OutputCommand::CopyText(text) if text == expected_code
            )
        });
        output.drop_without_applying_deltas();
    }
    assert!(copied, "`{label}` did not copy `{expected_code}`");
}

#[test]
fn copy_actions_labels_and_copied_code_follow_entry_backend() {
    use crate::cas::BackendId;

    for (backend, expected_label, leaked_label, code) in [
        (BackendId::Sage, "Copy Sage", "Copy SymPy", "sage x + 1"),
        (BackendId::SymPy, "Copy SymPy", "Copy Sage", "x + 1"),
        (
            BackendId::Maxima,
            "Copy Maxima",
            "Copy Qalculate",
            "block([x], x)",
        ),
        (
            BackendId::Qalculate,
            "Copy Qalculate",
            "Copy Maxima",
            "x + 1",
        ),
        (
            BackendId::PariGp,
            "Copy PARI/GP",
            "Copy Qalculate",
            "x^2 + 1",
        ),
        (
            BackendId::custom("octave").unwrap(),
            "Copy Octave",
            "Copy Sage",
            "2+3*4",
        ),
        (
            BackendId::custom("julia").unwrap(),
            "Copy Julia",
            "Copy Sage",
            "1//3",
        ),
    ] {
        let entry = HistoryEntry {
            backend,
            sage_display: code.to_string(),
            ..sample_entry(71)
        };
        let ctx = egui::Context::default();
        let mut typst = TypstManager::new();
        let texts = render_actions(&ctx, &entry, None, &mut typst);
        assert!(
            texts.iter().any(|text| text == expected_label),
            "{backend:?}: missing `{expected_label}`; texts: {texts:?}"
        );
        assert!(
            texts.iter().all(|text| text != leaked_label),
            "{backend:?}: leaked `{leaked_label}`; texts: {texts:?}"
        );
        click_action_copies(&entry, expected_label, code, |ui, entry| {
            let mut typst = TypstManager::new();
            copy_actions(
                ui,
                entry,
                None,
                "fallback",
                "out",
                &mut typst,
                false,
                false,
                crate::cas::registry::builtin_registry(),
            );
        });
    }
}

fn run_copy_actions_frame(
    ctx: &egui::Context,
    entry: &HistoryEntry,
    latex: Option<&str>,
    typst: &mut TypstManager,
    time: f64,
    events: Vec<egui::Event>,
) -> (
    Vec<(String, egui::Rect, bool)>,
    Option<egui::accesskit::TreeUpdate>,
) {
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 300.0));
    let output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(screen),
            time: Some(time),
            events,
            ..Default::default()
        },
        |ui| {
            copy_actions(
                ui,
                entry,
                latex,
                "fallback",
                "out",
                typst,
                false,
                false,
                crate::cas::registry::builtin_registry(),
            );
        },
    );
    let update = output.platform_output.accesskit_update.clone();
    let mut texts = Vec::new();
    for clipped in &output.shapes {
        collect_error_action_texts(&clipped.shape, &mut texts);
    }
    output.drop_without_applying_deltas();
    (texts, update)
}

fn click_copy_action(
    ctx: &egui::Context,
    entry: &HistoryEntry,
    latex: Option<&str>,
    typst: &mut TypstManager,
    label: &str,
    time: f64,
) -> (
    Vec<(String, egui::Rect, bool)>,
    Option<egui::accesskit::TreeUpdate>,
) {
    let (texts, _) = run_copy_actions_frame(ctx, entry, latex, typst, time, vec![]);
    let pos = texts
        .iter()
        .find(|(text, _, _)| text == label)
        .map(|(_, rect, _)| rect.center())
        .unwrap_or_else(|| panic!("missing copy button `{label}`"));
    let steps = [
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
    ];
    for events in steps {
        let _ = run_copy_actions_frame(ctx, entry, latex, typst, time, events);
    }
    run_copy_actions_frame(ctx, entry, latex, typst, time, vec![])
}

fn assert_copy_confirmation(
    texts: &[(String, egui::Rect, bool)],
    update: &Option<egui::accesskit::TreeUpdate>,
    expected: &str,
) {
    assert!(
        texts.iter().any(|(text, _, _)| text == expected),
        "missing visible copy confirmation `{expected}`; texts: {texts:?}"
    );
    let update = update.as_ref().expect("accesskit update");
    assert!(
        update.nodes.iter().any(|(_, node)| {
            node.role() == egui::accesskit::Role::Status
                && node.label() == Some(expected)
                && !node.is_hidden()
        }),
        "missing accessible copy confirmation `{expected}`; nodes: {:?}",
        update
            .nodes
            .iter()
            .map(|(_, node)| (node.role(), node.label()))
            .collect::<Vec<_>>()
    );
}

#[test]
fn copy_actions_show_accessible_confirmation_replace_and_expire() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let entry = sample_entry(77);
    let mut typst = TypstManager::new();
    typst.set_ready_for_test(entry.id, "x^2", "x^2");
    let time = 10.0;

    for (label, expected) in [
        ("Copy LaTeX", "Copied LaTeX."),
        ("Copy Typst", "Copied Typst."),
        ("Copy Sage", "Copied Sage."),
        ("Copy text", "Copied text."),
    ] {
        let (texts, update) = click_copy_action(&ctx, &entry, Some("x^2"), &mut typst, label, time);
        assert_copy_confirmation(&texts, &update, expected);
        for previous in [
            "Copied LaTeX.",
            "Copied Typst.",
            "Copied Sage.",
            "Copied text.",
        ] {
            if previous != expected {
                assert!(
                    texts.iter().all(|(text, _, _)| text != previous),
                    "`{previous}` was not replaced by `{expected}`: {texts:?}"
                );
            }
        }
    }

    // Confirmation expires after its brief display window.
    let (texts, update) =
        run_copy_actions_frame(&ctx, &entry, Some("x^2"), &mut typst, time + 3.0, vec![]);
    assert!(
        texts
            .iter()
            .all(|(text, _, _)| !text.starts_with("Copied ")),
        "copy confirmation did not expire: {texts:?}"
    );
    let update = update.expect("accesskit update");
    assert!(
        update.nodes.iter().all(|(_, node)| {
            !(node.role() == egui::accesskit::Role::Status
                && node
                    .label()
                    .is_some_and(|label| label.starts_with("Copied ")))
        }),
        "expired copy confirmation still exposed to accessibility"
    );
}

fn collect_status_texts(shape: &egui::Shape, out: &mut Vec<(String, egui::Color32, bool)>) {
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
            out.push((text.galley.text().to_string(), color, text.galley.elided));
        }
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_status_texts(shape, out);
            }
        }
        _ => {}
    }
}

#[test]
fn outcome_status_glyphs_are_distinct_supported_and_accessible_for_all_outcomes() {
    let outcomes = [
        (Outcome::Pending, "…", "Pending", "Pending"),
        (
            Outcome::Value {
                latex: Some("7".to_string()),
                text: "7".to_string(),
                stdout: String::new(),
            },
            "●",
            "Result",
            "Result",
        ),
        (
            Outcome::Plot {
                image_path: "plot.png".into(),
                background: [0, 0, 0],
            },
            "▲",
            "Plot",
            "Plot",
        ),
        (
            Outcome::Error {
                message: "incompatible units".to_string(),
            },
            "×",
            "Error",
            "Error: incompatible units",
        ),
        (Outcome::Cancelled, "○", "Cancelled", "Cancelled"),
    ];
    let glyphs: std::collections::BTreeSet<&str> = outcomes
        .iter()
        .map(|(outcome, ..)| outcome_status_glyph(outcome))
        .collect();
    assert_eq!(
        glyphs.len(),
        outcomes.len(),
        "every outcome must have a distinct status glyph: {glyphs:?}"
    );
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    for (outcome, glyph, label, _) in &outcomes {
        assert_eq!(outcome_status_glyph(outcome), *glyph);
        assert_eq!(outcome_status_label(outcome), *label);
        let ch = glyph.chars().next().expect("glyph char");
        assert!(
            ctx.fonts_mut(|fonts| { fonts.has_glyph(&egui::FontId::monospace(13.0), ch) }),
            "outcome glyph {glyph:?} is missing from the default monospace font"
        );
    }

    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(240.0, 80.0));
    for scheme in crate::app::scheme::all_schemes() {
        crate::app::scheme::apply_visuals(&ctx, scheme);
        let colors = crate::app::scheme::status_colors(scheme);
        for (outcome, glyph, label, detail) in &outcomes {
            let expected_color = match outcome {
                Outcome::Pending => colors.pending,
                Outcome::Value { .. } => colors.success,
                Outcome::Plot { .. } => colors.plot,
                Outcome::Error { .. } => colors.error,
                Outcome::Cancelled => colors.cancelled,
            };
            let output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ui| {
                    ui.set_width(200.0);
                    let _ = status_dot(ui, outcome, scheme);
                },
            );
            let mut rendered = Vec::new();
            for clipped in &output.shapes {
                collect_status_texts(&clipped.shape, &mut rendered);
            }
            assert!(
                rendered.iter().any(|(text, color, elided)| {
                    text == glyph && *color == expected_color && !*elided
                }),
                "scheme {}: status glyph {glyph:?} for {label} missing or wrong color {expected_color:?}; rendered {rendered:?}",
                scheme.id
            );
            let update = output
                .platform_output
                .accesskit_update
                .clone()
                .expect("accesskit update");
            let node = update
                .nodes
                .iter()
                .find_map(|(_, node)| {
                    (node.role() == egui::accesskit::Role::Status && node.label() == Some(*label))
                        .then_some(node)
                })
                .unwrap_or_else(|| {
                    panic!(
                        "scheme {}: missing accessible status {label:?}; nodes: {:?}",
                        scheme.id,
                        update
                            .nodes
                            .iter()
                            .map(|(_, node)| (node.role(), node.label()))
                            .collect::<Vec<_>>()
                    )
                });
            assert_eq!(
                node.description(),
                Some(*detail),
                "scheme {}: status description for {label}",
                scheme.id
            );
            output.drop_without_applying_deltas();
        }
    }
}

#[test]
fn error_actions_labels_and_copied_code_follow_entry_backend() {
    use crate::cas::BackendId;

    let catalog = empty_catalog();
    for (backend, expected_label, leaked_label, code) in [
        (BackendId::Sage, "Copy Sage", "Copy SymPy", "sage: x + 1"),
        (BackendId::SymPy, "Copy SymPy", "Copy Sage", "x + 1"),
        (
            BackendId::Qalculate,
            "Copy Qalculate",
            "Copy Maxima",
            "x + 1",
        ),
        (
            BackendId::PariGp,
            "Copy PARI/GP",
            "Copy Qalculate",
            "x^2 + 1",
        ),
        (
            BackendId::custom("octave").unwrap(),
            "Copy Octave",
            "Copy Sage",
            "inv([1, 2; 3, 4; 5, 6])",
        ),
        (
            BackendId::custom("julia").unwrap(),
            "Copy Julia",
            "Copy Sage",
            "inv([1 2; 3 4; 5 6])",
        ),
    ] {
        let entry = HistoryEntry {
            backend,
            sage_display: code.to_string(),
            ..error_entry("x + 1", "runtime failure")
        };
        let ctx = egui::Context::default();
        let output = ctx.run_ui(Default::default(), |ui| {
            let _ = error_actions_with_capabilities(
                ui,
                &entry,
                &catalog,
                &[],
                &BackendCapabilities::for_backend(backend),
                crate::cas::registry::builtin_registry(),
            );
        });
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            collect_error_action_texts(&clipped.shape, &mut texts);
        }
        output.drop_without_applying_deltas();
        let visible: Vec<&str> = texts.iter().map(|(text, _, _)| text.as_str()).collect();
        assert!(
            visible.contains(&expected_label),
            "{backend:?}: missing `{expected_label}`; texts: {visible:?}"
        );
        assert!(
            visible.iter().all(|text| *text != leaked_label),
            "{backend:?}: leaked `{leaked_label}`; texts: {visible:?}"
        );
        click_action_copies(&entry, expected_label, code, |ui, entry| {
            let _ = error_actions_with_capabilities(
                ui,
                entry,
                &catalog,
                &[],
                &BackendCapabilities::for_backend(backend),
                crate::cas::registry::builtin_registry(),
            );
        });
    }
}
