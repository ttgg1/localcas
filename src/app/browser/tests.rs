use super::*;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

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
