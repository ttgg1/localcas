use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::*;
use crate::cas::worker::{Interpreter, WorkerBackend, WorkerSpec};
use crate::cas::{
    BackendCapabilities, BackendDescriptor, BackendEvent, BackendFeature, BackendHandle, BackendId,
    BackendRequest, BackendStatus,
};

static TEST_INTERPRETER: Mutex<Option<Interpreter>> = Mutex::new(None);
static INTERPRETER_TEST_LOCK: Mutex<()> = Mutex::new(());

fn test_custom_discovery(_override_exe: Option<&str>) -> Result<Interpreter, String> {
    TEST_INTERPRETER
        .lock()
        .map_err(|_| "test interpreter lock poisoned".to_string())?
        .clone()
        .ok_or_else(|| "test interpreter not configured".to_string())
}

fn forced_proxy_startup_failure_discovery(
    override_exe: Option<&str>,
) -> Result<Interpreter, String> {
    let mut interpreter = discover_qalculate_interpreter(override_exe)?;
    interpreter.program = "/nonexistent/localcas-qalculate-failing-python".to_string();
    Ok(interpreter)
}

fn test_spawn_worker(interp: &Interpreter) -> Result<std::process::Child, String> {
    spawn_worker(interp)
}

static TEST_WORKER_SPEC: WorkerSpec = WorkerSpec {
    id: BackendId::Qalculate,
    capabilities: BackendCapabilities::qalculate(),
    probe_code: PYTHON_PROBE,
    default_candidates: PYTHON_DEFAULT_CANDIDATES,
    missing_interpreter_error: qalculate_missing_interpreter_error,
    discovery_error: qalculate_discovery_error,
    spawn_worker: test_spawn_worker,
    custom_discovery: Some(test_custom_discovery),
    thread_prefix: "qalculate-test",
    raw_code_label: "raw Qalculate! code",
};

static FORCED_PROXY_STARTUP_FAILURE_SPEC: WorkerSpec = WorkerSpec {
    id: BackendId::Qalculate,
    capabilities: BackendCapabilities::qalculate(),
    probe_code: PYTHON_PROBE,
    default_candidates: PYTHON_DEFAULT_CANDIDATES,
    missing_interpreter_error: qalculate_missing_interpreter_error,
    discovery_error: qalculate_discovery_error,
    spawn_worker: test_spawn_worker,
    custom_discovery: Some(forced_proxy_startup_failure_discovery),
    thread_prefix: "qalculate-startup-failure-test",
    raw_code_label: "raw Qalculate! code",
};

#[test]
fn qalculate_version_parsing_discovery_and_error_messages() {
    assert_eq!(QALCULATE_WORKER_SPEC.id, BackendId::Qalculate);
    assert_eq!(
        QALCULATE_WORKER_SPEC.capabilities,
        BackendCapabilities::qalculate()
    );
    assert_eq!(QALCULATE_WORKER_SPEC.thread_prefix, "qalculate");
    assert_eq!(QALCULATE_WORKER_SPEC.raw_code_label, "raw Qalculate! code");
    assert_eq!(
        QALCULATE_WORKER_SPEC.descriptor(),
        BackendDescriptor::qalculate()
    );
    assert_eq!(
        parse_qalculate_version("5.13.1\n"),
        Some("Qalculate! 5.13.1".to_string())
    );
    assert_eq!(
        parse_qalculate_version("Qalculate! 5.13.1\n"),
        Some("Qalculate! 5.13.1".to_string())
    );
    assert_eq!(parse_qalculate_version("not a version"), None);
    assert_eq!(parse_qalculate_version(""), None);

    let missing = (QALCULATE_WORKER_SPEC.missing_interpreter_error)("python3: not found");
    assert_eq!(
        missing,
        "no Python 3 interpreter able to launch the Qalculate! proxy was found; install Python 3; tried: python3: not found"
    );
    let discovery = (QALCULATE_WORKER_SPEC.discovery_error)(&missing);
    assert_eq!(
        discovery,
        format!("failed to find a Qalculate! interpreter: {missing}")
    );

    let invalid = discover_qalculate_interpreter(Some("/nonexistent/localcas-qalc-override"));
    let err = invalid.expect_err("invalid override must fail");
    assert!(
        err.contains("failed to find a Qalculate! interpreter"),
        "{err}"
    );
    assert!(err.contains("/nonexistent/localcas-qalc-override"), "{err}");
    assert!(err.contains("install Qalculate!"), "{err}");
    assert!(err.contains("Settings"), "{err}");
    assert!(err.contains("Qalculate! executable"), "{err}");

    assert_eq!(
        QALCULATE_WORKER_SPEC
            .default_candidates
            .iter()
            .map(|candidate| candidate.program)
            .collect::<Vec<_>>(),
        vec!["python3", "python", "/usr/bin/python"]
    );
    assert_eq!(
        constants_message(),
        "Qalculate! uses its built-in constants catalog; runtime SciPy physical constants are unavailable; select SageMath in Settings for runtime SciPy constants."
    );
    assert_eq!(constants_unavailable_message(), constants_message());
    assert_eq!(BUILTIN_CONSTANTS_CATALOG, "Qalculate! built-in catalog");
}

