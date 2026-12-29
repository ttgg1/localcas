use super::*;
use crate::app::{HistoryEntry, Outcome};
use crate::assist::{popup_for_input_ranked, PopupMode, UsageStore};
use crate::mathlang::CalculationKind;

fn entry_with_input(id: u64, input: &str) -> HistoryEntry {
    HistoryEntry {
        id,
        backend: crate::cas::BackendId::Sage,
        input: input.to_string(),
        latex: None,
        sage_display: String::new(),
        kind: CalculationKind::Expression,
        outcome: Outcome::Value {
            latex: None,
            text: String::new(),
            stdout: String::new(),
        },
        created_at_secs: id,
    }
}

#[test]
fn recall_history_cycles_nonempty_inputs() {
    let entries = vec![
        entry_with_input(1, "a = 5"),
        entry_with_input(2, "int x dx"),
        entry_with_input(3, " "),
        entry_with_input(4, "sin(x)"),
    ];
    assert_eq!(
        recall_history(&entries, None, true),
        Some((3, "sin(x)".into()))
    );
    assert_eq!(
        recall_history(&entries, Some(3), true),
        Some((1, "int x dx".into()))
    );
    assert_eq!(
        recall_history(&entries, Some(1), true),
        Some((0, "a = 5".into()))
    );
    assert_eq!(
        recall_history(&entries, Some(0), false),
        Some((1, "int x dx".into()))
    );
    assert_eq!(recall_history(&entries, Some(3), false), None);
    assert_eq!(recall_history(&[], None, true), None);
}

#[test]
fn diagnostic_tone_distinguishes_live_hint_from_submitted_error() {
    assert_eq!(diagnostic_tone(false), DiagnosticTone::Hint);
    assert_eq!(diagnostic_tone(true), DiagnosticTone::Error);
}

#[test]
fn constant_kind_submits_as_assignment_with_name() {
    assert_eq!(
        eval_target(&CalculationKind::Constant { name: "phi".into() }),
        (crate::sage::EvalKind::Assignment, Some("phi".into()))
    );
    assert_eq!(
        eval_target(&CalculationKind::Assignment { name: "a".into() }),
        (crate::sage::EvalKind::Assignment, Some("a".into()))
    );
    assert_eq!(
        eval_target(&CalculationKind::Expression),
        (crate::sage::EvalKind::Expression, None)
    );
    assert_eq!(
        eval_target(&CalculationKind::Plot),
        (crate::sage::EvalKind::Plot, None)
    );
    assert_eq!(
        eval_target(&CalculationKind::RawSage),
        (crate::sage::EvalKind::Raw, None)
    );
}

fn assist_catalog() -> crate::constants::ConstantsCatalog {
    use crate::sage::protocol::{ConstantEntry, Response};
    crate::constants::ConstantsCatalog::from_response(Response::Constants {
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
    })
    .expect("fixture catalog")
}

fn ranked_popup(
    input: &str,
    cursor: usize,
    catalog: &crate::constants::ConstantsCatalog,
    vars: &[String],
    explicit_tab: bool,
) -> Option<crate::assist::AssistPopup> {
    let capabilities = crate::cas::BackendCapabilities::sage();
    let usage = UsageStore::new();
    popup_for_input_ranked(
        input,
        cursor,
        catalog,
        vars,
        explicit_tab,
        &capabilities,
        &usage,
        1_000,
    )
}

#[test]
fn assist_keys_enter_always_submits_and_closes_popup() {
    let catalog = assist_catalog();
    for input in ["pi", "e", "a", "s", "inf", "#c", "5 m to "] {
        let mut popup = ranked_popup(input, input.len(), &catalog, &[], false);
        if matches!(input, "#c" | "5 m to ") {
            assert!(popup.is_some(), "`{input}` should have a popup open");
        }
        let action = route_assist_keys(
            input,
            input.len(),
            &mut popup,
            AssistKeys {
                enter: true,
                ..Default::default()
            },
        );
        assert_eq!(
            action,
            AssistKeyAction::Submit,
            "`{input}` + Enter must evaluate, not complete"
        );
        assert!(
            popup.is_none(),
            "`{input}` + Enter must close any open popup"
        );
    }
}

