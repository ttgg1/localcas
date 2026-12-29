use super::*;
use crate::sage::ErrorInfo;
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
            "localcas-test-{}-{}-{}",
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

fn value_entry(id: u64, text: &str) -> HistoryEntry {
    HistoryEntry {
        id,
        backend: crate::cas::BackendId::Sage,
        input: format!("input {id}"),
        latex: None,
        sage_display: format!("sage_display {id}"),
        kind: CalculationKind::Expression,
        outcome: Outcome::Value {
            latex: None,
            text: text.to_string(),
            stdout: String::new(),
        },
        created_at_secs: id,
    }
}

fn pending_entry(id: u64) -> HistoryEntry {
    HistoryEntry {
        outcome: Outcome::Pending,
        ..value_entry(id, "")
    }
}

#[test]
fn selected_entry_falls_back_to_latest() {
    let empty = Session::new(Vec::new());
    assert!(selected_entry(&empty).is_none());

    let mut session = Session::new(vec![value_entry(1, "a"), value_entry(2, "b")]);
    assert_eq!(selected_entry(&session).map(|entry| entry.id), Some(2));

    session.select(Some(1));
    assert_eq!(selected_entry(&session).map(|entry| entry.id), Some(1));

    session.select(Some(99));
    assert_eq!(selected_entry(&session).map(|entry| entry.id), Some(2));

    session.select(None);
    assert_eq!(selected_entry(&session).map(|entry| entry.id), Some(2));

    session.select(Some(2));
    assert_eq!(selected_entry(&session).map(|entry| entry.id), Some(2));
}

#[test]
fn copy_helpers_and_status_labels_cover_outcomes() {
    assert_eq!(copy_latex_text(Some(r"\frac{1}{2}"), "1/2"), r"\frac{1}{2}");
    assert_eq!(copy_latex_text(Some(""), "1/2"), "1/2");
    assert_eq!(copy_latex_text(None, "1/2"), "1/2");

    assert_eq!(copy_plain_text(Some(r"x^2"), "x^2", "out"), "x^2");
    assert_eq!(copy_plain_text(Some(r"x^2"), "  ", "out"), r"x^2");
    assert_eq!(copy_plain_text(None, "", "out"), "out");
    assert_eq!(copy_plain_text(None, "", ""), "");

    assert_eq!(outcome_status_label(&Outcome::Pending), "Pending");
    assert_eq!(
        outcome_status_label(&Outcome::Value {
            latex: None,
            text: String::new(),
            stdout: String::new(),
        }),
        "Result"
    );
    assert_eq!(
        outcome_status_label(&Outcome::Plot {
            image_path: PathBuf::from("plot.png"),
            background: default_plot_background(),
        }),
        "Plot"
    );
    assert_eq!(
        outcome_status_label(&Outcome::Error {
            message: "boom".to_string(),
        }),
        "Error"
    );
    assert_eq!(outcome_status_label(&Outcome::Cancelled), "Cancelled");
}

#[test]
fn settings_roundtrip_defaults_and_corrupt() {
    let root = TestDir::new("settings");
    let missing = root.path().join("missing");

    assert_eq!(
        Settings::default(),
        Settings {
            layout: LayoutMode::Rail,
            color_scheme: "dark_laboratory".to_string(),
            backend: crate::cas::BackendId::Sage,
            backend_overrides: std::collections::BTreeMap::new(),
            sage_python: None,
            sympy_python: None,
            maxima_path: None,
            qalc_path: None,
            gp_path: None,
            pandoc: None,
            tour_completed: false,
            export_format: ExportFormat::Pdf,
            export_typst_template: None,
            export_latex_preamble: None,
            export_clean: false,
        }
    );
    assert_eq!(load_settings(&missing), Settings::default());

    let dir = root.path().join("nested").join("settings");
    let settings = Settings {
        layout: LayoutMode::Desk,
        color_scheme: "nord".to_string(),
        backend: crate::cas::BackendId::Sage,
        backend_overrides: std::collections::BTreeMap::new(),
        sage_python: Some("/usr/bin/python".to_string()),
        sympy_python: None,
        maxima_path: None,
        qalc_path: None,
        gp_path: None,
        pandoc: None,
        tour_completed: false,
        export_format: ExportFormat::Typst,
        export_typst_template: Some("// custom".to_string()),
        export_latex_preamble: Some("\\documentclass{article}".to_string()),
        export_clean: true,
    };
    save_settings(&dir, &settings).unwrap();
    assert!(dir.join("settings.json").exists());
    assert_eq!(load_settings(&dir), settings.clone().sanitized());

    fs::write(dir.join("settings.json"), "not json").unwrap();
    assert_eq!(load_settings(&dir), Settings::default());
}

