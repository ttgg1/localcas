use super::*;
use crate::constants::{CatalogConstant, ConstantCategory, ConstantSource, ConstantsCatalog};
use crate::sage::protocol::{ConstantEntry, ErrorInfo, Response};
use std::fs;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

struct TestDir(PathBuf);

impl TestDir {
    fn new(name: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "localcas-browser-test-{}-{}-{}",
            std::process::id(),
            name,
            nanos
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> PathBuf {
        self.0.clone()
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn opening_tabs_and_toggle_state_preserve_filters() {
    let dir = TestDir::new("open");
    let mut state = BrowserState::new(dir.path());
    assert!(!state.open);
    state.open_examples();
    assert!(state.open);
    assert_eq!(state.tab, BrowserTab::Examples);
    state.example_query = "laplace".into();
    state.example_category = Some(ExampleCategory::Calculus);
    state.open_formulas();
    assert!(state.open);
    assert_eq!(state.tab, BrowserTab::Formulas);
    state.subject_filter = Some("Mechanics".into());
    state.open_examples();
    assert_eq!(state.example_query, "laplace");
    assert_eq!(state.example_category, Some(ExampleCategory::Calculus));
    state.open_formulas();
    assert_eq!(state.subject_filter.as_deref(), Some("Mechanics"));
}

#[test]
fn add_save_edit_favorite_delete_custom_formula_persists() {
    let dir = TestDir::new("crud");
    let config = dir.path();
    let mut state = BrowserState::new(config.clone());
    state.open_formulas();
    state.begin_add_formula();
    let editor = state.editor.as_mut().expect("editor opened");
    assert_eq!(editor.subject, "Mechanics");
    assert_eq!(editor.topic, "Kinematics");
    assert_eq!(editor.level, "Introductory");

    // Invalid required fields and invalid LaTeX are rejected with inline errors.
    editor.latex = r"\frac{".into();
    assert!(!state.save_editor());
    let editor = state.editor.as_ref().expect("editor stays open");
    let fields: Vec<&str> = editor.errors.iter().map(|error| error.field).collect();
    for field in ["title", "latex", "description"] {
        assert!(fields.contains(&field), "missing {field}: {fields:?}");
    }
    let editor = state.editor.as_mut().unwrap();
    editor.title = "Custom kinetic energy".into();
    editor.subject = "Mechanics".into();
    editor.topic = "Kinematics".into();
    editor.latex = r"K = \frac{1}{2} m v^{2}".into();
    editor.description = "Custom kinetic energy definition.".into();
    editor.tags = "energy, mechanics".into();
    editor.variables.push(FormulaVariable {
        symbol: "m".into(),
        meaning: "mass".into(),
        units: "kg".into(),
    });
    editor.variables.push(FormulaVariable::default());
    assert!(state.save_editor());
    assert!(state.editor.is_none());
    let saved_id = state
        .selected_formula_id
        .clone()
        .expect("saved formula selected");
    assert!(saved_id.starts_with("user-"));
    let saved = state
        .lookup_formula(&saved_id)
        .expect("custom saved")
        .clone();
    assert_eq!(saved.title, "Custom kinetic energy");
    assert_eq!(saved.tags, vec!["energy", "mechanics"]);
    assert_eq!(saved.variables.len(), 1, "blank variable rows are removed");
    assert_eq!(saved.id, saved_id);
    assert!(state.is_custom(&saved_id));

    // Persists across relaunch.
    let mut reloaded = BrowserState::new(config.clone());
    assert!(reloaded.lookup_formula(&saved_id).is_some());
    assert!(reloaded.is_custom(&saved_id));

    // Edit preserves id.
    reloaded.begin_edit_formula(&saved_id);
    let editor = reloaded.editor.as_mut().expect("edit editor");
    assert_eq!(editor.editing_id.as_deref(), Some(saved_id.as_str()));
    assert_eq!(editor.title, "Custom kinetic energy");
    editor.title = "Edited kinetic energy".into();
    assert!(reloaded.save_editor());
    let edited = reloaded.lookup_formula(&saved_id).unwrap().clone();
    assert_eq!(edited.id, saved_id);
    assert_eq!(edited.title, "Edited kinetic energy");
    assert_eq!(
        BrowserState::new(config.clone())
            .lookup_formula(&saved_id)
            .unwrap()
            .title,
        "Edited kinetic energy"
    );

    // Favorite and recent persist.
    assert!(reloaded.toggle_favorite(&saved_id));
    assert!(reloaded.store.favorites.contains(&saved_id));
    assert!(reloaded.select_formula(&saved_id));
    assert_eq!(
        reloaded.store.recent.first().map(String::as_str),
        Some(saved_id.as_str())
    );
    let reloaded = BrowserState::new(config.clone());
    assert!(reloaded.store.favorites.contains(&saved_id));
    assert_eq!(
        reloaded.store.recent.first().map(String::as_str),
        Some(saved_id.as_str())
    );

    // Delete removes only the custom formula and prunes stale favorite/recent ids.
    let mut reloaded = BrowserState::new(config);
    assert!(reloaded.delete_formula(&saved_id));
    assert!(reloaded.lookup_formula(&saved_id).is_none());
    assert!(reloaded.selected_formula_id.is_none());
    assert!(!reloaded.store.favorites.contains(&saved_id));
    assert!(!reloaded.store.recent.contains(&saved_id));
    let final_state = BrowserState::new(dir.path());
    assert!(final_state.lookup_formula(&saved_id).is_none());
    assert!(!final_state.store.favorites.contains(&saved_id));
    assert!(!final_state.store.recent.contains(&saved_id));
}

#[test]
fn builtin_formulas_are_read_only_and_cannot_be_edited_or_deleted() {
    let dir = TestDir::new("readonly");
    let mut state = BrowserState::new(dir.path());
    let builtin = formulas::builtin_formulas()
        .first()
        .expect("builtin formula")
        .id
        .clone();
    state.begin_edit_formula(&builtin);
    assert!(state.editor.is_none());
    assert!(state
        .status_message
        .as_deref()
        .unwrap_or("")
        .contains("read-only"));
    assert!(!state.delete_formula(&builtin));
    assert!(state.lookup_formula(&builtin).is_some());
    assert!(!state.is_custom(&builtin));
}

#[test]
fn filtered_formula_cache_honors_query_filters_level_and_favorites() {
    let dir = TestDir::new("filters");
    let mut state = BrowserState::new(dir.path());
    state.refresh_formula_cache();
    assert_eq!(
        state.formula_entries.len(),
        formulas::builtin_formulas().len()
    );

    state.formula_query = "QCD asymptotic freedom".into();
    state.refresh_formula_cache();
    assert!(!state.formula_entries.is_empty());
    assert!(state
        .formula_entries
        .iter()
        .any(|id| id == "hep-qcd-asymptotic-freedom"));

    state.formula_query.clear();
    state.subject_filter = Some(formulas::GRADUATE_SUBJECT.into());
    state.topic_filter = Some("QCD".into());
    state.level_filter = Some("Graduate".into());
    state.refresh_formula_cache();
    assert!(state.formula_entries.len() >= 10);
    assert!(state
        .formula_entries
        .iter()
        .all(|id| state.lookup_formula(id).unwrap().topic == "QCD"));

    let first = state.formula_entries[0].clone();
    state.favorites_only = true;
    state.refresh_formula_cache();
    assert!(state.formula_entries.is_empty(), "no favorites yet");
    state.toggle_favorite(&first);
    state.refresh_formula_cache();
    assert_eq!(state.formula_entries, vec![first]);
}

#[test]
fn editor_draft_conversion_roundtrips_and_validates_live_latex() {
    let mut editor = FormulaEditor::new("Mechanics".into(), "Kinematics".into());
    let initial_fields: Vec<&str> = editor
        .validate()
        .into_iter()
        .map(|error| error.field)
        .collect();
    assert_eq!(initial_fields, vec!["title", "latex", "description"]);
    editor.title = "Velocity".into();
    editor.latex = "v = dx/dt".into();
    editor.description = "Velocity definition.".into();
    editor.tags = "velocity, motion, ".into();
    editor.assumptions = "Line one\n\nLine two\n".into();
    editor.notes = "Note".into();
    editor.friendly_example = "  2*3  ".into();
    editor.sage_equivalent = "  diff(x, t)  ".into();
    editor.variables.push(FormulaVariable {
        symbol: "v".into(),
        meaning: "velocity".into(),
        units: "m/s".into(),
    });
    assert!(editor.validate().is_empty());
    editor.refresh_latex_check();
    assert!(matches!(editor.latex_check, Some((_, Ok(())))));
    editor.latex = r"\frac{".into();
    editor.refresh_latex_check();
    assert!(matches!(editor.latex_check, Some((_, Err(_)))));
    let formula = editor.to_formula();
    assert_eq!(formula.tags, vec!["velocity", "motion"]);
    assert_eq!(formula.assumptions, vec!["Line one", "Line two"]);
    assert_eq!(formula.friendly_example.as_deref(), Some("2*3"));
    assert_eq!(formula.sage_equivalent.as_deref(), Some("diff(x, t)"));

    // Loading a built-in into the editor preserves fields and id for edit.
    let builtin = formulas::builtin_formulas()
        .iter()
        .find(|formula| formula.id == "mech-kinematics-v")
        .or_else(|| formulas::builtin_formulas().first())
        .unwrap();
    let roundtrip = FormulaEditor::from_formula(builtin).to_formula();
    assert_eq!(roundtrip.id, builtin.id);
    assert_eq!(roundtrip.title, builtin.title);
    assert_eq!(roundtrip.latex, builtin.latex);
    assert_eq!(roundtrip.variables, builtin.variables);
}

#[test]
fn browser_window_renders_both_tabs_detail_and_editor_without_panicking() {
    let dir = TestDir::new("render");
    let ctx = egui::Context::default();
    let scheme = crate::app::scheme::scheme_by_id("dark_laboratory");
    let style = crate::app::scheme::math_style(&scheme, 1.0);
    let mut renderer = MathRenderer::new(&ctx);
    let mut state = BrowserState::new(dir.path());
    state.open_examples();
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 800.0),
        )),
        ..Default::default()
    };
    let output = ctx.run_ui(raw.clone(), |ui| {
        let action = browser_window_ui(ui.ctx(), &mut state, &mut renderer, &style);
        assert!(action.load_input.is_none());
        assert!(!action.close);
    });
    output.drop_without_applying_deltas();
    assert!(state.open);

    state.open_formulas();
    state.select_formula("mech-kinematics-v");
    let output = ctx.run_ui(raw.clone(), |ui| {
        let _ = browser_window_ui(ui.ctx(), &mut state, &mut renderer, &style);
    });
    output.drop_without_applying_deltas();
    assert_eq!(
        state.selected_formula_id.as_deref(),
        Some("mech-kinematics-v")
    );

    state.begin_add_formula();
    let output = ctx.run_ui(raw, |ui| {
        let _ = browser_window_ui(ui.ctx(), &mut state, &mut renderer, &style);
    });
    output.drop_without_applying_deltas();
    assert!(state.editor.is_some());
}

#[test]
fn formula_insert_actions_are_pure_and_use_new_or_sage_input() {
    let friendly = Formula {
        friendly_example: Some("1/2*9.81*3^2".into()),
        sage_equivalent: Some("g*3**2/2".into()),
        ..Default::default()
    };
    assert_eq!(
        formula_insert_input(&friendly).as_deref(),
        Some("1/2*9.81*3^2")
    );
    assert_eq!(
        insert_formula_action(&friendly),
        BrowserAction {
            load_input: Some("1/2*9.81*3^2".to_string()),
            close: true,
            refresh_constants: false,
            formula_calculation: None,
        }
    );
    let sage_only = Formula {
        sage_equivalent: Some("factor(x**2 - 1)".into()),
        ..Default::default()
    };
    assert_eq!(
        formula_insert_input(&sage_only).as_deref(),
        Some("sage: factor(x**2 - 1)")
    );
    assert_eq!(
        insert_formula_action(&sage_only),
        BrowserAction {
            load_input: Some("sage: factor(x**2 - 1)".to_string()),
            close: true,
            refresh_constants: false,
            formula_calculation: None,
        }
    );
    let no_insert = Formula::default();
    assert_eq!(insert_formula_action(&no_insert), BrowserAction::default());

    let example = &examples::all_examples()[0];
    assert_eq!(
        load_example_action(example),
        BrowserAction {
            load_input: Some(example.input.to_string()),
            close: true,
            refresh_constants: false,
            formula_calculation: None,
        }
    );
}

#[test]
fn typst_outcome_updates_converting_status_and_clears_on_failure() {
    let mut status = Some(TYPST_CONVERTING_STATUS.to_string());
    reconcile_typst_outcome(
        &mut status,
        &TypstOutcome::Copied {
            id: FORMULA_TYPST_ID,
            latex: "x".to_string(),
        },
    );
    assert_eq!(status.as_deref(), Some("Copied Typst."));

    let mut status = Some(TYPST_CONVERTING_STATUS.to_string());
    reconcile_typst_outcome(
        &mut status,
        &TypstOutcome::Failed {
            id: FORMULA_TYPST_ID,
            latex: "x".to_string(),
            message: "boom".to_string(),
        },
    );
    assert_eq!(status, None);

    // Other statuses and unrelated conversion ids are left untouched.
    let mut status = Some("Copied LaTeX.".to_string());
    reconcile_typst_outcome(
        &mut status,
        &TypstOutcome::Copied {
            id: FORMULA_TYPST_ID,
            latex: "x".to_string(),
        },
    );
    assert_eq!(status.as_deref(), Some("Copied LaTeX."));

    let mut status = Some(TYPST_CONVERTING_STATUS.to_string());
    reconcile_typst_outcome(
        &mut status,
        &TypstOutcome::Copied {
            id: FORMULA_TYPST_ID + 1,
            latex: "x".to_string(),
        },
    );
    assert_eq!(status.as_deref(), Some(TYPST_CONVERTING_STATUS));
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

fn row_test_input(events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800.0, 600.0),
        )),
        events,
        ..Default::default()
    }
}

fn label_selection_active(ctx: &egui::Context) -> bool {
    ctx.plugin::<egui::text_selection::LabelSelectionState>()
        .lock()
        .has_selection()
}

fn run_row_frame(
    ctx: &egui::Context,
    events: Vec<egui::Event>,
    mut render: impl FnMut(&mut egui::Ui) -> bool,
) -> (bool, Vec<(String, egui::Rect)>, bool) {
    let mut clicked = false;
    let output = ctx.run_ui(row_test_input(events), |ui| {
        ui.set_width(700.0);
        clicked |= render(ui);
    });
    let texts = rendered_texts(&output);
    output.drop_without_applying_deltas();
    let selecting = label_selection_active(ctx);
    (clicked, texts, selecting)
}

fn assert_row_text_click_works(
    ctx: &egui::Context,
    text: &str,
    mut render: impl FnMut(&mut egui::Ui) -> bool,
) {
    let (_, texts, _) = run_row_frame(ctx, vec![], &mut render);
    let rect = texts
        .iter()
        .find(|(rendered, _)| rendered == text)
        .unwrap_or_else(|| {
            panic!(
                "row text {text:?} was not rendered; got {:?}",
                texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
            )
        })
        .1;
    let pos = rect.center();
    let mut clicked = false;
    let mut selecting = false;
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
        let (frame_clicked, _, frame_selecting) = run_row_frame(ctx, events, &mut render);
        clicked |= frame_clicked;
        selecting |= frame_selecting;
    }
    assert!(
        clicked,
        "clicking directly on row text {text:?} must report a row click"
    );
    assert!(
        !selecting,
        "clicking directly on row text {text:?} must not start label text selection"
    );
}

#[test]
fn example_row_accepts_clicks_on_all_text_without_label_selection() {
    let entry = &examples::all_examples()[0];
    let targets = [
        entry.title.to_string(),
        format!("{} · {}", entry.category.label(), entry.tags.join(", ")),
        entry.description.to_string(),
        entry.input.to_string(),
        "Load →".to_string(),
    ];
    for target in targets {
        let ctx = egui::Context::default();
        assert_row_text_click_works(&ctx, &target, |ui| {
            example_row(ui, entry, EXAMPLE_ROW_HEIGHT)
        });
    }
}

#[test]
fn formula_row_accepts_clicks_on_all_text_without_label_selection() {
    let formula = formulas::builtin_formulas()
        .iter()
        .find(|formula| formula.id == "mech-kinematics-v")
        .expect("builtin formula present");
    let targets = [
        "★".to_string(),
        formula.title.clone(),
        "custom".to_string(),
        format!("{} · {}", formula.subject, formula.topic),
    ];
    for target in targets {
        let ctx = egui::Context::default();
        assert_row_text_click_works(&ctx, &target, |ui| {
            formula_row(ui, formula, false, true, true, FORMULA_ROW_HEIGHT)
        });
    }
}

fn browser_test_input(events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 800.0),
        )),
        events,
        ..Default::default()
    }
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

#[test]
fn browser_window_row_text_clicks_load_example_and_select_formula() {
    let scheme = crate::app::scheme::scheme_by_id("dark_laboratory");
    let style = crate::app::scheme::math_style(&scheme, 1.0);

    // Clicking the example row title loads the example and closes the browser.
    {
        let dir = TestDir::new("row-click-example");
        let ctx = egui::Context::default();
        let mut renderer = MathRenderer::new(&ctx);
        let mut state = BrowserState::new(dir.path());
        let entry = &examples::all_examples()[0];
        state.open_examples();
        state.example_query = "mixed arithmetic".to_string();
        let mut run = |state: &mut BrowserState, events| {
            let mut action = BrowserAction::default();
            let output = ctx.run_ui(browser_test_input(events), |ui| {
                action = browser_window_ui(ui.ctx(), state, &mut renderer, &style);
            });
            let texts = rendered_texts(&output);
            output.drop_without_applying_deltas();
            (texts, action)
        };
        // The window's first frame is an invisible sizing pass.
        let _ = run(&mut state, vec![]);
        let (texts, _) = run(&mut state, vec![]);
        let pos = texts
            .iter()
            .find(|(text, _)| text == entry.title)
            .unwrap_or_else(|| {
                panic!(
                    "example row title rendered; got {:?}",
                    texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
                )
            })
            .1
            .center();
        let mut load_input = None;
        let mut close = false;
        let mut selecting = false;
        for events in click_events(pos) {
            let (_, action) = run(&mut state, events);
            load_input = load_input.or(action.load_input);
            close |= action.close;
            selecting |= label_selection_active(&ctx);
        }
        assert_eq!(load_input.as_deref(), Some(entry.input));
        assert!(close, "clicking example row text must close the browser");
        assert!(!selecting, "example row text click must not select text");
    }

    // Clicking the formula row title selects that formula.
    {
        let dir = TestDir::new("row-click-formula");
        let ctx = egui::Context::default();
        let mut renderer = MathRenderer::new(&ctx);
        let mut state = BrowserState::new(dir.path());
        let formula = formulas::builtin_formulas()
            .iter()
            .find(|formula| formula.id == "mech-kinematics-v")
            .expect("builtin formula present");
        state.open_formulas();
        state.formula_query = "Velocity as time derivative".to_string();
        let mut run = |state: &mut BrowserState, events| {
            let output = ctx.run_ui(browser_test_input(events), |ui| {
                let _ = browser_window_ui(ui.ctx(), state, &mut renderer, &style);
            });
            let texts = rendered_texts(&output);
            output.drop_without_applying_deltas();
            texts
        };
        // The window's first frame is an invisible sizing pass.
        let _ = run(&mut state, vec![]);
        let texts = run(&mut state, vec![]);
        let pos = texts
            .iter()
            .find(|(text, _)| text == &formula.title)
            .unwrap_or_else(|| {
                panic!(
                    "formula row title rendered; got {:?}",
                    texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
                )
            })
            .1
            .center();
        for events in click_events(pos) {
            let _ = run(&mut state, events);
            assert!(
                !label_selection_active(&ctx),
                "formula row text click must not select text"
            );
        }
        assert_eq!(
            state.selected_formula_id.as_deref(),
            Some(formula.id.as_str())
        );
    }
}

#[test]
fn formula_detail_prose_remains_selectable() {
    let dir = TestDir::new("detail-prose");
    let ctx = egui::Context::default();
    let scheme = crate::app::scheme::scheme_by_id("dark_laboratory");
    let style = crate::app::scheme::math_style(&scheme, 1.0);
    let mut renderer = MathRenderer::new(&ctx);
    let mut state = BrowserState::new(dir.path());
    state.open_formulas();
    state.select_formula("mech-kinematics-v");
    let description = state
        .lookup_formula("mech-kinematics-v")
        .expect("builtin formula present")
        .description
        .clone();
    let mut action = BrowserAction::default();
    let mut run = |events| {
        let output = ctx.run_ui(row_test_input(events), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("browser-formula-detail-test")
                .show(ui, |ui| {
                    formula_detail_ui(ui, &mut state, &mut renderer, &style, &mut action);
                });
        });
        let texts = rendered_texts(&output);
        output.drop_without_applying_deltas();
        texts
    };
    let texts = run(vec![]);
    let rect = texts
        .iter()
        .find(|(text, _)| text == &description)
        .expect("formula description is rendered in detail prose")
        .1;
    let pos = rect.center();
    run(vec![egui::Event::PointerMoved(pos)]);
    run(vec![egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    }]);
    assert!(
        label_selection_active(&ctx),
        "ordinary formula detail prose must remain selectable"
    );
}

#[allow(clippy::too_many_arguments)]
fn fixture_wire_entry(
    name: &str,
    title: &str,
    aliases: &[&str],
    key: &str,
    value: &str,
    unit: &str,
    uncertainty: &str,
    relative: &str,
) -> ConstantEntry {
    ConstantEntry {
        name: name.into(),
        title: title.into(),
        aliases: aliases.iter().map(|s| (*s).to_string()).collect(),
        scipy_key: key.into(),
        value: value.into(),
        unit: unit.into(),
        uncertainty: uncertainty.into(),
        relative_uncertainty: relative.into(),
    }
}

fn fixture_constants_catalog() -> ConstantsCatalog {
    let response = Response::Constants {
        id: 1,
        ok: true,
        available: true,
        codata: Some("CODATA 2022".into()),
        entries: vec![
            fixture_wire_entry(
                "speed_of_light_in_vacuum",
                "speed of light in vacuum",
                &["c", "speed_of_light"],
                "speed of light in vacuum",
                "299792458.0",
                "m s^-1",
                "0.0",
                "0.0",
            ),
            fixture_wire_entry(
                "electron_mass",
                "electron mass",
                &["m_e", "electron_mass"],
                "electron mass",
                "9.1093837139e-31",
                "kg",
                "2.8e-40",
                "3.0737534919376406e-10",
            ),
            fixture_wire_entry(
                "fine_structure_constant",
                "fine-structure constant",
                &["alpha", "fine_structure"],
                "fine-structure constant",
                "0.0072973525643",
                "",
                "1.1e-12",
                "1.5e-10",
            ),
        ],
        error: None,
    };
    ConstantsCatalog::from_response(response).expect("fixture catalog converts")
}

