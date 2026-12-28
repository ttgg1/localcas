use super::fake::{FakeConfig, FakeConstants};
use super::manifest::{
    builtin_worker_script, load_manifest, WorkerEntryPoint, OCTAVE_MANIFEST_TOML,
};
use super::{
    BackendEvent, BackendHandle, BackendId, BackendStatus, CatalogKind, DiscoveryMode,
    WorkerProtocol,
};

const OCTAVE_WORKER_SCRIPT: &str = include_str!("worker/octave_worker.py");

#[test]
fn octave_worker_script_source_manifest_drift_and_security() {
    let script = builtin_worker_script("src/cas/worker/octave_worker.py")
        .expect("GNU Octave embedded script in builtin map");
    assert_eq!(script, OCTAVE_WORKER_SCRIPT);
    assert!(!script.trim().is_empty());
    assert!(!script.contains("PLACEHOLDER"));

    let manifest = load_manifest(OCTAVE_MANIFEST_TOML).expect("octave manifest validates");
    assert_eq!(manifest.discovery.mode, DiscoveryMode::PythonProbe);
    assert_eq!(
        manifest.worker.entry_point,
        WorkerEntryPoint::EmbeddedScript("src/cas/worker/octave_worker.py".to_string())
    );
    assert_eq!(manifest.worker.protocol, WorkerProtocol::JsonLines);
    assert_eq!(manifest.worker.startup_timeout_secs, 60);
    assert!(manifest.worker.args.is_empty());
    assert_eq!(
        manifest.catalog.as_ref().map(|catalog| catalog.kind),
        Some(CatalogKind::None)
    );
    let target = manifest
        .discovery
        .target
        .as_ref()
        .expect("octave discovery target");
    assert_eq!(target.program_env.as_deref(), Some("LOCALCAS_OCTAVE_PATH"));
    assert_eq!(
        target.version_env.as_deref(),
        Some("LOCALCAS_OCTAVE_VERSION")
    );
    assert_eq!(manifest.backend.override_env, "LOCALCAS_OCTAVE_PATH");
    assert_eq!(manifest.backend.error_label, "GNU Octave error");
    assert_eq!(manifest.backend.raw_code_label, "raw Octave code");

    for needle in [
        "LOCALCAS_OCTAVE_PATH",
        "LOCALCAS_OCTAVE_VERSION",
        "LOCALCAS_OCTAVE_TIMEOUT_MS",
        "_DEFAULT_TIMEOUT_MS = 5000",
        "PR_SET_PDEATHSIG",
        "ctypes",
        "preexec_fn",
        "os.setsid",
        "killpg",
        "stderr=subprocess.PIPE",
        "\"--quiet\"",
        "\"--no-init-all\"",
        "\"--no-history\"",
        "\"--no-line-editing\"",
        "mat2str",
        "jsonencode",
        "struct(\"mat2str\"",
        "try;",
        "catch lc_err;",
        "end_try_catch",
        "@@LC|",
        "@@LC|READY|",
        "\"BEGIN\"",
        "\"OK\"",
        "\"VALUE\"",
        "\"ERR\"",
        "\"END\"",
        "\"pong\"",
        "\"sage_version\"",
        "\"eval\"",
        "\"constants\"",
        "\"replay\"",
        "UnsupportedCapability",
        "GNU Octave backend",
        "GNU Octave error:",
        "\"OctaveError\"",
        "\"Timeout\"",
        "raw backend code",
        "\"plots\"",
        "Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants.",
        "shutil.rmtree",
        "atexit",
        "signal.SIGTERM",
    ] {
        assert!(
            script.contains(needle),
            "GNU Octave worker script missing {needle:?}"
        );
    }
    for forbidden in [
        "PLACEHOLDER",
        "shell=True",
        "os.system",
        "os.popen",
        "subprocess.getoutput",
        "import requests",
        "import urllib",
        "import socket",
        "http://",
        "https://",
        "import sympy",
        "from sympy",
        "sympy.",
    ] {
        assert!(
            !script.contains(forbidden),
            "GNU Octave worker script must not contain {forbidden:?}"
        );
    }
}