#[test]
fn settings_color_scheme_defaults_roundtrip_and_unknown_fallback() {
    use crate::app::scheme::{default_scheme, plot_style};

    assert_eq!(Settings::default().color_scheme, "dark_laboratory");
    assert_eq!(
        Settings::default().color_scheme,
        default_scheme().id.to_string()
    );

    let root = TestDir::new("scheme-settings");
    let dir = root.path().join("dir");
    fs::create_dir_all(&dir).unwrap();

    // Old settings JSON without the field loads the default scheme.
    fs::write(
        dir.join("settings.json"),
        r#"{"layout":"Desk","sage_python":null}"#,
    )
    .unwrap();
    let loaded = load_settings(&dir);
    assert_eq!(loaded.layout, LayoutMode::Desk);
    assert_eq!(loaded.color_scheme, "dark_laboratory");

    // Known scheme persists across save/load.
    let settings = Settings {
        layout: LayoutMode::Rail,
        color_scheme: "tokyo_night".to_string(),
        backend: crate::cas::BackendId::Sage,
        backend_overrides: std::collections::BTreeMap::new(),
        sage_python: None,
        sympy_python: None,
        maxima_path: None,
        qalc_path: None,
        gp_path: None,
        pandoc: None,
        tour_completed: false,
        export_format: ExportFormat::Pdf,
        export_typst_template: None,
        export_latex_preamble: None,
        export_clean: false,
    };
    save_settings(&dir, &settings).unwrap();
    assert_eq!(load_settings(&dir), settings.clone().sanitized());

    // Unknown id falls back to the dark default on load and apply.
    fs::write(
        dir.join("settings.json"),
        r#"{"layout":"Rail","color_scheme":"neon_unknown","sage_python":null}"#,
    )
    .unwrap();
    let loaded = load_settings(&dir);
    assert_eq!(loaded.color_scheme, "dark_laboratory");

    // Settings::sanitized canonicalizes too, for arbitrary in-memory ids.
    let mut unknown = Settings {
        color_scheme: "nope".to_string(),
        ..Settings::default()
    };
    unknown = unknown.sanitized();
    assert_eq!(unknown.color_scheme, "dark_laboratory");

    let _ = plot_style(&default_scheme());
}

#[test]
fn settings_pandoc_defaults_roundtrips_and_legacy_missing() {
    assert_eq!(Settings::default().pandoc, None);

    let root = TestDir::new("pandoc-settings");
    let dir = root.path().join("dir");
    fs::create_dir_all(&dir).unwrap();

    // Old settings JSON without the field loads None.
    fs::write(
        dir.join("settings.json"),
        r#"{"layout":"Desk","color_scheme":"nord","sage_python":null}"#,
    )
    .unwrap();
    let legacy = load_settings(&dir);
    assert_eq!(legacy.layout, LayoutMode::Desk);
    assert_eq!(legacy.color_scheme, "nord");
    assert_eq!(legacy.pandoc, None);

    // Some path round-trips through save/load.
    let with_override = Settings {
        layout: LayoutMode::Rail,
        color_scheme: "dark_laboratory".to_string(),
        backend: crate::cas::BackendId::Sage,
        backend_overrides: std::collections::BTreeMap::new(),
        sage_python: Some("/usr/bin/python".to_string()),
        sympy_python: None,
        maxima_path: None,
        qalc_path: None,
        gp_path: None,
        pandoc: Some("/usr/bin/pandoc".to_string()),
        tour_completed: false,
        export_format: ExportFormat::Pdf,
        export_typst_template: None,
        export_latex_preamble: None,
        export_clean: false,
    };
    save_settings(&dir, &with_override).unwrap();
    let saved_json = fs::read_to_string(dir.join("settings.json")).unwrap();
    let saved_value: serde_json::Value = serde_json::from_str(&saved_json).unwrap();
    assert_eq!(saved_value["pandoc"], "/usr/bin/pandoc");
    assert_eq!(load_settings(&dir), with_override.clone().sanitized());

    // None round-trips too, including clearing a previous override.
    let no_override = Settings {
        pandoc: None,
        ..with_override
    };
    save_settings(&dir, &no_override).unwrap();
    assert_eq!(load_settings(&dir).pandoc, None);

    // Sanitization leaves the override intact.
    let cleared = Settings {
        pandoc: Some("/opt/pandoc".to_string()),
        color_scheme: "unknown".to_string(),
        ..Settings::default()
    }
    .sanitized();
    assert_eq!(cleared.pandoc.as_deref(), Some("/opt/pandoc"));
    assert_eq!(cleared.color_scheme, "dark_laboratory");
}

#[test]
fn settings_tour_completed_defaults_legacy_and_roundtrip() {
    assert!(!Settings::default().tour_completed);

    let root = TestDir::new("tour-settings");
    let dir = root.path().join("dir");
    fs::create_dir_all(&dir).unwrap();

    // Legacy settings JSON without tour_completed means false (first run).
    fs::write(
        dir.join("settings.json"),
        r#"{"layout":"Desk","color_scheme":"nord","sage_python":null,"pandoc":null}"#,
    )
    .unwrap();
    let legacy = load_settings(&dir);
    assert_eq!(legacy.layout, LayoutMode::Desk);
    assert_eq!(legacy.color_scheme, "nord");
    assert!(!legacy.tour_completed);

    // true round-trips through save/load and survives sanitization.
    let completed = Settings {
        layout: LayoutMode::Rail,
        color_scheme: "dark_laboratory".to_string(),
        backend: crate::cas::BackendId::Sage,
        backend_overrides: std::collections::BTreeMap::new(),
        sage_python: None,
        sympy_python: None,
        maxima_path: None,
        qalc_path: None,
        gp_path: None,
        pandoc: None,
        tour_completed: true,
        export_format: ExportFormat::Pdf,
        export_typst_template: None,
        export_latex_preamble: None,
        export_clean: false,
    };
    save_settings(&dir, &completed).unwrap();
    let saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(dir.join("settings.json")).unwrap()).unwrap();
    assert_eq!(saved["tour_completed"], true);
    assert_eq!(load_settings(&dir), completed);
    assert!(completed.clone().sanitized().tour_completed);

    // false round-trips too.
    let reset = Settings {
        tour_completed: false,
        ..completed
    };
    save_settings(&dir, &reset).unwrap();
    assert!(!load_settings(&dir).tour_completed);
}

