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
is_direct_factor_call = ns["_is_direct_factor_call"]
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
assert normalize_text("matrix(0,2)", is_factor=True) == "1"
assert normalize_text("Mat([])", is_factor=True) == "1"
assert normalize_text("[]", is_factor=True) == "1"
assert normalize_text("Mat([0, 1])", is_factor=True) == "0"
assert normalize_text("[4, 4; 6, 2]", is_factor=False) == "[4, 4; 6, 2]"
for direct in ("factor(12)", "factor(x^2-1)", "factor((x+1)^2)", " factor(1) "):
    assert is_direct_factor_call(direct), direct
for composite in (
    "2*factor(12)",
    "factor(12)^2",
    "factor(12)+1",
    "factor(12)*2",
    "x + factor(12)",
    "factor",
    "factor(12",
):
    assert not is_direct_factor_call(composite), composite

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
    "x == 2",
    "x^2 == 4",
):
    validate_code(good)

validate_tokens("x + y*2")
validate_assignment_name("x")
for bad_name in (
    "sin",
    "lc_val",
    "Pi",
    "e",
    "system",
    "golden_ratio",
    "9x",
    "a b",
    "x\n",
    "x\r",
    "x\t",
    "x\x00",
):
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

_GpSession = ns["_GpSession"]
_GpTimeout = ns["_GpTimeout"]

class ReplayFakeProc:
    def __init__(self, ok=False, tag="e_INV", message='error("replay failed")', fail_syntax=False):
        self.ok = ok
        self.tag = tag
        self.message = message
        self.fail_syntax = fail_syntax
        self.sent = []
        self.closed = False
        self._lines = []
        self._marker = None

    def send(self, line):
        self.sent.append(line)
        index = line.find("@@LC|")
        if index != -1:
            rest = line[index + 5 :]
            end = rest.find("|")
            if end != -1:
                marker = rest[:end]
                if marker not in ("READY", "REPLAY"):
                    self._marker = marker
        if "|END" in line:
            marker = self._marker or "M0"
            self._lines = ["@@LC|%s|BEGIN" % marker]
            if self.fail_syntax:
                pass
            elif self.ok:
                self._lines.append("@@LC|%s|OK" % marker)
            else:
                self._lines.extend(["@@LC|%s|ERR" % marker, self.tag, self.message])
            self._lines.append("@@LC|%s|END" % marker)

    def read_line(self, timeout):
        if not self._lines:
            raise _GpTimeout()
        return self._lines.pop(0)

    def clear_stderr(self):
        pass

    def stderr_text(self):
        return "  ***   syntax error, unexpected ')': iferr(...\n" if self.fail_syntax else ""

    def close(self):
        self.closed = True

class TimeoutFakeProc:
    def __init__(self):
        self.sent = []
        self.closed = False

    def send(self, line):
        self.sent.append(line)

    def read_line(self, timeout):
        raise _GpTimeout()

    def clear_stderr(self):
        pass

    def stderr_text(self):
        return ""

    def close(self):
        self.closed = True

session = _GpSession("fake-gp", {})
session.history = [("x", "1")]
ok_proc = ReplayFakeProc(ok=True)
session._spawn_process = lambda: ok_proc
assert session._restart_after_failure() is None
assert session.process is ok_proc
assert any("iferr(" in line and "lc_val" in line for line in ok_proc.sent)
assert any("x = lc_val" in line for line in ok_proc.sent)

failed_session = _GpSession("fake-gp", {})
failed_session.history = [("x", "1")]
bad_proc = ReplayFakeProc(ok=False, tag="e_INV", message='error("replay failed")')
failed_session._spawn_process = lambda: bad_proc
replay_error = failed_session._restart_after_failure()
assert replay_error is not None
assert "ReplayError" in replay_error, replay_error
assert "failed to replay assignment `x = 1`" in replay_error, replay_error
assert "e_INV" in replay_error and "replay failed" in replay_error, replay_error
assert failed_session.process is None
assert bad_proc.closed is True

syntax_session = _GpSession("fake-gp", {})
syntax_session.history = [("x", "1")]
syntax_proc = ReplayFakeProc(fail_syntax=True)
syntax_session._spawn_process = lambda: syntax_proc
syntax_error = syntax_session._restart_after_failure()
assert syntax_error is not None and "syntax error" in syntax_error, syntax_error
assert syntax_session.process is None

spawn_session = _GpSession("fake-gp", {})
def spawn_boom():
    raise RuntimeError("spawn boom")
spawn_session._spawn_process = spawn_boom
spawn_error = spawn_session._restart_after_failure()
assert spawn_error is not None and "spawn boom" in spawn_error, spawn_error
assert spawn_session.process is None

ns["os"].environ["LOCALCAS_GP_TIMEOUT_MS"] = "20"
timeout_session = _GpSession("fake-gp", {})
timeout_session.history = [("x", "1")]
timeout_proc = TimeoutFakeProc()
timeout_session.process = timeout_proc
timeout_replay_proc = ReplayFakeProc(ok=False, tag="e_INV", message='error("replay failed")')
timeout_session._spawn_process = lambda: timeout_replay_proc
try:
    timeout_session.evaluate("1+1", "expression", None, 1)
except Exception as exc:
    timeout_message = str(exc)
else:
    raise AssertionError("expected timeout restart failure")
del ns["os"].environ["LOCALCAS_GP_TIMEOUT_MS"]
assert "PARI/GP evaluation timed out after 20 ms" in timeout_message, timeout_message
assert "failed to restart with session replay" in timeout_message, timeout_message
assert "failed to replay assignment `x = 1`" in timeout_message, timeout_message
assert "was restarted and session assignments were replayed" not in timeout_message, timeout_message
assert timeout_proc.closed is True
assert timeout_replay_proc.closed is True
assert timeout_session.process is None

ns["os"].environ["LOCALCAS_GP_TIMEOUT_MS"] = "20"
ok_timeout_session = _GpSession("fake-gp", {})
ok_timeout_session.history = [("x", "1")]
ok_timeout_proc = TimeoutFakeProc()
ok_timeout_session.process = ok_timeout_proc
ok_restart_proc = ReplayFakeProc(ok=True)
ok_timeout_session._spawn_process = lambda: ok_restart_proc
try:
    ok_timeout_session.evaluate("1+1", "expression", None, 1)
except Exception as exc:
    ok_timeout_message = str(exc)
else:
    raise AssertionError("expected timeout failure")
del ns["os"].environ["LOCALCAS_GP_TIMEOUT_MS"]
assert ok_timeout_message == "PARI/GP evaluation timed out after 20 ms; gp was restarted and session assignments were replayed.", ok_timeout_message
assert ok_timeout_session.process is ok_restart_proc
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