#[test]
fn octave_worker_script_chunks_reassemble() {
    let chunks = crate::cas::worker::worker_script_chunks(OCTAVE_WORKER_SCRIPT);
    assert!(!chunks.is_empty());
    assert_eq!(chunks.concat(), OCTAVE_WORKER_SCRIPT);
    for chunk in &chunks {
        assert!(!chunk.is_empty());
        assert!(chunk.len() <= crate::cas::worker::WORKER_SCRIPT_CHUNK_BYTES);
    }
}

#[test]
fn octave_worker_script_helpers_self_test_without_launching_octave() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let harness = r#"
import re
import sys
source = sys.stdin.read()
ns = {"__name__": "octave_worker_test"}
exec(compile(source, "octave_worker.py", "exec"), ns)

assert ns["_OCTAVE_FLAGS"] == [
    "--quiet",
    "--no-init-all",
    "--no-history",
    "--no-line-editing",
]

parse_version = ns["_parse_octave_version"]
assert parse_version("GNU Octave (x86_64-pc-linux-gnu) version 11.3.0\nCopyright") == "GNU Octave 11.3.0"
assert parse_version("GNU Octave 11.3.0\n") == "GNU Octave 11.3.0"
assert parse_version("not octave\n") is None
assert parse_version("") is None

env = ns["os"].environ
old_version = env.get("LOCALCAS_OCTAVE_VERSION")
old_path = env.get("LOCALCAS_OCTAVE_PATH")
old_timeout = env.get("LOCALCAS_OCTAVE_TIMEOUT_MS")
try:
    env.pop("LOCALCAS_OCTAVE_PATH", None)
    assert ns["_octave_executable"]() == "octave-cli"
    env["LOCALCAS_OCTAVE_PATH"] = "/opt/fake-octave-cli"
    assert ns["_octave_executable"]() == "/opt/fake-octave-cli"
    env["LOCALCAS_OCTAVE_VERSION"] = "GNU Octave 11.3.0"
    assert ns["_detect_octave_version"]("/nonexistent/octave-cli") == "GNU Octave 11.3.0"
    env["LOCALCAS_OCTAVE_VERSION"] = "11.3.0"
    assert ns["_detect_octave_version"]("/nonexistent/octave-cli") == "GNU Octave 11.3.0"
    env.pop("LOCALCAS_OCTAVE_VERSION", None)

    env.pop("LOCALCAS_OCTAVE_TIMEOUT_MS", None)
    assert ns["_timeout_ms"]() == 5000
    env["LOCALCAS_OCTAVE_TIMEOUT_MS"] = "250"
    assert ns["_timeout_ms"]() == 250
    env["LOCALCAS_OCTAVE_TIMEOUT_MS"] = "-5"
    assert ns["_timeout_ms"]() == 5000
    env["LOCALCAS_OCTAVE_TIMEOUT_MS"] = "0"
    assert ns["_timeout_ms"]() == 5000
    env["LOCALCAS_OCTAVE_TIMEOUT_MS"] = "nope"
    assert ns["_timeout_ms"]() == 5000
    env.pop("LOCALCAS_OCTAVE_TIMEOUT_MS", None)
finally:
    for key, value in (
        ("LOCALCAS_OCTAVE_VERSION", old_version),
        ("LOCALCAS_OCTAVE_PATH", old_path),
        ("LOCALCAS_OCTAVE_TIMEOUT_MS", old_timeout),
    ):
        if value is None:
            env.pop(key, None)
        else:
            env[key] = value

assert ns["_octave_string_literal"]("a'b") == "'a''b'"

