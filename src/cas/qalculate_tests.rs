use super::*;
use crate::cas::{BackendCapabilities, BackendDescriptor, BackendFeature, BackendId};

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

    let missing = (QALCULATE_WORKER_SPEC.missing_interpreter_error)("qalc: not found");
    assert!(missing.contains("Qalculate!"), "{missing}");
    assert!(missing.contains("install Qalculate!"), "{missing}");
    assert!(missing.contains("Settings"), "{missing}");
    assert!(missing.contains("qalc: not found"), "{missing}");
    let discovery = (QALCULATE_WORKER_SPEC.discovery_error)(&missing);
    assert!(
        discovery.contains("failed to find a Qalculate! interpreter"),
        "{discovery}"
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
for function in ("sin", "cos", "tan", "ln", "log", "exp", "sqrt", "abs", "diff", "integrate", "sum", "product", "solve", "comb", "perm", "factorial", "conj", "re", "im", "arg"):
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