#[test]
fn assist_keys_tab_accepts_open_popup_and_escape_dismisses_then_clears() {
    let catalog = assist_catalog();

    // Tab/Shift+Tab with no popup route as no-ops; the caller never opens a
    // popup from Tab when none is active, and the pure routing never
    // auto-accepts a sole candidate or cycles candidates.
    let mut closed = None;
    for keys in [
        AssistKeys {
            tab: true,
            ..Default::default()
        },
        AssistKeys {
            backtab: true,
            ..Default::default()
        },
    ] {
        assert_eq!(
            route_assist_keys("s", 1, &mut closed, keys),
            AssistKeyAction::None
        );
        assert!(closed.is_none());
    }

    let popup = ranked_popup("s", 1, &catalog, &[], true).expect("explicit popup");
    assert_eq!(popup.mode, PopupMode::Completion);
    assert!(popup.rows.len() > 1);
    let mut state = Some(popup);

    // Up/Shift+Tab move backward; Down moves forward; selection wraps.
    let len = state.as_ref().unwrap().rows.len();
    assert_eq!(
        route_assist_keys(
            "s",
            1,
            &mut state,
            AssistKeys {
                up: true,
                ..Default::default()
            }
        ),
        AssistKeyAction::None
    );
    assert_eq!(state.as_ref().unwrap().selected, len - 1);
    assert_eq!(
        route_assist_keys(
            "s",
            1,
            &mut state,
            AssistKeys {
                backtab: true,
                ..Default::default()
            }
        ),
        AssistKeyAction::None
    );
    assert_eq!(state.as_ref().unwrap().selected, len - 2);
    assert_eq!(
        route_assist_keys(
            "s",
            1,
            &mut state,
            AssistKeys {
                down: true,
                ..Default::default()
            }
        ),
        AssistKeyAction::None
    );
    assert_eq!(state.as_ref().unwrap().selected, len - 1);

    state.as_mut().unwrap().selected = 0;
    let selected = state.as_ref().unwrap().rows[0].insert_text.clone();
    assert_eq!(selected, "solve");
    let action = route_assist_keys(
        "s",
        1,
        &mut state,
        AssistKeys {
            tab: true,
            ..Default::default()
        },
    );
    assert_eq!(
        action,
        AssistKeyAction::Accept {
            input: "solve(, x)".to_string(),
            cursor: 6,
        },
        "accepting the ranked solve row applies its Help template skeleton"
    );
    assert!(state.is_none());

    // A single candidate still requires an explicit open, then Tab accepts.
    let popup = ranked_popup("pi", 2, &catalog, &[], true).expect("pi popup");
    assert_eq!(popup.mode, PopupMode::Completion);
    assert!(popup.rows.iter().any(|row| row.insert_text == "pi"));
    let mut state = Some(popup);
    let action = route_assist_keys(
        "pi",
        2,
        &mut state,
        AssistKeys {
            tab: true,
            ..Default::default()
        },
    );
    assert_eq!(
        action,
        AssistKeyAction::Accept {
            input: "pi".to_string(),
            cursor: 2,
        }
    );

    // Session variable `a` opens explicitly and Enter submits.
    let vars = vec!["a".to_string()];
    let popup = ranked_popup("a", 1, &catalog, &vars, true).expect("session variable popup");
    assert!(popup.rows.iter().any(|row| row.insert_text == "a"));
    let mut closed = None;
    assert_eq!(
        route_assist_keys(
            "a",
            1,
            &mut closed,
            AssistKeys {
                enter: true,
                ..Default::default()
            }
        ),
        AssistKeyAction::Submit
    );

    // Escape dismisses before clearing; a second Escape clears.
    let popup = ranked_popup("5 m to ", 7, &catalog, &[], false).expect("unit popup");
    let mut state = Some(popup);
    assert_eq!(
        route_assist_keys(
            "5 m to ",
            7,
            &mut state,
            AssistKeys {
                escape: true,
                ..Default::default()
            }
        ),
        AssistKeyAction::Dismiss
    );
    assert!(state.is_none());
    assert_eq!(
        route_assist_keys(
            "5 m to ",
            7,
            &mut state,
            AssistKeys {
                escape: true,
                ..Default::default()
            }
        ),
        AssistKeyAction::ClearInput
    );
}

#[test]
fn ordinary_typing_never_opens_popup_while_triggers_do() {
    let catalog = assist_catalog();
    for input in [
        "s", "pi", "e", "a", "x", "x ", "5 m", "9.81 ", "2 + 3", "sin(x)", "5 m to",
    ] {
        assert!(
            ranked_popup(input, input.len(), &catalog, &[], false).is_none(),
            "ordinary typing `{input}` must not open a popup"
        );
    }
    for (input, expected) in [
        ("#", PopupMode::Constants),
        ("#spe", PopupMode::Constants),
        ("unit(", PopupMode::Units),
        ("5 m to ", PopupMode::Units),
        ("5 m -> ", PopupMode::Units),
    ] {
        let popup = ranked_popup(input, input.len(), &catalog, &[], false)
            .unwrap_or_else(|| panic!("`{input}` should open a popup"));
        assert_eq!(popup.mode, expected, "`{input}` popup mode");
    }
    let popup = ranked_popup("9.81 ", 5, &catalog, &[], true).expect("explicit open units");
    assert_eq!(popup.mode, PopupMode::Units);
    let popup = ranked_popup("5 m", 3, &catalog, &[], true).expect("explicit open completion");
    assert_eq!(popup.mode, PopupMode::Completion);
}
