use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use localcas::cas::pari_gp::{constants_unavailable_message, discover_pari_gp_interpreter};
use localcas::cas::{
    BackendCapabilities, BackendDescriptor, BackendEvent, BackendHandle, BackendId,
    BackendLowering, BackendRequest, BackendResult, BackendStatus, EvalKind, PariGpLowering,
};
use localcas::mathlang::CalculationKind;

const WAIT_TIMEOUT: Duration = Duration::from_secs(30);
static NEXT_DIR: AtomicU64 = AtomicU64::new(0);
static PARI_GP_AVAILABLE: OnceLock<bool> = OnceLock::new();

fn pari_gp_available() -> bool {
    *PARI_GP_AVAILABLE.get_or_init(|| match discover_pari_gp_interpreter(None) {
        Ok(_) => true,
        Err(err) => {
            eprintln!("skipping PARI/GP backend integration tests: {err}");
            false
        }
    })
}

struct Harness {
    bridge: BackendHandle,
    plot_dir: PathBuf,
    log: Vec<BackendEvent>,
}

impl Harness {
    fn spawn(gp_path: Option<String>) -> Self {
        let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let plot_dir = std::env::temp_dir().join(format!(
            "localcas-pari-gp-bridge-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&plot_dir);
        let _ = std::fs::create_dir_all(&plot_dir);
        let bridge = BackendHandle::spawn_pari_gp(gp_path, plot_dir.clone(), Arc::new(|| {}));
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

    fn submit(&self, request: BackendRequest) {
        self.bridge.submit(request);
    }

    fn cancel(&self, id: u64) {
        self.bridge.cancel(id);
    }

    fn submit_input(&mut self, id: u64, input: &str) {
        let lowered = PariGpLowering::new()
            .lower(input)
            .unwrap_or_else(|diagnostics| panic!("lowering {input:?} failed: {diagnostics:?}"));
        let (kind, name) = match lowered.kind {
            CalculationKind::Expression => (EvalKind::Expression, None),
            CalculationKind::Assignment { name } => (EvalKind::Assignment, Some(name)),
            CalculationKind::Plot => panic!("plot input should not lower: {input}"),
            CalculationKind::RawSage => panic!("raw input should not lower: {input}"),
            CalculationKind::Constant { .. } => {
                panic!("constant declaration should not lower: {input}")
            }
        };
        self.submit(BackendRequest {
            id,
            kind,
            code: lowered.code,
            name,
            plot_path: None,
            plot_style: None,
            plot_params: None,
        });
    }

    fn expect_startup_ready(&mut self) -> String {
        self.wait_for("Status(Starting)", |event| {
            matches!(event, BackendEvent::Status(BackendStatus::Starting))
        });
        match self.wait_for("Status(Ready)", |event| {
            matches!(event, BackendEvent::Status(BackendStatus::Ready { .. }))
        }) {
            BackendEvent::Status(BackendStatus::Ready { version }) => version,
            _ => unreachable!(),
        }
    }

    fn expect_constants(&mut self) -> Result<localcas::constants::ConstantsCatalog, String> {
        match self.wait_for("ConstantsLoaded", |event| {
            matches!(event, BackendEvent::ConstantsLoaded { .. })
        }) {
            BackendEvent::ConstantsLoaded { outcome } => outcome,
            _ => unreachable!(),
        }
    }

    fn expect_ready_with_constants(&mut self) -> String {
        let version = self.expect_startup_ready();
        let _ = self.expect_constants().expect("constants outcome");
        version
    }

    fn expect_started(&mut self, id: u64) {
        self.wait_for(
            &format!("Started id {id}"),
            |event| matches!(event, BackendEvent::Started { id: got } if *got == id),
        );
    }

    fn expect_cancelled(&mut self, id: u64) {
        self.wait_for(
            &format!("Cancelled id {id}"),
            |event| matches!(event, BackendEvent::Cancelled { id: got } if *got == id),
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

    fn expect_ok(&mut self, id: u64) -> BackendResult {
        let result = self
            .expect_completed(id)
            .unwrap_or_else(|err| panic!("request {id} transport failure: {err}"));
        assert!(
            result.ok,
            "request {id} failed: {:?} (events: {:#?})",
            result.error, self.log
        );
        result
    }

    fn expect_input_ok(&mut self, id: u64, input: &str) -> BackendResult {
        self.submit_input(id, input);
        self.expect_started(id);
        self.expect_ok(id)
    }

    fn expect_input_result(&mut self, id: u64, input: &str) -> BackendResult {
        self.submit_input(id, input);
        self.expect_started(id);
        self.expect_completed(id)
            .unwrap_or_else(|err| panic!("request {id} transport failure: {err}"))
    }

    fn expect_input_text(&mut self, id: u64, input: &str) -> String {
        self.expect_input_ok(id, input)
            .text
            .unwrap_or_else(|| panic!("request {id} ({input}) had no text"))
    }

    fn drain_for(&mut self, duration: Duration) -> Vec<BackendEvent> {
        let deadline = Instant::now() + duration;
        let mut extra = Vec::new();
        loop {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            match self.bridge.events().recv_timeout(deadline - now) {
                Ok(event) => {
                    self.log.push(event.clone());
                    extra.push(event);
                }
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        extra
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.bridge.shutdown();
        let _ = std::fs::remove_dir_all(&self.plot_dir);
    }
}

fn eval_req(id: u64, kind: EvalKind, code: &str, name: Option<&str>) -> BackendRequest {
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

fn expect_direct_error(
    h: &mut Harness,
    id: u64,
    kind: EvalKind,
    code: &str,
    name: Option<&str>,
    expected_error_kind: &str,
) -> localcas::cas::protocol::ErrorInfo {
    h.submit(eval_req(id, kind, code, name));
    h.expect_started(id);
    let result = h
        .expect_completed(id)
        .unwrap_or_else(|err| panic!("request {id} transport failure: {err}"));
    assert!(!result.ok, "direct request {code:?} should fail");
    let error = result.error.expect("direct error details");
    assert_eq!(
        error.kind, expected_error_kind,
        "{code:?}: {}",
        error.message
    );
    error
}

#[test]
fn handshake_version_capabilities_and_constants_shape() {
    if !pari_gp_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    assert_eq!(h.bridge.id(), BackendId::PariGp);
    assert_eq!(h.bridge.descriptor(), BackendDescriptor::pari_gp());
    assert_eq!(h.bridge.capabilities(), BackendCapabilities::pari_gp());
    assert_eq!(h.bridge.capabilities().backend, BackendId::PariGp);
    assert!(h.bridge.capabilities().matrices);
    assert!(h.bridge.capabilities().complex);
    assert!(h.bridge.capabilities().combinatorics);
    assert!(!h.bridge.capabilities().calculus);
    assert!(!h.bridge.capabilities().solve);
    assert!(!h.bridge.capabilities().units_conversions);
    assert!(!h.bridge.capabilities().physical_constants);
    assert!(!h.bridge.capabilities().plots);
    assert!(!h.bridge.capabilities().raw_code);

    let version = h.expect_startup_ready();
    assert_eq!(version, "PARI/GP 2.19.1");

    let catalog = h.expect_constants().expect("constants catalog outcome");
    assert!(!catalog.available);
    assert_eq!(catalog.codata, None);
    assert!(catalog.entries.is_empty());
    assert_eq!(catalog.sage_entries().count(), 0);
    assert_eq!(catalog.scipy_entries().count(), 0);
    assert_eq!(catalog.qalculate_catalog_entries().count(), 0);
    assert_eq!(
        catalog.error.as_deref(),
        Some(constants_unavailable_message())
    );
    assert!(catalog.error.as_deref().is_some_and(|message| {
        message.contains("PARI/GP") && message.contains("SageMath") && message.contains("Settings")
    }));

    h.bridge.refresh_constants();
    let refreshed = h.expect_constants().expect("refreshed catalog outcome");
    assert!(!refreshed.available);
    assert!(refreshed.entries.is_empty());
    assert_eq!(
        refreshed.error.as_deref(),
        Some(constants_unavailable_message())
    );
}

#[test]
fn evaluates_arithmetic_rationals_decimals_factorials_and_symbolic_algebra() {
    if !pari_gp_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    assert_eq!(h.expect_input_text(1, "2 + 2"), "4");
    assert_eq!(h.expect_input_text(2, "1/3"), "1/3");
    assert_eq!(h.expect_input_text(3, "1/2 + 1/3"), "5/6");
    assert_eq!(h.expect_input_text(4, "1.5 + 2"), "3.5");
    assert_eq!(
        h.expect_input_text(5, "2^100"),
        "1267650600228229401496703205376"
    );
    let sqrt_two = h.expect_input_text(6, "2^0.5");
    assert!(
        sqrt_two.starts_with("1.414213562373"),
        "unexpected friendly decimal: {sqrt_two:?}"
    );
    assert!(!sqrt_two.contains('~'), "{sqrt_two:?}");
    assert!(!sqrt_two.contains("0.E-"), "{sqrt_two:?}");

    assert_eq!(h.expect_input_text(7, "5!"), "120");
    assert_eq!(h.expect_input_text(8, "factorial(5)"), "120");
    assert_eq!(h.expect_input_text(9, "0!"), "1");

    assert_eq!(h.expect_input_text(10, "x + 1"), "x + 1");
    assert_eq!(h.expect_input_text(11, "(x + 1)^2"), "x^2 + 2*x + 1");
    assert_eq!(
        h.expect_input_text(12, "simplify((x^2 - 1)/(x - 1))"),
        "x + 1"
    );
    assert_eq!(h.expect_input_text(13, "factor(12)"), "2^2 * 3");
    let factored = h.expect_input_text(14, "factor(x^2 - 1)");
    assert!(
        factored.contains("x - 1") && factored.contains("x + 1"),
        "unexpected factor output: {factored:?}"
    );
    assert!(!factored.contains("Mat("), "{factored:?}");
    assert!(!factored.contains(';'), "{factored:?}");
    assert_eq!(h.expect_input_text(15, "foo^2 - 1"), "foo^2 - 1");

    let symbolic = h.expect_input_ok(16, "x^2 + 1");
    assert_eq!(symbolic.text.as_deref(), Some("x^2 + 1"));
    assert!(symbolic.stdout.is_empty());
    assert!(symbolic.stderr.is_empty());
    assert_eq!(symbolic.image_path, None);

    // GP equality uses `==` (`=` would be an assignment/syntax error). The
    // worker guard accepts it and gp evaluates the equality predicate.
    h.submit(eval_req(17, EvalKind::Expression, "x^2 == 4", None));
    h.expect_started(17);
    let equality = h.expect_ok(17);
    assert_eq!(equality.text.as_deref(), Some("0"));
}

#[test]
fn evaluates_number_theory_matrices_complex_and_combinatorics() {
    if !pari_gp_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    assert_eq!(h.expect_input_text(1, "gcd(12, 18)"), "6");
    assert_eq!(h.expect_input_text(2, "lcm(4, 6)"), "12");
    assert_eq!(h.expect_input_text(3, "mod(17, 5)"), "2");
    assert_eq!(h.expect_input_text(4, "isprime(17)"), "1");
    assert_eq!(h.expect_input_text(5, "nextprime(18)"), "19");

    assert_eq!(h.expect_input_text(6, "[[1,2],[3,4]]"), "[1, 2; 3, 4]");
    assert_eq!(h.expect_input_text(7, "det([[1,2],[3,4]])"), "-2");
    assert_eq!(
        h.expect_input_text(8, "transpose([[1,2],[3,4]])"),
        "[1, 3; 2, 4]"
    );
    assert_eq!(
        h.expect_input_text(9, "inverse([[1,2],[3,4]])"),
        "[-2, 1; 3/2, -1/2]"
    );
    assert_eq!(h.expect_input_text(10, "rank([[1,2],[3,4]])"), "2");
    assert_eq!(h.expect_input_text(11, "trace([[1,2],[3,4]])"), "5");
    assert_eq!(
        h.expect_input_text(12, "charpoly([[1,2],[3,4]])"),
        "x^2 - 5*x - 2"
    );
    let eigenvalues = h.expect_input_text(13, "eigenvalues([[1,2],[3,4]])");
    assert!(
        eigenvalues.contains("-0.372281323269014") && eigenvalues.contains("5.37228132326901"),
        "unexpected eigenvalues: {eigenvalues:?}"
    );
    assert!(!eigenvalues.contains('~'), "{eigenvalues:?}");
    assert!(!eigenvalues.contains("0.E-"), "{eigenvalues:?}");

    // Result-card next-step matrix actions lower and evaluate through the same
    // pipeline.
    let actions = localcas::assist::next_step_actions("[[1,2],[3,4]]");
    let mut next_id = 20;
    for action in actions {
        match action {
            localcas::assist::NextStepAction::Submit { label, input, .. } => {
                let text = h.expect_input_text(next_id, &input);
                assert!(!text.trim().is_empty(), "{label} ({input}) returned empty");
                assert!(!text.contains('~'), "{label}: {text:?}");
                assert!(!text.contains("Mat("), "{label}: {text:?}");
                next_id += 1;
            }
            localcas::assist::NextStepAction::Convert { .. } => {
                panic!("matrix next steps must not offer unit conversion")
            }
        }
    }
    assert_eq!(next_id, 24, "expected all four matrix next-step actions");

    assert_eq!(h.expect_input_text(30, "I^2"), "-1");
    assert_eq!(h.expect_input_text(31, "(1 + 2*I)^2"), "-3 + 4*I");
    assert_eq!(h.expect_input_text(32, "abs(3 + 4*I)"), "5");
    assert_eq!(h.expect_input_text(33, "conjugate(3 + 4*I)"), "3 - 4*I");
    assert_eq!(h.expect_input_text(34, "real_part(3 + 4*I)"), "3");
    assert_eq!(h.expect_input_text(35, "imag_part(3 + 4*I)"), "4");
    assert_eq!(h.expect_input_text(36, "arg(3 + 4*I)"), "0.927295218001612");
    for (id, input) in [(37, "polar(2, pi/3)"), (38, "rect(2, pi/3)")] {
        let text = h.expect_input_text(id, input);
        assert!(text.contains("1.73205080756888"), "{input}: {text:?}");
        assert!(!text.contains('~'), "{input}: {text:?}");
        assert!(!text.contains("0.E-"), "{input}: {text:?}");
    }

    assert_eq!(h.expect_input_text(40, "binom(5, 2)"), "10");
    assert_eq!(h.expect_input_text(41, "choose(5, 2)"), "10");
    assert_eq!(h.expect_input_text(42, "perm(5, 2)"), "20");
    assert_eq!(h.expect_input_text(43, "arrangements(5, 2)"), "20");
    assert_eq!(h.expect_input_text(44, "falling_factorial(5, 2)"), "20");
    assert_eq!(h.expect_input_text(45, "rising_factorial(5, 2)"), "30");
    assert_eq!(h.expect_input_text(46, "multinomial(3, 1, 2)"), "60");
    assert_eq!(h.expect_input_text(47, "gamma(5)"), "24");
}

#[test]
fn evaluates_signed_arithmetic_without_gp_increment_tokens() {
    if !pari_gp_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    assert_eq!(h.expect_input_text(1, "1 - -2"), "3");
    assert_eq!(h.expect_input_text(2, "x - (-y)"), "x + y");
    assert_eq!(h.expect_input_text(3, "-(-x)"), "x");
    assert_eq!(h.expect_input_text(4, "x + (+y)"), "x + y");
    assert_eq!(h.expect_input_text(5, "multinomial(1, +2)"), "3");
    assert_eq!(h.expect_input_text(6, "rising_factorial(5, +2)"), "30");
    assert_eq!(
        h.expect_input_text(7, "x - polar(-2, pi/3)"),
        "x + (1 + 1.73205080756888*I)"
    );
    assert_eq!(
        h.expect_input_text(8, "x + polar(-2, pi/3)"),
        "x + (-1 - 1.73205080756888*I)"
    );
}

#[test]
fn factor_output_normalizes_direct_expressions_and_keeps_assignments_consistent() {
    if !pari_gp_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    assert_eq!(h.expect_input_text(1, "factor(1)"), "1");
    assert_eq!(h.expect_input_text(2, "factor(12)"), "2^2 * 3");
    assert_eq!(h.expect_input_text(3, "factor(0)"), "0");
    assert_eq!(
        h.expect_input_text(4, "factor(x^2 - 1)"),
        "(x - 1) * (x + 1)"
    );
    assert_eq!(h.expect_input_text(5, "2*factor(12)"), "[4, 4; 6, 2]");
    assert_eq!(h.expect_input_text(6, "a = factor(12)"), "[2, 2; 3, 1]");
    assert_eq!(h.expect_input_text(7, "a"), "[2, 2; 3, 1]");
}

#[test]
fn assignments_persist_failed_assignment_not_bound_and_lowering_rejects_before_worker() {
    if !pari_gp_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    assert_eq!(h.expect_input_text(1, "a = 5"), "5");
    assert_eq!(h.expect_input_text(2, "b = a^2"), "25");
    assert_eq!(h.expect_input_text(3, "b + a"), "30");

    let failed = h.expect_input_result(4, "bad = 1/0");
    assert!(!failed.ok);
    let error = failed.error.expect("failed assignment error");
    assert_eq!(error.kind, "PariGpError");
    assert!(error.message.contains("PARI/GP error"), "{}", error.message);
    assert!(!error.message.contains("Traceback"), "{}", error.message);
    // The failed assignment was never bound, so the symbol stays free.
    assert_eq!(h.expect_input_text(5, "bad + 1"), "bad + 1");
    assert_eq!(h.expect_input_text(6, "a + b"), "30");

    let submitted = h.bridge.submitted_count();
    let diagnostics = PariGpLowering::new()
        .lower("foo(2)")
        .expect_err("unknown function must be rejected before worker submission");
    assert!(
        diagnostics[0]
            .message
            .contains("unsupported by PARI/GP backend"),
        "{:?}",
        diagnostics[0].message
    );
    assert!(
        diagnostics[0].message.contains("unknown function `foo`"),
        "{:?}",
        diagnostics[0].message
    );
    assert!(diagnostics[0].message.contains("SageMath"));
    assert!(diagnostics[0].message.contains("Settings"));
    assert_eq!(
        h.bridge.submitted_count(),
        submitted,
        "unknown function lowering failure must never submit to the worker"
    );
    assert_eq!(h.expect_input_text(7, "a + 1"), "6");
}

#[test]
fn errors_survive_direct_protocol_raw_plot_and_dangerous_tokens_rejected() {
    if !pari_gp_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();
    assert_eq!(h.expect_input_text(1, "a = 5"), "5");

    let division = h.expect_input_result(2, "1/0");
    assert!(!division.ok);
    let error = division.error.expect("division error details");
    assert_eq!(error.kind, "PariGpError");
    assert!(error.message.contains("PARI/GP error"), "{}", error.message);
    assert!(error.message.contains("e_INV"), "{}", error.message);
    assert!(!error.message.contains("Traceback"), "{}", error.message);

    let syntax = expect_direct_error(&mut h, 3, EvalKind::Expression, "1+", None, "SyntaxError");
    assert!(
        syntax.message.contains("PARI/GP syntax error"),
        "{}",
        syntax.message
    );
    assert!(!syntax.message.contains("Traceback"), "{}", syntax.message);

    for (id, kind, feature) in [
        (4_u64, EvalKind::Raw, "raw backend code"),
        (5, EvalKind::Plot, "plots"),
    ] {
        let unsupported =
            expect_direct_error(&mut h, id, kind, "1+1", None, "UnsupportedCapability");
        assert!(
            unsupported.message.contains(feature),
            "{}",
            unsupported.message
        );
        assert!(
            unsupported.message.contains("PARI/GP"),
            "{}",
            unsupported.message
        );
        assert!(
            unsupported.message.contains("SageMath"),
            "{}",
            unsupported.message
        );
        assert!(
            unsupported.message.contains("Settings"),
            "{}",
            unsupported.message
        );
    }

    for (id, code) in [
        (6_u64, "system(1)"),
        (7, "1; system(1)"),
        (8, "foo(2)"),
        (9, "sin"),
        (10, "read(1)"),
    ] {
        let rejected =
            expect_direct_error(&mut h, id, EvalKind::Expression, code, None, "ValueError");
        assert!(
            rejected.message.contains("PARI/GP"),
            "{code}: {}",
            rejected.message
        );
        assert!(
            !rejected.message.contains("Traceback"),
            "{code}: {}",
            rejected.message
        );
    }
    let reserved_assignment = expect_direct_error(
        &mut h,
        11,
        EvalKind::Assignment,
        "5",
        Some("Pi"),
        "ValueError",
    );
    assert!(
        reserved_assignment
            .message
            .contains("reserved assignment name `Pi`"),
        "{}",
        reserved_assignment.message
    );

    // The proxy and gp session survive every error above and keep state.
    assert_eq!(h.expect_input_text(12, "a + 1"), "6");
    assert_eq!(h.expect_input_text(13, "1 + 1"), "2");
}

#[test]
fn timeout_returns_structured_error_restarts_gp_and_keeps_assignments() {
    if !pari_gp_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();
    assert_eq!(h.expect_input_text(1, "a = 5"), "5");

    let timed_out = h.expect_input_result(2, "factor(2^1009 - 1)");
    assert!(!timed_out.ok);
    let error = timed_out.error.expect("timeout error details");
    assert_eq!(error.kind, "Timeout", "{}", error.message);
    assert!(error.message.contains("timed out"), "{}", error.message);
    assert!(
        error.message.contains("gp was restarted"),
        "{}",
        error.message
    );
    assert!(error.message.contains("replayed"), "{}", error.message);
    assert!(error.message.contains("PARI/GP"), "{}", error.message);

    assert_eq!(h.expect_input_text(3, "a + 1"), "6");
    assert_eq!(h.expect_input_text(4, "1 + 1"), "2");
}

#[test]
fn cancellation_kills_restarts_replays_and_preserves_assignments() {
    if !pari_gp_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    assert_eq!(h.expect_input_text(1, "a = 5"), "5");
    assert_eq!(h.expect_input_text(2, "b = a^2"), "25");
    let failed = h.expect_input_result(3, "bad = 1/0");
    assert!(!failed.ok, "failed assignment must not enter replay log");

    h.submit_input(4, "factor(2^1009 - 1)");
    h.expect_started(4);
    h.submit_input(5, "a + 1");
    h.submit_input(6, "a + 2");

    h.cancel(6);
    h.expect_cancelled(6);
    let between = h.drain_for(Duration::from_millis(150));
    assert!(
        between.is_empty(),
        "cancelling a queued request must not restart the worker: {between:#?}"
    );

    h.cancel(4);
    h.expect_cancelled(4);
    h.wait_for("Status(Restarting)", |event| {
        matches!(event, BackendEvent::Status(BackendStatus::Restarting))
    });
    h.wait_for("Status(Ready)", |event| {
        matches!(event, BackendEvent::Status(BackendStatus::Ready { .. }))
    });
    h.wait_for("Started id 5", |event| {
        matches!(event, BackendEvent::Started { id: 5 })
    });
    let queued = h
        .expect_completed(5)
        .expect("queued request completes after replay");
    assert!(queued.ok, "queued request failed: {:?}", queued.error);
    assert_eq!(queued.text.as_deref(), Some("6"));

    let recovered = h.expect_input_ok(7, "a + b");
    assert_eq!(recovered.text.as_deref(), Some("30"));
    assert_eq!(h.expect_input_text(8, "bad + 1"), "bad + 1");
    assert!(
        !h.log
            .iter()
            .any(|event| matches!(event, BackendEvent::ReplayWarning { .. })),
        "expected clean strict replay: {:#?}",
        h.log
    );
    assert!(
        !h.log.iter().any(
            |event| matches!(event, BackendEvent::Completed { id, .. } if *id == 4 || *id == 6)
        ),
        "cancelled requests must not complete: {:#?}",
        h.log
    );
}

#[test]
fn invalid_override_reports_actionable_startup_error() {
    let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "localcas-pari-gp-invalid-override-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    let handle = BackendHandle::spawn_pari_gp(
        Some("/nonexistent/localcas-gp-override".to_string()),
        dir.clone(),
        Arc::new(|| {}),
    );
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut saw_error = false;
    let mut log = Vec::new();
    while Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(Instant::now());
        match handle.events().recv_timeout(remaining) {
            Ok(event) => {
                log.push(event.clone());
                if let BackendEvent::Status(BackendStatus::Error(message)) = &event {
                    assert!(message.contains("PARI/GP"), "{message}");
                    assert!(message.contains("Settings"), "{message}");
                    assert!(message.contains("failed to find"), "{message}");
                    assert!(message.contains("PARI/GP executable"), "{message}");
                    saw_error = true;
                    break;
                }
            }
            Err(_) => break,
        }
    }
    assert!(
        saw_error,
        "expected actionable startup Error status; events: {log:#?}"
    );
    handle.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}