fn fixture_unavailable_catalog() -> ConstantsCatalog {
    let response = Response::Constants {
        id: 2,
        ok: true,
        available: false,
        codata: None,
        entries: vec![],
        error: Some(ErrorInfo {
            kind: "ImportError".into(),
            message:
                "SciPy is not available in the configured Sage Python; physical constants are unavailable."
                    .into(),
        }),
    };
    ConstantsCatalog::from_response(response).expect("unavailable catalog converts")
}

#[test]
fn constants_catalog_state_filters_search_selects_copy_and_insert_actions() {
    let dir = TestDir::new("constants-state");
    let mut state = BrowserState::new(dir.path());
    assert_eq!(state.constants_status, ConstantsLoadState::Loading);
    assert_eq!(state.constants_catalog.sage_entries().count(), 12);
    assert_eq!(state.constants_catalog.scipy_entries().count(), 0);
    state.open_constants();
    assert!(state.open);
    assert_eq!(state.tab, BrowserTab::Constants);

    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    assert_eq!(state.constants_status, ConstantsLoadState::Ready);
    assert_eq!(state.constants_catalog.entries.len(), 15);
    assert_eq!(state.constants_catalog.sage_entries().count(), 12);
    assert_eq!(state.constants_catalog.scipy_entries().count(), 3);

    state.refresh_constants_cache();
    assert_eq!(state.constants_entries.len(), 15);

    state.constants_source = Some(ConstantSource::SciPy);
    state.refresh_constants_cache();
    assert_eq!(state.constants_entries.len(), 3);
    assert!(state
        .constants_entries
        .iter()
        .all(|id| id.starts_with("scipy:")));
    state.constants_source = Some(ConstantSource::Sage);
    state.refresh_constants_cache();
    assert_eq!(state.constants_entries.len(), 12);
    state.constants_source = None;

    state.constants_category = Some(ConstantCategory::Physical);
    state.refresh_constants_cache();
    assert_eq!(state.constants_entries.len(), 3);
    state.constants_category = Some(ConstantCategory::Mathematical);
    state.refresh_constants_cache();
    assert_eq!(state.constants_entries.len(), 12);
    state.constants_category = None;

    state.constants_unit = "KG".into();
    state.refresh_constants_cache();
    assert_eq!(state.constants_entries, vec!["scipy:electron_mass"]);
    state.constants_unit.clear();

    state.constants_query = "m_e".into();
    state.refresh_constants_cache();
    assert!(state
        .constants_entries
        .iter()
        .any(|id| id == "scipy:electron_mass"));
    state.constants_query = "SPEED OF LIGHT".into();
    state.refresh_constants_cache();
    assert_eq!(
        state.constants_entries,
        vec!["scipy:speed_of_light_in_vacuum"]
    );
    state.constants_query = "299792458".into();
    state.refresh_constants_cache();
    assert_eq!(
        state.constants_entries,
        vec!["scipy:speed_of_light_in_vacuum"]
    );
    state.constants_query.clear();
    state.refresh_constants_cache();

    assert!(state.select_constant("scipy:electron_mass"));
    assert_eq!(
        state.selected_constant().map(|c| c.id.as_str()),
        Some("scipy:electron_mass")
    );
    assert!(!state.select_constant("scipy:does_not_exist"));

    let golden = state
        .lookup_constant("sage:golden_ratio")
        .expect("static golden ratio")
        .clone();
    assert_eq!(
        insert_constant_action(&golden).load_input.as_deref(),
        Some("golden_ratio")
    );
    assert!(insert_constant_action(&golden).close);
    assert!(!insert_constant_action(&golden).refresh_constants);
    assert_eq!(
        insert_constant_action(&golden).load_input.as_deref(),
        Some(golden.insert.as_str())
    );
    let golden_copy = constant_copy_payloads(&golden);
    assert_eq!(golden_copy.name, "golden_ratio");
    assert_eq!(golden_copy.value, golden.value);
    assert_eq!(golden_copy.units, None);
    assert_eq!(golden_copy.latex, r"\phi");
    assert_eq!(golden_copy.sage, "golden_ratio");
    assert_eq!(golden_copy.python, None);

    let light = state
        .lookup_constant("scipy:speed_of_light_in_vacuum")
        .expect("speed of light")
        .clone();
    assert_eq!(
        insert_constant_action(&light).load_input.as_deref(),
        Some("#speed_of_light_in_vacuum")
    );
    let light_copy = constant_copy_payloads(&light);
    assert_eq!(light_copy.name, "#speed_of_light_in_vacuum");
    assert_eq!(light_copy.value, "299792458.0");
    assert_eq!(light_copy.units.as_deref(), Some("m s^-1"));
    assert_eq!(light_copy.latex, r"\mathrm{speed\_of\_light\_in\_vacuum}");
    assert_eq!(
        light_copy.sage,
        "__localcas_physical_constant__('speed_of_light_in_vacuum')"
    );
    assert_eq!(light_copy.python.as_deref(), Some("scipy.constants.c"));

    let fine = state
        .lookup_constant("scipy:fine_structure_constant")
        .expect("fine structure")
        .clone();
    let fine_copy = constant_copy_payloads(&fine);
    assert_eq!(fine_copy.units, None, "dimensionless SciPy constant");
    assert_eq!(fine_copy.python.as_deref(), Some("scipy.constants.alpha"));

    let inf = state
        .lookup_constant("sage:inf")
        .expect("infinity entry")
        .clone();
    assert_eq!(
        insert_constant_action(&inf).load_input.as_deref(),
        Some("inf")
    );
}

#[test]
fn constants_catalog_unavailable_error_reload_and_selection_lifecycle() {
    let dir = TestDir::new("constants-lifecycle");
    let mut state = BrowserState::new(dir.path());
    state.open_constants();
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    assert!(state.select_constant("scipy:electron_mass"));
    state.mark_constants_refreshing();
    assert_eq!(state.constants_status, ConstantsLoadState::Loading);
    assert_eq!(
        state.constants_catalog.scipy_entries().count(),
        3,
        "manual refresh keeps the current entries visible until the new result arrives"
    );

    // Bridge restart clears SciPy entries and a SciPy selection while Sage
    // entries stay available.
    state.reset_constants_for_restart();
    assert_eq!(state.constants_status, ConstantsLoadState::Loading);
    assert_eq!(state.constants_catalog.sage_entries().count(), 12);
    assert_eq!(state.constants_catalog.scipy_entries().count(), 0);
    assert!(state.selected_constant_id.is_none());

    // A Sage selection survives a restart/reset.
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    assert!(state.select_constant("sage:golden_ratio"));
    state.reset_constants_for_restart();
    assert_eq!(
        state.selected_constant_id.as_deref(),
        Some("sage:golden_ratio")
    );

    // Missing SciPy is a successful unavailable outcome with Sage still usable.
    state.set_constants_outcome(Ok(fixture_unavailable_catalog()));
    match &state.constants_status {
        ConstantsLoadState::Unavailable(message) => {
            assert!(message.contains("SciPy is not available"), "{message}");
        }
        other => panic!("expected unavailable state, got {other:?}"),
    }
    assert_eq!(state.constants_catalog.sage_entries().count(), 12);
    assert_eq!(state.constants_catalog.scipy_entries().count(), 0);
    assert!(!state.select_constant("scipy:electron_mass"));
    assert!(state.select_constant("sage:catalan"));

    // Transport/protocol errors keep static Sage entries and a Sage selection.
    state.set_constants_outcome(Err("transport failed".into()));
    assert_eq!(
        state.constants_status,
        ConstantsLoadState::Error("transport failed".into())
    );
    assert_eq!(state.constants_catalog.sage_entries().count(), 12);
    assert_eq!(state.constants_catalog.scipy_entries().count(), 0);
    assert_eq!(state.selected_constant_id.as_deref(), Some("sage:catalan"));

    state.set_constants_bridge_error("worker failed".into());
    assert_eq!(
        state.constants_status,
        ConstantsLoadState::Error("worker failed".into())
    );
    assert_eq!(state.constants_catalog.sage_entries().count(), 12);
    assert_eq!(state.constants_catalog.scipy_entries().count(), 0);
    assert_eq!(state.selected_constant_id.as_deref(), Some("sage:catalan"));

    // Filter/selection state survives closing and reopening the browser.
    state.constants_query = "pi".into();
    state.constants_source = Some(ConstantSource::Sage);
    state.constants_unit = "m".into();
    state.open_constants();
    state.open_examples();
    state.open_constants();
    assert_eq!(state.constants_query, "pi");
    assert_eq!(state.constants_source, Some(ConstantSource::Sage));
    assert_eq!(state.constants_unit, "m");
    assert_eq!(state.selected_constant_id.as_deref(), Some("sage:catalan"));
}

#[test]
fn constant_row_accepts_clicks_on_all_text_without_label_selection() {
    let golden = ConstantsCatalog::static_sage_entries()
        .into_iter()
        .find(|constant| constant.name == "golden_ratio")
        .expect("golden ratio entry");
    for target in [
        "golden_ratio".to_string(),
        "Golden ratio".to_string(),
        "Sage · Mathematical".to_string(),
    ] {
        let ctx = egui::Context::default();
        assert_row_text_click_works(&ctx, &target, |ui| {
            constant_row(ui, &golden, false, CONSTANT_ROW_HEIGHT)
        });
    }

    let catalog = fixture_constants_catalog();
    let electron = catalog.get("scipy:electron_mass").expect("electron entry");
    for target in [
        "#electron_mass".to_string(),
        "electron mass".to_string(),
        "SciPy · Physical · kg".to_string(),
    ] {
        let ctx = egui::Context::default();
        assert_row_text_click_works(&ctx, &target, |ui| {
            constant_row(ui, electron, true, CONSTANT_ROW_HEIGHT)
        });
    }
}

fn constants_browser_input(size: egui::Vec2, events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        events,
        ..Default::default()
    }
}