expression_commands = ns["_build_eval_commands"]("M1_7", "sin(pi/2)", "expression", None)
joined = "\n".join(expression_commands)
assert 'printf("@@LC|M1_7|BEGIN\\n");' in joined
assert 'printf("@@LC|M1_7|OK\\n");' in joined
assert 'printf("@@LC|M1_7|ERR\\n");' in joined
assert 'printf("@@LC|M1_7|END\\n");' in joined
assert 'jsonencode(struct("mat2str", mat2str(lc_val)))' in joined
assert "eval('sin(pi/2)')" in joined
assert "try;" in joined and "catch lc_err;" in joined and "end_try_catch" in joined
assert "lc_val = lc_val;" not in joined

assignment_commands = ns["_build_eval_commands"]("M2_8", "3 + 4", "assignment", "x")
assignment_joined = "\n".join(assignment_commands)
assert "eval('3 + 4')" in assignment_joined
assert "  x = lc_val;" in assignment_joined

parse_envelope = ns["_parse_mat2str_envelope"]
assert parse_envelope('{"mat2str":"[1 2;3 4]"}') == "[1 2;3 4]"
assert parse_envelope('{"mat2str":"3+4i"}') == "3+4i"
for bad in ("not json", "[]", '{"mat2str": 2}', '{"other":"x"}'):
    try:
        parse_envelope(bad)
    except ns["_OctaveFailure"] as exc:
        assert "malformed" in exc.message
    else:
        raise AssertionError("expected malformed envelope rejection for %r" % (bad,))

format_value = ns["_format_octave_value"]
assert format_value("2") == ("2", "2")
assert format_value("-1.5") == ("-1.5", "-1.5")
assert format_value("1e-12") == ("1e-12", "1 \\times 10^{-12}")
assert format_value("3+4i") == ("3 + 4i", "3 + 4i")
assert format_value("3-4i") == ("3 - 4i", "3 - 4i")
assert format_value("0+1i") == ("i", "i")
assert format_value("0-1i") == ("-i", "-i")
assert format_value("1+0i") == ("1", "1")
assert format_value("0+0i") == ("0", "0")
assert format_value("complex(NaN,Inf)") == ("NaN + Inf i", "\\mathrm{NaN} + \\infty i")
assert format_value("[1 2;3 4]") == (
    "[1, 2; 3, 4]",
    "\\begin{pmatrix} 1 & 2 \\\\ 3 & 4 \\end{pmatrix}",
)
assert format_value("[1;2;3]") == (
    "[1; 2; 3]",
    "\\begin{pmatrix} 1 \\\\ 2 \\\\ 3 \\end{pmatrix}",
)
assert format_value("[1 2 3]") == (
    "[1, 2, 3]",
    "\\begin{pmatrix} 1 & 2 & 3 \\end{pmatrix}",
)
assert format_value("[Inf -Inf NaN]") == (
    "[Inf, -Inf, NaN]",
    "\\begin{pmatrix} \\infty & -\\infty & \\mathrm{NaN} \\end{pmatrix}",
)
assert format_value("[true false]") == (
    "[true, false]",
    "\\begin{pmatrix} \\mathrm{true} & \\mathrm{false} \\end{pmatrix}",
)
assert format_value("[]") == ("[]", "\\begin{pmatrix} \\end{pmatrix}")

clean_error = ns["_clean_octave_error"]
assert clean_error("syntax error\n\n>>> 1+\n     ^") == "GNU Octave error: syntax error: 1+"
assert clean_error("index: S must be a string") == "GNU Octave error: index: S must be a string"
assert clean_error("") == "GNU Octave error: evaluation failed"
assert clean_error("", "error: singular matrix") == "GNU Octave error: singular matrix"

