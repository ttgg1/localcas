use super::*;
use crate::mathlang::CalculationKind;
use std::time::{Duration, Instant};

fn sample_entry(id: u64) -> HistoryEntry {
    HistoryEntry {
        id,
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
        copy_actions(ui, entry, latex, "fallback", "out", typst, false, false);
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
        copy_actions(ui, &entry, Some("x"), "x", "", &mut typst, false, true);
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
