use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use localcas::cas::protocol::ErrorInfo;
use localcas::cas::{
    load_manifest, probe_manifest, BackendEvent, BackendHandle, BackendManifest, BackendRequest,
    BackendResult, BackendStatus, EvalKind, JULIA_MANIFEST_TOML,
};
const WAIT_TIMEOUT: Duration = Duration::from_secs(30);
const JULIA_CONSTANTS_UNAVAILABLE: &str = "Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants.";
static NEXT_DIR: AtomicU64 = AtomicU64::new(0);
static JULIA_AVAILABLE: OnceLock<bool> = OnceLock::new();

fn julia_manifest() -> BackendManifest {
    load_manifest(JULIA_MANIFEST_TOML).expect("Julia manifest validates")
}

fn julia_available() -> bool {
    *JULIA_AVAILABLE.get_or_init(|| {
        let manifest = julia_manifest();
        match probe_manifest(&manifest, None) {
            Ok(probe) => {
                eprintln!(
                    "Julia backend integration environment: version={:?} detail={:?}",
                    probe.version, probe.detail
                );
                true
            }
            Err(err) => {
                eprintln!("skipping Julia backend integration tests: {err}");
                false
            }
        }
    })
}

struct Harness {
    bridge: BackendHandle,
    plot_dir: PathBuf,
    log: Vec<BackendEvent>,
}

