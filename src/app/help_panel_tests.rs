use super::*;
use crate::app::scheme::{apply_visuals, scheme_by_id};
use crate::app::{HistoryEntry, Outcome};
use crate::assist::{completion_popup, update_popup, AssistPopup, CompletionContext};
use crate::help::{all_entries, templates};
use crate::mathlang::CalculationKind;

fn canonical_docs() -> String {
    let mut docs = String::from(include_str!("../../README.md"));
    for source in crate::help::GUIDE_SOURCES {
        docs.push('\n');
        docs.push_str(source.markdown);
    }
    docs
}

fn entry_with_outcome(id: u64, kind: CalculationKind, outcome: Outcome) -> HistoryEntry {
    HistoryEntry {
        id,
        backend: crate::cas::BackendId::Sage,
        input: String::new(),
        latex: None,
        sage_display: String::new(),
        kind,
        outcome,
        created_at_secs: id,
    }
}

fn succeeded() -> Outcome {
    Outcome::Value {
        latex: None,
        text: "5".to_string(),
        stdout: String::new(),
    }
}

#[test]
fn qalculate_backend_support_note_lists_limits_and_keeps_supported_features() {
    use crate::cas::{BackendCapabilities, BackendFeature, BackendId};

    let note = backend_support_note(BackendId::Qalculate);
    assert!(note.contains("Active backend: Qalculate!"), "{note}");
    assert!(note.contains("SageMath in Settings"), "{note}");
    let capabilities = BackendCapabilities::qalculate();
    assert!(capabilities.units_conversions);
    assert!(capabilities.physical_constants);
    for feature in BackendFeature::ALL {
        let label = feature.label();
        if capabilities.supports(feature) {
            assert!(
                !note.contains(&format!("unavailable features: {label}"))
                    && !(features_list_contains_unavailable(&note, label)),
                "supported feature listed as unavailable: {label}: {note}"
            );
        } else {
            assert!(
                note.contains(label),
                "missing unavailable feature {label}: {note}"
            );
        }
    }
    assert!(!note.contains("units and conversions"), "{note}");
    assert!(!note.contains("physical constants catalog"), "{note}");
    assert!(note.contains("matrices"), "{note}");
    assert!(note.contains("plots"), "{note}");
    assert!(note.contains("raw backend code"), "{note}");
    assert!(note.contains("advanced Sage-only helpers"), "{note}");

    for backend in [BackendId::Sage, BackendId::SymPy, BackendId::Maxima] {
        let note = backend_support_note(backend);
        assert!(
            note.contains(&format!("Active backend: {}", backend.display_name())),
            "{note}"
        );
    }
}

#[test]
fn pari_gp_backend_support_note_lists_limits_and_keeps_supported_features() {
    use crate::cas::{BackendCapabilities, BackendFeature, BackendId};

    let note = backend_support_note(BackendId::PariGp);
    assert!(note.contains("Active backend: PARI/GP"), "{note}");
    assert!(note.contains("unavailable features:"), "{note}");
    assert!(note.contains("Select SageMath in Settings"), "{note}");
    let capabilities = BackendCapabilities::pari_gp();
    assert!(capabilities.matrices);
    assert!(capabilities.complex);
    assert!(capabilities.combinatorics);
    for feature in BackendFeature::ALL {
        let label = feature.label();
        if capabilities.supports(feature) {
            assert!(
                !note.contains(&format!("unavailable features: {label}"))
                    && !(features_list_contains_unavailable(&note, label)),
                "supported feature listed as unavailable: {label}: {note}"
            );
        } else {
            assert!(
                note.contains(label),
                "missing unavailable feature {label}: {note}"
            );
        }
    }
    assert!(!note.contains("matrices"), "{note}");
    assert!(!note.contains("complex numbers"), "{note}");
    assert!(!note.contains("combinatorics"), "{note}");
    assert!(note.contains("calculus"), "{note}");
    assert!(note.contains("solving equations"), "{note}");
    assert!(note.contains("physical constants catalog"), "{note}");
    assert!(note.contains("plots"), "{note}");
    assert!(note.contains("raw backend code"), "{note}");
    assert!(note.contains("advanced Sage-only helpers"), "{note}");
}

#[test]
fn octave_backend_support_note_lists_limits_and_keeps_supported_features() {
    use crate::cas::{BackendFeature, BackendId};

    let octave = BackendId::custom("octave").expect("octave id");
    let note = backend_support_note(octave);
    assert!(note.contains("Active backend: GNU Octave"), "{note}");
    assert!(note.contains("unavailable features:"), "{note}");
    assert!(note.contains("Select SageMath in Settings"), "{note}");
    let capabilities = crate::cas::registry::builtin_registry()
        .capabilities(octave)
        .expect("octave manifest capabilities");
    assert!(capabilities.numeric_evaluation);
    assert!(capabilities.matrices);
    assert!(capabilities.vectors);
    assert!(capabilities.complex);
    assert!(capabilities.session_assignments);
    assert!(capabilities.replay);
    for feature in BackendFeature::ALL {
        let label = feature.label();
        if capabilities.supports(feature) {
            assert!(
                !features_list_contains_unavailable(&note, label),
                "supported feature listed as unavailable: {label}: {note}"
            );
        } else {
            assert!(
                note.contains(label),
                "missing unavailable feature {label}: {note}"
            );
        }
    }
    assert!(!note.contains("numeric evaluation"), "{note}");
    assert!(!note.contains("matrices"), "{note}");
    assert!(!note.contains("vectors"), "{note}");
    assert!(!note.contains("complex numbers"), "{note}");
    assert!(note.contains("symbolic evaluation"), "{note}");
    assert!(note.contains("calculus"), "{note}");
    assert!(note.contains("solving equations"), "{note}");
    assert!(note.contains("units and conversions"), "{note}");
    assert!(note.contains("physical constants catalog"), "{note}");
    assert!(note.contains("plots"), "{note}");
    assert!(note.contains("raw backend code"), "{note}");
    assert!(note.contains("advanced Sage-only helpers"), "{note}");
}

#[test]
fn julia_backend_support_note_lists_limits_and_keeps_supported_features() {
    use crate::cas::{BackendFeature, BackendId};

    let julia = BackendId::custom("julia").expect("julia id");
    let note = backend_support_note(julia);
    assert!(note.contains("Active backend: Julia"), "{note}");
    assert!(note.contains("unavailable features:"), "{note}");
    assert!(note.contains("Select SageMath in Settings"), "{note}");
    let capabilities = crate::cas::registry::builtin_registry()
        .capabilities(julia)
        .expect("julia manifest capabilities");
    assert!(capabilities.numeric_evaluation);
    assert!(capabilities.exact_rationals);
    assert!(capabilities.matrices);
    assert!(capabilities.vectors);
    assert!(capabilities.complex);
    assert!(capabilities.combinatorics);
    assert!(capabilities.session_assignments);
    assert!(capabilities.replay);
    for feature in BackendFeature::ALL {
        let label = feature.label();
        if capabilities.supports(feature) {
            assert!(
                !features_list_contains_unavailable(&note, label),
                "supported feature listed as unavailable: {label}: {note}"
            );
        } else {
            assert!(
                note.contains(label),
                "missing unavailable feature {label}: {note}"
            );
        }
    }
    assert!(!note.contains("numeric evaluation"), "{note}");
    assert!(!note.contains("exact rationals"), "{note}");
    assert!(!note.contains("matrices"), "{note}");
    assert!(!note.contains("vectors"), "{note}");
    assert!(!note.contains("complex numbers"), "{note}");
    assert!(!note.contains("combinatorics"), "{note}");
    assert!(note.contains("symbolic evaluation"), "{note}");
    assert!(note.contains("calculus"), "{note}");
    assert!(note.contains("solving equations"), "{note}");
    assert!(note.contains("units and conversions"), "{note}");
    assert!(note.contains("physical constants catalog"), "{note}");
    assert!(note.contains("plots"), "{note}");
    assert!(note.contains("raw backend code"), "{note}");
    assert!(note.contains("advanced Sage-only helpers"), "{note}");
}

#[test]
fn help_details_state_starts_collapsed_on_first_open() {
    let mut state = HelpDetailsState::default();
    assert!(!state.expanded());
    state.sync(true, "quick_start");
    assert!(!state.expanded());

    state.set_expanded(true);
    assert!(state.expanded());
    state.set_expanded(false);
    assert!(!state.expanded());
}

#[test]
fn help_details_state_preserves_expanded_for_same_entry() {
    let mut state = HelpDetailsState::default();
    state.sync(true, "int");
    state.set_expanded(true);
    for _ in 0..5 {
        state.sync(true, "int");
        assert!(state.expanded());
    }
}

#[test]
fn help_details_state_resets_on_entry_key_change() {
    let mut state = HelpDetailsState::default();
    state.sync(true, "int");
    state.set_expanded(true);
    state.sync(true, "derivative");
    assert!(!state.expanded());

    state.set_expanded(true);
    state.sync(true, "derivative");
    assert!(state.expanded());
    state.sync(true, "int");
    assert!(!state.expanded());
}

#[test]
fn help_details_state_resets_when_hidden_then_reopened() {
    let mut state = HelpDetailsState::default();
    state.sync(true, "int");
    state.set_expanded(true);
    state.sync(false, "int");
    assert!(!state.expanded());
    state.sync(true, "int");
    assert!(!state.expanded());
}

#[test]
fn help_details_state_stable_across_frames_and_layout_switches() {
    let mut state = HelpDetailsState::default();
    state.sync(true, "int");
    state.set_expanded(true);
    // Re-rendering through Rail and Desk frames must not reset the same entry.
    for layout_switch in 0..6 {
        let key = "int";
        state.sync(true, key);
        assert!(state.expanded(), "reset at layout frame {layout_switch}");
    }
    // Closed Help stays collapsed across repeated hidden frames.
    for _ in 0..3 {
        state.sync(false, "int");
        assert!(!state.expanded());
    }
    state.sync(true, "int");
    assert!(!state.expanded());
}

