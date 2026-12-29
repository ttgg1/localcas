use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use localcas::cas::maxima::{constants_unavailable_message, discover_maxima_interpreter};
use localcas::cas::{
    BackendCapabilities, BackendDescriptor, BackendEvent, BackendHandle, BackendId,
    BackendLowering, BackendRequest, BackendResult, BackendStatus, EvalKind, MaximaLowering,
};
use localcas::mathlang::CalculationKind;

const WAIT_TIMEOUT: Duration = Duration::from_secs(30);
static NEXT_DIR: AtomicU64 = AtomicU64::new(0);
static MAXIMA_AVAILABLE: OnceLock<bool> = OnceLock::new();

fn maxima_available() -> bool {
    *MAXIMA_AVAILABLE.get_or_init(|| match discover_maxima_interpreter(None) {
        Ok(_) => true,
        Err(err) => {
            eprintln!("skipping Maxima backend integration tests: {err}");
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
    fn spawn(maxima_path: Option<String>) -> Self {
        let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let plot_dir =
            std::env::temp_dir().join(format!("localcas-maxima-bridge-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&plot_dir);
        let _ = std::fs::create_dir_all(&plot_dir);
        let bridge = BackendHandle::spawn_maxima(maxima_path, plot_dir.clone(), Arc::new(|| {}));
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
        let lowered = MaximaLowering
            .lower(input)
            .unwrap_or_else(|diagnostics| panic!("lowering {input:?} failed: {diagnostics:?}"));
        let (kind, name) = match lowered.kind {
            CalculationKind::Expression => (EvalKind::Expression, None),
            CalculationKind::Assignment { name } | CalculationKind::Constant { name } => {
                (EvalKind::Assignment, Some(name))
            }
            CalculationKind::Plot => panic!("plot input should not lower: {input}"),
            CalculationKind::RawSage => panic!("raw input should not lower: {input}"),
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

fn assert_numeric(text: Option<&str>, expected: f64, tolerance: f64) {
    let value: f64 = text
        .expect("numeric text")
        .trim()
        .parse()
        .unwrap_or_else(|err| panic!("expected numeric text in {text:?}: {err}"));
    assert!(
        (value - expected).abs() <= tolerance,
        "got {value}, expected {expected} within {tolerance}"
    );
}

#[test]
fn handshake_version_capabilities_and_constants_unavailable_without_stale_entries() {
    if !maxima_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    assert_eq!(h.bridge.id(), BackendId::Maxima);
    assert_eq!(h.bridge.descriptor(), BackendDescriptor::maxima());
    assert_eq!(h.bridge.capabilities(), BackendCapabilities::maxima());
    assert_eq!(h.bridge.capabilities().backend, BackendId::Maxima);
    let version = h.expect_startup_ready();
    assert!(
        version == "Maxima 5.50.0" || version.starts_with("Maxima"),
        "unexpected Maxima version: {version:?}"
    );
    assert!(
        version.chars().any(|ch| ch.is_ascii_digit()),
        "Maxima version should contain version digits: {version:?}"
    );

    let catalog = h.expect_constants().expect("constants catalog outcome");
    assert!(!catalog.available);
    assert_eq!(catalog.codata, None);
    assert!(catalog.entries.is_empty());
    assert_eq!(catalog.sage_entries().count(), 0);
    assert_eq!(catalog.scipy_entries().count(), 0);
    assert_eq!(
        catalog.error.as_deref(),
        Some(constants_unavailable_message())
    );
    assert!(catalog.error.as_deref().is_some_and(|message| {
        message.contains("Maxima") && message.contains("SageMath") && message.contains("Settings")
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
fn evaluates_arithmetic_rationals_floats_symbolic_and_assignments() {
    if !maxima_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    let version = h.expect_ready_with_constants();
    assert!(version.starts_with("Maxima"));

    let power = h.expect_input_ok(1, "2^100");
    assert_eq!(
        power.text.as_deref(),
        Some("1267650600228229401496703205376")
    );
    assert_eq!(
        power.latex.as_deref(),
        Some("1267650600228229401496703205376")
    );
    assert!(power.stdout.is_empty());
    assert!(power.stderr.is_empty());
    assert_eq!(power.image_path, None);

    let rational = h.expect_input_ok(2, "2/3");
    assert_eq!(rational.text.as_deref(), Some("2/3"));
    assert!(rational.latex.as_deref().is_some_and(|v| !v.is_empty()));

    let sum = h.expect_input_ok(3, "1/2 + 1/3");
    assert_eq!(sum.text.as_deref(), Some("5/6"));

    let float = h.expect_input_ok(4, "approx(pi)");
    assert_numeric(float.text.as_deref(), std::f64::consts::PI, 1e-12);
    let digits = h.expect_input_ok(5, "approx(pi, 12)");
    assert!(
        digits
            .text
            .as_deref()
            .is_some_and(|v| v.starts_with("3.14159265359")),
        "unexpected high-precision text: {:?}",
        digits.text
    );

    assert_eq!(
        h.expect_input_ok(6, "simplify(x + x)").text.as_deref(),
        Some("2*x")
    );
    assert_eq!(
        h.expect_input_ok(7, "expand((x+1)^2)").text.as_deref(),
        Some("x^2+2*x+1")
    );
    assert_eq!(
        h.expect_input_ok(8, "factor(x^2 - 1)").text.as_deref(),
        Some("(x-1)*(x+1)")
    );

    let assigned = h.expect_input_ok(9, "a = 5");
    assert_eq!(assigned.text.as_deref(), Some("5"));
    assert_eq!(h.expect_input_ok(10, "a + 2").text.as_deref(), Some("7"));
    let rhs = h.expect_input_ok(11, "b = a^2");
    assert_eq!(rhs.text.as_deref(), Some("25"));
    assert_eq!(h.expect_input_ok(12, "b + a").text.as_deref(), Some("30"));

    let constant = h.expect_input_ok(13, "phi = const");
    assert_eq!(constant.text.as_deref(), Some("phi"));
    assert_eq!(
        h.expect_input_ok(14, "phi + 1").text.as_deref(),
        Some("phi+1")
    );
}

#[test]
fn evaluates_calculus_matrices_and_solve_flows() {
    if !maxima_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    assert_eq!(
        h.expect_input_ok(1, "d/dx sin(x)").text.as_deref(),
        Some("cos(x)")
    );
    assert_eq!(
        h.expect_input_ok(2, "int 0..1 x^2 dx").text.as_deref(),
        Some("1/3")
    );
    assert_eq!(
        h.expect_input_ok(3, "lim x->0 sin(x)/x").text.as_deref(),
        Some("1")
    );
    assert_eq!(
        h.expect_input_ok(4, "sum 1/n^2, n=1..inf").text.as_deref(),
        Some("%pi^2/6")
    );
    assert_eq!(
        h.expect_input_ok(5, "prod n, n=1..5").text.as_deref(),
        Some("120")
    );
    let taylor = h.expect_input_ok(6, "taylor(sin(x), x=0, 3)");
    assert_eq!(taylor.text.as_deref(), Some("x-x^3/6"));
    let nint = h.expect_input_ok(7, "nint(sin(x), x=0..pi)");
    assert_numeric(nint.text.as_deref(), 2.0, 1e-6);
    let nint_inf = h.expect_input_ok(8, "nint(exp(-x^2), x=-inf..inf)");
    assert_numeric(nint_inf.text.as_deref(), 1.772453850905516, 1e-6);

    let trace_code = MaximaLowering
        .lower("trace([[1,2],[3,4]])")
        .expect("trace lowers")
        .code;
    assert!(trace_code.contains("lc_trace("), "{trace_code}");
    let rref_code = MaximaLowering
        .lower("rref([[1,2],[3,4]])")
        .expect("rref lowers")
        .code;
    assert!(rref_code.contains("lc_rref("), "{rref_code}");

    assert_eq!(
        h.expect_input_ok(9, "det([[1,2],[3,4]])").text.as_deref(),
        Some("-2")
    );
    let inverse = h.expect_input_ok(10, "inverse([[1,2],[3,4]])");
    assert!(
        inverse
            .text
            .as_deref()
            .is_some_and(|v| v.contains("matrix([-2,1]")),
        "unexpected inverse text: {:?}",
        inverse.text
    );
    assert!(
        inverse
            .latex
            .as_deref()
            .is_some_and(|v| v.contains("\\begin{pmatrix}") && !v.contains("\\ifx")),
        "unexpected inverse latex: {:?}",
        inverse.latex
    );
    let transpose = h.expect_input_ok(11, "transpose([[1,2],[3,4]])");
    assert_eq!(transpose.text.as_deref(), Some("matrix([1,3],[2,4])"));
    assert_eq!(
        h.expect_input_ok(12, "rank([[1,2],[3,4]])").text.as_deref(),
        Some("2")
    );
    assert_eq!(
        h.expect_input_ok(13, "trace([[1,2],[3,4]])")
            .text
            .as_deref(),
        Some("5")
    );
    let rref = h.expect_input_ok(14, "rref([[1,2],[3,4]])");
    assert_eq!(rref.text.as_deref(), Some("matrix([1,0],[0,1])"));
    let eigenvalues = h.expect_input_ok(15, "eigenvalues([[2,-1],[-1,2]])");
    assert_eq!(eigenvalues.text.as_deref(), Some("[[3,1],[1,1]]"));

    let solved = h.expect_input_ok(16, "solve(x^2 - 5x + 6 = 0, x)");
    let solved_text = solved.text.as_deref().unwrap_or_default();
    assert!(
        solved_text.contains("x = 3") && solved_text.contains("x = 2"),
        "unexpected solve text: {solved_text:?}"
    );
    let solved_eq = h.expect_input_ok(17, "solve(x^2 = 4)");
    assert_eq!(solved_eq.text.as_deref(), Some("[x = -2,x = 2]"));
    let system = h.expect_input_ok(18, "solve([x+y=3, x-y=1], [x,y])");
    let system_text = system.text.as_deref().unwrap_or_default();
    assert!(
        system_text.contains("x = 2") && system_text.contains("y = 1"),
        "unexpected system solve text: {system_text:?}"
    );
    assert!(system.latex.as_deref().is_some_and(|v| !v.is_empty()));
}

#[test]
fn evaluates_complex_numbers_polar_rect_and_combinatorics() {
    if !maxima_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    assert_eq!(h.expect_input_ok(1, "i^2").text.as_deref(), Some("-1"));
    assert_eq!(
        h.expect_input_ok(2, "conjugate(3 + 4i)").text.as_deref(),
        Some("3-4*%i")
    );
    assert_eq!(
        h.expect_input_ok(3, "abs(3 + 4i)").text.as_deref(),
        Some("5")
    );
    let polar = h.expect_input_ok(4, "polar(2, pi/3)");
    assert_eq!(polar.text.as_deref(), Some("2*%e^((%i*%pi)/3)"));
    assert!(polar.latex.as_deref().is_some_and(|v| !v.is_empty()));
    let rect = h.expect_input_ok(5, "rect(2, pi/3)");
    assert_eq!(rect.text.as_deref(), Some("sqrt(3)*%i+1"));
    assert!(rect.latex.as_deref().is_some_and(|v| !v.is_empty()));

    assert_eq!(
        h.expect_input_ok(6, "binom(5,2)").text.as_deref(),
        Some("10")
    );
    assert_eq!(
        h.expect_input_ok(7, "factorial(5)").text.as_deref(),
        Some("120")
    );
    assert_eq!(h.expect_input_ok(8, "5!").text.as_deref(), Some("120"));
    assert_eq!(
        h.expect_input_ok(9, "perm(5,2)").text.as_deref(),
        Some("20")
    );
    assert_eq!(
        h.expect_input_ok(10, "rising_factorial(5,2)")
            .text
            .as_deref(),
        Some("30")
    );
    assert_eq!(
        h.expect_input_ok(11, "multinomial(3,1,2)").text.as_deref(),
        Some("60")
    );
    assert_eq!(
        h.expect_input_ok(12, "gamma(5)").text.as_deref(),
        Some("24")
    );
}

#[test]
fn errors_are_structured_and_worker_survives() {
    if !maxima_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    // Direct raw/plot requests are rejected structurally by the proxy worker.
    for (id, kind, feature) in [
        (1_u64, EvalKind::Raw, "raw backend code"),
        (2, EvalKind::Plot, "plots"),
    ] {
        h.submit(eval_req(id, kind, "1+1", None));
        h.expect_started(id);
        let result = h.expect_completed(id).expect("unsupported is a result");
        assert!(!result.ok);
        let error = result.error.expect("unsupported error details");
        assert_eq!(error.kind, "UnsupportedCapability");
        assert!(
            error.message.contains(feature),
            "{feature}: {}",
            error.message
        );
        assert!(error.message.contains("Maxima"), "{}", error.message);
        assert!(error.message.contains("SageMath"), "{}", error.message);
        assert!(error.message.contains("Settings"), "{}", error.message);
    }

    let division = h.expect_input_result(3, "1/0");
    assert!(!division.ok);
    let error = division.error.expect("division error details");
    assert_eq!(error.kind, "MaximaError");
    assert!(!error.message.trim().is_empty());
    assert!(!error.message.contains("Traceback"), "{}", error.message);
    assert_eq!(h.expect_input_ok(4, "1 + 1").text.as_deref(), Some("2"));

    let singular = h.expect_input_result(5, "inverse([[1,2],[2,4]])");
    assert!(!singular.ok);
    let singular_error = singular.error.expect("singular inverse error details");
    assert_eq!(singular_error.kind, "MaximaError");
    assert!(!singular_error.message.trim().is_empty());
    assert_eq!(h.expect_input_ok(6, "2 + 2").text.as_deref(), Some("4"));
}

#[test]
fn unsupported_lowering_diagnostics_reject_before_worker() {
    if !maxima_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    for input in [
        "plot x^2 0 2",
        "sage: 1 + 1",
        "5 m",
        "[1,2,3]",
        "normal(0, 1, x)",
        "foo(x)",
    ] {
        let diagnostics = MaximaLowering
            .lower(input)
            .expect_err("unsupported input must produce diagnostics");
        assert!(!diagnostics.is_empty());
        for diagnostic in diagnostics {
            assert!(
                diagnostic.message.contains("unsupported by Maxima backend"),
                "{input}: {}",
                diagnostic.message
            );
            assert!(
                diagnostic.message.contains("Maxima"),
                "{}",
                diagnostic.message
            );
            assert!(
                diagnostic.message.contains("SageMath"),
                "{}",
                diagnostic.message
            );
            assert!(
                diagnostic.message.contains("Settings"),
                "{}",
                diagnostic.message
            );
        }
    }
    assert_eq!(
        h.bridge.submitted_count(),
        0,
        "unsupported lowering must never submit to the worker"
    );
    assert_eq!(h.expect_input_ok(1, "1 + 1").text.as_deref(), Some("2"));
}

#[test]
fn cancellation_kills_restarts_replays_and_preserves_session_state() {
    if !maxima_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    assert_eq!(h.expect_input_ok(1, "a = 5").text.as_deref(), Some("5"));

    // Long single-line Maxima evaluation killed mid-flight.
    h.submit(eval_req(
        2,
        EvalKind::Expression,
        "block([s:0], for i:1 thru 1000000000 do s: s + i, s)",
        None,
    ));
    h.expect_started(2);
    h.submit_input(3, "a + 1");
    h.submit_input(4, "a + 2");

    h.cancel(4);
    h.expect_cancelled(4);
    let between = h.drain_for(Duration::from_millis(150));
    assert!(
        between.is_empty(),
        "cancelling a queued request must not restart the worker: {between:#?}"
    );

    h.cancel(2);
    h.expect_cancelled(2);
    h.wait_for("Status(Restarting)", |event| {
        matches!(event, BackendEvent::Status(BackendStatus::Restarting))
    });
    h.wait_for("Status(Ready)", |event| {
        matches!(event, BackendEvent::Status(BackendStatus::Ready { .. }))
    });
    h.wait_for("Started id 3", |event| {
        matches!(event, BackendEvent::Started { id: 3 })
    });
    let queued = h
        .expect_completed(3)
        .expect("queued request completes after replay");
    assert!(queued.ok, "queued request failed: {:?}", queued.error);
    assert_eq!(queued.text.as_deref(), Some("6"));

    let recovered = h.expect_input_ok(5, "a");
    assert_eq!(recovered.text.as_deref(), Some("5"));
    assert!(
        !h.log
            .iter()
            .any(|event| matches!(event, BackendEvent::ReplayWarning { .. })),
        "expected clean replay: {:#?}",
        h.log
    );
    assert!(
        !h.log.iter().any(
            |event| matches!(event, BackendEvent::Completed { id, .. } if *id == 2 || *id == 4)
        ),
        "cancelled requests must not complete: {:#?}",
        h.log
    );
}

#[test]
fn invalid_override_reports_actionable_startup_error() {
    let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "localcas-maxima-invalid-override-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    let handle = BackendHandle::spawn_maxima(
        Some("/nonexistent/localcas-maxima-override".to_string()),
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
                    assert!(message.contains("Maxima"), "{message}");
                    assert!(message.contains("Settings"), "{message}");
                    assert!(
                        message.contains("install Maxima") || message.contains("override path"),
                        "{message}"
                    );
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

#[test]
fn forced_worker_startup_failure_with_valid_version_override_reports_error() {
    if !maxima_available() {
        return;
    }
    use std::os::unix::fs::PermissionsExt;

    let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "localcas-maxima-forced-failure-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("fake-maxima.sh");
    std::fs::write(
        &script,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo \"Maxima 5.50.0\"; exit 0; fi\nexit 1\n",
    )
    .expect("write fake override");
    let mut permissions = std::fs::metadata(&script).unwrap().permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&script, permissions).unwrap();

    let handle = BackendHandle::spawn_maxima(
        Some(script.to_string_lossy().into_owned()),
        dir.clone(),
        Arc::new(|| {}),
    );
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut saw_error = false;
    let mut log = Vec::new();
    while Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(Instant::now());
        match handle.events().recv_timeout(remaining) {
            Ok(event) => {
                log.push(event.clone());
                if let BackendEvent::Status(BackendStatus::Error(message)) = &event {
                    assert!(
                        message.contains("handshake")
                            || message.contains("worker exited")
                            || message.contains("failed to start"),
                        "unexpected startup error: {message}"
                    );
                    saw_error = true;
                    break;
                }
            }
            Err(_) => break,
        }
    }
    assert!(
        saw_error,
        "expected forced startup Error status; events: {log:#?}"
    );
    handle.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}