#[test]
fn settings_export_defaults_legacy_and_roundtrip() {
    let defaults = Settings::default();
    assert_eq!(defaults.export_format, ExportFormat::Pdf);
    assert_eq!(defaults.export_typst_template, None);
    assert_eq!(defaults.export_latex_preamble, None);
    assert!(!defaults.export_clean);

    let root = TestDir::new("export-settings");
    let dir = root.path().join("dir");
    fs::create_dir_all(&dir).unwrap();

    // Legacy settings JSON without export fields migrates to PDF defaults.
    fs::write(
        dir.join("settings.json"),
        r#"{"layout":"Desk","color_scheme":"nord","sage_python":null,"pandoc":null,"tour_completed":true}"#,
    )
    .unwrap();
    let legacy = load_settings(&dir);
    assert_eq!(legacy.layout, LayoutMode::Desk);
    assert_eq!(legacy.color_scheme, "nord");
    assert!(legacy.tour_completed);
    assert_eq!(legacy.export_format, ExportFormat::Pdf);
    assert_eq!(legacy.export_typst_template, None);
    assert_eq!(legacy.export_latex_preamble, None);
    assert!(!legacy.export_clean);

    for (format, serialized) in [
        (ExportFormat::Pdf, "Pdf"),
        (ExportFormat::Typst, "Typst"),
        (ExportFormat::Latex, "Latex"),
    ] {
        let settings = Settings {
            layout: LayoutMode::Rail,
            color_scheme: "dark_laboratory".to_string(),
            backend: crate::cas::BackendId::Sage,
            backend_overrides: std::collections::BTreeMap::new(),
            sage_python: None,
            sympy_python: None,
            maxima_path: None,
            qalc_path: None,
            gp_path: None,
            pandoc: Some("/usr/bin/pandoc".to_string()),
            tour_completed: true,
            export_format: format,
            export_typst_template: Some("// my template\n// LOCALCAS_HISTORY_BODY".to_string()),
            export_latex_preamble: Some("\\documentclass{article}".to_string()),
            export_clean: true,
        };
        save_settings(&dir, &settings).unwrap();
        let saved: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(dir.join("settings.json")).unwrap()).unwrap();
        assert_eq!(saved["export_format"], serialized);
        assert_eq!(
            saved["export_typst_template"],
            "// my template\n// LOCALCAS_HISTORY_BODY"
        );
        assert_eq!(saved["export_latex_preamble"], "\\documentclass{article}");
        assert_eq!(saved["export_clean"], true);
        assert_eq!(load_settings(&dir), settings.clone().sanitized());
        assert!(load_settings(&dir).export_clean);
        assert_eq!(
            load_settings(&dir).pandoc.as_deref(),
            Some("/usr/bin/pandoc")
        );
    }

    // Clearing export overrides writes null/absent fields and reloads as None.
    let cleared = Settings {
        export_typst_template: None,
        export_latex_preamble: None,
        ..Settings::default()
    };
    save_settings(&dir, &cleared).unwrap();
    assert_eq!(load_settings(&dir).export_typst_template, None);
    assert_eq!(load_settings(&dir).export_latex_preamble, None);
    assert!(!load_settings(&dir).export_clean);

    // Clean-export false round-trips too.
    let clean_false = Settings {
        export_clean: false,
        ..Settings::default()
    };
    save_settings(&dir, &clean_false).unwrap();
    assert!(!load_settings(&dir).export_clean);
}

#[test]
fn plot_outcome_background_defaults_and_roundtrips() {
    use crate::app::scheme::{default_scheme, plot_style};

    let default_background = plot_style(&default_scheme()).background;
    let legacy: Outcome = serde_json::from_str(r#"{"Plot":{"image_path":"plots/1.png"}}"#).unwrap();
    assert_eq!(
        legacy,
        Outcome::Plot {
            image_path: PathBuf::from("plots/1.png"),
            background: default_background,
        }
    );

    let styled = Outcome::Plot {
        image_path: PathBuf::from("plots/2.png"),
        background: [1, 2, 3],
    };
    let json = serde_json::to_string(&styled).unwrap();
    let parsed: Outcome = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed, styled);
    assert!(json.contains("\"background\":[1,2,3]"));
}