#[test]
fn compact_meta_line_and_primary_examples_helpers() {
    assert_eq!(
        compact_meta_line("Calculus", "SageMath"),
        "Calculus · SageMath"
    );
    assert_eq!(
        compact_meta_line("Getting started", "Qalculate!"),
        "Getting started · Qalculate!"
    );

    let empty: &[&str] = &[];
    assert_eq!(split_primary_examples(empty), (&[][..], &[][..]));
    let one = ["a"];
    assert_eq!(split_primary_examples(&one), (&one[..], &[][..]));
    let two = ["a", "b"];
    assert_eq!(split_primary_examples(&two), (&two[..], &[][..]));
    let many = ["a", "b", "c", "d"];
    assert_eq!(split_primary_examples(&many), (&many[..2], &many[2..]));
}

fn features_list_contains_unavailable(note: &str, label: &str) -> bool {
    let Some(list) = note
        .split("unavailable features: ")
        .nth(1)
        .and_then(|rest| rest.split(". Select SageMath in Settings").next())
    else {
        return false;
    };
    list.split(", ").any(|item| item == label)
}

#[test]
fn current_word_handles_unicode_and_offsets() {
    assert_eq!(current_word("int x^2", 3), ("int".into(), 0));
    assert_eq!(current_word("sin(x", 3), ("sin".into(), 0));
    assert_eq!(current_word("π + x", 1), ("".into(), 0)); // mid-char offset clamps, no panic
    assert_eq!(current_word("  solve(x", 7), ("solve".into(), 2));
}

#[test]
fn current_word_handles_greek_identifiers_and_clamps_out_of_range() {
    assert_eq!(current_word("sin(θ)", 6), ("θ".into(), 4));
    assert_eq!(current_word("v_0 + 1", 3), ("v_0".into(), 0));
    assert_eq!(current_word("abc", 999), ("abc".into(), 0));
    assert_eq!(current_word("π + x", 2), ("π".into(), 0));
    assert_eq!(current_word("a b", 2), ("".into(), 2));
    assert_eq!(current_word("", 0), ("".into(), 0));
}

#[test]
fn insert_template_places_cursor_between_before_and_after() {
    let t = &templates()[0]; // int / dx
    assert_eq!(insert_template("", 0, t), ("int  dx".to_string(), 4));
    let (text, cur) = insert_template("x+", 2, t);
    assert_eq!((text.as_str(), cur), ("x+int  dx", 6));
    let _ = insert_template("π", 1, t); // mid-char offset clamps, no panic
}

#[test]
fn insert_template_at_middle_and_end_positions() {
    let t = &templates()[0];
    let (text, cur) = insert_template("ab", 1, t);
    assert_eq!((text.as_str(), cur), ("aint  dxb", 5));
    let (text, cur) = insert_template("ab", 2, t);
    assert_eq!((text.as_str(), cur), ("abint  dx", 6));
    let (text, cur) = insert_template("ab", 99, t);
    assert_eq!((text.as_str(), cur), ("abint  dx", 6));
    let empty_suffix = &templates()[1]; // d/dx / ""
    let (text, cur) = insert_template("x", 0, empty_suffix);
    assert_eq!((text.as_str(), cur), ("d/dx x", 5));
}

#[test]
fn byte_and_char_offsets_round_trip_for_unicode() {
    let input = "π + sin(θ)";
    assert_eq!(byte_offset_from_char(input, 0), 0);
    assert_eq!(byte_offset_from_char(input, 1), 2);
    assert_eq!(byte_offset_from_char(input, 2), 3);
    assert_eq!(byte_offset_from_char(input, 999), input.len());
    assert_eq!(char_index_from_byte(input, 2), 1);
    assert_eq!(char_index_from_byte(input, 1), 0); // mid-char clamps down
    assert_eq!(char_index_from_byte(input, 999), input.chars().count());
}

#[test]
fn context_key_for_handles_empty_sage_and_cursor() {
    assert_eq!(context_key_for("", None), "quick_start");
    assert_eq!(context_key_for("   ", Some(2)), "quick_start");
    assert_eq!(context_key_for("int x^2 dx", Some(2)), "int");
    assert_eq!(context_key_for("int x^2 dx", None), "int");
    assert_eq!(
        context_key_for("sage: factor(x^2 - 1)", Some(0)),
        "raw_sage"
    );
    assert_eq!(context_key_for("  sage: factor(x^2 - 1)", None), "raw_sage");
    assert_eq!(context_key_for("sin(x)", Some(1)), "functions");
    assert_eq!(context_key_for("x + 1", Some(2)), "quick_start");
    assert_eq!(context_key_for("5 m to ft", Some(9)), "units");
    assert_eq!(context_key_for("phi * unit(m)", Some(6)), "units");
}

#[test]
fn session_var_names_extracts_unique_successful_assignments_in_order() {
    let entries = vec![
        entry_with_outcome(0, CalculationKind::Expression, succeeded()),
        entry_with_outcome(
            1,
            CalculationKind::Assignment { name: "a".into() },
            succeeded(),
        ),
        entry_with_outcome(
            2,
            CalculationKind::Plot,
            Outcome::Plot {
                image_path: std::path::PathBuf::from("plot.png"),
                background: [0, 0, 0],
            },
        ),
        entry_with_outcome(
            3,
            CalculationKind::Assignment { name: "b".into() },
            succeeded(),
        ),
        entry_with_outcome(
            4,
            CalculationKind::Assignment { name: "a".into() },
            succeeded(),
        ),
        entry_with_outcome(
            5,
            CalculationKind::Assignment { name: "".into() },
            succeeded(),
        ),
        entry_with_outcome(6, CalculationKind::RawSage, Outcome::Cancelled),
        entry_with_outcome(
            7,
            CalculationKind::Assignment {
                name: "pending_var".into(),
            },
            Outcome::Pending,
        ),
        entry_with_outcome(
            8,
            CalculationKind::Assignment {
                name: "cancelled_var".into(),
            },
            Outcome::Cancelled,
        ),
        entry_with_outcome(
            9,
            CalculationKind::Assignment {
                name: "failed_var".into(),
            },
            Outcome::Error {
                message: "boom".into(),
            },
        ),
        entry_with_outcome(
            10,
            CalculationKind::Assignment {
                name: "plotted_var".into(),
            },
            Outcome::Plot {
                image_path: std::path::PathBuf::from("plots/10.png"),
                background: [0, 0, 0],
            },
        ),
        entry_with_outcome(
            11,
            CalculationKind::Constant { name: "phi".into() },
            succeeded(),
        ),
        entry_with_outcome(
            12,
            CalculationKind::Constant {
                name: "pending_const".into(),
            },
            Outcome::Pending,
        ),
        entry_with_outcome(
            13,
            CalculationKind::Constant {
                name: "cancelled_const".into(),
            },
            Outcome::Cancelled,
        ),
        entry_with_outcome(
            14,
            CalculationKind::Constant {
                name: "failed_const".into(),
            },
            Outcome::Error {
                message: "boom".into(),
            },
        ),
        entry_with_outcome(
            15,
            CalculationKind::Constant {
                name: "plotted_const".into(),
            },
            Outcome::Plot {
                image_path: std::path::PathBuf::from("plots/15.png"),
                background: [0, 0, 0],
            },
        ),
    ];
    assert_eq!(
        session_var_names(&entries),
        vec!["a", "b", "plotted_var", "phi", "plotted_const"]
    );
    assert!(session_var_names(&[]).is_empty());

    let names = session_var_names(&[entry_with_outcome(
        20,
        CalculationKind::Constant { name: "phi".into() },
        succeeded(),
    )]);
    let completion =
        completion_popup("ph", 0, &names, CompletionContext::TopLevel).expect("phi completion");
    assert_eq!(completion.rows.len(), 1);
    assert_eq!(completion.rows[0].insert_text, "phi");
    assert_eq!(completion.rows[0].detail, "Session variable");
}

#[test]
fn completion_popup_moves_selection_and_accepts_replacing_word() {
    let vars = vec!["alpha".to_string()];
    let mut popup =
        completion_popup("si", 0, &vars, CompletionContext::TopLevel).expect("si completions");
    let first = popup
        .selected_row()
        .expect("first candidate")
        .insert_text
        .clone();
    assert!(first.starts_with("si"));
    let len = popup.rows.len();
    assert!(len > 1);

    popup.move_selection(true);
    assert_eq!(popup.selected, len - 1);
    popup.move_selection(false);
    assert_eq!(popup.selected, 0);

    popup.selected = popup
        .rows
        .iter()
        .position(|row| row.insert_text == "sin")
        .expect("sin candidate");
    assert_eq!(popup.accept("si(x)", 2), Some(("sin(x)".to_string(), 3)));
    assert_eq!(popup.accept("si + 1", 2), Some(("sin + 1".to_string(), 3)));
}

#[test]
fn completion_popup_handles_empty_and_variables() {
    assert!(completion_popup("zz", 0, &[], CompletionContext::TopLevel).is_none());
    let vars = vec!["alpha".to_string()];
    let popup =
        completion_popup("al", 0, &vars, CompletionContext::TopLevel).expect("alpha completion");
    assert_eq!(popup.rows.len(), 1);
    assert_eq!(popup.rows[0].insert_text, "alpha");
    assert_eq!(popup.rows[0].detail, "Session variable");
    assert_eq!(
        popup.accept("al + 1", 2),
        Some(("alpha + 1".to_string(), 5))
    );

    let empty = AssistPopup::default();
    assert_eq!(empty.selected, 0);
    assert_eq!(empty.accept("x", 1), None);
}

