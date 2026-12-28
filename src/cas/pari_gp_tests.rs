use super::*;
use crate::cas::worker::{Interpreter, WorkerSpec};
use crate::cas::{BackendCapabilities, BackendDescriptor, BackendFeature, BackendId};

fn python3_available() -> bool {
    use std::process::{Command, Stdio};

    Command::new("python3")
        .args(["-c", "pass"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

#[test]
fn pari_gp_version_parsing_discovery_and_error_messages() {
    assert_eq!(PARI_GP_WORKER_SPEC.id, BackendId::PariGp);
    assert_eq!(
        PARI_GP_WORKER_SPEC.capabilities,
        BackendCapabilities::pari_gp()
    );
    assert_eq!(PARI_GP_WORKER_SPEC.thread_prefix, "pari_gp");
    assert_eq!(PARI_GP_WORKER_SPEC.raw_code_label, "raw PARI/GP code");
    assert_eq!(
        PARI_GP_WORKER_SPEC.descriptor(),
        BackendDescriptor::pari_gp()
    );
    assert_eq!(
        PARI_GP_WORKER_SPEC
            .default_candidates
            .iter()
            .map(|candidate| candidate.program)
            .collect::<Vec<_>>(),
        vec!["python3", "python", "/usr/bin/python"]
    );
    assert_eq!(
        PARI_GP_WORKER_SPEC.probe_code,
        "import subprocess, sys; sys.exit(0 if sys.version_info[0] >= 3 else 1)"
    );

    assert_eq!(
        parse_pari_gp_version(
            "GP/PARI CALCULATOR Version 2.19.1 (released)\n\
             amd64 running linux (x86-64/GMP-6.3.0 kernel) 64-bit version\n"
        ),
        Some("PARI/GP 2.19.1".to_string())
    );
    assert_eq!(
        parse_pari_gp_version("GP/PARI CALCULATOR Version 2.15.4 (released)\n",),
        Some("PARI/GP 2.15.4".to_string())
    );
    assert_eq!(
        parse_pari_gp_version("banner\nGP/PARI CALCULATOR Version 2.19.1 (released)\n"),
        Some("PARI/GP 2.19.1".to_string())
    );
    assert_eq!(
        parse_pari_gp_version("GP/PARI CALCULATOR Version unknown"),
        None
    );
    assert_eq!(parse_pari_gp_version("not a version"), None);
    assert_eq!(parse_pari_gp_version(""), None);

    let missing = (PARI_GP_WORKER_SPEC.missing_interpreter_error)("gp: not found");
    assert!(
        missing.contains("failed to find a PARI/GP interpreter"),
        "{missing}"
    );
    assert!(missing.contains("PARI/GP"), "{missing}");
    assert!(missing.contains("install PARI/GP"), "{missing}");
    assert!(missing.contains("Settings"), "{missing}");
    assert!(missing.contains("PARI/GP executable"), "{missing}");
    assert!(missing.contains("gp: not found"), "{missing}");

    let discovery = (PARI_GP_WORKER_SPEC.discovery_error)(&missing);
    assert!(
        discovery.contains("failed to find a PARI/GP interpreter"),
        "{discovery}"
    );
    assert_eq!(discovery, missing);
    let wrapped = (PARI_GP_WORKER_SPEC.discovery_error)("other detail");
    assert!(
        wrapped.contains("failed to find a PARI/GP interpreter"),
        "{wrapped}"
    );
    assert!(wrapped.contains("other detail"), "{wrapped}");

    let invalid = discover_pari_gp_interpreter(Some("/nonexistent/localcas-gp-override"));
    let err = invalid.expect_err("invalid override must fail");
    assert!(
        err.contains("failed to find a PARI/GP interpreter"),
        "{err}"
    );
    assert!(err.contains("/nonexistent/localcas-gp-override"), "{err}");
    assert!(err.contains("install PARI/GP"), "{err}");
    assert!(err.contains("Settings"), "{err}");
    assert!(err.contains("PARI/GP executable"), "{err}");

    assert_eq!(
        constants_unavailable_message(),
        "Physical constants are unavailable in the PARI/GP backend; select SageMath in Settings for physical constants."
    );

    let _: &WorkerSpec = &PARI_GP_WORKER_SPEC;
    let _ = Interpreter {
        program: String::new(),
        prefix_args: Vec::new(),
        env: Vec::new(),
    };
}

#[test]
fn pari_gp_discovery_reads_stderr_version_and_sets_proxy_env() {
    use std::os::unix::fs::PermissionsExt;

    if !python3_available() {
        return;
    }
    let unique = format!(
        "localcas-pari-gp-discovery-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let root = std::env::temp_dir().join(unique);
    std::fs::create_dir_all(&root).expect("create test root");
    let fake_gp = root.join("fake-gp.sh");
    std::fs::write(
        &fake_gp,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then\n  printf 'GP/PARI CALCULATOR Version 2.19.1 (released)\\n' >&2\n  exit 0\nfi\nexit 1\n",
    )
    .expect("write fake gp");
    let mut permissions = std::fs::metadata(&fake_gp)
        .expect("fake gp metadata")
        .permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&fake_gp, permissions).expect("chmod fake gp");

    let override_path = fake_gp.to_string_lossy().into_owned();
    let discovered = discover_pari_gp_interpreter(Some(&override_path))
        .expect("fake gp --version override must discover an interpreter");
    assert!(
        ["python3", "python", "/usr/bin/python"].contains(&discovered.program.as_str()),
        "unexpected python proxy: {}",
        discovered.program
    );
    assert_eq!(
        discovered
            .env
            .iter()
            .find(|(key, _)| key == PARI_GP_PATH_ENV)
            .map(|(_, value)| value.as_str()),
        Some(override_path.as_str())
    );
    assert_eq!(
        discovered
            .env
            .iter()
            .find(|(key, _)| key == PARI_GP_VERSION_ENV)
            .map(|(_, value)| value.as_str()),
        Some("PARI/GP 2.19.1")
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn pari_gp_descriptor_and_capabilities_cover_contract() {
    let descriptor = BackendDescriptor::pari_gp();
    assert_eq!(descriptor.id, BackendId::PariGp);
    assert_eq!(descriptor.display_name, "PARI/GP");
    assert_eq!(descriptor.capabilities, BackendCapabilities::pari_gp());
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
            BackendCapabilities::pari_gp().supports(feature),
            "{feature:?}"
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
            !BackendCapabilities::pari_gp().supports(feature),
            "{feature:?}"
        );
        let message = BackendCapabilities::pari_gp().unsupported_message(feature);
        assert!(message.contains("PARI/GP"), "{message}");
        assert!(message.contains("SageMath"), "{message}");
        assert!(message.contains("Settings"), "{message}");
    }
}

#[test]
fn pari_gp_worker_script_declares_proxy_protocol_helpers_and_pdeathsig() {
    let script = WORKER_SCRIPT;
    assert!(!script.trim().is_empty());
    for needle in [
        "LOCALCAS_GP_PATH",
        "LOCALCAS_GP_VERSION",
        "LOCALCAS_GP_TIMEOUT_MS",
        "_DEFAULT_TIMEOUT_MS = 5000",
        "PR_SET_PDEATHSIG",
        "ctypes",
        "preexec_fn",
        "stderr=subprocess.PIPE",
        "\"-f\"",
        "\"-q\"",
        "iferr",
        "errname",
        "@@LC|",
        "\"BEGIN\"",
        "\"OK\"",
        "\"ERR\"",
        "\"END\"",
        "\"@@LC|READY|\"",
        "\"@@LC|REPLAY|\"",
        "\"pong\"",
        "\"sage_version\"",
        "\"eval\"",
        "\"constants\"",
        "\"replay\"",
        "UnsupportedCapability",
        "PARI/GP backend",
        "raw backend code",
        "\"plots\"",
        "Physical constants are unavailable in the PARI/GP backend; select SageMath in Settings for physical constants.",
        "PARI/GP syntax error",
        "PARI/GP evaluation timed out after",
        "gp was restarted and session assignments were replayed.",
        "PARI/GP error (%s): %s",
        "errname(E)",
        "Str(E)",
        "HOME",
        "LC_ALL",
        "shutil.rmtree",
        "preexec_fn",
        "_normalize_text",
        "_normalize_factor_matrix",
        "_validate_code",
        "_validate_tokens",
        "_validate_assignment_name",
    ] {
        assert!(
            script.contains(needle),
            "PARI/GP worker script missing {needle:?}"
        );
    }
    assert!(!script.contains("import requests"));
    assert!(!script.contains("urllib"));
    assert!(!script.contains("socket"));
    assert!(!script.contains("http://"));
    assert!(!script.contains("https://"));
}

#[test]
fn pari_gp_worker_script_chunks_reassemble() {
    let chunks = crate::cas::worker::worker_script_chunks(WORKER_SCRIPT);
    assert!(!chunks.is_empty());
    assert_eq!(chunks.concat(), WORKER_SCRIPT);
    for chunk in &chunks {
        assert!(!chunk.is_empty());
        assert!(chunk.len() <= crate::cas::worker::WORKER_SCRIPT_CHUNK_BYTES);
    }
}

#[test]
fn pari_gp_worker_script_helpers_self_test_without_launching_gp() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let harness = r#"
import sys
source = sys.stdin.read()
ns = {"__name__": "pari_gp_worker_test"}
exec(compile(source, "pari_gp_worker.py", "exec"), ns)

normalize_text = ns["_normalize_text"]
format_error = ns["_format_gp_error"]
validate_code = ns["_validate_code"]
validate_assignment_name = ns["_validate_assignment_name"]
validate_tokens = ns["_validate_tokens"]
constants_response = ns["_constants_response"]
unsupported_message = ns["_unsupported_message"]
clean_stderr = ns["_clean_gp_stderr"]
timeout_ms = ns["_timeout_ms"]

assert normalize_text("1.0000000000000000000000000000000000000") == "1"
assert normalize_text("2.0000000000000000000000000000000000000") == "2"
assert normalize_text("3.5000000000000000000000000000000000000") == "3.5"
assert normalize_text("24.000000000000000000000000000000000000") == "24"
assert normalize_text("[1.0000000000000000000000000000000000000, 2.0000000000000000000000000000000000000]~") == "[1, 2]"
assert normalize_text("1.0000000000000000000000000000000000000 + 0.E-38*I") == "1"
assert normalize_text("1.0000000000000000000000000000000000000 - 0.E-38*I") == "1"
assert normalize_text("0.E-38*I") == "0"
assert normalize_text("Mat([1, 2; 3, 4])") == "[1, 2; 3, 4]"
assert normalize_text("x^2 + O(x^17)") == "x^2"
assert normalize_text("Mod(2, 5)") == "2 mod 5"
assert normalize_text("Mat([2, 2; 3, 1])", is_factor=True) == "2^2 * 3"
assert normalize_text("[2, 2; 3, 1]", is_factor=True) == "2^2 * 3"
assert normalize_text("[x - 1, 1; x + 1, 1]", is_factor=True) == "(x - 1) * (x + 1)"
assert normalize_text("0", is_factor=True) == "0"

assert format_error("e_INV", 'error("inverse of 0")') == "PARI/GP error (e_INV): inverse of 0"
assert "PARI/GP error (e_MISC)" in format_error("", "error(\"failed\")")
assert "error(" not in format_error("e_TYPE2", 'error("type error")')

assert timeout_ms() == 5000
ns["os"].environ["LOCALCAS_GP_TIMEOUT_MS"] = "250"
assert timeout_ms() == 250
ns["os"].environ["LOCALCAS_GP_TIMEOUT_MS"] = "-5"
assert timeout_ms() == 5000
ns["os"].environ["LOCALCAS_GP_TIMEOUT_MS"] = "nope"
assert timeout_ms() == 5000
del ns["os"].environ["LOCALCAS_GP_TIMEOUT_MS"]

for good in (
    "x^2+1",
    "sin(Pi/2)",
    "lift(Mod(17, 5))",
    "matdet([1, 2; 3, 4])",
    "prod(j=0, 1, 5-j)",
    "polroots(charpoly([1, 2; 3, 4]))",
    "binomial(n, k)",
    "factor(x^2-1)",
):
    validate_code(good)

validate_tokens("x + y*2")
validate_assignment_name("x")
for bad_name in ("sin", "lc_val", "Pi", "e", "system", "golden_ratio", "9x", "a b"):
    try:
        validate_assignment_name(bad_name)
    except Exception as exc:
        assert "PARI/GP" in str(exc) or "assignment" in str(exc), str(exc)
    else:
        raise AssertionError("expected assignment rejection for %r" % (bad_name,))

for bad_code in (
    "",
    "1+\n2",
    "1;2",
    "foo(2)",
    "system(1)",
    "default(1)",
    "iferr(1, E, 2)",
    "read(1)",
    "\"x\"",
    "`x`",
    "1\\2",
    "(1+2",
    "[1,2",
    "a" * 5000,
    "lc_val + 1",
    "sin",
):
    try:
        validate_code(bad_code)
    except Exception as exc:
        assert str(exc), str(exc)
    else:
        raise AssertionError("expected code rejection for %r" % (bad_code[:30],))

response = constants_response(7)
assert response["type"] == "constants"
assert response["ok"] is True
assert response["available"] is False
assert response["entries"] == []
assert response["error"]["kind"] == "UnsupportedCapability"
assert response["error"]["message"] == "Physical constants are unavailable in the PARI/GP backend; select SageMath in Settings for physical constants."
assert "PARI/GP" in unsupported_message("plots")
assert "SageMath" in unsupported_message("plots")
assert clean_stderr("  ***   syntax error, unexpected end of file\n  ***   at top-level: 1+\n  ***                      ^---\n") == ["syntax error, unexpected end of file"]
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
        "python3 PARI/GP helper self-test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}