#[test]
fn session_prunes_in_memory_entries_to_cap_and_keeps_selection_sensible() {
    let compiled = crate::mathlang::compile("sin(x)").unwrap();

    let mut session = Session::new(Vec::new());
    for id in 0..205u64 {
        session.push_pending(id, format!("sin(x) # {id}"), &compiled);
        session.complete(
            id,
            Outcome::Value {
                latex: None,
                text: id.to_string(),
                stdout: String::new(),
            },
        );
    }
    assert_eq!(session.entries.len(), HISTORY_CAP);
    assert_eq!(session.entries.first().unwrap().id, 5);
    assert_eq!(session.entries.last().unwrap().id, 204);
    assert_eq!(session.selected, Some(204));

    // Loading oversized history also prunes in memory (not only on save).
    let oversized: Vec<_> = (0..205).map(|id| value_entry(id, "v")).collect();
    let loaded = Session::new(oversized);
    assert_eq!(loaded.entries.len(), HISTORY_CAP);
    assert_eq!(loaded.entries.first().unwrap().id, 5);

    // If the selected entry gets dropped by pruning, selection falls back
    // to the newest remaining entry.
    let entries: Vec<_> = (0..HISTORY_CAP as u64)
        .map(|id| value_entry(id, "v"))
        .collect();
    let mut session = Session::new(entries);
    session.entries.push(value_entry(999, "new"));
    session.select(Some(0));
    session.prune_to_cap();
    assert_eq!(session.entries.len(), HISTORY_CAP);
    assert_eq!(session.selected, Some(999));
    assert_eq!(session.entries.last().unwrap().id, 999);
}

#[test]
fn history_roundtrip_cap_and_filters_pending() {
    let root = TestDir::new("history");
    let missing = root.path().join("missing");
    assert!(load_history(&missing).is_empty());

    let dir = root.path().join("nested");
    let entries: Vec<HistoryEntry> = (0..205)
        .map(|id| value_entry(id, &format!("r{id}")))
        .collect();
    save_history(&dir, &entries).unwrap();
    let loaded = load_history(&dir);
    assert_eq!(loaded.len(), HISTORY_CAP);
    assert_eq!(loaded, entries[5..].to_vec());
    assert_eq!(loaded.first().unwrap().id, 5);
    assert_eq!(loaded.last().unwrap().id, 204);

    let with_pending = vec![
        value_entry(1, "one"),
        pending_entry(2),
        HistoryEntry {
            outcome: Outcome::Cancelled,
            ..value_entry(3, "three")
        },
    ];
    save_history(&dir, &with_pending).unwrap();
    let loaded = load_history(&dir);
    assert_eq!(loaded.iter().map(|e| e.id).collect::<Vec<_>>(), vec![1, 3]);
    assert!(loaded.iter().all(|e| e.outcome != Outcome::Pending));

    fs::write(dir.join("history.json"), "{ definitely not json").unwrap();
    assert!(load_history(&dir).is_empty());
}

#[test]
fn session_transitions_and_outcome_mapping() {
    let compiled = crate::mathlang::compile("sin(x)").unwrap();

    let mut session = Session::new(Vec::new());
    assert_eq!(session.next_id, 0);
    assert_eq!(session.selected, None);

    session.push_pending(0, "sin(x)".to_string(), &compiled);
    assert_eq!(session.entries.len(), 1);
    let first = &session.entries[0];
    assert_eq!(first.id, 0);
    assert_eq!(first.input, "sin(x)");
    assert_eq!(first.latex, compiled.latex);
    assert_eq!(first.sage_display, compiled.sage_display);
    assert_eq!(first.kind, compiled.kind);
    assert_eq!(first.outcome, Outcome::Pending);
    assert!(first.created_at_secs > 0);
    assert_eq!(session.selected, Some(0));
    assert_eq!(session.next_id, 1);

    session.push_pending(5, "sin(x)".to_string(), &compiled);
    assert_eq!(session.next_id, 6);
    assert_eq!(session.selected, Some(5));
    assert_eq!(session.entries[1].outcome, Outcome::Pending);

    // Completing another entry leaves selection pointing elsewhere and leaves
    // other entries untouched.
    session.select(Some(0));
    let completed = Outcome::Value {
        latex: Some("x".to_string()),
        text: "1".to_string(),
        stdout: "out".to_string(),
    };
    session.complete(5, completed.clone());
    assert_eq!(session.entries[1].outcome, completed);
    assert_eq!(session.entries[0].outcome, Outcome::Pending);
    assert_eq!(session.selected, Some(0));

    session.cancel(0);
    assert_eq!(session.entries[0].outcome, Outcome::Cancelled);
    assert_eq!(session.entries[1].outcome, completed);
    assert_eq!(session.selected, Some(0));

    session.select(None);
    assert_eq!(session.selected, None);

    // history_for_save excludes Pending entries and preserves order.
    session.push_pending(6, "sin(x)".to_string(), &compiled);
    let saved = session.history_for_save();
    assert_eq!(saved.iter().map(|e| e.id).collect::<Vec<_>>(), vec![0, 5]);
    assert!(saved.iter().all(|e| e.outcome != Outcome::Pending));

    // Loading existing entries advances next_id past the max id.
    let restored = Session::new(vec![value_entry(3, "a"), value_entry(7, "b")]);
    assert_eq!(restored.next_id, 8);
    assert_eq!(restored.selected, None);

    // outcome_from_result mappings.
    let ok_result =
        |latex: Option<&str>, text: Option<&str>, image_path: Option<&str>| BridgeResult {
            ok: true,
            latex: latex.map(str::to_string),
            text: text.map(str::to_string),
            stdout: "out".to_string(),
            stderr: String::new(),
            image_path: image_path.map(str::to_string),
            plot_data: None,
            inspect_data: None,
            error: None,
        };

    assert_eq!(
        outcome_from_result(
            &CalculationKind::Plot,
            Ok(ok_result(Some("plot"), Some("text"), Some("plots/7.png")))
        ),
        Outcome::Plot {
            image_path: PathBuf::from("plots/7.png"),
            background: default_plot_background(),
        }
    );
    assert_eq!(
        outcome_from_result_with_background(
            &CalculationKind::Plot,
            Ok(ok_result(Some("plot"), Some("text"), Some("plots/8.png"))),
            [10, 20, 30],
        ),
        Outcome::Plot {
            image_path: PathBuf::from("plots/8.png"),
            background: [10, 20, 30],
        }
    );

    // Plot without a path falls back to a normal Value outcome.
    assert_eq!(
        outcome_from_result(
            &CalculationKind::Plot,
            Ok(ok_result(None, Some("fallback"), None))
        ),
        Outcome::Value {
            latex: None,
            text: "fallback".to_string(),
            stdout: "out".to_string(),
        }
    );

    assert_eq!(
        outcome_from_result(
            &CalculationKind::Expression,
            Ok(ok_result(Some(r"\sin\left(x\right)"), Some("sin(x)"), None))
        ),
        Outcome::Value {
            latex: Some(r"\sin\left(x\right)".to_string()),
            text: "sin(x)".to_string(),
            stdout: "out".to_string(),
        }
    );

    // Missing text falls back to an empty string.
    assert_eq!(
        outcome_from_result(
            &CalculationKind::Expression,
            Ok(ok_result(None, None, None))
        ),
        Outcome::Value {
            latex: None,
            text: String::new(),
            stdout: "out".to_string(),
        }
    );

    let mut error_result = ok_result(None, None, None);
    error_result.ok = false;
    error_result.error = Some(ErrorInfo {
        kind: "sage".to_string(),
        message: "boom".to_string(),
    });
    assert_eq!(
        outcome_from_result(&CalculationKind::Expression, Ok(error_result)),
        Outcome::Error {
            message: "boom".to_string()
        }
    );

    let mut bare_error = ok_result(None, None, None);
    bare_error.ok = false;
    assert_eq!(
        outcome_from_result(&CalculationKind::Expression, Ok(bare_error)),
        Outcome::Error {
            message: "Sage error".to_string()
        }
    );

    assert_eq!(
        outcome_from_result(&CalculationKind::Expression, Err("died".to_string())),
        Outcome::Error {
            message: "died".to_string()
        }
    );
}

