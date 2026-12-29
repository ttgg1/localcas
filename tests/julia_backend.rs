use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use localcas::cas::protocol::ErrorInfo;
use localcas::cas::worker::spawn_python_worker_with_env;
use localcas::cas::{
    builtin_worker_script, discover_manifest_interpreter, load_manifest, probe_manifest,
    BackendEvent, BackendFeature, BackendHandle, BackendId, BackendManifest, BackendRequest,
    BackendResult, BackendStatus, CancellationStrategy, EvalKind, ManifestLowering,
    JULIA_MANIFEST_TOML,
};
use localcas::mathlang::CalculationKind;

const WAIT_TIMEOUT: Duration = Duration::from_secs(30);
const JULIA_VERSION: &str = "Julia 1.12.3";
const JULIA_CONSTANTS_UNAVAILABLE: &str = "Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants.";
static NEXT_DIR: AtomicU64 = AtomicU64::new(0);
static JULIA_AVAILABLE: OnceLock<bool> = OnceLock::new();

fn julia_manifest() -> BackendManifest {
    load_manifest(JULIA_MANIFEST_TOML).expect("Julia manifest validates")
}

fn julia_id() -> BackendId {
    BackendId::custom("julia").expect("julia is a valid manifest id")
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

fn slow_factorial_expression() -> String {
    // About 11 s of base-Julia work with no external packages, well beyond the
    // default 5 s timeout and safe to kill mid-flight.
    "factorial(big(10000000))".to_string()
}

struct Harness {
    bridge: BackendHandle,
    manifest: BackendManifest,
    plot_dir: PathBuf,
    log: Vec<BackendEvent>,
}

impl Harness {
    fn spawn() -> Self {
        Self::spawn_with(julia_manifest(), None, None)
    }

    fn spawn_with(
        manifest: BackendManifest,
        manifest_dir: Option<&Path>,
        override_exe: Option<String>,
    ) -> Self {
        let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let plot_dir =
            std::env::temp_dir().join(format!("localcas-julia-backend-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&plot_dir);
        let _ = std::fs::create_dir_all(&plot_dir);
        let bridge = BackendHandle::spawn_manifest(
            &manifest,
            manifest_dir,
            override_exe,
            plot_dir.clone(),
            Arc::new(|| {}),
        )
        .expect("spawn Julia manifest backend");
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

    fn cancel(&self, id: u64) {
        self.bridge.cancel(id);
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
        let catalog = self.expect_constants().expect("constants outcome");
        assert!(!catalog.available);
        assert_eq!(catalog.codata, None);
        assert!(catalog.entries.is_empty());
        assert_eq!(catalog.sage_entries().count(), 0);
        assert_eq!(catalog.scipy_entries().count(), 0);
        assert_eq!(catalog.qalculate_catalog_entries().count(), 0);
        assert_eq!(catalog.manifest_catalog_entries().count(), 0);
        assert_eq!(catalog.error.as_deref(), Some(JULIA_CONSTANTS_UNAVAILABLE));
        version
    }

    fn expect_constants(&mut self) -> Result<localcas::constants::ConstantsCatalog, String> {
        match self.wait_for("ConstantsLoaded", |event| {
            matches!(event, BackendEvent::ConstantsLoaded { .. })
        }) {
            BackendEvent::ConstantsLoaded { outcome } => outcome,
            _ => unreachable!(),
        }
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

    fn expect_input_ok(&mut self, id: u64, input: &str) -> BackendResult {
        self.submit_input(id, input);
        self.expect_started(id);
        let result = self
            .expect_completed(id)
            .unwrap_or_else(|err| panic!("request {id} transport failure: {err}"));
        assert!(
            result.ok,
            "request {id} ({input}) failed: {:?} (events: {:#?})",
            result.error, self.log
        );
        result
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

    fn expect_input_error(&mut self, id: u64, input: &str) -> ErrorInfo {
        let result = self.expect_input_result(id, input);
        assert!(!result.ok, "input {input:?} should fail");
        result.error.expect("input error details")
    }

    fn expect_direct_failure(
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

    fn expect_direct_error(
        &mut self,
        id: u64,
        kind: EvalKind,
        code: &str,
        name: Option<&str>,
        expected_error_kind: &str,
    ) -> ErrorInfo {
        let error = self.expect_direct_failure(id, kind, code, name, expected_error_kind);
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

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("localcas-julia-{label}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create Julia test temp dir");
        Self { path }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn external_cas_or_shell_marker(source: &str) -> Option<&'static str> {
    let lower = source.to_ascii_lowercase();
    const MARKERS: &[(&str, &str)] = &[
        ("sympy", "SymPy"),
        ("from sage", "Sage import"),
        ("import sage", "Sage import"),
        ("subprocess sage", "Sage subprocess"),
        ("\"sage\"", "Sage command"),
        ("'sage'", "Sage command"),
        ("/sage", "Sage path"),
        ("sage -", "Sage CLI"),
        ("sage:", "Sage CLI"),
        ("sage.all", "Sage module"),
        ("sage_eval", "Sage evaluation"),
        ("sage.math", "Sage module"),
        ("sagecell", "Sage cell"),
        ("shell=true", "shell=True"),
        ("shell = true", "shell=True"),
        ("os.system", "os.system"),
        ("os.popen", "os.popen"),
        ("subprocess.getoutput", "subprocess.getoutput"),
        ("subprocess.check_output", "subprocess.check_output"),
        ("subprocess.call", "subprocess.call"),
    ];
    for (marker, label) in MARKERS {
        if lower.contains(marker) {
            return Some(label);
        }
    }
    None
}

fn assert_no_external_cas_shelling(source: &str) {
    if let Some(label) = external_cas_or_shell_marker(source) {
        panic!("Julia worker must not use external CAS or shell execution ({label})");
    }
    let mut commands = Vec::new();
    let mut lines = source.lines();
    while let Some(line) = lines.next() {
        if line.contains("subprocess.run(") || line.contains("subprocess.Popen(") {
            commands.push(
                lines
                    .next()
                    .expect("subprocess call has an argv line")
                    .trim()
                    .to_string(),
            );
        }
    }
    assert_eq!(
        commands,
        vec![
            "[executable, \"--version\"],".to_string(),
            "[self.executable] + _JULIA_FLAGS + [self.driver_path],".to_string(),
        ],
        "Julia worker may only launch the Julia executable"
    );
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

#[test]
fn embedded_worker_denies_external_cas_shelling() {
    let script = builtin_worker_script("src/cas/worker/julia_worker.py")
        .expect("Julia embedded worker script");
    assert_no_external_cas_shelling(script);
    assert_eq!(external_cas_or_shell_marker("x = 1"), None);
    assert_eq!(
        external_cas_or_shell_marker("import sage.all\n"),
        Some("Sage import")
    );
    assert_eq!(
        external_cas_or_shell_marker("subprocess.run([\"sage\", \"-c\", \"1\"])\n"),
        Some("Sage command")
    );
    assert_eq!(
        external_cas_or_shell_marker("subprocess.run([\"sympy\"])\n"),
        Some("SymPy")
    );
    assert_eq!(
        external_cas_or_shell_marker("subprocess.run([\"x\"], shell=True)\n"),
        Some("shell=True")
    );
}

#[test]
fn unsupported_lowering_constructs_have_friendly_diagnostics() {
    let lowering = ManifestLowering::new(julia_manifest());
    for (input, label) in [
        ("phi = const", "symbolic evaluation"),
        ("int x dx", "calculus"),
        ("integrate(x, x)", "integrate"),
        ("solve(x^2 = 4, x)", "solving equations"),
        ("y' == k*y", "ODE solving"),
        ("u_t + c*u_x == 0", "PDE solving"),
        ("5 m", "units and conversions"),
        ("#c", "physical constants catalog"),
        ("plot x^2 0 2", "plots"),
        ("julia: 1 + 1", "raw backend code"),
        ("eigenvectors([[1, 2], [3, 4]])", "eigenvectors"),
        ("gamma(x)", "gamma"),
        ("erf(1)", "erf"),
        ("rref([[1, 2], [3, 4]])", "rref"),
        ("charpoly([[1, 2], [3, 4]])", "charpoly"),
    ] {
        let errors = lowering
            .lower(input)
            .expect_err(&format!("{input} must be rejected"));
        let message = &errors[0].message;
        assert!(
            message.contains("unsupported by Julia backend"),
            "{input}: {message}"
        );
        assert!(message.contains(label), "{input}: {message}");
        assert!(
            message.contains("SageMath") && message.contains("Settings"),
            "{input}: {message}"
        );
        assert!(!message.contains("Traceback"), "{input}: {message}");
    }
}

#[test]
fn handshake_version_descriptor_capabilities_and_constants_catalog() {
    if !julia_available() {
        return;
    }
    let mut h = Harness::spawn();
    let id = julia_id();
    let descriptor = h.manifest.descriptor().expect("manifest descriptor");
    assert_eq!(h.bridge.id(), id);
    assert_eq!(h.bridge.descriptor(), descriptor);
    assert_eq!(descriptor.display_name, "Julia");
    assert_eq!(
        h.bridge.capabilities(),
        h.manifest.capabilities.to_backend_capabilities(id)
    );
    assert_eq!(h.bridge.capabilities(), descriptor.capabilities);

    let caps = h.bridge.capabilities();
    assert!(caps.numeric_evaluation);
    assert!(caps.exact_rationals);
    assert!(caps.matrices);
    assert!(caps.vectors);
    assert!(caps.complex);
    assert!(caps.combinatorics);
    assert!(caps.session_assignments);
    assert!(caps.replay);
    assert_eq!(
        caps.cancellation_strategy,
        CancellationStrategy::KillAndReplay
    );
    for (feature, supported) in [
        (BackendFeature::SymbolicEvaluation, false),
        (BackendFeature::NumericEvaluation, true),
        (BackendFeature::ExactRationals, true),
        (BackendFeature::Calculus, false),
        (BackendFeature::Matrices, true),
        (BackendFeature::Solve, false),
        (BackendFeature::Odes, false),
        (BackendFeature::Pdes, false),
        (BackendFeature::Vectors, true),
        (BackendFeature::Complex, true),
        (BackendFeature::Combinatorics, true),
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

    let version = h.expect_ready_with_constants();
    assert_eq!(version, JULIA_VERSION);

    h.bridge.refresh_constants();
    let refreshed = h.expect_constants().expect("refreshed catalog outcome");
    assert!(!refreshed.available);
    assert_eq!(refreshed.codata, None);
    assert!(refreshed.entries.is_empty());
    assert_eq!(
        refreshed.error.as_deref(),
        Some(JULIA_CONSTANTS_UNAVAILABLE)
    );
    assert!(refreshed.error.as_deref().is_some_and(|message| {
        message.contains("Julia") && message.contains("SageMath") && message.contains("Settings")
    }));
}

#[test]
fn evaluates_numeric_arithmetic_constants_functions_and_combinatorics() {
    if !julia_available() {
        return;
    }
    let mut h = Harness::spawn();
    assert_eq!(h.expect_ready_with_constants(), JULIA_VERSION);

    for (id, input, expected) in [
        (1, "1 + 2*3", "7"),
        (2, "(1 + 2)*3", "9"),
        (3, "1 - (2 - 3)", "2"),
        (4, "2^3", "8"),
        (5, "-2 + 5", "3"),
        (10, "1/3", "1/3"),
        (11, "2/3", "2/3"),
        (12, "7/2", "7/2"),
        (13, "1/2 + 1/3", "5/6"),
        (14, "(1/2)/3", "1/6"),
        (20, "1.5 + 2", "3.5"),
        (21, "1.5/2", "0.75"),
        (22, "1/2.0", "0.5"),
        (30, "pi", "3.141592653589793"),
        (31, "e", "2.718281828459045"),
        (32, "i", "i"),
        (33, "i^2", "-1"),
        (34, "inf", "Inf"),
        (35, "oo", "Inf"),
        (36, "-inf", "-Inf"),
        (40, "sin(pi/2)", "1"),
        (41, "cos(pi)", "-1"),
        (42, "log(exp(1))", "1"),
        (43, "ln(e)", "1"),
        (44, "exp(0)", "1"),
        (45, "sqrt(4)", "2"),
        (46, "abs(-3)", "3"),
        (47, "round(2.5)", "2"),
        (48, "round(3.5)", "4"),
        (49, "floor(2.9)", "2"),
        (50, "ceil(2.1)", "3"),
        (51, "sign(-2)", "-1"),
        (52, "sgn(-2)", "-1"),
        (60, "factorial(5)", "120"),
        (61, "5!", "120"),
        (62, "factorial(25)", "15511210043330985984000000"),
        (
            63,
            "factorial(50)",
            "30414093201713378043612608166064768844377641568960512000000000000",
        ),
        (64, "binom(50, 2)", "1225"),
        (65, "choose(100, 50)", "100891344545564193334812497256"),
    ] {
        assert_eq!(h.expect_input_text(id, input), expected, "{input}");
    }

    let pi = h.expect_input_ok(70, "pi");
    assert_eq!(pi.text.as_deref(), Some("3.141592653589793"));
    assert_eq!(pi.latex.as_deref(), Some("\\pi"));
    let rational = h.expect_input_ok(71, "1/3");
    assert_eq!(rational.text.as_deref(), Some("1/3"));
    assert_eq!(rational.latex.as_deref(), Some("\\frac{1}{3}"));
    let sum = h.expect_input_ok(72, "1/2 + 1/3");
    assert_eq!(sum.text.as_deref(), Some("5/6"));
    assert_eq!(sum.latex.as_deref(), Some("\\frac{5}{6}"));

    // Direct protocol exact-rational spellings (bypassing friendly lowering).
    for (id, code, text, latex) in [
        (200, "1//3", "1/3", "\\frac{1}{3}"),
        (201, "1//2+1//3", "5/6", "\\frac{5}{6}"),
        (202, "2//4", "1/2", "\\frac{1}{2}"),
        (203, "4//2", "2", "2"),
    ] {
        let result = h.expect_direct_ok(id, EvalKind::Expression, code, None);
        assert_eq!(result.text.as_deref(), Some(text), "{code}");
        assert_eq!(result.latex.as_deref(), Some(latex), "{code}");
    }
}

#[test]
fn assignments_display_storage_dependent_values_and_failed_cleanup() {
    if !julia_available() {
        return;
    }
    let mut h = Harness::spawn();
    assert_eq!(h.expect_ready_with_constants(), JULIA_VERSION);

    assert_eq!(h.expect_input_text(1, "a = 5"), "a = 5");
    assert_eq!(h.expect_input_text(2, "b = a^2"), "b = 25");
    assert_eq!(h.expect_input_text(3, "a + b"), "30");
    assert_eq!(h.expect_input_text(4, "z = a + b"), "z = 30");
    assert_eq!(h.expect_input_text(5, "z"), "30");

    let rational_assignment = h.expect_input_ok(10, "r = 1/3");
    assert_eq!(rational_assignment.text.as_deref(), Some("r = 1/3"));
    assert_eq!(
        rational_assignment.latex.as_deref(),
        Some("r = \\frac{1}{3}")
    );
    let rational_read = h.expect_input_ok(11, "r");
    assert_eq!(rational_read.text.as_deref(), Some("1/3"));
    assert_eq!(rational_read.latex.as_deref(), Some("\\frac{1}{3}"));

    let matrix_assignment = h.expect_input_ok(12, "M = [1, 2; 3, 4]");
    assert_eq!(matrix_assignment.text.as_deref(), Some("M = [1, 2; 3, 4]"));
    assert_eq!(
        matrix_assignment.latex.as_deref(),
        Some("M = \\begin{pmatrix} 1 & 2 \\\\ 3 & 4 \\end{pmatrix}")
    );
    let matrix_read = h.expect_input_ok(13, "M");
    assert_eq!(matrix_read.text.as_deref(), Some("[1, 2; 3, 4]"));
    assert_eq!(
        matrix_read.latex.as_deref(),
        Some("\\begin{pmatrix} 1 & 2 \\\\ 3 & 4 \\end{pmatrix}")
    );

    let failed = h.expect_input_result(20, "bad = sqrt(-1)");
    assert!(!failed.ok, "failed assignment must not succeed");
    let failed_error = failed.error.expect("failure details");
    assert_eq!(failed_error.kind, "JuliaError");
    assert!(
        failed_error.message.contains("Julia error:"),
        "{}",
        failed_error.message
    );
    assert!(
        !failed_error.message.contains("Traceback"),
        "{}",
        failed_error.message
    );
    let unknown = h.expect_direct_error(21, EvalKind::Expression, "bad", None, "ValueError");
    assert!(
        unknown.message.contains("unknown identifier `bad`"),
        "{}",
        unknown.message
    );

    // Prior assignments and display/storage consistency survive the failure.
    assert_eq!(h.expect_input_text(22, "a"), "5");
    assert_eq!(h.expect_input_text(23, "r"), "1/3");
    assert_eq!(h.expect_input_text(24, "M"), "[1, 2; 3, 4]");
}

#[test]
fn evaluates_matrices_vectors_linear_algebra_and_complex_with_latex() {
    if !julia_available() {
        return;
    }
    let mut h = Harness::spawn();
    assert_eq!(h.expect_ready_with_constants(), JULIA_VERSION);

    for (id, input, expected) in [
        (1, "[1, 2, 3]", "[1, 2, 3]"),
        (2, "[1, 2; 3, 4]", "[1, 2; 3, 4]"),
        (3, "[[1, 2], [3, 4]]", "[1, 2; 3, 4]"),
        (4, "[1/2, 2; 3, 4]", "[1/2, 2; 3, 4]"),
        (5, "transpose([1, 2, 3])", "[1, 2, 3]"),
        (6, "transpose([[1, 2], [3, 4]])", "[1, 3; 2, 4]"),
        (7, "det([[1, 2], [3, 4]])", "-2"),
        (8, "inverse([[2, 0], [0, 4]])", "[0.5, 0; 0, 0.25]"),
        (9, "rank([[1, 2], [3, 4]])", "2"),
        (10, "rank([[1, 2], [2, 4]])", "1"),
        (11, "trace([[1, 2], [3, 4]])", "5"),
        (12, "eigenvalues([[2, 0], [0, 3]])", "[2, 3]"),
        (13, "dot([1, 2, 3], [4, 5, 6])", "32"),
        (14, "cross([1, 2, 3], [4, 5, 6])", "[-3, 6, -3]"),
        (15, "[1, 2, 3] × [4, 5, 6]", "[-3, 6, -3]"),
        (16, "norm([3, 4])", "5"),
        (17, "[[1, 2], [3, 4]] * [5, 6]", "[17, 39]"),
        (20, "conjugate(3 + 4i)", "3 - 4i"),
        (21, "conj(2 + i)", "2 - i"),
        (22, "real_part(3 + 4i)", "3"),
        (23, "re(3 + 4i)", "3"),
        (24, "imag_part(3 + 4i)", "4"),
        (25, "im(3 + 4i)", "4"),
        (26, "arg(1 + i)", "0.7853981633974483"),
        (27, "abs(3 + 4i)", "5"),
        (
            28,
            "polar(2, pi/3)",
            "1.0000000000000002 + 1.7320508075688772i",
        ),
        (
            29,
            "rect(2, pi/3)",
            "1.0000000000000002 + 1.7320508075688772i",
        ),
        (
            30,
            "polar(1 + 2, pi/3)",
            "1.5000000000000004 + 2.598076211353316i",
        ),
        (31, "rect(1 + 1, 0)", "2"),
    ] {
        let result = h.expect_input_ok(id, input);
        assert_eq!(result.text.as_deref(), Some(expected), "{input}");
    }

    let vector = h.expect_input_ok(40, "[1, 2, 3]");
    assert_eq!(
        vector.latex.as_deref(),
        Some("\\begin{pmatrix} 1 \\\\ 2 \\\\ 3 \\end{pmatrix}")
    );
    let matrix = h.expect_input_ok(41, "[1, 2; 3, 4]");
    assert_eq!(
        matrix.latex.as_deref(),
        Some("\\begin{pmatrix} 1 & 2 \\\\ 3 & 4 \\end{pmatrix}")
    );
    let inverse = h.expect_input_ok(42, "inverse([[2, 0], [0, 4]])");
    assert_eq!(
        inverse.latex.as_deref(),
        Some("\\begin{pmatrix} 0.5 & 0 \\\\ 0 & 0.25 \\end{pmatrix}")
    );
    let eigenvalues = h.expect_input_ok(43, "eigenvalues([[2, 0], [0, 3]])");
    assert_eq!(
        eigenvalues.latex.as_deref(),
        Some("\\begin{pmatrix} 2 \\\\ 3 \\end{pmatrix}")
    );
    let complex = h.expect_input_ok(44, "conjugate(3 + 4i)");
    assert_eq!(complex.text.as_deref(), Some("3 - 4i"));
    assert_eq!(complex.latex.as_deref(), Some("3 - 4i"));

    for (id, input, text, latex) in [
        (
            50,
            "transpose([1, 2, 3])",
            "[1, 2, 3]",
            "\\begin{pmatrix} 1 & 2 & 3 \\end{pmatrix}",
        ),
        (
            51,
            "transpose([[1, 2], [3, 4]])",
            "[1, 3; 2, 4]",
            "\\begin{pmatrix} 1 & 3 \\\\ 2 & 4 \\end{pmatrix}",
        ),
        (52, "det([[1, 2], [3, 4]])", "-2", "-2"),
        (53, "rank([[1, 2], [3, 4]])", "2", "2"),
        (54, "trace([[1, 2], [3, 4]])", "5", "5"),
        (55, "dot([1, 2, 3], [4, 5, 6])", "32", "32"),
        (
            56,
            "cross([1, 2, 3], [4, 5, 6])",
            "[-3, 6, -3]",
            "\\begin{pmatrix} -3 \\\\ 6 \\\\ -3 \\end{pmatrix}",
        ),
        (57, "norm([3, 4])", "5", "5"),
        (
            58,
            "polar(2, pi/3)",
            "1.0000000000000002 + 1.7320508075688772i",
            "1.0000000000000002 + 1.7320508075688772i",
        ),
        (
            59,
            "rect(2, pi/3)",
            "1.0000000000000002 + 1.7320508075688772i",
            "1.0000000000000002 + 1.7320508075688772i",
        ),
    ] {
        let result = h.expect_input_ok(id, input);
        assert_eq!(result.text.as_deref(), Some(text), "{input}");
        assert_eq!(result.latex.as_deref(), Some(latex), "{input}");
    }
}

#[test]
fn column_and_one_by_one_matrix_literals_preserve_two_dimensional_shape() {
    if !julia_available() {
        return;
    }
    let mut h = Harness::spawn();
    assert_eq!(h.expect_ready_with_constants(), JULIA_VERSION);

    let column = h.expect_input_ok(1, "[1; 2; 3]");
    assert_eq!(column.text.as_deref(), Some("[1; 2; 3]"));
    assert_eq!(
        column.latex.as_deref(),
        Some("\\begin{pmatrix} 1 \\\\ 2 \\\\ 3 \\end{pmatrix}")
    );

    let sum = h.expect_input_ok(2, "[1; 2; 3] + [4; 5; 6]");
    assert_eq!(sum.text.as_deref(), Some("[5; 7; 9]"));
    assert_eq!(
        sum.latex.as_deref(),
        Some("\\begin{pmatrix} 5 \\\\ 7 \\\\ 9 \\end{pmatrix}")
    );

    let row = h.expect_input_ok(3, "transpose([1; 2; 3])");
    assert_eq!(row.text.as_deref(), Some("[1, 2, 3]"));
    assert_eq!(
        row.latex.as_deref(),
        Some("\\begin{pmatrix} 1 & 2 & 3 \\end{pmatrix}")
    );

    let product = h.expect_input_ok(4, "[1, 2; 3, 4] * [5; 6]");
    assert_eq!(product.text.as_deref(), Some("[17; 39]"));
    assert_eq!(
        product.latex.as_deref(),
        Some("\\begin{pmatrix} 17 \\\\ 39 \\end{pmatrix}")
    );

    let single = h.expect_input_ok(5, "[[1]]");
    assert_eq!(single.text.as_deref(), Some("[1]"));
    assert_eq!(
        single.latex.as_deref(),
        Some("\\begin{pmatrix} 1 \\end{pmatrix}")
    );

    let single_det = h.expect_input_ok(6, "det([[2]])");
    assert_eq!(single_det.text.as_deref(), Some("2"));
    assert_eq!(single_det.latex.as_deref(), Some("2"));

    let single_inverse = h.expect_input_ok(7, "inverse([[2]])");
    assert_eq!(single_inverse.text.as_deref(), Some("[0.5]"));
    assert_eq!(
        single_inverse.latex.as_deref(),
        Some("\\begin{pmatrix} 0.5 \\end{pmatrix}")
    );

    let assignment = h.expect_input_ok(8, "C = [1; 2; 3]");
    assert_eq!(assignment.text.as_deref(), Some("C = [1; 2; 3]"));
    assert_eq!(
        assignment.latex.as_deref(),
        Some("C = \\begin{pmatrix} 1 \\\\ 2 \\\\ 3 \\end{pmatrix}")
    );
    assert_eq!(h.expect_input_text(9, "C"), "[1; 2; 3]");
    assert_eq!(h.expect_input_text(10, "rank(C)"), "1");

    let non_square = h.expect_input_error(11, "inverse([1; 2; 3])");
    assert_eq!(non_square.kind, "JuliaError");
    assert!(
        non_square.message.contains("matrix is not square"),
        "{}",
        non_square.message
    );
    assert!(!non_square.message.contains("::"), "{}", non_square.message);
    h.bridge.shutdown();
}

#[test]
fn protocol_rejections_preserve_session_and_deny_sympy_fallback() {
    if !julia_available() {
        return;
    }
    let script = builtin_worker_script("src/cas/worker/julia_worker.py")
        .expect("Julia embedded worker script");
    assert_no_external_cas_shelling(script);

    let mut h = Harness::spawn();
    assert_eq!(h.expect_ready_with_constants(), JULIA_VERSION);
    assert_eq!(h.expect_input_text(1, "a = 5"), "a = 5");

    let syntax = h.expect_direct_error(2, EvalKind::Expression, "1+", None, "ValueError");
    assert!(syntax.message.contains("incomplete"), "{}", syntax.message);
    let runtime = h.expect_direct_error(3, EvalKind::Expression, "sqrt(-1)", None, "JuliaError");
    assert!(
        runtime.message.contains("Julia error:"),
        "{}",
        runtime.message
    );
    assert!(
        runtime.message.contains("DomainError"),
        "{}",
        runtime.message
    );
    let matrix = h.expect_input_error(4, "inverse([[1, 2], [3, 4], [5, 6]])");
    assert_eq!(matrix.kind, "JuliaError");
    assert!(
        matrix.message.contains("matrix is not square"),
        "{}",
        matrix.message
    );
    assert!(!matrix.message.contains("Traceback"), "{}", matrix.message);
    let factorial = h.expect_input_error(5, "factorial(1/2)");
    assert_eq!(factorial.kind, "JuliaError");
    assert!(
        factorial
            .message
            .contains("factorial does not accept rational arguments"),
        "{}",
        factorial.message
    );
    assert!(!factorial.message.contains("::"), "{}", factorial.message);
    assert!(
        !factorial.message.contains("Rational{"),
        "{}",
        factorial.message
    );
    assert!(
        !factorial.message.contains("Closest candidates"),
        "{}",
        factorial.message
    );
    let operator = h.expect_input_error(6, "[1, 2; 3, 4] + 1");
    assert_eq!(operator.kind, "JuliaError");
    assert!(
        operator
            .message
            .contains("operator + does not accept arguments of type matrix, integer"),
        "{}",
        operator.message
    );
    assert!(!operator.message.contains("::"), "{}", operator.message);
    assert!(
        !operator.message.contains("Matrix{"),
        "{}",
        operator.message
    );
    assert!(
        !operator.message.contains("Closest candidates"),
        "{}",
        operator.message
    );

    for (id, kind, feature) in [
        (10_u64, EvalKind::Raw, "raw backend code"),
        (11, EvalKind::Plot, "plots"),
    ] {
        let unsupported = h.expect_direct_error(id, kind, "1+1", None, "UnsupportedCapability");
        assert!(
            unsupported.message.contains(feature),
            "{}",
            unsupported.message
        );
        assert!(
            unsupported.message.contains("Julia"),
            "{}",
            unsupported.message
        );
        assert!(
            unsupported.message.contains("SageMath") && unsupported.message.contains("Settings"),
            "{}",
            unsupported.message
        );
    }

    for (id, code) in [
        (20_u64, "system(1)"),
        (21, "eval(1)"),
        (22, "exit(1)"),
        (23, "gamma(1)"),
        (24, "erf(1)"),
        (25, "foo(1)"),
        (26, "Base.sin(1)"),
        (27, "1;2"),
        (28, "\"str\""),
        (29, "x -> x + 1"),
        (30, "1=2"),
        (31, "[1,2"),
        (32, "(1+2"),
    ] {
        let rejected = h.expect_direct_error(id, EvalKind::Expression, code, None, "ValueError");
        assert!(!rejected.message.is_empty(), "{code}");
    }

    for (id, constant) in [
        (40_u64, "e"),
        (41, "i"),
        (42, "I"),
        (43, "oo"),
        (44, "inf"),
        (45, "infinity"),
        (46, "E"),
    ] {
        let rejected =
            h.expect_direct_error(id, EvalKind::Expression, constant, None, "ValueError");
        assert!(
            rejected.message.contains("unknown constant"),
            "{constant}: {}",
            rejected.message
        );
        assert!(
            rejected.message.contains("SageMath") && rejected.message.contains("Settings"),
            "{constant}: {}",
            rejected.message
        );
    }

    for (offset, name) in [
        "pi",
        "im",
        "Inf",
        "NaN",
        "sin",
        "big",
        "system",
        "eval",
        "Base",
        "ENV",
        "lc_val",
        "LC_SESSION_VARS",
        "__x",
        "_",
        "end",
        "while",
        "i",
        "e",
    ]
    .into_iter()
    .enumerate()
    {
        let rejected = h.expect_direct_error(
            60 + offset as u64,
            EvalKind::Assignment,
            "5",
            Some(name),
            "ValueError",
        );
        assert!(
            rejected.message.contains("reserved assignment name"),
            "{name}: {}",
            rejected.message
        );
    }

    for (offset, name) in ["", "1x", "a b", "x\n"].into_iter().enumerate() {
        let rejected = h.expect_direct_failure(
            100 + offset as u64,
            EvalKind::Assignment,
            "5",
            Some(name),
            "ValueError",
        );
        assert!(
            rejected.message.contains("invalid assignment name"),
            "{name:?}: {}",
            rejected.message
        );
    }

    assert_eq!(h.expect_input_text(120, "a + 1"), "6");
    assert_eq!(h.expect_input_text(121, "a"), "5");
    assert_eq!(h.expect_input_text(122, "1 + 1"), "2");
}

#[test]
fn raw_protocol_malformed_and_unknown_requests_return_structured_errors() {
    if !julia_available() {
        return;
    }
    use std::io::Write;

    let manifest = julia_manifest();
    let script = builtin_worker_script("src/cas/worker/julia_worker.py")
        .expect("Julia embedded worker script");
    let interpreter =
        discover_manifest_interpreter(&manifest, None).expect("discover Julia Python proxy");
    let envs: Vec<(&str, &str)> = interpreter
        .env
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    let mut child =
        spawn_python_worker_with_env(&interpreter, script, &envs).expect("spawn raw Julia worker");
    let mut stdin = child.stdin.take().expect("raw worker stdin");
    for line in [
        "{not json",
        "[]",
        "{\"type\":\"bogus\",\"id\":3}",
        "{\"type\":\"eval\",\"id\":4,\"kind\":\"weird\",\"code\":\"1+1\"}",
        "{\"type\":\"eval\",\"id\":5,\"kind\":\"expression\",\"code\":\"1+1\",\"replay\":\"yes\"}",
        "{\"type\":\"ping\",\"id\":6}",
        "{\"type\":\"eval\",\"id\":7,\"kind\":\"expression\",\"code\":\"1+1\"}",
    ] {
        writeln!(stdin, "{line}").expect("write raw worker request");
    }
    stdin.flush().expect("flush raw worker requests");
    drop(stdin);
    let output = child.wait_with_output().expect("raw worker output");
    assert!(
        output.status.success(),
        "raw Julia worker failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("raw worker stdout is UTF-8");
    let responses: Vec<serde_json::Value> = stdout
        .lines()
        .map(|line| serde_json::from_str(line).expect("worker response is JSON"))
        .collect();
    assert_eq!(responses.len(), 7, "responses: {responses:#?}");

    assert_eq!(responses[0]["type"], "result");
    assert_eq!(responses[0]["id"], 0);
    assert_eq!(responses[0]["ok"], false);
    assert_eq!(responses[0]["error"]["kind"], "JSONDecodeError");
    assert!(!responses[0]["error"]["message"]
        .as_str()
        .unwrap_or_default()
        .is_empty());

    assert_eq!(responses[1]["type"], "result");
    assert_eq!(responses[1]["id"], 0);
    assert_eq!(responses[1]["ok"], false);
    assert_eq!(responses[1]["error"]["kind"], "ValueError");
    assert!(responses[1]["error"]["message"]
        .as_str()
        .is_some_and(|message| message.contains("JSON object")));

    assert_eq!(responses[2]["type"], "result");
    assert_eq!(responses[2]["id"], 3);
    assert_eq!(responses[2]["ok"], false);
    assert_eq!(responses[2]["error"]["kind"], "ValueError");
    assert!(responses[2]["error"]["message"]
        .as_str()
        .is_some_and(|message| message.contains("unknown request type")));

    assert_eq!(responses[3]["type"], "result");
    assert_eq!(responses[3]["id"], 4);
    assert_eq!(responses[3]["ok"], false);
    assert_eq!(responses[3]["error"]["kind"], "UnsupportedCapability");
    assert!(
        responses[3]["error"]["message"]
            .as_str()
            .is_some_and(
                |message| message.contains("unknown constructs") && message.contains("Julia")
            )
    );

    assert_eq!(responses[4]["type"], "result");
    assert_eq!(responses[4]["id"], 5);
    assert_eq!(responses[4]["ok"], false);
    assert_eq!(responses[4]["error"]["kind"], "ValueError");
    assert!(responses[4]["error"]["message"]
        .as_str()
        .is_some_and(|message| message.contains("replay flag must be a boolean")));

    assert_eq!(responses[5]["type"], "pong");
    assert_eq!(responses[5]["id"], 6);
    assert_eq!(responses[5]["sage_version"], JULIA_VERSION);

    assert_eq!(responses[6]["type"], "result");
    assert_eq!(responses[6]["id"], 7);
    assert_eq!(responses[6]["ok"], true);
    assert_eq!(responses[6]["text"], "2");
}

#[test]
fn timeout_returns_structured_error_restarts_and_replays_assignments() {
    if !julia_available() {
        return;
    }
    let dir = TempDir::new("timeout");
    let worker_script = builtin_worker_script("src/cas/worker/julia_worker.py")
        .expect("Julia embedded script")
        .to_string();
    std::fs::write(dir.path.join("julia_worker.py"), worker_script)
        .expect("write embedded worker copy");
    let source = JULIA_MANIFEST_TOML
        .replace(
            "embedded_script = \"src/cas/worker/julia_worker.py\"",
            "embedded_script = \"julia_worker.py\"",
        )
        .replace(
            "[capabilities]",
            "[worker.env]\nLOCALCAS_JULIA_TIMEOUT_MS = \"3000\"\n\n[capabilities]",
        );
    let manifest = load_manifest(&source).expect("modified timeout manifest");
    let mut h = Harness::spawn_with(manifest, Some(&dir.path), None);
    assert_eq!(h.expect_ready_with_constants(), JULIA_VERSION);
    assert_eq!(h.expect_input_text(1, "a = 5"), "a = 5");

    let started = Instant::now();
    h.submit_direct(2, EvalKind::Expression, &slow_factorial_expression(), None);
    h.expect_started(2);
    let result = h.expect_completed(2).expect("timeout result transport");
    assert!(!result.ok);
    let error = result.error.expect("timeout error");
    assert_eq!(error.kind, "Timeout", "{}", error.message);
    assert!(
        error
            .message
            .contains("Julia error: evaluation timed out after 3000 ms"),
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
        started.elapsed() < Duration::from_secs(15),
        "timeout took {:?}",
        started.elapsed()
    );

    assert_eq!(h.expect_input_text(3, "a + 1"), "6");
    assert_eq!(h.expect_input_text(4, "a"), "5");
    assert_eq!(h.expect_input_text(5, "1 + 1"), "2");
    h.bridge.shutdown();
}

#[test]
fn cancellation_of_slow_computation_restarts_and_replays_queued_work() {
    if !julia_available() {
        return;
    }
    let mut h = Harness::spawn();
    assert_eq!(h.expect_ready_with_constants(), JULIA_VERSION);
    assert_eq!(h.expect_input_text(1, "a = 5"), "a = 5");
    assert_eq!(h.expect_input_text(2, "b = a + 1"), "b = 6");

    let failed = h.expect_input_result(3, "bad = inverse([[1, 2], [3, 4], [5, 6]])");
    assert!(!failed.ok, "failed assignment must not enter replay log");

    h.submit_direct(4, EvalKind::Expression, &slow_factorial_expression(), None);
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
    let undefined = h.expect_direct_error(8, EvalKind::Expression, "bad", None, "ValueError");
    assert!(
        undefined.message.contains("unknown identifier `bad`"),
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
fn hostile_base_env_is_sanitized_and_discovery_override_and_missing_errors_work() {
    let manifest = julia_manifest();
    let available = julia_available();
    if available {
        // Positive discovery/override probes launch Julia, so guard them.
        let probe = probe_manifest(&manifest, None).expect("Julia discovery probe");
        assert_eq!(probe.version.as_deref(), Some(JULIA_VERSION));
        let detail = probe.detail.expect("probe detail");
        let target = detail
            .split_once("Julia target `")
            .expect("Julia probe detail names target path")
            .1;
        let executable = target
            .split_once('`')
            .expect("Julia probe target path is backtick-delimited")
            .0
            .to_string();
        let override_probe =
            probe_manifest(&manifest, Some(&executable)).expect("explicit Julia override probes");
        assert_eq!(override_probe.version.as_deref(), Some(JULIA_VERSION));
    }

    // Negative missing/invalid override checks never require Julia to exist.
    let missing_source = JULIA_MANIFEST_TOML
        .replace(
            "override_env = \"LOCALCAS_JULIA_PATH\"",
            "override_env = \"LOCALCAS_JULIA_MISSING_TEST_PATH\"",
        )
        .replace(
            "program_env = \"LOCALCAS_JULIA_PATH\"",
            "program_env = \"LOCALCAS_JULIA_MISSING_TEST_PATH\"",
        )
        .replace(
            "program_candidates = [\"julia\", \"/usr/bin/julia\"]",
            "program_candidates = [\"/nonexistent/localcas-julia-bin\"]",
        );
    assert_ne!(missing_source, JULIA_MANIFEST_TOML);
    let missing_manifest =
        load_manifest(&missing_source).expect("missing-target manifest validates");
    let missing_error = probe_manifest(&missing_manifest, None)
        .expect_err("missing Julia executable must fail discovery");
    assert!(
        missing_error.contains("failed to find a Julia interpreter"),
        "{missing_error}"
    );
    assert!(
        missing_error.contains("Julia not found — check Settings (Julia executable)"),
        "{missing_error}"
    );
    assert!(
        missing_error.contains("/nonexistent/localcas-julia-bin"),
        "{missing_error}"
    );

    // An invalid override reports an actionable startup error.
    let dir = TempDir::new("invalid-override");
    let handle = BackendHandle::spawn_manifest(
        &manifest,
        None,
        Some("/nonexistent/localcas-julia-override".to_string()),
        dir.path.clone(),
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
                        message.contains("failed to find a Julia interpreter"),
                        "{message}"
                    );
                    assert!(
                        message.contains("/nonexistent/localcas-julia-override"),
                        "{message}"
                    );
                    assert!(
                        message.contains("Julia not found — check Settings (Julia executable)"),
                        "{message}"
                    );
                    assert!(message.contains("Julia executable"), "{message}");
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

    if !available {
        return;
    }

    // Hostile inherited Julia settings are overridden by the worker's
    // stdlib-only base environment; HOME/PATH stay inherited.
    let hostile_dir = TempDir::new("hostile-env");
    let worker_script = builtin_worker_script("src/cas/worker/julia_worker.py")
        .expect("Julia embedded script")
        .to_string();
    std::fs::write(hostile_dir.path.join("julia_worker.py"), worker_script)
        .expect("write embedded worker copy");
    let hostile_source = JULIA_MANIFEST_TOML
        .replace(
            "embedded_script = \"src/cas/worker/julia_worker.py\"",
            "embedded_script = \"julia_worker.py\"",
        )
        .replace(
            "[capabilities]",
            "[worker.env]\nJULIA_LOAD_PATH = \"/nonexistent/load-path\"\nJULIA_NUM_THREADS = \"8\"\nJULIA_PKG_OFFLINE = \"false\"\n\n[capabilities]",
        );
    assert_ne!(hostile_source, JULIA_MANIFEST_TOML);
    let hostile_manifest = load_manifest(&hostile_source).expect("hostile-env manifest validates");
    let mut h = Harness::spawn_with(hostile_manifest, Some(&hostile_dir.path), None);
    assert_eq!(h.expect_ready_with_constants(), JULIA_VERSION);
    assert_eq!(h.expect_input_text(1, "1 + 1"), "2");
    assert_eq!(h.expect_input_text(2, "sin(pi/2)"), "1");
    h.bridge.shutdown();
}

#[test]
fn direct_validation_rejects_injection_and_expression_non_mutation() {
    if !julia_available() {
        return;
    }
    let mut h = Harness::spawn();
    let version = h.expect_ready_with_constants();
    assert_eq!(version, JULIA_VERSION);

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