fn render_constants_browser(
    ctx: &egui::Context,
    state: &mut BrowserState,
    renderer: &mut MathRenderer,
    style: &crate::render::MathStyle,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> (Vec<(String, egui::Rect)>, BrowserAction, Vec<String>) {
    let mut action = BrowserAction::default();
    let output = ctx.run_ui(constants_browser_input(size, events), |ui| {
        action = browser_window_ui(ui.ctx(), state, renderer, style);
    });
    let texts = rendered_texts(&output);
    let copied: Vec<String> = output
        .platform_output
        .commands
        .iter()
        .filter_map(|command| match command {
            egui::OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        })
        .collect();
    output.drop_without_applying_deltas();
    (texts, action, copied)
}

fn click_constants_browser_label(
    ctx: &egui::Context,
    state: &mut BrowserState,
    renderer: &mut MathRenderer,
    style: &crate::render::MathStyle,
    size: egui::Vec2,
    label: &str,
) -> (Vec<(String, egui::Rect)>, BrowserAction, Vec<String>) {
    let (texts, _, _) = render_constants_browser(ctx, state, renderer, style, size, vec![]);
    let pos = texts
        .iter()
        .find(|(text, _)| text == label)
        .map(|(_, rect)| rect.center())
        .unwrap_or_else(|| {
            panic!(
                "missing constants browser label {label:?}; rendered: {:?}",
                texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
            )
        });
    let mut combined = BrowserAction::default();
    let mut copied = Vec::new();
    let mut last_texts = texts;
    for events in click_events(pos) {
        let (texts, action, commands) =
            render_constants_browser(ctx, state, renderer, style, size, events);
        combined.refresh_constants |= action.refresh_constants;
        combined.close |= action.close;
        if combined.load_input.is_none() {
            combined.load_input = action.load_input;
        }
        copied.extend(commands);
        last_texts = texts;
    }
    (last_texts, combined, copied)
}

fn texts_contain(texts: &[(String, egui::Rect)], needle: &str) -> bool {
    texts.iter().any(|(text, _)| text.contains(needle))
}

#[test]
fn constants_tab_egui_renders_filters_detail_copy_and_insert() {
    let dir = TestDir::new("constants-ui");
    let ctx = egui::Context::default();
    let scheme = crate::app::scheme::scheme_by_id("dark_laboratory");
    let style = crate::app::scheme::math_style(&scheme, 1.0);
    let mut renderer = MathRenderer::new(&ctx);
    let mut state = BrowserState::new(dir.path());
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    state.open_constants();
    let size = egui::vec2(1280.0, 800.0);

    // The window's first frames include an invisible sizing pass.
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (texts, _, _) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    for label in ["Examples", "Formulas", "Constants"] {
        assert!(
            texts.iter().any(|(text, _)| text == label),
            "tab {label:?} missing: {:?}",
            texts.iter().map(|(t, _)| t).collect::<Vec<_>>()
        );
    }
    assert!(texts_contain(&texts, "CODATA 2022"));
    assert!(texts.iter().any(|(text, _)| text == "golden_ratio"));
    assert!(texts_contain(&texts, "Sage · Mathematical"));

    // Filter to SciPy entries through the UI source filter.
    let (texts, action, _) =
        click_constants_browser_label(&ctx, &mut state, &mut renderer, &style, size, "SciPy");
    assert!(!action.close);
    assert_eq!(state.constants_source, Some(ConstantSource::SciPy));
    assert!(texts.iter().any(|(text, _)| text == "electron mass"));
    assert!(texts_contain(&texts, "SciPy · Physical · kg"));
    assert!(!texts.iter().any(|(text, _)| text == "Golden ratio"));

    // Selecting a row shows its full detail pane.
    let (texts, _, _) = click_constants_browser_label(
        &ctx,
        &mut state,
        &mut renderer,
        &style,
        size,
        "electron mass",
    );
    assert_eq!(
        state.selected_constant_id.as_deref(),
        Some("scipy:electron_mass")
    );
    for needle in [
        "#electron_mass",
        "electron mass",
        "9.1093837139e-31",
        "kg",
        "2.8e-40",
        "3.0737534919376406e-10",
        "CODATA 2022",
        "m_e, electron_mass",
        "Copy name",
        "Copy value",
        "Copy units",
        "Copy LaTeX",
        "Copy Sage",
        "Copy Python",
        "Insert into input",
    ] {
        assert!(
            texts_contain(&texts, needle),
            "constants detail missing {needle:?}; texts: {:?}",
            texts.iter().map(|(t, _)| t).collect::<Vec<_>>()
        );
    }

    // Render the detail pane at full height to exercise the lower fields.
    let mut detail_action = BrowserAction::default();
    let output = ctx.run_ui(
        constants_browser_input(egui::vec2(900.0, 1600.0), vec![]),
        |ui| {
            egui::ScrollArea::vertical()
                .id_salt("constants-detail-tall-test")
                .show(ui, |ui| {
                    constant_detail_ui(ui, &mut state, &mut renderer, &style, &mut detail_action);
                });
        },
    );
    let detail_texts = rendered_texts(&output);
    output.drop_without_applying_deltas();
    for needle in [
        "Value (runtime float)",
        "Relative precision/uncertainty",
        "3.0737534919376406e-10",
        "CODATA provenance",
        "Aliases",
        "m_e, electron_mass",
        "SciPy key",
        "electron mass",
        "Sage equivalent",
        "__localcas_physical_constant__('electron_mass')",
        "Python equivalent",
        "scipy.constants.m_e",
        "LaTeX",
        "m_{e}",
    ] {
        assert!(
            texts_contain(&detail_texts, needle),
            "constants tall detail missing {needle:?}; texts: {:?}",
            detail_texts.iter().map(|(t, _)| t).collect::<Vec<_>>()
        );
    }

    let (_, _, copied) =
        click_constants_browser_label(&ctx, &mut state, &mut renderer, &style, size, "Copy name");
    assert!(
        copied.iter().any(|text| text == "#electron_mass"),
        "{copied:?}"
    );
    assert_eq!(state.constants_message.as_deref(), Some("Copied name."));

    let (_, _, copied) =
        click_constants_browser_label(&ctx, &mut state, &mut renderer, &style, size, "Copy value");
    assert!(
        copied.iter().any(|text| text == "9.1093837139e-31"),
        "{copied:?}"
    );

    let (_, _, copied) =
        click_constants_browser_label(&ctx, &mut state, &mut renderer, &style, size, "Copy units");
    assert!(copied.iter().any(|text| text == "kg"), "{copied:?}");

    let (_, _, copied) =
        click_constants_browser_label(&ctx, &mut state, &mut renderer, &style, size, "Copy LaTeX");
    assert!(copied.iter().any(|text| text == "m_{e}"), "{copied:?}");

    let (_, _, copied) =
        click_constants_browser_label(&ctx, &mut state, &mut renderer, &style, size, "Copy Sage");
    assert!(
        copied
            .iter()
            .any(|text| text == "__localcas_physical_constant__('electron_mass')"),
        "{copied:?}"
    );

    let (_, _, copied) =
        click_constants_browser_label(&ctx, &mut state, &mut renderer, &style, size, "Copy Python");
    assert!(
        copied.iter().any(|text| text == "scipy.constants.m_e"),
        "{copied:?}"
    );

    let (_, action, _) = click_constants_browser_label(
        &ctx,
        &mut state,
        &mut renderer,
        &style,
        size,
        "Insert into input",
    );
    assert_eq!(action.load_input.as_deref(), Some("#electron_mass"));
    assert!(action.close);
    assert!(!action.refresh_constants);

    // A static Sage constant detail renders without SciPy-only fields/actions.
    // Insert closed the browser; reopen and switch the source filter to Sage.
    state.open_constants();
    state.constants_source = Some(ConstantSource::Sage);
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (_, _, _) = click_constants_browser_label(
        &ctx,
        &mut state,
        &mut renderer,
        &style,
        size,
        "Golden ratio",
    );
    assert_eq!(
        state.selected_constant_id.as_deref(),
        Some("sage:golden_ratio")
    );
    let (texts, _, _) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    for needle in [
        "golden_ratio",
        "Golden ratio",
        "Copy name",
        "Copy units",
        "Copy Python",
    ] {
        assert!(texts_contain(&texts, needle), "missing {needle:?}");
    }
    let mut detail_action = BrowserAction::default();
    let output = ctx.run_ui(
        constants_browser_input(egui::vec2(900.0, 1600.0), vec![]),
        |ui| {
            egui::ScrollArea::vertical()
                .id_salt("constants-detail-sage-test")
                .show(ui, |ui| {
                    constant_detail_ui(ui, &mut state, &mut renderer, &style, &mut detail_action);
                });
        },
    );
    let detail_texts = rendered_texts(&output);
    output.drop_without_applying_deltas();
    for needle in [
        "Approximation",
        "Sage equivalent",
        "Use golden_ratio; phi remains an ordinary variable name.",
        "Sage equivalent",
        "golden_ratio",
        "LaTeX",
        r"\phi",
    ] {
        assert!(
            texts_contain(&detail_texts, needle),
            "Sage constant detail missing {needle:?}"
        );
    }
    let (_, action, _) = click_constants_browser_label(
        &ctx,
        &mut state,
        &mut renderer,
        &style,
        size,
        "Insert into input",
    );
    assert_eq!(action.load_input.as_deref(), Some("golden_ratio"));
    assert!(action.close);
}

#[test]
fn constants_tab_shows_loading_unavailable_error_states_and_retry_refresh() {
    let dir = TestDir::new("constants-states");
    let ctx = egui::Context::default();
    let scheme = crate::app::scheme::scheme_by_id("dark_laboratory");
    let style = crate::app::scheme::math_style(&scheme, 1.0);
    let mut renderer = MathRenderer::new(&ctx);
    let mut state = BrowserState::new(dir.path());
    state.open_constants();
    let size = egui::vec2(1280.0, 800.0);
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (texts, _, _) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    assert!(texts_contain(&texts, "Loading physical constants"));
    assert!(texts.iter().any(|(text, _)| text == "Golden ratio"));
    assert!(texts.iter().any(|(text, _)| text == "Pi"));
    let (_, action, _) =
        click_constants_browser_label(&ctx, &mut state, &mut renderer, &style, size, "Refresh");
    assert!(
        !action.refresh_constants,
        "Refresh must be non-triggering while loading"
    );
    assert_eq!(state.constants_status, ConstantsLoadState::Loading);

    state.set_constants_outcome(Ok(fixture_unavailable_catalog()));
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (texts, _, _) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    assert!(texts_contain(&texts, "Physical constants unavailable"));
    assert!(texts_contain(&texts, "SciPy is not available"));
    assert!(texts_contain(
        &texts,
        "Sage mathematical constants remain available"
    ));
    assert!(texts.iter().any(|(text, _)| text == "Retry"));
    assert!(texts.iter().any(|(text, _)| text == "Golden ratio"));
    let (_, action, _) =
        click_constants_browser_label(&ctx, &mut state, &mut renderer, &style, size, "Retry");
    assert!(action.refresh_constants);
    assert_eq!(state.constants_status, ConstantsLoadState::Loading);

    state.set_constants_outcome(Err("transport failed without network".into()));
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (texts, _, _) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    assert!(texts_contain(&texts, "Could not load physical constants"));
    assert!(texts_contain(&texts, "transport failed without network"));
    assert!(texts.iter().any(|(text, _)| text == "Retry"));
    assert!(texts.iter().any(|(text, _)| text == "Golden ratio"));
    let (_, action, _) =
        click_constants_browser_label(&ctx, &mut state, &mut renderer, &style, size, "Retry");
    assert!(action.refresh_constants);

    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (_, action, _) =
        click_constants_browser_label(&ctx, &mut state, &mut renderer, &style, size, "Refresh");
    assert!(action.refresh_constants);
    assert_eq!(state.constants_status, ConstantsLoadState::Loading);
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (texts, _, _) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    assert!(texts_contain(&texts, "Refreshing physical constants"));
    assert!(texts.iter().any(|(text, _)| text == "Golden ratio"));
    let (_, action, _) =
        click_constants_browser_label(&ctx, &mut state, &mut renderer, &style, size, "Refresh");
    assert!(
        !action.refresh_constants,
        "Refresh must be non-triggering while refreshing"
    );
    assert_eq!(state.constants_status, ConstantsLoadState::Loading);
}

#[test]
fn browser_tabs_show_no_results_and_clear_filters_restores_results() {
    let dir = TestDir::new("no-results");
    let ctx = egui::Context::default();
    let scheme = crate::app::scheme::scheme_by_id("dark_laboratory");
    let style = crate::app::scheme::math_style(&scheme, 1.0);
    let mut renderer = MathRenderer::new(&ctx);
    let mut state = BrowserState::new(dir.path());
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    let size = egui::vec2(1280.0, 800.0);

    // Examples no-results message and Clear filters reset query/category.
    state.open_examples();
    state.example_query = "definitely-no-such-example-term".into();
    state.example_category = Some(ExampleCategory::Advanced);
    state.refresh_example_cache();
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (texts, _, _) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    assert!(texts_contain(&texts, "No examples match"));
    assert!(texts_contain(&texts, "Showing 0 of"));
    let _ = click_constants_browser_label(
        &ctx,
        &mut state,
        &mut renderer,
        &style,
        size,
        "Clear filters",
    );
    assert!(state.example_query.is_empty());
    assert_eq!(state.example_category, None);
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (texts, _, _) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    assert_eq!(state.example_entries.len(), examples::all_examples().len());
    assert!(texts_contain(
        &texts,
        &format!(
            "Showing {} of {} examples",
            examples::all_examples().len(),
            examples::all_examples().len()
        )
    ));

    // Formulas no-results message and Clear filters reset query and all filters.
    state.open_formulas();
    state.formula_query = "definitely-no-such-formula-term".into();
    state.subject_filter = Some("Mechanics".into());
    state.topic_filter = Some("Kinematics".into());
    state.level_filter = Some("Introductory".into());
    state.favorites_only = true;
    state.refresh_formula_cache();
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (texts, _, _) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    assert!(texts_contain(&texts, "No formulas match"));
    assert!(texts_contain(&texts, "0 formulas"));
    let _ = click_constants_browser_label(
        &ctx,
        &mut state,
        &mut renderer,
        &style,
        size,
        "Clear filters",
    );
    assert!(state.formula_query.is_empty());
    assert_eq!(state.subject_filter, None);
    assert_eq!(state.topic_filter, None);
    assert_eq!(state.level_filter, None);
    assert!(!state.favorites_only);
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (texts, _, _) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    assert_eq!(
        state.formula_entries.len(),
        formulas::builtin_formulas().len()
    );
    assert!(texts_contain(
        &texts,
        &format!("{} formulas", formulas::builtin_formulas().len())
    ));

    // Constants no-results message and Clear filters reset query/source/category/unit.
    state.open_constants();
    state.constants_query = "definitely-no-such-constant-term".into();
    state.constants_source = Some(ConstantSource::SciPy);
    state.constants_category = Some(ConstantCategory::Physical);
    state.constants_unit = "zz".into();
    state.refresh_constants_cache();
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (texts, _, _) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    assert!(texts_contain(&texts, "No constants match"));
    let _ = click_constants_browser_label(
        &ctx,
        &mut state,
        &mut renderer,
        &style,
        size,
        "Clear filters",
    );
    assert!(state.constants_query.is_empty());
    assert_eq!(state.constants_source, None);
    assert_eq!(state.constants_category, None);
    assert!(state.constants_unit.is_empty());
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (texts, _, _) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    assert_eq!(
        state.constants_entries.len(),
        state.constants_catalog.entries.len()
    );
    assert!(texts_contain(
        &texts,
        &format!(
            "Showing {} of {} constants",
            state.constants_catalog.entries.len(),
            state.constants_catalog.entries.len()
        )
    ));
    assert!(texts.iter().any(|(text, _)| text == "Golden ratio"));

    // Guide no-results message and Clear filters reset query/topic.
    state.open_guide();
    state.guide_query = "definitely-no-such-guide-term".into();
    state.guide_topic = Some("complex-numbers".into());
    state.refresh_guide_cache();
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (texts, _, _) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    assert!(texts_contain(&texts, "No guide sections match"));
    let _ = click_constants_browser_label(
        &ctx,
        &mut state,
        &mut renderer,
        &style,
        size,
        "Clear filters",
    );
    assert!(state.guide_query.is_empty());
    assert_eq!(state.guide_topic, None);
    let total_sections: usize = crate::help::documents()
        .iter()
        .map(|document| document.sections.len())
        .sum();
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (texts, _, _) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    assert_eq!(state.guide_hits.len(), total_sections);
    assert!(texts_contain(
        &texts,
        &format!("Showing {} of {} sections", total_sections, total_sections)
    ));
    assert!(texts_contain(&texts, "Getting started with localcas"));
}

#[test]
fn constants_loading_shows_progress_indicator_and_disables_refresh_control() {
    let dir = TestDir::new("constants-loading-a11y");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let scheme = crate::app::scheme::scheme_by_id("dark_laboratory");
    crate::app::scheme::apply_visuals(&ctx, &scheme);
    let style = crate::app::scheme::math_style(&scheme, 1.0);
    let mut renderer = MathRenderer::new(&ctx);
    let mut state = BrowserState::new(dir.path());
    state.open_constants();
    let size = egui::vec2(1280.0, 800.0);
    // The window's first frame includes an invisible sizing pass.
    let output = ctx.run_ui(constants_browser_input(size, vec![]), |ui| {
        let _ = browser_window_ui(ui.ctx(), &mut state, &mut renderer, &style);
    });
    output.drop_without_applying_deltas();
    let output = ctx.run_ui(constants_browser_input(size, vec![]), |ui| {
        let _ = browser_window_ui(ui.ctx(), &mut state, &mut renderer, &style);
    });
    let update = output.platform_output.accesskit_update.clone();
    let texts = rendered_texts(&output);
    assert!(texts_contain(&texts, "Loading physical constants"));
    output.drop_without_applying_deltas();
    let update = update.expect("accesskit update");
    let has_progress = update
        .nodes
        .iter()
        .any(|(_, node)| node.role() == egui::accesskit::Role::ProgressIndicator);
    assert!(has_progress, "loading state must expose progress feedback");
    let refresh = update
        .nodes
        .iter()
        .find_map(|(_, node)| {
            (node.role() == egui::accesskit::Role::Button && node.label() == Some("Refresh"))
                .then_some(node)
        })
        .expect("Refresh button node");
    assert!(
        refresh.is_disabled(),
        "Refresh must be disabled while loading"
    );
}

#[test]
fn browser_empty_and_loading_states_fit_light_dark_at_both_sizes() {
    let dir = TestDir::new("states-layout");
    for scheme_id in ["dark_laboratory", "white_paper"] {
        let ctx = egui::Context::default();
        let scheme = crate::app::scheme::scheme_by_id(scheme_id);
        crate::app::scheme::apply_visuals(&ctx, &scheme);
        let style = crate::app::scheme::math_style(&scheme, 1.0);
        let mut renderer = MathRenderer::new(&ctx);
        for size in [egui::vec2(1280.0, 800.0), egui::vec2(720.0, 440.0)] {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            let mut state = BrowserState::new(dir.path());
            let tabs: [(BrowserTab, &str, &str); 4] = [
                (
                    BrowserTab::Examples,
                    "No examples match",
                    "No examples match the current search and category filter.",
                ),
                (
                    BrowserTab::Formulas,
                    "No formulas match",
                    "No formulas match the current search and filters.",
                ),
                (
                    BrowserTab::Constants,
                    "No constants match",
                    "No constants match the current search and filters.",
                ),
                (
                    BrowserTab::Guide,
                    "No guide sections match",
                    "No guide sections match the current search and topic filter.",
                ),
            ];
            for (tab, needle, full_message) in tabs {
                state.open = true;
                state.tab = tab;
                match tab {
                    BrowserTab::Examples => {
                        state.example_query = "no-such-example-token".into();
                        state.refresh_example_cache();
                    }
                    BrowserTab::Formulas => {
                        state.formula_query = "no-such-formula-token".into();
                        state.refresh_formula_cache();
                    }
                    BrowserTab::Constants => {
                        state.set_constants_outcome(Ok(fixture_constants_catalog()));
                        state.constants_query = "no-such-constant-token".into();
                        state.refresh_constants_cache();
                    }
                    BrowserTab::Guide => {
                        state.guide_query = "no-such-guide-token".into();
                        state.refresh_guide_cache();
                    }
                }
                let _ =
                    render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
                let (texts, _, _) =
                    render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
                assert!(
                    texts_contain(&texts, needle),
                    "{scheme_id} {size:?} {tab:?}: missing {needle:?}; texts: {:?}",
                    texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
                );
                for target in [full_message, "Clear filters"] {
                    let rect = texts
                        .iter()
                        .find(|(text, _)| text == target)
                        .map(|(_, rect)| *rect)
                        .unwrap_or_else(|| {
                            panic!(
                                "{scheme_id} {size:?} {tab:?}: missing {target:?}; texts: {:?}",
                                texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
                            )
                        });
                    assert!(
                        rect.min.x >= screen.min.x - 1.0
                            && rect.max.x <= screen.max.x + 1.0
                            && rect.min.y >= screen.min.y - 1.0
                            && rect.max.y <= screen.max.y + 1.0,
                        "{scheme_id} {size:?} {tab:?}: {target:?} escaped window: {rect:?} vs {screen:?}"
                    );
                }
            }

            // Constants loading state renders progress text and keeps Refresh in-window.
            let mut loading_state = BrowserState::new(dir.path());
            loading_state.open_constants();
            let _ = render_constants_browser(
                &ctx,
                &mut loading_state,
                &mut renderer,
                &style,
                size,
                vec![],
            );
            let (texts, _, _) = render_constants_browser(
                &ctx,
                &mut loading_state,
                &mut renderer,
                &style,
                size,
                vec![],
            );
            assert!(texts_contain(&texts, "Loading physical constants"));
            for target in ["Loading physical constants…", "Refresh"] {
                let rect = texts
                    .iter()
                    .find(|(text, _)| text == target)
                    .map(|(_, rect)| *rect)
                    .unwrap_or_else(|| {
                        panic!(
                            "{scheme_id} {size:?} loading: missing {target:?}; texts: {:?}",
                            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
                        )
                    });
                assert!(
                    rect.min.x >= screen.min.x - 1.0
                        && rect.max.x <= screen.max.x + 1.0
                        && rect.min.y >= screen.min.y - 1.0
                        && rect.max.y <= screen.max.y + 1.0,
                    "{scheme_id} {size:?} loading: {target:?} escaped window: {rect:?} vs {screen:?}"
                );
            }
        }
    }
}

fn render_guide_browser(
    ctx: &egui::Context,
    state: &mut BrowserState,
    renderer: &mut MathRenderer,
    style: &crate::render::MathStyle,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> (Vec<(String, egui::Rect)>, BrowserAction) {
    let mut action = BrowserAction::default();
    let output = ctx.run_ui(constants_browser_input(size, events), |ui| {
        action = browser_window_ui(ui.ctx(), state, renderer, style);
    });
    let texts = rendered_texts(&output);
    output.drop_without_applying_deltas();
    (texts, action)
}

#[test]
fn guide_state_search_topic_selection_and_example_action_are_pure() {
    let dir = TestDir::new("guide-state");
    let mut state = BrowserState::new(dir.path());
    assert!(!state.open);
    state.open_guide();
    assert!(state.open);
    assert_eq!(state.tab, BrowserTab::Guide);

    let docs = crate::help::documents();
    let total_sections: usize = docs.iter().map(|doc| doc.sections.len()).sum();
    assert_eq!(state.guide_hits.len(), total_sections);
    assert!(total_sections > 10);
    let first_doc = &docs[0];
    let first_section = &first_doc.sections[0];
    assert_eq!(
        state
            .selected_guide_section
            .as_ref()
            .map(|selection| (selection.document_id, selection.section_id.as_str())),
        Some((first_doc.id, first_section.id.as_str()))
    );
    assert!(state.selected_guide().is_some());

    // Search narrows sections case-insensitively with all tokens required.
    state.guide_query = "IMPLICIT MULTIPLICATION".into();
    state.refresh_guide_cache();
    assert!(!state.guide_hits.is_empty());
    assert!(state
        .guide_hits
        .iter()
        .any(|hit| hit.document_id == "syntax-and-operators"));
    assert!(state.guide_hits.iter().all(|hit| {
        let doc = crate::help::document(hit.document_id).expect("document for hit");
        let section = doc.section(&hit.section_id).expect("section for hit");
        let haystack = format!(
            "{} {} {} {}",
            doc.id,
            doc.topic,
            section.title,
            section.plain_text()
        )
        .to_lowercase();
        ["implicit", "multiplication"]
            .iter()
            .all(|token| haystack.contains(token))
    }));

    // Topic filtering accepts topic id or display label.
    state.guide_query.clear();
    state.guide_topic = Some("complex-numbers".into());
    state.refresh_guide_cache();
    assert!(!state.guide_hits.is_empty());
    assert!(state
        .guide_hits
        .iter()
        .all(|hit| hit.document_id == "complex-numbers"));
    state.guide_topic = Some("Complex numbers".into());
    state.refresh_guide_cache();
    assert!(!state.guide_hits.is_empty());
    assert!(state
        .guide_hits
        .iter()
        .all(|hit| hit.document_id == "complex-numbers"));

    // No matching sections clears selection; clearing filters restores it.
    state.guide_query = "definitely-no-such-guide-term".into();
    state.guide_topic = None;
    state.refresh_guide_cache();
    assert!(state.guide_hits.is_empty());
    assert!(state.selected_guide_section.is_none());
    assert!(state.selected_guide().is_none());

    state.guide_query.clear();
    state.refresh_guide_cache();
    assert_eq!(state.guide_hits.len(), total_sections);
    assert!(state.selected_guide_section.is_some());

    // Valid selections are stored; missing document/section are rejected.
    let examples_section = crate::help::document("getting-started")
        .expect("getting started doc")
        .section("examples")
        .expect("examples section");
    assert!(state.select_guide_section("getting-started", "examples"));
    assert_eq!(
        state
            .selected_guide()
            .map(|(doc, section)| (doc.id, section.id.clone())),
        Some(("getting-started", examples_section.id.clone()))
    );
    assert!(!state.select_guide_section("getting-started", "missing-section"));
    assert!(!state.select_guide_section("missing-doc", "overview"));
    assert_eq!(
        state
            .selected_guide_section
            .as_ref()
            .map(|selection| (selection.document_id, selection.section_id.as_str())),
        Some(("getting-started", examples_section.id.as_str()))
    );

    // Clicking a guide example loads the input and closes without refresh/run.
    let example = &crate::help::document("getting-started")
        .expect("getting started doc")
        .examples[0];
    assert_eq!(
        load_guide_example_action(example),
        BrowserAction {
            load_input: Some(example.input.clone()),
            close: true,
            refresh_constants: false,
            formula_calculation: None,
        }
    );

    // Guide query/topic/selection survive closing and reopening the browser.
    state.guide_query = "integral".into();
    state.guide_topic = None;
    state.refresh_guide_cache();
    let selected_before = state.selected_guide_section.clone();
    state.open_examples();
    state.open_guide();
    assert_eq!(state.guide_query, "integral");
    assert_eq!(state.selected_guide_section, selected_before);
}

#[test]
fn guide_tab_egui_renders_filters_detail_and_loads_example_without_auto_run() {
    let dir = TestDir::new("guide-ui");
    let ctx = egui::Context::default();
    let scheme = crate::app::scheme::scheme_by_id("dark_laboratory");
    let style = crate::app::scheme::math_style(&scheme, 1.0);
    let mut renderer = MathRenderer::new(&ctx);
    let mut state = BrowserState::new(dir.path());
    state.open_guide();
    assert!(state.select_guide_section("getting-started", "examples"));
    let size = egui::vec2(1280.0, 800.0);

    // The window's first frames include an invisible sizing pass.
    let _ = render_guide_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (texts, action, _) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let _ = action;
    for label in ["Examples", "Formulas", "Constants", "Guide"] {
        assert!(
            texts.iter().any(|(text, _)| text == label),
            "guide browser tab label {label:?} missing: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        );
    }
    assert!(texts_contain(&texts, "All topics"));
    assert!(texts_contain(&texts, "Showing"));
    assert!(texts_contain(&texts, "Getting started with localcas"));
    assert!(texts_contain(
        &texts,
        "Evaluate a simple arithmetic expression"
    ));
    assert!(texts_contain(&texts, "2x + 3"));

    let load_pos = texts
        .iter()
        .find(|(text, _)| text == "Load")
        .map(|(_, rect)| rect.center())
        .unwrap_or_else(|| {
            panic!(
                "guide detail missing Load button; texts: {:?}",
                texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
            )
        });
    let mut combined = BrowserAction::default();
    for events in click_events(load_pos) {
        let (_, action, _) =
            render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, events);
        if combined.load_input.is_none() {
            combined.load_input = action.load_input;
        }
        combined.close |= action.close;
        combined.refresh_constants |= action.refresh_constants;
    }
    assert_eq!(combined.load_input.as_deref(), Some("2x + 3"));
    assert!(combined.close);
    assert!(!combined.refresh_constants);

    // Reopen and render the no-results empty state.
    state.open_guide();
    state.guide_query = "no-such-guide-token".into();
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (texts, action, _) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    assert!(texts_contain(&texts, "No guide sections match"));
    assert!(state.guide_hits.is_empty());
    assert!(action.load_input.is_none());

    // Topic filtering renders only that topic's section list/detail.
    state.guide_query.clear();
    state.guide_topic = Some("complex-numbers".into());
    state.refresh_guide_cache();
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (texts, _, _) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    assert!(texts_contain(&texts, "Complex numbers and phasors"));
    assert!(!texts_contain(&texts, "Getting started with localcas"));
}

#[test]
fn guide_detail_renders_markdown_subset_and_example_click_sets_load_action() {
    let markdown = "# Fixture Guide\n\nIntro.\n\n## Rich Section\n\nBody prose with `inline_code` and **bold_text**.\n\n- First bullet with `bullet_code`\n- Second bullet\n\n```text\nplain_fenced_code()\n```\n\n```localcas\n2 + 3\n```\n";
    let doc = crate::help::parse_markdown(
        "fixture",
        "Fixture topic",
        "docs/guide/fixture.md",
        markdown,
    );
    let section = doc.section("rich-section").expect("rich section");
    let ctx = egui::Context::default();
    let mut action = BrowserAction::default();
    let run = |action: &mut BrowserAction, events| {
        let output = ctx.run_ui(row_test_input(events), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("guide-fixture-detail")
                .show(ui, |ui| {
                    super::guide_ui::guide_section_detail_ui(ui, &doc, section, action);
                });
        });
        let texts = rendered_texts(&output);
        output.drop_without_applying_deltas();
        texts
    };
    let texts = run(&mut action, vec![]);
    for needle in [
        "Fixture Guide",
        "Rich Section",
        "Body prose",
        "inline_code",
        "bold_text",
        "First bullet",
        "bullet_code",
        "Second bullet",
        "plain_fenced_code()",
        "2 + 3",
        "Load",
    ] {
        assert!(
            texts_contain(&texts, needle),
            "guide detail missing {needle:?}; texts: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        );
    }

    let pos = texts
        .iter()
        .find(|(text, _)| text == "Load")
        .expect("Load button")
        .1
        .center();
    for events in click_events(pos) {
        let _ = run(&mut action, events);
    }
    assert_eq!(action.load_input.as_deref(), Some("2 + 3"));
    assert!(action.close);
    assert!(!action.refresh_constants);
}

#[test]
fn guide_detail_prose_remains_selectable() {
    let markdown = "# Fixture Guide\n\n## Rich Section\n\nBody prose with `inline_code` and **bold_text** for selection.\n\n```localcas\n2 + 3\n```\n";
    let doc = crate::help::parse_markdown(
        "fixture",
        "Fixture topic",
        "docs/guide/fixture.md",
        markdown,
    );
    let section = doc.section("rich-section").expect("rich section");
    let ctx = egui::Context::default();
    let mut action = BrowserAction::default();
    let mut run = |events| {
        let output = ctx.run_ui(row_test_input(events), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("guide-fixture-select")
                .show(ui, |ui| {
                    super::guide_ui::guide_section_detail_ui(ui, &doc, section, &mut action);
                });
        });
        let texts = rendered_texts(&output);
        output.drop_without_applying_deltas();
        texts
    };
    let texts = run(vec![]);
    let rect = texts
        .iter()
        .find(|(text, _)| text.contains("Body prose"))
        .unwrap_or_else(|| {
            panic!(
                "guide paragraph not rendered; texts: {:?}",
                texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
            )
        })
        .1;
    let pos = rect.center();
    run(vec![egui::Event::PointerMoved(pos)]);
    run(vec![egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    }]);
    assert!(
        label_selection_active(&ctx),
        "ordinary guide detail prose must remain selectable"
    );
}

#[test]
fn guide_tab_renders_narrow_and_scheme_changes_without_panicking() {
    let dir = TestDir::new("guide-schemes");
    for scheme_id in ["dark_laboratory", "white_paper"] {
        let ctx = egui::Context::default();
        let scheme = crate::app::scheme::scheme_by_id(scheme_id);
        crate::app::scheme::apply_visuals(&ctx, &scheme);
        let style = crate::app::scheme::math_style(&scheme, 1.0);
        let mut renderer = MathRenderer::new(&ctx);
        let mut state = BrowserState::new(dir.path());
        state.open_guide();
        state.select_guide_section("getting-started", "examples");
        for size in [egui::vec2(1280.0, 800.0), egui::vec2(720.0, 440.0)] {
            let _ = render_guide_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
            let (texts, _, _) =
                render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
            assert!(
                texts_contain(&texts, "Getting started with localcas"),
                "scheme {scheme_id} at {size:?} missing guide detail; texts: {:?}",
                texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
            );
            assert!(texts_contain(&texts, "Guide"));
        }
    }
}

