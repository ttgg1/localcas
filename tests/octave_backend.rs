use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use localcas::cas::protocol::ErrorInfo;
use localcas::cas::{
    builtin_worker_script, load_manifest, probe_manifest, BackendEvent, BackendFeature,
    BackendHandle, BackendId, BackendManifest, BackendRequest, BackendResult, BackendStatus,
    CancellationStrategy, EvalKind, ManifestLowering, OCTAVE_MANIFEST_TOML,
};
use localcas::mathlang::CalculationKind;

const WAIT_TIMEOUT: Duration = Duration::from_secs(30);
const OCTAVE_CONSTANTS_UNAVAILABLE: &str = "Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants.";
static NEXT_DIR: AtomicU64 = AtomicU64::new(0);
static OCTAVE_AVAILABLE: OnceLock<bool> = OnceLock::new();

fn octave_manifest() -> BackendManifest {
    load_manifest(OCTAVE_MANIFEST_TOML).expect("GNU Octave manifest validates")
}

fn octave_available() -> bool {
    *OCTAVE_AVAILABLE.get_or_init(|| {
        let manifest = octave_manifest();
        match probe_manifest(&manifest, None) {
            Ok(probe) => {
                eprintln!(
                    "GNU Octave backend integration environment: version={:?} detail={:?}",
                    probe.version, probe.detail
                );
                true
            }
            Err(err) => {
                eprintln!("skipping GNU Octave backend integration tests: {err}");
                false
            }
        }
    })
}

fn octave_id() -> BackendId {
    BackendId::custom("octave").expect("octave is a valid manifest id")
}

struct Harness {
    bridge: BackendHandle,
    manifest: BackendManifest,
    plot_dir: PathBuf,
    log: Vec<BackendEvent>,
}