#[test]
fn settings_backend_defaults_legacy_and_roundtrip() {
    use crate::cas::BackendId;

    let defaults = Settings::default();
    assert_eq!(defaults.backend, BackendId::Sage);
    assert_eq!(defaults.sympy_python, None);

    let root = TestDir::new("backend-settings");
    let dir = root.path().join("dir");
    fs::create_dir_all(&dir).unwrap();

    // Legacy settings JSON without backend/sympy_python loads Sage defaults.
    fs::write(
        dir.join("settings.json"),
        r#"{"layout":"Desk","color_scheme":"nord","sage_python":"/usr/bin/python","pandoc":null,"tour_completed":true}"#,
    )
    .unwrap();
    let legacy = load_settings(&dir);
    assert_eq!(legacy.layout, LayoutMode::Desk);
    assert_eq!(legacy.color_scheme, "nord");
    assert_eq!(legacy.backend, BackendId::Sage);
    assert_eq!(legacy.sage_python.as_deref(), Some("/usr/bin/python"));
    assert_eq!(legacy.sympy_python, None);
    assert_eq!(
        legacy.effective_override("sage_python").as_deref(),
        Some("/usr/bin/python")
    );
    assert_eq!(
        legacy
            .backend_overrides
            .get("sage_python")
            .map(String::as_str),
        Some("/usr/bin/python")
    );
    assert!(legacy.tour_completed);

    // Unknown backend ids fall back to Sage without discarding other settings.
    fs::write(
        dir.join("settings.json"),
        r#"{"layout":"Desk","color_scheme":"nord","backend":"mystery","sage_python":null}"#,
    )
    .unwrap();
    let unknown = load_settings(&dir);
    assert_eq!(unknown.layout, LayoutMode::Desk);
    assert_eq!(unknown.backend, BackendId::custom("mystery").unwrap());

    // SymPy selection and both interpreter overrides persist.
    let settings = Settings {
        layout: LayoutMode::Rail,
        color_scheme: "dark_laboratory".to_string(),
        backend: BackendId::SymPy,
        backend_overrides: std::collections::BTreeMap::new(),
        sage_python: Some("/opt/sage-python".to_string()),
        sympy_python: Some("/opt/sympy-python".to_string()),
        maxima_path: None,
        qalc_path: None,
        gp_path: None,
        pandoc: None,
        tour_completed: false,
        export_format: ExportFormat::Pdf,
        export_typst_template: None,
        export_latex_preamble: None,
        export_clean: false,
    };
    save_settings(&dir, &settings).unwrap();
    let saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(dir.join("settings.json")).unwrap()).unwrap();
    assert_eq!(saved["backend"], "sympy");
    assert_eq!(saved["sympy_python"], "/opt/sympy-python");
    assert_eq!(saved["sage_python"], "/opt/sage-python");
    assert_eq!(load_settings(&dir), settings.clone().sanitized());
    assert_eq!(settings.clone().sanitized().backend, BackendId::SymPy);
    assert_eq!(
        settings.clone().sanitized().sympy_python.as_deref(),
        Some("/opt/sympy-python")
    );
    let blank = Settings {
        sage_python: Some("   ".to_string()),
        sympy_python: Some("  /opt/python  ".to_string()),
        maxima_path: None,
        qalc_path: None,
        gp_path: None,
        ..Settings::default()
    }
    .sanitized();
    assert_eq!(blank.sage_python, None);
    assert_eq!(blank.sympy_python.as_deref(), Some("/opt/python"));
}