validate_code = ns["_validate_code"]
for good in (
    "x^2+1",
    "sin(pi/2)",
    "exp(1)",
    "1/3+2.5",
    "1==1",
    "[1, 2; 3, 4]",
    "[1; 2; 3]",
    "transpose([1, 2, 3])",
    "det([1, 2; 3, 4])",
    "inv([1, 2; 3, 4])",
    "rref([1, 2; 3, 4])",
    "eig([1, 2; 3, 4])",
    "dot(transpose([1, 2, 3]), transpose([4, 5, 6]))",
    "cross(transpose([1, 2, 3]), transpose([4, 5, 6]))",
    "norm(transpose([3, 4]))",
    "conj(3+4*1i)",
    "real(3+4*1i)",
    "imag(3+4*1i)",
    "arg(1+1i)",
    "factorial(5)",
    "Inf",
    "NaN",
    "1i^2",
):
    validate_code(good)
for bad in (
    "",
    "   ",
    "1+\n2",
    "(1+2",
    "[1,2",
    "1;2",
    "1=2",
    'system("ls")',
    "system(1)",
    "unix(1)",
    "shell_cmd(1)",
    "eval('1')",
    "feval(1)",
    "source(1)",
    "fopen(1)",
    "disp(1)",
    "foo(2)",
    "`1`",
    "a" * 5000,
    "x; y",
):
    try:
        validate_code(bad)
    except ns["_OctaveFailure"] as exc:
        assert str(exc), bad
        assert "GNU Octave" in str(exc) or "GNU Octave" in exc.message or "function" in exc.message, str(exc)
    else:
        raise AssertionError("expected code rejection for %r" % (bad[:30],))

validate_name = ns["_validate_assignment_name"]
for good_name in ("x", "y", "A", "M", "myvar", "x1"):
    validate_name(good_name)
for bad_name in (
    "",
    "1x",
    "a b",
    "x\n",
    "x\t",
    "pi",
    "i",
    "I",
    "Inf",
    "sin",
    "system",
    "eval",
    "lc_val",
    "__x",
    "end",
):
    try:
        validate_name(bad_name)
    except ns["_OctaveFailure"] as exc:
        assert "assignment" in str(exc), str(exc)
    else:
        raise AssertionError("expected assignment rejection for %r" % (bad_name,))

response = ns["_constants_response"](7)
assert response == {
    "type": "constants",
    "id": 7,
    "ok": True,
    "available": False,
    "codata": None,
    "entries": [],
    "error": {
        "kind": "UnsupportedCapability",
        "message": "Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants.",
    },
}
assert "GNU Octave" in ns["_unsupported_message"]("plots")
assert "SageMath" in ns["_unsupported_message"]("plots")
assert "Settings" in ns["_unsupported_message"]("plots")

class FakeSession:
    def __init__(self):
        self.calls = []
        self.recorded = []
    def evaluate(self, code, kind, name, request_id):
        self.calls.append((code, kind, name, request_id))
        if "boom" in code:
            raise ns["_OctaveFailure"]("OctaveError", "GNU Octave error: synthetic failure")
        return "3+4i" if code == "3+4i" else "2"
    def record_assignment(self, name, code):
        self.recorded.append((name, code))

session = FakeSession()
handle_eval = ns["_handle_evaluation"]
ok = handle_eval(session, {"id": 1, "kind": "expression", "code": "3+4i"})
assert ok["ok"] is True and ok["text"] == "3 + 4i" and ok["latex"] == "3 + 4i"
assert ok["id"] == 1
assigned = handle_eval(session, {"id": 2, "kind": "assignment", "code": "2", "name": "x"})
assert assigned["ok"] is True and assigned["text"] == "x = 2" and assigned["latex"] == "x = 2"
assert session.recorded == [("x", "2")]
failed = handle_eval(session, {"id": 3, "kind": "expression", "code": "boom"})
assert failed["ok"] is False
assert failed["error"]["kind"] == "OctaveError"
assert "GNU Octave error:" in failed["error"]["message"]
invalid = handle_eval(session, {"id": 4, "kind": "expression", "code": "system(1)"})
assert invalid["ok"] is False and invalid["error"]["kind"] == "ValueError"
for kind, feature in (("raw", "raw backend code"), ("plot", "plots"), ("weird", "unknown constructs")):
    rejected = handle_eval(session, {"id": 5, "kind": kind, "code": "1+1"})
    assert rejected["ok"] is False
    assert rejected["error"]["kind"] == "UnsupportedCapability"
    assert "GNU Octave" in rejected["error"]["message"]
    assert "SageMath" in rejected["error"]["message"]
    assert feature in rejected["error"]["message"]