#[test]
fn constants_tab_handles_narrow_long_text_scheme_changes_and_async_preview() {
    let dir = TestDir::new("constants-narrow");
    let ctx = egui::Context::default();
    let mut renderer = MathRenderer::new(&ctx);
    renderer.set_generation(1);
    let mut state = BrowserState::new(dir.path());
    let mut catalog = fixture_constants_catalog();
    let long_suffix = "very_long_constant_name_component_".repeat(12);
    catalog.entries.push(CatalogConstant {
        id: "scipy:very_long_test_constant".into(),
        source: ConstantSource::SciPy,
        category: ConstantCategory::Physical,
        name: long_suffix.clone(),
        title: "Very long constant title ".repeat(10),
        description: "Long description text that must wrap without panicking. ".repeat(8),
        insert: format!("#{long_suffix}"),
        latex: r"\mathrm{long}".into(),
        sage: format!("__localcas_physical_constant__('{long_suffix}')"),
        python: Some(format!(
            "scipy.constants.physical_constants['{long_suffix}']"
        )),
        value: "1.2345678901234567e+100".into(),
        units: Some("kg m^2 s^-3 A^-1 mol^-1 K^-1 cd sr ".repeat(6)),
        uncertainty: Some("1e-200".into()),
        relative_uncertainty: Some("1e-50".into()),
        codata: Some("CODATA 2022".into()),
        scipy_key: Some(long_suffix.clone()),
        aliases: vec!["very_long_alias_".repeat(10)],
        notes: Some("Long note text ".repeat(20)),
    });
    state.set_constants_outcome(Ok(catalog));
    state.open_constants();
    state.constants_source = Some(ConstantSource::SciPy);
    state.select_constant("scipy:very_long_test_constant");

    for scheme_id in ["dark_laboratory", "white_paper"] {
        let scheme = crate::app::scheme::scheme_by_id(scheme_id);
        let style = crate::app::scheme::math_style(&scheme, 1.0);
        for size in [egui::vec2(1280.0, 800.0), egui::vec2(720.0, 440.0)] {
            let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
            let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
        }
    }

    // Switching selection while a preview is in flight remains safe, and the
    // selected preview eventually renders through the shared async renderer.
    state.constants_source = None;
    state.constants_query.clear();
    state.select_constant("sage:golden_ratio");
    let scheme = crate::app::scheme::scheme_by_id("dark_laboratory");
    let style = crate::app::scheme::math_style(&scheme, 1.0);
    let size = egui::vec2(1280.0, 800.0);
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    state.select_constant("sage:pi");
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    loop {
        renderer.poll(&ctx);
        let (texts, _, _) =
            render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
        if !texts_contain(&texts, "Typesetting") {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "timed out waiting for the constants preview to finish"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(state.selected_constant_id.as_deref(), Some("sage:pi"));
    let preview_style = crate::render::MathStyle {
        font_size: 34,
        ..style.clone()
    };
    assert!(matches!(
        renderer.request(r"3.14159265358979323846\ldots", &preview_style),
        crate::render::MathTextureState::Ready(_)
    ));
    assert!(matches!(
        renderer.request(r"\pi", &preview_style),
        crate::render::MathTextureState::Pending
    ));
}

#[test]
fn maxima_constants_are_gated_empty_with_friendly_unavailable_note() {
    use crate::cas::BackendId;

    let dir = TestDir::new("maxima-constants");
    let mut state = BrowserState::new(dir.path());
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    assert_eq!(state.constants_status, ConstantsLoadState::Ready);
    assert_eq!(state.constants_catalog.sage_entries().count(), 12);
    assert!(state.constants_catalog.scipy_entries().next().is_some());

    state.set_active_backend(BackendId::Maxima);
    assert!(!state.constants_supported());
    state.reset_constants_for_backend_switch();
    assert!(state.constants_catalog.entries.is_empty());
    assert_eq!(state.constants_catalog.sage_entries().count(), 0);
    assert_eq!(state.constants_catalog.scipy_entries().count(), 0);
    match &state.constants_status {
        ConstantsLoadState::Unavailable(message) => {
            assert!(message.contains("Maxima"), "{message}");
            assert!(message.contains("SageMath"), "{message}");
            assert!(message.contains("Settings"), "{message}");
        }
        other => panic!("expected unavailable constants state, got {other:?}"),
    }

    // Even a stale/available catalog outcome cannot leak entries into Maxima.
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    assert!(state.constants_catalog.entries.is_empty());
    match &state.constants_status {
        ConstantsLoadState::Unavailable(message) => {
            assert!(message.contains("Maxima"), "{message}");
        }
        other => panic!("expected unavailable constants state, got {other:?}"),
    }

    // The worker's UnsupportedCapability response also carries no entries.
    let response = Response::Constants {
        id: 1,
        ok: true,
        available: false,
        codata: None,
        entries: vec![],
        error: Some(ErrorInfo {
            kind: "UnsupportedCapability".into(),
            message: crate::cas::maxima::constants_unavailable_message().into(),
        }),
    };
    let catalog = ConstantsCatalog::from_response(response).unwrap();
    state.set_constants_outcome(Ok(catalog));
    assert!(state.constants_catalog.entries.is_empty());
    assert_eq!(
        state.constants_status,
        ConstantsLoadState::Unavailable(
            crate::cas::maxima::constants_unavailable_message().to_string()
        )
    );

    state.set_constants_bridge_error("worker failed".into());
    assert!(state.constants_catalog.entries.is_empty());
    assert_eq!(
        state.constants_status,
        ConstantsLoadState::Error("worker failed".into())
    );

    // Switching back to Sage restores the static Sage catalog.
    state.set_active_backend(BackendId::Sage);
    assert!(state.constants_supported());
    state.reset_constants_for_backend_switch();
    assert_eq!(state.constants_catalog.sage_entries().count(), 12);
    assert_eq!(state.constants_status, ConstantsLoadState::Loading);
}

#[test]
fn maxima_constants_tab_shows_unavailable_note_without_rendering_stale_rows() {
    use crate::cas::BackendId;

    let dir = TestDir::new("maxima-constants-ui");
    let ctx = egui::Context::default();
    let mut renderer = MathRenderer::new(&ctx);
    let style = crate::app::scheme::math_style(&crate::app::scheme::default_scheme(), 1.0);
    let mut state = BrowserState::new(dir.path());
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    state.set_active_backend(BackendId::Maxima);
    state.reset_constants_for_backend_switch();
    state.open_constants();
    let size = egui::vec2(900.0, 1200.0);
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (texts, _action, _copied) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        all.contains(crate::cas::maxima::constants_unavailable_message()),
        "{all}"
    );
    assert!(!all.contains("golden_ratio"), "{all}");
    assert!(!all.contains("SciPy"), "{all}");
}

#[test]
fn qalculate_constants_use_built_in_catalog_without_stale_sage_or_scipy_rows() {
    use crate::cas::BackendId;

    let dir = TestDir::new("qalculate-constants");
    let mut state = BrowserState::new(dir.path());
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    state.set_active_backend(BackendId::Qalculate);
    assert!(state.constants_supported());
    state.reset_constants_for_backend_switch();
    assert_eq!(state.constants_status, ConstantsLoadState::Ready);
    assert_eq!(
        state.constants_catalog.qalculate_catalog_entries().count(),
        24
    );
    assert_eq!(state.constants_catalog.sage_entries().count(), 0);
    assert_eq!(state.constants_catalog.scipy_entries().count(), 0);
    assert_eq!(
        state.constants_catalog.error, None,
        "built-in Qalculate catalog is ready without error"
    );
    assert!(state
        .constants_catalog
        .get("qalculate:speed_of_light_in_vacuum")
        .is_some());
    assert!(state.constants_catalog.get("qalculate:pi").is_some());
    assert!(state.constants_catalog.get("sage:pi").is_none());
    assert!(state
        .constants_catalog
        .get("scipy:speed_of_light_in_vacuum")
        .is_none());

    // A stale/available worker response installs the Qalculate catalog as Ready.
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    assert_eq!(state.constants_status, ConstantsLoadState::Ready);
    assert_eq!(
        state.constants_catalog.qalculate_catalog_entries().count(),
        24
    );
    assert_eq!(state.constants_catalog.sage_entries().count(), 0);
    assert_eq!(state.constants_catalog.scipy_entries().count(), 0);

    // The worker StaticCatalog response also leaves Qalculate rows usable.
    let response = Response::Constants {
        id: 1,
        ok: true,
        available: false,
        codata: None,
        entries: vec![],
        error: Some(ErrorInfo {
            kind: "StaticCatalog".into(),
            message: crate::cas::qalculate::constants_message().into(),
        }),
    };
    let catalog = ConstantsCatalog::from_response(response).unwrap();
    state.set_constants_outcome(Ok(catalog));
    assert_eq!(state.constants_status, ConstantsLoadState::Ready);
    assert_eq!(
        state.constants_catalog.qalculate_catalog_entries().count(),
        24
    );
    assert_eq!(state.constants_catalog.sage_entries().count(), 0);

    // Bridge errors retain Qalculate entries with an error status.
    state.set_constants_bridge_error("worker failed".into());
    assert_eq!(
        state.constants_catalog.qalculate_catalog_entries().count(),
        24
    );
    assert_eq!(state.constants_catalog.sage_entries().count(), 0);
    assert_eq!(state.constants_catalog.scipy_entries().count(), 0);
    assert_eq!(
        state.constants_catalog.error.as_deref(),
        Some("worker failed")
    );
    assert_eq!(
        state.constants_status,
        ConstantsLoadState::Error("worker failed".into())
    );

    // Restart/switch resets to the built-in catalog ready.
    state.reset_constants_for_restart();
    assert_eq!(state.constants_status, ConstantsLoadState::Ready);
    assert_eq!(state.constants_catalog.error, None);
    assert_eq!(
        state.constants_catalog.qalculate_catalog_entries().count(),
        24
    );

    // Switching back to Sage/SymPy restores the existing Sage fallback.
    state.set_active_backend(BackendId::Sage);
    state.reset_constants_for_backend_switch();
    assert_eq!(state.constants_catalog.sage_entries().count(), 12);
    assert_eq!(
        state.constants_catalog.qalculate_catalog_entries().count(),
        0
    );
    assert_eq!(state.constants_status, ConstantsLoadState::Loading);
    state.set_active_backend(BackendId::Qalculate);
    state.reset_constants_for_backend_switch();
    assert_eq!(state.constants_catalog.sage_entries().count(), 0);
    assert_eq!(
        state.constants_catalog.qalculate_catalog_entries().count(),
        24
    );
}

#[test]
fn qalculate_backend_switch_clears_stale_constants_source_filter() {
    use crate::cas::BackendId;

    for source in [ConstantSource::Sage, ConstantSource::SciPy] {
        let dir = TestDir::new("qalculate-stale-source");
        let ctx = egui::Context::default();
        let mut renderer = MathRenderer::new(&ctx);
        let style = crate::app::scheme::math_style(&crate::app::scheme::default_scheme(), 1.0);
        let mut state = BrowserState::new(dir.path());
        state.set_constants_outcome(Ok(fixture_constants_catalog()));
        state.constants_source = Some(source.clone());
        assert!(state
            .constants_catalog
            .qalculate_catalog_entries()
            .next()
            .is_none());

        state.set_active_backend(BackendId::Qalculate);
        state.reset_constants_for_backend_switch();
        assert_eq!(state.constants_source, None, "{source:?}");
        state.open_constants();
        let size = egui::vec2(900.0, 1200.0);
        let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
        let (texts, _, _) =
            render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
        let all = texts
            .iter()
            .map(|(text, _)| text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(all.contains("Speed of light in vacuum"), "{all}");
        assert!(all.contains("#c"), "{all}");
        assert!(!all.contains("No constants match"), "{all}");
        assert!(!all.contains("euler_gamma"), "{all}");
        assert!(!all.contains("Sage ·"), "{all}");
        assert!(!all.contains("SciPy ·"), "{all}");
        assert!(state
            .constants_entries
            .iter()
            .any(|id| id == "qalculate:speed_of_light_in_vacuum"));
    }
}

#[test]
fn qalculate_constants_tab_renders_built_in_catalog_without_sage_rows() {
    use crate::cas::BackendId;

    let dir = TestDir::new("qalculate-constants-ui");
    let ctx = egui::Context::default();
    let mut renderer = MathRenderer::new(&ctx);
    let style = crate::app::scheme::math_style(&crate::app::scheme::default_scheme(), 1.0);
    let mut state = BrowserState::new(dir.path());
    state.set_active_backend(BackendId::Qalculate);
    state.reset_constants_for_backend_switch();
    state.open_constants();
    let size = egui::vec2(900.0, 1200.0);
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (texts, _action, _copied) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(all.contains("#c"), "{all}");
    assert!(all.contains("Speed of light in vacuum"), "{all}");
    assert!(all.contains("Qalculate!"), "{all}");
    assert!(!all.contains("euler_gamma"), "{all}");
    assert!(!all.contains("Sage ·"), "{all}");
    assert!(
        !all.contains("Physical constants loaded from runtime SciPy"),
        "{all}"
    );
}

#[test]
fn qalculate_constant_detail_is_source_aware_and_copies_insertion() {
    use crate::cas::BackendId;

    let dir = TestDir::new("qalculate-constant-detail");
    let ctx = egui::Context::default();
    let mut renderer = MathRenderer::new(&ctx);
    let style = crate::app::scheme::math_style(&crate::app::scheme::default_scheme(), 1.0);
    let mut state = BrowserState::new(dir.path());
    state.set_active_backend(BackendId::Qalculate);
    state.reset_constants_for_backend_switch();
    state.open_constants();
    let size = egui::vec2(1280.0, 800.0);
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let _ = click_constants_browser_label(
        &ctx,
        &mut state,
        &mut renderer,
        &style,
        size,
        "Speed of light in vacuum",
    );
    assert_eq!(
        state.selected_constant_id.as_deref(),
        Some("qalculate:speed_of_light_in_vacuum")
    );

    let mut detail_action = BrowserAction::default();
    let output = ctx.run_ui(
        constants_browser_input(egui::vec2(900.0, 1600.0), vec![]),
        |ui| {
            egui::ScrollArea::vertical()
                .id_salt("qalculate-constant-detail-tall")
                .show(ui, |ui| {
                    constant_detail_ui(ui, &mut state, &mut renderer, &style, &mut detail_action);
                });
        },
    );
    let detail_texts = rendered_texts(&output);
    output.drop_without_applying_deltas();
    for needle in [
        "Qalculate! token",
        "#c",
        "Catalog value",
        "299792458",
        "Units",
        "m/s",
        "Catalog provenance",
        "Qalculate! built-in catalog",
        "Aliases",
        "Copy insertion",
        "Copy value",
        "Copy units",
        "Copy LaTeX",
        "Insert into input",
        "LaTeX",
        "Notes",
    ] {
        assert!(
            texts_contain(&detail_texts, needle),
            "Qalculate! constant detail missing {needle:?}; texts: {:?}",
            detail_texts.iter().map(|(t, _)| t).collect::<Vec<_>>()
        );
    }
    for absent in [
        "Copy name",
        "Copy Sage",
        "Copy Python",
        "Sage equivalent",
        "SciPy key",
        "Python equivalent",
        "CODATA provenance",
        "Uncertainty",
        "Relative precision/uncertainty",
    ] {
        assert!(
            !texts_contain(&detail_texts, absent),
            "Qalculate! constant detail leaked {absent:?}; texts: {:?}",
            detail_texts.iter().map(|(t, _)| t).collect::<Vec<_>>()
        );
    }

    let (_, _, copied) = click_constants_browser_label(
        &ctx,
        &mut state,
        &mut renderer,
        &style,
        size,
        "Copy insertion",
    );
    assert!(
        copied.iter().any(|text| text == "#c"),
        "Copy insertion should copy #c: {copied:?}"
    );
    assert_eq!(
        state.constants_message.as_deref(),
        Some("Copied insertion.")
    );
}

#[test]
fn pari_gp_constants_are_gated_empty_with_friendly_unavailable_note() {
    use crate::cas::BackendId;

    let dir = TestDir::new("pari-gp-constants");
    let mut state = BrowserState::new(dir.path());
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    assert_eq!(state.constants_status, ConstantsLoadState::Ready);
    state.set_active_backend(BackendId::PariGp);
    assert!(!state.constants_supported());
    state.reset_constants_for_backend_switch();
    assert!(state.constants_catalog.entries.is_empty());
    assert_eq!(state.constants_catalog.sage_entries().count(), 0);
    assert_eq!(state.constants_catalog.scipy_entries().count(), 0);
    assert_eq!(
        state.constants_catalog.qalculate_catalog_entries().count(),
        0
    );
    let expected = crate::cas::pari_gp::constants_unavailable_message();
    match &state.constants_status {
        ConstantsLoadState::Unavailable(message) => {
            assert_eq!(message, expected);
            assert!(message.contains("PARI/GP"), "{message}");
            assert!(message.contains("SageMath"), "{message}");
            assert!(message.contains("Settings"), "{message}");
        }
        other => panic!("expected unavailable constants state, got {other:?}"),
    }

    // Stale available catalogs, unavailable worker responses, and bridge
    // errors never inject Sage/SciPy/qalc rows into PARI/GP.
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    assert!(state.constants_catalog.entries.is_empty());
    assert_eq!(
        state.constants_status,
        ConstantsLoadState::Unavailable(expected.to_string())
    );
    let response = Response::Constants {
        id: 1,
        ok: true,
        available: false,
        codata: None,
        entries: vec![],
        error: Some(ErrorInfo {
            kind: "UnsupportedCapability".into(),
            message: expected.into(),
        }),
    };
    let catalog = ConstantsCatalog::from_response(response).unwrap();
    state.set_constants_outcome(Ok(catalog));
    assert!(state.constants_catalog.entries.is_empty());
    assert_eq!(
        state.constants_status,
        ConstantsLoadState::Unavailable(expected.to_string())
    );

    state.set_constants_bridge_error("worker failed".into());
    assert!(state.constants_catalog.entries.is_empty());
    assert_eq!(
        state.constants_status,
        ConstantsLoadState::Error("worker failed".into())
    );
}

#[test]
fn pari_gp_constants_tab_shows_unavailable_note_without_rendering_stale_rows() {
    use crate::cas::BackendId;

    let dir = TestDir::new("pari-gp-constants-ui");
    let ctx = egui::Context::default();
    let mut renderer = MathRenderer::new(&ctx);
    let style = crate::app::scheme::math_style(&crate::app::scheme::default_scheme(), 1.0);
    let mut state = BrowserState::new(dir.path());
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    state.set_active_backend(BackendId::PariGp);
    state.reset_constants_for_backend_switch();
    state.open_constants();
    let size = egui::vec2(900.0, 1200.0);
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (texts, _action, _copied) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        all.contains(crate::cas::pari_gp::constants_unavailable_message()),
        "{all}"
    );
    assert!(!all.contains("golden_ratio"), "{all}");
    assert!(!all.contains("SciPy"), "{all}");
    assert!(!all.contains("Qalculate! built-in"), "{all}");
}

#[test]
fn octave_manifest_constants_are_gated_empty_with_friendly_unavailable_note() {
    use crate::cas::{BackendId, BackendRegistry};

    let dir = TestDir::new("octave-constants");
    let registry = BackendRegistry::builtins().expect("builtin registry");
    let octave = BackendId::custom("octave").expect("octave id");
    let manifest = registry.get(octave).expect("octave builtin manifest");
    let mut state = BrowserState::new(dir.path());
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    assert_eq!(state.constants_status, ConstantsLoadState::Ready);

    state.set_active_manifest(manifest);
    assert!(!state.constants_supported());
    assert!(state.constants_catalog.entries.is_empty());
    assert_eq!(state.constants_catalog.sage_entries().count(), 0);
    assert_eq!(state.constants_catalog.scipy_entries().count(), 0);
    assert_eq!(
        state.constants_catalog.qalculate_catalog_entries().count(),
        0
    );
    assert_eq!(
        state.constants_catalog.manifest_catalog_entries().count(),
        0
    );
    let expected =
        "Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants.";
    assert_eq!(
        state.constants_status,
        ConstantsLoadState::Unavailable(expected.to_string())
    );

    // Stale available catalogs and bridge errors never inject Sage/SciPy rows.
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    assert!(state.constants_catalog.entries.is_empty());
    assert_eq!(
        state.constants_status,
        ConstantsLoadState::Unavailable(expected.to_string())
    );
    state.set_constants_bridge_error("worker failed".into());
    assert!(state.constants_catalog.entries.is_empty());
    assert_eq!(
        state.constants_status,
        ConstantsLoadState::Error("worker failed".into())
    );
    state.reset_constants_for_backend_switch();
    assert_eq!(
        state.constants_status,
        ConstantsLoadState::Unavailable(expected.to_string())
    );
}

#[test]
fn octave_manifest_constants_tab_shows_unavailable_note_without_stale_rows() {
    use crate::cas::{BackendId, BackendRegistry};

    let dir = TestDir::new("octave-constants-ui");
    let ctx = egui::Context::default();
    let mut renderer = MathRenderer::new(&ctx);
    let style = crate::app::scheme::math_style(&crate::app::scheme::default_scheme(), 1.0);
    let registry = BackendRegistry::builtins().expect("builtin registry");
    let octave = BackendId::custom("octave").expect("octave id");
    let manifest = registry.get(octave).expect("octave builtin manifest");
    let mut state = BrowserState::new(dir.path());
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    state.set_active_manifest(manifest);
    state.open_constants();
    let size = egui::vec2(900.0, 1200.0);
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (texts, _action, _copied) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        all.contains(
            "Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants."
        ),
        "{all}"
    );
    assert!(!all.contains("golden_ratio"), "{all}");
    assert!(!all.contains("SciPy"), "{all}");
    assert!(!all.contains("Qalculate! built-in"), "{all}");
}

#[test]
fn julia_manifest_constants_are_gated_empty_with_friendly_unavailable_note() {
    use crate::cas::{BackendId, BackendRegistry};

    let dir = TestDir::new("julia-constants");
    let registry = BackendRegistry::builtins().expect("builtin registry");
    let julia = BackendId::custom("julia").expect("julia id");
    let manifest = registry.get(julia).expect("julia builtin manifest");
    let mut state = BrowserState::new(dir.path());
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    assert_eq!(state.constants_status, ConstantsLoadState::Ready);

    state.set_active_manifest(manifest);
    assert!(!state.constants_supported());
    assert!(state.constants_catalog.entries.is_empty());
    assert_eq!(state.constants_catalog.sage_entries().count(), 0);
    assert_eq!(state.constants_catalog.scipy_entries().count(), 0);
    assert_eq!(
        state.constants_catalog.qalculate_catalog_entries().count(),
        0
    );
    assert_eq!(
        state.constants_catalog.manifest_catalog_entries().count(),
        0
    );
    let expected =
        "Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants.";
    assert_eq!(
        state.constants_status,
        ConstantsLoadState::Unavailable(expected.to_string())
    );

    // Stale available catalogs and bridge errors never inject Sage/SciPy rows.
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    assert!(state.constants_catalog.entries.is_empty());
    assert_eq!(
        state.constants_status,
        ConstantsLoadState::Unavailable(expected.to_string())
    );
    state.set_constants_bridge_error("worker failed".into());
    assert!(state.constants_catalog.entries.is_empty());
    assert_eq!(
        state.constants_status,
        ConstantsLoadState::Error("worker failed".into())
    );
    state.reset_constants_for_backend_switch();
    assert_eq!(
        state.constants_status,
        ConstantsLoadState::Unavailable(expected.to_string())
    );
}