impl Harness {
    fn spawn() -> Self {
        let manifest = octave_manifest();
        let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let plot_dir = std::env::temp_dir().join(format!(
            "localcas-octave-backend-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&plot_dir);
        let _ = std::fs::create_dir_all(&plot_dir);
        let bridge =
            BackendHandle::spawn_manifest(&manifest, None, None, plot_dir.clone(), Arc::new(|| {}))
                .expect("spawn GNU Octave manifest backend");
        Self {
            bridge,
            manifest,
            plot_dir,
            log: Vec::new(),
        }
    }

    fn spawn_with(
        manifest: BackendManifest,
        manifest_dir: Option<&Path>,
        override_exe: Option<String>,
    ) -> Self {
        let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let plot_dir = std::env::temp_dir().join(format!(
            "localcas-octave-backend-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&plot_dir);
        let _ = std::fs::create_dir_all(&plot_dir);
        let bridge = BackendHandle::spawn_manifest(
            &manifest,
            manifest_dir,
            override_exe,
            plot_dir.clone(),
            Arc::new(|| {}),
        )
        .expect("spawn GNU Octave manifest backend");
        Self {
            bridge,
            manifest,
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
        let lowering = ManifestLowering::new(self.manifest.clone());
        let lowered = lowering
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
        self.submit(eval_req(id, kind, &lowered.code, name.as_deref()));
    }

    fn submit_direct(&self, id: u64, kind: EvalKind, code: &str, name: Option<&str>) {
        self.submit(eval_req(id, kind, code, name));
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
        error
    }

    fn expect_input_error(&mut self, id: u64, input: &str) -> ErrorInfo {
        let result = self.expect_input_result(id, input);
        assert!(!result.ok, "input {input:?} should fail");
        result.error.expect("input error details")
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

fn slow_rref_expression() -> String {
    let n = 15;
    let matrix = (0..n)
        .map(|i| {
            (0..n)
                .map(|j| ((i * 7 + j * 13) % 97 + 1).to_string())
                .collect::<Vec<_>>()
                .join(",")
        })
        .collect::<Vec<_>>()
        .join(";");
    let code = format!("{}[{}]{}", "rref(".repeat(560), matrix, ")".repeat(560));
    assert!(
        code.len() <= 4096,
        "slow expression must fit worker limit: {} chars",
        code.len()
    );
    code
}

#[test]
fn unsupported_lowering_constructs_have_friendly_diagnostics() {
    let lowering = ManifestLowering::new(octave_manifest());
    for (input, feature) in [
        ("phi = const", "symbolic evaluation"),
        ("int x dx", "calculus"),
        ("solve(x^2 = 4, x)", "solving equations"),
        ("y' == k*y", "ODE solving"),
        ("u_t + c*u_x == 0", "PDE solving"),
        ("5 m", "units and conversions"),
        ("#c", "physical constants catalog"),
        ("plot x^2 0 2", "plots"),
        ("octave: 1 + 1", "raw backend code"),
        ("eigenvectors([[1, 2], [3, 4]])", "eigenvectors"),
    ] {
        let errors = lowering
            .lower(input)
            .expect_err(&format!("{input} must be rejected"));
        let message = &errors[0].message;
        assert!(
            message.contains("unsupported by GNU Octave backend"),
            "{input}: {message}"
        );
        assert!(message.contains(feature), "{input}: {message}");
        assert!(
            message.contains("SageMath") && message.contains("Settings"),
            "{input}: {message}"
        );
        assert!(!message.contains("Traceback"), "{input}: {message}");
    }
}

#[test]
fn handshake_version_descriptor_capabilities_and_constants_catalog() {
    if !octave_available() {
        return;
    }
    let mut h = Harness::spawn();
    let id = octave_id();
    let descriptor = h.manifest.descriptor().expect("manifest descriptor");
    assert_eq!(h.bridge.id(), id);
    assert_eq!(h.bridge.descriptor(), descriptor);
    assert_eq!(descriptor.display_name, "GNU Octave");
    assert_eq!(
        h.bridge.capabilities(),
        h.manifest.capabilities.to_backend_capabilities(id)
    );
    assert_eq!(h.bridge.capabilities(), descriptor.capabilities);

    let caps = h.bridge.capabilities();
    assert!(caps.numeric_evaluation);
    assert!(caps.matrices);
    assert!(caps.vectors);
    assert!(caps.complex);
    assert!(caps.session_assignments);
    assert!(caps.replay);
    assert_eq!(
        caps.cancellation_strategy,
        CancellationStrategy::KillAndReplay
    );
    for (feature, supported) in [
        (BackendFeature::SymbolicEvaluation, false),
        (BackendFeature::NumericEvaluation, true),
        (BackendFeature::ExactRationals, false),
        (BackendFeature::Calculus, false),
        (BackendFeature::Matrices, true),
        (BackendFeature::Solve, false),
        (BackendFeature::Odes, false),
        (BackendFeature::Pdes, false),
        (BackendFeature::Vectors, true),
        (BackendFeature::Complex, true),
        (BackendFeature::Combinatorics, false),
        (BackendFeature::Distributions, false),
        (BackendFeature::Statistics, false),
        (BackendFeature::Transforms, false),
        (BackendFeature::UnitsConversions, false),
        (BackendFeature::PhysicalConstants, false),
        (BackendFeature::Plots, false),
        (BackendFeature::RawCode, false),
        (BackendFeature::SessionAssignments, true),
        (BackendFeature::Replay, true),
        (BackendFeature::AdvancedHelpers, false),
    ] {
        assert_eq!(caps.supports(feature), supported, "capability {feature:?}");
    }

    let version = h.expect_startup_ready();
    assert_eq!(version, "GNU Octave 11.3.0");

    let catalog = h.expect_constants().expect("constants catalog outcome");
    assert!(!catalog.available);
    assert_eq!(catalog.codata, None);
    assert!(catalog.entries.is_empty());
    assert_eq!(catalog.sage_entries().count(), 0);
    assert_eq!(catalog.scipy_entries().count(), 0);
    assert_eq!(catalog.qalculate_catalog_entries().count(), 0);
    assert_eq!(catalog.manifest_catalog_entries().count(), 0);
    assert_eq!(catalog.error.as_deref(), Some(OCTAVE_CONSTANTS_UNAVAILABLE));
    assert!(catalog.error.as_deref().is_some_and(|message| {
        message.contains("GNU Octave")
            && message.contains("SageMath")
            && message.contains("Settings")
    }));

    h.bridge.refresh_constants();
    let refreshed = h.expect_constants().expect("refreshed catalog outcome");
    assert!(!refreshed.available);
    assert!(refreshed.entries.is_empty());
    assert_eq!(
        refreshed.error.as_deref(),
        Some(OCTAVE_CONSTANTS_UNAVAILABLE)
    );
}

#[test]
fn evaluates_numeric_arithmetic_constants_assignments_and_errors() {
    if !octave_available() {
        return;
    }
    let mut h = Harness::spawn();
    assert_eq!(h.expect_ready_with_constants(), "GNU Octave 11.3.0");

    for (id, input, expected) in [
        (1, "1 + 2*3", "7"),
        (2, "1.5 + 2", "3.5"),
        (3, "7/2", "3.5"),
        (4, "1/3", "0.333333333333333"),
        (5, "2^3", "8"),
        (6, "sqrt(2)", "1.4142135623731"),
        (7, "pi", "3.14159265358979"),
        (8, "e", "2.71828182845905"),
        (9, "sin(pi/6)", "0.5"),
        (10, "cos(pi)", "-1"),
        (11, "floor(2.9)", "2"),
        (12, "ceil(2.1)", "3"),
        (13, "round(2.5)", "3"),
        (14, "abs(-3)", "3"),
        (15, "sign(-2)", "-1"),
        (16, "erf(0)", "0"),
        (17, "gamma(5)", "24"),
        (18, "log(exp(1))", "1"),
        (19, "inf", "Inf"),
        (20, "oo", "Inf"),
        (21, "-inf", "-Inf"),
    ] {
        assert_eq!(h.expect_input_text(id, input), expected, "{input}");
    }

    assert_eq!(h.expect_input_text(30, "a = 5"), "a = 5");
    assert_eq!(h.expect_input_text(31, "b = a^2"), "b = 25");
    assert_eq!(h.expect_input_text(32, "b + a"), "30");

    // Octave defines 1/0 as Inf rather than an evaluation error; the worker
    // preserves it and stays alive.
    assert_eq!(h.expect_input_text(40, "1/0"), "Inf");

    // Syntax errors, non-square matrix operations, and failed assignments
    // return structured GNU Octave errors and never kill the session.
    let syntax = h.expect_direct_error(50, EvalKind::Expression, "1+", None, "OctaveError");
    assert!(
        syntax.message.contains("GNU Octave error:"),
        "{}",
        syntax.message
    );
    assert!(syntax.message.contains("syntax"), "{}", syntax.message);
    assert!(!syntax.message.contains("Traceback"), "{}", syntax.message);

    let bad_matrix = h.expect_input_error(51, "inverse([[1, 2], [3, 4], [5, 6]])");
    assert_eq!(bad_matrix.kind, "OctaveError");
    assert!(
        bad_matrix.message.contains("GNU Octave error:"),
        "{}",
        bad_matrix.message
    );
    assert!(
        bad_matrix.message.contains("square matrix"),
        "{}",
        bad_matrix.message
    );
    assert!(
        !bad_matrix.message.contains("Traceback"),
        "{}",
        bad_matrix.message
    );

    let failed_assignment = h.expect_input_result(52, "bad = inverse([1, 2; 3, 4; 5, 6])");
    assert!(!failed_assignment.ok);
    assert_eq!(
        failed_assignment.error.expect("failure").kind,
        "OctaveError"
    );

    // The worker and prior assignments survive every error above.
    assert_eq!(h.expect_input_text(53, "a + 1"), "6");
    assert_eq!(h.expect_input_text(54, "b"), "25");
    assert_eq!(h.expect_input_text(55, "1 + 1"), "2");
}

#[test]
fn evaluates_matrices_vectors_linear_algebra_and_complex() {
    if !octave_available() {
        return;
    }
    let mut h = Harness::spawn();
    h.expect_ready_with_constants();

    for (id, input, expected) in [
        (1, "[[1, 2], [3, 4]]", "[1, 2; 3, 4]"),
        (2, "[1, 2, 3]", "[1; 2; 3]"),
        (3, "transpose([1, 2, 3])", "[1, 2, 3]"),
        (4, "[[1, 2], [3, 4]] * [5, 6]", "[17; 39]"),
        (5, "transpose([[1, 2], [3, 4]])", "[1, 3; 2, 4]"),
        (6, "det([[1, 2], [3, 4]])", "-2"),
        (7, "inverse([[1, 2], [3, 4]])", "[-2, 1; 1.5, -0.5]"),
        (8, "rank([[1, 2], [3, 4]])", "2"),
        (9, "trace([[1, 2], [3, 4]])", "5"),
        (10, "rref([[1, 2], [3, 4]])", "[1, 0; 0, 1]"),
        (
            11,
            "eigenvalues([[1, 2], [3, 4]])",
            "[-0.372281323269014; 5.37228132326901]",
        ),
        (12, "dot([1, 2, 3], [4, 5, 6])", "32"),
        (13, "[1, 2, 3] × [4, 5, 6]", "[-3; 6; -3]"),
        (14, "norm([3, 4])", "5"),
        (20, "(1 + 2i)^2", "-3 + 4i"),
        (21, "conjugate(3 + 4i)", "3 - 4i"),
        (22, "conj(2 + i)", "2 - i"),
        (23, "real_part(3 + 4i)", "3"),
        (24, "re(3 + 4i)", "3"),
        (25, "imag_part(3 + 4i)", "4"),
        (26, "im(3 + 4i)", "4"),
        (27, "arg(1 + i)", "0.785398163397448"),
        (28, "abs(3 + 4i)", "5"),
        (29, "polar(2, pi/3)", "1 + 1.73205080756888i"),
        (30, "rect(2, pi/3)", "1 + 1.73205080756888i"),
        (31, "polar(1 + 2, pi/3)", "1.5 + 2.59807621135332i"),
        (32, "rect(1 + 1, 0)", "2"),
        (33, "polar(1 + 1, pi/6 + pi/6)", "1 + 1.73205080756888i"),
        (34, "rect(1 + 1, pi/6 + pi/6)", "1 + 1.73205080756888i"),
    ] {
        let result = h.expect_input_ok(id, input);
        assert_eq!(result.text.as_deref(), Some(expected), "{input}");
    }

    let matrix = h.expect_input_ok(40, "[[1, 2], [3, 4]]");
    assert!(
        matrix
            .latex
            .as_deref()
            .is_some_and(|latex| latex.contains("\\begin{pmatrix}")),
        "{:?}",
        matrix.latex
    );
    let complex = h.expect_input_ok(41, "conjugate(3 + 4i)");
    assert_eq!(complex.text.as_deref(), Some("3 - 4i"));
    assert_eq!(complex.latex.as_deref(), Some("3 - 4i"));
}

#[test]
fn raw_plot_dangerous_and_invalid_protocol_requests_are_rejected_without_leaking_state() {
    if !octave_available() {
        return;
    }
    let mut h = Harness::spawn();
    h.expect_ready_with_constants();
    assert_eq!(h.expect_input_text(1, "a = 5"), "a = 5");

    for (id, kind, feature) in [
        (2_u64, EvalKind::Raw, "raw backend code"),
        (3, EvalKind::Plot, "plots"),
    ] {
        let unsupported = h.expect_direct_error(id, kind, "1+1", None, "UnsupportedCapability");
        assert!(
            unsupported.message.contains(feature),
            "{}",
            unsupported.message
        );
        assert!(
            unsupported.message.contains("GNU Octave"),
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
        (4_u64, "missing_function(2)"),
        (5, "system(1)"),
        (6, "eval('1')"),
        (7, "foo(1)"),
    ] {
        let rejected = h.expect_direct_error(id, EvalKind::Expression, code, None, "ValueError");
        assert!(
            rejected.message.contains("GNU Octave"),
            "{code}: {}",
            rejected.message
        );
        assert!(
            !rejected.message.contains("Traceback"),
            "{code}: {}",
            rejected.message
        );
    }

    let reserved = h.expect_direct_error(8, EvalKind::Assignment, "5", Some("pi"), "ValueError");
    assert!(
        reserved.message.contains("reserved assignment name `pi`"),
        "{}",
        reserved.message
    );

    assert_eq!(h.expect_input_text(9, "a + 1"), "6");
    assert_eq!(h.expect_input_text(10, "1 + 1"), "2");
}

#[test]
fn timeout_returns_structured_error_restarts_and_replays_assignments() {
    if !octave_available() {
        return;
    }
    let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "localcas-octave-timeout-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create timeout temp dir");
    let worker_script = builtin_worker_script("src/cas/worker/octave_worker.py")
        .expect("GNU Octave embedded script")
        .to_string();
    std::fs::write(dir.join("octave_worker.py"), worker_script)
        .expect("write embedded worker copy");
    let source = OCTAVE_MANIFEST_TOML
        .replace(
            "embedded_script = \"src/cas/worker/octave_worker.py\"",
            "embedded_script = \"octave_worker.py\"",
        )
        .replace(
            "[capabilities]",
            "[worker.env]\nLOCALCAS_OCTAVE_TIMEOUT_MS = \"50\"\n\n[capabilities]",
        );
    let manifest = load_manifest(&source).expect("modified timeout manifest");
    let mut h = Harness::spawn_with(manifest, Some(&dir), None);
    assert_eq!(h.expect_startup_ready(), "GNU Octave 11.3.0");
    assert_eq!(h.expect_input_text(1, "a = 5"), "a = 5");

    let started = Instant::now();
    h.submit_direct(2, EvalKind::Expression, &slow_rref_expression(), None);
    h.expect_started(2);
    let result = h.expect_completed(2).expect("timeout result transport");
    assert!(!result.ok);
    let error = result.error.expect("timeout error");
    assert_eq!(error.kind, "Timeout", "{}", error.message);
    assert!(
        error
            .message
            .contains("GNU Octave error: evaluation timed out after 50 ms"),
        "{}",
        error.message
    );
    assert!(
        error
            .message
            .contains("restarted and session assignments were replayed"),
        "{}",
        error.message
    );
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "timeout took {:?}",
        started.elapsed()
    );

    assert_eq!(h.expect_input_text(3, "a + 1"), "6");
    assert_eq!(h.expect_input_text(4, "1 + 1"), "2");
    h.bridge.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cancellation_of_slow_computation_restarts_and_replays_queued_work() {
    if !octave_available() {
        return;
    }
    let mut h = Harness::spawn();
    h.expect_ready_with_constants();
    assert_eq!(h.expect_input_text(1, "a = 5"), "a = 5");
    assert_eq!(h.expect_input_text(2, "b = a + 1"), "b = 6");

    let failed = h.expect_input_result(3, "bad = inverse([1, 2; 3, 4; 5, 6])");
    assert!(!failed.ok, "failed assignment must not enter replay log");

    h.submit_direct(4, EvalKind::Expression, &slow_rref_expression(), None);
    h.expect_started(4);
    h.submit_input(5, "a + b");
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
    assert_eq!(queued.text.as_deref(), Some("11"));

    assert_eq!(h.expect_input_text(6, "a + 1"), "6");
    assert_eq!(h.expect_input_text(7, "b + 1"), "7");
    // The failed assignment was not replayed, so `bad` is still undefined.
    let undefined = h.expect_direct_error(8, EvalKind::Expression, "bad", None, "OctaveError");
    assert!(
        undefined.message.contains("GNU Octave error:"),
        "{}",
        undefined.message
    );

    assert!(
        !h.log
            .iter()
            .any(|event| matches!(event, BackendEvent::ReplayWarning { .. })),
        "expected clean strict replay: {:#?}",
        h.log
    );
    assert!(
        !h.log
            .iter()
            .any(|event| matches!(event, BackendEvent::Completed { id, .. } if *id == 4)),
        "cancelled running request must not complete: {:#?}",
        h.log
    );
}

#[test]
fn invalid_override_reports_actionable_startup_error() {
    let manifest = octave_manifest();
    let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "localcas-octave-invalid-override-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    let handle = BackendHandle::spawn_manifest(
        &manifest,
        None,
        Some("/nonexistent/localcas-octave-override".to_string()),
        dir.clone(),
        Arc::new(|| {}),
    )
    .expect("spawn handle for invalid override");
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
                        message.contains("failed to find a GNU Octave interpreter"),
                        "{message}"
                    );
                    assert!(
                        message.contains("/nonexistent/localcas-octave-override"),
                        "{message}"
                    );
                    assert!(
                        message.contains("GNU Octave not found — check Settings"),
                        "{message}"
                    );
                    assert!(message.contains("GNU Octave executable"), "{message}");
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