for kind in ("raw", "plot", "weird"):
    rejected = handle_eval(session, {"id": 6, "kind": kind, "code": "1+1", "replay": True})
    assert rejected["error"]["kind"] == "UnsupportedCapability"
bad_replay_flag = handle_eval(session, {"id": 7, "kind": "expression", "code": "1+1", "replay": "yes"})
assert bad_replay_flag["error"]["kind"] == "ValueError"

class FakePopen:
    def __init__(self, *args, **kwargs):
        seen.append((args, kwargs))
        raise RuntimeError("stop before spawn")

seen = []
original_popen = ns["subprocess"].Popen
ns["subprocess"].Popen = FakePopen
try:
    try:
        ns["_OctaveProcess"]("/fake/octave-cli", {"X": "1"}, "/fake/cwd").start()
    except RuntimeError:
        pass
    else:
        raise AssertionError("expected fake Popen failure")
finally:
    ns["subprocess"].Popen = original_popen
assert len(seen) == 1
args, kwargs = seen[0]
assert args[0] == [
    "/fake/octave-cli",
    "--quiet",
    "--no-init-all",
    "--no-history",
    "--no-line-editing",
]
assert kwargs.get("shell", False) is False
assert kwargs.get("preexec_fn") is ns["_child_preexec"]
assert kwargs.get("stdin") is not None
assert kwargs.get("stdout") is not None
assert kwargs.get("stderr") is not None

class FakeProc:
    def __init__(self, behavior="ok"):
        self.behavior = behavior
        self.sent = []
        self.closed = False
        self._lines = []
        self._marker = None
    def send(self, line):
        self.sent.append(line)
        match = re.search(r"@@LC\|([A-Za-z0-9_]+)\|BEGIN", line)
        if match:
            self._marker = match.group(1)
        if "|END" in line:
            marker = self._marker or "M1"
            self._lines = ["@@LC|%s|BEGIN" % marker]
            if self.behavior == "timeout":
                self._lines = []
                return
            if self.behavior == "die":
                self._lines = []
                return
            if self.behavior == "error":
                self._lines.extend(["@@LC|%s|ERR" % marker, "synthetic failure"])
            else:
                envelope = '{"mat2str":"1"}'
                self._lines.extend(
                    [
                        "@@LC|%s|OK" % marker,
                        "@@LC|%s|VALUE|%s" % (marker, envelope),
                    ]
                )
            self._lines.append("@@LC|%s|END" % marker)
    def read_line(self, timeout):
        if self.behavior == "timeout":
            raise ns["_OctaveTimeout"]()
        if self.behavior == "die":
            return None
        if not self._lines:
            return None
        return self._lines.pop(0)
    def clear_stderr(self):
        pass
    def stderr_text(self):
        return ""
    def close(self):
        self.closed = True

_OctaveSession = ns["_OctaveSession"]
_OctaveFailure = ns["_OctaveFailure"]

