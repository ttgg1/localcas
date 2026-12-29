use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::fake::{FakeBehavior, FakeConfig, FakeConstants};
use super::protocol::{ConstantEntry, ErrorInfo, EvalKind};
use super::{
    BackendCapabilities, BackendEvent, BackendFeature, BackendHandle, BackendId, BackendRequest,
    BackendResult, BackendStatus, CancellationStrategy,
};

const EVENT_TIMEOUT: Duration = Duration::from_secs(2);

fn next_event(handle: &BackendHandle) -> BackendEvent {
    match handle.events().recv_timeout(EVENT_TIMEOUT) {
        Ok(event) => event,
        Err(RecvTimeoutError::Timeout) => panic!("timed out waiting for backend event"),
        Err(RecvTimeoutError::Disconnected) => panic!("backend event channel disconnected"),
    }
}

fn expect_startup_ready(handle: &BackendHandle, version: &str) {
    assert!(matches!(
        next_event(handle),
        BackendEvent::Status(BackendStatus::Starting)
    ));
    match next_event(handle) {
        BackendEvent::Status(BackendStatus::Ready { version: got }) => {
            assert_eq!(got, version);
        }
        other => panic!("expected Ready status, got {other:?}"),
    }
    assert!(matches!(
        next_event(handle),
        BackendEvent::ConstantsLoaded { outcome: Ok(_) }
    ));
}

fn ok_result(text: &str) -> BackendResult {
    BackendResult {
        ok: true,
        latex: Some(format!("\\text{{{text}}}")),
        text: Some(text.to_string()),
        stdout: String::new(),
        stderr: String::new(),
        image_path: None,
        plot_data: None,
        inspect_data: None,
        error: None,
    }
}

fn request(id: u64, kind: EvalKind, code: &str, name: Option<&str>) -> BackendRequest {
    BackendRequest {
        id,
        kind,
        code: code.to_string(),
        name: name.map(str::to_string),
        plot_path: None,
        plot_style: None,
        plot_params: None,
    }
}

