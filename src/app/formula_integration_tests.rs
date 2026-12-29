use crate::app::browser::FormulaCalculationRequest;
use crate::app::state::{HistoryEntry, Outcome, Session};
use crate::app::{BrowserAction, LocalCasApp};
use crate::cas::{BackendHandle, BackendId};
use crate::formulas::{
    formula_workbench, FormulaWorkbench, FormulaWorkbenchSession, FormulaWorkbenchState,
    WorkbenchStatus,
};
use crate::mathlang::CalculationKind;

use super::*;

fn completed_entry(id: u64, input: &str) -> HistoryEntry {
    HistoryEntry {
        id,
        backend: BackendId::Sage,
        input: input.to_string(),
        latex: None,
        sage_display: input.to_string(),
        kind: CalculationKind::Expression,
        outcome: Outcome::Value {
            latex: None,
            text: "old".to_string(),
            stdout: String::new(),
        },
        created_at_secs: 1,
    }
}

#[test]
fn formula_workbench_calculation_routes_without_history_or_editor_mutation() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.browser.open_formulas();
    assert!(app.browser.select_formula("mech-kinetic-energy"));
    let formula = app
        .browser
        .lookup_formula("mech-kinetic-energy")
        .expect("builtin formula")
        .clone();
    let FormulaWorkbench::Available(spec) = formula_workbench(&formula) else {
        panic!("kinetic energy must be evaluable");
    };
    let mut state = FormulaWorkbenchState::new(&spec);
    state.inputs[0].value = "2".into();
    state.inputs[1].value = "3".into();
    let input = state.validate_and_build(&spec).expect("expression built");
    let token = state.next_token();
    state.status = WorkbenchStatus::Pending;
    app.browser.formula_workbench = Some(FormulaWorkbenchSession {
        formula_id: "mech-kinetic-energy".to_string(),
        spec: *spec,
        state,
    });

    let history = vec![completed_entry(7, "1 + 1")];
    app.session = Session::new(history.clone());
    app.session.select(Some(7));
    app.input = "keep editing x^".to_string();
    app.compiled_input = None;
    app.diagnostics.clear();
    app.focus_input = false;
    let submitted_before = app.bridge.submitted_count();

    app.apply_browser_action(BrowserAction {
        formula_calculation: Some(FormulaCalculationRequest {
            formula_id: "mech-kinetic-energy".to_string(),
            token,
            input,
        }),
        ..Default::default()
    });
    assert_eq!(app.bridge.submitted_count(), submitted_before + 1);
    assert_eq!(app.session.entries, history);
    assert_eq!(app.session.selected, Some(7));
    assert_eq!(app.input, "keep editing x^");
    assert!(!app.focus_input);
    assert_eq!(app.formula_calculation_routes.len(), 1);
    let (request_id, route) = app
        .formula_calculation_routes
        .iter()
        .next()
        .map(|(id, route)| (*id, route.clone()))
        .expect("route recorded");
    assert!(request_id >= FORMULA_REQUEST_ID_BASE);
    assert_eq!(route.formula_id, "mech-kinetic-energy");
    assert_eq!(route.token, token);

    app.poll_bridge_events();
    assert!(app.formula_calculation_routes.is_empty());
    let session = app.browser.formula_workbench.as_ref().expect("session");
    let WorkbenchStatus::Success { text, .. } = &session.state.status else {
        panic!("expected success, got {:?}", session.state.status);
    };
    assert!(text.contains("__localcas_quantity__"), "{text}");
    assert_eq!(app.session.entries, history);
    assert_eq!(app.session.selected, Some(7));
    assert_eq!(app.input, "keep editing x^");
}

#[test]
fn formula_workbench_lowering_failure_reports_inline_without_submitting() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.browser.open_formulas();
    app.browser.select_formula("mech-kinetic-energy");
    let formula = app
        .browser
        .lookup_formula("mech-kinetic-energy")
        .expect("builtin formula")
        .clone();
    let FormulaWorkbench::Available(spec) = formula_workbench(&formula) else {
        panic!("kinetic energy must be evaluable");
    };
    let mut state = FormulaWorkbenchState::new(&spec);
    let token = state.next_token();
    state.status = WorkbenchStatus::Pending;
    app.browser.formula_workbench = Some(FormulaWorkbenchSession {
        formula_id: "mech-kinetic-energy".to_string(),
        spec: *spec,
        state,
    });
    let submitted_before = app.bridge.submitted_count();
    app.apply_browser_action(BrowserAction {
        formula_calculation: Some(FormulaCalculationRequest {
            formula_id: "mech-kinetic-energy".to_string(),
            token,
            input: "1 +".to_string(),
        }),
        ..Default::default()
    });
    assert_eq!(app.bridge.submitted_count(), submitted_before);
    assert!(app.formula_calculation_routes.is_empty());
    assert!(app.session.entries.is_empty());
    let session = app.browser.formula_workbench.as_ref().expect("session");
    match &session.state.status {
        WorkbenchStatus::Error(message) => {
            assert!(
                !message.trim().is_empty(),
                "error message must be non-empty"
            );
        }
        other => panic!("expected inline error, got {other:?}"),
    }
}

#[test]
fn formula_workbench_manifest_backend_switch_cancels_pending_route_and_invalidates_state() {
    use crate::cas::fake::{FakeBehavior, FakeConfig};

    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    app.browser.open_formulas();
    assert!(app.browser.select_formula("mech-kinetic-energy"));
    let formula = app
        .browser
        .lookup_formula("mech-kinetic-energy")
        .expect("builtin formula")
        .clone();
    let FormulaWorkbench::Available(spec) = formula_workbench(&formula) else {
        panic!("kinetic energy must be evaluable");
    };
    app.browser
        .start_formula_workbench_session("mech-kinetic-energy".to_string(), *spec);
    let (token, input) = {
        let session = app.browser.formula_workbench.as_mut().expect("session");
        session.state.inputs[0].value = "2".into();
        session.state.inputs[1].value = "3".into();
        let input = session
            .state
            .validate_and_build(&session.spec)
            .expect("expression built");
        let token = session.state.next_token();
        session.state.status = WorkbenchStatus::Pending;
        (token, input)
    };
    app.apply_browser_action(BrowserAction {
        formula_calculation: Some(FormulaCalculationRequest {
            formula_id: "mech-kinetic-energy".to_string(),
            token,
            input,
        }),
        ..Default::default()
    });
    assert_eq!(app.formula_calculation_routes.len(), 1);

    let (handle, _control) =
        BackendHandle::fake(FakeConfig::sympy().with_behavior(FakeBehavior::ok()));
    app.switch_backend(BackendId::SymPy, handle);

    assert!(app.formula_calculation_routes.is_empty());
    let session = app
        .browser
        .formula_workbench
        .as_ref()
        .expect("workbench session remains selected");
    match &session.state.status {
        WorkbenchStatus::Error(message) => {
            assert!(
                message.contains("backend changed") || message.contains("cancelled"),
                "{message}"
            );
        }
        other => panic!("expected cancelled workbench error, got {other:?}"),
    }
    assert!(
        !app.browser.apply_formula_workbench_success(
            "mech-kinetic-energy",
            token,
            "stale".into(),
            None
        ),
        "stale in-flight result must be discarded after manifest backend switch"
    );
}