#[test]
fn update_popup_preserves_selection_for_same_candidates() {
    let catalog = crate::constants::ConstantsCatalog {
        available: false,
        codata: None,
        entries: Vec::new(),
        error: None,
    };
    let mut initial =
        completion_popup("si", 0, &[], CompletionContext::TopLevel).expect("si completions");
    initial.selected = 1;
    let updated =
        update_popup(Some(&initial), "si", 2, &catalog, &[], false).expect("unchanged completions");
    assert_eq!(updated.selected, 1);

    let narrowed =
        update_popup(Some(&initial), "sin", 3, &catalog, &[], false).expect("narrowed completions");
    assert_eq!(narrowed.selected, 0);
    assert_ne!(narrowed.rows, initial.rows);

    assert!(update_popup(Some(&initial), "zz", 2, &catalog, &[], false).is_none());
}

#[test]
fn replace_completion_clamps_offsets_and_replaces_only_word() {
    assert_eq!(
        replace_completion("so(x)", 2, 0, "solve"),
        ("solve(x)".to_string(), 5)
    );
    assert_eq!(
        replace_completion("π+si", 5, 3, "sin"),
        ("π+sin".to_string(), 6)
    );
    // Out-of-range offsets clamp without panicking.
    assert_eq!(
        replace_completion("ab", 99, 99, "xyz"),
        ("abxyz".to_string(), 5)
    );
    assert_eq!(replace_completion("π", 1, 0, "x"), ("xπ".to_string(), 1));
}

#[test]
fn help_panel_quick_start_documents_backend_dropdown_and_discovery() {
    let note = crate::help::quick_start()
        .note
        .expect("quick_start help note");
    for needle in [
        "CAS backend dropdown",
        "Checking…",
        "Available",
        "Unavailable",
        "Refresh",
        "auto-detects at startup and when Settings opens",
        "overrides take precedence",
        "bounded, argv-only, no shell, and offline",
        "require restart",
        "raw ids",
        "GNU Octave",
        "GNU Octave executable",
        "LOCALCAS_OCTAVE_PATH",
        "LOCALCAS_OCTAVE_VERSION",
        "LOCALCAS_OCTAVE_TIMEOUT_MS",
        "octave_path",
        "Copy Octave",
        "src/cas/manifests/octave.toml",
        "src/cas/worker/octave_worker.py",
        "Physical constants are unavailable in the GNU Octave backend",
        "Julia",
        "Julia executable",
        "LOCALCAS_JULIA_PATH",
        "LOCALCAS_JULIA_VERSION",
        "LOCALCAS_JULIA_TIMEOUT_MS",
        "julia_path",
        "Copy Julia",
        "src/cas/manifests/julia.toml",
        "src/cas/worker/julia_worker.py",
        "Physical constants are unavailable in the Julia backend",
    ] {
        assert!(
            note.contains(needle),
            "quick_start note missing backend dropdown/discovery needle {needle:?}"
        );
    }

    let ctx = egui::Context::default();
    let context = HelpContext::new("quick_start");
    let mut actions = HelpActions::default();
    let mut details = HelpDetailsState::default();
    let texts = help_panel_texts_sized(
        &ctx,
        &context,
        &mut actions,
        &mut details,
        egui::vec2(360.0, 20000.0),
        vec![],
    );
    let _ = open_details(
        &ctx,
        &context,
        &mut actions,
        &mut details,
        egui::vec2(360.0, 20000.0),
        texts,
    );
    let texts = help_panel_texts_sized(
        &ctx,
        &context,
        &mut actions,
        &mut details,
        egui::vec2(360.0, 20000.0),
        vec![],
    );
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    for label in [
        "CAS backend dropdown",
        "Refresh",
        "Checking…",
        "Unavailable",
        "require restart",
    ] {
        assert!(
            all.contains(label),
            "rendered quick_start help panel missing {label:?}; texts: {all:?}"
        );
    }
}

#[test]
fn help_panel_quick_start_documents_usage_ranked_completions_skeletons_and_reset() {
    let note = crate::help::quick_start()
        .note
        .expect("quick_start help note");
    let note_lower = note.to_lowercase();
    for needle in [
        "usage-ranked",
        "frequency",
        "recency",
        "context tier",
        "capability filtering",
        "duplicate `dx` guard",
        "solve(, x)",
        "plot(, x=-5..5)",
        "usage.json",
        "reset completion usage",
        "auto-evaluat",
        "worker",
        "network",
    ] {
        assert!(
            note_lower.contains(needle),
            "quick_start note missing usage/completion/skeleton needle {needle:?}"
        );
    }
    for exact in ["int  dx", "`d/dx `"] {
        assert!(
            note.contains(exact),
            "quick_start note missing exact skeleton text {exact:?}"
        );
    }

    let ctx = egui::Context::default();
    let context = HelpContext::new("quick_start");
    let mut actions = HelpActions::default();
    let mut details = HelpDetailsState::default();
    let texts = help_panel_texts_sized(
        &ctx,
        &context,
        &mut actions,
        &mut details,
        egui::vec2(4000.0, 20000.0),
        vec![],
    );
    let _ = open_details(
        &ctx,
        &context,
        &mut actions,
        &mut details,
        egui::vec2(4000.0, 20000.0),
        texts,
    );
    let texts = help_panel_texts_sized(
        &ctx,
        &context,
        &mut actions,
        &mut details,
        egui::vec2(4000.0, 20000.0),
        vec![],
    );
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    for label in [
        "usage-ranked",
        "frequency",
        "recency",
        "capability filtering",
        "duplicate `dx` guard",
        "int  dx",
        "solve(, x)",
        "plot(, x=-5..5)",
        "usage.json",
        "reset completion usage",
        "auto-evaluating",
    ] {
        assert!(
            all.contains(label),
            "rendered quick_start help panel missing {label:?}; texts: {all:?}"
        );
    }

    let functions = HelpContext::new("functions");
    let mut actions = HelpActions::default();
    let mut details = HelpDetailsState::default();
    let texts = help_panel_texts_sized(
        &ctx,
        &functions,
        &mut actions,
        &mut details,
        egui::vec2(4000.0, 20000.0),
        vec![],
    );
    let _ = open_details(
        &ctx,
        &functions,
        &mut actions,
        &mut details,
        egui::vec2(4000.0, 20000.0),
        texts,
    );
    let texts = help_panel_texts_sized(
        &ctx,
        &functions,
        &mut actions,
        &mut details,
        egui::vec2(4000.0, 20000.0),
        vec![],
    );
    let all = texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    for label in [
        "usage-ranked completions",
        "duplicate `dx` guard",
        "int  dx",
        "usage.json",
        "reset completion usage",
    ] {
        assert!(
            all.contains(label),
            "rendered functions help panel missing {label:?}"
        );
    }
}

#[test]
fn help_panel_renders_every_registry_entry_without_actions() {
    for entry in all_entries() {
        egui::__run_test_ui(|ui| {
            let mut actions = HelpActions::default();
            let mut details = HelpDetailsState::default();
            help_panel(ui, &HelpContext::new(entry.key), &mut actions, &mut details);
            assert!(actions.load_example.is_none());
            assert!(actions.insert_template.is_none());
            assert!(!actions.open_examples);
            assert!(!actions.open_formulas);
            assert!(!actions.open_constants);
            assert!(!actions.open_guide);
            assert!(!actions.start_tour);
        });
    }
    egui::__run_test_ui(|ui| {
        let mut actions = HelpActions::default();
        let mut details = HelpDetailsState::default();
        help_panel(
            ui,
            &HelpContext::new("missing_key"),
            &mut actions,
            &mut details,
        );
        assert!(actions.load_example.is_none());
        assert!(actions.insert_template.is_none());
        assert!(!actions.open_examples);
        assert!(!actions.open_formulas);
        assert!(!actions.open_guide);
        assert!(!actions.start_tour);
    });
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

fn help_panel_texts(
    ctx: &egui::Context,
    context: &HelpContext,
    actions: &mut HelpActions,
    details: &mut HelpDetailsState,
    events: Vec<egui::Event>,
) -> Vec<(String, egui::Rect)> {
    help_panel_texts_sized(
        ctx,
        context,
        actions,
        details,
        egui::vec2(320.0, 700.0),
        events,
    )
}

fn help_panel_output_sized(
    ctx: &egui::Context,
    context: &HelpContext,
    actions: &mut HelpActions,
    details: &mut HelpDetailsState,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    // The app syncs Help visibility/entry state once per frame; direct
    // renderer tests emulate that here so the renderer stays pure.
    details.sync(true, context.key);
    ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        },
        |ui| {
            egui::ScrollArea::vertical()
                .id_salt("test_help_scroll")
                .show(ui, |ui| help_panel(ui, context, actions, details));
        },
    )
}

fn help_panel_texts_sized(
    ctx: &egui::Context,
    context: &HelpContext,
    actions: &mut HelpActions,
    details: &mut HelpDetailsState,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> Vec<(String, egui::Rect)> {
    let output = help_panel_output_sized(ctx, context, actions, details, size, events);
    let mut texts = Vec::new();
    for clipped in &output.shapes {
        collect_text_shapes(&clipped.shape, &mut texts);
    }
    output.drop_without_applying_deltas();
    texts
}

#[derive(Debug, Clone)]
struct RenderedHelpText {
    text: String,
    rect: egui::Rect,
    clip: egui::Rect,
    elided: bool,
    font_size: f32,
    color: egui::Color32,
    rows: usize,
}

fn collect_rendered_help_texts(
    shape: &egui::Shape,
    clip: egui::Rect,
    out: &mut Vec<RenderedHelpText>,
) {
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
            out.push(RenderedHelpText {
                text: text.galley.text().to_string(),
                rect: text.visual_bounding_rect(),
                clip,
                elided: text.galley.elided,
                font_size: section
                    .map(|section| section.format.font_id.size)
                    .unwrap_or(0.0),
                color,
                rows: text.galley.rows.len(),
            });
        }
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_rendered_help_texts(shape, clip, out);
            }
        }
        _ => {}
    }
}

fn help_panel_rendered_texts(output: &egui::FullOutput) -> Vec<RenderedHelpText> {
    let mut texts = Vec::new();
    for clipped in &output.shapes {
        collect_rendered_help_texts(&clipped.shape, clipped.clip_rect, &mut texts);
    }
    texts
}