#[test]
fn julia_manifest_constants_tab_shows_unavailable_note_without_stale_rows() {
    use crate::cas::{BackendId, BackendRegistry};

    let dir = TestDir::new("julia-constants-ui");
    let ctx = egui::Context::default();
    let mut renderer = MathRenderer::new(&ctx);
    let style = crate::app::scheme::math_style(&crate::app::scheme::default_scheme(), 1.0);
    let registry = BackendRegistry::builtins().expect("builtin registry");
    let julia = BackendId::custom("julia").expect("julia id");
    let manifest = registry.get(julia).expect("julia builtin manifest");
    let mut state = BrowserState::new(dir.path());
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    state.set_active_manifest(manifest);
    state.open_constants();
    let size = egui::vec2(900.0, 1200.0);
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (texts, _action, _copied) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        all.contains(
            "Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants."
        ),
        "{all}"
    );
    assert!(!all.contains("golden_ratio"), "{all}");
    assert!(!all.contains("SciPy"), "{all}");
    assert!(!all.contains("Qalculate! built-in"), "{all}");
}

fn inline_manifest_toml(id: &str, display: &str, catalog_kind: &str) -> String {
    let catalog = if catalog_kind == "inline" {
        r##"[catalog]
kind = "inline"

[[catalog.constants]]
slug = "c"
token = "#c"
title = "Toy speed of light"
description = "Toy physical constant from the manifest."
value = "299792458"
units = "m s^-1"
physical = true
aliases = ["speed_of_light", "light"]
latex = "c"
provenance = "Toy manifest constants"

[[catalog.constants]]
slug = "golden_ratio"
token = "golden_ratio"
title = "Toy golden ratio"
description = "Toy mathematical constant from the manifest."
value = "1.618033988749895"
aliases = ["phi_toy"]
"##
    } else {
        ""
    };
    format!(
        r#"schema_version = 2

[backend]
id = "{id}"
display_name = "{display}"
code_label = "Toy"
error_label = "Toy error"
raw_code_label = "raw toy"
thread_prefix = "toy"
override_key = "toy_path"
override_env = ""

[discovery]
mode = "direct"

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
raw_code = false
session_assignments = true
replay = false
advanced_helpers = false

{catalog}

[syntax]
raw_prefix = "toy:"
assignment_template = "{{name}} := {{value}}"
constant_template = "const('{{name}}')"
call_template = "{{name}}({{args}})"
equation_operator = "=="
add_operator = "+"
subtract_operator = "-"
multiply_operator = "*"
divide_operator = "/"
power_operator = "^"
cross_template = "cross({{lhs}}, {{rhs}})"
factorial_template = "fact({{expr}})"
physical_constant_template = "const('{{name}}')"

[syntax.constants]

[syntax.functions]
"#
    )
}

#[test]
fn manifest_inline_catalog_clears_stale_rows_and_handles_restart_errors() {
    use crate::cas::load_manifest;

    let dir = TestDir::new("manifest-inline-catalog");
    let manifest = load_manifest(&inline_manifest_toml("toy_cas", "Toy CAS", "inline"))
        .expect("inline manifest");
    let mut state = BrowserState::new(dir.path());
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    assert_eq!(state.constants_catalog.sage_entries().count(), 12);
    assert_eq!(state.constants_catalog.scipy_entries().count(), 3);

    state.set_active_manifest(&manifest);
    assert!(state.constants_supported());
    assert_eq!(state.constants_status, ConstantsLoadState::Ready);
    assert_eq!(state.constants_catalog.sage_entries().count(), 0);
    assert_eq!(state.constants_catalog.scipy_entries().count(), 0);
    assert_eq!(
        state.constants_catalog.manifest_catalog_entries().count(),
        2
    );
    let c = state.constants_catalog.get("manifest:toy_cas:c").unwrap();
    assert_eq!(c.source, ConstantSource::Manifest("Toy CAS".into()));
    assert_eq!(c.insert, "#c");
    assert_eq!(c.value, "299792458");
    assert!(state
        .constants_catalog
        .get("manifest:toy_cas:golden_ratio")
        .is_some());

    // Worker/stale catalog outcomes cannot leak Sage/SciPy rows into inline.
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    assert_eq!(
        state.constants_catalog.manifest_catalog_entries().count(),
        2
    );
    assert_eq!(state.constants_catalog.sage_entries().count(), 0);
    assert_eq!(state.constants_status, ConstantsLoadState::Ready);

    // Errors keep current manifest rows and never inject stale backend rows.
    state.set_constants_outcome(Err("transport failed".into()));
    assert_eq!(
        state.constants_catalog.manifest_catalog_entries().count(),
        2
    );
    assert_eq!(state.constants_catalog.sage_entries().count(), 0);
    assert_eq!(
        state.constants_status,
        ConstantsLoadState::Error("transport failed".into())
    );
    state.set_constants_bridge_error("worker failed".into());
    assert_eq!(
        state.constants_catalog.manifest_catalog_entries().count(),
        2
    );
    assert_eq!(
        state.constants_status,
        ConstantsLoadState::Error("worker failed".into())
    );

    // Restart/reload resets to the clean manifest catalog.
    state.reset_constants_for_restart();
    assert_eq!(state.constants_status, ConstantsLoadState::Ready);
    assert_eq!(
        state.constants_catalog.manifest_catalog_entries().count(),
        2
    );
    assert_eq!(
        state.selected_constant_id, None,
        "stale selection is cleared when rows are replaced"
    );
    state.constants_source = Some(ConstantSource::Manifest("Toy CAS".into()));
    state.reset_constants_for_restart();
    assert_eq!(
        state.constants_source,
        Some(ConstantSource::Manifest("Toy CAS".into()))
    );

    // Switching to a none-catalog manifest leaves no stale manifest rows.
    let none_manifest = load_manifest(&inline_manifest_toml("toy_none", "Toy None", "none"))
        .expect("none manifest");
    state.set_active_manifest(&none_manifest);
    assert!(!state.constants_supported());
    assert!(state.constants_catalog.entries.is_empty());
    assert_eq!(state.constants_source, None);
    match &state.constants_status {
        ConstantsLoadState::Unavailable(message) => {
            assert!(message.contains("Toy None"), "{message}");
            assert!(message.contains("SageMath"), "{message}");
            assert!(message.contains("Settings"), "{message}");
        }
        other => panic!("expected unavailable state, got {other:?}"),
    }
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    assert!(state.constants_catalog.entries.is_empty());
    assert_eq!(
        state.browser_constants_entries_len_for_test(),
        0,
        "no stale cached rows"
    );
}

trait BrowserConstantsTestExt {
    fn browser_constants_entries_len_for_test(&self) -> usize;
}

impl BrowserConstantsTestExt for BrowserState {
    fn browser_constants_entries_len_for_test(&self) -> usize {
        self.constants_entries.len()
    }
}

#[test]
fn set_active_backend_resets_constants_even_for_builtin_manifests() {
    use crate::cas::BackendId;

    let dir = TestDir::new("builtin-reset-on-switch");
    let mut state = BrowserState::new(dir.path());
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    assert_eq!(state.constants_catalog.scipy_entries().count(), 3);

    // Direct setter (without a separate reset call) must clear stale rows.
    state.set_active_backend(BackendId::Qalculate);
    assert_eq!(state.constants_status, ConstantsLoadState::Ready);
    assert_eq!(
        state.constants_catalog.qalculate_catalog_entries().count(),
        24
    );
    assert_eq!(state.constants_catalog.sage_entries().count(), 0);
    assert_eq!(state.constants_catalog.scipy_entries().count(), 0);

    state.set_active_backend(BackendId::Maxima);
    assert!(state.constants_catalog.entries.is_empty());
    assert!(matches!(
        state.constants_status,
        ConstantsLoadState::Unavailable(_)
    ));
}

#[test]
fn manifest_worker_without_physical_capability_uses_manifest_display_name() {
    use crate::cas::load_manifest;

    let dir = TestDir::new("manifest-worker-no-physical");
    let mut source = inline_manifest_toml("toy_caps", "Toy Caps", "inline");
    source = source.replace(
        "[catalog]\nkind = \"inline\"",
        "[catalog]\nkind = \"worker\"",
    );
    source = source.replace("physical_constants = true", "physical_constants = false");
    let constants_start = source.find("[[catalog.constants]]").unwrap();
    let syntax_start = source.find("[syntax]").unwrap();
    source.replace_range(constants_start..syntax_start, "");
    let manifest = load_manifest(&source).expect("worker manifest");
    let mut state = BrowserState::new(dir.path());
    state.set_active_manifest(&manifest);
    assert!(!state.constants_supported());
    let message = state.constants_unavailable_message();
    assert!(message.contains("Toy Caps"), "{message}");
    assert!(!message.contains("toy_caps"), "{message}");
}

#[test]
fn manifest_without_catalog_is_capability_gated_even_when_physical_true() {
    use crate::cas::load_manifest;

    let dir = TestDir::new("manifest-no-catalog");
    let manifest = load_manifest(&inline_manifest_toml(
        "toy_no_catalog",
        "Toy No Catalog",
        "none",
    ))
    .expect("manifest");
    let mut state = BrowserState::new(dir.path());
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    state.set_active_manifest(&manifest);
    assert!(!state.constants_supported());
    assert!(state.constants_catalog.entries.is_empty());
    let message = state.constants_unavailable_message();
    assert!(message.contains("Toy No Catalog"), "{message}");
    assert!(message.contains("Settings"), "{message}");
}

#[test]
fn manifest_inline_catalog_ui_renders_only_manifest_entries() {
    use crate::cas::load_manifest;

    let dir = TestDir::new("manifest-inline-ui");
    let manifest =
        load_manifest(&inline_manifest_toml("toy_cas", "Toy CAS", "inline")).expect("manifest");
    let ctx = egui::Context::default();
    let mut renderer = MathRenderer::new(&ctx);
    let style = crate::app::scheme::math_style(&crate::app::scheme::default_scheme(), 1.0);
    let mut state = BrowserState::new(dir.path());
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    state.set_active_manifest(&manifest);
    state.open_constants();
    let size = egui::vec2(1000.0, 1200.0);
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (texts, _action, _copied) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(all.contains("manifest-defined constants catalog"), "{all}");
    assert!(all.contains("Toy speed of light"), "{all}");
    assert!(all.contains("#c"), "{all}");
    assert!(all.contains("Toy CAS"), "{all}");
    assert!(!all.contains("Sage ·"), "{all}");
    assert!(!all.contains("SciPy ·"), "{all}");
    assert!(
        !all.contains("golden_ratio") || all.contains("Toy golden ratio"),
        "{all}"
    );

    assert!(state.select_constant("manifest:toy_cas:c"));
    let _ = render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (texts, _action, _copied) =
        render_constants_browser(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    for needle in [
        "Toy speed of light",
        "Copy insertion",
        "Manifest provenance",
        "Toy manifest constants",
        "299792458",
        "Insert into input",
    ] {
        assert!(all.contains(needle), "missing {needle:?} in {all}");
    }
    assert!(!all.contains("Copy Sage"), "{all}");
    assert!(!all.contains("SciPy key"), "{all}");
    assert!(!all.contains("Qalculate!"), "{all}");
}

#[test]
fn manifest_external_catalog_loads_rows_and_handles_restart_errors() {
    use crate::cas::load_manifest_file;

    let dir = TestDir::new("manifest-external-catalog");
    let source = inline_manifest_toml("toy_external", "Toy External", "inline");
    let catalog_start = source.find("[catalog]").expect("catalog table");
    let syntax_start = source.find("\n[syntax]\n").expect("syntax table");
    let external_source = format!(
        "{}[catalog]\nkind = \"external\"\npath = \"constants.toml\"\n{}",
        &source[..catalog_start],
        &source[syntax_start..]
    );
    let manifest_path = dir.path().join("toy_external.toml");
    fs::write(&manifest_path, external_source).expect("write external manifest");
    fs::write(
        dir.path().join("constants.toml"),
        r##"[[constants]]
slug = "c"
token = "#c"
title = "Toy speed of light"
description = "Toy physical constant from external TOML."
value = "299792458"
units = "m s^-1"
physical = true
category = "physical"
aliases = ["speed_of_light"]
provenance = "Toy external file"

[[constants]]
slug = "golden_ratio"
token = "golden_ratio"
title = "Toy golden ratio"
description = "Toy mathematical constant from external TOML."
value = "1.618"
physical = false
category = "mathematical"
aliases = ["phi_toy"]
"##,
    )
    .expect("write external catalog");
    let manifest = load_manifest_file(&manifest_path).expect("external manifest loads");

    let mut state = BrowserState::new(dir.path());
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    state.set_active_manifest(&manifest);
    assert!(state.constants_supported());
    assert_eq!(state.constants_status, ConstantsLoadState::Ready);
    assert_eq!(state.constants_catalog.sage_entries().count(), 0);
    assert_eq!(state.constants_catalog.scipy_entries().count(), 0);
    assert_eq!(
        state.constants_catalog.manifest_catalog_entries().count(),
        2
    );
    let c = state
        .constants_catalog
        .get("manifest:toy_external:c")
        .expect("external c row");
    assert_eq!(c.source, ConstantSource::Manifest("Toy External".into()));
    assert_eq!(c.insert, "#c");
    assert_eq!(c.value, "299792458");
    assert_eq!(c.codata.as_deref(), Some("Toy external file"));
    let rows = crate::assist::constant_picker_rows(&state.constants_catalog, "speed_of_light");
    assert!(rows.iter().any(|row| row.insert_text == "#speed_of_light"));
    let fixes = crate::assist::quick_fixes_for_error_with_prefix(
        "#sped_of_light",
        &state.constants_catalog,
        &[],
        "toy:",
    );
    assert!(fixes.iter().any(|fix| fix.new_input == "#c"));

    // Worker/stale outcomes do not leak rows; errors preserve external rows.
    state.set_constants_outcome(Ok(fixture_constants_catalog()));
    assert_eq!(
        state.constants_catalog.manifest_catalog_entries().count(),
        2
    );
    assert_eq!(state.constants_catalog.sage_entries().count(), 0);
    state.set_constants_outcome(Err("transport failed".into()));
    assert_eq!(
        state.constants_catalog.manifest_catalog_entries().count(),
        2
    );
    assert_eq!(
        state.constants_status,
        ConstantsLoadState::Error("transport failed".into())
    );
    state.reset_constants_for_restart();
    assert_eq!(state.constants_status, ConstantsLoadState::Ready);
    assert_eq!(
        state.constants_catalog.manifest_catalog_entries().count(),
        2
    );
}

#[derive(Debug, Clone)]
struct RenderedText {
    text: String,
    rect: egui::Rect,
    color: egui::Color32,
}

#[derive(Debug, Clone, Copy)]
struct RectFill {
    rect: egui::Rect,
    fill: egui::Color32,
}

#[derive(Debug, Clone, Copy)]
struct RectStroke {
    rect: egui::Rect,
    color: egui::Color32,
    width: f32,
}

fn collect_rendered_texts(shape: &egui::Shape, out: &mut Vec<RenderedText>) {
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
            out.push(RenderedText {
                text: text.galley.text().to_string(),
                rect: text.visual_bounding_rect(),
                color,
            });
        }
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_rendered_texts(shape, out);
            }
        }
        _ => {}
    }
}

fn rendered_rich_texts(output: &egui::FullOutput) -> Vec<RenderedText> {
    let mut out = Vec::new();
    for clipped in &output.shapes {
        collect_rendered_texts(&clipped.shape, &mut out);
    }
    out
}

fn collect_rect_fills(shape: &egui::Shape, out: &mut Vec<RectFill>) {
    match shape {
        egui::Shape::Rect(rect) => out.push(RectFill {
            rect: rect.rect,
            fill: rect.fill,
        }),
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_rect_fills(shape, out);
            }
        }
        _ => {}
    }
}

fn rendered_rect_fills(output: &egui::FullOutput) -> Vec<RectFill> {
    let mut out = Vec::new();
    for clipped in &output.shapes {
        collect_rect_fills(&clipped.shape, &mut out);
    }
    out
}

fn collect_rect_strokes(shape: &egui::Shape, out: &mut Vec<RectStroke>) {
    match shape {
        egui::Shape::Rect(rect) => {
            if rect.stroke.width > 0.0 && rect.stroke.color.a() > 0 {
                out.push(RectStroke {
                    rect: rect.rect,
                    color: rect.stroke.color,
                    width: rect.stroke.width,
                });
            }
        }
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_rect_strokes(shape, out);
            }
        }
        _ => {}
    }
}

fn rendered_rect_strokes(output: &egui::FullOutput) -> Vec<RectStroke> {
    let mut out = Vec::new();
    for clipped in &output.shapes {
        collect_rect_strokes(&clipped.shape, &mut out);
    }
    out
}