#[test]
fn qalculate_descriptor_and_capabilities_cover_contract() {
    let descriptor = BackendDescriptor::qalculate();
    assert_eq!(descriptor.id, BackendId::Qalculate);
    assert_eq!(descriptor.display_name, "Qalculate!");
    assert_eq!(descriptor.capabilities, BackendCapabilities::qalculate());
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
            BackendCapabilities::qalculate().supports(feature),
            "{feature:?}"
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
            !BackendCapabilities::qalculate().supports(feature),
            "{feature:?}"
        );
        let message = BackendCapabilities::qalculate().unsupported_message(feature);
        assert!(message.contains("Qalculate!"), "{message}");
        assert!(message.contains("SageMath"), "{message}");
        assert!(message.contains("Settings"), "{message}");
    }
}

#[test]
fn qalculate_worker_script_declares_proxy_protocol_options_and_pdeathsig() {
    let script = WORKER_SCRIPT;
    assert!(!script.trim().is_empty());
    for needle in [
        "LOCALCAS_QALC_PATH",
        "LOCALCAS_QALC_VERSION",
        "--version",
        "--",
        "\"-f\"",
        "PDEATHSIG",
        "preexec_fn",
        "\"pong\"",
        "\"sage_version\"",
        "\"eval\"",
        "\"constants\"",
        "\"replay\"",
        "UnsupportedCapability",
        "StaticCatalog",
        "Qalculate! backend",
        "raw backend code",
        "\"plots\"",
        "autocalc false",
        "decimal comma off",
        "ignore locale",
        "unicode off",
        "color off",
        "vertical space off",
        "spacious off",
        "short multiplication off",
        "multiplication sign 0",
        "division sign 0",
        "unicode exponents off",
        "fractions exact",
        "autoconversion none",
        "save definitions no",
        "save mode no",
        "XDG_CONFIG_HOME",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
        "HOME",
        "shutil.rmtree",
        "Qalculate! uses its built-in constants catalog; runtime SciPy physical constants are unavailable; select SageMath in Settings for runtime SciPy constants.",
        "_normalize_text",
        "_normalize_latex",
        "_validate_tokens",
        "threading",
        "_SHUTDOWN",
    ] {
        assert!(
            script.contains(needle),
            "Qalculate! worker script missing {needle:?}"
        );
    }
    assert!(!script.contains("import requests"));
    assert!(!script.contains("urllib"));
    assert!(!script.contains("socket"));
    assert!(!script.contains("http://"));
    assert!(!script.contains("https://"));
    assert!(!script.contains("[\"-n\""));
    assert!(!script.contains("\"-n\","));
    assert!(!script.contains("\"-i\""));
}

#[test]
fn qalculate_worker_script_chunks_reassemble() {
    let chunks = crate::cas::worker::worker_script_chunks(WORKER_SCRIPT);
    assert!(!chunks.is_empty());
    assert_eq!(chunks.concat(), WORKER_SCRIPT);
    for chunk in &chunks {
        assert!(!chunk.is_empty());
        assert!(chunk.len() <= crate::cas::worker::WORKER_SCRIPT_CHUNK_BYTES);
    }
}

