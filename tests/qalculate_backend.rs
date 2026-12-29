use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use localcas::cas::qalculate::{
    constants_message, constants_unavailable_message, discover_qalculate_interpreter,
};
use localcas::cas::{
    BackendCapabilities, BackendDescriptor, BackendEvent, BackendHandle, BackendId,
    BackendLowering, BackendRequest, BackendResult, BackendStatus, EvalKind, QalculateLowering,
};
use localcas::mathlang::CalculationKind;

const WAIT_TIMEOUT: Duration = Duration::from_secs(30);
static NEXT_DIR: AtomicU64 = AtomicU64::new(0);
static QALCULATE_AVAILABLE: OnceLock<bool> = OnceLock::new();

fn qalculate_available() -> bool {
    *QALCULATE_AVAILABLE.get_or_init(|| match discover_qalculate_interpreter(None) {
        Ok(_) => true,
        Err(err) => {
            eprintln!("skipping Qalculate! backend integration tests: {err}");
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
    fn spawn(qalc_path: Option<String>) -> Self {
        let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let plot_dir = std::env::temp_dir().join(format!(
            "localcas-qalculate-bridge-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&plot_dir);
        let _ = std::fs::create_dir_all(&plot_dir);
        let bridge = BackendHandle::spawn_qalculate(qalc_path, plot_dir.clone(), Arc::new(|| {}));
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
        let lowered = QalculateLowering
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

#[test]
fn handshake_version_capabilities_and_static_constants_shape() {
    if !qalculate_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    assert_eq!(h.bridge.id(), BackendId::Qalculate);
    assert_eq!(h.bridge.descriptor(), BackendDescriptor::qalculate());
    assert_eq!(h.bridge.capabilities(), BackendCapabilities::qalculate());
    assert_eq!(h.bridge.capabilities().backend, BackendId::Qalculate);
    assert!(h.bridge.capabilities().units_conversions);
    assert!(h.bridge.capabilities().physical_constants);
    assert!(!h.bridge.capabilities().raw_code);
    assert!(!h.bridge.capabilities().plots);

    let version = h.expect_startup_ready();
    assert_eq!(version, "Qalculate! 5.13.1");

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
    assert_eq!(catalog.error.as_deref(), Some(constants_message()));
    assert!(catalog.error.as_deref().is_some_and(|message| {
        message.contains("Qalculate!")
            && message.contains("SageMath")
            && message.contains("Settings")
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
fn evaluates_arithmetic_exact_rationals_decimals_power_and_symbolic_autosimplify() {
    if !qalculate_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    let version = h.expect_ready_with_constants();
    assert_eq!(version, "Qalculate! 5.13.1");

    assert_eq!(h.expect_input_text(1, "2 + 2"), "4");
    assert_eq!(h.expect_input_text(2, "1/3"), "1/3");
    assert_eq!(h.expect_input_text(3, "0.1 + 0.2"), "0.3");
    assert_eq!(h.expect_input_text(4, "7/8"), "0.875");
    assert_eq!(h.expect_input_text(5, "1.5 * 2"), "3");

    let power = h.expect_input_ok(6, "2^100");
    assert_eq!(power.text.as_deref(), Some("1.267650600 × 10^30"));
    assert_eq!(power.latex.as_deref(), Some("1.267650600 \\times 10^{30}"));
    assert!(power.stdout.is_empty());
    assert!(power.stderr.is_empty());
    assert_eq!(power.image_path, None);

    assert_eq!(h.expect_input_text(7, "x + 1"), "x+1");
    assert_eq!(h.expect_input_text(8, "(x + 1)^2"), "x^2+2*x+1");
    assert_eq!(h.expect_input_text(9, "(x^2 - 1)/(x - 1)"), "x+1");

    let symbolic = h.expect_input_ok(10, "x^2 + 1");
    assert_eq!(symbolic.text.as_deref(), Some("x^2+1"));
    assert!(symbolic
        .latex
        .as_deref()
        .is_some_and(|value| !value.is_empty()));
}

#[test]
fn evaluates_functions_calculus_sum_product_and_solve() {
    if !qalculate_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    assert_eq!(h.expect_input_text(1, "sin(pi/2)"), "1");
    assert_eq!(h.expect_input_text(2, "cos(0)"), "1");
    assert_eq!(h.expect_input_text(3, "ln(e)"), "1");
    assert_eq!(h.expect_input_text(4, "log(exp(2))"), "2");
    assert_eq!(h.expect_input_text(5, "exp(0)"), "1");
    assert_eq!(h.expect_input_text(6, "sqrt(9)"), "3");

    assert_eq!(h.expect_input_text(7, "d/dx x^3"), "3*x^2");
    assert_eq!(h.expect_input_text(8, "int x^2 dx"), "x^3/3+C");
    assert_eq!(h.expect_input_text(9, "int 0..1 x^2 dx"), "1/3");
    assert_eq!(h.expect_input_text(10, "sum n, n=1..5"), "15");
    assert_eq!(h.expect_input_text(11, "prod n, n=1..5"), "120");
    assert_eq!(h.expect_input_text(12, "sum x^2, x=1..3"), "14");

    let solved = h.expect_input_ok(13, "solve(x^2 - 5x + 6 = 0, x)");
    let solved_text = solved.text.as_deref().unwrap_or_default();
    assert!(
        solved_text.contains('3') && solved_text.contains('2'),
        "unexpected solve text: {solved_text:?}"
    );
    assert!(solved_text.starts_with('['), "{solved_text:?}");
    assert!(solved
        .latex
        .as_deref()
        .is_some_and(|value| !value.is_empty()));

    assert_eq!(h.expect_input_text(14, "solve(x^2 = 4)"), "[2 -2]");
    assert_eq!(h.expect_input_text(15, "solve(2x + 3 = 7, x)"), "2");

    let infinite_sum = h.expect_input_ok(16, "sum 1/n^2, n=1..inf");
    assert_eq!(
        infinite_sum.text.as_deref(),
        Some("sum(1/n^2,1,+infinity)"),
        "Qalculate! currently leaves infinite sums unevaluated"
    );
    assert_eq!(
        infinite_sum.latex.as_deref(),
        Some("\\sum_{n=1}^{+infinity} \\frac{1}{n^{2}}"),
        "infinite sum LaTeX pins Qalculate!'s symbolic output"
    );
}

#[test]
fn evaluates_complex_numbers_and_combinatorics_mappings() {
    if !qalculate_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    assert_eq!(h.expect_input_text(1, "i^2"), "-1");
    assert_eq!(h.expect_input_text(2, "conjugate(3 + 4i)"), "3-4*i");
    assert_eq!(h.expect_input_text(3, "conj(3 + 4i)"), "3-4*i");
    assert_eq!(h.expect_input_text(4, "real_part(3 + 4i)"), "3");
    assert_eq!(h.expect_input_text(5, "re(3 + 4i)"), "3");
    assert_eq!(h.expect_input_text(6, "imag_part(3 + 4i)"), "4");
    assert_eq!(h.expect_input_text(7, "im(3 + 4i)"), "4");
    assert_eq!(h.expect_input_text(8, "arg(3 + 4i)"), "0.9272952180");
    let polar = h.expect_input_text(9, "polar(2, pi/3)");
    let rect = h.expect_input_text(10, "rect(2, pi/3)");
    for text in [&polar, &rect] {
        assert!(text.contains('1'), "{text}");
        assert!(text.contains("1.732050808"), "{text}");
        assert!(text.contains('i'), "{text}");
    }

    assert_eq!(h.expect_input_text(11, "binom(5, 2)"), "10");
    assert_eq!(h.expect_input_text(12, "choose(5, 2)"), "10");
    assert_eq!(h.expect_input_text(13, "perm(5, 2)"), "20");
    assert_eq!(h.expect_input_text(14, "falling_factorial(5, 2)"), "20");
    assert_eq!(h.expect_input_text(15, "rising_factorial(5, 2)"), "30");
    assert_eq!(h.expect_input_text(16, "multinomial(3, 1, 2)"), "60");
    assert_eq!(h.expect_input_text(17, "gamma(5)"), "24");
    assert_eq!(h.expect_input_text(18, "factorial(5)"), "120");
    assert_eq!(h.expect_input_text(19, "5!"), "120");
}

#[test]
fn assignments_persist_token_guard_rejects_unknown_names_and_proxy_survives() {
    if !qalculate_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    assert_eq!(h.expect_input_text(1, "a = 5"), "5");
    assert_eq!(h.expect_input_text(2, "b = a^2"), "25");
    assert_eq!(h.expect_input_text(3, "b + a"), "30");
    assert_eq!(h.expect_input_text(4, "myvar = 7"), "7");
    assert_eq!(h.expect_input_text(5, "myvar + 1"), "8");

    for (id, bad) in [(6, "foo(2)"), (7, "abc"), (8, "myvar + badname")] {
        h.submit(eval_req(id, EvalKind::Expression, bad, None));
        h.expect_started(id);
        let result = h.expect_completed(id).expect("token guard result");
        assert!(!result.ok, "{bad} should be rejected");
        let error = result.error.expect("token guard error details");
        assert_eq!(error.kind, "QalculateError", "{bad}: {}", error.message);
        assert!(
            error.message.contains("Qalculate!"),
            "{bad}: {}",
            error.message
        );
        assert!(
            error.message.contains("unknown identifier"),
            "{bad}: {}",
            error.message
        );
        assert!(
            !error.message.contains("Traceback"),
            "{bad}: {}",
            error.message
        );
    }

    // The proxy remains alive and keeps earlier assignments.
    assert_eq!(h.expect_input_text(9, "a + b"), "30");
    assert_eq!(h.expect_input_text(10, "1 + 1"), "2");
}

#[test]
fn reserved_free_identifiers_reject_before_worker_and_symbolic_bounds_work() {
    if !qalculate_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    assert_eq!(h.expect_input_text(1, "a = 5"), "5");
    assert_eq!(h.expect_input_text(2, "myvar = 7"), "7");
    assert_eq!(h.expect_input_text(3, "a + 1"), "6");
    assert_eq!(h.expect_input_text(4, "myvar + 1"), "8");
    assert_eq!(h.expect_input_text(5, "lo = 1"), "1");
    assert_eq!(h.expect_input_text(6, "hi = 5"), "5");
    assert_eq!(h.expect_input_text(7, "product(x, x, lo, hi)"), "120");
    assert_eq!(h.expect_input_text(8, "product(x, lo, hi, x)"), "120");

    let submitted = h.bridge.submitted_count();
    for (input, kind) in [
        ("s + 1", "unit"),
        ("m + 1", "unit"),
        ("km", "unit"),
        ("celsius", "unit"),
        ("fahrenheit", "unit"),
        ("gauss", "unit"),
        ("c", "constant"),
        ("G", "constant"),
        ("alpha", "constant"),
        ("eV", "constant"),
        ("sin + 1", "function"),
    ] {
        let diagnostics = QalculateLowering
            .lower(input)
            .expect_err("reserved free identifier must fail lowering");
        assert!(!diagnostics.is_empty(), "{input}");
        for diagnostic in diagnostics {
            assert!(
                diagnostic.message.contains("reserved as")
                    && diagnostic.message.contains(&format!("Qalculate! {kind}")),
                "{input}: {}",
                diagnostic.message
            );
            assert!(diagnostic.message.contains("Qalculate!"), "{input}");
            assert!(diagnostic.message.contains("SageMath"), "{input}");
            assert!(diagnostic.message.contains("Settings"), "{input}");
        }
    }
    for input in ["integrate(x, y, z, x)", "product(x, n, lo, x)"] {
        let diagnostics = QalculateLowering
            .lower(input)
            .expect_err("ambiguous bound-variable order must fail lowering");
        assert!(!diagnostics.is_empty(), "{input}");
        for diagnostic in diagnostics {
            assert!(
                diagnostic.message.contains("ambiguous")
                    && diagnostic.message.contains("bound variables"),
                "{input}: {}",
                diagnostic.message
            );
            assert!(diagnostic.message.contains("Qalculate!"), "{input}");
        }
    }
    assert_eq!(
        h.bridge.submitted_count(),
        submitted,
        "reserved free identifiers and ambiguous calls must be rejected before worker submission"
    );
    assert_eq!(h.expect_input_text(9, "a + myvar"), "12");
}

#[test]
fn units_conversions_temperature_gauss_and_dimension_rejection() {
    if !qalculate_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    assert_eq!(h.expect_input_text(1, "5 m to ft"), "(6250/381) ft");
    assert_eq!(h.expect_input_text(2, "100 km/h to m/s"), "(250/9) m/s");
    assert_eq!(h.expect_input_text(3, "0 degC to degF"), "32 degF");
    assert_eq!(h.expect_input_text(4, "25 degC"), "25 degC");
    assert_eq!(h.expect_input_text(5, "77 degF to degC"), "25 degC");
    assert_eq!(h.expect_input_text(6, "5 m to base"), "5 m");
    assert_eq!(h.expect_input_text(7, "5 G"), "5 gauss");
    assert_eq!(h.expect_input_text(8, "5 G to T"), "0.0005 T");
    assert_eq!(h.expect_input_text(9, "5 m/s to km/h"), "18 km/h");
    assert_eq!(h.expect_input_text(10, "5 m + 2 ft"), "5.6096 m");

    let submitted = h.bridge.submitted_count();
    for input in ["5 m to s", "5 m + 2 s"] {
        let diagnostics = QalculateLowering
            .lower(input)
            .expect_err("incompatible units must fail lowering");
        assert!(!diagnostics.is_empty());
        for diagnostic in diagnostics {
            assert!(
                diagnostic.message.contains("incompatible units"),
                "{input}: {}",
                diagnostic.message
            );
            assert!(diagnostic.message.contains("Qalculate!"), "{input}");
            assert!(diagnostic.message.contains("SageMath"), "{input}");
            assert!(diagnostic.message.contains("Settings"), "{input}");
        }
    }
    assert_eq!(
        h.bridge.submitted_count(),
        submitted,
        "incompatible units must be rejected before worker submission"
    );
    assert_eq!(h.expect_input_text(11, "1 + 1"), "2");
}

#[test]
fn physical_constants_lower_evaluate_and_unknown_constants_reject_before_worker() {
    if !qalculate_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    let expected = [
        ("#c", "299.792458 km/ms"),
        ("#speed_of_light_in_vacuum", "299.792458 km/ms"),
        ("#hbar", "0.1054571818 qg*m^2/s"),
        ("#k_B", "13.80649 pJ/TK"),
        ("#N_A", "602.214076 zmol^-1"),
        ("#G", "0.06674 mm^3/(kg*s^2)"),
        ("#g", "9.80665 m/s^2"),
        ("#e", "160.2176634 zC"),
        ("#eV", "1 eV"),
        ("#R", "8.314462618 J/(K*mol)"),
        ("#alpha", "0.0072973526"),
        ("#sigma", "56.70374419 ug/(s^3*K^4)"),
        ("#Rydberg", "10.97373157 um^-1"),
        ("#m_e", "910.93837 qg"),
        ("#u", "1 u"),
        ("#epsilon_0", "8.85418782 uA^2*s^4/(kg*m^3)"),
        ("#mu_0", "1.256637061 mg*m/(A^2*s^2)"),
    ];
    for (index, (input, want)) in expected.iter().enumerate() {
        let id = index as u64 + 1;
        let result = h.expect_input_ok(id, input);
        let text = result.text.as_deref().unwrap_or_default();
        assert!(!text.trim().is_empty(), "{input}: empty text");
        assert_eq!(text, *want, "{input}");
    }

    let submitted = h.bridge.submitted_count();
    for input in ["#Wien", "#unknown_constant"] {
        let diagnostics = QalculateLowering
            .lower(input)
            .expect_err("unsupported constant must fail lowering");
        assert!(!diagnostics.is_empty());
        for diagnostic in diagnostics {
            assert!(
                diagnostic.message.contains("physical constant"),
                "{input}: {}",
                diagnostic.message
            );
            assert!(diagnostic.message.contains("Qalculate!"), "{input}");
            assert!(diagnostic.message.contains("SageMath"), "{input}");
            assert!(diagnostic.message.contains("Settings"), "{input}");
        }
    }
    assert_eq!(
        h.bridge.submitted_count(),
        submitted,
        "unsupported constants must be rejected before worker submission"
    );
    assert_eq!(h.expect_input_text(20, "1 + 1"), "2");
}

#[test]
fn errors_are_structured_worker_survives_and_raw_plot_requests_are_unsupported() {
    if !qalculate_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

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
        assert!(error.message.contains(feature), "{}", error.message);
        assert!(error.message.contains("Qalculate!"), "{}", error.message);
        assert!(error.message.contains("SageMath"), "{}", error.message);
        assert!(error.message.contains("Settings"), "{}", error.message);
    }

    for (id, input) in [(3, "1/0"), (4, "0/0")] {
        let result = h.expect_input_result(id, input);
        assert!(!result.ok, "{input} must fail");
        let error = result.error.expect("division by zero error details");
        assert_eq!(error.kind, "QalculateError", "{input}");
        assert!(
            error.message.contains("division by zero"),
            "{input}: {}",
            error.message
        );
        assert!(
            error.message.contains("Qalculate!"),
            "{input}: {}",
            error.message
        );
        assert!(!error.message.contains("Traceback"), "{}", error.message);
    }

    for (id, bad) in [(5, "sin("), (6, "sin()")] {
        h.submit(eval_req(id, EvalKind::Expression, bad, None));
        h.expect_started(id);
        let result = h.expect_completed(id).expect("syntax error result");
        assert!(!result.ok, "{bad} must fail");
        let error = result.error.expect("syntax error details");
        assert_eq!(error.kind, "QalculateError", "{bad}");
        assert!(
            error.message.contains("Qalculate!"),
            "{bad}: {}",
            error.message
        );
        assert!(error.message.contains("syntax"), "{bad}: {}", error.message);
    }

    assert_eq!(h.expect_input_text(7, "1 + 1"), "2");
    assert_eq!(h.expect_input_text(8, "2 + 2"), "4");
}

#[test]
fn unsupported_lowering_diagnostics_reject_before_worker() {
    if !qalculate_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();
    let submitted = h.bridge.submitted_count();

    for (input, phrase) in [
        ("plot x^2 0 2", "plots"),
        ("sage: 1 + 1", "raw backend code"),
        ("[[1,2],[3,4]]", "matrices"),
        ("det([[1,2],[3,4]])", "matrices"),
        ("[1,2,3]", "vectors"),
        ("factor(x^2 - 1)", "factor"),
        ("approx(pi)", "approx"),
        ("lim x->0 sin(x)/x", "limit"),
        ("taylor(sin(x))", "taylor"),
        ("nint(sin(x), x=0..pi)", "nint"),
        ("find_root(x^2 - 4, x=0..3)", "find_root"),
        ("nsolve(cos(x) = x, x=0.7)", "nsolve"),
        ("normal(0, 1, x)", "probability distributions"),
        ("phi = const", "const"),
        ("foo(x)", "unknown function"),
    ] {
        let diagnostics = QalculateLowering
            .lower(input)
            .expect_err("unsupported input must finish with diagnostics");
        assert!(!diagnostics.is_empty(), "{input}");
        for diagnostic in diagnostics {
            assert!(
                diagnostic
                    .message
                    .starts_with("unsupported by Qalculate! backend:"),
                "{input}: {}",
                diagnostic.message
            );
            assert!(
                diagnostic.message.contains(phrase),
                "{input}: {}",
                diagnostic.message
            );
            assert!(diagnostic.message.contains("Qalculate!"), "{input}");
            assert!(diagnostic.message.contains("SageMath"), "{input}");
            assert!(diagnostic.message.contains("Settings"), "{input}");
        }
    }
    assert_eq!(
        h.bridge.submitted_count(),
        submitted,
        "unsupported lowering must never submit to the worker"
    );
    assert_eq!(h.expect_input_text(1, "1 + 1"), "2");
}

#[test]
fn cancellation_kills_restarts_replays_and_preserves_assignments() {
    if !qalculate_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();

    assert_eq!(h.expect_input_text(1, "a = 5"), "5");
    assert_eq!(h.expect_input_text(2, "b = a^2"), "25");

    // Long single-line evaluation killed mid-flight.
    h.submit(eval_req(
        3,
        EvalKind::Expression,
        "factorial(100000000)",
        None,
    ));
    h.expect_started(3);
    h.submit_input(4, "a + 1");
    h.submit_input(5, "a + 2");

    h.cancel(5);
    h.expect_cancelled(5);
    let between = h.drain_for(Duration::from_millis(150));
    assert!(
        between.is_empty(),
        "cancelling a queued request must not restart the worker: {between:#?}"
    );

    h.cancel(3);
    h.expect_cancelled(3);
    h.wait_for("Status(Restarting)", |event| {
        matches!(event, BackendEvent::Status(BackendStatus::Restarting))
    });
    h.wait_for("Status(Ready)", |event| {
        matches!(event, BackendEvent::Status(BackendStatus::Ready { .. }))
    });
    h.wait_for("Started id 4", |event| {
        matches!(event, BackendEvent::Started { id: 4 })
    });
    let queued = h
        .expect_completed(4)
        .expect("queued request completes after replay");
    assert!(queued.ok, "queued request failed: {:?}", queued.error);
    assert_eq!(queued.text.as_deref(), Some("6"));

    let recovered = h.expect_input_ok(6, "a + b");
    assert_eq!(recovered.text.as_deref(), Some("30"));
    assert!(
        !h.log
            .iter()
            .any(|event| matches!(event, BackendEvent::ReplayWarning { .. })),
        "expected clean replay: {:#?}",
        h.log
    );
    assert!(
        !h.log.iter().any(
            |event| matches!(event, BackendEvent::Completed { id, .. } if *id == 3 || *id == 5)
        ),
        "cancelled requests must not complete: {:#?}",
        h.log
    );
}

#[test]
fn timeout_returns_structured_error_and_worker_survives_with_state() {
    if !qalculate_available() {
        return;
    }
    let mut h = Harness::spawn(None);
    h.expect_ready_with_constants();
    assert_eq!(h.expect_input_text(1, "a = 5"), "5");

    let timed_out = h.expect_input_result(2, "factorial(100000000)");
    assert!(!timed_out.ok);
    let error = timed_out.error.expect("timeout error details");
    assert_eq!(error.kind, "Timeout", "{}", error.message);
    assert!(error.message.contains("timed out"), "{}", error.message);
    assert!(error.message.contains("Qalculate!"), "{}", error.message);

    assert_eq!(h.expect_input_text(3, "a + 1"), "6");
    assert_eq!(h.expect_input_text(4, "1 + 1"), "2");
}

#[test]
fn invalid_override_reports_actionable_startup_error() {
    let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "localcas-qalculate-invalid-override-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    let handle = BackendHandle::spawn_qalculate(
        Some("/nonexistent/localcas-qalc-override".to_string()),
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
                    assert!(message.contains("Qalculate!"), "{message}");
                    assert!(message.contains("Settings"), "{message}");
                    assert!(
                        message.contains("failed to find a Qalculate! interpreter")
                            || message.contains("override path"),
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

// Public `spawn_qalculate` validates the qalc override with `--version` and
// then starts the Python proxy, whose handshake uses the captured version
// without invoking qalc again. A fake qalc script alone therefore cannot fail
// after discovery; the forced post-discovery proxy startup failure path is
// covered in `src/cas/qalculate_tests.rs` via WorkerBackend and a failing
// proxy interpreter path.
#[test]
fn fake_qalc_invalid_version_override_reports_discovery_error() {
    use std::os::unix::fs::PermissionsExt;

    let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "localcas-qalculate-fake-startup-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("fake-qalc.sh");
    std::fs::write(&script, "#!/bin/sh\necho 'not a version'\nexit 0\n")
        .expect("write fake override");
    let mut permissions = std::fs::metadata(&script).unwrap().permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&script, permissions).unwrap();

    let handle = BackendHandle::spawn_qalculate(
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
                    assert!(message.contains("Qalculate!"), "{message}");
                    assert!(message.contains("Settings"), "{message}");
                    assert!(
                        message.contains("unexpected qalc --version output")
                            || message.contains("failed to find a Qalculate! interpreter"),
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
        "expected discovery Error status for invalid --version output; events: {log:#?}"
    );
    handle.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}
