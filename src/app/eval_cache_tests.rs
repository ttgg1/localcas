use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use super::*;
use crate::cas::fake::{FakeBehavior, FakeConfig};
use crate::cas::{BackendResult, ErrorInfo};

fn value_outcome(entry: &HistoryEntry) -> &Outcome {
    &entry.outcome
}

fn settle_events(app: &mut LocalCasApp) {
    app.poll_bridge_events();
}

#[test]
fn repeated_expression_reuses_cached_result_without_duplicate_worker_submit() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    settle_events(&mut app);

    app.submit_derived_input("1 + 1".to_string());
    assert_eq!(app.session.entries.len(), 1);
    assert_eq!(app.bridge.submitted_count(), 1);
    settle_events(&mut app);
    let first_outcome = app.session.entries[0].outcome.clone();
    assert!(matches!(first_outcome, Outcome::Value { .. }));
    let first_id = app.session.entries[0].id;

    app.submit_derived_input("1 + 1".to_string());
    assert_eq!(app.session.entries.len(), 2);
    assert_eq!(app.bridge.submitted_count(), 1, "cache hit must not submit");
    let second = app.session.entries.last().expect("second entry");
    assert_ne!(second.id, first_id);
    assert_eq!(second.outcome, first_outcome);
    assert_eq!(app.session.selected, Some(second.id));
    assert_eq!(second.input, "1 + 1");
    assert_eq!(second.backend, BackendId::Sage);
}

#[test]
fn session_mutation_and_backend_switch_invalidate_cached_results() {
    let ctx = egui::Context::default();
    let mut app = LocalCasApp::test_app(&ctx);
    settle_events(&mut app);

    app.submit_derived_input("1 + 1".to_string());
    settle_events(&mut app);
    app.submit_derived_input("1 + 1".to_string());
    assert_eq!(app.bridge.submitted_count(), 1);

    // Assignment mutates the namespace revision and clears prior results.
    app.submit_derived_input("a = 2".to_string());
    assert_eq!(app.bridge.submitted_count(), 2);
    settle_events(&mut app);
    app.submit_derived_input("1 + 1".to_string());
    assert_eq!(app.bridge.submitted_count(), 3);
    settle_events(&mut app);

    // Switching backend clears results and keys under the new backend.
    let (handle, _control) =
        BackendHandle::fake(FakeConfig::sympy().with_behavior(FakeBehavior::ok()));
    app.switch_backend(BackendId::SymPy, handle);
    settle_events(&mut app);
    app.submit_derived_input("1 + 1".to_string());
    assert_eq!(app.bridge.submitted_count(), 1);
    settle_events(&mut app);
    let last = app.session.entries.last().expect("entry");
    assert_eq!(last.backend, BackendId::SymPy);
    assert!(matches!(value_outcome(last), Outcome::Value { .. }));
}

#[test]
fn worker_error_and_cancel_invalidate_cached_results() {
    let ctx = egui::Context::default();
    let fail_next = Arc::new(AtomicBool::new(false));
    let fail_flag = fail_next.clone();
    let (handle, _control) = BackendHandle::fake(FakeConfig::sage().with_behavior(
        FakeBehavior::immediate(move |request| {
            if fail_flag.swap(false, Ordering::SeqCst) {
                Ok(BackendResult {
                    ok: false,
                    latex: None,
                    text: None,
                    stdout: String::new(),
                    stderr: String::new(),
                    image_path: None,
                    plot_data: None,
                    inspect_data: None,
                    error: Some(ErrorInfo {
                        kind: "EvalError".to_string(),
                        message: "boom".to_string(),
                    }),
                })
            } else {
                Ok(BackendResult {
                    ok: true,
                    latex: None,
                    text: Some(request.code.clone()),
                    stdout: String::new(),
                    stderr: String::new(),
                    image_path: None,
                    plot_data: None,
                    inspect_data: None,
                    error: None,
                })
            }
        }),
    ));
    let mut app = LocalCasApp::test_app(&ctx);
    app.bridge = handle;
    settle_events(&mut app);

    app.submit_derived_input("2 + 2".to_string());
    settle_events(&mut app);
    app.submit_derived_input("2 + 2".to_string());
    assert_eq!(app.bridge.submitted_count(), 1);

    fail_next.store(true, Ordering::SeqCst);
    app.submit_derived_input("2 + 3".to_string());
    settle_events(&mut app);
    assert!(matches!(
        app.session.entries.last().map(|entry| &entry.outcome),
        Some(Outcome::Error { .. })
    ));
    app.submit_derived_input("2 + 2".to_string());
    assert_eq!(
        app.bridge.submitted_count(),
        3,
        "error must invalidate earlier cached result"
    );
    settle_events(&mut app);

    let (manual_handle, control) =
        BackendHandle::fake(FakeConfig::sage().with_behavior(FakeBehavior::manual_ok()));
    app.switch_backend(BackendId::Sage, manual_handle);
    settle_events(&mut app);
    let ok_result = BackendResult {
        ok: true,
        latex: None,
        text: Some("cached".to_string()),
        stdout: String::new(),
        stderr: String::new(),
        image_path: None,
        plot_data: None,
        inspect_data: None,
        error: None,
    };
    app.submit_derived_input("4 + 4".to_string());
    assert!(control.complete_running(Ok(ok_result)));
    settle_events(&mut app);
    app.submit_derived_input("4 + 4".to_string());
    assert_eq!(app.bridge.submitted_count(), 1);

    app.submit_derived_input("5 + 5".to_string());
    assert_eq!(app.bridge.submitted_count(), 2);
    let pending_id = app
        .session
        .entries
        .iter()
        .rev()
        .find(|entry| matches!(entry.outcome, Outcome::Pending))
        .map(|entry| entry.id)
        .expect("pending request");
    app.bridge.cancel(pending_id);
    settle_events(&mut app);
    assert!(matches!(
        app.session
            .entries
            .iter()
            .find(|entry| entry.id == pending_id)
            .map(|entry| &entry.outcome),
        Some(Outcome::Cancelled)
    ));
    app.submit_derived_input("4 + 4".to_string());
    assert_eq!(
        app.bridge.submitted_count(),
        3,
        "cancel must invalidate cached results"
    );
}