fn channel_luminance(channel: u8) -> f32 {
    let value = f32::from(channel) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn contrast_ratio(a: egui::Color32, b: egui::Color32) -> f32 {
    let luminance = |color: egui::Color32| {
        0.2126 * channel_luminance(color.r())
            + 0.7152 * channel_luminance(color.g())
            + 0.0722 * channel_luminance(color.b())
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

fn fill_at_point(fills: &[RectFill], point: egui::Pos2) -> Option<egui::Color32> {
    fills
        .iter()
        .filter(|fill| fill.rect.contains(point) && fill.fill != egui::Color32::TRANSPARENT)
        .min_by(|a, b| a.rect.area().total_cmp(&b.rect.area()))
        .map(|fill| fill.fill)
}

fn find_rendered_text<'a>(texts: &'a [RenderedText], needle: &str) -> &'a RenderedText {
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

fn scheme_render_context(
    scheme: &crate::app::scheme::ColorScheme,
) -> (egui::Context, egui::Visuals) {
    let ctx = egui::Context::default();
    crate::app::scheme::apply_visuals(&ctx, scheme);
    let visuals = ctx.global_style().visuals.clone();
    (ctx, visuals)
}

fn run_rich_row_frame(
    ctx: &egui::Context,
    events: Vec<egui::Event>,
    render: impl FnMut(&mut egui::Ui) -> bool,
) -> (bool, Vec<RenderedText>, Vec<RectFill>) {
    let (clicked, texts, fills, _) = run_rich_row_frame_with_strokes(ctx, events, false, render);
    (clicked, texts, fills)
}

fn run_rich_row_frame_with_strokes(
    ctx: &egui::Context,
    events: Vec<egui::Event>,
    request_focus: bool,
    mut render: impl FnMut(&mut egui::Ui) -> bool,
) -> (bool, Vec<RenderedText>, Vec<RectFill>, Vec<RectStroke>) {
    let mut clicked = false;
    let output = ctx.run_ui(row_test_input(events), |ui| {
        ui.set_width(700.0);
        if request_focus {
            let row_id = ui.next_auto_id();
            ui.ctx().memory_mut(|memory| memory.request_focus(row_id));
        }
        clicked |= render(ui);
    });
    let texts = rendered_rich_texts(&output);
    let fills = rendered_rect_fills(&output);
    let strokes = rendered_rect_strokes(&output);
    output.drop_without_applying_deltas();
    (clicked, texts, fills, strokes)
}

fn focus_row_stroke(strokes: &[RectStroke], row_height: f32) -> Option<RectStroke> {
    strokes.iter().copied().find(|stroke| {
        (stroke.rect.height() - row_height).abs() < 0.5
            && stroke.rect.width() > 100.0
            && (stroke.width - crate::app::scheme::ROW_FOCUS_STROKE_WIDTH).abs() < 0.01
    })
}

fn keyboard_key_event(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowTextKind {
    Strong,
    Normal,
    Weak,
}

fn expected_unselected_color(
    kind: RowTextKind,
    scheme: &crate::app::scheme::ColorScheme,
) -> egui::Color32 {
    match kind {
        RowTextKind::Strong | RowTextKind::Normal => crate::app::scheme::color32(scheme.ui.text),
        RowTextKind::Weak => crate::app::scheme::color32(scheme.ui.weak_text),
    }
}

fn assert_row_legibility_across_states(
    scheme: &crate::app::scheme::ColorScheme,
    row_height: f32,
    entries: &[(String, RowTextKind)],
    render: impl Fn(&mut egui::Ui, bool) -> bool,
) {
    let selection_fill = crate::app::scheme::color32(scheme.ui.selection);
    let selected_color = crate::app::scheme::selection_text_color(scheme.ui.selection);
    let (ctx, visuals) = scheme_render_context(scheme);
    assert_eq!(visuals.selection.bg_fill, selection_fill);
    assert_eq!(visuals.selection.stroke.color, selected_color);
    let hover_fill = visuals.widgets.hovered.bg_fill;
    assert_ne!(
        selection_fill, hover_fill,
        "scheme {} selection fill must differ from hover fill",
        scheme.id
    );
    assert!(
        contrast_ratio(selected_color, selection_fill) >= 4.5,
        "scheme {} selection text contrast {:.2} < 4.5",
        scheme.id,
        contrast_ratio(selected_color, selection_fill)
    );

    // Unselected rows keep their original primary/weak text colors.
    let (_, unselected_texts, _) = run_rich_row_frame(&ctx, vec![], |ui| render(ui, false));
    for (needle, kind) in entries {
        let rendered = find_rendered_text(&unselected_texts, needle);
        assert_eq!(
            rendered.color,
            expected_unselected_color(*kind, scheme),
            "scheme {} unselected row text {needle:?} changed color",
            scheme.id
        );
    }
    let row_anchor = find_rendered_text(&unselected_texts, &entries[0].0)
        .rect
        .center();

    // Hovering an unselected row paints the hover fill without changing text colors.
    let (hover_ctx, _) = scheme_render_context(scheme);
    let _ = run_rich_row_frame(
        &hover_ctx,
        vec![egui::Event::PointerMoved(row_anchor)],
        |ui| render(ui, false),
    );
    let (_, hovered_texts, hovered_fills) = run_rich_row_frame(
        &hover_ctx,
        vec![egui::Event::PointerMoved(row_anchor)],
        |ui| render(ui, false),
    );
    assert_eq!(
        fill_at_point(&hovered_fills, row_anchor),
        Some(hover_fill),
        "scheme {} hovered unselected row fill",
        scheme.id
    );
    for (needle, kind) in entries {
        let rendered = find_rendered_text(&hovered_texts, needle);
        assert_eq!(
            rendered.color,
            expected_unselected_color(*kind, scheme),
            "scheme {} hovered unselected row text {needle:?} changed color",
            scheme.id
        );
    }

    // Selected rows use the scheme selection text color on every label.
    let (selected_ctx, _) = scheme_render_context(scheme);
    let (_, selected_texts, selected_fills) =
        run_rich_row_frame(&selected_ctx, vec![], |ui| render(ui, true));
    for (needle, _) in entries {
        let rendered = find_rendered_text(&selected_texts, needle);
        assert_eq!(
            rendered.color, selected_color,
            "scheme {} selected row text {needle:?} does not use selection text color",
            scheme.id
        );
    }
    let selected_anchor = find_rendered_text(&selected_texts, &entries[0].0)
        .rect
        .center();
    assert_eq!(
        fill_at_point(&selected_fills, selected_anchor),
        Some(selection_fill),
        "scheme {} selected row fill",
        scheme.id
    );
    assert!(
        selected_fills.iter().any(
            |fill| fill.fill == selection_fill && (fill.rect.height() - row_height).abs() < 0.5
        ),
        "scheme {} selected row fill height {row_height} not rendered",
        scheme.id
    );

    // Selected fill keeps precedence when the row is hovered.
    let (selected_hover_ctx, _) = scheme_render_context(scheme);
    let _ = run_rich_row_frame(
        &selected_hover_ctx,
        vec![egui::Event::PointerMoved(selected_anchor)],
        |ui| render(ui, true),
    );
    let (_, selected_hover_texts, selected_hover_fills) = run_rich_row_frame(
        &selected_hover_ctx,
        vec![egui::Event::PointerMoved(selected_anchor)],
        |ui| render(ui, true),
    );
    for (needle, _) in entries {
        let rendered = find_rendered_text(&selected_hover_texts, needle);
        assert_eq!(
            rendered.color, selected_color,
            "scheme {} hovered selected row text {needle:?} changed color",
            scheme.id
        );
    }
    let selected_hover_anchor = find_rendered_text(&selected_hover_texts, &entries[0].0)
        .rect
        .center();
    assert_eq!(
        fill_at_point(&selected_hover_fills, selected_hover_anchor),
        Some(selection_fill),
        "scheme {} hovered selected row must keep selection fill",
        scheme.id
    );
    assert!(
        !selected_hover_fills
            .iter()
            .any(|fill| { fill.fill == hover_fill && fill.rect.contains(selected_hover_anchor) }),
        "scheme {} hovered selected row painted hover fill",
        scheme.id
    );

    // Keyboard focus paints a visible scheme-aware ring without changing text
    // colors, fills, or hover/selection precedence.
    let focus_color = visuals.widgets.active.bg_stroke.color;
    let (focus_ctx, _) = scheme_render_context(scheme);
    let (_, focus_texts, focus_fills, focus_strokes) =
        run_rich_row_frame_with_strokes(&focus_ctx, vec![], true, |ui| render(ui, false));
    for (needle, kind) in entries {
        let rendered = find_rendered_text(&focus_texts, needle);
        assert_eq!(
            rendered.color,
            expected_unselected_color(*kind, scheme),
            "scheme {} focused unselected row text {needle:?} changed color",
            scheme.id
        );
    }
    let focused_stroke = focus_row_stroke(&focus_strokes, row_height).unwrap_or_else(|| {
        panic!(
            "scheme {} focused unselected row missing focus stroke; strokes: {focus_strokes:?}",
            scheme.id
        )
    });
    assert_eq!(
        focused_stroke.color, focus_color,
        "scheme {} focused unselected row stroke color",
        scheme.id
    );
    assert!(
        contrast_ratio(
            focused_stroke.color,
            crate::app::scheme::color32(scheme.ui.background)
        ) >= 4.5,
        "scheme {} focused unselected row stroke contrast too low",
        scheme.id
    );
    let focus_anchor = find_rendered_text(&focus_texts, &entries[0].0)
        .rect
        .center();
    assert!(
        !focus_fills
            .iter()
            .any(|fill| fill.fill == hover_fill && fill.rect.contains(focus_anchor)),
        "scheme {} focused unselected row painted hover fill",
        scheme.id
    );

    // Focus plus hover keeps the hover fill and a contrasting focus ring.
    let (focus_hover_ctx, _) = scheme_render_context(scheme);
    let _ = run_rich_row_frame_with_strokes(
        &focus_hover_ctx,
        vec![egui::Event::PointerMoved(row_anchor)],
        false,
        |ui| render(ui, false),
    );
    let (_, focus_hover_texts, focus_hover_fills, focus_hover_strokes) =
        run_rich_row_frame_with_strokes(
            &focus_hover_ctx,
            vec![egui::Event::PointerMoved(row_anchor)],
            true,
            |ui| render(ui, false),
        );
    for (needle, kind) in entries {
        let rendered = find_rendered_text(&focus_hover_texts, needle);
        assert_eq!(
            rendered.color,
            expected_unselected_color(*kind, scheme),
            "scheme {} focused hovered row text {needle:?} changed color",
            scheme.id
        );
    }
    let focus_hover_anchor = find_rendered_text(&focus_hover_texts, &entries[0].0)
        .rect
        .center();
    assert_eq!(
        fill_at_point(&focus_hover_fills, focus_hover_anchor),
        Some(hover_fill),
        "scheme {} focused hovered row fill",
        scheme.id
    );
    let focus_hover_stroke =
        focus_row_stroke(&focus_hover_strokes, row_height).unwrap_or_else(|| {
            panic!(
                "scheme {} focused hovered row missing focus stroke; strokes: {focus_hover_strokes:?}",
                scheme.id
            )
        });
    assert_eq!(
        focus_hover_stroke.color, focus_color,
        "scheme {} focused hovered row stroke color",
        scheme.id
    );
    assert!(
        contrast_ratio(focus_hover_stroke.color, hover_fill) >= 4.5,
        "scheme {} focused hovered row stroke contrast too low",
        scheme.id
    );

    // Focused selected rows keep selection fill/text and paint the selection
    // text color ring so the indicator contrasts with the selection fill.
    let (selected_focus_ctx, _) = scheme_render_context(scheme);
    let (_, selected_focus_texts, selected_focus_fills, selected_focus_strokes) =
        run_rich_row_frame_with_strokes(&selected_focus_ctx, vec![], true, |ui| render(ui, true));
    for (needle, _) in entries {
        let rendered = find_rendered_text(&selected_focus_texts, needle);
        assert_eq!(
            rendered.color, selected_color,
            "scheme {} focused selected row text {needle:?} changed color",
            scheme.id
        );
    }
    let selected_focus_anchor = find_rendered_text(&selected_focus_texts, &entries[0].0)
        .rect
        .center();
    assert_eq!(
        fill_at_point(&selected_focus_fills, selected_focus_anchor),
        Some(selection_fill),
        "scheme {} focused selected row fill",
        scheme.id
    );
    let selected_focus_stroke =
        focus_row_stroke(&selected_focus_strokes, row_height).unwrap_or_else(|| {
            panic!(
                "scheme {} focused selected row missing focus stroke; strokes: {selected_focus_strokes:?}",
                scheme.id
            )
        });
    assert_eq!(
        selected_focus_stroke.color, selected_color,
        "scheme {} focused selected row stroke color",
        scheme.id
    );
    assert!(
        contrast_ratio(selected_focus_stroke.color, selection_fill) >= 4.5,
        "scheme {} focused selected row stroke contrast too low",
        scheme.id
    );

    // Focus plus hover on a selected row keeps selection fill precedence.
    let (selected_focus_hover_ctx, _) = scheme_render_context(scheme);
    let _ = run_rich_row_frame_with_strokes(
        &selected_focus_hover_ctx,
        vec![egui::Event::PointerMoved(selected_anchor)],
        false,
        |ui| render(ui, true),
    );
    let (_, selected_focus_hover_texts, selected_focus_hover_fills, selected_focus_hover_strokes) =
        run_rich_row_frame_with_strokes(
            &selected_focus_hover_ctx,
            vec![egui::Event::PointerMoved(selected_anchor)],
            true,
            |ui| render(ui, true),
        );
    for (needle, _) in entries {
        let rendered = find_rendered_text(&selected_focus_hover_texts, needle);
        assert_eq!(
            rendered.color, selected_color,
            "scheme {} focused hovered selected row text {needle:?} changed color",
            scheme.id
        );
    }
    let selected_focus_hover_anchor =
        find_rendered_text(&selected_focus_hover_texts, &entries[0].0)
            .rect
            .center();
    assert_eq!(
        fill_at_point(&selected_focus_hover_fills, selected_focus_hover_anchor),
        Some(selection_fill),
        "scheme {} focused hovered selected row fill",
        scheme.id
    );
    let selected_focus_hover_stroke =
        focus_row_stroke(&selected_focus_hover_strokes, row_height).unwrap_or_else(|| {
            panic!(
                "scheme {} focused hovered selected row missing focus stroke; strokes: {selected_focus_hover_strokes:?}",
                scheme.id
            )
        });
    assert_eq!(
        selected_focus_hover_stroke.color, selected_color,
        "scheme {} focused hovered selected row stroke color",
        scheme.id
    );
}

#[test]
fn selected_formula_row_is_legible_across_all_schemes() {
    let formula = formulas::builtin_formulas()
        .iter()
        .find(|formula| formula.id == "mech-kinematics-v")
        .expect("builtin formula present");
    let entries = vec![
        ("★".to_string(), RowTextKind::Normal),
        (formula.title.clone(), RowTextKind::Strong),
        ("custom".to_string(), RowTextKind::Weak),
        (
            format!("{} · {}", formula.subject, formula.topic),
            RowTextKind::Normal,
        ),
    ];
    for scheme in crate::app::scheme::all_schemes() {
        assert_row_legibility_across_states(
            scheme,
            FORMULA_ROW_HEIGHT,
            &entries,
            |ui, selected| formula_row(ui, formula, selected, true, true, FORMULA_ROW_HEIGHT),
        );
    }
}

#[test]
fn selected_constant_row_is_legible_across_all_schemes() {
    let golden = ConstantsCatalog::static_sage_entries()
        .into_iter()
        .find(|constant| constant.name == "golden_ratio")
        .expect("golden ratio entry");
    let entries = vec![
        (golden.insert.clone(), RowTextKind::Strong),
        (golden.title.clone(), RowTextKind::Strong),
        (
            format!("{} · {}", golden.source, golden.category),
            RowTextKind::Weak,
        ),
    ];
    for scheme in crate::app::scheme::all_schemes() {
        assert_row_legibility_across_states(
            scheme,
            CONSTANT_ROW_HEIGHT,
            &entries,
            |ui, selected| constant_row(ui, &golden, selected, CONSTANT_ROW_HEIGHT),
        );
    }
}

#[test]
fn selected_guide_row_is_legible_across_all_schemes() {
    let hit = crate::help::guide::GuideSearchHit {
        document_id: "getting-started",
        document_title: "Getting started with localcas".to_string(),
        topic: "Getting started",
        section_id: "examples".to_string(),
        section_title: "Examples".to_string(),
        heading_level: 2,
    };
    let entries = vec![
        (hit.section_title.clone(), RowTextKind::Strong),
        (
            format!("{} · {}", hit.document_title, hit.topic),
            RowTextKind::Weak,
        ),
    ];
    for scheme in crate::app::scheme::all_schemes() {
        assert_row_legibility_across_states(scheme, GUIDE_ROW_HEIGHT, &entries, |ui, selected| {
            guide_section_row(ui, &hit, selected, GUIDE_ROW_HEIGHT)
        });
    }
}

fn render_browser_rich(
    ctx: &egui::Context,
    state: &mut BrowserState,
    renderer: &mut MathRenderer,
    style: &crate::render::MathStyle,
    size: egui::Vec2,
    time: f64,
    events: Vec<egui::Event>,
) -> (Vec<RenderedText>, Vec<RectFill>, BrowserAction) {
    let mut action = BrowserAction::default();
    let mut input = constants_browser_input(size, events);
    input.time = Some(time);
    let output = ctx.run_ui(input, |ui| {
        action = browser_window_ui(ui.ctx(), state, renderer, style);
    });
    let texts = rendered_rich_texts(&output);
    let fills = rendered_rect_fills(&output);
    output.drop_without_applying_deltas();
    (texts, fills, action)
}

#[test]
fn full_window_selected_rows_render_legibly_at_both_sizes() {
    for scheme_id in ["high_contrast", "white_paper", "dark_laboratory"] {
        let scheme = crate::app::scheme::scheme_by_id(scheme_id);
        let selected_color = crate::app::scheme::selection_text_color(scheme.ui.selection);
        let selection_fill = crate::app::scheme::color32(scheme.ui.selection);
        for size in [egui::vec2(1280.0, 800.0), egui::vec2(720.0, 440.0)] {
            for tab in [
                BrowserTab::Formulas,
                BrowserTab::Constants,
                BrowserTab::Guide,
            ] {
                let dir = TestDir::new("full-window-selected-row");
                let ctx = egui::Context::default();
                crate::app::scheme::apply_visuals(&ctx, &scheme);
                let style = crate::app::scheme::math_style(&scheme, 1.0);
                let mut renderer = MathRenderer::new(&ctx);
                let mut state = BrowserState::new(dir.path());
                let (title, meta, row_height) = match tab {
                    BrowserTab::Formulas => {
                        let formula = formulas::builtin_formulas()
                            .iter()
                            .find(|formula| formula.id == "mech-kinematics-v")
                            .expect("builtin formula present");
                        state.open_formulas();
                        state.formula_query = "Velocity as time derivative".to_string();
                        assert!(state.select_formula(&formula.id));
                        (
                            formula.title.clone(),
                            format!("{} · {}", formula.subject, formula.topic),
                            FORMULA_ROW_HEIGHT,
                        )
                    }
                    BrowserTab::Constants => {
                        state.set_constants_outcome(Ok(fixture_constants_catalog()));
                        state.open_constants();
                        state.constants_query = "golden_ratio".to_string();
                        assert!(state.select_constant("sage:golden_ratio"));
                        let constant = state
                            .lookup_constant("sage:golden_ratio")
                            .expect("golden ratio entry");
                        (
                            constant.title.clone(),
                            format!("{} · {}", constant.source, constant.category),
                            CONSTANT_ROW_HEIGHT,
                        )
                    }
                    BrowserTab::Guide => {
                        state.open_guide();
                        let hit = state.guide_hits.first().expect("guide hits").clone();
                        assert!(state.select_guide_section(hit.document_id, &hit.section_id));
                        (
                            hit.section_title.clone(),
                            format!("{} · {}", hit.document_title, hit.topic),
                            GUIDE_ROW_HEIGHT,
                        )
                    }
                    BrowserTab::Examples => unreachable!("examples rows are not selectable"),
                };

                // Warm up the egui window sizing pass and fade-in before inspecting row shapes.
                for step in 0..2 {
                    let _ = render_browser_rich(
                        &ctx,
                        &mut state,
                        &mut renderer,
                        &style,
                        size,
                        f64::from(step) * 0.25,
                        vec![],
                    );
                }
                let (texts, fills, _) =
                    render_browser_rich(&ctx, &mut state, &mut renderer, &style, size, 0.5, vec![]);
                let row_fill = fills
                    .iter()
                    .find(|fill| {
                        fill.fill == selection_fill
                            && (fill.rect.height() - row_height).abs() < 0.5
                            && fill.rect.width() > 100.0
                    })
                    .unwrap_or_else(|| {
                        panic!(
                            "scheme {scheme_id} tab {tab:?} at {size:?}: selected row fill missing; fills: {fills:?}; texts: {:?}",
                            texts.iter().map(|text| &text.text).collect::<Vec<_>>()
                        )
                    });
                let row_texts: Vec<&RenderedText> = texts
                    .iter()
                    .filter(|text| row_fill.rect.contains(text.rect.center()))
                    .collect();
                assert!(
                    !row_texts.is_empty(),
                    "scheme {scheme_id} tab {tab:?} at {size:?}: selected row has no text"
                );
                for text in &row_texts {
                    assert_eq!(
                        text.color, selected_color,
                        "scheme {scheme_id} tab {tab:?} at {size:?}: selected row text {:?} has wrong color",
                        text.text
                    );
                }
                assert!(
                    row_texts.iter().any(|text| text.text == title),
                    "scheme {scheme_id} tab {tab:?} at {size:?}: selected row title {title:?} missing; row texts: {:?}",
                    row_texts.iter().map(|text| &text.text).collect::<Vec<_>>()
                );
                assert!(
                    row_texts.iter().any(|text| text.text == meta),
                    "scheme {scheme_id} tab {tab:?} at {size:?}: selected row metadata {meta:?} missing; row texts: {:?}",
                    row_texts.iter().map(|text| &text.text).collect::<Vec<_>>()
                );
                assert!(
                    contrast_ratio(selected_color, row_fill.fill) >= 4.5,
                    "scheme {scheme_id} tab {tab:?} at {size:?}: selected row contrast {:.2} < 4.5",
                    contrast_ratio(selected_color, row_fill.fill)
                );
                assert_ne!(
                    row_fill.fill,
                    ctx.global_style().visuals.widgets.hovered.bg_fill
                );
            }
        }
    }
}

fn focus_scheme_ids() -> [&'static str; 3] {
    ["high_contrast", "white_paper", "dark_laboratory"]
}

#[test]
fn example_row_focus_stroke_is_visible_and_preserves_hover_distinction() {
    let entry = &examples::all_examples()[0];
    for scheme_id in focus_scheme_ids() {
        let scheme = crate::app::scheme::scheme_by_id(scheme_id);
        let (ctx, visuals) = scheme_render_context(&scheme);
        let focus_color = visuals.widgets.active.bg_stroke.color;
        let (_, texts, fills, strokes) =
            run_rich_row_frame_with_strokes(&ctx, vec![], true, |ui| {
                example_row(ui, entry, EXAMPLE_ROW_HEIGHT)
            });
        assert!(
            !texts.is_empty(),
            "scheme {scheme_id}: focused example row rendered no text"
        );
        let stroke = focus_row_stroke(&strokes, EXAMPLE_ROW_HEIGHT).unwrap_or_else(|| {
            panic!("scheme {scheme_id}: focused example row missing focus stroke; strokes: {strokes:?}")
        });
        assert_eq!(
            stroke.color, focus_color,
            "scheme {scheme_id}: example focus stroke color"
        );
        assert!(
            contrast_ratio(
                stroke.color,
                crate::app::scheme::color32(scheme.ui.background)
            ) >= 4.5,
            "scheme {scheme_id}: example focus stroke contrast too low"
        );
        let anchor = find_rendered_text(&texts, entry.title).rect.center();
        assert!(
            !fills.iter().any(|fill| {
                fill.fill == visuals.widgets.hovered.bg_fill && fill.rect.contains(anchor)
            }),
            "scheme {scheme_id}: focused example row painted hover fill"
        );

        // Hover plus focus keeps the hover fill and a contrasting ring.
        let (hover_ctx, _) = scheme_render_context(&scheme);
        let _ = run_rich_row_frame_with_strokes(
            &hover_ctx,
            vec![egui::Event::PointerMoved(anchor)],
            false,
            |ui| example_row(ui, entry, EXAMPLE_ROW_HEIGHT),
        );
        let (_, hover_texts, hover_fills, hover_strokes) = run_rich_row_frame_with_strokes(
            &hover_ctx,
            vec![egui::Event::PointerMoved(anchor)],
            true,
            |ui| example_row(ui, entry, EXAMPLE_ROW_HEIGHT),
        );
        let hover_anchor = find_rendered_text(&hover_texts, entry.title).rect.center();
        assert_eq!(
            fill_at_point(&hover_fills, hover_anchor),
            Some(visuals.widgets.hovered.bg_fill),
            "scheme {scheme_id}: focused hovered example row fill"
        );
        let hover_stroke =
            focus_row_stroke(&hover_strokes, EXAMPLE_ROW_HEIGHT).unwrap_or_else(|| {
                panic!(
                    "scheme {scheme_id}: focused hovered example row missing focus stroke; strokes: {hover_strokes:?}"
                )
            });
        assert_eq!(
            hover_stroke.color, focus_color,
            "scheme {scheme_id}: focused hovered example row stroke color"
        );
        assert!(
            contrast_ratio(hover_stroke.color, visuals.widgets.hovered.bg_fill) >= 4.5,
            "scheme {scheme_id}: focused hovered example row stroke contrast too low"
        );
    }
}

#[test]
fn custom_rows_activate_with_space_and_enter_when_focused() {
    let formula = formulas::builtin_formulas()
        .iter()
        .find(|formula| formula.id == "mech-kinematics-v")
        .expect("builtin formula present");
    let golden = ConstantsCatalog::static_sage_entries()
        .into_iter()
        .find(|constant| constant.name == "golden_ratio")
        .expect("golden ratio entry");
    let hit = crate::help::guide::GuideSearchHit {
        document_id: "getting-started",
        document_title: "Getting started with localcas".to_string(),
        topic: "Getting started",
        section_id: "examples".to_string(),
        section_title: "Examples".to_string(),
        heading_level: 2,
    };
    let example = &examples::all_examples()[0];
    for key in [egui::Key::Space, egui::Key::Enter] {
        let ctx = egui::Context::default();
        crate::app::scheme::apply_visuals(&ctx, &crate::app::scheme::scheme_by_id("high_contrast"));
        let (clicked, _, _, _) =
            run_rich_row_frame_with_strokes(&ctx, vec![keyboard_key_event(key)], true, |ui| {
                example_row(ui, example, EXAMPLE_ROW_HEIGHT)
            });
        assert!(clicked, "{key:?} must activate a focused example row");

        let ctx = egui::Context::default();
        crate::app::scheme::apply_visuals(&ctx, &crate::app::scheme::scheme_by_id("high_contrast"));
        let (clicked, _, _, _) =
            run_rich_row_frame_with_strokes(&ctx, vec![keyboard_key_event(key)], true, |ui| {
                formula_row(ui, formula, false, false, false, FORMULA_ROW_HEIGHT)
            });
        assert!(clicked, "{key:?} must activate a focused formula row");

        let ctx = egui::Context::default();
        crate::app::scheme::apply_visuals(&ctx, &crate::app::scheme::scheme_by_id("high_contrast"));
        let (clicked, _, _, _) =
            run_rich_row_frame_with_strokes(&ctx, vec![keyboard_key_event(key)], true, |ui| {
                constant_row(ui, &golden, false, CONSTANT_ROW_HEIGHT)
            });
        assert!(clicked, "{key:?} must activate a focused constant row");

        let ctx = egui::Context::default();
        crate::app::scheme::apply_visuals(&ctx, &crate::app::scheme::scheme_by_id("high_contrast"));
        let (clicked, _, _, _) =
            run_rich_row_frame_with_strokes(&ctx, vec![keyboard_key_event(key)], true, |ui| {
                guide_section_row(ui, &hit, false, GUIDE_ROW_HEIGHT)
            });
        assert!(clicked, "{key:?} must activate a focused guide row");
    }
}

#[test]
fn tab_focuses_browser_custom_rows() {
    let example = &examples::all_examples()[0];
    let formula = formulas::builtin_formulas()
        .iter()
        .find(|formula| formula.id == "mech-kinematics-v")
        .expect("builtin formula present");
    let golden = ConstantsCatalog::static_sage_entries()
        .into_iter()
        .find(|constant| constant.name == "golden_ratio")
        .expect("golden ratio entry");
    let hit = crate::help::guide::GuideSearchHit {
        document_id: "getting-started",
        document_title: "Getting started with localcas".to_string(),
        topic: "Getting started",
        section_id: "examples".to_string(),
        section_title: "Examples".to_string(),
        heading_level: 2,
    };
    let scheme = crate::app::scheme::scheme_by_id("high_contrast");
    for (label, row_height, render) in [
        (
            "example",
            EXAMPLE_ROW_HEIGHT,
            Box::new(move |ui: &mut egui::Ui| example_row(ui, example, EXAMPLE_ROW_HEIGHT))
                as Box<dyn FnMut(&mut egui::Ui) -> bool>,
        ),
        (
            "formula",
            FORMULA_ROW_HEIGHT,
            Box::new(move |ui: &mut egui::Ui| {
                formula_row(ui, formula, false, false, false, FORMULA_ROW_HEIGHT)
            }),
        ),
        (
            "constant",
            CONSTANT_ROW_HEIGHT,
            Box::new(move |ui: &mut egui::Ui| {
                constant_row(ui, &golden, false, CONSTANT_ROW_HEIGHT)
            }),
        ),
        (
            "guide",
            GUIDE_ROW_HEIGHT,
            Box::new(move |ui: &mut egui::Ui| guide_section_row(ui, &hit, false, GUIDE_ROW_HEIGHT)),
        ),
    ] {
        let ctx = egui::Context::default();
        crate::app::scheme::apply_visuals(&ctx, &scheme);
        let (_, _, _, strokes) = run_rich_row_frame_with_strokes(
            &ctx,
            vec![keyboard_key_event(egui::Key::Tab)],
            false,
            render,
        );
        assert!(
            focus_row_stroke(&strokes, row_height).is_some(),
            "Tab must focus the {label} browser row; strokes: {strokes:?}, focused: {:?}",
            ctx.memory(|memory| memory.focused())
        );
    }
}

#[test]
fn selected_rows_accept_text_clicks_without_label_selection() {
    let ctx = egui::Context::default();
    let scheme = crate::app::scheme::scheme_by_id("high_contrast");
    crate::app::scheme::apply_visuals(&ctx, &scheme);
    let formula = formulas::builtin_formulas()
        .iter()
        .find(|formula| formula.id == "mech-kinematics-v")
        .expect("builtin formula present");
    assert_row_text_click_works(&ctx, &formula.title, |ui| {
        formula_row(ui, formula, true, true, true, FORMULA_ROW_HEIGHT)
    });

    let hit = crate::help::guide::GuideSearchHit {
        document_id: "getting-started",
        document_title: "Getting started with localcas".to_string(),
        topic: "Getting started",
        section_id: "examples".to_string(),
        section_title: "Examples".to_string(),
        heading_level: 2,
    };
    let ctx = egui::Context::default();
    let scheme = crate::app::scheme::scheme_by_id("white_paper");
    crate::app::scheme::apply_visuals(&ctx, &scheme);
    assert_row_text_click_works(&ctx, "Examples", |ui| {
        guide_section_row(ui, &hit, true, GUIDE_ROW_HEIGHT)
    });
}

struct AccessKitRowFrame {
    clicked: bool,
    update: egui::accesskit::TreeUpdate,
    texts: Vec<RenderedText>,
    fills: Vec<RectFill>,
    strokes: Vec<RectStroke>,
}

fn run_accesskit_row_frame(
    ctx: &egui::Context,
    events: Vec<egui::Event>,
    mut render: impl FnMut(&mut egui::Ui) -> bool,
) -> AccessKitRowFrame {
    let mut clicked = false;
    let output = ctx.run_ui(row_test_input(events), |ui| {
        ui.set_width(700.0);
        clicked |= render(ui);
    });
    let update = output
        .platform_output
        .accesskit_update
        .clone()
        .expect("accesskit update");
    let texts = rendered_rich_texts(&output);
    let fills = rendered_rect_fills(&output);
    let strokes = rendered_rect_strokes(&output);
    output.drop_without_applying_deltas();
    AccessKitRowFrame {
        clicked,
        update,
        texts,
        fills,
        strokes,
    }
}

fn find_accesskit_row_node<'a>(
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
            let nodes: Vec<(egui::accesskit::Role, Option<String>, Option<String>)> = update
                .nodes
                .iter()
                .map(|(_, node)| {
                    (
                        node.role(),
                        node.label().map(str::to_string),
                        node.description().map(str::to_string),
                    )
                })
                .collect();
            panic!("missing accessible {role:?} {label:?}; nodes: {nodes:?}")
        })
}