#[test]
fn qalculate_worker_script_python_helpers_self_test_without_launching_qalc() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let harness = r#"
import sys
source = sys.stdin.read()
ns = {"__name__": "qalculate_worker_test"}
exec(compile(source, "qalculate_worker.py", "exec"), ns)

normalize_text = ns["_normalize_text"]
normalize_latex = ns["_normalize_latex"]
validate_tokens = ns["_validate_tokens"]
constants_response = ns["_constants_response"]

assert normalize_text("32 oF") == "32 degF"
assert normalize_text("25 oC") == "25 degC"
assert normalize_text("(6250/381) ft") == "(6250/381) ft"
assert normalize_text("1.267650600E30") == "1.267650600 \u00d7 10^30"
assert normalize_text("-6.02214076e23 J") == "-6.02214076 \u00d7 10^23 J"
assert normalize_text("1.0E-5") == "1.0 \u00d7 10^-5"
assert normalize_latex("$\\displaystyle \\frac{1}{3}$") == "\\frac{1}{3}"
assert normalize_latex("$4$") == "4"
assert normalize_latex("$\\displaystyle \\qty{32}{oF}$") == "32\\ \\mathrm{degF}"
assert normalize_latex("$\\displaystyle \\qty[parse-numbers=false]{\\frac{616}{127}}{in}$") == "\\frac{616}{127}\\ \\mathrm{in}"
assert normalize_latex("$\\num{1.267650600e30}$") == "1.267650600 \\times 10^{30}"
assert normalize_latex("$\\qty{5}{m\\per s}$") == "5\\ \\mathrm{m/s}"
assert normalize_latex("$\\qty{5}{m\\squared}$") == "5\\ \\mathrm{m^2}"

validate_tokens("sin(pi/2)+5 m to ft", set())
validate_tokens("x^2+2*x+1", set())
validate_tokens("solve(x^2 = 4, x)", set())
validate_tokens("myvar+1", {"myvar"})
validate_tokens("celsius to fahrenheit", set())
validate_tokens("gauss", set())
for bad in ("foo(2)", "abc", "myvar+1"):
    try:
        validate_tokens(bad, set())
    except Exception as exc:
        assert "Qalculate!" in str(exc), str(exc)
        assert "unknown identifier" in str(exc), str(exc)
    else:
        raise AssertionError("expected token guard rejection for %r" % bad)

response = constants_response(7)
assert response["type"] == "constants"
assert response["ok"] is True
assert response["available"] is False
assert response["entries"] == []
assert response["error"]["kind"] == "StaticCatalog"
assert "Qalculate!" in response["error"]["message"]

options = ns["_QALC_OPTIONS"]
for option in [
    "autocalc false", "decimal comma off", "ignore locale", "unicode off",
    "color off", "vertical space off", "spacious off",
    "short multiplication off", "multiplication sign 0",
    "division sign 0", "unicode exponents off", "fractions exact",
    "autoconversion none", "save definitions no", "save mode no",
]:
    assert option in options, option
assert not any(option.startswith("-n") for option in options)

canonical = ns["_CANONICAL_UNITS"]
for unit in canonical:
    assert unit in ns["ALLOWED_UNIT_TOKENS"], unit
for special in ("celsius", "fahrenheit", "gauss"):
    assert special in ns["ALLOWED_UNIT_TOKENS"], special
for prefix in ns["_UNIT_PREFIX_SYMBOLS"]:
    for unit in ns["_PREFIXABLE_UNITS"]:
        assert (prefix + unit) in ns["ALLOWED_UNIT_TOKENS"], prefix + unit
for name in ("pi", "e", "i", "golden", "catalan", "infinity", "Planck", "hbar", "g_0", "e_charge", "gas_constant", "avogadro", "k_B", "alpha", "sigma", "Rydberg", "m_e", "m_p", "m_n", "u", "epsilon_0", "mu_0"):
    assert name in ns["ALLOWED_CONSTANTS"], name