fn collect_rect_shapes(shape: &egui::Shape, out: &mut Vec<egui::epaint::RectShape>) {
    match shape {
        egui::Shape::Rect(rect) => out.push(rect.clone()),
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_rect_shapes(shape, out);
            }
        }
        _ => {}
    }
}

fn details_header_background(
    output: &egui::FullOutput,
    details_rect: egui::Rect,
) -> Option<egui::epaint::RectShape> {
    let center = details_rect.center();
    let mut rects = Vec::new();
    for clipped in &output.shapes {
        collect_rect_shapes(&clipped.shape, &mut rects);
    }
    rects
        .into_iter()
        .filter(|rect| rect.rect.contains(center) && rect.rect.width() > 0.0)
        .min_by(|a, b| {
            a.rect
                .area()
                .partial_cmp(&b.rect.area())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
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

fn primary_click_events(pos: egui::Pos2) -> [Vec<egui::Event>; 4] {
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

fn open_details(
    ctx: &egui::Context,
    context: &HelpContext,
    actions: &mut HelpActions,
    details: &mut HelpDetailsState,
    size: egui::Vec2,
    initial_texts: Vec<(String, egui::Rect)>,
) -> Vec<(String, egui::Rect)> {
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    assert!(!details.expanded());
    let pos = initial_texts
        .iter()
        .find(|(text, _)| text == "Details")
        .expect("Details disclosure must be rendered")
        .1
        .center();
    let mut texts = initial_texts;
    for events in primary_click_events(pos) {
        texts = help_panel_texts_sized(ctx, context, actions, details, size, events);
    }
    assert!(
        details.expanded(),
        "clicking Details must expand the disclosure state"
    );
    texts
}

fn close_details(
    ctx: &egui::Context,
    context: &HelpContext,
    actions: &mut HelpActions,
    details: &mut HelpDetailsState,
    size: egui::Vec2,
    initial_texts: Vec<(String, egui::Rect)>,
) -> Vec<(String, egui::Rect)> {
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    assert!(details.expanded());
    let pos = initial_texts
        .iter()
        .find(|(text, _)| text == "Details")
        .expect("Details disclosure must be rendered")
        .1
        .center();
    let mut texts = initial_texts;
    for events in primary_click_events(pos) {
        texts = help_panel_texts_sized(ctx, context, actions, details, size, events);
    }
    assert!(
        !details.expanded(),
        "clicking Details again must collapse the disclosure state"
    );
    texts
}

fn joined_texts(texts: &[(String, egui::Rect)]) -> String {
    texts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn help_panel_compact_default_shows_primary_content_and_hides_verbose_details() {
    let ctx = egui::Context::default();
    let context = HelpContext::new("quick_start");
    let entry = crate::help::entry("quick_start").expect("quick_start entry");
    let mut actions = HelpActions::default();
    let mut details = HelpDetailsState::default();
    let texts = help_panel_texts_sized(
        &ctx,
        &context,
        &mut actions,
        &mut details,
        egui::vec2(360.0, 1400.0),
        vec![],
    );
    let all = joined_texts(&texts);
    assert!(!details.expanded(), "Details must start collapsed");
    assert!(all.contains(entry.title), "missing title: {all}");
    assert!(
        all.contains("Getting started · SageMath"),
        "missing concise meta line: {all}"
    );
    assert!(all.contains(entry.summary), "missing summary: {all}");
    assert!(all.contains("Guided tour"), "missing Guided tour: {all}");
    assert!(all.contains("Details"), "missing Details header: {all}");
    assert_eq!(
        texts.iter().filter(|(text, _)| text == "Details").count(),
        1,
        "compact Help must render exactly one native Details disclosure: {all}"
    );
    assert!(
        all.contains(entry.examples[0].input) && all.contains(entry.examples[1].input),
        "missing primary examples: {all}"
    );
    assert_eq!(
        texts
            .iter()
            .filter(|(text, _)| text == entry.examples[0].input)
            .count(),
        1,
        "first primary example must appear once"
    );
    assert_eq!(
        texts
            .iter()
            .filter(|(text, _)| text == entry.examples[1].input)
            .count(),
        1,
        "second primary example must appear once"
    );
    for verbosity in [
        "Syntax",
        "Sage:",
        "Collections",
        "Templates",
        "Active backend:",
        "Implicit multiplication has the same precedence",
        entry.examples[2].input,
        entry.sage_equivalent,
        templates()[0].label,
    ] {
        assert!(
            !all.contains(verbosity),
            "collapsed Help leaked verbose content {verbosity:?}: {all}"
        );
    }
}

#[test]
fn help_panel_details_click_reveals_verbose_content_and_exposes_action_buttons() {
    let ctx = egui::Context::default();
    let context = HelpContext::new("quick_start");
    let entry = crate::help::entry("quick_start").expect("quick_start entry");
    let size = egui::vec2(360.0, 20000.0);
    let mut actions = HelpActions::default();
    let mut details = HelpDetailsState::default();
    let initial = help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
    let collapsed_before = joined_texts(&initial);
    for hidden in [
        "Syntax",
        "Sage:",
        "Collections",
        "Templates",
        "Active backend:",
        entry.syntax[0],
        entry.examples[2].input,
        entry.sage_equivalent,
        templates()[0].label,
    ] {
        assert!(
            !collapsed_before.contains(hidden),
            "collapsed Help leaked {hidden:?}: {collapsed_before}"
        );
    }

    let _ = open_details(&ctx, &context, &mut actions, &mut details, size, initial);
    let texts = help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
    let all = joined_texts(&texts);
    let mut expected_verbose = vec![
        "Syntax".to_string(),
        "Sage:".to_string(),
        "Collections".to_string(),
        "Templates".to_string(),
        entry.sage_equivalent.to_string(),
        entry.note.expect("quick_start note").to_string(),
        "Browse examples".to_string(),
        "Formula collection".to_string(),
        "Constants catalog".to_string(),
        "Guide & reference".to_string(),
        "Active backend: SageMath — all localcas features are supported.".to_string(),
    ];
    expected_verbose.extend(entry.syntax.iter().map(|form| (*form).to_string()));
    expected_verbose.extend(
        entry
            .examples
            .iter()
            .map(|example| example.input.to_string()),
    );
    expected_verbose.extend(
        templates()
            .iter()
            .map(|template| template.label.to_string()),
    );
    for expected in &expected_verbose {
        assert!(
            all.contains(expected),
            "expanded Help missing {expected:?}: {all}"
        );
    }
    let primary_count = texts
        .iter()
        .filter(|(text, _)| text == entry.examples[0].input)
        .count();
    let remaining_count = texts
        .iter()
        .filter(|(text, _)| text == entry.examples[2].input)
        .count();
    assert_eq!(primary_count, 1, "primary example rendered more than once");
    assert_eq!(
        remaining_count, 1,
        "remaining example rendered more than once"
    );

    let collapsed = close_details(&ctx, &context, &mut actions, &mut details, size, texts);
    let collapsed_after = joined_texts(&collapsed);
    assert!(collapsed_after.contains(entry.title), "{collapsed_after}");
    assert!(collapsed_after.contains("Getting started · SageMath"));
    assert!(collapsed_after.contains(entry.summary));
    assert!(collapsed_after.contains("Guided tour"));
    assert!(collapsed_after.contains(entry.examples[0].input));
    assert!(collapsed_after.contains(entry.examples[1].input));
    assert!(collapsed_after.contains("Details"));
    for hidden in [
        "Syntax",
        "Sage:",
        "Collections",
        "Templates",
        "Active backend:",
        entry.examples[2].input,
        entry.sage_equivalent,
        templates()[0].label,
    ] {
        assert!(
            !collapsed_after.contains(hidden),
            "re-collapsed Help still shows {hidden:?}: {collapsed_after}"
        );
    }

    let initial = help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
    let _ = open_details(&ctx, &context, &mut actions, &mut details, size, initial);
    let reopened = help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
    assert_eq!(
        joined_texts(&reopened),
        all,
        "reopening Details for the same entry must show the same content"
    );
}

#[test]
fn help_panel_offers_example_actions_outside_and_inside_details() {
    let ctx = egui::Context::default();
    let context = HelpContext::new("quick_start");
    let entry = crate::help::entry("quick_start").expect("quick_start entry");
    let size = egui::vec2(360.0, 12000.0);
    let mut actions = HelpActions::default();
    let mut details = HelpDetailsState::default();
    let (primary, remaining) = split_primary_examples(entry.examples);
    assert_eq!(primary.len(), PRIMARY_EXAMPLE_LIMIT);
    for example in primary {
        actions.load_example = None;
        let texts =
            help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
        assert!(
            !details.expanded(),
            "primary actions must stay visible collapsed"
        );
        let pos = texts
            .iter()
            .find(|(text, _)| text == example.input)
            .expect("primary example button")
            .1
            .center();
        for events in primary_click_events(pos) {
            let _ =
                help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, events);
        }
        assert_eq!(actions.load_example.as_deref(), Some(example.input));
    }
    assert!(
        !remaining.is_empty(),
        "quick_start fixture should have remaining examples inside Details"
    );

    actions.load_example = None;
    let initial = help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
    let expanded = open_details(&ctx, &context, &mut actions, &mut details, size, initial);
    let remaining_pos = expanded
        .iter()
        .find(|(text, _)| text == remaining[0].input)
        .expect("remaining example button")
        .1
        .center();
    for events in primary_click_events(remaining_pos) {
        let _ = help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, events);
    }
    assert_eq!(actions.load_example.as_deref(), Some(remaining[0].input));
}

#[test]
fn help_panel_offers_guided_tour_action_in_shared_panel() {
    let ctx = egui::Context::default();
    let context = HelpContext::new("quick_start");
    let mut actions = HelpActions::default();
    let mut details = HelpDetailsState::default();
    let texts = help_panel_texts(&ctx, &context, &mut actions, &mut details, vec![]);
    assert!(!actions.start_tour);
    let (_, tour_rect) = texts
        .iter()
        .find(|(text, _)| text == "Guided tour")
        .expect("Guided tour button must be rendered in the shared help panel");

    // Clicking the Guided tour button sets the replay action.
    let pos = tour_rect.center();
    for events in primary_click_events(pos) {
        let mut frame_actions = HelpActions::default();
        let _ = help_panel_texts(&ctx, &context, &mut frame_actions, &mut details, events);
        actions.start_tour |= frame_actions.start_tour;
    }
    assert!(
        actions.start_tour,
        "clicking Guided tour must report the start_tour action"
    );
}

#[test]
fn help_panel_offers_constants_catalog_action_next_to_collections() {
    let ctx = egui::Context::default();
    let context = HelpContext::new("quick_start");
    let mut actions = HelpActions::default();
    let mut details = HelpDetailsState::default();
    let size = egui::vec2(320.0, 20000.0);
    let initial = help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
    let texts = open_details(&ctx, &context, &mut actions, &mut details, size, initial);
    for label in ["Browse examples", "Formula collection", "Constants catalog"] {
        assert!(
            texts.iter().any(|(text, _)| text == label),
            "help panel missing {label:?}; texts: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        );
    }
    let (_, constants_rect) = texts
        .iter()
        .find(|(text, _)| text == "Constants catalog")
        .expect("Constants catalog button");
    let pos = constants_rect.center();
    for events in primary_click_events(pos) {
        let mut frame_actions = HelpActions::default();
        let _ = help_panel_texts_sized(
            &ctx,
            &context,
            &mut frame_actions,
            &mut details,
            size,
            events,
        );
        actions.open_constants |= frame_actions.open_constants;
    }
    assert!(
        actions.open_constants,
        "clicking Constants catalog must report the open_constants action"
    );
}

#[test]
fn help_panel_offers_guide_reference_action() {
    let ctx = egui::Context::default();
    let context = HelpContext::new("quick_start");
    let mut actions = HelpActions::default();
    let mut details = HelpDetailsState::default();
    let size = egui::vec2(320.0, 20000.0);
    let initial = help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
    let texts = open_details(&ctx, &context, &mut actions, &mut details, size, initial);
    for label in [
        "Browse examples",
        "Formula collection",
        "Constants catalog",
        "Guide & reference",
    ] {
        assert!(
            texts.iter().any(|(text, _)| text == label),
            "help panel missing {label:?}; texts: {:?}",
            texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
        );
    }
    let (_, guide_rect) = texts
        .iter()
        .find(|(text, _)| text == "Guide & reference")
        .expect("Guide & reference button");
    let pos = guide_rect.center();
    for events in primary_click_events(pos) {
        let mut frame_actions = HelpActions::default();
        let _ = help_panel_texts_sized(
            &ctx,
            &context,
            &mut frame_actions,
            &mut details,
            size,
            events,
        );
        actions.open_guide |= frame_actions.open_guide;
    }
    assert!(
        actions.open_guide,
        "clicking Guide & reference must report the open_guide action"
    );
}

fn merge_help_actions(into: &mut HelpActions, from: HelpActions) {
    if into.load_example.is_none() {
        into.load_example = from.load_example;
    }
    if into.insert_template.is_none() {
        into.insert_template = from.insert_template;
    }
    into.open_examples |= from.open_examples;
    into.open_formulas |= from.open_formulas;
    into.open_constants |= from.open_constants;
    into.open_guide |= from.open_guide;
    into.start_tour |= from.start_tour;
}

fn click_help_text_button(
    ctx: &egui::Context,
    context: &HelpContext,
    details: &mut HelpDetailsState,
    size: egui::Vec2,
    texts: &[(String, egui::Rect)],
    label: &str,
) -> HelpActions {
    let pos = texts
        .iter()
        .find(|(text, _)| text == label)
        .unwrap_or_else(|| {
            panic!(
                "missing Help button {label:?}; texts: {:?}",
                texts.iter().map(|(text, _)| text).collect::<Vec<_>>()
            )
        })
        .1
        .center();
    let mut collected = HelpActions::default();
    for events in primary_click_events(pos) {
        let mut frame_actions = HelpActions::default();
        let _ = help_panel_texts_sized(ctx, context, &mut frame_actions, details, size, events);
        merge_help_actions(&mut collected, frame_actions);
    }
    collected
}

#[test]
fn help_panel_offers_remaining_collection_and_template_actions_inside_details() {
    let ctx = egui::Context::default();
    let context = HelpContext::new("quick_start");
    let size = egui::vec2(360.0, 12000.0);
    let mut actions = HelpActions::default();
    let mut details = HelpDetailsState::default();
    let initial = help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
    let texts = open_details(&ctx, &context, &mut actions, &mut details, size, initial);

    let browse = click_help_text_button(
        &ctx,
        &context,
        &mut details,
        size,
        &texts,
        "Browse examples",
    );
    assert!(browse.open_examples, "Browse examples must open examples");
    assert!(!browse.open_formulas);
    assert!(!browse.open_constants);
    assert!(!browse.open_guide);

    let texts = help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
    let formulas = click_help_text_button(
        &ctx,
        &context,
        &mut details,
        size,
        &texts,
        "Formula collection",
    );
    assert!(
        formulas.open_formulas,
        "Formula collection must open formulas"
    );
    assert!(!formulas.open_examples);
    assert!(!formulas.open_constants);
    assert!(!formulas.open_guide);

    for template in templates() {
        let texts =
            help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
        assert!(
            details.expanded(),
            "template actions must stay accessible while Details is expanded"
        );
        let clicked =
            click_help_text_button(&ctx, &context, &mut details, size, &texts, template.label);
        assert_eq!(
            clicked.insert_template,
            Some(template),
            "clicking template {:?} must insert it",
            template.label
        );
        assert!(!clicked.open_examples);
        assert!(!clicked.start_tour);
    }
}

fn key_event(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn help_panel_details_header_tab_focus_is_visible_and_enter_space_toggle() {
    let ctx = egui::Context::default();
    apply_visuals(&ctx, &scheme_by_id("dark_laboratory"));
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    let active_stroke = ctx.global_style().visuals.widgets.active.bg_stroke;
    let inactive_stroke = ctx.global_style().visuals.widgets.inactive.bg_stroke;
    assert_ne!(
        active_stroke.color, inactive_stroke.color,
        "fixture scheme must distinguish focused from unfocused header frames"
    );

    let context = HelpContext::new("quick_start");
    let size = egui::vec2(360.0, 6000.0);
    let mut actions = HelpActions::default();
    let mut details = HelpDetailsState::default();
    let initial = help_panel_output_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
    let initial_texts = {
        let mut texts = Vec::new();
        for clipped in &initial.shapes {
            collect_text_shapes(&clipped.shape, &mut texts);
        }
        texts
    };
    let details_rect = initial_texts
        .iter()
        .find(|(text, _)| text == "Details")
        .expect("Details header")
        .1;
    let initial_bg =
        details_header_background(&initial, details_rect).expect("Details header background");
    assert_ne!(
        initial_bg.stroke.color, active_stroke.color,
        "Details must not start focused before keyboard navigation"
    );
    initial.drop_without_applying_deltas();

    let mut reached_details = false;
    for step in 0..12 {
        let output = help_panel_output_sized(
            &ctx,
            &context,
            &mut actions,
            &mut details,
            size,
            vec![key_event(egui::Key::Tab)],
        );
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            collect_text_shapes(&clipped.shape, &mut texts);
        }
        if let Some((_, rect)) = texts.iter().find(|(text, _)| text == "Details") {
            if let Some(bg) = details_header_background(&output, *rect) {
                if bg.stroke.color == active_stroke.color {
                    reached_details = true;
                    assert_eq!(
                        (
                            actions.load_example.is_none(),
                            actions.insert_template.is_none()
                        ),
                        (true, true),
                        "tabbing to Details must not trigger actions at step {step}"
                    );
                    assert!(!actions.open_examples && !actions.open_formulas);
                    assert!(!actions.open_constants && !actions.open_guide);
                    assert!(!actions.start_tour);
                    output.drop_without_applying_deltas();
                    break;
                }
            }
        }
        output.drop_without_applying_deltas();
    }
    assert!(
        reached_details,
        "Tab must reach Details and paint its focused background/stroke"
    );

    help_panel_output_sized(
        &ctx,
        &context,
        &mut actions,
        &mut details,
        size,
        vec![key_event(egui::Key::Enter)],
    )
    .drop_without_applying_deltas();
    let expanded =
        help_panel_output_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
    let expanded_texts = help_panel_rendered_texts(&expanded);
    let expanded_details_rect = expanded_texts
        .iter()
        .find(|text| text.text == "Details")
        .expect("Details header after Enter")
        .rect;
    let expanded_bg = details_header_background(&expanded, expanded_details_rect)
        .expect("focused Details background after Enter");
    assert_eq!(
        expanded_bg.stroke.color, active_stroke.color,
        "Details header must keep its visible focus treatment after Enter"
    );
    expanded.drop_without_applying_deltas();
    assert!(
        details.expanded(),
        "Enter on focused Details must expand it"
    );
    let expanded_joined = expanded_texts
        .iter()
        .map(|text| text.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        expanded_joined.contains("Syntax"),
        "keyboard-expanded Details must reveal verbose content"
    );

    help_panel_output_sized(
        &ctx,
        &context,
        &mut actions,
        &mut details,
        size,
        vec![key_event(egui::Key::Space)],
    )
    .drop_without_applying_deltas();
    let collapsed =
        help_panel_output_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
    let collapsed_texts = help_panel_rendered_texts(&collapsed);
    collapsed.drop_without_applying_deltas();
    assert!(
        !details.expanded(),
        "Space on focused Details must collapse it"
    );
    let collapsed_joined = collapsed_texts
        .iter()
        .map(|text| text.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        !collapsed_joined.contains("Syntax"),
        "Space-collapsed Details must hide verbose content"
    );
}

#[test]
fn help_panel_details_exposes_accesskit_labels_expanded_state_and_keyboard_actions() {
    use egui::accesskit::{Action, ActionRequest, Role, TreeId};

    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    let context = HelpContext::new("quick_start");
    let entry = crate::help::entry("quick_start").expect("quick_start entry");
    let size = egui::vec2(360.0, 12000.0);
    let mut actions = HelpActions::default();
    let mut details = HelpDetailsState::default();

    let output = help_panel_output_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
    let initial_update = output
        .platform_output
        .accesskit_update
        .clone()
        .expect("initial accesskit update");
    let initial_labels: Vec<(Role, String)> = initial_update
        .nodes
        .iter()
        .filter_map(|(_, node)| node.label().map(|label| (node.role(), label.to_string())))
        .collect();
    let details_id = initial_update
        .nodes
        .iter()
        .find_map(|(id, node)| {
            (node.role() == Role::DisclosureTriangle && node.label() == Some("Details"))
                .then_some(*id)
        })
        .unwrap_or_else(|| {
            panic!("Details disclosure missing from accessibility tree: {initial_labels:?}")
        });
    assert_eq!(
        initial_update
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == Role::DisclosureTriangle)
            .count(),
        1,
        "compact Help must expose exactly one native Details disclosure"
    );
    let details_node = initial_update
        .nodes
        .iter()
        .find_map(|(id, node)| (*id == details_id).then_some(node))
        .expect("Details node");
    assert_eq!(details_node.is_expanded(), Some(false));
    assert!(
        details_node.supports_action(Action::Focus),
        "Details disclosure must be keyboard focusable"
    );
    assert!(
        details_node.supports_action(Action::Click),
        "Details disclosure must expose the click/activation action"
    );
    for label in [
        "Guided tour".to_string(),
        entry.examples[0].input.to_string(),
        entry.examples[1].input.to_string(),
    ] {
        let node = initial_update
            .nodes
            .iter()
            .find_map(|(_, node)| {
                (node.role() == Role::Button && node.label() == Some(label.as_str()))
                    .then_some(node)
            })
            .unwrap_or_else(|| {
                panic!("button {label:?} missing from accessibility tree: {initial_labels:?}")
            });
        assert!(
            node.supports_action(Action::Focus) && node.supports_action(Action::Click),
            "button {label:?} must be focusable and activatable"
        );
    }
    for hidden in ["Syntax", "Browse examples", templates()[0].label] {
        assert!(
            !initial_labels.iter().any(|(_, label)| label == hidden),
            "collapsed Details leaked accessible label {hidden:?}: {initial_labels:?}"
        );
    }
    let example_id = initial_update
        .nodes
        .iter()
        .find_map(|(id, node)| {
            (node.role() == Role::Button && node.label() == Some(entry.examples[0].input))
                .then_some(*id)
        })
        .expect("primary example node id");
    output.drop_without_applying_deltas();

    let focus_request = |target_node| {
        vec![egui::Event::AccessKitActionRequest(ActionRequest {
            action: Action::Focus,
            target_tree: TreeId::ROOT,
            target_node,
            data: None,
        })]
    };

    help_panel_output_sized(
        &ctx,
        &context,
        &mut actions,
        &mut details,
        size,
        focus_request(details_id),
    )
    .drop_without_applying_deltas();
    help_panel_output_sized(
        &ctx,
        &context,
        &mut actions,
        &mut details,
        size,
        vec![key_event(egui::Key::Enter)],
    )
    .drop_without_applying_deltas();
    let output = help_panel_output_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
    let expanded_update = output
        .platform_output
        .accesskit_update
        .clone()
        .expect("expanded accesskit update");
    let details_node = expanded_update
        .nodes
        .iter()
        .find_map(|(id, node)| (*id == details_id).then_some(node))
        .expect("expanded Details node");
    assert_eq!(
        details_node.is_expanded(),
        Some(true),
        "accessible expanded state must track Details after Enter"
    );
    let expanded_labels: Vec<(Role, String)> = expanded_update
        .nodes
        .iter()
        .filter_map(|(_, node)| node.label().map(|label| (node.role(), label.to_string())))
        .collect();
    for template in templates() {
        let node = expanded_update
            .nodes
            .iter()
            .find_map(|(_, node)| {
                (node.role() == Role::Button && node.label() == Some(template.label))
                    .then_some(node)
            })
            .unwrap_or_else(|| {
                panic!(
                    "template button {:?} missing from accessibility tree: {expanded_labels:?}",
                    template.label
                )
            });
        assert!(
            node.supports_action(Action::Focus) && node.supports_action(Action::Click),
            "template button {:?} must be keyboard focusable/activatable",
            template.label
        );
    }
    let template = &templates()[0];
    let template_id = expanded_update
        .nodes
        .iter()
        .find_map(|(id, node)| {
            (node.role() == Role::Button && node.label() == Some(template.label)).then_some(*id)
        })
        .expect("template node id");
    output.drop_without_applying_deltas();

    // Space activates a focused primary example button.
    help_panel_output_sized(
        &ctx,
        &context,
        &mut actions,
        &mut details,
        size,
        focus_request(example_id),
    )
    .drop_without_applying_deltas();
    help_panel_output_sized(
        &ctx,
        &context,
        &mut actions,
        &mut details,
        size,
        vec![key_event(egui::Key::Space)],
    )
    .drop_without_applying_deltas();
    assert_eq!(
        actions.load_example.as_deref(),
        Some(entry.examples[0].input),
        "Space on a focused example button must load it"
    );

    // Enter activates a focused template button.
    actions.load_example = None;
    help_panel_output_sized(
        &ctx,
        &context,
        &mut actions,
        &mut details,
        size,
        focus_request(template_id),
    )
    .drop_without_applying_deltas();
    help_panel_output_sized(
        &ctx,
        &context,
        &mut actions,
        &mut details,
        size,
        vec![key_event(egui::Key::Enter)],
    )
    .drop_without_applying_deltas();
    assert_eq!(
        actions.insert_template,
        Some(template),
        "Enter on a focused template button must insert it"
    );
}

#[test]
fn help_panel_compact_primary_content_wraps_readably_in_light_and_dark_schemes() {
    for scheme_id in ["dark_laboratory", "white_paper"] {
        let ctx = egui::Context::default();
        let scheme = scheme_by_id(scheme_id);
        apply_visuals(&ctx, &scheme);
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let body_size = ctx.global_style().text_styles[&egui::TextStyle::Body].size;
        let small_size = ctx.global_style().text_styles[&egui::TextStyle::Small].size;
        assert!(
            small_size < body_size,
            "{scheme_id}: Small style must be smaller than Body"
        );

        let context = HelpContext::new("quick_start");
        let entry = crate::help::entry("quick_start").expect("quick_start entry");
        let size = egui::vec2(180.0, 520.0);
        let mut actions = HelpActions::default();
        let mut details = HelpDetailsState::default();
        let output =
            help_panel_output_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
        let rendered = help_panel_rendered_texts(&output);
        output.drop_without_applying_deltas();
        assert!(!details.expanded());
        let meta = compact_meta_line(entry.category, "SageMath");
        let primary = [
            entry.title,
            meta.as_str(),
            entry.summary,
            "Guided tour",
            entry.examples[0].input,
            entry.examples[1].input,
            "Details",
        ];
        for expected in primary {
            let matches: Vec<_> = rendered
                .iter()
                .filter(|text| text.text == expected)
                .collect();
            assert!(
                !matches.is_empty(),
                "{scheme_id}: missing primary Help text {expected:?}; rendered: {:?}",
                rendered.iter().map(|text| &text.text).collect::<Vec<_>>()
            );
            for text in matches {
                assert!(
                    !text.elided,
                    "{scheme_id}: primary text {expected:?} must wrap, not elide"
                );
                assert!(
                    text.font_size >= body_size,
                    "{scheme_id}: primary text {expected:?} uses tiny font {} < {body_size}",
                    text.font_size
                );
                assert!(
                    text.rect.min.x >= text.clip.min.x - 0.5
                        && text.rect.max.x <= text.clip.max.x + 0.5
                        && text.rect.min.y >= text.clip.min.y - 0.5
                        && text.rect.max.y <= text.clip.max.y + 0.5,
                    "{scheme_id}: primary text {expected:?} clipped: rect {:?} vs clip {:?}",
                    text.rect,
                    text.clip
                );
            }
        }
        let summary = rendered
            .iter()
            .find(|text| text.text == entry.summary)
            .expect("summary shape");
        assert!(
            summary.rows > 1,
            "{scheme_id}: long summary must wrap in narrow Help ({summary:?})"
        );
        let action_y = |label: &str| {
            rendered
                .iter()
                .find(|text| text.text == label)
                .map(|text| text.rect.center().y)
                .expect("primary action text")
        };
        let ys = [
            action_y("Guided tour"),
            action_y(entry.examples[0].input),
            action_y(entry.examples[1].input),
        ];
        assert!(
            ys[0] != ys[1] || ys[1] != ys[2],
            "{scheme_id}: narrow primary action row must wrap across rows: {ys:?}"
        );

        let tall = egui::vec2(180.0, 20000.0);
        let initial =
            help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, tall, vec![]);
        let _ = open_details(&ctx, &context, &mut actions, &mut details, tall, initial);
        let output =
            help_panel_output_sized(&ctx, &context, &mut actions, &mut details, tall, vec![]);
        let expanded = help_panel_rendered_texts(&output);
        output.drop_without_applying_deltas();
        let support: Vec<_> = expanded
            .iter()
            .filter(|text| text.text.starts_with("Active backend:"))
            .collect();
        assert_eq!(
            support.len(),
            1,
            "{scheme_id}: expanded Details must show exactly one readable support note"
        );
        let support = support[0];
        assert!(
            !support.elided,
            "{scheme_id}: support note must wrap without eliding"
        );
        assert!(
            support.font_size >= body_size,
            "{scheme_id}: support note must use readable body text size, got {}",
            support.font_size
        );
        assert!(
            support.rect.min.x >= support.clip.min.x - 0.5
                && support.rect.max.x <= support.clip.max.x + 0.5,
            "{scheme_id}: support note clipped horizontally: {:?} vs {:?}",
            support.rect,
            support.clip
        );
        let background = egui::Color32::from_rgb(
            scheme.ui.background[0],
            scheme.ui.background[1],
            scheme.ui.background[2],
        );
        let ratio = contrast_ratio(support.color, background);
        assert!(
            ratio >= 4.5,
            "{scheme_id}: support text contrast {ratio:.2} below 4.5 (color {:?} on background {:?})",
            support.color,
            background
        );
    }
}

#[test]
fn help_panel_details_resets_when_context_entry_changes() {
    let ctx = egui::Context::default();
    let quick_start = HelpContext::new("quick_start");
    let integral = HelpContext::new("int");
    let entry = crate::help::entry("int").expect("int entry");
    let size = egui::vec2(360.0, 6000.0);
    let mut actions = HelpActions::default();
    let mut details = HelpDetailsState::default();
    let initial =
        help_panel_texts_sized(&ctx, &quick_start, &mut actions, &mut details, size, vec![]);
    let _ = open_details(
        &ctx,
        &quick_start,
        &mut actions,
        &mut details,
        size,
        initial,
    );
    assert!(details.expanded());
    let texts = help_panel_texts_sized(&ctx, &integral, &mut actions, &mut details, size, vec![]);
    assert!(
        !details.expanded(),
        "changing contextual Help entry must collapse Details"
    );
    let all = joined_texts(&texts);
    assert!(all.contains(entry.title), "new entry title missing: {all}");
    assert!(
        !all.contains(entry.syntax[0]),
        "changed entry must start collapsed: {all}"
    );
}

#[test]
fn compact_help_contract_and_scope_are_documented() {
    fn normalize(text: &str) -> String {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    let agents = normalize(include_str!("../../AGENTS.md"));
    for needle in [
        "one native `egui::collapsingheader` **details** disclosure",
        "primary_example_limit = 2",
        "collapsed on first open, contextual entry/context-key change, and close/reopen",
        "preserves expanded state for the same entry across frames and rail/desk layout switches",
        "f1 entry selection, focus, click, example/template, and guided tour behavior stay unchanged",
        "readable backend capability limits",
        "no duplicate capability paragraph",
        "narrow help drawer and desk center minimum behavior (#89)",
    ] {
        assert!(
            agents.contains(needle),
            "AGENTS.md missing compact Help contract needle {needle:?}"
        );
    }

    let canonical = canonical_docs();
    let readme = normalize(&canonical);
    let getting_started = normalize(include_str!("../../docs/guide/getting-started.md"));
    let browser = normalize(include_str!("../../docs/guide/browser-settings-export.md"));
    for (source, text) in [
        ("canonical docs", readme),
        ("docs/guide/getting-started.md", getting_started),
        ("docs/guide/browser-settings-export.md", browser),
    ] {
        for needle in [
            "one native **details** disclosure collapsed by default",
            "f1 entry selection",
            "unchanged",
            "narrow help opens as a drawer with a close help button",
        ] {
            assert!(
                text.contains(needle),
                "{source} missing compact Help scope needle {needle:?}"
            );
        }
    }

    let quick = normalize(crate::help::quick_start().note.expect("quick_start note"));
    for needle in [
        "category · backend",
        "up to two contextual example buttons",
        "no duplicate capability",
        "resets collapsed on first open",
        "preserves expanded state for the same entry",
        "f1 entry selection",
        "unchanged",
        "narrow help opens as a drawer with a close help button",
    ] {
        assert!(
            quick.contains(needle),
            "quick_start note missing compact Help needle {needle:?}"
        );
    }
}

#[test]
fn editor_tab_focus_ctrl_space_and_custom_row_focus_contract_is_documented() {
    fn normalize(text: &str) -> String {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    let agents = normalize(include_str!("../../AGENTS.md"));
    for needle in [
        "editor tab focus, ctrl+space assist, and custom-row focus (issue #84)",
        "`tab: popup_open`",
        "no one-frame trap",
        "native egui traversal",
        "`ctrl+space` opens the existing explicit ranked assist popup",
        "escape routing is gated to the focused editor or an active popup",
        "paint_row_focus",
        "row_focus_stroke_width = 2.0",
        "scheme accent for unselected focus",
        "selection text color for selected focus",
        "native widgets keep native egui focus visuals",
    ] {
        assert!(
            agents.contains(needle),
            "AGENTS.md missing editor Tab focus contract needle {needle:?}"
        );
    }

    for (source, text) in [
        ("canonical docs", normalize(&canonical_docs())),
        (
            "docs/guide/getting-started.md",
            normalize(include_str!("../../docs/guide/getting-started.md")),
        ),
        (
            "docs/guide/browser-settings-export.md",
            normalize(include_str!("../../docs/guide/browser-settings-export.md")),
        ),
        (
            "docs/guide/constants-and-units.md",
            normalize(include_str!("../../docs/guide/constants-and-units.md")),
        ),
        (
            "docs/guide/raw-sage-and-diagnostics.md",
            normalize(include_str!("../../docs/guide/raw-sage-and-diagnostics.md")),
        ),
        (
            "docs/guide/syntax-and-operators.md",
            normalize(include_str!("../../docs/guide/syntax-and-operators.md")),
        ),
    ] {
        for needle in [
            "ctrl+space",
            "shift+tab",
            "move keyboard focus",
            "popup is open",
            "focused editor or an active popup",
        ] {
            assert!(
                text.contains(needle),
                "{source} missing editor Tab focus documentation needle {needle:?}"
            );
        }
        for stale in [
            "explicit `tab` at a unit",
            "tab opens the completion",
            "tab opens the unit",
            "tab opens the popup",
            "tab opens or accepts",
            "tab to open completions",
        ] {
            assert!(
                !text.contains(stale),
                "{source} still contains stale Tab wording {stale:?}"
            );
        }
    }

    let browser = normalize(include_str!("../../docs/guide/browser-settings-export.md"));
    for needle in [
        "focused custom desk history rows and custom browser rows",
        "scheme-aware focus stroke",
        "selected-row text contrast",
        "native widgets use native egui focus visuals",
    ] {
        assert!(
            browser.contains(needle),
            "docs/guide/browser-settings-export.md missing custom-row focus needle {needle:?}"
        );
    }

    let quick_start = crate::help::quick_start();
    assert!(
        quick_start.summary.contains("Ctrl+Space")
            && quick_start.summary.contains("Tab")
            && quick_start.summary.contains("move focus"),
        "quick_start summary missing Ctrl+Space/Tab focus wording: {}",
        quick_start.summary
    );
    let note = normalize(quick_start.note.expect("quick_start note"));
    for needle in [
        "`ctrl+space`",
        "`shift+tab`",
        "move keyboard focus",
        "gated to the focused editor or an active popup",
    ] {
        assert!(
            note.contains(needle),
            "quick_start note missing editor Tab focus needle {needle:?}"
        );
    }
    let functions_note = normalize(
        crate::help::entry("functions")
            .expect("functions help entry")
            .note
            .expect("functions note"),
    );
    for needle in ["scheme-aware focus stroke", "custom desk history rows"] {
        assert!(
            functions_note.contains(needle),
            "functions note missing custom-row focus needle {needle:?}"
        );
    }
}

#[test]
fn interactive_plot_contract_is_documented_and_rendered_in_help_panel() {
    fn plain(text: &str) -> String {
        text.replace('`', "")
            .replace("**", "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    let agents = plain(include_str!("../../AGENTS.md"));
    for needle in [
        "interactive plot window and parameters (issue #78)",
        "egui_plot = \"0.39\"",
        "plot_params",
        "plot_data",
        "config_dir()/plot_data/<entry_id>.json",
        "open interactive plot",
        "debounce",
        "resample_debounce_ms = 180",
        "copy summary",
        "copy csv",
        "copy png fallback",
        "plots = false",
        "raw sage:",
        "clipboard-only",
        "docs/guide/plots-and-numerics.md",
        "src/help/tests.rs",
        "src/help/guide_tests.rs",
        "src/app/help_panel_tests.rs",
        "src/app/tour/tests.rs",
        "animation",
        "parameter sweep playback",
        "presets",
        "non-goals",
        "plot evaluation cancelled",
        "plot variable",
        "reset range",
        "symbolic bounds",
        "themed",
        "drag-resizable plot pictures",
        "src/app/plot_image_resize.rs",
        "resize plot image",
        "reset plot size",
        "with_resizable(true)",
        "plot_picture_resize_*",
        "session-local",
        "narrow layouts",
    ] {
        assert!(
            agents.contains(needle),
            "AGENTS.md missing interactive plot documentation/docs-test needle {needle:?}"
        );
    }

    let canonical = canonical_docs();
    let readme = plain(&canonical);
    let getting_started = plain(include_str!("../../docs/guide/getting-started.md"));
    let browser = plain(include_str!("../../docs/guide/browser-settings-export.md"));
    let plots = plain(include_str!("../../docs/guide/plots-and-numerics.md"));
    let raw = plain(include_str!("../../docs/guide/raw-sage-and-diagnostics.md"));
    let backends = plain(include_str!("../../docs/guide/backends.md"));
    let adr = plain(include_str!("../../docs/adr/0001-multiple-cas-backends.md"));
    for (source, text) in [
        ("canonical docs", &readme),
        ("docs/guide/getting-started.md", &getting_started),
        ("docs/guide/browser-settings-export.md", &browser),
        ("docs/guide/plots-and-numerics.md", &plots),
        ("docs/guide/raw-sage-and-diagnostics.md", &raw),
        ("docs/guide/backends.md", &backends),
        ("docs/adr/0001-multiple-cas-backends.md", &adr),
    ] {
        for needle in [
            "open interactive plot",
            "egui_plot",
            "parameter",
            "structured plot data",
            "legacy png",
        ] {
            assert!(
                text.contains(needle),
                "{source} missing shared interactive plot needle {needle:?}"
            );
        }
    }
    for (source, text) in [
        ("canonical docs", &readme),
        ("docs/guide/plots-and-numerics.md", &plots),
        ("docs/guide/getting-started.md", &getting_started),
        ("docs/guide/browser-settings-export.md", &browser),
        ("docs/guide/raw-sage-and-diagnostics.md", &raw),
    ] {
        for needle in ["drag-resize", "reset plot size", "aspect"] {
            assert!(
                text.contains(needle),
                "{source} missing resizable plot picture needle {needle:?}"
            );
        }
    }
    for source in ["canonical docs", "docs/guide/plots-and-numerics.md"] {
        let text = if source == "canonical docs" {
            &readme
        } else {
            &plots
        };
        for needle in [
            "animation",
            "play/pause",
            "parameter sweep playback",
            "save/restore",
            "parameter sets",
            "presets",
            "non-goals",
            "plot evaluation cancelled",
        ] {
            assert!(
                text.contains(needle),
                "{source} missing interactive plot non-goal/cancellation needle {needle:?}"
            );
        }
    }

    let quick = plain(crate::help::quick_start().note.expect("quick_start note"));
    let plot_note = plain(
        crate::help::entry("plot")
            .expect("plot entry")
            .note
            .expect("plot note"),
    );
    for (source, text, needles) in [
        (
            "quick_start note",
            &quick,
            &[
                "open interactive plot",
                "config_dir()/plot_data/<entry_id>.json",
                "copy summary",
                "copy csv",
                "copy png fallback",
                "180 ms",
                "plot error: <message>",
                "legacy png",
                "plots = false",
                "drag-resize corner handle",
                "reset plot size",
                "resize plot image",
                "aspect ratio",
                "session-local",
            ][..],
        ),
        (
            "plot note",
            &plot_note,
            &[
                "open interactive plot",
                "separate per-entry interactive",
                "egui_plot",
                "config_dir()/plot_data/<entry_id>.json",
                "copy summary",
                "copy csv",
                "copy png fallback",
                "a = 2, b = 1",
                "plot error: <message>",
                "legacy png",
                "plots = false",
                "animation",
                "play/pause",
                "parameter sweep playback",
                "save/restore",
                "parameter sets",
                "presets",
                "non-goals",
                "plot evaluation cancelled",
                "plot variable",
                "reset range",
                "symbolic",
                "color scheme live",
                "drag-resize corner handle",
                "resize plot image",
                "reset plot size",
                "session-local",
                "native os window frame",
            ][..],
        ),
    ] {
        for needle in needles {
            assert!(
                text.contains(needle),
                "{source} missing interactive plot help-panel needle {needle:?}"
            );
        }
    }
    for needle in [
        "not already loaded in memory",
        "rewrites the cache",
        "custom json-lines workers",
        "may optionally emit",
    ] {
        assert!(
            plot_note.contains(needle),
            "plot help note missing truthful cache/protocol wording {needle:?}"
        );
    }
    assert!(
        !plot_note.contains("missing/corrupt ignored"),
        "plot help note must qualify cache-ignore behavior"
    );

    let ctx = egui::Context::default();
    let context = HelpContext::new("plot");
    let mut actions = HelpActions::default();
    let mut details = HelpDetailsState::default();
    let size = egui::vec2(420.0, 20000.0);
    let initial = help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
    let expanded = open_details(&ctx, &context, &mut actions, &mut details, size, initial);
    let all = joined_texts(&expanded);
    for needle in [
        "Open interactive plot",
        "Copy CSV",
        "Copy PNG fallback",
        "Plot error: <message>",
        "config_dir()/plot_data/<entry_id>.json",
        "180 ms",
        "Resize plot image",
        "Reset plot size",
    ] {
        assert!(
            all.contains(needle),
            "expanded plot Help panel missing interactive plot note needle {needle:?}: {all}"
        );
    }
}

#[test]
fn help_panel_quick_start_documents_cli_and_stdio_protocol() {
    let note = crate::help::quick_start()
        .note
        .expect("quick_start help note");
    for needle in [
        "Headless CLI",
        "localcas eval",
        "serve --stdio",
        "protocol v1",
        "CLI and stdio protocol guide",
    ] {
        assert!(
            note.contains(needle),
            "quick_start note missing CLI/protocol needle {needle:?}"
        );
    }

    let ctx = egui::Context::default();
    let context = HelpContext::new("quick_start");
    let mut actions = HelpActions::default();
    let mut details = HelpDetailsState::default();
    let size = egui::vec2(360.0, 20000.0);
    let initial = help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
    let expanded = open_details(&ctx, &context, &mut actions, &mut details, size, initial);
    let all = joined_texts(&expanded);
    for needle in ["localcas eval", "serve --stdio", "protocol v1"] {
        assert!(
            all.contains(needle),
            "expanded quick_start Help panel missing CLI/protocol needle {needle:?}: {all}"
        );
    }
}

#[test]
fn accessible_rows_status_truncation_and_header_notices_contract_is_documented() {
    fn normalize(text: &str) -> String {
        text.replace('`', "")
            .replace("**", "")
            .replace('-', " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    for (source, raw) in [
        ("canonical docs", canonical_docs().leak() as &str),
        ("AGENTS.md", include_str!("../../AGENTS.md")),
        (
            "docs/guide/browser-settings-export.md",
            include_str!("../../docs/guide/browser-settings-export.md"),
        ),
        (
            "docs/guide/getting-started.md",
            include_str!("../../docs/guide/getting-started.md"),
        ),
        (
            "docs/guide/raw-sage-and-diagnostics.md",
            include_str!("../../docs/guide/raw-sage-and-diagnostics.md"),
        ),
        (
            "docs/adr/0001-multiple-cas-backends.md",
            include_str!("../../docs/adr/0001-multiple-cas-backends.md"),
        ),
    ] {
        let text = normalize(raw);
        for needle in [
            "accesskit",
            "selected state",
            "visual child labels under a hidden accessibility subtree",
            "scheme aware focus stroke",
            "space/enter",
            "text click",
            "non color only",
            "… pending",
            "● result",
            "▲ plot",
            "× error",
            "○ cancelled",
            "role::status",
            "error: <message>",
            "status: <detail>",
            "desk result header",
            "desk result header and desk history rows",
            "status/detail only",
            "raw sage preview",
            "rail history input",
            "inline help strip",
            "at most 24 px",
            "fixed height examples",
            "load →",
            "copy typst failed: <message>",
            "manifest errors (n)",
            "⚠ warning:",
            "dismiss replay warning",
            "error status pills",
            "open settings by click, enter, or space",
            "non error",
            "accessibility description",
            "rail compact",
            "help compact",
        ] {
            assert!(
                text.contains(needle),
                "{source} missing accessible rows/status/truncation/notices needle {needle:?}"
            );
        }
        for stale in ["hidden visual child labels", "result/value", "value/result"] {
            assert!(
                !text.contains(stale),
                "{source} contains stale accessible wording {stale:?}"
            );
        }
    }

    let quick = normalize(crate::help::quick_start().note.expect("quick_start note"));
    let functions = normalize(
        crate::help::entry("functions")
            .expect("functions entry")
            .note
            .expect("functions note"),
    );
    for (source, text) in [("quick_start note", &quick), ("functions note", &functions)] {
        for needle in [
            "accesskit roles",
            "visual child labels under a hidden accessibility subtree",
            "selected state",
            "scheme aware focus stroke",
            "space/enter",
            "text click",
        ] {
            assert!(
                text.contains(needle),
                "{source} missing accessible row contract needle {needle:?}"
            );
        }
    }
    for needle in [
        "non color only",
        "… pending",
        "● result",
        "▲ plot",
        "× error",
        "○ cancelled",
        "role::status",
        "desk result header and desk history rows",
        "desk and rail expose accessible role::status",
        "inline help strip",
        "accessibility text",
        "copy typst failed: <message>",
        "⚠ warning:",
        "dismiss replay warning",
        "open settings by click",
        "rail compact reservations",
        "help compact layout",
    ] {
        assert!(
            quick.contains(needle),
            "quick_start note missing accessible status/notice needle {needle:?}"
        );
    }

    let ctx = egui::Context::default();
    let context = HelpContext::new("quick_start");
    let mut actions = HelpActions::default();
    let mut details = HelpDetailsState::default();
    let size = egui::vec2(360.0, 20000.0);
    let initial = help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
    let expanded = open_details(&ctx, &context, &mut actions, &mut details, size, initial);
    let all = joined_texts(&expanded);
    for needle in [
        "Dismiss replay warning",
        "Copy Typst failed: <message>",
        "Role::Status",
        "⚠ Warning:",
    ] {
        assert!(
            all.contains(needle),
            "expanded quick_start Help panel missing accessibility/notice copy {needle:?}"
        );
    }
}

#[test]
fn wcag_contrast_and_selected_browser_row_contract_is_documented() {
    fn normalize(text: &str) -> String {
        text.replace('`', "")
            .replace("**", "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    let canonical = canonical_docs();
    let readme = normalize(&canonical);
    let browser = normalize(include_str!("../../docs/guide/browser-settings-export.md"));
    let agents = normalize(include_str!("../../AGENTS.md"));
    for (source, text) in [
        ("canonical docs", &readme),
        ("docs/guide/browser-settings-export.md", &browser),
        ("AGENTS.md", &agents),
    ] {
        for needle in [
            "wcag aa",
            "4.5:1",
            "scheme ids, names, and plot palettes",
            "selected rows in the formulas, constants, and guide browser tabs",
            "selection text color",
            "selection fill",
            "unselected row colors",
            "selection-over-hover precedence",
        ] {
            assert!(
                text.contains(needle),
                "{source} missing WCAG AA contrast/selected-row contract needle {needle:?}"
            );
        }
    }
}
