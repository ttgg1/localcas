use super::*;
use crate::app::{HistoryEntry, Outcome};
use crate::assist::{completion_popup, update_popup, AssistPopup, CompletionContext};
use crate::help::{all_entries, templates};
use crate::mathlang::CalculationKind;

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

fn help_panel_texts_sized(
    ctx: &egui::Context,
    context: &HelpContext,
    actions: &mut HelpActions,
    details: &mut HelpDetailsState,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> Vec<(String, egui::Rect)> {
    let output = ctx.run_ui(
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
    );
    let mut texts = Vec::new();
    for clipped in &output.shapes {
        collect_text_shapes(&clipped.shape, &mut texts);
    }
    output.drop_without_applying_deltas();
    texts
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
    assert!(
        all.contains(entry.examples[0].input) && all.contains(entry.examples[1].input),
        "missing primary examples: {all}"
    );
    for verbosity in [
        "Syntax",
        "Sage:",
        "Collections",
        "Templates",
        "Active backend:",
        "Implicit multiplication has the same precedence",
        entry.examples[2].input,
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
    let _ = open_details(&ctx, &context, &mut actions, &mut details, size, initial);
    let texts = help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
    let all = joined_texts(&texts);
    for expected in [
        "Syntax",
        "Sage:",
        "Collections",
        "Templates",
        entry.syntax[0],
        entry.sage_equivalent,
        entry.examples[2].input,
        entry.note.expect("quick_start note"),
        "Browse examples",
        "Guide & reference",
        "Active backend: SageMath — all localcas features are supported.",
    ] {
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
}

#[test]
fn help_panel_offers_example_actions_outside_and_inside_details() {
    let ctx = egui::Context::default();
    let context = HelpContext::new("quick_start");
    let entry = crate::help::entry("quick_start").expect("quick_start entry");
    let size = egui::vec2(360.0, 12000.0);
    let mut actions = HelpActions::default();
    let mut details = HelpDetailsState::default();
    let texts = help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
    let primary_pos = texts
        .iter()
        .find(|(text, _)| text == entry.examples[0].input)
        .expect("primary example button")
        .1
        .center();
    for events in primary_click_events(primary_pos) {
        let _ = help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, events);
    }
    assert_eq!(
        actions.load_example.as_deref(),
        Some(entry.examples[0].input)
    );

    actions.load_example = None;
    let initial = help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
    let expanded = open_details(&ctx, &context, &mut actions, &mut details, size, initial);
    let remaining_pos = expanded
        .iter()
        .find(|(text, _)| text == entry.examples[2].input)
        .expect("remaining example button")
        .1
        .center();
    for events in primary_click_events(remaining_pos) {
        let _ = help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, events);
    }
    assert_eq!(
        actions.load_example.as_deref(),
        Some(entry.examples[2].input)
    );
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
fn help_panel_details_keyboard_toggles_with_enter_and_space() {
    let ctx = egui::Context::default();
    let context = HelpContext::new("quick_start");
    let size = egui::vec2(360.0, 6000.0);
    let mut actions = HelpActions::default();
    let mut details = HelpDetailsState::default();
    let _ = help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    for _ in 0..12 {
        let _ = help_panel_texts_sized(
            &ctx,
            &context,
            &mut actions,
            &mut details,
            size,
            vec![key_event(egui::Key::Tab)],
        );
        let _ = help_panel_texts_sized(
            &ctx,
            &context,
            &mut actions,
            &mut details,
            size,
            vec![key_event(egui::Key::Enter)],
        );
        if details.expanded() {
            break;
        }
    }
    assert!(
        details.expanded(),
        "Tab to Details and Enter must expand it"
    );
    let texts = help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
    assert!(
        joined_texts(&texts).contains("Syntax"),
        "keyboard-expanded Details must reveal verbose content"
    );
    let _ = help_panel_texts_sized(
        &ctx,
        &context,
        &mut actions,
        &mut details,
        size,
        vec![key_event(egui::Key::Space)],
    );
    let _ = help_panel_texts_sized(&ctx, &context, &mut actions, &mut details, size, vec![]);
    assert!(
        !details.expanded(),
        "Space on focused Details must collapse it"
    );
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