assert "c" in ns["ALLOWED_CONSTANTS"]
assert "G" in ns["ALLOWED_CONSTANTS"]
assert "eV" in ns["ALLOWED_CONSTANTS"]
for function in ("sin", "cos", "tan", "ln", "exp", "sqrt", "abs", "diff", "integrate", "sum", "product", "solve", "comb", "perm", "factorial", "conj", "re", "im", "arg"):
    assert function in ns["ALLOWED_FUNCTIONS"], function
assert "factor" not in ns["ALLOWED_FUNCTIONS"]
assert "approx" not in ns["ALLOWED_FUNCTIONS"]
assert "limit" not in ns["ALLOWED_FUNCTIONS"]
"#;
    let mut child = match Command::new("python3")
        .args(["-c", harness])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return,
        Err(err) => panic!("failed to launch python3 self-test: {err}"),
    };
    child
        .stdin
        .take()
        .expect("python3 stdin")
        .write_all(WORKER_SCRIPT.as_bytes())
        .expect("write worker script");
    let output = child.wait_with_output().expect("python3 self-test");
    assert!(
        output.status.success(),
        "python3 qalculate helper self-test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn function_names_in(code: &str) -> BTreeSet<String> {
    let chars: Vec<char> = code.chars().collect();
    let mut names = BTreeSet::new();
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = index;
            while index < chars.len()
                && (chars[index].is_ascii_alphanumeric() || chars[index] == '_')
            {
                index += 1;
            }
            if index < chars.len() && chars[index] == '(' {
                names.insert(chars[start..index].iter().collect());
            }
        } else {
            index += 1;
        }
    }
    names
}

fn json_string_set(value: &serde_json::Value, field: &str, context: &str) -> BTreeSet<String> {
    value
        .get(field)
        .and_then(|item| item.as_array())
        .unwrap_or_else(|| panic!("{context}: missing JSON set field {field:?}"))
        .iter()
        .map(|item| {
            item.as_str()
                .unwrap_or_else(|| panic!("{context}: {field} contains non-string"))
                .to_string()
        })
        .collect()
}

#[test]
fn qalculate_worker_allowlists_match_rust_tables() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    use crate::mathlang::parser::parse;
    use crate::mathlang::qalculate::{calculation_to_qalculate, QALCULATE_CONSTANTS};
    use crate::mathlang::units::{CANONICAL_UNITS, PREFIXABLE_UNITS, UNIT_PREFIXES};

    let harness = r#"