#[test]
fn history_entry_backend_defaults_legacy_and_session_provenance() {
    use crate::cas::BackendId;

    let root = TestDir::new("backend-history");
    let dir = root.path().join("dir");
    fs::create_dir_all(&dir).unwrap();

    // Legacy history JSON without `backend` defaults entries to SageMath.
    fs::write(
        dir.join("history.json"),
        r#"{"entries":[{"id":1,"input":"sin(x)","latex":null,"sage_display":"sin(x)","kind":"Expression","outcome":{"Value":{"latex":null,"text":"sin(x)","stdout":""}},"created_at_secs":1}]}"#,
    )
    .unwrap();
    let legacy = load_history(&dir);
    assert_eq!(legacy.len(), 1);
    assert_eq!(legacy[0].backend, BackendId::Sage);

    let compiled = crate::mathlang::compile("x^2").unwrap();
    let mut session = Session::new(Vec::new());
    session.push_pending_for_backend(0, "x^2".to_string(), &compiled, BackendId::SymPy);
    assert_eq!(session.entries[0].backend, BackendId::SymPy);
    session.complete(
        0,
        Outcome::Value {
            latex: None,
            text: "x**2".to_string(),
            stdout: String::new(),
        },
    );
    session.push_pending_for_backend(1, "x + 1".to_string(), &compiled, BackendId::Sage);
    session.select(Some(1));
    assert!(session.cancel_pending());
    assert_eq!(
        session.entries[0].outcome,
        Outcome::Value {
            latex: None,
            text: "x**2".to_string(),
            stdout: String::new(),
        }
    );
    assert_eq!(session.entries[1].outcome, Outcome::Cancelled);
    assert_eq!(session.selected, Some(1));
    assert_eq!(session.entries[0].backend, BackendId::SymPy);
    assert_eq!(session.entries[1].backend, BackendId::Sage);
    assert!(!session.cancel_pending());

    // Saving and reloading preserves per-entry backend provenance.
    save_history(&dir, &session.entries).unwrap();
    let reloaded = load_history(&dir);
    assert_eq!(reloaded[0].backend, BackendId::SymPy);
    assert_eq!(reloaded[1].backend, BackendId::Sage);

    // Bare worker errors name the producing backend.
    let bare_error = BridgeResult {
        ok: false,
        latex: None,
        text: None,
        stdout: String::new(),
        stderr: String::new(),
        image_path: None,
        plot_data: None,
        inspect_data: None,
        error: None,
    };
    assert_eq!(
        outcome_from_result_for_backend(
            &CalculationKind::Expression,
            Ok(bare_error),
            [0, 0, 0],
            BackendId::SymPy
        ),
        Outcome::Error {
            message: "SymPy error".to_string()
        }
    );
    assert_eq!(
        outcome_from_result(&CalculationKind::Expression, Err("died".to_string())),
        Outcome::Error {
            message: "died".to_string()
        }
    );
}

#[test]
fn maxima_path_settings_and_history_backend_fallback_are_permissive() {
    use crate::cas::BackendId;

    let root = TestDir::new("maxima-settings-history");
    let dir = root.path().join("dir");
    fs::create_dir_all(&dir).unwrap();

    let settings = Settings {
        backend: BackendId::Maxima,
        backend_overrides: std::collections::BTreeMap::new(),
        maxima_path: Some("/opt/maxima/bin/maxima".to_string()),
        qalc_path: None,
        gp_path: None,
        ..Settings::default()
    };
    save_settings(&dir, &settings).unwrap();
    let saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(dir.join("settings.json")).unwrap()).unwrap();
    assert_eq!(saved["backend"], "maxima");
    assert_eq!(saved["maxima_path"], "/opt/maxima/bin/maxima");
    assert_eq!(load_settings(&dir), settings.clone().sanitized());

    let blank = Settings {
        maxima_path: Some("   ".to_string()),
        qalc_path: None,
        gp_path: None,
        ..Settings::default()
    }
    .sanitized();
    assert_eq!(blank.maxima_path, None);
    let trimmed = Settings {
        maxima_path: Some("  /usr/bin/maxima  ".to_string()),
        qalc_path: None,
        gp_path: None,
        ..Settings::default()
    }
    .sanitized();
    assert_eq!(trimmed.maxima_path.as_deref(), Some("/usr/bin/maxima"));

    fs::write(
        dir.join("history.json"),
        r#"{"entries":[{"id":1,"backend":"mystery","input":"1+1","latex":null,"sage_display":"2","kind":"Expression","outcome":{"Value":{"latex":null,"text":"2","stdout":""}},"created_at_secs":1}]}"#,
    )
    .unwrap();
    let legacy = load_history(&dir);
    assert_eq!(legacy.len(), 1);
    assert_eq!(legacy[0].backend, BackendId::custom("mystery").unwrap());

    fs::write(
        dir.join("history.json"),
        r#"{"entries":[{"id":1,"backend":"maxima","input":"1+1","latex":null,"sage_display":"2","kind":"Expression","outcome":{"Value":{"latex":null,"text":"2","stdout":""}},"created_at_secs":1}]}"#,
    )
    .unwrap();
    let maxima_history = load_history(&dir);
    assert_eq!(maxima_history.len(), 1);
    assert_eq!(maxima_history[0].backend, BackendId::Maxima);

    let bare_error = BridgeResult {
        ok: false,
        latex: None,
        text: None,
        stdout: String::new(),
        stderr: String::new(),
        image_path: None,
        plot_data: None,
        inspect_data: None,
        error: None,
    };
    assert_eq!(
        outcome_from_result_for_backend(
            &CalculationKind::Expression,
            Ok(bare_error),
            [0, 0, 0],
            BackendId::Maxima
        ),
        Outcome::Error {
            message: "Maxima error".to_string()
        }
    );
}