#[test]
fn backend_ids_have_stable_string_ids_display_names_and_serde() {
    assert_eq!(BackendId::default(), BackendId::Sage);
    assert_eq!(BackendId::Sage.as_str(), "sage");
    assert_eq!(BackendId::SymPy.as_str(), "sympy");
    assert_eq!(BackendId::Maxima.as_str(), "maxima");
    assert_eq!(BackendId::Qalculate.as_str(), "qalculate");
    assert_eq!(BackendId::PariGp.as_str(), "pari_gp");
    assert_eq!(BackendId::Sage.display_name(), "SageMath");
    assert_eq!(BackendId::SymPy.display_name(), "SymPy");
    assert_eq!(BackendId::Maxima.display_name(), "Maxima");
    assert_eq!(BackendId::Qalculate.display_name(), "Qalculate!");
    assert_eq!(BackendId::PariGp.display_name(), "PARI/GP");
    assert_eq!(BackendId::Maxima.code_label(), "Maxima");
    assert_eq!(BackendId::Qalculate.code_label(), "Qalculate");
    assert_eq!(BackendId::PariGp.code_label(), "PARI/GP");
    assert_eq!(
        BackendId::ALL,
        [
            BackendId::Sage,
            BackendId::SymPy,
            BackendId::Maxima,
            BackendId::Qalculate,
            BackendId::PariGp
        ]
    );

    assert_eq!(
        serde_json::to_string(&BackendId::Sage).unwrap(),
        r#""sage""#
    );
    assert_eq!(
        serde_json::to_string(&BackendId::SymPy).unwrap(),
        r#""sympy""#
    );
    assert_eq!(
        serde_json::from_str::<BackendId>(r#""sage""#).unwrap(),
        BackendId::Sage
    );
    assert_eq!(
        serde_json::from_str::<BackendId>(r#""sympy""#).unwrap(),
        BackendId::SymPy
    );
    assert_eq!(
        serde_json::to_string(&BackendId::Maxima).unwrap(),
        r#""maxima""#
    );
    assert_eq!(
        serde_json::from_str::<BackendId>(r#""maxima""#).unwrap(),
        BackendId::Maxima
    );
    assert_eq!(
        BackendId::from_stable_id(" MAXIMA "),
        Some(BackendId::Maxima)
    );
    assert_eq!(
        serde_json::to_string(&BackendId::Qalculate).unwrap(),
        r#""qalculate""#
    );
    assert_eq!(
        serde_json::from_str::<BackendId>(r#""qalculate""#).unwrap(),
        BackendId::Qalculate
    );
    assert_eq!(
        BackendId::from_stable_id(" QALCULATE "),
        Some(BackendId::Qalculate)
    );
    assert_eq!(
        serde_json::to_string(&BackendId::PariGp).unwrap(),
        r#""pari_gp""#
    );
    assert_eq!(
        serde_json::from_str::<BackendId>(r#""pari_gp""#).unwrap(),
        BackendId::PariGp
    );
    assert_eq!(
        BackendId::from_stable_id(" PARI_GP "),
        Some(BackendId::PariGp)
    );
    assert_eq!("pari_gp".parse::<BackendId>().unwrap(), BackendId::PariGp);
    assert_eq!(
        "qalculate".parse::<BackendId>().unwrap(),
        BackendId::Qalculate
    );
    assert_eq!("maxima".parse::<BackendId>().unwrap(), BackendId::Maxima);
    assert_eq!(BackendId::from_stable_id(" Sage "), Some(BackendId::Sage));
    assert_eq!(
        BackendId::from_stable_id("unknown"),
        BackendId::custom("unknown")
    );
    assert_eq!(BackendId::from_stable_id("not-valid"), None);
    assert_eq!("sympy".parse::<BackendId>().unwrap(), BackendId::SymPy);

    let sage = BackendId::Sage.descriptor();
    assert_eq!(sage.id, BackendId::Sage);
    assert_eq!(sage.display_name, "SageMath");
    assert_eq!(sage.capabilities, BackendCapabilities::sage());
    let sympy = BackendId::SymPy.descriptor();
    assert_eq!(sympy.id, BackendId::SymPy);
    assert_eq!(sympy.display_name, "SymPy");
    assert_eq!(sympy.capabilities, BackendCapabilities::sympy());
    let maxima = BackendId::Maxima.descriptor();
    assert_eq!(maxima.id, BackendId::Maxima);
    assert_eq!(maxima.display_name, "Maxima");
    assert_eq!(maxima.capabilities, BackendCapabilities::maxima());
    let qalculate = BackendId::Qalculate.descriptor();
    assert_eq!(qalculate.id, BackendId::Qalculate);
    assert_eq!(qalculate.display_name, "Qalculate!");
    assert_eq!(qalculate.capabilities, BackendCapabilities::qalculate());
    let pari_gp = BackendId::PariGp.descriptor();
    assert_eq!(pari_gp.id, BackendId::PariGp);
    assert_eq!(pari_gp.display_name, "PARI/GP");
    assert_eq!(pari_gp.capabilities, BackendCapabilities::pari_gp());
}

#[test]
fn custom_backend_ids_validate_intern_serialize_and_fallback() {
    assert!(BackendId::custom("").is_none());
    assert!(BackendId::custom("Bad").is_none());
    assert!(BackendId::custom("bad-id").is_none());
    assert!(BackendId::custom("bad id").is_none());
    assert!(BackendId::custom(&"a".repeat(49)).is_none());
    let max = BackendId::custom(&"a".repeat(48)).expect("48-char slug ok");
    assert_eq!(max.as_str().len(), 48);

    let toy = BackendId::custom("toy_2").expect("valid custom id");
    assert!(!toy.is_builtin());
    assert!(BackendId::Sage.is_builtin());
    assert_eq!(toy, BackendId::custom("toy_2").unwrap());
    assert_eq!(toy.as_str(), "toy_2");
    assert_eq!(toy.display_name(), "toy_2");
    assert_eq!(toy.code_label(), "toy_2");
    assert_eq!(toy.to_string(), "toy_2");
    assert_eq!(BackendId::from_stable_id(" TOY_2 "), Some(toy));
    assert_eq!("toy_2".parse::<BackendId>().unwrap(), toy);
    assert_eq!(BackendId::from_stable_id("bad-id"), None);

    // Interner returns the same static string allocation for repeated ids.
    let first = BackendId::custom("intern_test").unwrap();
    let second = BackendId::custom("intern_test").unwrap();
    assert!(std::ptr::eq(first.as_str(), second.as_str()));

    assert_eq!(serde_json::to_string(&toy).unwrap(), r#""toy_2""#);
    assert_eq!(
        serde_json::from_str::<BackendId>(r#""toy_2""#).unwrap(),
        toy
    );
    assert!(serde_json::from_str::<BackendId>(r#""bad-id""#).is_err());

    let descriptor = toy.descriptor();
    assert_eq!(descriptor.id, toy);
    assert_eq!(descriptor.display_name, "toy_2");
    let capabilities = BackendCapabilities::for_backend(toy);
    assert_eq!(capabilities.backend, toy);
    assert_eq!(
        capabilities.cancellation_strategy,
        CancellationStrategy::None
    );
    for feature in BackendFeature::ALL {
        assert!(!capabilities.supports(feature));
    }
    assert_eq!(capabilities, descriptor.capabilities);

    let handle = BackendHandle::unsupported(toy);
    assert_eq!(handle.id(), toy);
    assert_eq!(handle.descriptor().id, toy);
    assert_eq!(handle.capabilities(), capabilities);
    match next_event(&handle) {
        BackendEvent::Status(BackendStatus::Error(message)) => {
            assert!(message.contains("toy_2"), "{message}");
        }
        other => panic!("expected error status, got {other:?}"),
    }
    handle.submit(request(1, EvalKind::Expression, "1 + 1", None));
    match next_event(&handle) {
        BackendEvent::Completed { id, outcome } => {
            assert_eq!(id, 1);
            let message = outcome.expect_err("unsupported backend errors");
            assert!(message.contains("toy_2"), "{message}");
        }
        other => panic!("expected completed error, got {other:?}"),
    }
    assert_eq!(handle.submitted_count(), 1);
}

#[test]
fn capabilities_report_pari_gp_subset_and_unsupported_remediation() {
    let pari_gp = BackendCapabilities::pari_gp();
    assert_eq!(pari_gp.backend, BackendId::PariGp);
    assert_eq!(pari_gp, BackendCapabilities::for_backend(BackendId::PariGp));
    assert_eq!(
        pari_gp.cancellation_strategy,
        CancellationStrategy::KillAndReplay
    );
    for feature in [
        BackendFeature::SymbolicEvaluation,
        BackendFeature::NumericEvaluation,
        BackendFeature::ExactRationals,
        BackendFeature::Matrices,
        BackendFeature::Complex,
        BackendFeature::Combinatorics,
        BackendFeature::SessionAssignments,
        BackendFeature::Replay,
    ] {
        assert!(
            pari_gp.supports(feature),
            "PARI/GP should support {feature:?}"
        );
    }
    for feature in [
        BackendFeature::Calculus,
        BackendFeature::Solve,
        BackendFeature::Odes,
        BackendFeature::Pdes,
        BackendFeature::Vectors,
        BackendFeature::Distributions,
        BackendFeature::Statistics,
        BackendFeature::Transforms,
        BackendFeature::UnitsConversions,
        BackendFeature::PhysicalConstants,
        BackendFeature::Plots,
        BackendFeature::RawCode,
        BackendFeature::AdvancedHelpers,
    ] {
        assert!(
            !pari_gp.supports(feature),
            "PARI/GP must not claim support for {feature:?}"
        );
        let message = pari_gp.unsupported_message(feature);
        assert!(message.contains("PARI/GP"), "{message}");
        assert!(message.contains("SageMath"), "{message}");
        assert!(message.contains("Settings"), "{message}");
        assert!(message.contains(feature.label()), "{message}");
    }
}

#[test]
fn capabilities_report_qalculate_subset_and_unsupported_remediation() {
    let qalculate = BackendCapabilities::qalculate();
    assert_eq!(qalculate.backend, BackendId::Qalculate);
    assert_eq!(
        qalculate,
        BackendCapabilities::for_backend(BackendId::Qalculate)
    );
    assert_eq!(
        qalculate.cancellation_strategy,
        CancellationStrategy::KillAndReplay
    );
    for feature in [
        BackendFeature::SymbolicEvaluation,
        BackendFeature::NumericEvaluation,
        BackendFeature::ExactRationals,
        BackendFeature::Calculus,
        BackendFeature::Solve,
        BackendFeature::Complex,
        BackendFeature::Combinatorics,
        BackendFeature::UnitsConversions,
        BackendFeature::PhysicalConstants,
        BackendFeature::SessionAssignments,
        BackendFeature::Replay,
    ] {
        assert!(
            qalculate.supports(feature),
            "Qalculate! should support {feature:?}"
        );
    }
    for feature in [
        BackendFeature::Matrices,
        BackendFeature::Odes,
        BackendFeature::Pdes,
        BackendFeature::Vectors,
        BackendFeature::Distributions,
        BackendFeature::Statistics,
        BackendFeature::Transforms,
        BackendFeature::Plots,
        BackendFeature::RawCode,
        BackendFeature::AdvancedHelpers,
    ] {
        assert!(
            !qalculate.supports(feature),
            "Qalculate! must not claim support for {feature:?}"
        );
        let message = qalculate.unsupported_message(feature);
        assert!(message.contains("Qalculate!"), "{message}");
        assert!(message.contains("SageMath"), "{message}");
        assert!(message.contains("Settings"), "{message}");
        assert!(message.contains(feature.label()), "{message}");
    }
}

#[test]
fn capabilities_report_maxima_subset_and_unsupported_remediation() {
    let maxima = BackendCapabilities::maxima();
    assert_eq!(maxima.backend, BackendId::Maxima);
    assert_eq!(maxima, BackendCapabilities::for_backend(BackendId::Maxima));
    assert_eq!(
        maxima.cancellation_strategy,
        CancellationStrategy::KillAndReplay
    );
    for feature in [
        BackendFeature::SymbolicEvaluation,
        BackendFeature::NumericEvaluation,
        BackendFeature::ExactRationals,
        BackendFeature::Calculus,
        BackendFeature::Matrices,
        BackendFeature::Solve,
        BackendFeature::Complex,
        BackendFeature::Combinatorics,
        BackendFeature::SessionAssignments,
        BackendFeature::Replay,
    ] {
        assert!(
            maxima.supports(feature),
            "Maxima should support {feature:?}"
        );
    }
    for feature in [
        BackendFeature::Odes,
        BackendFeature::Pdes,
        BackendFeature::Vectors,
        BackendFeature::Distributions,
        BackendFeature::Statistics,
        BackendFeature::Transforms,
        BackendFeature::UnitsConversions,
        BackendFeature::PhysicalConstants,
        BackendFeature::Plots,
        BackendFeature::RawCode,
        BackendFeature::AdvancedHelpers,
    ] {
        assert!(
            !maxima.supports(feature),
            "Maxima must not claim support for {feature:?}"
        );
        let message = maxima.unsupported_message(feature);
        assert!(message.contains("Maxima"), "{message}");
        assert!(message.contains("SageMath"), "{message}");
        assert!(message.contains("Settings"), "{message}");
        assert!(message.contains(feature.label()), "{message}");
    }
}

#[test]
fn capabilities_report_sage_full_support_and_sympy_honest_subset() {
    let sage = BackendCapabilities::sage();
    assert_eq!(sage.backend, BackendId::Sage);
    assert_eq!(
        sage.cancellation_strategy,
        CancellationStrategy::KillAndReplay
    );
    for feature in BackendFeature::ALL {
        assert!(sage.supports(feature), "Sage should support {feature:?}");
    }

    let sympy = BackendCapabilities::sympy();
    assert_eq!(sympy.backend, BackendId::SymPy);
    assert_eq!(
        sympy.cancellation_strategy,
        CancellationStrategy::KillAndReplay
    );
    for feature in [
        BackendFeature::SymbolicEvaluation,
        BackendFeature::NumericEvaluation,
        BackendFeature::ExactRationals,
        BackendFeature::Calculus,
        BackendFeature::Matrices,
        BackendFeature::Solve,
        BackendFeature::Vectors,
        BackendFeature::Complex,
        BackendFeature::Combinatorics,
        BackendFeature::PhysicalConstants,
        BackendFeature::SessionAssignments,
        BackendFeature::Replay,
    ] {
        assert!(sympy.supports(feature), "SymPy should support {feature:?}");
    }
    for feature in [
        BackendFeature::Odes,
        BackendFeature::Pdes,
        BackendFeature::Distributions,
        BackendFeature::Statistics,
        BackendFeature::Transforms,
        BackendFeature::UnitsConversions,
        BackendFeature::Plots,
        BackendFeature::RawCode,
        BackendFeature::AdvancedHelpers,
    ] {
        assert!(
            !sympy.supports(feature),
            "SymPy must not claim support for {feature:?}"
        );
        let message = sympy.unsupported_message(feature);
        assert!(
            message.contains("SymPy"),
            "message missing backend: {message}"
        );
        assert!(
            message.contains(feature.label()),
            "message missing feature: {message}"
        );
        assert!(
            message.contains("SageMath") && message.contains("Settings"),
            "message missing remediation: {message}"
        );
    }
}

#[test]
fn fake_lifecycle_reports_ready_version_and_descriptor() {
    let (handle, _control) = BackendHandle::fake(FakeConfig::sage().with_version("10.10"));
    assert_eq!(handle.id(), BackendId::Sage);
    assert_eq!(handle.descriptor().display_name, "SageMath");
    assert_eq!(handle.capabilities(), BackendCapabilities::sage());
    assert_eq!(handle.submitted_count(), 0);
    expect_startup_ready(&handle, "10.10");

    let (sympy, _control) = BackendHandle::fake(FakeConfig::sympy().with_version("1.14.0"));
    assert_eq!(sympy.id(), BackendId::SymPy);
    assert_eq!(sympy.descriptor().display_name, "SymPy");
    assert_eq!(sympy.capabilities(), BackendCapabilities::sympy());
    expect_startup_ready(&sympy, "1.14.0");

    let (maxima, _control) = BackendHandle::fake(FakeConfig::maxima());
    assert_eq!(maxima.id(), BackendId::Maxima);
    assert_eq!(maxima.descriptor().display_name, "Maxima");
    assert_eq!(maxima.capabilities(), BackendCapabilities::maxima());
    expect_startup_ready(&maxima, "Maxima 5.50.0");

    let (qalculate, _control) = BackendHandle::fake(FakeConfig::qalculate());
    assert_eq!(qalculate.id(), BackendId::Qalculate);
    assert_eq!(qalculate.descriptor().display_name, "Qalculate!");
    assert_eq!(qalculate.capabilities(), BackendCapabilities::qalculate());
    expect_startup_ready(&qalculate, "Qalculate! 5.13.1");

    let (pari_gp, _control) = BackendHandle::fake(FakeConfig::pari_gp());
    assert_eq!(pari_gp.id(), BackendId::PariGp);
    assert_eq!(pari_gp.descriptor().display_name, "PARI/GP");
    assert_eq!(pari_gp.capabilities(), BackendCapabilities::pari_gp());
    expect_startup_ready(&pari_gp, "PARI/GP 2.19.1");
}

#[test]
fn fake_health_failure_reports_error_and_fails_submissions() {
    let (handle, _control) = BackendHandle::fake(
        FakeConfig::sage().with_startup_error("failed to find a Sage-capable interpreter"),
    );
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Status(BackendStatus::Starting)
    ));
    match next_event(&handle) {
        BackendEvent::Status(BackendStatus::Error(message)) => {
            assert!(message.contains("failed to find"));
        }
        other => panic!("expected Error status, got {other:?}"),
    }
    assert!(handle.events().try_recv().is_err());

    handle.submit(request(7, EvalKind::Expression, "1 + 1", None));
    match next_event(&handle) {
        BackendEvent::Completed { id, outcome } => {
            assert_eq!(id, 7);
            let message = outcome.expect_err("error-state fake should fail submissions");
            assert!(message.contains("failed to find"));
        }
        other => panic!("expected Completed failure, got {other:?}"),
    }
    assert_eq!(handle.submitted_count(), 1);
}

#[test]
fn fake_evaluation_supports_result_variants_and_structured_errors() {
    let behavior = FakeBehavior::immediate(|request| match request.code.as_str() {
        "value" => Ok(BackendResult {
            ok: true,
            latex: Some("x^{2}".to_string()),
            text: Some("x^2".to_string()),
            stdout: "printed".to_string(),
            stderr: "warning".to_string(),
            image_path: None,
            plot_data: None,
            inspect_data: None,
            error: None,
        }),
        "plot" => Ok(BackendResult {
            ok: true,
            latex: None,
            text: None,
            stdout: String::new(),
            stderr: String::new(),
            image_path: Some("/tmp/fake-plot.png".to_string()),
            plot_data: None,
            inspect_data: None,
            error: None,
        }),
        "structured-error" => Ok(BackendResult {
            ok: false,
            latex: None,
            text: None,
            stdout: String::new(),
            stderr: String::new(),
            image_path: None,
            plot_data: None,
            inspect_data: None,
            error: Some(ErrorInfo {
                kind: "SyntaxError".to_string(),
                message: "invalid input".to_string(),
            }),
        }),
        "transport-error" => Err("worker process exited".to_string()),
        other => Err(format!("unexpected code {other}")),
    });
    let (handle, _control) = BackendHandle::fake(FakeConfig::sage().with_behavior(behavior));
    expect_startup_ready(&handle, "10.10");

    let mut plot_request = request(2, EvalKind::Plot, "plot", None);
    plot_request.plot_path = Some("/tmp/fake-plot.png".to_string());
    handle.submit(request(1, EvalKind::Expression, "value", None));
    handle.submit(plot_request);
    handle.submit(request(
        3,
        EvalKind::Assignment,
        "structured-error",
        Some("bad"),
    ));
    handle.submit(request(4, EvalKind::Expression, "transport-error", None));

    for (expected_id, code) in [(1_u64, "value"), (2, "plot")] {
        assert!(matches!(
            next_event(&handle),
            BackendEvent::Started { id } if id == expected_id
        ));
        match next_event(&handle) {
            BackendEvent::Completed { id, outcome } => {
                assert_eq!(id, expected_id);
                let result = outcome.expect("expected completed result");
                assert!(result.ok);
                if code == "value" {
                    assert_eq!(result.latex.as_deref(), Some("x^{2}"));
                    assert_eq!(result.text.as_deref(), Some("x^2"));
                    assert_eq!(result.stdout, "printed");
                    assert_eq!(result.stderr, "warning");
                } else {
                    assert_eq!(result.image_path.as_deref(), Some("/tmp/fake-plot.png"));
                }
            }
            other => panic!("expected Completed, got {other:?}"),
        }
    }

    assert!(matches!(
        next_event(&handle),
        BackendEvent::Started { id: 3 }
    ));
    match next_event(&handle) {
        BackendEvent::Completed { id: 3, outcome } => {
            let result = outcome.expect("structured error is a result, not transport failure");
            assert!(!result.ok);
            let error = result.error.expect("structured error details");
            assert_eq!(error.kind, "SyntaxError");
            assert_eq!(error.message, "invalid input");
        }
        other => panic!("expected Completed structured error, got {other:?}"),
    }

    assert!(matches!(
        next_event(&handle),
        BackendEvent::Started { id: 4 }
    ));
    match next_event(&handle) {
        BackendEvent::Completed { id: 4, outcome } => {
            assert_eq!(outcome, Err("worker process exited".to_string()));
        }
        other => panic!("expected Completed transport failure, got {other:?}"),
    }
    assert_eq!(handle.submitted_count(), 4);
}

#[test]
fn fake_unsupported_capability_yields_explicit_structured_error() {
    let capabilities = BackendCapabilities::sympy();
    let behavior = FakeBehavior::immediate(move |_request| {
        if capabilities.supports(BackendFeature::UnitsConversions) {
            Ok(ok_result("unexpected support"))
        } else {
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
                    kind: "UnsupportedCapability".to_string(),
                    message: capabilities.unsupported_message(BackendFeature::UnitsConversions),
                }),
            })
        }
    });
    let (handle, _control) = BackendHandle::fake(FakeConfig::sympy().with_behavior(behavior));
    expect_startup_ready(&handle, "1.14.0");

    handle.submit(request(11, EvalKind::Expression, "unit", None));
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Started { id: 11 }
    ));
    match next_event(&handle) {
        BackendEvent::Completed { id: 11, outcome } => {
            let result = outcome.expect("unsupported capability is a structured result");
            assert!(!result.ok);
            let error = result.error.expect("structured unsupported error");
            assert_eq!(error.kind, "UnsupportedCapability");
            assert!(error.message.contains("SymPy"));
            assert!(error.message.contains("SageMath"));
            assert!(error.message.contains("Settings"));
        }
        other => panic!("expected Completed, got {other:?}"),
    }
}

#[test]
fn fake_cancel_queued_and_running_requests_replays_and_warns() {
    let replayed = Arc::new(Mutex::new(Vec::<String>::new()));
    let recorded = replayed.clone();
    let behavior = FakeBehavior::manual(move |request| {
        recorded.lock().unwrap().push(request.code.clone());
        if request.code == "bad = 1" {
            Err("worker refused replay".to_string())
        } else {
            Ok(ok_result(&request.code))
        }
    });
    let (handle, control) = BackendHandle::fake(
        FakeConfig::sage()
            .with_version("10.10")
            .with_behavior(behavior),
    );
    expect_startup_ready(&handle, "10.10");

    handle.submit(request(1, EvalKind::Assignment, "a = 1", Some("a")));
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Started { id: 1 }
    ));
    assert!(control.complete_running(Ok(ok_result("a = 1"))));
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Completed {
            id: 1,
            outcome: Ok(_)
        }
    ));

    // A second request runs; a third queues behind it.
    handle.submit(request(2, EvalKind::Assignment, "b = 2", Some("b")));
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Started { id: 2 }
    ));
    handle.submit(request(3, EvalKind::Expression, "c + 1", None));
    assert!(handle.events().try_recv().is_err());
    assert_eq!(handle.submitted_count(), 3);

    handle.cancel(3);
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Cancelled { id: 3 }
    ));

    handle.cancel(2);
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Cancelled { id: 2 }
    ));
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Status(BackendStatus::Restarting)
    ));
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Status(BackendStatus::Ready { ref version }) if version == "10.10"
    ));
    assert_eq!(*replayed.lock().unwrap(), vec!["a = 1".to_string()]);

    // A completed assignment that later fails to replay emits a warning and
    // is dropped from the replay log.
    handle.submit(request(4, EvalKind::Assignment, "bad = 1", Some("bad")));
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Started { id: 4 }
    ));
    assert!(control.complete_running(Ok(ok_result("bad = 1"))));
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Completed {
            id: 4,
            outcome: Ok(_)
        }
    ));

    handle.submit(request(5, EvalKind::Expression, "slow()", None));
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Started { id: 5 }
    ));
    handle.cancel(5);
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Cancelled { id: 5 }
    ));
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Status(BackendStatus::Restarting)
    ));
    match next_event(&handle) {
        BackendEvent::ReplayWarning { message } => {
            assert!(message.contains("bad = 1"));
        }
        other => panic!("expected ReplayWarning, got {other:?}"),
    }
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Status(BackendStatus::Ready { .. })
    ));
}

