use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use std::io::{BufRead, BufReader, Write};

use localcas::cas::sympy::{discover_interpreter, WORKER_SCRIPT};
use localcas::cas::worker::spawn_python_worker_with_env;
use localcas::cas::{
    BackendCapabilities, BackendDescriptor, BackendEvent, BackendHandle, BackendId,
    BackendLowering, BackendRequest, BackendResult, BackendStatus, EvalKind, Request, Response,
    SymPyLowering,
};
use localcas::constants::ConstantsCatalog;
use localcas::mathlang::CalculationKind;

const WAIT_TIMEOUT: Duration = Duration::from_secs(30);
static NEXT_DIR: AtomicU64 = AtomicU64::new(0);
static SYMPY_AVAILABLE: OnceLock<bool> = OnceLock::new();

fn sympy_available() -> bool {
    *SYMPY_AVAILABLE.get_or_init(|| match discover_interpreter(None) {
        Ok(_) => true,
        Err(err) => {
            eprintln!("skipping SymPy backend integration tests: {err}");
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
    fn spawn(sympy_python: Option<String>) -> Self {
        let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let plot_dir =
            std::env::temp_dir().join(format!("localcas-sympy-bridge-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&plot_dir);
        let _ = std::fs::create_dir_all(&plot_dir);
        let bridge = BackendHandle::spawn_sympy(sympy_python, plot_dir.clone(), Arc::new(|| {}));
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
        let lowered = SymPyLowering
            .lower(input)
            .unwrap_or_else(|diagnostics| panic!("lowering {input:?} failed: {diagnostics:?}"));
        let (kind, name) = match lowered.kind {
            CalculationKind::Expression => (EvalKind::Expression, None),
            CalculationKind::Assignment { name } | CalculationKind::Constant { name } => {
                (EvalKind::Assignment, Some(name))
            }
            CalculationKind::Plot => panic!("plot input should not lower: {input}"),
            CalculationKind::RawSage => panic!("raw Sage input should not lower: {input}"),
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

    fn expect_constants(&mut self) -> Result<ConstantsCatalog, String> {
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
fn handshake_reports_sympy_descriptor_version_and_capabilities() {
    if !sympy_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    assert_eq!(h.bridge.id(), BackendId::SymPy);
    assert_eq!(h.bridge.descriptor(), BackendDescriptor::sympy());
    assert_eq!(h.bridge.capabilities(), BackendCapabilities::sympy());
    assert_eq!(h.bridge.capabilities().backend, BackendId::SymPy);
    let version = h.expect_startup_ready();
    assert!(!version.is_empty(), "SymPy version must be non-empty");
    assert!(
        version.chars().any(|ch| ch.is_ascii_digit()),
        "SymPy version should contain version digits: {version:?}"
    );
}

#[test]
fn constants_catalog_loads_or_reports_graceful_unavailable() {
    if !sympy_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_startup_ready();
    let catalog = h.expect_constants().expect("constants catalog outcome");
    assert_eq!(catalog.sage_entries().count(), 12);
    if catalog.available {
        assert!(catalog.codata.is_some());
        assert!(catalog.scipy_entries().count() > 0);
        assert!(
            catalog
                .scipy_entries()
                .any(|entry| entry.aliases.iter().any(|alias| alias == "c")),
            "physical constants catalog should carry the shared `c` alias"
        );
    } else {
        let message = catalog.error.as_ref().expect("unavailable catalog reason");
        assert!(message.contains("SciPy"), "{message}");
        assert_eq!(catalog.scipy_entries().count(), 0);
    }

    h.bridge.refresh_constants();
    let refreshed = h.expect_constants().expect("refreshed catalog outcome");
    assert_eq!(
        refreshed.scipy_entries().count(),
        catalog.scipy_entries().count()
    );
}

#[test]
fn constants_catalog_reports_unavailable_gracefully_when_scipy_is_hidden() {
    if !sympy_available() {
        return;
    }
    let interpreter = discover_interpreter(None).expect("SymPy interpreter");
    let mut child = spawn_python_worker_with_env(
        &interpreter,
        WORKER_SCRIPT,
        &[("LOCALCAS_TEST_HIDE_SCIPY", "1")],
    )
    .expect("spawn SymPy worker with hidden SciPy");
    let mut stdin = child.stdin.take().expect("worker stdin");
    let stdout = child.stdout.take().expect("worker stdout");
    let request = Request::Constants { id: 7 };
    let line = serde_json::to_string(&request).expect("serialize constants request");
    writeln!(stdin, "{line}").expect("write constants request");
    stdin.flush().expect("flush constants request");
    let mut reader = BufReader::new(stdout);
    let mut response_line = String::new();
    reader
        .read_line(&mut response_line)
        .expect("read constants response");
    let response: Response =
        serde_json::from_str(response_line.trim_end()).expect("parse constants response");
    match response {
        Response::Constants {
            id,
            ok,
            available,
            entries,
            error,
            ..
        } => {
            assert_eq!(id, 7);
            assert!(ok);
            assert!(!available);
            assert!(entries.is_empty());
            let message = error.expect("unavailable error details").message;
            assert!(message.contains("SciPy"), "{message}");
        }
        other => panic!("expected constants response, got {other:?}"),
    }
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn evaluates_symbolic_numeric_and_structured_latex_text() {
    if !sympy_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    let symbolic = h.expect_input_ok(1, "x^2 + 1");
    assert!(symbolic
        .latex
        .as_deref()
        .is_some_and(|v| v.contains("x^{2}")));
    assert!(symbolic.text.as_deref().is_some_and(|v| v.contains("x**2")));
    assert!(symbolic.stdout.is_empty());
    assert!(symbolic.stderr.is_empty());
    assert_eq!(symbolic.image_path, None);

    let numeric = h.expect_input_ok(2, "approx(pi, 10)");
    assert!(
        numeric
            .text
            .as_deref()
            .is_some_and(|v| v.starts_with("3.14159265")),
        "unexpected numeric text: {:?}",
        numeric.text
    );
    assert!(numeric.latex.as_deref().is_some_and(|v| !v.is_empty()));

    let rational = h.expect_input_ok(3, "1/2 + 1/3");
    assert_eq!(rational.text.as_deref(), Some("5/6"));
    assert_eq!(rational.latex.as_deref(), Some("\\frac{5}{6}"));

    let integer = h.expect_input_ok(4, "2 + 2");
    assert_eq!(integer.text.as_deref(), Some("4"));
}

#[test]
fn assignment_rhs_and_session_state_persist_across_requests() {
    if !sympy_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    let assigned = h.expect_input_ok(1, "a = 5");
    assert_eq!(assigned.text.as_deref(), Some("5"));
    let with_a = h.expect_input_ok(2, "a + 2");
    assert_eq!(with_a.text.as_deref(), Some("7"));

    let rhs = h.expect_input_ok(3, "b = a^2");
    assert_eq!(rhs.text.as_deref(), Some("25"));
    let combined = h.expect_input_ok(4, "b + a");
    assert_eq!(combined.text.as_deref(), Some("30"));

    let constant = h.expect_input_ok(5, "phi = const");
    assert_eq!(constant.text.as_deref(), Some("phi"));
    let symbolic = h.expect_input_ok(6, "phi + 1");
    assert_eq!(symbolic.text.as_deref(), Some("phi + 1"));
    let solved = h.expect_input_ok(7, "solve(x + phi = 0)");
    assert_eq!(solved.text.as_deref(), Some("[-phi]"));

    let reassigned = h.expect_input_ok(8, "a = 10");
    assert_eq!(reassigned.text.as_deref(), Some("10"));
    assert_eq!(h.expect_input_ok(9, "a + 2").text.as_deref(), Some("12"));
    assert_eq!(h.expect_input_ok(10, "b").text.as_deref(), Some("25"));
}

#[test]
fn common_calculus_matrix_solve_vector_and_combinatorics_flows() {
    if !sympy_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    let integral = h.expect_input_ok(1, "int 0..1 x^2 dx");
    assert_eq!(integral.text.as_deref(), Some("1/3"));
    let derivative = h.expect_input_ok(2, "d/dx sin(x)");
    assert_eq!(derivative.text.as_deref(), Some("cos(x)"));
    let limit = h.expect_input_ok(3, "lim x->0 sin(x)/x");
    assert_eq!(limit.text.as_deref(), Some("1"));
    let sum = h.expect_input_ok(4, "sum 1/n^2, n=1..inf");
    assert_eq!(sum.text.as_deref(), Some("pi**2/6"));
    let taylor = h.expect_input_ok(5, "taylor(sin(x), x=0, 3)");
    assert_eq!(taylor.text.as_deref(), Some("-x**3/6 + x"));
    assert_eq!(
        h.expect_input_ok(6, "simplify(x + x)").text.as_deref(),
        Some("2*x")
    );
    assert_eq!(
        h.expect_input_ok(7, "factor(x^2 - 1)").text.as_deref(),
        Some("(x - 1)*(x + 1)")
    );
    assert_eq!(
        h.expect_input_ok(8, "expand((x+1)^2)").text.as_deref(),
        Some("x**2 + 2*x + 1")
    );

    assert_eq!(
        h.expect_input_ok(9, "solve(x^2 - 5x + 6 = 0, x)")
            .text
            .as_deref(),
        Some("[2, 3]")
    );
    assert_eq!(
        h.expect_input_ok(10, "x^2 - 5x + 6 == 0").text.as_deref(),
        Some("[2, 3]")
    );
    let system = h.expect_input_ok(11, "solve([x+y=3, x-y=1], [x,y])");
    let system_text = system.text.as_deref().unwrap_or_default();
    assert!(
        system_text.contains('2') && system_text.contains('1'),
        "{system_text}"
    );
    assert!(system.latex.as_deref().is_some_and(|v| !v.is_empty()));

    assert_eq!(
        h.expect_input_ok(12, "det([[1,2],[3,4]])").text.as_deref(),
        Some("-2")
    );
    let inverse = h.expect_input_ok(13, "inverse([[1,2],[3,4]])");
    assert!(inverse
        .latex
        .as_deref()
        .is_some_and(|v| v.contains("matrix")));
    let _ = h.expect_input_ok(14, "transpose([[1,2],[3,4]])");
    assert_eq!(
        h.expect_input_ok(15, "rank([[1,2],[3,4]])").text.as_deref(),
        Some("2")
    );
    assert_eq!(
        h.expect_input_ok(16, "trace([[1,2],[3,4]])")
            .text
            .as_deref(),
        Some("5")
    );
    assert_eq!(
        h.expect_input_ok(17, "eigenvalues([[2,-1],[-1,2]])")
            .text
            .as_deref(),
        Some("[1, 3]")
    );
    let eigenvectors = h.expect_input_ok(18, "eigenvectors([[2,-1],[-1,2]])");
    assert!(eigenvectors.latex.as_deref().is_some_and(|v| !v.is_empty()));

    assert_eq!(
        h.expect_input_ok(19, "dot([1,2,3], [4,5,6])")
            .text
            .as_deref(),
        Some("32")
    );
    let cross = h.expect_input_ok(20, "cross([1,2,3], [4,5,6])");
    assert!(cross.latex.as_deref().is_some_and(|v| !v.is_empty()));
    assert_eq!(
        h.expect_input_ok(21, "norm([1,2,3])").text.as_deref(),
        Some("sqrt(14)")
    );
    assert!(h
        .expect_input_ok(22, "grad(x^2*y, [x,y])")
        .text
        .as_deref()
        .is_some_and(|v| v.contains("2*x*y")));
    assert_eq!(
        h.expect_input_ok(23, "div([x^2, y], [x,y])")
            .text
            .as_deref(),
        Some("2*x + 1")
    );
    assert_eq!(
        h.expect_input_ok(24, "laplacian(x^2*y, [x,y])")
            .text
            .as_deref(),
        Some("2*y")
    );

    assert_eq!(h.expect_input_ok(25, "i^2").text.as_deref(), Some("-1"));
    assert_eq!(
        h.expect_input_ok(26, "abs(3 + 4i)").text.as_deref(),
        Some("5")
    );
    let polar = h.expect_input_ok(27, "polar(2, pi/3)");
    assert!(polar.latex.as_deref().is_some_and(|v| !v.is_empty()));
    assert_eq!(
        h.expect_input_ok(28, "binom(5,2)").text.as_deref(),
        Some("10")
    );
    assert_eq!(
        h.expect_input_ok(29, "factorial(5)").text.as_deref(),
        Some("120")
    );
    assert_eq!(
        h.expect_input_ok(30, "multinomial(3,1,2)").text.as_deref(),
        Some("60")
    );
    assert_eq!(
        h.expect_input_ok(31, "gamma(5)").text.as_deref(),
        Some("24")
    );

    let nint = h.expect_input_ok(32, "nint(sin(x), x=0..pi)");
    assert_numeric(nint.text.as_deref(), 2.0, 1e-6);
    let find_root = h.expect_input_ok(33, "find_root(x^2 - 4, x=0..3)");
    assert_numeric(find_root.text.as_deref(), 2.0, 1e-6);
    let nsolve = h.expect_input_ok(34, "nsolve(cos(x) = x, x=0.7)");
    assert_numeric(nsolve.text.as_deref(), 0.7390851332151607, 1e-6);

    if h.expect_constants_available_snapshot() {
        let physical = h.expect_input_ok(35, "#c");
        assert!(
            physical
                .text
                .as_deref()
                .is_some_and(|value| value.starts_with("299792458")),
            "unexpected #c text: {:?}",
            physical.text
        );
    }
}

impl Harness {
    fn expect_constants_available_snapshot(&self) -> bool {
        self.log.iter().any(|event| match event {
            BackendEvent::ConstantsLoaded {
                outcome: Ok(catalog),
            } => catalog.available,
            _ => false,
        })
    }
}

#[test]
fn friendly_errors_unsupported_features_and_worker_survival() {
    if !sympy_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    // Lowering rejects disabled capabilities with explicit backend diagnostics.
    for input in ["5 m", "plot x^2 0 2", "sage: 1 + 1", "y' == k*y"] {
        let diagnostics = SymPyLowering
            .lower(input)
            .expect_err("unsupported input must produce diagnostics");
        assert!(!diagnostics.is_empty());
        for diagnostic in diagnostics {
            assert!(diagnostic.message.contains("unsupported by SymPy backend"));
            assert!(diagnostic.message.contains("SageMath"));
            assert!(diagnostic.message.contains("Settings"));
        }
    }

    // Direct worker raw/plot requests return structured unsupported errors.
    h.submit(eval_req(1, EvalKind::Raw, "1 + 1", None));
    h.expect_started(1);
    let raw = h.expect_completed(1).expect("raw unsupported is a result");
    assert!(!raw.ok);
    let raw_error = raw.error.expect("raw error details");
    assert_eq!(raw_error.kind, "UnsupportedCapability");
    for needle in ["SymPy", "SageMath", "Settings", "raw"] {
        assert!(raw_error.message.contains(needle), "{}", raw_error.message);
    }

    h.submit(eval_req(2, EvalKind::Plot, "1 + 1", None));
    h.expect_started(2);
    let plot = h.expect_completed(2).expect("plot unsupported is a result");
    assert!(!plot.ok);
    let plot_error = plot.error.expect("plot error details");
    assert_eq!(plot_error.kind, "UnsupportedCapability");
    assert!(plot_error.message.contains("plots"));
    assert!(plot_error.message.contains("SageMath"));

    // Unknown/disallowed code is rejected by the safe AST evaluator.
    for (id, code) in [
        (3_u64, "x.__class__"),
        (4, "__import__('os')"),
        (5, "open('/tmp/x', 'w')"),
    ] {
        h.submit(eval_req(id, EvalKind::Expression, code, None));
        h.expect_started(id);
        let result = h
            .expect_completed(id)
            .expect("unsupported construct is a result");
        assert!(!result.ok, "code {code:?} must be rejected");
        let error = result.error.expect("unsupported error details");
        assert_eq!(error.kind, "UnsupportedCapability", "{}", error.message);
        assert!(error.message.contains("SymPy"));
        assert!(error.message.contains("SageMath"));
        assert!(error.message.contains("Settings"));
    }

    // Runtime errors are structured and the worker survives them.
    h.submit(eval_req(6, EvalKind::Expression, "1/0", None));
    h.expect_started(6);
    let division = h.expect_completed(6).expect("division is a result");
    assert!(!division.ok);
    let division_error = division.error.expect("division error details");
    assert_eq!(division_error.kind, "ZeroDivisionError");
    assert!(division_error.message.contains("division by zero"));
    assert_eq!(h.expect_input_ok(7, "2 + 2").text.as_deref(), Some("4"));

    h.submit_input(8, "inverse([[1,2],[2,4]])");
    h.expect_started(8);
    let singular = h.expect_completed(8).expect("singular inverse is a result");
    assert!(!singular.ok);
    let singular_error = singular.error.expect("singular error details");
    assert!(
        singular_error.message.contains("singular"),
        "{}",
        singular_error.message
    );
    assert_eq!(h.expect_input_ok(9, "1 + 1").text.as_deref(), Some("2"));
}

#[test]
fn string_literals_are_rejected_outside_lowering_helpers_and_worker_survives() {
    if !sympy_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    let cases = [
        (
            1_u64,
            EvalKind::Expression,
            "simplify(\"__import__('os').getpid()\")",
            None,
        ),
        (2, EvalKind::Expression, "N(\"1+1\")", None),
        (3, EvalKind::Expression, "'literal'", None),
        (4, EvalKind::Assignment, "'literal'", Some("s")),
        (
            5,
            EvalKind::Assignment,
            "simplify(\"__import__('os').getpid()\")",
            Some("s"),
        ),
        (6, EvalKind::Expression, "sin(\"x\")", None),
    ];
    for (id, kind, code, name) in cases {
        h.submit(eval_req(id, kind, code, name));
        h.expect_started(id);
        let result = h
            .expect_completed(id)
            .expect("string rejection is a result");
        assert!(!result.ok, "code {code:?} must be rejected");
        let error = result.error.expect("string rejection error details");
        assert_eq!(error.kind, "UnsupportedCapability", "{}", error.message);
        assert!(error.message.contains("string"), "{}", error.message);
        assert!(error.message.contains("SymPy"));
        assert!(error.message.contains("SageMath"));
        assert!(error.message.contains("Settings"));
    }

    // Allowed direct string arguments still work after rejections.
    assert_eq!(h.expect_input_ok(7, "2 + 2").text.as_deref(), Some("4"));
    assert_eq!(h.expect_input_ok(8, "x + 1").text.as_deref(), Some("x + 1"));
    let assigned = h.expect_input_ok(9, "s");
    assert_ne!(assigned.text.as_deref(), Some("literal"));
}

#[test]
fn cancellation_kills_restarts_replays_and_recovers_session_state() {
    if !sympy_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    assert_eq!(h.expect_input_ok(1, "a = 5").text.as_deref(), Some("5"));

    // Slow real SymPy evaluation that will be killed mid-flight.
    h.submit_input(2, "approx(pi, 2000000)");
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
fn forced_startup_failure_with_override_reports_actionable_error() {
    // This test does not require a working SymPy because the override is a
    // fake executable that passes discovery's `-c` probe and then exits.
    use std::os::unix::fs::PermissionsExt;

    let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "localcas-sympy-forced-failure-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("fake-python.sh");
    std::fs::write(
        &script,
        "#!/bin/sh\nif [ \"$1\" = \"-c\" ]; then exit 0; fi\nexit 1\n",
    )
    .expect("write fake override");
    let mut permissions = std::fs::metadata(&script).unwrap().permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&script, permissions).unwrap();

    let handle = BackendHandle::spawn_sympy(
        Some(script.to_string_lossy().into_owned()),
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
                    assert!(
                        message.contains("handshake") || message.contains("worker exited"),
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

#[test]
fn inspect_helper_returns_symbolic_subset_and_honest_plot_unsupported() {
    if !sympy_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_startup_ready();
    let result = h.expect_input_ok(920, "inspect(x^3 - 3x)");
    let wire = *result.inspect_data.expect("SymPy inspect payload");
    assert_eq!(wire.var, "x");
    assert!(wire.simplified.is_some());
    assert!(wire.derivative1.is_some());
    assert!(wire.derivative2.is_some());
    assert!(wire.taylor.is_some());
    assert_eq!(wire.real_roots.len(), 3);
    assert_eq!(wire.stationary.len(), 2);
    assert!(wire.plot.is_none(), "SymPy must not fabricate plot data");
    assert!(
        wire.unsupported
            .iter()
            .any(|entry| entry.section == "plot" && entry.reason.contains("SageMath")),
        "unsupported: {:?}",
        wire.unsupported
    );
}

#[test]
fn inspect_helper_keeps_real_stationary_flat_extrema_and_nonconvergent_limits_honest() {
    if !sympy_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_startup_ready();
    let odd = *h
        .expect_input_ok(921, "inspect(x^3 + x)")
        .inspect_data
        .expect("payload");
    assert!(
        odd.stationary.is_empty(),
        "complex critical roots must never become real stationary points: {:?}",
        odd.stationary
    );
    let quartic = *h
        .expect_input_ok(922, "inspect(x^4)")
        .inspect_data
        .expect("payload");
    assert_eq!(quartic.stationary.len(), 1);
    assert_eq!(quartic.stationary[0].classification, "local minimum");
    assert!(quartic.real_roots.iter().any(|root| root
        .interval
        .as_deref()
        .is_some_and(|value| value.starts_with('['))));
    assert!(!quartic.sign_changes.is_empty());
    assert!(!quartic.gaps.is_empty());
    let oscillatory = *h
        .expect_input_ok(923, "inspect(sin(x))")
        .inspect_data
        .expect("payload");
    assert!(oscillatory
        .limits
        .iter()
        .all(|limit| limit.kind == "nonconvergent"));
    assert!(
        oscillatory
            .asymptotes
            .iter()
            .all(|asymptote| asymptote.kind != "horizontal"),
        "oscillatory limits must not become horizontal asymptotes: {:?}",
        oscillatory.asymptotes
    );
}