#[test]
fn qalculate_path_settings_backend_deserialization_and_error_label() {
    use crate::cas::BackendId;

    let root = TestDir::new("qalculate-settings-history");
    let dir = root.path().join("dir");
    fs::create_dir_all(&dir).unwrap();

    let settings = Settings {
        backend: BackendId::Qalculate,
        backend_overrides: std::collections::BTreeMap::new(),
        qalc_path: Some("/usr/bin/qalc".to_string()),
        gp_path: None,
        ..Settings::default()
    };
    save_settings(&dir, &settings).unwrap();
    let saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(dir.join("settings.json")).unwrap()).unwrap();
    assert_eq!(saved["backend"], "qalculate");
    assert_eq!(saved["qalc_path"], "/usr/bin/qalc");
    assert_eq!(load_settings(&dir), settings.clone().sanitized());

    let legacy = Settings {
        backend: BackendId::Qalculate,
        backend_overrides: std::collections::BTreeMap::new(),
        ..Settings::default()
    };
    assert_eq!(legacy.qalc_path, None);
    let blank = Settings {
        qalc_path: Some("   ".to_string()),
        gp_path: None,
        ..Settings::default()
    }
    .sanitized();
    assert_eq!(blank.qalc_path, None);
    let trimmed = Settings {
        qalc_path: Some("  /opt/qalc  ".to_string()),
        gp_path: None,
        ..Settings::default()
    }
    .sanitized();
    assert_eq!(trimmed.qalc_path.as_deref(), Some("/opt/qalc"));

    let decoded: Settings = serde_json::from_str(r#"{"layout":"Rail","backend":"qalculate"}"#)
        .expect("qalculate backend deserializes");
    assert_eq!(decoded.backend, BackendId::Qalculate);
    assert_eq!(decoded.qalc_path, None);

    let bare_error = BridgeResult {
        ok: false,
        latex: None,
        text: None,
        stdout: String::new(),
        stderr: String::new(),
        image_path: None,
        plot_data: None,
        inspect_data: None,
        error: None,
    };
    assert_eq!(
        outcome_from_result_for_backend(
            &CalculationKind::Expression,
            Ok(bare_error),
            [0, 0, 0],
            BackendId::Qalculate
        ),
        Outcome::Error {
            message: "Qalculate! error".to_string()
        }
    );
}

#[test]
fn pari_gp_path_settings_backend_deserialization_and_error_label() {
    use crate::cas::BackendId;

    let root = TestDir::new("pari-gp-settings-history");
    let dir = root.path().join("dir");
    fs::create_dir_all(&dir).unwrap();

    let settings = Settings {
        backend: BackendId::PariGp,
        backend_overrides: std::collections::BTreeMap::new(),
        gp_path: Some("/usr/bin/gp".to_string()),
        ..Settings::default()
    };
    save_settings(&dir, &settings).unwrap();
    let saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(dir.join("settings.json")).unwrap()).unwrap();
    assert_eq!(saved["backend"], "pari_gp");
    assert_eq!(saved["gp_path"], "/usr/bin/gp");
    assert_eq!(load_settings(&dir), settings.clone().sanitized());

    let legacy = Settings {
        backend: BackendId::PariGp,
        backend_overrides: std::collections::BTreeMap::new(),
        ..Settings::default()
    };
    assert_eq!(legacy.gp_path, None);
    let blank = Settings {
        gp_path: Some("   ".to_string()),
        ..Settings::default()
    }
    .sanitized();
    assert_eq!(blank.gp_path, None);
    let trimmed = Settings {
        gp_path: Some("  /opt/gp  ".to_string()),
        ..Settings::default()
    }
    .sanitized();
    assert_eq!(trimmed.gp_path.as_deref(), Some("/opt/gp"));

    let decoded: Settings = serde_json::from_str(r#"{"layout":"Rail","backend":"pari_gp"}"#)
        .expect("pari_gp backend deserializes");
    assert_eq!(decoded.backend, BackendId::PariGp);
    assert_eq!(decoded.gp_path, None);

    let bare_error = BridgeResult {
        ok: false,
        latex: None,
        text: None,
        stdout: String::new(),
        stderr: String::new(),
        image_path: None,
        plot_data: None,
        inspect_data: None,
        error: None,
    };
    assert_eq!(
        outcome_from_result_for_backend(
            &CalculationKind::Expression,
            Ok(bare_error),
            [0, 0, 0],
            BackendId::PariGp
        ),
        Outcome::Error {
            message: "PARI/GP error".to_string()
        }
    );
}

