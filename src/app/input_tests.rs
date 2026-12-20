use super::*;
use crate::app::{HistoryEntry, Outcome};
use crate::mathlang::CalculationKind;

fn entry_with_input(id: u64, input: &str) -> HistoryEntry {
    HistoryEntry {
        id,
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

#[test]
fn completion_keys_enter_always_submits_without_opening_or_accepting() {
    let vars = vec!["a".to_string()];
    for input in ["pi", "e", "a", "s", "inf"] {
        let mut completion = None;
        let action = route_completion_keys(
            input,
            input.len(),
            &mut completion,
            CompletionKeys {
                enter: true,
                ..Default::default()
            },
            &vars,
        );
        assert_eq!(
            action,
            CompletionKeyAction::Submit,
            "`{input}` + Enter must evaluate, not complete"
        );
        assert!(
            completion.is_none(),
            "`{input}` + Enter must not open a completion popup"
        );
    }
}

#[test]
fn completion_keys_tab_cycles_accepts_and_escape_dismisses() {
    // Multiple candidates: Tab opens the popup and selects the first one.
    let mut completion = None;
    let action = route_completion_keys(
        "s",
        1,
        &mut completion,
        CompletionKeys {
            tab: true,
            ..Default::default()
        },
        &[],
    );
    assert_eq!(action, CompletionKeyAction::None);
    let opened = completion.clone().expect("Tab opens popup for `s`");
    assert!(opened.candidates.len() > 1);
    assert_eq!(opened.selected, 0);

    route_completion_keys(
        "s",
        1,
        &mut completion,
        CompletionKeys {
            tab: true,
            ..Default::default()
        },
        &[],
    );
    assert_eq!(completion.as_ref().unwrap().selected, 1);
    route_completion_keys(
        "s",
        1,
        &mut completion,
        CompletionKeys {
            backtab: true,
            ..Default::default()
        },
        &[],
    );
    assert_eq!(completion.as_ref().unwrap().selected, 0);

    // Escape dismisses before clearing; a second Escape clears.
    let action = route_completion_keys(
        "s",
        1,
        &mut completion,
        CompletionKeys {
            escape: true,
            ..Default::default()
        },
        &[],
    );
    assert_eq!(action, CompletionKeyAction::None);
    assert!(completion.is_none());
    let action = route_completion_keys(
        "s",
        1,
        &mut completion,
        CompletionKeys {
            escape: true,
            ..Default::default()
        },
        &[],
    );
    assert_eq!(action, CompletionKeyAction::ClearInput);

    // Single candidate: Tab accepts the identical candidate directly.
    let mut completion = None;
    let action = route_completion_keys(
        "inf",
        3,
        &mut completion,
        CompletionKeys {
            tab: true,
            ..Default::default()
        },
        &[],
    );
    assert_eq!(
        action,
        CompletionKeyAction::Accept {
            input: "inf".to_string(),
            cursor: 3
        }
    );
    assert!(completion.is_none());

    // `pi`: sole candidate, Tab accepts identical text.
    let mut completion = None;
    let action = route_completion_keys(
        "pi",
        2,
        &mut completion,
        CompletionKeys {
            tab: true,
            ..Default::default()
        },
        &[],
    );
    assert_eq!(
        action,
        CompletionKeyAction::Accept {
            input: "pi".to_string(),
            cursor: 2
        }
    );

    // `e`: Tab opens the candidate list (including `e` itself).
    let mut completion = None;
    let action = route_completion_keys(
        "e",
        1,
        &mut completion,
        CompletionKeys {
            tab: true,
            ..Default::default()
        },
        &[],
    );
    assert_eq!(action, CompletionKeyAction::None);
    let popup = completion.expect("Tab opens popup for `e`");
    assert!(popup.candidates.iter().any(|c| c.text == "e"));

    // Session variable `a`: typing still never opens a popup; Tab exposes it.
    let vars = vec!["a".to_string()];
    let mut completion = None;
    let action = route_completion_keys(
        "a",
        1,
        &mut completion,
        CompletionKeys {
            enter: true,
            ..Default::default()
        },
        &vars,
    );
    assert_eq!(action, CompletionKeyAction::Submit);
    assert!(completion.is_none());

    let mut completion = None;
    let action = route_completion_keys(
        "a",
        1,
        &mut completion,
        CompletionKeys {
            tab: true,
            ..Default::default()
        },
        &vars,
    );
    assert_eq!(action, CompletionKeyAction::None);
    let popup = completion.expect("Tab opens popup for session variable `a`");
    assert!(popup.candidates.iter().any(|c| c.text == "a"));
}