fn assert_hidden_accesskit_row_children(
    update: &egui::accesskit::TreeUpdate,
    row_id: egui::accesskit::NodeId,
    row: &egui::accesskit::Node,
) {
    assert!(
        !row.children().is_empty(),
        "custom row node must own a hidden visual child subtree"
    );
    let mut hidden_subtree = Vec::new();
    let mut stack: Vec<egui::accesskit::NodeId> = row.children().to_vec();
    while let Some(id) = stack.pop() {
        let child = update
            .nodes
            .iter()
            .find_map(|(node_id, node)| (*node_id == id).then_some(node))
            .unwrap_or_else(|| panic!("row child {id:?} missing from accessibility tree"));
        if row.children().contains(&id) {
            assert!(
                child.is_hidden(),
                "row visual child {id:?} must be hidden from accessibility"
            );
        }
        hidden_subtree.push(id);
        stack.extend(child.children().iter().copied());
    }
    for (id, node) in &update.nodes {
        if node.role() == egui::accesskit::Role::Label && !hidden_subtree.contains(id) {
            panic!(
                "row text leaked into a visible duplicate label node: {id:?} {node:?} (row {row_id:?})"
            );
        }
    }
}

fn assert_browser_row_accessibility(
    role: egui::accesskit::Role,
    label: &str,
    description: &str,
    selected: Option<bool>,
    mut render: impl FnMut(&mut egui::Ui) -> bool,
) {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let scheme = crate::app::scheme::scheme_by_id("high_contrast");
    crate::app::scheme::apply_visuals(&ctx, &scheme);
    let _ = run_accesskit_row_frame(&ctx, vec![], &mut render);
    let frame = run_accesskit_row_frame(&ctx, vec![], &mut render);
    let (id, node) = find_accesskit_row_node(&frame.update, role, label);
    assert!(
        node.supports_action(egui::accesskit::Action::Focus),
        "{label:?} row must support Focus"
    );
    assert!(
        node.supports_action(egui::accesskit::Action::Click),
        "{label:?} row must support Click"
    );
    assert_eq!(node.description(), Some(description));
    assert_eq!(node.is_selected(), selected, "{label:?} row selected state");
    assert_eq!(
        node.toggled(),
        None,
        "{label:?} row must use explicit selected, not toggled"
    );
    assert_hidden_accesskit_row_children(&frame.update, id, node);
}

#[test]
fn browser_custom_rows_expose_accesskit_semantics_and_hide_visual_labels() {
    let example = &examples::all_examples()[0];
    let example_meta = format!("{} · {}", example.category.label(), example.tags.join(", "));
    assert_browser_row_accessibility(
        egui::accesskit::Role::Button,
        example.title,
        &format!(
            "{}\n{}\n{}\nClick to load into input (replaces current text; does not run)",
            example_meta, example.description, example.input
        ),
        None,
        |ui| example_row(ui, example, EXAMPLE_ROW_HEIGHT),
    );

    let formula = formulas::builtin_formulas()
        .iter()
        .find(|formula| formula.id == "mech-kinematics-v")
        .expect("builtin formula present");
    let formula_meta = format!("{} · {}", formula.subject, formula.topic);
    for (selected, favorite, custom, markers) in [
        (false, false, false, ""),
        (true, true, true, "\nFavorite\nCustom formula"),
    ] {
        assert_browser_row_accessibility(
            egui::accesskit::Role::ListItem,
            &formula.title,
            &format!("{}\n{}{}", formula_meta, formula.description, markers),
            Some(selected),
            |ui| formula_row(ui, formula, selected, favorite, custom, FORMULA_ROW_HEIGHT),
        );
    }

    let golden = ConstantsCatalog::static_sage_entries()
        .into_iter()
        .find(|constant| constant.name == "golden_ratio")
        .expect("golden ratio entry");
    let golden_label = format!("{} — {}", golden.insert, golden.title);
    for selected in [false, true] {
        assert_browser_row_accessibility(
            egui::accesskit::Role::ListItem,
            &golden_label,
            "Sage · Mathematical\nClick to view details",
            Some(selected),
            |ui| constant_row(ui, &golden, selected, CONSTANT_ROW_HEIGHT),
        );
    }

    let hit = crate::help::guide::GuideSearchHit {
        document_id: "getting-started",
        document_title: "Getting started with localcas".to_string(),
        topic: "Getting started",
        section_id: "examples".to_string(),
        section_title: "Examples".to_string(),
        heading_level: 2,
    };
    for selected in [false, true] {
        assert_browser_row_accessibility(
            egui::accesskit::Role::ListItem,
            &hit.section_title,
            "Getting started with localcas · Getting started\nClick to view section",
            Some(selected),
            |ui| guide_section_row(ui, &hit, selected, GUIDE_ROW_HEIGHT),
        );
    }
}

fn assert_accesskit_row_activation(
    role: egui::accesskit::Role,
    label: &str,
    click_text: &str,
    row_height: f32,
    selected: bool,
    mut render: impl FnMut(&mut egui::Ui) -> bool,
) {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let scheme = crate::app::scheme::scheme_by_id("high_contrast");
    crate::app::scheme::apply_visuals(&ctx, &scheme);
    let _ = run_accesskit_row_frame(&ctx, vec![], &mut render);
    let frame = run_accesskit_row_frame(&ctx, vec![], &mut render);
    let (row_id, _) = find_accesskit_row_node(&frame.update, role, label);

    if selected {
        let selection_fill = crate::app::scheme::color32(scheme.ui.selection);
        assert!(
            frame.fills.iter().any(|fill| {
                fill.fill == selection_fill && (fill.rect.height() - row_height).abs() < 0.5
            }),
            "{label:?} selected row must paint the selection fill"
        );
    } else {
        let hover_pos = frame
            .texts
            .iter()
            .find(|text| text.text == click_text)
            .map(|text| text.rect.center())
            .unwrap_or_else(|| panic!("{label:?} missing rendered text {click_text:?}"));
        let hovered = run_accesskit_row_frame(
            &ctx,
            vec![egui::Event::PointerMoved(hover_pos)],
            &mut render,
        );
        let hover_fill = ctx.global_style().visuals.widgets.hovered.bg_fill;
        assert_eq!(
            fill_at_point(&hovered.fills, hover_pos),
            Some(hover_fill),
            "{label:?} hovered row must keep its hover fill"
        );
    }

    let focus = egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::Focus,
        target_tree: egui::accesskit::TreeId::ROOT,
        target_node: row_id,
        data: None,
    });
    let focused = run_accesskit_row_frame(&ctx, vec![focus], &mut render);
    assert_eq!(
        ctx.memory(|memory| memory.focused())
            .map(|id| id.accesskit_id()),
        Some(row_id),
        "{label:?} AccessKit Focus must focus the custom row"
    );
    assert!(!focused.clicked);
    let stroke = focus_row_stroke(&focused.strokes, row_height)
        .unwrap_or_else(|| panic!("{label:?} focused row missing focus stroke"));
    let expected_stroke = if selected {
        crate::app::scheme::selection_text_color(scheme.ui.selection)
    } else {
        ctx.global_style().visuals.widgets.active.bg_stroke.color
    };
    assert_eq!(
        stroke.color, expected_stroke,
        "{label:?} AccessKit focus stroke color"
    );

    for key in [egui::Key::Space, egui::Key::Enter] {
        let activated = run_accesskit_row_frame(&ctx, vec![keyboard_key_event(key)], &mut render);
        assert!(
            activated.clicked,
            "{key:?} must activate focused {label:?} row"
        );
    }

    let click = egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::Click,
        target_tree: egui::accesskit::TreeId::ROOT,
        target_node: row_id,
        data: None,
    });
    let clicked = run_accesskit_row_frame(&ctx, vec![click], &mut render);
    assert!(
        clicked.clicked,
        "AccessKit Click must activate {label:?} row"
    );

    let pos = frame
        .texts
        .iter()
        .find(|text| text.text == click_text)
        .unwrap_or_else(|| {
            panic!(
                "{label:?} missing rendered text {click_text:?}; texts: {:?}",
                frame
                    .texts
                    .iter()
                    .map(|text| &text.text)
                    .collect::<Vec<_>>()
            )
        })
        .rect
        .center();
    let mut pointer_clicked = false;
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
        pointer_clicked |= run_accesskit_row_frame(&ctx, events, &mut render).clicked;
    }
    assert!(
        pointer_clicked,
        "pointer click on {click_text:?} must activate {label:?} row"
    );
    assert!(
        !label_selection_active(&ctx),
        "pointer click on {click_text:?} must not start label selection"
    );
}

#[test]
fn browser_custom_rows_activate_via_accesskit_and_preserve_focus_visuals() {
    let example = &examples::all_examples()[0];
    assert_accesskit_row_activation(
        egui::accesskit::Role::Button,
        example.title,
        "Load →",
        EXAMPLE_ROW_HEIGHT,
        false,
        |ui| example_row(ui, example, EXAMPLE_ROW_HEIGHT),
    );

    let formula = formulas::builtin_formulas()
        .iter()
        .find(|formula| formula.id == "mech-kinematics-v")
        .expect("builtin formula present");
    assert_accesskit_row_activation(
        egui::accesskit::Role::ListItem,
        &formula.title,
        &formula.title,
        FORMULA_ROW_HEIGHT,
        true,
        |ui| formula_row(ui, formula, true, true, true, FORMULA_ROW_HEIGHT),
    );

    let golden = ConstantsCatalog::static_sage_entries()
        .into_iter()
        .find(|constant| constant.name == "golden_ratio")
        .expect("golden ratio entry");
    assert_accesskit_row_activation(
        egui::accesskit::Role::ListItem,
        &format!("{} — {}", golden.insert, golden.title),
        &golden.insert,
        CONSTANT_ROW_HEIGHT,
        false,
        |ui| constant_row(ui, &golden, false, CONSTANT_ROW_HEIGHT),
    );

    let hit = crate::help::guide::GuideSearchHit {
        document_id: "getting-started",
        document_title: "Getting started with localcas".to_string(),
        topic: "Getting started",
        section_id: "examples".to_string(),
        section_title: "Examples".to_string(),
        heading_level: 2,
    };
    assert_accesskit_row_activation(
        egui::accesskit::Role::ListItem,
        &hit.section_title,
        &hit.section_title,
        GUIDE_ROW_HEIGHT,
        true,
        |ui| guide_section_row(ui, &hit, true, GUIDE_ROW_HEIGHT),
    );
}

#[test]
fn browser_tabs_expose_accessible_names_and_selected_state() {
    let dir = TestDir::new("accesskit-tabs");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let scheme = crate::app::scheme::scheme_by_id("high_contrast");
    crate::app::scheme::apply_visuals(&ctx, &scheme);
    let style = crate::app::scheme::math_style(&scheme, 1.0);
    let mut renderer = MathRenderer::new(&ctx);
    let mut state = BrowserState::new(dir.path());
    state.open_formulas();
    let size = egui::vec2(1280.0, 800.0);
    let mut update = None;
    for time in [0.0, 0.25, 0.5] {
        let mut input = constants_browser_input(size, vec![]);
        input.time = Some(time);
        let output = ctx.run_ui(input, |ui| {
            let _ = browser_window_ui(ui.ctx(), &mut state, &mut renderer, &style);
        });
        update = output.platform_output.accesskit_update.clone();
        output.drop_without_applying_deltas();
    }
    let update = update.expect("browser accessibility update");
    for (label, active) in [
        ("Examples", false),
        ("Formulas", true),
        ("Constants", false),
        ("Guide", false),
    ] {
        let (id, node) = find_accesskit_row_node(&update, egui::accesskit::Role::Button, label);
        assert!(
            node.supports_action(egui::accesskit::Action::Focus),
            "browser tab {label:?} must be focusable ({id:?})"
        );
        assert!(
            node.supports_action(egui::accesskit::Action::Click),
            "browser tab {label:?} must be clickable ({id:?})"
        );
        assert_eq!(
            node.toggled(),
            Some(if active {
                egui::accesskit::Toggled::True
            } else {
                egui::accesskit::Toggled::False
            }),
            "browser tab {label:?} selected state"
        );
    }
}

#[test]
fn example_row_keeps_load_action_inside_row_and_exposes_full_metadata_at_narrow_widths() {
    let long_entry = examples::ExampleEntry {
        id: "long-example",
        title: "A deliberately long example title that cannot fit beside its metadata and action at narrow widths",
        description: "Long metadata example.",
        input: "very_long_example_input_name + another_long_symbol_name * 12345",
        category: examples::ExampleCategory::Advanced,
        tags: (0..8)
            .map(|index| format!("long tag number {index}"))
            .collect(),
    };
    let meta = format!(
        "{} · {}",
        long_entry.category.label(),
        long_entry.tags.join(", ")
    );
    let load_hint = "Click to load into input (replaces current text; does not run)";
    let expected_description = format!(
        "{}\n{}\n{}\n{}",
        meta, long_entry.description, long_entry.input, load_hint
    );
    for width in [700.0_f32, 360.0, 220.0] {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let scheme = crate::app::scheme::scheme_by_id("high_contrast");
        crate::app::scheme::apply_visuals(&ctx, &scheme);
        let frame = |events: Vec<egui::Event>| {
            let mut clicked = false;
            let mut row_origin = egui::Pos2::ZERO;
            let output = ctx.run_ui(row_test_input(events), |ui| {
                ui.set_width(width);
                row_origin = ui.cursor().min;
                clicked |= example_row(ui, &long_entry, EXAMPLE_ROW_HEIGHT);
            });
            let update = output
                .platform_output
                .accesskit_update
                .clone()
                .expect("accesskit update");
            let texts = rendered_rich_texts(&output);
            output.drop_without_applying_deltas();
            (clicked, update, texts, row_origin)
        };
        let _ = frame(vec![]);
        let (_, update, texts, row_origin) = frame(vec![]);
        let row_rect = egui::Rect::from_min_size(row_origin, egui::vec2(width, EXAMPLE_ROW_HEIGHT));
        let (row_id, node) =
            find_accesskit_row_node(&update, egui::accesskit::Role::Button, long_entry.title);
        assert_eq!(node.description(), Some(expected_description.as_str()));
        assert!(node.supports_action(egui::accesskit::Action::Focus));
        assert!(node.supports_action(egui::accesskit::Action::Click));
        assert_hidden_accesskit_row_children(&update, row_id, node);
        for target in [
            long_entry.title,
            meta.as_str(),
            long_entry.description,
            long_entry.input,
            "Load →",
        ] {
            let rendered = find_rendered_text(&texts, target);
            assert!(
                rendered.rect.min.x >= row_rect.min.x - 0.5
                    && rendered.rect.max.x <= row_rect.max.x + 0.5
                    && rendered.rect.min.y >= row_rect.min.y - 0.5
                    && rendered.rect.max.y <= row_rect.max.y + 0.5,
                "width {width}: `{target}` rect {:?} escaped row {:?}",
                rendered.rect,
                row_rect
            );
        }
        let load_rect = find_rendered_text(&texts, "Load →").rect;
        assert!(
            load_rect.width() > 10.0,
            "width {width}: Load action collapsed"
        );
        let pos = load_rect.center();
        let mut clicked = false;
        for events in click_events(pos) {
            let (frame_clicked, _, _, _) = frame(events);
            clicked |= frame_clicked;
        }
        assert!(clicked, "width {width}: Load → must remain clickable");
    }
}

#[test]
fn examples_browser_load_action_stays_inside_window_at_standard_and_minimum_sizes() {
    let scheme = crate::app::scheme::scheme_by_id("dark_laboratory");
    let style = crate::app::scheme::math_style(&scheme, 1.0);
    for size in [egui::vec2(1280.0, 800.0), egui::vec2(720.0, 440.0)] {
        let dir = TestDir::new("examples-load-action");
        let ctx = egui::Context::default();
        crate::app::scheme::apply_visuals(&ctx, &scheme);
        let mut renderer = MathRenderer::new(&ctx);
        let mut state = BrowserState::new(dir.path());
        state.open_examples();
        let first = &examples::all_examples()[0];
        let mut run = |state: &mut BrowserState, events| {
            let mut action = BrowserAction::default();
            let output = ctx.run_ui(constants_browser_input(size, events), |ui| {
                action = browser_window_ui(ui.ctx(), state, &mut renderer, &style);
            });
            let texts = rendered_texts(&output);
            output.drop_without_applying_deltas();
            (texts, action)
        };
        let _ = run(&mut state, vec![]);
        let (texts, _) = run(&mut state, vec![]);
        let load = texts
            .iter()
            .filter(|(text, _)| text == "Load →")
            .min_by(|a, b| a.1.min.y.total_cmp(&b.1.min.y))
            .unwrap_or_else(|| {
                panic!(
                    "size {size:?}: missing Load → action; texts: {:?}",
                    texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
                )
            });
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        assert!(
            load.1.min.x >= screen.min.x - 1.0
                && load.1.max.x <= screen.max.x + 1.0
                && load.1.min.y >= screen.min.y - 1.0
                && load.1.max.y <= screen.max.y + 1.0,
            "size {size:?}: Load → escaped window: {:?} vs {:?}",
            load.1,
            screen
        );
        let pos = load.1.center();
        let mut load_input = None;
        let mut close = false;
        let mut selecting = false;
        for events in click_events(pos) {
            let (_, action) = run(&mut state, events);
            load_input = load_input.or(action.load_input);
            close |= action.close;
            selecting |= label_selection_active(&ctx);
        }
        assert_eq!(load_input.as_deref(), Some(first.input));
        assert!(close, "size {size:?}: Load → must close the browser");
        assert!(!selecting, "size {size:?}: Load → must not select row text");
    }
}

fn fill_valid_custom_formula(state: &mut BrowserState, title: &str) {
    let editor = state.editor.as_mut().expect("editor open");
    editor.title = title.to_string();
    editor.subject = "Mechanics".to_string();
    editor.topic = "Kinematics".to_string();
    editor.latex = r"K = \frac{1}{2} m v^{2}".to_string();
    editor.description = "Custom kinetic energy definition.".to_string();
}