#[test]
fn fake_constants_loaded_unavailable_and_error_outcomes() {
    let entry = ConstantEntry {
        name: "speed_of_light_in_vacuum".to_string(),
        title: "speed of light in vacuum".to_string(),
        aliases: vec!["c".to_string()],
        scipy_key: "speed of light in vacuum".to_string(),
        value: "299792458.0".to_string(),
        unit: "m s^-1".to_string(),
        uncertainty: "0.0".to_string(),
        relative_uncertainty: "0.0".to_string(),
    };
    let (available_handle, _control) = BackendHandle::fake(
        FakeConfig::sage().with_constants(FakeConstants::available("CODATA 2022", vec![entry])),
    );
    assert!(matches!(
        next_event(&available_handle),
        BackendEvent::Status(BackendStatus::Starting)
    ));
    assert!(matches!(
        next_event(&available_handle),
        BackendEvent::Status(BackendStatus::Ready { .. })
    ));
    match next_event(&available_handle) {
        BackendEvent::ConstantsLoaded { outcome } => {
            let catalog = outcome.expect("available catalog");
            assert!(catalog.available);
            assert_eq!(catalog.codata.as_deref(), Some("CODATA 2022"));
            assert_eq!(catalog.error, None);
            assert_eq!(catalog.scipy_entries().count(), 1);
            assert_eq!(catalog.sage_entries().count(), 12);
        }
        other => panic!("expected ConstantsLoaded, got {other:?}"),
    }
    available_handle.refresh_constants();
    assert!(matches!(
        next_event(&available_handle),
        BackendEvent::ConstantsLoaded { outcome: Ok(catalog) } if catalog.available
    ));

    let (unavailable_handle, _control) = BackendHandle::fake(
        FakeConfig::sage().with_constants(FakeConstants::unavailable("SciPy is missing")),
    );
    assert!(matches!(
        next_event(&unavailable_handle),
        BackendEvent::Status(BackendStatus::Starting)
    ));
    assert!(matches!(
        next_event(&unavailable_handle),
        BackendEvent::Status(BackendStatus::Ready { .. })
    ));
    match next_event(&unavailable_handle) {
        BackendEvent::ConstantsLoaded { outcome } => {
            let catalog = outcome.expect("unavailable is a successful catalog outcome");
            assert!(!catalog.available);
            assert_eq!(catalog.error.as_deref(), Some("SciPy is missing"));
            assert_eq!(catalog.scipy_entries().count(), 0);
            assert_eq!(catalog.sage_entries().count(), 12);
        }
        other => panic!("expected ConstantsLoaded, got {other:?}"),
    }

    let (error_handle, _control) = BackendHandle::fake(
        FakeConfig::sage().with_constants(FakeConstants::error("constants request failed")),
    );
    assert!(matches!(
        next_event(&error_handle),
        BackendEvent::Status(BackendStatus::Starting)
    ));
    assert!(matches!(
        next_event(&error_handle),
        BackendEvent::Status(BackendStatus::Ready { .. })
    ));
    assert!(matches!(
        next_event(&error_handle),
        BackendEvent::ConstantsLoaded { outcome: Err(message) } if message == "constants request failed"
    ));
}