#[test]
fn settings_backend_overrides_migrate_legacy_and_persist_custom_keys() {
    use crate::cas::BackendId;
    use std::collections::BTreeMap;

    let root = TestDir::new("backend-overrides");
    let dir = root.path().join("dir");
    fs::create_dir_all(&dir).unwrap();

    // Legacy top-level fields migrate into backend_overrides and stay readable.
    fs::write(
        dir.join("settings.json"),
        r#"{"layout":"Rail","color_scheme":"dark_laboratory","backend":"maxima","maxima_path":"  /opt/maxima/bin/maxima  ","qalc_path":"   "}"#,
    )
    .unwrap();
    let migrated = load_settings(&dir);
    assert_eq!(migrated.backend, BackendId::Maxima);
    assert_eq!(
        migrated
            .backend_overrides
            .get("maxima_path")
            .map(String::as_str),
        Some("/opt/maxima/bin/maxima")
    );
    assert!(!migrated.backend_overrides.contains_key("qalc_path"));
    assert_eq!(
        migrated.effective_override("maxima_path").as_deref(),
        Some("/opt/maxima/bin/maxima")
    );
    assert_eq!(
        migrated.maxima_path.as_deref(),
        Some("/opt/maxima/bin/maxima")
    );
    assert_eq!(migrated.qalc_path, None);

    // Custom manifest override keys persist alongside backend selection.
    let custom = BackendId::custom("toy_cas").unwrap();
    let mut overrides = BTreeMap::new();
    overrides.insert(
        "toy_cas_override".to_string(),
        "/tmp/toy binary".to_string(),
    );
    let settings = Settings {
        backend: custom,
        backend_overrides: overrides,
        ..Settings::default()
    };
    save_settings(&dir, &settings).unwrap();
    let saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(dir.join("settings.json")).unwrap()).unwrap();
    assert_eq!(saved["backend"], "toy_cas");
    assert_eq!(
        saved["backend_overrides"]["toy_cas_override"],
        "/tmp/toy binary"
    );
    let loaded = load_settings(&dir);
    assert_eq!(loaded.backend, custom);
    assert_eq!(
        loaded.effective_override("toy_cas_override").as_deref(),
        Some("/tmp/toy binary")
    );

    // Clearing via accessor removes the key and mirrors legacy fields.
    let mut cleared = loaded.clone();
    cleared.set_override("toy_cas_override", Some("   "));
    assert!(!cleared.backend_overrides.contains_key("toy_cas_override"));
    assert_eq!(cleared.effective_override("toy_cas_override"), None);
    cleared.set_override("maxima_path", Some(" /bin/maxima "));
    assert_eq!(
        cleared
            .backend_overrides
            .get("maxima_path")
            .map(String::as_str),
        Some("/bin/maxima")
    );
    assert_eq!(cleared.maxima_path.as_deref(), Some("/bin/maxima"));
    cleared.set_override("maxima_path", None);
    assert_eq!(cleared.maxima_path, None);
    assert!(!cleared.backend_overrides.contains_key("maxima_path"));

    // Explicit replacement syncs all legacy mirrors.
    let mut replaced = cleared;
    let mut map = BTreeMap::new();
    map.insert("sage_python".to_string(), " /opt/py ".to_string());
    map.insert("custom_path".to_string(), " /opt/custom ".to_string());
    replaced.replace_overrides(map);
    assert_eq!(replaced.sage_python.as_deref(), Some("/opt/py"));
    assert_eq!(replaced.sympy_python, None);
    assert_eq!(
        replaced.effective_override("custom_path").as_deref(),
        Some("/opt/custom")
    );
    assert_eq!(
        replaced
            .backend_overrides
            .get("sage_python")
            .map(String::as_str),
        Some("/opt/py")
    );
}

#[test]
fn history_removed_backend_ids_deserialize_permissively_and_roundtrip() {
    use crate::cas::BackendId;

    let root = TestDir::new("removed-history-backend");
    let dir = root.path().join("dir");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("history.json"),
        r#"{"entries":[{"id":1,"backend":"removed_backend","input":"1+1","latex":null,"sage_display":"2","kind":"Expression","outcome":{"Value":{"latex":null,"text":"2","stdout":""}},"created_at_secs":1},{"id":2,"backend":"weird backend!","input":"2+2","latex":null,"sage_display":"4","kind":"Expression","outcome":{"Value":{"latex":null,"text":"4","stdout":""}},"created_at_secs":2}]}"#,
    )
    .unwrap();
    let loaded = load_history(&dir);
    assert_eq!(loaded.len(), 2);
    assert_eq!(
        loaded[0].backend,
        BackendId::custom("removed_backend").unwrap()
    );
    assert_eq!(loaded[0].backend.as_str(), "removed_backend");
    // An unrepresentable raw id still falls back permissively instead of
    // failing the whole history file.
    assert_eq!(loaded[1].backend, BackendId::Sage);
    save_history(&dir, &loaded).unwrap();
    let reloaded = load_history(&dir);
    assert_eq!(reloaded[0].backend, loaded[0].backend);
    assert_eq!(reloaded[1].backend, loaded[1].backend);
}