#[test]
fn per_field_formula_errors_persist_and_save_io_error_survives_edits() {
    let dir = TestDir::new("field-errors");
    let config = dir.path();
    let mut state = BrowserState::new(config.clone());
    state.open_formulas();
    state.begin_add_formula();
    let editor = state.editor.as_mut().expect("editor open");
    editor.latex = r"\frac{".into();
    assert!(!state.save_editor());
    let editor = state.editor.as_ref().expect("editor stays open");
    let fields = |editor: &FormulaEditor| -> Vec<&'static str> {
        editor.errors.iter().map(|error| error.field).collect()
    };
    for field in ["title", "latex", "description"] {
        assert!(fields(editor).contains(&field), "missing {field}");
    }

    // Fixing one field clears only that field's error.
    let editor = state.editor.as_mut().unwrap();
    editor.title = "Kinetic energy".into();
    editor.revalidate_field("title");
    let fields_now = fields(editor);
    assert!(!fields_now.contains(&"title"), "{fields_now:?}");
    assert!(fields_now.contains(&"latex"), "{fields_now:?}");
    assert!(fields_now.contains(&"description"), "{fields_now:?}");

    let editor = state.editor.as_mut().unwrap();
    editor.description = "Energy of motion.".into();
    editor.revalidate_field("description");
    let fields_now = fields(editor);
    assert_eq!(fields_now, vec!["latex"]);

    let editor = state.editor.as_mut().unwrap();
    editor.latex = r"K = \frac{1}{2} m v^{2}".into();
    editor.revalidate_field("latex");
    assert!(editor.errors.is_empty());

    // Save I/O failure persists across field edits until Save succeeds.
    let bad_dir = config.join("not-a-directory");
    fs::write(&bad_dir, b"file").unwrap();
    state.config_dir = bad_dir;
    assert!(!state.save_editor());
    let editor = state.editor.as_ref().expect("editor stays open");
    assert_eq!(editor.errors.len(), 1);
    assert_eq!(editor.errors[0].field, "save");
    assert!(editor.errors[0].message.contains("Could not save formula"));

    let editor = state.editor.as_mut().unwrap();
    editor.title = "Kinetic energy updated".into();
    editor.revalidate_field("title");
    assert_eq!(editor.errors.len(), 1);
    assert_eq!(editor.errors[0].field, "save");

    state.config_dir = config;
    assert!(state.save_editor());
    let id = state.selected_formula_id.clone().expect("saved selected");
    assert_eq!(
        state.lookup_formula(&id).unwrap().title,
        "Kinetic energy updated"
    );
}

#[test]
fn custom_formula_delete_requires_confirmation_and_cancel_preserves_state() {
    let dir = TestDir::new("delete-confirm");
    let config = dir.path();
    let mut state = BrowserState::new(config.clone());
    state.open_formulas();
    state.begin_add_formula();
    fill_valid_custom_formula(&mut state, "Confirmed deletion formula");
    assert!(state.save_editor());
    let id = state.selected_formula_id.clone().unwrap();
    assert!(state.toggle_favorite(&id));
    assert!(state.select_formula(&id));
    let custom_before = state.store.custom.clone();
    let favorites_before = state.store.favorites.clone();
    let recent_before = state.store.recent.clone();
    let selection_before = state.selected_formula_id.clone();
    let disk_before = fs::read_to_string(config.join("formulas.json")).unwrap();
    let meta_before = fs::read_to_string(config.join("formula_meta.json")).unwrap();

    assert!(state.request_delete_formula(&id));
    assert_eq!(
        state.pending_delete_formula_id.as_deref(),
        Some(id.as_str())
    );
    assert_eq!(state.store.custom, custom_before);
    assert_eq!(state.store.favorites, favorites_before);
    assert_eq!(state.store.recent, recent_before);
    assert_eq!(state.selected_formula_id, selection_before);
    assert_eq!(
        fs::read_to_string(config.join("formulas.json")).unwrap(),
        disk_before
    );
    assert_eq!(
        fs::read_to_string(config.join("formula_meta.json")).unwrap(),
        meta_before
    );

    state.cancel_delete_formula();
    assert_eq!(state.pending_delete_formula_id, None);
    assert_eq!(state.store.custom, custom_before);
    assert_eq!(state.store.favorites, favorites_before);
    assert_eq!(state.store.recent, recent_before);
    assert_eq!(state.selected_formula_id, selection_before);
    assert_eq!(
        fs::read_to_string(config.join("formulas.json")).unwrap(),
        disk_before
    );
    assert_eq!(
        fs::read_to_string(config.join("formula_meta.json")).unwrap(),
        meta_before
    );

    // Built-ins remain read-only and never enter pending deletion.
    let builtin = formulas::builtin_formulas()
        .first()
        .expect("builtin formula")
        .id
        .clone();
    assert!(!state.request_delete_formula(&builtin));
    assert_eq!(state.pending_delete_formula_id, None);
    assert!(state.lookup_formula(&builtin).is_some());

    assert!(state.request_delete_formula(&id));
    assert!(state.confirm_delete_formula());
    assert_eq!(state.pending_delete_formula_id, None);
    assert!(state.lookup_formula(&id).is_none());
    assert!(state.selected_formula_id.is_none());
    assert!(!state.store.favorites.contains(&id));
    assert!(!state.store.recent.contains(&id));
    state.refresh_formula_cache();
    assert!(!state.formula_entries.contains(&id));
    let reloaded = BrowserState::new(config);
    assert!(reloaded.lookup_formula(&id).is_none());
    assert!(!reloaded.store.favorites.contains(&id));
    assert!(!reloaded.store.recent.contains(&id));
}

#[test]
fn formula_editor_errors_and_delete_confirmation_render_at_standard_and_narrow_sizes() {
    let scheme = crate::app::scheme::scheme_by_id("dark_laboratory");
    let style = crate::app::scheme::math_style(&scheme, 1.0);
    for size in [egui::vec2(1280.0, 800.0), egui::vec2(720.0, 440.0)] {
        let dir = TestDir::new("formula-errors-ui");
        let config = dir.path();
        let ctx = egui::Context::default();
        crate::app::scheme::apply_visuals(&ctx, &scheme);
        let mut renderer = MathRenderer::new(&ctx);
        let mut state = BrowserState::new(config.clone());
        state.open_formulas();
        state.begin_add_formula();
        let editor = state.editor.as_mut().unwrap();
        editor.subject.clear();
        editor.topic.clear();
        editor.latex = r"\frac{".into();
        assert!(!state.save_editor());
        let editor = state.editor.as_mut().unwrap();
        editor.title = "Visible title".into();
        editor.revalidate_field("title");
        let remaining: Vec<&str> = editor.errors.iter().map(|error| error.field).collect();
        assert!(remaining.contains(&"description"), "{remaining:?}");

        for step in 0..2 {
            let _ = render_browser_rich(
                &ctx,
                &mut state,
                &mut renderer,
                &style,
                size,
                f64::from(step) * 0.25,
                vec![],
            );
        }
        let (texts, _, _) =
            render_browser_rich(&ctx, &mut state, &mut renderer, &style, size, 0.5, vec![]);
        let has = |needle: &str| texts.iter().any(|text| text.text.contains(needle));
        assert!(has("Subject is required."), "size {size:?}: {texts:?}");
        assert!(has("Topic is required."), "size {size:?}: {texts:?}");
        assert!(!has("Title is required."), "size {size:?}");

        // Save I/O error remains visible after editing another field.
        fill_valid_custom_formula(&mut state, "Delete me carefully");
        let bad_dir = config.join("not-a-directory");
        fs::write(&bad_dir, b"file").unwrap();
        state.config_dir = bad_dir;
        assert!(!state.save_editor());
        let editor = state.editor.as_mut().unwrap();
        editor.description = "Updated description.".into();
        editor.revalidate_field("description");
        for step in 0..2 {
            let _ = render_browser_rich(
                &ctx,
                &mut state,
                &mut renderer,
                &style,
                size,
                1.0 + f64::from(step) * 0.25,
                vec![],
            );
        }
        let (texts, _, _) =
            render_browser_rich(&ctx, &mut state, &mut renderer, &style, size, 1.5, vec![]);
        assert!(
            texts
                .iter()
                .any(|text| text.text.contains("Could not save formula")),
            "size {size:?}: {:?}",
            texts.iter().map(|text| &text.text).collect::<Vec<_>>()
        );

        state.config_dir = config;
        assert!(state.save_editor());
        let id = state.selected_formula_id.clone().unwrap();
        assert!(state.request_delete_formula(&id));
        let scroll_detail = vec![
            egui::Event::PointerMoved(egui::pos2(size.x - 80.0, 260.0)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -800.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        for step in 0..4 {
            let _ = render_browser_rich(
                &ctx,
                &mut state,
                &mut renderer,
                &style,
                size,
                2.0 + f64::from(step) * 0.25,
                if step >= 1 {
                    scroll_detail.clone()
                } else {
                    vec![]
                },
            );
        }
        let (texts, _, _) = render_browser_rich(
            &ctx,
            &mut state,
            &mut renderer,
            &style,
            size,
            3.0,
            scroll_detail,
        );
        let has = |needle: &str| texts.iter().any(|text| text.text.contains(needle));
        assert!(
            has("Delete custom formula \"Delete me carefully\"?"),
            "size {size:?}: {:?}",
            texts.iter().map(|text| &text.text).collect::<Vec<_>>()
        );
        assert!(has("Confirm delete"), "size {size:?}");
        assert!(has("Cancel"), "size {size:?}");

        state.cancel_delete_formula();
        assert!(state.lookup_formula(&id).is_some());
        assert!(state.request_delete_formula(&id));
        assert!(state.confirm_delete_formula());
        assert!(state.lookup_formula(&id).is_none());
        for step in 0..2 {
            let _ = render_browser_rich(
                &ctx,
                &mut state,
                &mut renderer,
                &style,
                size,
                3.0 + f64::from(step) * 0.25,
                vec![],
            );
        }
        let (texts, _, _) =
            render_browser_rich(&ctx, &mut state, &mut renderer, &style, size, 3.5, vec![]);
        assert!(
            texts
                .iter()
                .any(|text| text.text.contains("Select a formula from the list")),
            "size {size:?}: {:?}",
            texts.iter().map(|text| &text.text).collect::<Vec<_>>()
        );
    }
}

fn render_formula_detail(
    ctx: &egui::Context,
    state: &mut BrowserState,
    renderer: &mut MathRenderer,
    style: &MathStyle,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> (
    BrowserAction,
    Vec<(String, egui::Rect)>,
    Option<egui::accesskit::TreeUpdate>,
) {
    let mut action = BrowserAction::default();
    let output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        },
        |ui| {
            egui::ScrollArea::vertical()
                .id_salt("formula-workbench-detail-test")
                .show(ui, |ui| {
                    ui.set_width((size.x - 32.0).max(180.0));
                    formula_detail_ui(ui, state, renderer, style, &mut action);
                });
        },
    );
    let texts = rendered_texts(&output);
    let update = output.platform_output.accesskit_update.clone();
    output.drop_without_applying_deltas();
    (action, texts, update)
}

fn click_formula_detail_text(
    ctx: &egui::Context,
    state: &mut BrowserState,
    renderer: &mut MathRenderer,
    style: &MathStyle,
    size: egui::Vec2,
    label: &str,
) -> BrowserAction {
    let (_, texts, _) = render_formula_detail(ctx, state, renderer, style, size, vec![]);
    let pos = texts
        .iter()
        .find(|(text, _)| text == label)
        .unwrap_or_else(|| {
            panic!(
                "missing rendered label {label:?}; texts: {:?}",
                texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
            )
        })
        .1
        .center();
    let mut combined = BrowserAction::default();
    for events in click_events(pos) {
        let (action, _, _) = render_formula_detail(ctx, state, renderer, style, size, events);
        if action.load_input.is_some() {
            combined.load_input = action.load_input;
        }
        combined.close |= action.close;
        if action.formula_calculation.is_some() {
            combined.formula_calculation = action.formula_calculation;
        }
    }
    combined
}

#[test]
fn formula_workbench_renders_output_inputs_and_accessible_controls() {
    let dir = TestDir::new("workbench-ui");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let scheme = crate::app::scheme::scheme_by_id("high_contrast");
    crate::app::scheme::apply_visuals(&ctx, &scheme);
    let style = crate::app::scheme::math_style(&scheme, 1.0);
    let mut renderer = MathRenderer::new(&ctx);
    let mut state = BrowserState::new(dir.path());
    state.open_formulas();
    state.select_formula("mech-kinetic-energy");
    let size = egui::vec2(1280.0, 1400.0);
    let _ = render_formula_detail(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (_, texts, update) =
        render_formula_detail(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    for needle in [
        "Formula workbench",
        "Output: K [J]",
        "Substituted expression:",
        "1/2*m*v^2",
        "Ready: enter values and press Calculate.",
        "Calculate",
        "Insert into input",
        "m",
        "v",
        "mass",
        "speed",
        "[kg]",
        "[m/s]",
    ] {
        assert!(
            texts_contain(&texts, needle),
            "missing {needle:?}; texts: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        );
    }
    let update = update.expect("accesskit update");
    for expected in [
        "m (mass) value in kg",
        "v (speed) value in m/s",
        "Unit for m (mass)",
        "Unit for v (speed)",
        "Output unit for K (kinetic energy)",
    ] {
        let found = update.nodes.iter().any(|(_, node)| {
            matches!(
                node.role(),
                egui::accesskit::Role::TextInput | egui::accesskit::Role::ComboBox
            ) && node.label() == Some(expected)
        });
        assert!(found, "missing accessible control {expected:?}");
    }
    for label in ["Calculate", "Insert into input"] {
        let (_, node) = find_accesskit_row_node(&update, egui::accesskit::Role::Button, label);
        assert!(node.supports_action(egui::accesskit::Action::Focus));
        assert!(node.supports_action(egui::accesskit::Action::Click));
    }
}

#[test]
fn formula_workbench_calculate_and_insert_actions_use_substituted_expression() {
    let dir = TestDir::new("workbench-actions");
    let ctx = egui::Context::default();
    let scheme = crate::app::scheme::scheme_by_id("dark_laboratory");
    crate::app::scheme::apply_visuals(&ctx, &scheme);
    let style = crate::app::scheme::math_style(&scheme, 1.0);
    let mut renderer = MathRenderer::new(&ctx);
    let mut state = BrowserState::new(dir.path());
    state.open_formulas();
    state.select_formula("mech-kinetic-energy");
    let size = egui::vec2(900.0, 1800.0);
    let _ = render_formula_detail(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let session = state.formula_workbench.as_mut().expect("workbench session");
    session.state.inputs[0].value = "2".into();
    session.state.inputs[1].value = "3".into();
    let _ = render_formula_detail(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let action =
        click_formula_detail_text(&ctx, &mut state, &mut renderer, &style, size, "Calculate");
    let request = action
        .formula_calculation
        .expect("Calculate submits workbench request");
    assert_eq!(request.formula_id, "mech-kinetic-energy");
    assert!(request.input.contains("(2 kg)"), "{}", request.input);
    assert!(request.input.contains("(3 m/s)"), "{}", request.input);
    assert!(
        state.formula_workbench.as_ref().unwrap().state.status
            == crate::formulas::WorkbenchStatus::Pending
    );
    // Fake the routed completion and verify stale tokens are ignored.
    let stale = crate::formulas::WorkbenchStatus::Pending;
    let session = state.formula_workbench.as_mut().unwrap();
    let token = session.state.request_token;
    assert_eq!(session.state.status, stale);
    assert!(state.apply_formula_workbench_success(
        "mech-kinetic-energy",
        token,
        "9 J".to_string(),
        None
    ));
    assert!(!state.apply_formula_workbench_success(
        "mech-kinetic-energy",
        token.wrapping_sub(1),
        "stale".to_string(),
        None
    ));

    // Insert uses the same substituted expression and existing load/close path.
    let insert = click_formula_detail_text(
        &ctx,
        &mut state,
        &mut renderer,
        &style,
        size,
        "Insert into input",
    );
    assert!(insert.close);
    assert!(insert.formula_calculation.is_none());
    let inserted = insert.load_input.expect("inserted expression");
    assert!(inserted.contains("(2 kg)"), "{inserted}");
    assert!(inserted.contains("(3 m/s)"), "{inserted}");
    assert_eq!(
        state.formula_workbench.as_ref().unwrap().state.inputs[0].value,
        "2"
    );
}

#[test]
fn formula_workbench_reports_errors_inline_and_gates_unsupported_backend() {
    let dir = TestDir::new("workbench-errors");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let scheme = crate::app::scheme::scheme_by_id("light_laboratory");
    crate::app::scheme::apply_visuals(&ctx, &scheme);
    let style = crate::app::scheme::math_style(&scheme, 1.0);
    let mut renderer = MathRenderer::new(&ctx);
    let mut state = BrowserState::new(dir.path());
    state.open_formulas();
    state.select_formula("mech-kinetic-energy");
    let size = egui::vec2(900.0, 1800.0);
    let _ = render_formula_detail(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let session = state.formula_workbench.as_mut().unwrap();
    session.state.inputs[0].value = "2".into();
    session.state.inputs[1].value = "inf".into();
    let (_, texts, update) =
        render_formula_detail(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let action =
        click_formula_detail_text(&ctx, &mut state, &mut renderer, &style, size, "Calculate");
    assert!(action.formula_calculation.is_none());
    let (_, texts2, update2) =
        render_formula_detail(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let all = format!(
        "{}\n{}",
        texts2
            .iter()
            .map(|(t, _)| t.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        texts
            .iter()
            .map(|(t, _)| t.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert!(all.contains("Error:"), "{all}");
    assert!(all.to_ascii_lowercase().contains("finite"), "{all}");
    assert!(all.contains("v"), "{all}");
    let session = state.formula_workbench.as_ref().unwrap();
    assert_eq!(session.state.inputs[0].value, "2");
    assert_eq!(session.state.inputs[1].value, "inf");
    let update = update2.or(update).expect("accesskit update");
    assert!(update.nodes.iter().any(|(_, node)| {
        node.role() == egui::accesskit::Role::Status
            && node.label().is_some_and(|label| label.contains("Error:"))
    }));

    // SymPy has no units/conversions: explain and point to Settings, disable Calculate.
    state.set_active_backend(crate::cas::BackendId::SymPy);
    let _ = render_formula_detail(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let (_, texts, update) =
        render_formula_detail(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    let joined = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        joined.contains("Unit conversion unavailable in SymPy"),
        "{joined}"
    );
    assert!(joined.contains("Settings"), "{joined}");
    let update = update.expect("accesskit update");
    let (_, calculate) =
        find_accesskit_row_node(&update, egui::accesskit::Role::Button, "Calculate");
    assert!(calculate.is_disabled(), "Calculate must be disabled");
}

#[test]
fn formula_workbench_wraps_at_narrow_browser_sizes_across_schemes() {
    let dir = TestDir::new("workbench-narrow");
    for scheme_id in ["light_laboratory", "dark_laboratory", "high_contrast"] {
        for (size, detail_width) in [
            (egui::vec2(1280.0, 800.0), 620.0_f32),
            (egui::vec2(720.0, 440.0), 210.0_f32),
        ] {
            let ctx = egui::Context::default();
            let scheme = crate::app::scheme::scheme_by_id(scheme_id);
            crate::app::scheme::apply_visuals(&ctx, &scheme);
            let style = crate::app::scheme::math_style(&scheme, 1.0);
            let mut renderer = MathRenderer::new(&ctx);
            let mut state = BrowserState::new(dir.path());
            state.open_formulas();
            state.select_formula("em-coulomb-force");
            let mut seen = Vec::new();
            for time in [0.0, 0.25, 0.5] {
                let mut input = constants_browser_input(size, vec![]);
                input.time = Some(time);
                let output = ctx.run_ui(input, |ui| {
                    let _ = browser_window_ui(ui.ctx(), &mut state, &mut renderer, &style);
                });
                seen = rendered_texts(&output);
                output.drop_without_applying_deltas();
            }
            let _ = seen;
            let mut detail_action = BrowserAction::default();
            let mut detail_texts = Vec::new();
            for time in [0.0, 0.25] {
                let output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(detail_width + 24.0, 1800.0),
                        )),
                        time: Some(time),
                        ..Default::default()
                    },
                    |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt(("workbench-narrow-detail", scheme_id))
                            .show(ui, |ui| {
                                ui.set_width(detail_width);
                                formula_detail_ui(
                                    ui,
                                    &mut state,
                                    &mut renderer,
                                    &style,
                                    &mut detail_action,
                                );
                            });
                    },
                );
                detail_texts = rendered_texts(&output);
                output.drop_without_applying_deltas();
            }
            for needle in ["Formula workbench", "Calculate", "Insert into input"] {
                assert!(
                    texts_contain(&detail_texts, needle),
                    "{scheme_id} detail width {detail_width}: missing {needle:?}"
                );
            }
            let right_edge = detail_width + 24.0 + 1.0;
            for (text, rect) in &detail_texts {
                if text.is_empty() || !rect.max.x.is_finite() {
                    continue;
                }
                assert!(
                    rect.max.x <= right_edge,
                    "{scheme_id} width {detail_width}: text {text:?} rect {rect:?} overflowed horizontal edge {right_edge}"
                );
            }
        }
    }
}

#[test]
fn formula_workbench_reselect_same_formula_rejects_old_in_flight_token() {
    let dir = TestDir::new("workbench-reselect-token");
    let ctx = egui::Context::default();
    let scheme = crate::app::scheme::scheme_by_id("dark_laboratory");
    crate::app::scheme::apply_visuals(&ctx, &scheme);
    let style = crate::app::scheme::math_style(&scheme, 1.0);
    let mut renderer = MathRenderer::new(&ctx);
    let mut state = BrowserState::new(dir.path());
    state.open_formulas();
    state.select_formula("mech-kinetic-energy");
    let size = egui::vec2(900.0, 1800.0);
    let _ = render_formula_detail(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    {
        let session = state.formula_workbench.as_mut().expect("session");
        session.state.inputs[0].value = "2".into();
        session.state.inputs[1].value = "3".into();
    }
    let action =
        click_formula_detail_text(&ctx, &mut state, &mut renderer, &style, size, "Calculate");
    let old = action
        .formula_calculation
        .expect("first calculate submits request");
    assert!(state.formula_workbench.is_some());

    assert!(state.select_formula("mech-kinetic-energy"));
    assert!(state.formula_workbench.is_none());
    let _ = render_formula_detail(&ctx, &mut state, &mut renderer, &style, size, vec![]);
    assert!(
        !state.apply_formula_workbench_success(
            "mech-kinetic-energy",
            old.token,
            "stale".to_string(),
            None
        ),
        "old success must be rejected after reselecting the same formula"
    );
    assert!(
        !state.apply_formula_workbench_error("mech-kinetic-energy", old.token, "stale".to_string()),
        "old error must be rejected after reselecting the same formula"
    );

    {
        let session = state.formula_workbench.as_mut().expect("new session");
        session.state.inputs[0].value = "2".into();
        session.state.inputs[1].value = "3".into();
    }
    let new_action =
        click_formula_detail_text(&ctx, &mut state, &mut renderer, &style, size, "Calculate");
    let new = new_action
        .formula_calculation
        .expect("second calculate submits request");
    assert!(
        new.token > old.token,
        "new token {} must exceed old token {}",
        new.token,
        old.token
    );
}