impl Harness {
    fn spawn() -> Self {
        let manifest = julia_manifest();
        let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let plot_dir =
            std::env::temp_dir().join(format!("localcas-julia-backend-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&plot_dir);
        let _ = std::fs::create_dir_all(&plot_dir);
        let bridge =
            BackendHandle::spawn_manifest(&manifest, None, None, plot_dir.clone(), Arc::new(|| {}))
                .expect("spawn Julia manifest backend");
        Self {
            bridge,
            plot_dir,
            log: Vec::new(),
        }
    }

    fn wait_for(
        &mut self,
        description: &str,
        pred: impl Fn(&BackendEvent) -> bool,
    ) -> BackendEvent {
        let deadline = Instant::now() + WAIT_TIMEOUT;
        loop {
            let now = Instant::now();
            if now >= deadline {
                panic!(
                    "timed out waiting for {description}; events so far: {:#?}",
                    self.log
                );
            }
            match self.bridge.events().recv_timeout(deadline - now) {
                Ok(event) => {
                    self.log.push(event.clone());
                    if pred(&event) {
                        return event;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    panic!(
                        "timed out waiting for {description}; events so far: {:#?}",
                        self.log
                    );
                }
                Err(RecvTimeoutError::Disconnected) => {
                    panic!(
                        "bridge event channel disconnected while waiting for {description}; events so far: {:#?}",
                        self.log
                    );
                }
            }
        }
    }

    fn submit_direct(&self, id: u64, kind: EvalKind, code: &str, name: Option<&str>) {
        self.bridge.submit(BackendRequest {
            id,
            kind,
            code: code.to_string(),
            name: name.map(str::to_string),
            plot_path: None,
            plot_style: None,
        });
    }

    fn expect_ready_with_constants(&mut self) -> String {
        self.wait_for("Status(Starting)", |event| {
            matches!(event, BackendEvent::Status(BackendStatus::Starting))
        });
        let version = match self.wait_for("Status(Ready)", |event| {
            matches!(event, BackendEvent::Status(BackendStatus::Ready { .. }))
        }) {
            BackendEvent::Status(BackendStatus::Ready { version }) => version,
            _ => unreachable!(),
        };
        let outcome = match self.wait_for("ConstantsLoaded", |event| {
            matches!(event, BackendEvent::ConstantsLoaded { .. })
        }) {
            BackendEvent::ConstantsLoaded { outcome } => outcome,
            _ => unreachable!(),
        };
        let catalog = outcome.expect("constants outcome");
        assert!(!catalog.available);
        assert!(catalog.entries.is_empty());
        assert_eq!(catalog.error.as_deref(), Some(JULIA_CONSTANTS_UNAVAILABLE));
        version
    }

    fn expect_started(&mut self, id: u64) {
        self.wait_for(
            &format!("Started id {id}"),
            |event| matches!(event, BackendEvent::Started { id: got } if *got == id),
        );
    }

    fn expect_completed(&mut self, id: u64) -> Result<BackendResult, String> {
        let event = self.wait_for(
            &format!("Completed id {id}"),
            |event| matches!(event, BackendEvent::Completed { id: got, .. } if *got == id),
        );
        match event {
            BackendEvent::Completed { outcome, .. } => outcome,
            _ => unreachable!(),
        }
    }

    fn expect_direct_ok(
        &mut self,
        id: u64,
        kind: EvalKind,
        code: &str,
        name: Option<&str>,
    ) -> BackendResult {
        self.submit_direct(id, kind, code, name);
        self.expect_started(id);
        let result = self
            .expect_completed(id)
            .unwrap_or_else(|err| panic!("request {id} transport failure: {err}"));
        assert!(
            result.ok,
            "request {id} ({code}) failed: {:?} (events: {:#?})",
            result.error, self.log
        );
        result
    }

    fn expect_direct_error(
        &mut self,
        id: u64,
        kind: EvalKind,
        code: &str,
        name: Option<&str>,
        expected_error_kind: &str,
    ) -> ErrorInfo {
        self.submit_direct(id, kind, code, name);
        self.expect_started(id);
        let result = self
            .expect_completed(id)
            .unwrap_or_else(|err| panic!("request {id} transport failure: {err}"));
        assert!(!result.ok, "direct request {code:?} should fail");
        let error = result.error.expect("direct error details");
        assert_eq!(
            error.kind, expected_error_kind,
            "{code:?}: {}",
            error.message
        );
        assert!(
            error.message.contains("Julia"),
            "{code:?}: {}",
            error.message
        );
        assert!(
            !error.message.contains("Traceback"),
            "{code:?}: {}",
            error.message
        );
        error
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.bridge.shutdown();
        let _ = std::fs::remove_dir_all(&self.plot_dir);
    }
}

#[test]
fn direct_validation_rejects_injection_and_expression_non_mutation() {
    if !julia_available() {
        return;
    }
    let mut h = Harness::spawn();
    let version = h.expect_ready_with_constants();
    assert!(version.starts_with("Julia "), "{version}");

    let assigned = h.expect_direct_ok(1, EvalKind::Assignment, "7", Some("x"));
    assert_eq!(assigned.text.as_deref(), Some("x = 7"));
    assert_eq!(
        h.expect_direct_ok(2, EvalKind::Expression, "x*3", None)
            .text
            .as_deref(),
        Some("21")
    );
    h.expect_direct_error(
        3,
        EvalKind::Assignment,
        "1",
        Some("LC_SESSION_VARS"),
        "ValueError",
    );

    for (id, code) in [
        (10_u64, "(mktempdir)()"),
        (11, "(readlines)()"),
        (12, "(getfield)(1, 2)"),
        (13, "(sin)(pi/2)"),
        (14, "mktempdir"),
        (15, "getfield"),
        (16, "x -> x + 1"),
        (17, "x >>= 1"),
        (18, "x <<= 1"),
        (19, "x >>>= 1"),
        (20, "x += 1"),
        (21, "x = 1"),
    ] {
        let error = h.expect_direct_error(id, EvalKind::Expression, code, None, "ValueError");
        assert!(!error.message.is_empty(), "{code}");
    }

    assert_eq!(
        h.expect_direct_ok(30, EvalKind::Expression, "x", None)
            .text
            .as_deref(),
        Some("7")
    );
    assert_eq!(
        h.expect_direct_ok(31, EvalKind::Expression, "x*2", None)
            .text
            .as_deref(),
        Some("14")
    );
}

#[test]
fn failed_assignments_do_not_leak_and_zero_column_matrix_is_supported() {
    if !julia_available() {
        return;
    }
    let mut h = Harness::spawn();
    h.expect_ready_with_constants();
    assert_eq!(
        h.expect_direct_ok(1, EvalKind::Assignment, "7", Some("x"))
            .text
            .as_deref(),
        Some("x = 7")
    );

    let eval_failure =
        h.expect_direct_error(2, EvalKind::Assignment, "sqrt(-1)", Some("x"), "JuliaError");
    assert!(
        eval_failure.message.contains("Julia error:"),
        "{}",
        eval_failure.message
    );
    assert_eq!(
        h.expect_direct_ok(3, EvalKind::Expression, "x", None)
            .text
            .as_deref(),
        Some("7")
    );

    let too_large = "big(2)^15000000";
    let oversized =
        h.expect_direct_error(4, EvalKind::Assignment, too_large, Some("x"), "JuliaError");
    assert!(
        oversized.message.contains("result is too large to return"),
        "{}",
        oversized.message
    );
    assert_eq!(
        h.expect_direct_ok(5, EvalKind::Expression, "x", None)
            .text
            .as_deref(),
        Some("7")
    );

    let leaked = h.expect_direct_error(
        6,
        EvalKind::Assignment,
        too_large,
        Some("leaked"),
        "JuliaError",
    );
    assert!(
        leaked.message.contains("result is too large to return"),
        "{}",
        leaked.message
    );
    let unknown = h.expect_direct_error(7, EvalKind::Expression, "leaked", None, "ValueError");
    assert!(
        unknown.message.contains("unknown identifier `leaked`"),
        "{}",
        unknown.message
    );

    let empty_matrix = h.expect_direct_ok(8, EvalKind::Expression, "transpose([])", None);
    assert_eq!(empty_matrix.text.as_deref(), Some("[]"));
    assert!(
        empty_matrix
            .latex
            .as_deref()
            .is_some_and(|latex| latex.contains("\\begin{pmatrix}")),
        "{:?}",
        empty_matrix.latex
    );
    let matrix_assignment = h.expect_direct_ok(9, EvalKind::Assignment, "transpose([])", Some("A"));
    assert_eq!(matrix_assignment.text.as_deref(), Some("A = []"));
    assert_eq!(
        h.expect_direct_ok(10, EvalKind::Expression, "x", None)
            .text
            .as_deref(),
        Some("7")
    );
}