import json
import sys
source = sys.stdin.read()
ns = {"__name__": "qalculate_worker_test"}
exec(compile(source, "qalculate_worker.py", "exec"), ns)
print(json.dumps({
    "canonical_units": sorted(ns["_CANONICAL_UNITS"]),
    "prefixable_units": sorted(ns["_PREFIXABLE_UNITS"]),
    "prefix_symbols": sorted(ns["_UNIT_PREFIX_SYMBOLS"]),
    "special_unit_tokens": sorted(ns["_SPECIAL_UNIT_TOKENS"]),
    "allowed_unit_tokens": sorted(ns["ALLOWED_UNIT_TOKENS"]),
    "allowed_constants": sorted(ns["ALLOWED_CONSTANTS"]),
    "allowed_functions": sorted(ns["ALLOWED_FUNCTIONS"]),
}))
"#;
    let mut child = match Command::new("python3")
        .args(["-c", harness])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return,
        Err(err) => panic!("failed to launch python3 allowlist probe: {err}"),
    };
    child
        .stdin
        .take()
        .expect("python3 stdin")
        .write_all(WORKER_SCRIPT.as_bytes())
        .expect("write worker script");
    let output = child.wait_with_output().expect("python3 allowlist probe");
    assert!(
        output.status.success(),
        "python3 allowlist probe failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let payload: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse Python allowlist JSON");

    let canonical: BTreeSet<String> = CANONICAL_UNITS
        .iter()
        .map(|unit| (*unit).to_string())
        .collect();
    let python_canonical = json_string_set(&payload, "canonical_units", "python");
    assert_eq!(
        python_canonical, canonical,
        "Qalculate worker _CANONICAL_UNITS drifted from mathlang::units::CANONICAL_UNITS"
    );

    let prefixable: BTreeSet<String> = PREFIXABLE_UNITS
        .iter()
        .map(|unit| (*unit).to_string())
        .collect();
    let python_prefixable = json_string_set(&payload, "prefixable_units", "python");
    assert_eq!(
        python_prefixable, prefixable,
        "Qalculate worker _PREFIXABLE_UNITS drifted from mathlang::units::PREFIXABLE_UNITS"
    );

    let prefix_symbols: BTreeSet<String> = UNIT_PREFIXES
        .iter()
        .map(|(_, symbol)| (*symbol).to_string())
        .collect();
    let python_prefix_symbols = json_string_set(&payload, "prefix_symbols", "python");
    assert_eq!(
        python_prefix_symbols, prefix_symbols,
        "Qalculate worker _UNIT_PREFIX_SYMBOLS drifted from mathlang::units::UNIT_PREFIXES"
    );

    let special: BTreeSet<String> = ["celsius", "fahrenheit", "gauss"]
        .into_iter()
        .map(str::to_string)
        .collect();
    assert_eq!(
        json_string_set(&payload, "special_unit_tokens", "python"),
        special,
        "Qalculate worker special unit tokens drifted"
    );

    let mut expected_allowed_units = canonical.clone();
    expected_allowed_units.extend(special.iter().cloned());
    for prefix in &prefix_symbols {
        for unit in &prefixable {
            expected_allowed_units.insert(format!("{prefix}{unit}"));
        }
    }
    let python_allowed_units = json_string_set(&payload, "allowed_unit_tokens", "python");
    assert_eq!(
        python_allowed_units, expected_allowed_units,
        "Qalculate worker ALLOWED_UNIT_TOKENS does not cover the Rust canonical/prefix/special catalog"
    );

    let mut expected_constants: BTreeSet<String> = QALCULATE_CONSTANTS
        .iter()
        .map(|constant| constant.qalc_name.to_string())
        .collect();
    expected_constants.insert("infinity".to_string());
    let python_constants = json_string_set(&payload, "allowed_constants", "python");
    assert_eq!(
        python_constants, expected_constants,
        "Qalculate worker ALLOWED_CONSTANTS drifted from QALCULATE_CONSTANTS"
    );

    let lowering_samples = [
        "sin(x)",
        "cos(x)",
        "tan(x)",
        "cot(x)",
        "sec(x)",
        "csc(x)",
        "arcsin(x)",
        "arccos(x)",
        "arctan(x)",
        "sinh(x)",
        "cosh(x)",
        "tanh(x)",
        "asinh(x)",
        "acosh(x)",
        "atanh(x)",
        "ln(x)",
        "exp(x)",
        "sqrt(x)",
        "abs(x)",
        "round(x)",
        "floor(x)",
        "ceil(x)",
        "sgn(x)",
        "gcd(12, 18)",
        "lcm(4, 6)",
        "mod(10, 3)",
        "gamma(x)",
        "erf(x)",
        "conjugate(x)",
        "real_part(x)",
        "imag_part(x)",
        "arg(x)",
        "binom(5, 2)",
        "perm(5, 2)",
        "factorial(5)",
        "solve(x^2 = 4, x)",
        "diff(x^3, x)",
        "integrate(sin(x), x)",
        "sum 1/n^2, n=1..inf",
        "prod 1/n, n=1..5",
    ];
    let mut lowered_functions = BTreeSet::new();
    for input in lowering_samples {
        let calculation = parse(input).unwrap_or_else(|diags| panic!("{input}: {diags:?}"));
        let (_, code, _) = calculation_to_qalculate(&calculation)
            .unwrap_or_else(|diagnostic| panic!("{input}: {diagnostic:?}"));
        lowered_functions.extend(function_names_in(&code));
    }
    let python_functions = json_string_set(&payload, "allowed_functions", "python");
    assert_eq!(
        python_functions, lowered_functions,
        "Qalculate worker ALLOWED_FUNCTIONS drifted from Qalculate! lowering function targets"
    );
}

fn find_qalculate_work_dirs(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("localcas-qalculate-"))
            {
                dirs.push(path);
            }
        }
    }
    dirs.sort();
    dirs
}