# Timeout kills the old process, restarts, replays history, and reports it.
env = ns["os"].environ
env["LOCALCAS_OCTAVE_TIMEOUT_MS"] = "20"
try:
    timeout_session = _OctaveSession("fake-octave", {})
    timeout_proc = FakeProc("timeout")
    restart_proc = FakeProc("ok")
    spawn_queue = [timeout_proc, restart_proc]
    def spawn_timeout():
        return spawn_queue.pop(0)
    timeout_session._spawn_process = spawn_timeout
    timeout_session.start()
    timeout_session.record_assignment("x", "1")
    try:
        timeout_session.evaluate("1+1", "expression", None, 1)
    except _OctaveFailure as exc:
        timeout_message = exc.message
        timeout_kind = exc.kind
    else:
        raise AssertionError("expected timeout failure")
    assert timeout_kind == "Timeout", timeout_kind
    assert "GNU Octave error: evaluation timed out after 20 ms" in timeout_message
    assert "restarted and session assignments were replayed" in timeout_message
    assert timeout_proc.closed is True
    assert timeout_session.process is restart_proc
    assert any("eval('1')" in line for line in restart_proc.sent), restart_proc.sent
    assert timeout_session.history == [("x", "1")]

    # A failed replay closes the broken child and falls back to a clean session.
    replay_failure_session = _OctaveSession("fake-octave", {})
    replay_failure_session.history = [("x", "1")]
    replay_failure_session.process = FakeProc("ok")
    bad_replay_proc = FakeProc("error")
    clean_proc = FakeProc("ok")
    spawn_queue[:] = [bad_replay_proc, clean_proc]
    replay_failure_session._spawn_process = spawn_timeout
    restart_error = replay_failure_session._restart_after_failure()
    assert restart_error is not None
    assert "failed to replay assignment `x = 1`" in restart_error, restart_error
    assert "clean session" in restart_error, restart_error
    assert bad_replay_proc.closed is True
    assert replay_failure_session.process is clean_proc
    assert replay_failure_session.history == []

    # Unexpected child exit during evaluation restarts and replays.
    death_session = _OctaveSession("fake-octave", {})
    death_proc = FakeProc("die")
    death_restart_proc = FakeProc("ok")
    spawn_queue[:] = [death_proc, death_restart_proc]
    death_session._spawn_process = spawn_timeout
    death_session.start()
    death_session.record_assignment("y", "2")
    try:
        death_session.evaluate("1+1", "expression", None, 2)
    except _OctaveFailure as exc:
        death_message = exc.message
    else:
        raise AssertionError("expected unexpected-death failure")
    assert "exited unexpectedly" in death_message, death_message
    assert "restarted and session assignments were replayed" in death_message
    assert death_proc.closed is True
    assert death_session.process is death_restart_proc
    assert any("eval('2')" in line for line in death_restart_proc.sent)
finally:
    env.pop("LOCALCAS_OCTAVE_TIMEOUT_MS", None)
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
        .write_all(OCTAVE_WORKER_SCRIPT.as_bytes())
        .expect("write worker script");
    let output = child.wait_with_output().expect("python3 self-test");
    assert!(
        output.status.success(),
        "python3 GNU Octave helper self-test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn octave_fake_config_reports_gnu_octave_version_and_constants() {
    let (handle, _control) = BackendHandle::fake(
        FakeConfig::octave().with_constants(FakeConstants::unavailable(
            "Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants.",
        )),
    );
    assert_eq!(handle.id(), BackendId::custom("octave").expect("octave id"));
    assert!(matches!(
        handle
            .events()
            .recv_timeout(std::time::Duration::from_secs(2)),
        Ok(BackendEvent::Status(BackendStatus::Starting))
    ));
    match handle
        .events()
        .recv_timeout(std::time::Duration::from_secs(2))
    {
        Ok(BackendEvent::Status(BackendStatus::Ready { version })) => {
            assert_eq!(version, "GNU Octave 11.3.0");
        }
        other => panic!("expected Ready GNU Octave status, got {other:?}"),
    }
    match handle
        .events()
        .recv_timeout(std::time::Duration::from_secs(2))
    {
        Ok(BackendEvent::ConstantsLoaded { outcome }) => {
            let catalog = outcome.expect("unavailable catalog is Ok");
            assert!(!catalog.available);
            assert_eq!(
                catalog.error.as_deref(),
                Some(
                    "Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants."
                )
            );
        }
        other => panic!("expected ConstantsLoaded, got {other:?}"),
    }
}