fn wait_until(description: &str, timeout: Duration, mut predicate: impl FnMut() -> bool) {
    let deadline = Instant::now() + timeout;
    loop {
        if predicate() {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for {description}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn wait_for_event(
    handle: &BackendHandle,
    description: &str,
    timeout: Duration,
    mut matches: impl FnMut(&BackendEvent) -> bool,
) -> BackendEvent {
    let deadline = Instant::now() + timeout;
    let mut seen = Vec::new();
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            panic!("timed out waiting for {description}; events: {seen:#?}");
        }
        match handle.events().recv_timeout(remaining) {
            Ok(event) => {
                if matches(&event) {
                    return event;
                }
                seen.push(event);
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                panic!("timed out waiting for {description}; events: {seen:#?}");
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                panic!(
                    "worker event channel disconnected waiting for {description}; events: {seen:#?}"
                );
            }
        }
    }
}

fn python3_available() -> bool {
    use std::process::Command;

    Command::new("python3")
        .args(["-c", "pass"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

#[test]
fn qalculate_worker_cancellation_mid_evaluation_cleans_temp_tree() {
    use std::os::unix::fs::PermissionsExt;

    if !python3_available() {
        return;
    }
    let _serial = INTERPRETER_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    let unique = format!(
        "localcas-qalculate-cancel-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let root = std::env::temp_dir().join(unique);
    let tmp_root = root.join("tmp");
    std::fs::create_dir_all(&tmp_root).expect("create test tmp dir");
    let fake_qalc = root.join("fake-qalc.sh");
    let marker = root.join("eval-started");
    let script = format!(
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then\n  printf 'Qalculate! 5.13.1\\n'\n  exit 0\nfi\n: > '{marker}'\nexec sleep 30\n",
        marker = marker.display()
    );
    std::fs::write(&fake_qalc, script).expect("write fake qalc");
    let mut permissions = std::fs::metadata(&fake_qalc)
        .expect("fake qalc metadata")
        .permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&fake_qalc, permissions).expect("chmod fake qalc");

    let interpreter = Interpreter {
        program: "python3".to_string(),
        prefix_args: Vec::new(),
        env: vec![
            (
                QALCULATE_PATH_ENV.to_string(),
                fake_qalc.display().to_string(),
            ),
            (QALCULATE_VERSION_ENV.to_string(), "5.13.1".to_string()),
            ("TMPDIR".to_string(), tmp_root.display().to_string()),
        ],
    };
    *TEST_INTERPRETER.lock().expect("test interpreter lock") = Some(interpreter);

    let handle = BackendHandle::new(Box::new(WorkerBackend::spawn(
        &TEST_WORKER_SPEC,
        None,
        root.join("plot"),
        Arc::new(|| {}),
    )));

    wait_until("Qalculate worker ready", Duration::from_secs(10), || loop {
        match handle.events().try_recv() {
            Ok(BackendEvent::Status(BackendStatus::Ready { version })) => {
                assert_eq!(version, "Qalculate! 5.13.1");
                return true;
            }
            Ok(BackendEvent::Status(BackendStatus::Error(message))) => {
                panic!("worker failed before ready: {message}")
            }
            Ok(_) => continue,
            Err(std::sync::mpsc::TryRecvError::Empty) => return false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                panic!("worker event channel disconnected")
            }
        }
    });

    let worker_dirs = find_qalculate_work_dirs(&tmp_root);
    assert_eq!(
        worker_dirs.len(),
        1,
        "expected one Qalculate worker temp dir under {}, found {worker_dirs:?}",
        tmp_root.display()
    );
    let worker_dir = worker_dirs[0].clone();

    handle.submit(BackendRequest {
        id: 1,
        kind: crate::cas::protocol::EvalKind::Expression,
        code: "1+1".to_string(),
        name: None,
        plot_path: None,
        plot_style: None,
        plot_params: None,
    });
    wait_until("eval started event", Duration::from_secs(5), || loop {
        match handle.events().try_recv() {
            Ok(BackendEvent::Started { id: 1 }) => return true,
            Ok(_) => continue,
            Err(std::sync::mpsc::TryRecvError::Empty) => return false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                panic!("worker event channel disconnected")
            }
        }
    });
    wait_until(
        "fake qalc to start evaluating",
        Duration::from_secs(5),
        || marker.exists(),
    );

    handle.cancel(1);
    wait_until(
        "cancelled worker temp dir removal",
        Duration::from_secs(3),
        || !worker_dir.exists(),
    );

    handle.shutdown();
    wait_until(
        "all worker temp dirs removal",
        Duration::from_secs(3),
        || find_qalculate_work_dirs(&tmp_root).is_empty(),
    );

    *TEST_INTERPRETER.lock().expect("test interpreter lock") = None;
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn forced_post_discovery_proxy_startup_failure_reports_actionable_error() {
    use std::os::unix::fs::PermissionsExt;

    if !python3_available() {
        return;
    }

    let unique = format!(
        "localcas-qalculate-forced-startup-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let root = std::env::temp_dir().join(unique);
    std::fs::create_dir_all(&root).expect("create test root");
    let fake_qalc = root.join("fake-qalc-valid-version.sh");
    std::fs::write(
        &fake_qalc,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then\n  printf 'Qalculate! 5.13.1\\n'\n  exit 0\nfi\nexit 1\n",
    )
    .expect("write fake qalc");
    let mut permissions = std::fs::metadata(&fake_qalc)
        .expect("fake qalc metadata")
        .permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&fake_qalc, permissions).expect("chmod fake qalc");

    let override_path = fake_qalc.to_string_lossy().into_owned();
    let discovered = discover_qalculate_interpreter(Some(&override_path))
        .expect("valid qalc --version override must discover an interpreter");
    assert_eq!(
        discovered
            .env
            .iter()
            .find(|(key, _)| key == QALCULATE_VERSION_ENV)
            .map(|(_, value)| value.as_str()),
        Some("Qalculate! 5.13.1")
    );

    let handle = BackendHandle::new(Box::new(WorkerBackend::spawn(
        &FORCED_PROXY_STARTUP_FAILURE_SPEC,
        Some(override_path),
        root.join("plot"),
        Arc::new(|| {}),
    )));
    let event = wait_for_event(&handle, "Status(Error)", Duration::from_secs(10), |event| {
        matches!(event, BackendEvent::Status(BackendStatus::Error(_)))
    });
    match event {
        BackendEvent::Status(BackendStatus::Error(message)) => {
            assert!(message.contains("Qalculate!"), "{message}");
            assert!(message.contains("Settings"), "{message}");
            assert!(
                message.contains("failed to start Qalculate! proxy worker"),
                "{message}"
            );
            assert!(
                message.contains("/nonexistent/localcas-qalculate-failing-python"),
                "{message}"
            );
        }
        other => panic!("expected Status(Error), got {other:?}"),
    }
    while let Ok(event) = handle.events().try_recv() {
        assert!(
            !matches!(event, BackendEvent::Status(BackendStatus::Ready { .. })),
            "post-discovery startup failure must not report Ready: {event:?}"
        );
    }

    handle.shutdown();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn worker_replay_failure_emits_replay_warning_and_recovers() {
    use std::os::unix::fs::PermissionsExt;

    if !python3_available() {
        return;
    }
    let _serial = INTERPRETER_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    let unique = format!(
        "localcas-qalculate-replay-warning-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let root = std::env::temp_dir().join(unique);
    let tmp_root = root.join("tmp");
    std::fs::create_dir_all(&tmp_root).expect("create test tmp dir");
    let fake_qalc = root.join("fake-qalc-replay.sh");
    let marker = root.join("assignment-ran");
    let script = format!(
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then\n  printf 'Qalculate! 5.13.1\\n'\n  exit 0\nfi\nfor arg in \"$@\"; do\n  if [ \"$arg\" = \"-latex\" ]; then\n    printf '1\\n'\n    exit 0\n  fi\n  case \"$arg\" in\n    *factorial*) exec sleep 30 ;;\n  esac\ndone\nif [ -f '{marker}' ]; then\n  rm -f '{marker}'\n  printf 'replay refused\\n'\n  exit 1\nfi\n: > '{marker}'\nprintf '1\\n'\nexit 0\n",
        marker = marker.display()
    );
    std::fs::write(&fake_qalc, script).expect("write fake qalc");
    let mut permissions = std::fs::metadata(&fake_qalc)
        .expect("fake qalc metadata")
        .permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&fake_qalc, permissions).expect("chmod fake qalc");

    let interpreter = Interpreter {
        program: "python3".to_string(),
        prefix_args: Vec::new(),
        env: vec![
            (
                QALCULATE_PATH_ENV.to_string(),
                fake_qalc.display().to_string(),
            ),
            (QALCULATE_VERSION_ENV.to_string(), "5.13.1".to_string()),
            ("TMPDIR".to_string(), tmp_root.display().to_string()),
        ],
    };
    *TEST_INTERPRETER.lock().expect("test interpreter lock") = Some(interpreter);

    let handle = BackendHandle::new(Box::new(WorkerBackend::spawn(
        &TEST_WORKER_SPEC,
        None,
        root.join("plot"),
        Arc::new(|| {}),
    )));
    wait_for_event(&handle, "Status(Ready)", Duration::from_secs(10), |event| {
        matches!(event, BackendEvent::Status(BackendStatus::Ready { .. }))
    });

    handle.submit(BackendRequest {
        id: 1,
        kind: crate::cas::protocol::EvalKind::Assignment,
        code: "1".to_string(),
        name: Some("bad".to_string()),
        plot_path: None,
        plot_style: None,
        plot_params: None,
    });
    wait_for_event(&handle, "Started id 1", Duration::from_secs(5), |event| {
        matches!(event, BackendEvent::Started { id: 1 })
    });
    let completed = wait_for_event(&handle, "Completed id 1", Duration::from_secs(5), |event| {
        matches!(event, BackendEvent::Completed { id: 1, .. })
    });
    match completed {
        BackendEvent::Completed { outcome, .. } => {
            let result = outcome.expect("assignment result");
            assert!(result.ok, "assignment failed: {:?}", result.error);
            assert_eq!(result.text.as_deref(), Some("1"));
        }
        other => panic!("expected Completed id 1, got {other:?}"),
    }

    handle.submit(BackendRequest {
        id: 2,
        kind: crate::cas::protocol::EvalKind::Expression,
        code: "factorial(100000000)".to_string(),
        name: None,
        plot_path: None,
        plot_style: None,
        plot_params: None,
    });
    wait_for_event(&handle, "Started id 2", Duration::from_secs(5), |event| {
        matches!(event, BackendEvent::Started { id: 2 })
    });
    handle.cancel(2);

    let warning = wait_for_event(&handle, "ReplayWarning", Duration::from_secs(10), |event| {
        matches!(event, BackendEvent::ReplayWarning { .. })
    });
    match warning {
        BackendEvent::ReplayWarning { message } => {
            assert!(
                message.contains("Could not restore session state"),
                "{message}"
            );
            assert!(message.contains("assignment `bad = 1`"), "{message}");
            assert!(message.contains("dropped"), "{message}");
        }
        other => panic!("expected ReplayWarning, got {other:?}"),
    }
    wait_for_event(
        &handle,
        "Status(Ready) after replay failure",
        Duration::from_secs(10),
        |event| matches!(event, BackendEvent::Status(BackendStatus::Ready { .. })),
    );

    handle.submit(BackendRequest {
        id: 3,
        kind: crate::cas::protocol::EvalKind::Expression,
        code: "1+1".to_string(),
        name: None,
        plot_path: None,
        plot_style: None,
        plot_params: None,
    });
    wait_for_event(&handle, "Started id 3", Duration::from_secs(5), |event| {
        matches!(event, BackendEvent::Started { id: 3 })
    });
    let completed = wait_for_event(&handle, "Completed id 3", Duration::from_secs(5), |event| {
        matches!(event, BackendEvent::Completed { id: 3, .. })
    });
    match completed {
        BackendEvent::Completed { outcome, .. } => {
            let result = outcome.expect("post-replay result");
            assert!(result.ok, "post-replay eval failed: {:?}", result.error);
            assert_eq!(result.text.as_deref(), Some("1"));
        }
        other => panic!("expected Completed id 3, got {other:?}"),
    }

    handle.shutdown();
    *TEST_INTERPRETER.lock().expect("test interpreter lock") = None;
    let _ = std::fs::remove_dir_all(&root);
}
