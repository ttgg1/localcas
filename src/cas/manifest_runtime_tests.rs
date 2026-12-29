use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::*;
use crate::cas::protocol::EvalKind;
use crate::cas::{
    load_manifest, BackendEvent, BackendHandle, BackendId, BackendRequest, BackendStatus,
};

const EVENT_TIMEOUT: Duration = Duration::from_secs(5);
static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "localcas-manifest-runtime-{label}-{}-{nanos}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn write_executable(path: &Path, contents: &str) {
    std::fs::write(path, contents).expect("write executable fixture");
    let mut permissions = std::fs::metadata(path)
        .expect("fixture metadata")
        .permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(path, permissions).expect("chmod fixture");
}

fn fake_worker_script(log: &Path, meta: &Path, version: &str, env_key: &str) -> String {
    format!(
        r#"#!/bin/sh
if [ "$1" = "-c" ]; then
  exit 0
fi
for arg in "$@"; do
  printf 'arg:%s\n' "$arg" >> '{meta}'
done
printf 'env:%s\n' "${{{env_key}:-<unset>}}" >> '{meta}'
while IFS= read -r line; do
  printf '%s\n' "$line" >> '{log}'
  case "$line" in
    *'"type":"ping"'*)
      printf '%s\n' '{{"type":"pong","id":18446744073709551615,"sage_version":"{version}"}}'
      ;;
    *'"type":"constants"'*)
      printf '%s\n' '{{"type":"constants","id":18446744073709551615,"ok":true,"available":false,"codata":null,"entries":[],"error":{{"kind":"ImportError","message":"Toy constants unavailable."}}}}'
      ;;
    *'"type":"eval"'*)
      id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
      case "$line" in
        *'"code":"block()"'*)
          ;;
        *'"code":"die()"'*)
          exit 1
          ;;
        *)
          printf '%s\n' "{{\"type\":\"result\",\"id\":$id,\"ok\":true,\"latex\":\"2\",\"text\":\"ok\"}}"
          ;;
      esac
      ;;
  esac
done
"#,
        meta = meta.display(),
        log = log.display(),
        version = version,
        env_key = env_key
    )
}

fn python3_available() -> bool {
    Command::new("python3")
        .args(["-c", "pass"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn fake_octave_runtime_script(log: &Path) -> String {
    r#"#!/usr/bin/env python3
import json
import re
import sys
import time

LOG = "__LOG__"


def log(message):
    with open(LOG, "a", encoding="utf-8") as handle:
        handle.write(message + "\n")


if len(sys.argv) > 1 and sys.argv[1] == "--version":
    log("VERSION")
    print("GNU Octave (x86_64-pc-linux-gnu) version 11.3.0")
    sys.exit(0)

log("START:" + " ".join(sys.argv[1:]))
marker = None
block = []
for raw in sys.stdin:
    line = raw.rstrip("\r\n")
    if "@@LC|READY|" in line and "BEGIN" not in line:
        print("@@LC|READY|", flush=True)
        continue
    match = re.search(r"@@LC\|([A-Za-z0-9_]+)\|BEGIN", line)
    if match:
        marker = match.group(1)
        block = []
        print("@@LC|%s|BEGIN" % marker, flush=True)
        continue
    if marker is None:
        continue
    if "|END" in line:
        joined = "\n".join(block)
        code_match = re.search(r"lc_val = eval\('([^']*)'\);", joined)
        code = code_match.group(1) if code_match else ""
        log("CODE:" + code)
        if "slow" in code:
            log("SLEEP")
            time.sleep(30)
        if "die" in code:
            log("DIE")
            sys.exit(2)
        if "bad" in code:
            print("@@LC|%s|ERR" % marker, flush=True)
            print("synthetic octave failure", flush=True)
        else:
            values = {"1": "1", "2": "2", "1+1": "2", "x+1": "2"}
            value = values.get(code, "7")
            print("@@LC|%s|OK" % marker, flush=True)
            print(
                "@@LC|%s|VALUE|%s"
                % (marker, json.dumps({"mat2str": value})),
                flush=True,
            )
        print("@@LC|%s|END" % marker, flush=True)
        marker = None
        block = []
    else:
        block.append(line)
"#
    .replace("__LOG__", &log.display().to_string())
}

fn base_manifest_toml(
    id: &str,
    display: &str,
    discovery: &str,
    worker: &str,
    timeout_secs: u64,
    args: &str,
    env: &str,
) -> String {
    format!(
        r#"schema_version = 2

[backend]
id = "{id}"
display_name = "{display}"
code_label = "Toy"
error_label = "{display} error"
raw_code_label = "raw toy"
thread_prefix = "{id}"
override_key = "{id}_override"
override_env = ""

[discovery]
{discovery}

[worker]
protocol = "json_lines"
startup_timeout_secs = {timeout_secs}
{worker}
args = {args}
{env}

[capabilities]
cancellation_strategy = "kill_and_replay"
symbolic_evaluation = true
numeric_evaluation = false
exact_rationals = false
calculus = false
matrices = false
solve = false
odes = false
pdes = false
vectors = false
complex = false
combinatorics = false
distributions = false
statistics = false
transforms = false
units_conversions = false
physical_constants = false
plots = false
raw_code = false
session_assignments = true
replay = true
advanced_helpers = false

[catalog]
kind = "none"

[syntax]
raw_prefix = "toy:"
assignment_template = "{{name}} := {{value}}"
constant_template = "symbol('{{name}}')"
call_template = "{{name}}({{args}})"
equation_operator = "=="
add_operator = "+"
subtract_operator = "-"
multiply_operator = "*"
divide_operator = "/"
power_operator = "^"
cross_template = "cross({{lhs}}, {{rhs}})"
factorial_template = "fact({{expr}})"
physical_constant_template = "const('{{name}}')"

[syntax.constants]

[syntax.functions]
"#
    )
}

fn python_probe_discovery(candidate_program: &str) -> String {
    format!(
        r#"mode = "python_probe"
probe = "import toy"
missing_interpreter_error = "missing toy interpreter: {{failures}}"
discovery_error = "discovery failed: {{err}}"

[[discovery.candidates]]
program = "{candidate_program}"
"#
    )
}

fn direct_discovery() -> String {
    "mode = \"direct\"\n".to_string()
}

fn request(id: u64, kind: EvalKind, code: &str, name: Option<&str>) -> BackendRequest {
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

fn wait_for_event(
    handle: &BackendHandle,
    description: &str,
    mut predicate: impl FnMut(&BackendEvent) -> bool,
) -> BackendEvent {
    let deadline = Instant::now() + EVENT_TIMEOUT;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        assert!(!remaining.is_zero(), "timed out waiting for {description}");
        let event = handle
            .events()
            .recv_timeout(remaining)
            .unwrap_or_else(|err| panic!("event error while waiting for {description}: {err}"));
        if predicate(&event) {
            return event;
        }
    }
}

fn process_alive(pid: &str) -> bool {
    Command::new("kill")
        .args(["-0", pid])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

fn wait_ready(handle: &BackendHandle, version: &str) {
    let event = wait_for_event(handle, "Status(Ready)", |event| {
        matches!(event, BackendEvent::Status(BackendStatus::Ready { .. }))
    });
    match event {
        BackendEvent::Status(BackendStatus::Ready { version: got }) => assert_eq!(got, version),
        _ => unreachable!(),
    }
}

fn wait_constants(handle: &BackendHandle) {
    match wait_for_event(handle, "ConstantsLoaded", |event| {
        matches!(event, BackendEvent::ConstantsLoaded { .. })
    }) {
        BackendEvent::ConstantsLoaded { outcome } => {
            let catalog = outcome.expect("unavailable catalog is Ok");
            assert!(!catalog.available);
        }
        _ => unreachable!(),
    }
}

fn run_lifecycle(handle: &BackendHandle, expected_id: BackendId, display: &str, log: &Path) {
    assert_eq!(handle.id(), expected_id);
    assert_eq!(handle.descriptor().id, expected_id);
    assert_eq!(handle.descriptor().display_name, display);
    assert_eq!(handle.capabilities().backend, expected_id);

    wait_for_event(handle, "Status(Starting)", |event| {
        matches!(event, BackendEvent::Status(BackendStatus::Starting))
    });
    wait_ready(handle, "9.9");
    wait_constants(handle);

    handle.submit(request(1, EvalKind::Expression, "1+1", None));
    wait_for_event(handle, "Started 1", |event| {
        matches!(event, BackendEvent::Started { id: 1 })
    });
    match wait_for_event(handle, "Completed 1", |event| {
        matches!(event, BackendEvent::Completed { id: 1, .. })
    }) {
        BackendEvent::Completed { outcome, .. } => {
            let result = outcome.expect("eval result");
            assert!(result.ok);
            assert_eq!(result.text.as_deref(), Some("ok"));
        }
        _ => unreachable!(),
    }

    handle.submit(request(2, EvalKind::Assignment, "a = 1", Some("a")));
    wait_for_event(handle, "Started 2", |event| {
        matches!(event, BackendEvent::Started { id: 2 })
    });
    match wait_for_event(handle, "Completed 2", |event| {
        matches!(event, BackendEvent::Completed { id: 2, .. })
    }) {
        BackendEvent::Completed { outcome, .. } => {
            assert!(outcome.expect("assignment result").ok);
        }
        _ => unreachable!(),
    }

    handle.submit(request(3, EvalKind::Expression, "block()", None));
    handle.submit(request(4, EvalKind::Expression, "1+1", None));
    wait_for_event(handle, "Started 3", |event| {
        matches!(event, BackendEvent::Started { id: 3 })
    });
    handle.cancel(3);
    wait_for_event(handle, "Cancelled 3", |event| {
        matches!(event, BackendEvent::Cancelled { id: 3 })
    });
    wait_for_event(handle, "Status(Restarting)", |event| {
        matches!(event, BackendEvent::Status(BackendStatus::Restarting))
    });
    wait_ready(handle, "9.9");
    match wait_for_event(handle, "Completed queued 4", |event| {
        matches!(event, BackendEvent::Completed { id: 4, .. })
    }) {
        BackendEvent::Completed { outcome, .. } => {
            assert!(outcome.expect("queued result").ok);
        }
        _ => unreachable!(),
    }

    handle.submit(request(5, EvalKind::Expression, "die()", None));
    wait_for_event(handle, "Started 5", |event| {
        matches!(event, BackendEvent::Started { id: 5 })
    });
    match wait_for_event(handle, "Completed 5", |event| {
        matches!(event, BackendEvent::Completed { id: 5, .. })
    }) {
        BackendEvent::Completed { outcome, .. } => {
            assert_eq!(outcome, Err("worker closed stdout".to_string()));
        }
        _ => unreachable!(),
    }
    wait_for_event(handle, "Status(Error)", |event| {
        matches!(event, BackendEvent::Status(BackendStatus::Error(_)))
    });
    wait_for_event(handle, "Status(Restarting)", |event| {
        matches!(event, BackendEvent::Status(BackendStatus::Restarting))
    });
    wait_ready(handle, "9.9");
    wait_constants(handle);

    handle.submit(request(6, EvalKind::Expression, "1+1", None));
    match wait_for_event(handle, "Completed 6", |event| {
        matches!(event, BackendEvent::Completed { id: 6, .. })
    }) {
        BackendEvent::Completed { outcome, .. } => {
            assert!(outcome.expect("recovered result").ok);
        }
        _ => unreachable!(),
    }
    handle.shutdown();

    let log_text = std::fs::read_to_string(log).expect("read worker request log");
    assert!(log_text.contains(r#""type":"ping""#), "{log_text}");
    assert!(log_text.contains(r#""type":"constants""#), "{log_text}");
    assert!(log_text.contains(r#""code":"1+1""#), "{log_text}");
    assert!(log_text.contains(r#""code":"a = 1""#), "{log_text}");
    let replays: Vec<&str> = log_text
        .lines()
        .filter(|line| line.contains(r#""replay":true"#))
        .collect();
    assert_eq!(
        replays.len(),
        2,
        "expected replay after cancel and after worker recovery: {replays:?}\n{log_text}"
    );
    assert!(replays[0].contains(r#""code":"a = 1""#), "{replays:?}");
    assert!(
        log_text.matches(r#""type":"ping""#).count() >= 3,
        "expected initial handshake plus restart handshakes:\n{log_text}"
    );
}

#[test]
fn custom_manifest_embedded_script_worker_end_to_end() {
    let dir = TempDir::new("embedded");
    let log = dir.path.join("requests.log");
    let meta = dir.path.join("meta.log");
    let worker = dir.path.join("worker.py");
    let fake_python = dir.path.join("fake-python.sh");
    std::fs::write(&worker, "print('embedded toy worker')\n").expect("write embedded script");
    write_executable(
        &fake_python,
        &fake_worker_script(&log, &meta, "9.9", "TOY_TEST_ENV"),
    );

    let toml = base_manifest_toml(
        "toy_embedded",
        "Toy Embedded CAS",
        &python_probe_discovery("/nonexistent/candidate-python"),
        "embedded_script = \"worker.py\"",
        5,
        r#"["--mode", "fast"]"#,
        "[worker.env]\nTOY_TEST_ENV = \"embedded-value\"",
    );
    let manifest = load_manifest(&toml).expect("embedded manifest");
    let handle = BackendHandle::spawn_manifest(
        &manifest,
        Some(&dir.path),
        Some(fake_python.to_string_lossy().into_owned()),
        dir.path.join("plot"),
        Arc::new(|| {}),
    )
    .expect("spawn embedded manifest worker");
    run_lifecycle(
        &handle,
        BackendId::custom("toy_embedded").expect("custom id"),
        "Toy Embedded CAS",
        &log,
    );

    let meta_text = std::fs::read_to_string(&meta).expect("read meta log");
    assert!(meta_text.contains("env:embedded-value"), "{meta_text}");
    assert!(
        meta_text.lines().any(|line| line == "arg:--mode"),
        "{meta_text}"
    );
    assert!(
        meta_text.lines().any(|line| line == "arg:fast"),
        "{meta_text}"
    );
    assert!(
        meta_text.contains("embedded toy worker"),
        "embedded script content should be passed to the Python worker: {meta_text}"
    );
}

#[test]
fn custom_manifest_external_script_worker_end_to_end() {
    let dir = TempDir::new("external");
    let log = dir.path.join("requests.log");
    let meta = dir.path.join("meta.log");
    let script = dir.path.join("worker.sh");
    write_executable(
        &script,
        &fake_worker_script(&log, &meta, "9.9", "TOY_TEST_ENV"),
    );
    let toml = base_manifest_toml(
        "toy_external",
        "Toy External CAS",
        &direct_discovery(),
        "external_script = \"worker.sh\"",
        5,
        r#"["--external-arg"]"#,
        "[worker.env]\nTOY_TEST_ENV = \"external-value\"",
    );
    let manifest = load_manifest(&toml).expect("external manifest");
    let handle = BackendHandle::spawn_manifest(
        &manifest,
        Some(&dir.path),
        None,
        dir.path.join("plot"),
        Arc::new(|| {}),
    )
    .expect("spawn external manifest worker");
    run_lifecycle(
        &handle,
        BackendId::custom("toy_external").expect("custom id"),
        "Toy External CAS",
        &log,
    );
    let meta_text = std::fs::read_to_string(&meta).expect("read meta log");
    assert!(meta_text.contains("env:external-value"), "{meta_text}");
    assert!(
        meta_text.lines().any(|line| line == "arg:--external-arg"),
        "{meta_text}"
    );
}

#[test]
fn custom_manifest_command_worker_end_to_end_without_shell_interpolation() {
    let dir = TempDir::new("command");
    let log = dir.path.join("requests.log");
    let meta = dir.path.join("meta.log");
    let script = dir.path.join("worker.sh");
    let injection_marker = dir.path.join("injected");
    write_executable(
        &script,
        &fake_worker_script(&log, &meta, "9.9", "TOY_TEST_ENV"),
    );
    let injected_arg = format!("$(touch {})", injection_marker.display());
    let toml = base_manifest_toml(
        "toy_command",
        "Toy Command CAS",
        &direct_discovery(),
        &format!(
            "command = [\"/bin/sh\", \"{}\", \"--base\"]",
            script.display()
        ),
        5,
        &format!("[\"--tag=one two\", \"{}\"]", injected_arg),
        "[worker.env]\nTOY_TEST_ENV = \"command-value\"",
    );
    let manifest = load_manifest(&toml).expect("command manifest");
    let handle = BackendHandle::spawn_manifest(
        &manifest,
        Some(&dir.path),
        None,
        dir.path.join("plot"),
        Arc::new(|| {}),
    )
    .expect("spawn command manifest worker");
    run_lifecycle(
        &handle,
        BackendId::custom("toy_command").expect("custom id"),
        "Toy Command CAS",
        &log,
    );
    let meta_text = std::fs::read_to_string(&meta).expect("read meta log");
    assert!(meta_text.contains("env:command-value"), "{meta_text}");
    for expected in [
        "arg:--base".to_string(),
        "arg:--tag=one two".to_string(),
        format!("arg:{injected_arg}"),
    ] {
        assert!(
            meta_text.lines().any(|line| line == expected),
            "missing {expected:?} in {meta_text}"
        );
    }
    assert!(
        !injection_marker.exists(),
        "command args must not be interpreted by a shell"
    );
}

#[test]
fn manifest_runtime_honors_worker_startup_timeout() {
    let dir = TempDir::new("timeout");
    let script = dir.path.join("silent.sh");
    write_executable(&script, "#!/bin/sh\nexec sleep 30\n");
    let toml = base_manifest_toml(
        "toy_timeout",
        "Toy Timeout CAS",
        &direct_discovery(),
        "external_script = \"silent.sh\"",
        1,
        "[]",
        "",
    );
    let manifest = load_manifest(&toml).expect("timeout manifest");
    let started = Instant::now();
    let handle = BackendHandle::spawn_manifest(
        &manifest,
        Some(&dir.path),
        None,
        dir.path.join("plot"),
        Arc::new(|| {}),
    )
    .expect("spawn timeout worker");
    wait_for_event(&handle, "Status(Starting)", |event| {
        matches!(event, BackendEvent::Status(BackendStatus::Starting))
    });
    let event = wait_for_event(&handle, "handshake timeout error", |event| {
        matches!(event, BackendEvent::Status(BackendStatus::Error(_)))
    });
    let elapsed = started.elapsed();
    match event {
        BackendEvent::Status(BackendStatus::Error(message)) => {
            assert_eq!(message, "worker handshake timed out");
        }
        _ => unreachable!(),
    }
    assert!(
        elapsed >= Duration::from_millis(700) && elapsed < Duration::from_secs(4),
        "timeout should be governed by manifest startup_timeout_secs, elapsed={elapsed:?}"
    );
    handle.shutdown();
}

#[test]
fn target_version_parser_handles_markers_tokens_and_punctuation() {
    assert_eq!(
        parse_target_version(";;; Loading foo\nMaxima 5.50.0\n", Some("Maxima")),
        Some("5.50.0".to_string())
    );
    assert_eq!(
        parse_target_version("5.13.1\n", None),
        Some("5.13.1".to_string())
    );
    assert_eq!(
        parse_target_version(
            "amd64 banner\nGP/PARI CALCULATOR Version 2.19.1 (released)\n",
            Some("GP/PARI CALCULATOR Version")
        ),
        Some("2.19.1".to_string())
    );
    assert_eq!(
        parse_target_version("tool 1.2.3, ready\n", None),
        Some("1.2.3".to_string())
    );
    assert_eq!(
        parse_target_version("tool v1.2 3.40-1_2\n", None),
        Some("3.40-1_2".to_string())
    );
    assert_eq!(
        parse_target_version("tool 1.2.3+ ready\n", None),
        Some("1.2.3+".to_string())
    );
    assert_eq!(
        parse_target_version("tool 4.5- ready\n", None),
        Some("4.5-".to_string())
    );
    // Marker lines without a version token do not stop later marker lines.
    assert_eq!(
        parse_target_version("GenTool unknown\nGenTool 4.5\n", Some("GenTool")),
        Some("4.5".to_string())
    );
    assert_eq!(parse_target_version("not a version", None), None);
    assert_eq!(parse_target_version("", Some("Maxima")), None);
}

fn target_test_manifest(dir: &Path, version_source: &str, env_var: &str) -> BackendManifest {
    let fake_python = dir.join("fake-python.sh");
    write_executable(&fake_python, "#!/bin/sh\nexit 0\n");
    let candidate = fake_python.display().to_string();
    let toml = format!(
        r#"schema_version = 2

[backend]
id = "toy_target"
display_name = "ToyTool"
code_label = "ToyTool"
error_label = "ToyTool error"
raw_code_label = "raw toy"
thread_prefix = "toy_target"
override_key = "toy_target_override"
override_env = ""

[discovery]
mode = "python_probe"
probe = "import toy"
missing_interpreter_error = "missing toy python: {{failures}}"
discovery_error = "failed to find a ToyTool interpreter: {{err}}"

[[discovery.candidates]]
program = "{candidate}"

[discovery.target]
program_candidates = ["/nonexistent/toy-target"]
version_args = ["--version"]
version_marker = "ToyTool"
version_source = "{version_source}"
command_label = "toycmd"
program_env = "{env_var}"
version_env = "{env_var}_VERSION"
missing_error = "no ToyTool executable found; tried: {{failures}}"

[worker]
protocol = "json_lines"
startup_timeout_secs = 5
external_script = "worker.sh"
args = []

[capabilities]
cancellation_strategy = "kill_and_replay"
symbolic_evaluation = true
numeric_evaluation = false
exact_rationals = false
calculus = false
matrices = false
solve = false
odes = false
pdes = false
vectors = false
complex = false
combinatorics = false
distributions = false
statistics = false
transforms = false
units_conversions = false
physical_constants = false
plots = false
raw_code = false
session_assignments = true
replay = true
advanced_helpers = false

[syntax]
raw_prefix = "toy:"
assignment_template = "{{name}} := {{value}}"
constant_template = "symbol('{{name}}')"
call_template = "{{name}}({{args}})"
equation_operator = "=="
add_operator = "+"
subtract_operator = "-"
multiply_operator = "*"
divide_operator = "/"
power_operator = "^"
cross_template = "cross({{lhs}}, {{rhs}})"
factorial_template = "fact({{expr}})"
physical_constant_template = "const('{{name}}')"

[syntax.constants]

[syntax.functions]
"#
    );
    load_manifest(&toml).expect("target test manifest")
}

#[test]
fn manifest_target_discovery_validates_version_and_binds_env() {
    let dir = TempDir::new("target-discovery");
    let script = dir.path.join("fake-target.sh");
    write_executable(
        &script,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then\n  printf 'ToyTool 1.2.3 (test)\\n'\n  exit 0\nfi\nexit 1\n",
    );
    let env_var = format!(
        "LOCALCAS_TOY_TARGET_{}_{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::Relaxed)
    );
    let manifest = target_test_manifest(&dir.path, "stdout", &env_var);
    std::fs::write(dir.path.join("worker.sh"), "#!/bin/sh\n").expect("write script");

    let discovery = discover_manifest_interpreter(&manifest, Some(&script.display().to_string()))
        .expect("explicit target override discovers");
    assert!(
        discovery.program.ends_with("fake-python.sh"),
        "unexpected python interpreter: {}",
        discovery.program
    );
    assert_eq!(
        discovery
            .env
            .iter()
            .find(|(key, _)| key == &env_var)
            .map(|(_, value)| value.as_str()),
        Some(script.display().to_string().as_str())
    );
    assert_eq!(
        discovery
            .env
            .iter()
            .find(|(key, _)| key == &format!("{env_var}_VERSION"))
            .map(|(_, value)| value.as_str()),
        Some("ToyTool 1.2.3")
    );

    std::env::set_var(&env_var, &script);
    let via_env = discover_manifest(&manifest, None).expect("env target discovers");
    match via_env {
        ManifestDiscovery::Python(interpreter) => {
            assert_eq!(
                interpreter
                    .env
                    .iter()
                    .find(|(key, _)| key == &env_var)
                    .map(|(_, value)| value.as_str()),
                Some(script.display().to_string().as_str())
            );
            assert_eq!(
                interpreter
                    .env
                    .iter()
                    .find(|(key, _)| key == &format!("{env_var}_VERSION"))
                    .map(|(_, value)| value.as_str()),
                Some("ToyTool 1.2.3")
            );
        }
        other => panic!("expected Python discovery, got {other:?}"),
    }
    std::env::remove_var(&env_var);
}

#[test]
fn manifest_target_discovery_reads_stderr_and_reports_failures() {
    let dir = TempDir::new("target-stderr");
    let script = dir.path.join("fake-target.sh");
    write_executable(
        &script,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then\n  printf 'banner\\nToyTool 2.4.6\\n' >&2\n  exit 0\nfi\nexit 1\n",
    );
    let env_var = format!(
        "LOCALCAS_TOY_STDERR_{}_{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::Relaxed)
    );
    let manifest = target_test_manifest(&dir.path, "stderr", &env_var);
    std::fs::write(dir.path.join("worker.sh"), "#!/bin/sh\n").expect("write script");

    let discovery = discover_manifest(&manifest, Some(&script.display().to_string()))
        .expect("stderr target discovers");
    match discovery {
        ManifestDiscovery::Python(interpreter) => {
            assert_eq!(
                interpreter
                    .env
                    .iter()
                    .find(|(key, _)| key == &format!("{env_var}_VERSION"))
                    .map(|(_, value)| value.as_str()),
                Some("ToyTool 2.4.6")
            );
        }
        other => panic!("expected Python discovery, got {other:?}"),
    }

    let missing = discover_manifest_interpreter(&manifest, None)
        .expect_err("missing target candidates must fail");
    assert!(
        missing.starts_with("no ToyTool executable found; tried:"),
        "{missing}"
    );
    assert!(missing.contains("/nonexistent/toy-target"), "{missing}");

    let invalid =
        discover_manifest_interpreter(&manifest, Some("/nonexistent/localcas-toy-target-override"))
            .expect_err("invalid explicit override must fail");
    assert!(
        invalid.starts_with(
            "failed to find a ToyTool interpreter at `/nonexistent/localcas-toy-target-override`"
        ),
        "{invalid}"
    );
    assert!(
        invalid.contains("Settings (ToyTool executable)"),
        "{invalid}"
    );

    let bad_output = dir.path.join("bad-output.sh");
    write_executable(
        &bad_output,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo 'not a version' >&2; exit 0; fi\nexit 1\n",
    );
    let bad = discover_manifest_interpreter(&manifest, Some(&bad_output.display().to_string()))
        .expect_err("output without version token must fail");
    assert!(
        bad.contains("unexpected toycmd --version output: not a version"),
        "{bad}"
    );

    let failing = dir.path.join("failing-target.sh");
    write_executable(
        &failing,
        "#!/bin/sh\necho 'stdout-detail'\necho 'boom' >&2\nexit 3\n",
    );
    let nonzero = discover_manifest_interpreter(&manifest, Some(&failing.display().to_string()))
        .expect_err("nonzero version probe must fail");
    assert!(
        nonzero.contains("toycmd --version exited with"),
        "{nonzero}"
    );
    assert!(
        nonzero.contains("stdout-detail") && nonzero.contains("boom"),
        "stderr version_source must still preserve combined stdout/stderr error detail: {nonzero}"
    )
}

#[test]
fn manifest_runtime_rejects_path_traversal_and_invalid_scripts() {
    let dir = TempDir::new("security");
    let log = dir.path.join("log");
    let meta = dir.path.join("meta");
    let script = dir.path.join("worker.sh");
    write_executable(
        &script,
        &fake_worker_script(&log, &meta, "9.9", "TOY_TEST_ENV"),
    );
    let toml = base_manifest_toml(
        "toy_security",
        "Toy Security CAS",
        &direct_discovery(),
        "external_script = \"worker.sh\"",
        5,
        "[]",
        "",
    );
    let manifest = load_manifest(&toml).expect("security manifest");

    let mut absolute = manifest.clone();
    absolute.worker.entry_point = WorkerEntryPoint::ExternalScript("/tmp/escape.sh".to_string());
    let err = manifest_runtime_spec(&absolute, Some(&dir.path)).expect_err("absolute rejected");
    assert!(err.contains("Toy Security CAS"), "{err}");
    assert!(err.contains("relative"), "{err}");

    let mut parent = manifest.clone();
    parent.worker.entry_point = WorkerEntryPoint::ExternalScript("../escape.sh".to_string());
    let err = manifest_runtime_spec(&parent, Some(&dir.path)).expect_err("parent rejected");
    assert!(err.contains("Toy Security CAS"), "{err}");
    assert!(err.contains("parent"), "{err}");

    let mut curdir = manifest.clone();
    curdir.worker.entry_point = WorkerEntryPoint::ExternalScript("./worker.sh".to_string());
    let err = manifest_runtime_spec(&curdir, Some(&dir.path)).expect_err("curdir rejected");
    assert!(err.contains("Toy Security CAS"), "{err}");
    assert!(err.contains("current"), "{err}");

    let outside = TempDir::new("outside");
    let outside_script = outside.path.join("outside.sh");
    write_executable(
        &outside_script,
        &fake_worker_script(&log, &meta, "9.9", "TOY_TEST_ENV"),
    );
    let link = dir.path.join("link.sh");
    std::os::unix::fs::symlink(&outside_script, &link).expect("symlink fixture");
    let mut symlink_manifest = manifest.clone();
    symlink_manifest.worker.entry_point = WorkerEntryPoint::ExternalScript("link.sh".to_string());
    let err = manifest_runtime_spec(&symlink_manifest, Some(&dir.path))
        .expect_err("symlink escape rejected");
    assert!(err.contains("Toy Security CAS"), "{err}");
    assert!(err.contains("escapes the manifest directory"), "{err}");

    let non_exec = dir.path.join("non-exec.sh");
    std::fs::write(&non_exec, "#!/bin/sh\nexit 0\n").expect("write non-exec");
    let mut non_exec_manifest = manifest.clone();
    non_exec_manifest.worker.entry_point =
        WorkerEntryPoint::ExternalScript("non-exec.sh".to_string());
    let err = manifest_runtime_spec(&non_exec_manifest, Some(&dir.path))
        .expect_err("non-executable script rejected");
    assert!(err.contains("Toy Security CAS"), "{err}");
    assert!(err.contains("not executable"), "{err}");

    let mut missing_embedded = manifest.clone();
    missing_embedded.worker.entry_point =
        WorkerEntryPoint::EmbeddedScript("missing.py".to_string());
    let err = manifest_runtime_spec(&missing_embedded, Some(&dir.path))
        .expect_err("missing embedded script rejected");
    assert!(err.contains("Toy Security CAS"), "{err}");
    assert!(err.contains("embedded script"), "{err}");

    let mut builtin_path_user_manifest = manifest.clone();
    builtin_path_user_manifest.worker.entry_point =
        WorkerEntryPoint::EmbeddedScript("src/cas/worker/sympy_worker.py".to_string());
    let err = manifest_runtime_spec(&builtin_path_user_manifest, Some(&dir.path))
        .expect_err("custom manifest must not resolve builtin script map");
    assert!(err.contains("Toy Security CAS"), "{err}");

    let mut missing_dir = manifest.clone();
    missing_dir.worker.entry_point = WorkerEntryPoint::EmbeddedScript("worker.py".to_string());
    std::fs::write(dir.path.join("worker.py"), "pass\n").expect("write embedded");
    let err = manifest_runtime_spec(&missing_dir, None).expect_err("user script requires dir");
    assert!(err.contains("manifest directory"), "{err}");
}

#[test]
fn manifest_runtime_rejects_invalid_command_env_and_args() {
    let dir = TempDir::new("invalid-config");
    let toml = base_manifest_toml(
        "toy_invalid",
        "Toy Invalid CAS",
        &direct_discovery(),
        "command = [\"/bin/sh\", \"worker.sh\"]",
        5,
        "[]",
        "",
    );
    let manifest = load_manifest(&toml).expect("base manifest");

    let mut empty = manifest.clone();
    empty.worker.entry_point = WorkerEntryPoint::Command(Vec::new());
    let err = manifest_runtime_spec(&empty, Some(&dir.path)).expect_err("empty command rejected");
    assert!(err.contains("Toy Invalid CAS"), "{err}");
    assert!(err.contains("worker.command"), "{err}");

    let mut dot = manifest.clone();
    dot.worker.entry_point = WorkerEntryPoint::Command(vec![".".to_string(), "x".to_string()]);
    let err = manifest_runtime_spec(&dot, Some(&dir.path)).expect_err("dot command rejected");
    assert!(err.contains("Toy Invalid CAS"), "{err}");
    assert!(err.contains("`..`") || err.contains("`.`"), "{err}");

    let mut control = manifest.clone();
    control.worker.entry_point =
        WorkerEntryPoint::Command(vec!["/bin/sh".to_string(), "bad\u{7}arg".to_string()]);
    let err =
        manifest_runtime_spec(&control, Some(&dir.path)).expect_err("control in command rejected");
    assert!(err.contains("Toy Invalid CAS"), "{err}");
    assert!(err.contains("control"), "{err}");

    let mut env = manifest.clone();
    env.worker
        .env
        .insert("BAD-NAME".to_string(), "value".to_string());
    let err = manifest_runtime_spec(&env, Some(&dir.path)).expect_err("bad env key rejected");
    assert!(err.contains("Toy Invalid CAS"), "{err}");
    assert!(err.contains("BAD-NAME"), "{err}");

    let mut env_value = manifest.clone();
    env_value
        .worker
        .env
        .insert("TOY_OK".to_string(), "line\nbreak".to_string());
    let err = manifest_runtime_spec(&env_value, Some(&dir.path))
        .expect_err("control in env value rejected");
    assert!(err.contains("Toy Invalid CAS"), "{err}");
    assert!(err.contains("control"), "{err}");

    let mut args = manifest.clone();
    args.worker.args = vec!["bad\u{1}arg".to_string()];
    let err = manifest_runtime_spec(&args, Some(&dir.path)).expect_err("control arg rejected");
    assert!(err.contains("Toy Invalid CAS"), "{err}");
    assert!(err.contains("worker.args"), "{err}");

    let mut timeout = manifest.clone();
    timeout.worker.startup_timeout_secs = 0;
    let err = manifest_runtime_spec(&timeout, Some(&dir.path)).expect_err("zero timeout rejected");
    assert!(err.contains("startup_timeout_secs"), "{err}");
}

#[test]
fn custom_probe_missing_and_target_missing_are_distinct() {
    let dir = TempDir::new("probe-vs-target");
    let target = dir.path.join("fake-target.sh");
    write_executable(
        &target,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then\n  printf 'ToyTool 1.2.3\\n'\n  exit 0\nfi\nexit 1\n",
    );
    let env_var = format!(
        "LOCALCAS_TOY_DISTINCT_{}_{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::Relaxed)
    );
    let mut manifest = target_test_manifest(&dir.path, "stdout", &env_var);
    std::fs::write(dir.path.join("worker.sh"), "#!/bin/sh\n").expect("write script");

    // Target succeeds, but the Python probe candidates all fail.
    manifest.discovery.candidates = vec![crate::cas::manifest::ManifestCandidate {
        program: "/nonexistent/toy-python3".to_string(),
        args: Vec::new(),
    }];
    let probe_failure =
        discover_manifest_interpreter(&manifest, Some(&target.display().to_string()))
            .expect_err("probe failure must fail discovery");
    assert!(
        probe_failure.starts_with("missing toy python: /nonexistent/toy-python3"),
        "{probe_failure}"
    );
    assert!(
        !probe_failure.contains("ToyTool executable"),
        "{probe_failure}"
    );

    // No target override/env and only a nonexistent candidate: target failure.
    let target_failure = discover_manifest_interpreter(&manifest, None)
        .expect_err("missing target must fail discovery");
    assert!(
        target_failure.starts_with("no ToyTool executable found; tried:"),
        "{target_failure}"
    );
    assert!(
        target_failure.contains("/nonexistent/toy-target"),
        "{target_failure}"
    );
    assert!(!target_failure.contains("toy python"), "{target_failure}");
}

#[test]
fn builtin_probe_missing_and_target_missing_messages_are_distinct() {
    let cases: [(&str, &str, &str, &str); 5] = [
        (
            crate::cas::manifest::MAXIMA_MANIFEST_TOML,
            "no Python 3 interpreter able to launch the Maxima proxy was found; install Python 3; tried: python3: missing",
            "no Maxima interpreter was found; install Maxima (for example the maxima package) or set an override path in Settings (Maxima executable); tried: maxima: missing",
            "maxima",
        ),
        (
            crate::cas::manifest::QALCULATE_MANIFEST_TOML,
            "no Python 3 interpreter able to launch the Qalculate! proxy was found; install Python 3; tried: python3: missing",
            "no Qalculate! interpreter was found; install Qalculate! (for example the qalc package) or set an override path in Settings (Qalculate! executable); tried: qalc: missing",
            "qalc",
        ),
        (
            crate::cas::manifest::PARI_GP_MANIFEST_TOML,
            "no Python 3 interpreter able to launch the PARI/GP proxy was found; install Python 3; tried: python3: missing",
            "failed to find a PARI/GP interpreter: no PARI/GP interpreter was found; install PARI/GP (for example the pari-gp package) or set an override path in Settings (PARI/GP executable); tried: gp: missing",
            "gp",
        ),
        (
            crate::cas::manifest::OCTAVE_MANIFEST_TOML,
            "no Python 3 interpreter able to launch the GNU Octave proxy was found; install Python 3; tried: python3: missing",
            "failed to find a GNU Octave interpreter: GNU Octave not found — check Settings (GNU Octave executable); install GNU Octave (for example the octave package) or set an override path in Settings; tried: octave-cli: missing",
            "octave-cli",
        ),
        (
            crate::cas::manifest::JULIA_MANIFEST_TOML,
            "no Python 3 interpreter able to launch the Julia proxy was found; install Python 3; tried: python3: missing",
            "failed to find a Julia interpreter: Julia not found — check Settings (Julia executable); install Julia (for example via juliaup) or set an override path in Settings; tried: julia: missing",
            "julia",
        ),
    ];
    for (toml, probe_expected, target_expected, command_label) in cases {
        let manifest = load_manifest(toml).expect("builtin manifest");
        let probe_missing = manifest
            .discovery
            .missing_interpreter_error
            .as_ref()
            .expect("probe missing template")
            .render(&[("failures", "python3: missing")]);
        assert_eq!(probe_missing.as_deref(), Some(probe_expected));
        let target = manifest
            .discovery
            .target
            .as_ref()
            .expect("discovery target");
        assert_eq!(target.command_label.as_deref(), Some(command_label));
        let target_missing = target
            .missing_error
            .render(&[("failures", &format!("{command_label}: missing"))]);
        assert_eq!(target_missing.as_deref(), Some(target_expected));
        assert_ne!(probe_missing.as_deref(), target_missing.as_deref());
    }
}

#[test]
fn builtin_override_and_version_probe_errors_match_legacy_messages() {
    let dir = TempDir::new("builtin-override-errors");
    let cases = [
        (
            BackendId::Maxima,
            "maxima",
            "stdout",
            "failed to find a valid Maxima interpreter at `{path}`: unexpected maxima --version output: not a version; install Maxima or set a valid override path in Settings (Maxima executable)",
            "failed to find a valid Maxima interpreter at `{path}`: {err}; install Maxima or set a valid override path in Settings (Maxima executable)",
        ),
        (
            BackendId::Qalculate,
            "qalc",
            "stdout",
            "failed to find a Qalculate! interpreter at `{path}`: unexpected qalc --version output: not a version; install Qalculate! (for example the qalc package) or set a valid override path in Settings (Qalculate! executable)",
            "failed to find a Qalculate! interpreter at `{path}`: {err}; install Qalculate! (for example the qalc package) or set a valid override path in Settings (Qalculate! executable)",
        ),
        (
            BackendId::PariGp,
            "gp",
            "stderr",
            "failed to find a PARI/GP interpreter at `{path}`: unexpected gp --version output: not a version; install PARI/GP (for example the pari-gp package) or set a valid override path in Settings (PARI/GP executable)",
            "failed to find a PARI/GP interpreter at `{path}`: {err}; install PARI/GP (for example the pari-gp package) or set a valid override path in Settings (PARI/GP executable)",
        ),
        (
            BackendId::custom("octave").expect("octave id"),
            "octave-cli",
            "stdout",
            "failed to find a GNU Octave interpreter at `{path}`: unexpected octave-cli --version output: not a version; GNU Octave not found — check Settings (GNU Octave executable); install GNU Octave or set a valid override path in Settings",
            "failed to find a GNU Octave interpreter at `{path}`: {err}; GNU Octave not found — check Settings (GNU Octave executable); install GNU Octave or set a valid override path in Settings",
        ),
        (
            BackendId::custom("julia").expect("julia id"),
            "julia",
            "stdout",
            "failed to find a Julia interpreter at `{path}`: unexpected julia --version output: not a version; Julia not found — check Settings (Julia executable); install Julia or set a valid override path in Settings",
            "failed to find a Julia interpreter at `{path}`: {err}; Julia not found — check Settings (Julia executable); install Julia or set a valid override path in Settings",
        ),
    ];
    for (id, label, stream, invalid_version_expected, missing_expected) in cases {
        let script = dir.path.join(format!("fake-{}.sh", id.as_str()));
        let redirect = if stream == "stderr" { ">&2" } else { "" };
        write_executable(
            &script,
            &format!(
                "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then\n  echo 'not a version' {redirect}\n  exit 0\nfi\nexit 1\n"
            ),
        );
        let path = script.display().to_string();
        let err = discover_builtin_interpreter(id, Some(&path))
            .expect_err("unparseable version output must fail");
        assert_eq!(
            err,
            invalid_version_expected.replace("{path}", &path),
            "{} invalid version",
            id.as_str()
        );

        let missing_path = format!("/nonexistent/localcas-manifest-{}-missing", id.as_str());
        let os_error = std::process::Command::new(&missing_path)
            .arg("--version")
            .output()
            .expect_err("missing override path must fail")
            .to_string();
        let err = discover_builtin_interpreter(id, Some(&missing_path))
            .expect_err("missing override must fail");
        assert_eq!(
            err,
            missing_expected
                .replace("{path}", &missing_path)
                .replace("{err}", &os_error),
            "{} missing override ({label})",
            id.as_str()
        );
    }
}

#[test]
fn builtin_spawn_error_messages_match_legacy_strings() {
    let bad_program = "/nonexistent/localcas-manifest-python";
    let os_error = std::process::Command::new(bad_program)
        .spawn()
        .expect_err("nonexistent python must fail")
        .to_string();
    let plain = format!("failed to spawn worker with {bad_program}: {os_error}");
    let qalc = format!(
        "failed to start Qalculate! proxy worker: failed to spawn worker with {bad_program}: {os_error}; install Python 3 or check the Qalculate! executable override in Settings (Qalculate! executable)"
    );
    let pari = format!(
        "failed to start PARI/GP proxy worker: could not launch worker with {bad_program}: {os_error}; install Python 3 or check the PARI/GP executable override in Settings (PARI/GP executable)"
    );
    let octave = format!(
        "failed to start GNU Octave proxy worker: failed to spawn worker with {bad_program}: {os_error}; install Python 3 or check the GNU Octave executable override in Settings (GNU Octave executable)"
    );
    let julia = format!(
        "failed to start Julia proxy worker: failed to spawn worker with {bad_program}: {os_error}; install Python 3 or check the Julia executable override in Settings (Julia executable)"
    );
    let cases = [
        (BackendId::Sage, plain.clone()),
        (BackendId::SymPy, plain.clone()),
        (BackendId::Maxima, plain.clone()),
        (BackendId::Qalculate, qalc),
        (BackendId::PariGp, pari),
        (BackendId::custom("octave").expect("octave id"), octave),
        (BackendId::custom("julia").expect("julia id"), julia),
    ];
    for (id, expected) in cases {
        let manifest = builtin_manifest(id).expect("builtin manifest");
        let spec = manifest_runtime_spec(manifest, None).expect("compile builtin spec");
        let err = (spec.spawn)(&Interpreter {
            program: bad_program.to_string(),
            prefix_args: Vec::new(),
            env: Vec::new(),
        })
        .expect_err("spawn must fail with nonexistent program");
        assert_eq!(err, expected, "{} spawn_error", id.as_str());
    }

    // Custom manifests without spawn_error keep the backend-named fallback.
    let dir = TempDir::new("custom-spawn-error");
    std::fs::write(dir.path.join("worker.py"), "pass\n").expect("write embedded");
    let toml = base_manifest_toml(
        "toy_spawn_error",
        "Toy Spawn Error CAS",
        &python_probe_discovery("/nonexistent/candidate-python"),
        "embedded_script = \"worker.py\"",
        5,
        "[]",
        "",
    );
    let manifest = load_manifest(&toml).expect("custom manifest");
    let spec = manifest_runtime_spec(&manifest, Some(&dir.path)).expect("custom spec");
    let err = (spec.spawn)(&Interpreter {
        program: bad_program.to_string(),
        prefix_args: Vec::new(),
        env: Vec::new(),
    })
    .expect_err("custom spawn must fail");
    assert_eq!(
        err,
        format!(
            "failed to start Toy Spawn Error CAS proxy worker: failed to spawn worker with {bad_program}: {os_error}; install Python 3 or check the Toy Spawn Error CAS executable override in Settings (Toy Spawn Error CAS executable)"
        )
    );
}

#[test]
fn noncanonical_builtin_id_manifest_cannot_use_builtin_script_map() {
    let dir = TempDir::new("builtin-map-gate");
    let source = crate::cas::manifest::SYMPY_MANIFEST_TOML
        .replace("id = \"sympy\"", "id = \"sage\"")
        .replace("display_name = \"SymPy\"", "display_name = \"Fake Sage\"")
        .replace("adapter = \"sympy\"", "adapter = \"sage\"");
    let manifest = load_manifest(&source).expect("noncanonical builtin-id manifest");
    assert_eq!(manifest.backend_id(), Some(BackendId::Sage));
    let err = manifest_runtime_spec(&manifest, Some(&dir.path))
        .expect_err("noncanonical builtin id must not resolve compiled builtin scripts");
    assert!(err.contains("Fake Sage"), "{err}");
    assert!(err.contains("embedded script"), "{err}");
}

#[test]
fn direct_embedded_manifest_is_rejected_at_validation() {
    let toml = base_manifest_toml(
        "toy_direct_embedded",
        "Toy Direct Embedded CAS",
        &direct_discovery(),
        "embedded_script = \"worker.py\"",
        5,
        "[]",
        "",
    );
    let errors = load_manifest(&toml).expect_err("direct embedded manifest must be rejected");
    let error = errors
        .iter()
        .find(|error| error.path == "worker.embedded_script")
        .unwrap_or_else(|| panic!("expected worker.embedded_script error: {errors:?}"));
    assert!(error.message.contains("python_probe"), "{error:?}");
    assert!(error.message.contains("direct discovery"), "{error:?}");
}

fn unique_override_env(label: &str) -> String {
    format!(
        "LOCALCAS_TOY_OVERRIDE_{}_{}_{}",
        label,
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::Relaxed)
    )
}

fn target_validation_block(env_var: &str) -> String {
    format!(
        r#"[discovery.target]
program_candidates = ["/nonexistent/toy-target"]
version_args = ["--version"]
version_marker = "ToyTool"
version_source = "stdout"
program_env = "{env_var}"
version_env = "{env_var}_VERSION"
missing_error = "no ToyTool target: {{failures}}"
override_error = "bad ToyTool override `{{path}}`: {{err}}"
"#
    )
}

#[test]
fn custom_manifest_target_overrides_apply_to_external_and_command_workers() {
    let dir = TempDir::new("target-override-direct");
    let target = dir.path.join("target.sh");
    write_executable(
        &target,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then printf 'ToyTool 7.8.9 (test)\\n'; exit 0; fi\nexit 1\n",
    );
    let env_var = unique_override_env("DIRECT");
    let target_block = target_validation_block(&env_var);
    let target_path = target.display().to_string();

    let command_decl = format!(
        "command = [\"/bin/sh\", \"{}\"]",
        dir.path.join("worker_cmd.sh").display()
    );
    for (suffix, display, worker_decl) in [
        (
            "external",
            "Toy Target External CAS",
            "external_script = \"worker_ext.sh\"",
        ),
        ("command", "Toy Target Command CAS", command_decl.as_str()),
    ] {
        let log = dir.path.join(format!("{suffix}.log"));
        let meta = dir.path.join(format!("{suffix}.meta"));
        let script = fake_worker_script(&log, &meta, "7.8.9", &env_var);
        write_executable(&dir.path.join("worker_ext.sh"), &script);
        write_executable(&dir.path.join("worker_cmd.sh"), &script);
        let id = format!("toy_target_override_{suffix}");
        let mut toml =
            base_manifest_toml(&id, display, &direct_discovery(), worker_decl, 5, "[]", "");
        toml = toml
            .replace(
                "override_env = \"\"",
                &format!("override_env = \"{env_var}\""),
            )
            .replace("[worker]\n", &format!("{target_block}\n[worker]\n"));
        let manifest = load_manifest(&toml).unwrap_or_else(|err| panic!("{suffix}: {err:?}"));

        let discovery = discover_manifest(&manifest, Some(&target_path))
            .unwrap_or_else(|err| panic!("{suffix}: {err}"));
        let ManifestDiscovery::DirectTarget(interpreter) = discovery else {
            panic!("{suffix}: expected direct target discovery");
        };
        assert_eq!(interpreter.program, target_path, "{suffix}");
        assert!(
            interpreter
                .env
                .iter()
                .any(|(key, value)| key == &env_var && value == &target_path),
            "{suffix}: {:?}",
            interpreter.env
        );

        let handle = BackendHandle::spawn_manifest(
            &manifest,
            Some(&dir.path),
            Some(target_path.clone()),
            dir.path.join("plot"),
            Arc::new(|| {}),
        )
        .unwrap_or_else(|err| panic!("{suffix}: {err}"));
        wait_ready(&handle, "7.8.9");
        let meta_text = std::fs::read_to_string(&meta).expect("read worker meta");
        assert!(
            meta_text
                .lines()
                .any(|line| line == format!("env:{target_path}")),
            "{suffix}: target override env not bound: {meta_text}"
        );
        handle.shutdown();
    }
}

#[test]
fn custom_manifest_python_probe_target_override_applies_to_target_not_python() {
    let dir = TempDir::new("target-override-probe");
    let fake_python = dir.path.join("fake-python.sh");
    write_executable(&fake_python, "#!/bin/sh\nexit 0\n");
    let target = dir.path.join("target.sh");
    write_executable(
        &target,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then printf 'ToyTool 5.6.7\\n'; exit 0; fi\nexit 1\n",
    );
    let log = dir.path.join("probe.log");
    let meta = dir.path.join("probe.meta");
    let env_var = unique_override_env("PROBE_TARGET");
    write_executable(
        &dir.path.join("worker.sh"),
        &fake_worker_script(&log, &meta, "5.6.7", &env_var),
    );
    let discovery = format!(
        "{}\n{}",
        python_probe_discovery(&fake_python.display().to_string()),
        target_validation_block(&env_var)
    );
    let toml = base_manifest_toml(
        "toy_probe_target_override",
        "Toy Probe Target CAS",
        &discovery,
        "external_script = \"worker.sh\"",
        5,
        "[]",
        "",
    )
    .replace(
        "override_env = \"\"",
        &format!("override_env = \"{env_var}\""),
    );
    let manifest = load_manifest(&toml).expect("python_probe target manifest");
    let target_path = target.display().to_string();
    let interpreter = discover_manifest_interpreter(&manifest, Some(&target_path))
        .expect("target override discovers with fake python candidate");
    assert_eq!(
        interpreter.program,
        fake_python.display().to_string(),
        "override must validate the target, not replace the Python probe candidate"
    );
    assert!(
        interpreter
            .env
            .iter()
            .any(|(key, value)| key == &env_var && value == &target_path),
        "{:?}",
        interpreter.env
    );
    let handle = BackendHandle::spawn_manifest(
        &manifest,
        Some(&dir.path),
        Some(target_path.clone()),
        dir.path.join("plot"),
        Arc::new(|| {}),
    )
    .expect("spawn python_probe target override");
    wait_ready(&handle, "5.6.7");
    let meta_text = std::fs::read_to_string(&meta).expect("read worker meta");
    assert!(
        meta_text
            .lines()
            .any(|line| line == format!("env:{target_path}")),
        "{meta_text}"
    );
    handle.shutdown();
}

#[test]
fn custom_manifest_python_probe_without_target_override_applies_to_python_and_env() {
    let dir = TempDir::new("python-override-probe");
    let fake_python = dir.path.join("fake-python.sh");
    let log = dir.path.join("python.log");
    let meta = dir.path.join("python.meta");
    write_executable(
        &fake_python,
        &fake_worker_script(&log, &meta, "6.6.6", "TOY_IGNORED_ENV"),
    );
    std::fs::write(dir.path.join("worker.py"), "print('embedded toy worker')\n")
        .expect("write embedded script");
    let env_var = unique_override_env("PYTHON");
    let toml = base_manifest_toml(
        "toy_python_override",
        "Toy Python Override CAS",
        &python_probe_discovery("/nonexistent/default-python"),
        "embedded_script = \"worker.py\"",
        5,
        "[]",
        "",
    )
    .replace(
        "override_env = \"\"",
        &format!("override_env = \"{env_var}\""),
    );
    let manifest = load_manifest(&toml).expect("python override manifest");
    let fake_python_path = fake_python.display().to_string();

    let explicit = discover_manifest_interpreter(&manifest, Some(&fake_python_path))
        .expect("explicit Python override");
    assert_eq!(explicit.program, fake_python_path);
    std::env::set_var(&env_var, &fake_python_path);
    let via_env = discover_manifest_interpreter(&manifest, None).expect("env Python override");
    std::env::remove_var(&env_var);
    assert_eq!(via_env.program, fake_python_path);

    let handle = BackendHandle::spawn_manifest(
        &manifest,
        Some(&dir.path),
        Some(fake_python_path.clone()),
        dir.path.join("plot"),
        Arc::new(|| {}),
    )
    .expect("spawn python override worker");
    wait_ready(&handle, "6.6.6");
    handle.shutdown();
}

#[test]
fn builtin_manifests_compile_into_runtime_specs() {
    let manifests = crate::cas::manifest::builtin_manifests().expect("builtins");
    assert_eq!(manifests.len(), 7);
    for manifest in &manifests {
        let id = manifest.backend_id().expect("builtin id");
        let spec = manifest_runtime_spec(manifest, None)
            .unwrap_or_else(|err| panic!("compile {} runtime spec: {err}", id.as_str()));
        assert_eq!(spec.id(), id);
        assert_eq!(spec.descriptor().id, id);
        assert_eq!(
            spec.descriptor().display_name,
            manifest.backend.display_name
        );
        assert_eq!(
            *spec.capabilities(),
            manifest.capabilities.to_backend_capabilities(id)
        );
        assert_eq!(spec.handshake_timeout(), Duration::from_secs(60));
    }
}

fn oneshot_manifest_toml(id: &str, discovery: &str, worker_extra: &str) -> String {
    format!(
        r#"schema_version = 2

[backend]
id = "{id}"
display_name = "Toy Oneshot"
code_label = "ToyOS"
error_label = "Toy Oneshot error"
raw_code_label = "raw toy oneshot"
thread_prefix = "{id}"
override_key = "{id}_override"
override_env = ""

[discovery]
{discovery}

[worker]
protocol = "oneshot_cli"
startup_timeout_secs = 5
{worker_extra}

[capabilities]
cancellation_strategy = "none"
symbolic_evaluation = true
numeric_evaluation = true
exact_rationals = true
calculus = false
matrices = false
solve = false
odes = false
pdes = false
vectors = false
complex = false
combinatorics = false
distributions = false
statistics = false
transforms = false
units_conversions = false
physical_constants = false
plots = false
raw_code = false
session_assignments = false
replay = false
advanced_helpers = false

[catalog]
kind = "none"

[syntax]
raw_prefix = "toyos:"
assignment_template = "{{name}} := {{value}}"
constant_template = "const('{{name}}')"
call_template = "{{name}}({{args}})"
equation_operator = "=="
add_operator = "+"
subtract_operator = "-"
multiply_operator = "*"
divide_operator = "/"
power_operator = "^"
cross_template = "cross({{lhs}}, {{rhs}})"
factorial_template = "fact({{expr}})"
physical_constant_template = "const('{{name}}')"

[syntax.constants]

[syntax.functions]
"#
    )
}

fn submit_and_wait(handle: &BackendHandle, id: u64, code: &str) -> crate::cas::BackendResult {
    handle.submit(request(id, EvalKind::Expression, code, None));
    wait_for_event(
        handle,
        "Started",
        |event| matches!(event, BackendEvent::Started { id: got } if *got == id),
    );
    match wait_for_event(
        handle,
        "Completed",
        |event| matches!(event, BackendEvent::Completed { id: got, .. } if *got == id),
    ) {
        BackendEvent::Completed { outcome, .. } => outcome.expect("oneshot completed result"),
        _ => unreachable!(),
    }
}

#[test]
fn oneshot_cli_stdin_prelude_framing_normalization_end_to_end() {
    let dir = TempDir::new("oneshot-stdin");
    let meta = dir.path.join("meta");
    std::fs::create_dir_all(&meta).expect("create meta");
    let script = dir.path.join("worker.sh");
    write_executable(
        &script,
        &format!(
            r#"#!/bin/sh
cat > '{meta}/input.txt'
input=$(cat '{meta}/input.txt')
case "$input" in
  *marker_case*) printf 'noise\n<<<BEGIN>>>\n  ans: result  \n<<<END>>>\ntrailing\n' ;;
  *last_case*) printf 'first\nsecond\nthird\n' ;;
  *whole_case*) printf '  hello world  \n' ;;
  *) printf 'ok:%s\n' "$input" ;;
esac
"#,
            meta = meta.display()
        ),
    );
    let manifest = load_manifest(&oneshot_manifest_toml(
        "toy_oneshot_stdin",
        "mode = \"direct\"\n",
        &format!(
            r#"external_script = "worker.sh"
input = "stdin"
prelude = ["prelude_line = 1"]
timeout_secs = 5
output_framing = "markers"
begin_marker = "<<<BEGIN>>>"
end_marker = "<<<END>>>"

[worker.env]
TOY_META = "{}"

[[worker.output_rules]]
kind = "trim"

[[worker.output_rules]]
kind = "strip_prefix"
pattern = "ans:"

[[worker.output_rules]]
kind = "trim"

[[worker.output_rules]]
kind = "replace"
pattern = "result"
replacement = "42"
"#,
            meta.display()
        ),
    ))
    .expect("stdin oneshot manifest");
    let handle = BackendHandle::spawn_manifest(
        &manifest,
        Some(&dir.path),
        None,
        dir.path.join("plot"),
        Arc::new(|| {}),
    )
    .expect("spawn oneshot stdin");
    wait_for_event(&handle, "Starting", |event| {
        matches!(event, BackendEvent::Status(BackendStatus::Starting))
    });
    wait_ready(&handle, "Toy Oneshot (oneshot)");
    let result = submit_and_wait(&handle, 1, "marker_case");
    assert!(result.ok, "{result:?}");
    assert_eq!(result.text.as_deref(), Some("42"));
    assert!(result.stdout.contains("<<<BEGIN>>>"));
    let input = std::fs::read_to_string(meta.join("input.txt")).expect("input");
    assert!(input.contains("prelude_line = 1\n"), "{input:?}");
    assert!(input.contains("marker_case\n"), "{input:?}");
    assert_eq!(
        input, "prelude_line = 1\nmarker_case\n",
        "stdin carries prelude lines before the input"
    );
    handle.shutdown();

    // last_line framing
    let last_manifest = load_manifest(&oneshot_manifest_toml(
        "toy_oneshot_last",
        "mode = \"direct\"\n",
        &format!(
            "external_script = \"worker.sh\"\ninput = \"stdin\"\noutput_framing = \"last_line\"\n\n[worker.env]\nTOY_META = \"{}\"\n",
            meta.display()
        ),
    ))
    .expect("last line manifest");
    let handle = BackendHandle::spawn_manifest(
        &last_manifest,
        Some(&dir.path),
        None,
        dir.path.join("plot"),
        Arc::new(|| {}),
    )
    .expect("spawn last line");
    {
        let result = submit_and_wait(&handle, 2, "last_case");
        assert!(result.ok, "{result:?}");
        assert_eq!(result.text.as_deref(), Some("third"));
    }
    handle.shutdown();

    // whole_stdout framing, CRLF line endings, regex normalization.
    let whole_manifest = load_manifest(&oneshot_manifest_toml(
        "toy_oneshot_whole",
        "mode = \"direct\"\n",
        &format!(
            r#"external_script = "worker.sh"
input = "stdin"
line_endings = "crlf"
output_framing = "whole_stdout"

[worker.env]
TOY_META = "{}"

[[worker.output_rules]]
kind = "trim"

[[worker.output_rules]]
kind = "strip_suffix"
pattern = "world"

[[worker.output_rules]]
kind = "trim"

[[worker.output_rules]]
kind = "regex_replace"
pattern = "(hello)"
replacement = "$1, normalized"
"#,
            meta.display()
        ),
    ))
    .expect("whole stdout manifest");
    let handle = BackendHandle::spawn_manifest(
        &whole_manifest,
        Some(&dir.path),
        None,
        dir.path.join("plot"),
        Arc::new(|| {}),
    )
    .expect("spawn whole stdout");
    {
        let result = submit_and_wait(&handle, 3, "whole_case");
        assert!(result.ok, "{result:?}");
        assert_eq!(result.text.as_deref(), Some("hello, normalized"));
        let input = std::fs::read_to_string(meta.join("input.txt")).expect("input crlf");
        assert_eq!(input, "whole_case\r\n");
    }
    handle.shutdown();
}

#[test]
fn oneshot_cli_arg_mode_prelude_file_args_env_working_dir_and_cleanup() {
    let dir = TempDir::new("oneshot-arg");
    let meta = dir.path.join("meta");
    std::fs::create_dir_all(&meta).expect("create meta");
    let work = dir.path.join("work");
    std::fs::create_dir_all(&work).expect("create work");
    let script = dir.path.join("worker.sh");
    write_executable(
        &script,
        &format!(
            r#"#!/bin/sh
pwd > '{meta}/pwd.txt'
printf '%s\n' "$@" > '{meta}/args.txt'
printf 'ENV=%s\n' "$TOY_MODE" > '{meta}/env.txt'
input=""
prelude_file=""
while [ $# -gt 0 ]; do
  case "$1" in
    --eval) input="$2"; shift 2 ;;
    --prelude) prelude_file="$2"; shift 2 ;;
    *) shift ;;
  esac
done
if [ -n "$prelude_file" ]; then
  printf '%s\n' "$prelude_file" > '{meta}/prelude_path.txt'
  cp "$prelude_file" '{meta}/prelude.txt'
fi
printf 'eval:%s\n' "$input"
"#,
            meta = meta.display()
        ),
    );
    let manifest = load_manifest(&oneshot_manifest_toml(
        "toy_oneshot_arg",
        "mode = \"direct\"\n",
        &format!(
            r#"external_script = "worker.sh"
input = "arg"
args = ["--batch"]
args_template = ["--eval", "{{input}}"]
prelude = ["x := 1", "y := 2"]
prelude_args = ["--prelude", "{{prelude_file}}"]
working_dir = "work"
timeout_secs = 5

[worker.env]
TOY_MODE = "strict"
TOY_META = "{}"
"#,
            meta.display()
        ),
    ))
    .expect("arg oneshot manifest");
    let handle = BackendHandle::spawn_manifest(
        &manifest,
        Some(&dir.path),
        None,
        dir.path.join("plot"),
        Arc::new(|| {}),
    )
    .expect("spawn arg oneshot");
    let result = submit_and_wait(&handle, 1, "1 + 2");
    assert!(result.ok, "{result:?}");
    assert_eq!(result.text.as_deref(), Some("eval:1 + 2"));
    let pwd = std::fs::read_to_string(meta.join("pwd.txt")).expect("pwd");
    assert_eq!(
        std::fs::canonicalize(pwd.trim()).expect("canonical pwd"),
        std::fs::canonicalize(&work).expect("canonical work")
    );
    let args = std::fs::read_to_string(meta.join("args.txt")).expect("args");
    assert!(args.contains("--batch\n"), "{args:?}");
    assert!(args.contains("--eval\n1 + 2\n"), "{args:?}");
    assert!(args.contains("--prelude\n"), "{args:?}");
    let env = std::fs::read_to_string(meta.join("env.txt")).expect("env");
    assert_eq!(env, "ENV=strict\n");
    let prelude = std::fs::read_to_string(meta.join("prelude.txt")).expect("prelude copy");
    assert_eq!(prelude, "x := 1\ny := 2\n");
    let prelude_path = std::fs::read_to_string(meta.join("prelude_path.txt"))
        .expect("prelude path")
        .trim()
        .to_string();
    assert!(
        !Path::new(&prelude_path).exists(),
        "temporary prelude file must be cleaned up: {prelude_path}"
    );
    let parent = Path::new(&prelude_path)
        .parent()
        .expect("prelude parent")
        .to_path_buf();
    assert!(
        !parent.exists(),
        "temporary prelude directory must be cleaned up: {}",
        parent.display()
    );
    handle.shutdown();
}

#[test]
fn oneshot_cli_maps_exit_codes_stderr_and_spawn_failures() {
    let dir = TempDir::new("oneshot-errors");
    let script = dir.path.join("worker.sh");
    write_executable(
        &script,
        r#"#!/bin/sh
case "$2" in
  listed) echo "bad syntax" >&2; exit 2 ;;
  other) echo "tool broke" >&2; exit 7 ;;
  stderr) echo "answer 4"; echo "warning only" >&2; exit 0 ;;
  ok) echo "4" ;;
esac
"#,
    );
    let manifest = load_manifest(&oneshot_manifest_toml(
        "toy_oneshot_errors",
        "mode = \"direct\"\n",
        r#"external_script = "worker.sh"
input = "arg"
args_template = ["--eval", "{input}"]
error_exit_codes = [2]
stderr_is_error = true
"#,
    ))
    .expect("error manifest");
    let handle = BackendHandle::spawn_manifest(
        &manifest,
        Some(&dir.path),
        None,
        dir.path.join("plot"),
        Arc::new(|| {}),
    )
    .expect("spawn error oneshot");
    let listed = submit_and_wait(&handle, 1, "listed");
    assert!(!listed.ok);
    assert_eq!(
        listed.error.as_ref().map(|e| e.kind.as_str()),
        Some("EvaluationError")
    );
    assert_eq!(
        listed.error.as_ref().map(|e| e.message.as_str()),
        Some("bad syntax")
    );
    assert_eq!(listed.stderr, "bad syntax\n");

    let other = submit_and_wait(&handle, 2, "other");
    assert!(!other.ok);
    assert_eq!(
        other.error.as_ref().map(|e| e.kind.as_str()),
        Some("ProcessError")
    );
    let message = &other.error.as_ref().expect("error").message;
    assert!(message.contains("exited with status 7"), "{message}");
    assert!(message.contains("tool broke"), "{message}");

    let stderr_error = submit_and_wait(&handle, 3, "stderr");
    assert!(!stderr_error.ok);
    assert_eq!(
        stderr_error.error.as_ref().map(|e| e.kind.as_str()),
        Some("StderrError")
    );
    assert_eq!(
        stderr_error.error.as_ref().map(|e| e.message.as_str()),
        Some("warning only")
    );
    assert_eq!(stderr_error.stdout, "answer 4\n");
    handle.shutdown();

    let lenient = load_manifest(&oneshot_manifest_toml(
        "toy_oneshot_lenient",
        "mode = \"direct\"\n",
        r#"external_script = "worker.sh"
input = "arg"
args_template = ["--eval", "{input}"]
error_exit_codes = [2]
stderr_is_error = false
"#,
    ))
    .expect("lenient manifest");
    let handle = BackendHandle::spawn_manifest(
        &lenient,
        Some(&dir.path),
        None,
        dir.path.join("plot"),
        Arc::new(|| {}),
    )
    .expect("spawn lenient oneshot");
    let ok = submit_and_wait(&handle, 4, "stderr");
    assert!(ok.ok, "{ok:?}");
    assert_eq!(ok.text.as_deref(), Some("answer 4"));
    assert_eq!(ok.stderr, "warning only\n");
    handle.shutdown();

    let spawn_missing = load_manifest(&oneshot_manifest_toml(
        "toy_oneshot_spawn_missing",
        "mode = \"direct\"\n",
        r#"command = ["/nonexistent/localcas-oneshot-missing"]
input = "arg"
args_template = ["{input}"]
"#,
    ))
    .expect("spawn failure manifest");
    let handle = BackendHandle::spawn_manifest(
        &spawn_missing,
        Some(&dir.path),
        None,
        dir.path.join("plot"),
        Arc::new(|| {}),
    )
    .expect("compile spawn missing");
    let failed = submit_and_wait(&handle, 5, "1+1");
    assert!(!failed.ok);
    assert_eq!(
        failed.error.as_ref().map(|e| e.kind.as_str()),
        Some("SpawnError")
    );
    assert!(failed
        .error
        .as_ref()
        .expect("spawn error")
        .message
        .contains("failed to start Toy Oneshot worker with /nonexistent/localcas-oneshot-missing"));
    // A per-request spawn failure leaves the stateless backend ready for later requests.
    let failed_again = submit_and_wait(&handle, 6, "2+2");
    assert!(!failed_again.ok);
    handle.shutdown();
}

#[test]
fn oneshot_cli_timeout_and_cancel_kill_process_and_stay_usable() {
    let dir = TempDir::new("oneshot-timeout");
    let meta = dir.path.join("meta");
    std::fs::create_dir_all(&meta).expect("create meta");
    let script = dir.path.join("worker.sh");
    write_executable(
        &script,
        &format!(
            r#"#!/bin/sh
case "$2" in
  sleep_timeout) exec sleep 10 ;;
  sleep_cancel) echo $$ > '{meta}/pid.txt'; exec sleep 10 ;;
  *) echo "alive:$2" ;;
esac
"#,
            meta = meta.display()
        ),
    );
    let manifest = load_manifest(&oneshot_manifest_toml(
        "toy_oneshot_timeout",
        "mode = \"direct\"\n",
        &format!(
            r#"external_script = "worker.sh"
input = "arg"
args_template = ["--eval", "{{input}}"]
timeout_secs = 1

[worker.env]
TOY_META = "{}"
"#,
            meta.display()
        ),
    ))
    .expect("timeout manifest");
    let handle = BackendHandle::spawn_manifest(
        &manifest,
        Some(&dir.path),
        None,
        dir.path.join("plot"),
        Arc::new(|| {}),
    )
    .expect("spawn timeout oneshot");
    let started = Instant::now();
    handle.submit(request(1, EvalKind::Expression, "sleep_timeout", None));
    let timed_out = match wait_for_event(&handle, "timeout completed", |event| {
        matches!(event, BackendEvent::Completed { id: 1, .. })
    }) {
        BackendEvent::Completed { outcome, .. } => outcome.expect("timeout result"),
        _ => unreachable!(),
    };
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(!timed_out.ok);
    assert_eq!(
        timed_out.error.as_ref().map(|e| e.kind.as_str()),
        Some("Timeout")
    );
    assert!(timed_out
        .error
        .as_ref()
        .expect("timeout error")
        .message
        .contains("timed out after 1 s"));

    let alive = submit_and_wait(&handle, 2, "next");
    assert!(alive.ok, "{alive:?}");
    assert_eq!(alive.text.as_deref(), Some("alive:next"));

    handle.submit(request(3, EvalKind::Expression, "sleep_cancel", None));
    wait_for_event(&handle, "started cancel", |event| {
        matches!(event, BackendEvent::Started { id: 3 })
    });
    let deadline = Instant::now() + Duration::from_secs(2);
    while !meta.join("pid.txt").exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    let pid = std::fs::read_to_string(meta.join("pid.txt"))
        .expect("pid file")
        .trim()
        .to_string();
    handle.cancel(3);
    wait_for_event(&handle, "cancelled", |event| {
        matches!(event, BackendEvent::Cancelled { id: 3 })
    });
    let alive = submit_and_wait(&handle, 4, "after_cancel");
    assert!(alive.ok, "{alive:?}");
    assert_eq!(alive.text.as_deref(), Some("alive:after_cancel"));
    let deadline = Instant::now() + Duration::from_secs(2);
    while Command::new("kill")
        .args(["-0", &pid])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
        && Instant::now() < deadline
    {
        std::thread::sleep(Duration::from_millis(10));
    }
    let still_alive = Command::new("kill")
        .args(["-0", &pid])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    assert!(!still_alive, "cancelled child process {pid} must be killed");
    handle.shutdown();
}

#[test]
fn oneshot_cli_large_stdin_to_non_reading_child_times_out_cancels_and_cleans_up() {
    let dir = TempDir::new("oneshot-large-stdin");
    let meta = dir.path.join("meta");
    std::fs::create_dir_all(&meta).expect("create meta");
    let script = dir.path.join("worker.sh");
    write_executable(
        &script,
        r#"#!/bin/sh
if [ -f "$TOY_META/sleep_mode" ]; then
  rm -f "$TOY_META/sleep_mode"
  printf '%s\n' "$2" > "$TOY_META/prelude_path.txt"
  printf '%s\n' "$$" > "$TOY_META/pid.txt"
  exec sleep 10
fi
cat > /dev/null
printf 'alive\n'
"#,
    );
    let manifest = load_manifest(&oneshot_manifest_toml(
        "toy_oneshot_large_stdin",
        "mode = \"direct\"\n",
        &format!(
            r#"external_script = "worker.sh"
input = "stdin"
prelude = ["ignored = 1"]
prelude_args = ["--prelude", "{{prelude_file}}"]
timeout_secs = 1

[worker.env]
TOY_META = "{}"
"#,
            meta.display()
        ),
    ))
    .expect("large stdin manifest");
    let handle = BackendHandle::spawn_manifest(
        &manifest,
        Some(&dir.path),
        None,
        dir.path.join("plot"),
        Arc::new(|| {}),
    )
    .expect("spawn large stdin oneshot");
    wait_ready(&handle, "Toy Oneshot (oneshot)");
    let large_input = "a".repeat(512 * 1024);

    let wait_for_file = |path: &Path| {
        let deadline = Instant::now() + Duration::from_secs(3);
        while !path.exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(path.exists(), "timed out waiting for {}", path.display());
    };
    let wait_process_gone = |pid: &str| {
        let deadline = Instant::now() + Duration::from_secs(2);
        while process_alive(pid) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!process_alive(pid), "child process {pid} must be killed");
    };

    // Timeout: child never reads stdin, so a synchronous write would block
    // before the timeout/cancel monitor and leak child + prelude temp file.
    std::fs::write(meta.join("sleep_mode"), "1").expect("enable sleep mode");
    let started = Instant::now();
    handle.submit(request(1, EvalKind::Expression, &large_input, None));
    let timed_out = match wait_for_event(&handle, "large stdin timeout completed", |event| {
        matches!(event, BackendEvent::Completed { id: 1, .. })
    }) {
        BackendEvent::Completed { outcome, .. } => outcome.expect("timeout result"),
        _ => unreachable!(),
    };
    assert!(
        started.elapsed() < Duration::from_secs(4),
        "large stdin timeout took {:?}",
        started.elapsed()
    );
    assert!(!timed_out.ok);
    assert_eq!(
        timed_out.error.as_ref().map(|error| error.kind.as_str()),
        Some("Timeout")
    );
    let timeout_pid = std::fs::read_to_string(meta.join("pid.txt"))
        .expect("timeout pid")
        .trim()
        .to_string();
    let timeout_prelude = std::fs::read_to_string(meta.join("prelude_path.txt"))
        .expect("timeout prelude path")
        .trim()
        .to_string();
    wait_process_gone(&timeout_pid);
    assert!(
        !Path::new(&timeout_prelude).exists(),
        "timeout must clean prelude file {timeout_prelude}"
    );
    assert!(
        !Path::new(&timeout_prelude)
            .parent()
            .expect("prelude parent")
            .exists(),
        "timeout must clean prelude temp directory"
    );
    let alive = submit_and_wait(&handle, 2, "next");
    assert!(alive.ok, "{alive:?}");
    assert_eq!(alive.text.as_deref(), Some("alive"));

    // Cancel: same blocked-stdin shape must kill the child promptly, clean up
    // the temp prelude, and stay ready for the next request.
    std::fs::write(meta.join("sleep_mode"), "1").expect("enable sleep mode again");
    let _ = std::fs::remove_file(meta.join("pid.txt"));
    let _ = std::fs::remove_file(meta.join("prelude_path.txt"));
    handle.submit(request(3, EvalKind::Expression, &large_input, None));
    wait_for_file(&meta.join("pid.txt"));
    let cancel_pid = std::fs::read_to_string(meta.join("pid.txt"))
        .expect("cancel pid")
        .trim()
        .to_string();
    let cancel_prelude = std::fs::read_to_string(meta.join("prelude_path.txt"))
        .expect("cancel prelude path")
        .trim()
        .to_string();
    let cancel_started = Instant::now();
    handle.cancel(3);
    wait_for_event(&handle, "large stdin cancelled", |event| {
        matches!(event, BackendEvent::Cancelled { id: 3 })
    });
    assert!(
        cancel_started.elapsed() < Duration::from_secs(2),
        "cancel took {:?}",
        cancel_started.elapsed()
    );
    wait_process_gone(&cancel_pid);
    let deadline = Instant::now() + Duration::from_secs(2);
    while Path::new(&cancel_prelude).exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        !Path::new(&cancel_prelude).exists(),
        "cancel must clean prelude file {cancel_prelude}"
    );
    let alive_after_cancel = submit_and_wait(&handle, 4, "after_cancel");
    assert!(alive_after_cancel.ok, "{alive_after_cancel:?}");
    assert_eq!(alive_after_cancel.text.as_deref(), Some("alive"));
    handle.shutdown();
}

#[test]
fn direct_discovery_target_regex_timeout_startup_errors_and_env_binding() {
    let dir = TempDir::new("direct-target");
    let target = dir.path.join("target.sh");
    write_executable(
        &target,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then\n  printf 'banner\\nToyTool 3.4.5 (release)\\n'\n  exit 0\nfi\nexit 1\n",
    );
    let worker = dir.path.join("worker.sh");
    write_executable(
        &worker,
        "#!/bin/sh\nprintf 'path=%s version=%s\\n' \"$LOCALCAS_TOY_DIRECT_PATH\" \"$LOCALCAS_TOY_DIRECT_VERSION\"\n",
    );
    let discovery = r#"mode = "direct"

[discovery.target]
program_candidates = ["/nonexistent/localcas-toy-target"]
version_args = ["--version"]
version_regex = "ToyTool ([0-9]+\\.[0-9]+\\.[0-9]+)"
version_source = "stdout"
program_env = "LOCALCAS_TOY_DIRECT_PATH"
version_env = "LOCALCAS_TOY_DIRECT_VERSION"
missing_error = "missing target: {failures}"
startup_error = "startup failed for {path}: {err}"
probe_timeout_secs = 2
"#;
    let manifest = load_manifest(&oneshot_manifest_toml(
        "toy_oneshot_target",
        discovery,
        "external_script = \"worker.sh\"\ninput = \"stdin\"\n",
    ))
    .expect("direct target manifest");
    let handle = BackendHandle::spawn_manifest(
        &manifest,
        Some(&dir.path),
        Some(target.display().to_string()),
        dir.path.join("plot"),
        Arc::new(|| {}),
    )
    .expect("spawn direct target oneshot");
    wait_ready(&handle, "Toy Oneshot (oneshot)");
    let result = submit_and_wait(&handle, 1, "2+2");
    assert!(result.ok, "{result:?}");
    assert_eq!(
        result.text.as_deref(),
        Some(format!("path={} version=Toy Oneshot 3.4.5", target.display()).as_str())
    );
    handle.shutdown();

    let missing = discover_manifest(&manifest, None).expect_err("missing target");
    assert!(missing.starts_with("missing target:"), "{missing}");
    assert!(
        missing.contains("/nonexistent/localcas-toy-target"),
        "{missing}"
    );
    let invalid_override = discover_manifest(&manifest, Some("/nonexistent/localcas-override"))
        .expect_err("bad override");
    assert!(
        invalid_override.contains("/nonexistent/localcas-override"),
        "{invalid_override}"
    );

    let bad_output = dir.path.join("bad-output.sh");
    write_executable(&bad_output, "#!/bin/sh\necho 'no version here'\nexit 0\n");
    let err = discover_manifest(&manifest, Some(&bad_output.display().to_string()))
        .expect_err("bad version output");
    assert!(err.contains("unexpected"), "{err}");

    let slow = dir.path.join("slow.sh");
    write_executable(
        &slow,
        "#!/bin/sh\necho starting\nif command -v setsid >/dev/null 2>&1; then\n  setsid sh -c 'exec sleep 4' &\nfi\nsleep 5\necho 'ToyTool 1.0.0'\n",
    );
    let slow_discovery = r#"mode = "direct"

[discovery.target]
program_candidates = ["/nonexistent/slow"]
version_args = ["--version"]
version_marker = "ToyTool"
missing_error = "missing: {failures}"
probe_timeout_secs = 1
"#;
    let slow_manifest = load_manifest(&oneshot_manifest_toml(
        "toy_oneshot_target_slow",
        slow_discovery,
        "external_script = \"worker.sh\"\ninput = \"stdin\"\n",
    ))
    .expect("slow target manifest");
    let start = Instant::now();
    let err = discover_manifest(&slow_manifest, Some(&slow.display().to_string()))
        .expect_err("probe timeout");
    assert!(start.elapsed() < Duration::from_secs(4));
    assert!(err.contains("timed out after 1s"), "{err}");

    let startup_discovery = r#"mode = "direct"

[discovery.target]
program_candidates = ["/nonexistent/localcas-toy-startup"]
version_args = ["--version"]
missing_error = "missing: {failures}"
startup_error = "startup failed for {path}: {err}"
"#;
    let startup_manifest = load_manifest(&oneshot_manifest_toml(
        "toy_oneshot_target_startup",
        startup_discovery,
        "external_script = \"worker.sh\"\ninput = \"stdin\"\n",
    ))
    .expect("startup target manifest");
    let target_meta = startup_manifest.discovery.target.as_ref().expect("target");
    let err = discover_manifest_target(target_meta, "Toy Oneshot", None)
        .expect_err("startup error template");
    assert!(err.starts_with("missing:"), "{err}");
    assert!(
        err.contains("startup failed for /nonexistent/localcas-toy-startup"),
        "{err}"
    );
}

#[test]
fn oneshot_cli_command_argv_is_never_evaluated_by_a_shell() {
    let dir = TempDir::new("oneshot-noshell");
    let marker = dir.path.join("shell-injection-marker");
    let manifest = load_manifest(&oneshot_manifest_toml(
        "toy_oneshot_noshell",
        "mode = \"direct\"\n",
        r#"command = ["/bin/echo"]
input = "arg"
args_template = ["{input}"]
"#,
    ))
    .expect("noshell manifest");
    let handle = BackendHandle::spawn_manifest(
        &manifest,
        Some(&dir.path),
        None,
        dir.path.join("plot"),
        Arc::new(|| {}),
    )
    .expect("spawn noshell");
    let injection = format!("$(touch {}) ; touch {}", marker.display(), marker.display());
    let result = submit_and_wait(&handle, 1, &injection);
    assert!(result.ok, "{result:?}");
    assert_eq!(result.text.as_deref(), Some(injection.as_str()));
    assert!(
        !marker.exists(),
        "command argv must not be interpreted by a shell"
    );
    handle.shutdown();

    // Runtime working_dir confinement rejects symlink escapes.
    #[cfg(unix)]
    {
        let outside = TempDir::new("oneshot-work-outside");
        std::os::unix::fs::symlink(&outside.path, dir.path.join("escape"))
            .expect("symlink working dir");
        let escape_manifest = load_manifest(&oneshot_manifest_toml(
            "toy_oneshot_work_escape",
            "mode = \"direct\"\n",
            "command = [\"/bin/echo\"]\ninput = \"arg\"\nargs_template = [\"{input}\"]\nworking_dir = \"escape\"\n",
        ))
        .expect("escape manifest");
        let err = manifest_runtime_spec(&escape_manifest, Some(&dir.path))
            .expect_err("symlink working_dir escape rejected");
        assert!(err.contains("escapes the manifest directory"), "{err}");
    }
}

#[test]
fn probe_manifest_builtin_shapes_use_fake_executables_only() {
    let dir = TempDir::new("probe-builtins");
    let fake_python = dir.path.join("fake python.sh");
    write_executable(&fake_python, "#!/bin/sh\nexit 0\n");
    let fake_python_path = fake_python.display().to_string();

    let maxima_target = dir.path.join("fake-maxima.sh");
    write_executable(
        &maxima_target,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then printf 'Maxima 5.50.0\\n'; exit 0; fi\nexit 1\n",
    );
    let qalculate_target = dir.path.join("fake-qalc.sh");
    write_executable(
        &qalculate_target,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then printf 'Qalculate! 5.3.1\\n'; exit 0; fi\nexit 1\n",
    );
    let pari_target = dir.path.join("fake-gp.sh");
    write_executable(
        &pari_target,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then printf 'GP/PARI CALCULATOR Version 2.15.4\\n' >&2; exit 0; fi\nexit 1\n",
    );
    let octave_target = dir.path.join("fake-octave-cli.sh");
    write_executable(
        &octave_target,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then printf 'GNU Octave (x86_64-pc-linux-gnu) version 11.3.0\\n'; exit 0; fi\nexit 1\n",
    );
    let julia_target = dir.path.join("fake-julia.sh");
    write_executable(
        &julia_target,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then printf 'julia version 1.12.3\\n'; exit 0; fi\nexit 1\n",
    );

    let manifests = crate::cas::manifest::builtin_manifests().expect("builtins");
    assert_eq!(manifests.len(), 7);
    for manifest in &manifests {
        let id = manifest.backend_id().expect("builtin id");
        match id {
            BackendId::Sage | BackendId::SymPy => {
                assert_eq!(manifest.discovery.mode, DiscoveryMode::PythonProbe);
                assert!(manifest.discovery.target.is_none());
                let probe = probe_manifest(manifest, Some(&fake_python_path))
                    .unwrap_or_else(|err| panic!("{}: {err}", id.as_str()));
                assert_eq!(probe.version, None, "{}", id.as_str());
                let detail = probe.detail.expect("python detail");
                assert!(detail.contains("Python 3 available"), "{detail}");
                assert!(detail.contains(&fake_python_path), "{detail}");
            }
            BackendId::Maxima | BackendId::Qalculate | BackendId::PariGp => {
                assert_eq!(manifest.discovery.mode, DiscoveryMode::PythonProbe);
                assert!(manifest.discovery.target.is_some(), "{}", id.as_str());
                let mut local = manifest.clone();
                local.discovery.candidates = vec![crate::cas::manifest::ManifestCandidate {
                    program: fake_python_path.clone(),
                    args: Vec::new(),
                }];
                let (target, expected) = match id {
                    BackendId::Maxima => (&maxima_target, "Maxima 5.50.0"),
                    BackendId::Qalculate => (&qalculate_target, "Qalculate! 5.3.1"),
                    BackendId::PariGp => (&pari_target, "PARI/GP 2.15.4"),
                    _ => unreachable!(),
                };
                let target_path = target.display().to_string();
                let probe = probe_manifest(&local, Some(&target_path))
                    .unwrap_or_else(|err| panic!("{}: {err}", id.as_str()));
                assert_eq!(probe.version.as_deref(), Some(expected), "{}", id.as_str());
                let detail = probe.detail.expect("target detail");
                assert!(detail.contains("Python 3 available"), "{detail}");
                assert!(detail.contains(&fake_python_path), "{detail}");
                assert!(detail.contains(&target_path), "{detail}");
            }
            BackendId::Custom("octave") => {
                assert_eq!(manifest.discovery.mode, DiscoveryMode::PythonProbe);
                assert!(manifest.discovery.target.is_some(), "{}", id.as_str());
                let mut local = manifest.clone();
                local.discovery.candidates = vec![crate::cas::manifest::ManifestCandidate {
                    program: fake_python_path.clone(),
                    args: Vec::new(),
                }];
                let target_path = octave_target.display().to_string();
                let probe = probe_manifest(&local, Some(&target_path))
                    .unwrap_or_else(|err| panic!("{}: {err}", id.as_str()));
                assert_eq!(
                    probe.version.as_deref(),
                    Some("GNU Octave 11.3.0"),
                    "{}",
                    id.as_str()
                );
                let detail = probe.detail.expect("target detail");
                assert!(detail.contains("Python 3 available"), "{detail}");
                assert!(detail.contains(&fake_python_path), "{detail}");
                assert!(detail.contains(&target_path), "{detail}");
                assert!(detail.contains("GNU Octave 11.3.0"), "{detail}");
            }
            BackendId::Custom("julia") => {
                assert_eq!(manifest.discovery.mode, DiscoveryMode::PythonProbe);
                assert!(manifest.discovery.target.is_some(), "{}", id.as_str());
                let mut local = manifest.clone();
                local.discovery.candidates = vec![crate::cas::manifest::ManifestCandidate {
                    program: fake_python_path.clone(),
                    args: Vec::new(),
                }];
                let target_path = julia_target.display().to_string();
                let probe = probe_manifest(&local, Some(&target_path))
                    .unwrap_or_else(|err| panic!("{}: {err}", id.as_str()));
                assert_eq!(
                    probe.version.as_deref(),
                    Some("Julia 1.12.3"),
                    "{}",
                    id.as_str()
                );
                let detail = probe.detail.expect("target detail");
                assert!(detail.contains("Python 3 available"), "{detail}");
                assert!(detail.contains(&fake_python_path), "{detail}");
                assert!(detail.contains(&target_path), "{detail}");
                assert!(detail.contains("Julia 1.12.3"), "{detail}");
            }
            BackendId::Custom(_) => panic!("unexpected custom builtin id"),
        }
    }
}

#[test]
fn probe_manifest_python_probe_without_target_reports_available_or_missing() {
    let dir = TempDir::new("probe-python-no-target");
    let fake_python = dir.path.join("fake-python.sh");
    write_executable(&fake_python, "#!/bin/sh\nexit 0\n");
    let fake_python_path = fake_python.display().to_string();
    let env_var = unique_override_env("PROBE_PYTHON");
    let toml = base_manifest_toml(
        "toy_probe_python",
        "Toy Python Probe",
        &python_probe_discovery("/nonexistent/default-python"),
        "embedded_script = \"worker.py\"",
        5,
        "[]",
        "",
    )
    .replace(
        "override_env = \"\"",
        &format!("override_env = \"{env_var}\""),
    );
    let manifest = load_manifest(&toml).expect("python probe manifest");

    let explicit = probe_manifest(&manifest, Some(&fake_python_path)).expect("explicit python");
    assert_eq!(explicit.version, None);
    let detail = explicit.detail.expect("python detail");
    assert!(detail.contains("Python 3 available"), "{detail}");
    assert!(detail.contains(&fake_python_path), "{detail}");

    std::env::set_var(&env_var, &fake_python_path);
    let via_env = probe_manifest(&manifest, None).expect("env python");
    std::env::remove_var(&env_var);
    assert_eq!(via_env.version, None);
    let detail = via_env.detail.expect("env python detail");
    assert!(detail.contains(&fake_python_path), "{detail}");

    let missing = probe_manifest(&manifest, Some("/nonexistent/localcas-toy-python"))
        .expect_err("missing python must fail");
    assert!(missing.starts_with("missing toy interpreter:"), "{missing}");
    assert!(
        missing.contains("/nonexistent/localcas-toy-python"),
        "{missing}"
    );
    assert!(missing.contains("/nonexistent/default-python"), "{missing}");

    let failing = dir.path.join("failing-python.sh");
    write_executable(&failing, "#!/bin/sh\necho 'toy boom' >&2\nexit 7\n");
    let err = probe_manifest(&manifest, Some(&failing.display().to_string()))
        .expect_err("failing python must fail");
    assert!(err.starts_with("missing toy interpreter:"), "{err}");
    assert!(err.contains("probe exited with"), "{err}");
    assert!(err.contains("toy boom"), "{err}");
}

#[test]
fn probe_manifest_custom_python_probe_target_override_precedence_and_errors() {
    let dir = TempDir::new("probe-python-target");
    let target = dir.path.join("fake-target.sh");
    write_executable(
        &target,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then printf 'ToyTool 1.2.3 (test)\\n'; exit 0; fi\nexit 1\n",
    );
    let env_var = format!(
        "LOCALCAS_PROBE_TARGET_{}_{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::Relaxed)
    );
    let manifest = target_test_manifest(&dir.path, "stdout", &env_var);
    let target_path = target.display().to_string();

    // Override wins over a broken env target.
    std::env::set_var(&env_var, "/nonexistent/env-target");
    let probe = probe_manifest(&manifest, Some(&target_path)).expect("explicit target");
    assert_eq!(probe.version.as_deref(), Some("ToyTool 1.2.3"));
    let detail = probe.detail.expect("target detail");
    assert!(detail.contains("ToyTool"), "{detail}");
    assert!(detail.contains(&target_path), "{detail}");
    assert!(detail.contains("fake-python.sh"), "{detail}");

    // Env target applies when no explicit override is passed.
    std::env::set_var(&env_var, &target_path);
    let via_env = probe_manifest(&manifest, None).expect("env target");
    std::env::remove_var(&env_var);
    assert_eq!(via_env.version.as_deref(), Some("ToyTool 1.2.3"));
    assert!(via_env
        .detail
        .expect("env target detail")
        .contains(&target_path));

    let missing = probe_manifest(&manifest, None).expect_err("missing target");
    assert!(
        missing.starts_with("no ToyTool executable found; tried:"),
        "{missing}"
    );
    assert!(missing.contains("/nonexistent/toy-target"), "{missing}");

    let invalid = probe_manifest(&manifest, Some("/nonexistent/localcas-toy-target-override"))
        .expect_err("invalid target override");
    assert!(
        invalid.starts_with(
            "failed to find a ToyTool interpreter at `/nonexistent/localcas-toy-target-override`"
        ),
        "{invalid}"
    );
    assert!(
        invalid.contains("Settings (ToyTool executable)"),
        "{invalid}"
    );
}

#[test]
fn probe_manifest_direct_target_and_no_target_shapes() {
    let dir = TempDir::new("probe-direct");
    let target = dir.path.join("toy-target.sh");
    write_executable(
        &target,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then printf 'ToyTool 3.4.5 (release)\\n'; exit 0; fi\nexit 1\n",
    );
    let env_var = unique_override_env("PROBE_DIRECT");
    let discovery = format!(
        "{}\n{}",
        direct_discovery(),
        target_validation_block(&env_var)
    );
    let manifest = load_manifest(&base_manifest_toml(
        "toy_probe_direct",
        "Toy Direct",
        &discovery,
        "external_script = \"worker.sh\"",
        5,
        "[]",
        "",
    ))
    .expect("direct target manifest");
    let target_path = target.display().to_string();

    std::env::set_var(&env_var, "/nonexistent/env-direct-target");
    let explicit = probe_manifest(&manifest, Some(&target_path)).expect("explicit direct target");
    assert_eq!(explicit.version.as_deref(), Some("Toy Direct 3.4.5"));
    let detail = explicit.detail.expect("direct detail");
    assert!(detail.contains("Toy Direct target"), "{detail}");
    assert!(detail.contains(&target_path), "{detail}");

    std::env::set_var(&env_var, &target_path);
    let via_env = probe_manifest(&manifest, None).expect("env direct target");
    std::env::remove_var(&env_var);
    assert_eq!(via_env.version.as_deref(), Some("Toy Direct 3.4.5"));
    assert!(via_env
        .detail
        .expect("env direct detail")
        .contains(&target_path));

    let missing = probe_manifest(&manifest, None).expect_err("missing direct target");
    assert!(missing.starts_with("no ToyTool target:"), "{missing}");
    let invalid = probe_manifest(&manifest, Some("/nonexistent/localcas-direct-override"))
        .expect_err("invalid direct override");
    assert!(
        invalid.starts_with("bad ToyTool override `/nonexistent/localcas-direct-override`:"),
        "{invalid}"
    );

    let bad_output = dir.path.join("bad-output.sh");
    write_executable(
        &bad_output,
        "#!/bin/sh\nprintf 'no version here\\n'\nexit 0\n",
    );
    let bad = probe_manifest(&manifest, Some(&bad_output.display().to_string()))
        .expect_err("bad direct version output");
    assert!(bad.starts_with("bad ToyTool override"), "{bad}");
    assert!(bad.contains("unexpected"), "{bad}");
    assert!(bad.contains("no version here"), "{bad}");

    let failing = dir.path.join("failing-target.sh");
    write_executable(&failing, "#!/bin/sh\necho 'boom' >&2\nexit 3\n");
    let nonzero = probe_manifest(&manifest, Some(&failing.display().to_string()))
        .expect_err("nonzero direct target");
    assert!(nonzero.starts_with("bad ToyTool override"), "{nonzero}");
    assert!(nonzero.contains("exited with"), "{nonzero}");
    assert!(nonzero.contains("boom"), "{nonzero}");

    let no_target = load_manifest(&base_manifest_toml(
        "toy_probe_none",
        "Toy None",
        &direct_discovery(),
        "external_script = \"worker.sh\"",
        5,
        "[]",
        "",
    ))
    .expect("direct no-target manifest");
    let probe = probe_manifest(&no_target, None).expect("direct no target");
    assert_eq!(probe.version, None);
    assert_eq!(probe.detail.as_deref(), Some("No discovery probe declared"));
    let with_override = probe_manifest(&no_target, Some("/nonexistent/ignored"))
        .expect("direct no target ignores override");
    assert_eq!(with_override, probe);
}

#[test]
fn probe_manifest_python_probe_timeout_kills_hanging_script() {
    let dir = TempDir::new("probe-python-timeout");
    let fake_python = dir.path.join("slow-python.sh");
    let pid_file = dir.path.join("python.pid");
    write_executable(
        &fake_python,
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$$\" > '{}'\nsleep 30\n",
            pid_file.display()
        ),
    );
    let manifest = load_manifest(&base_manifest_toml(
        "toy_probe_timeout",
        "Toy Probe Timeout",
        &python_probe_discovery("/nonexistent/default-python"),
        "embedded_script = \"worker.py\"",
        5,
        "[]",
        "",
    ))
    .expect("timeout manifest");
    let start = Instant::now();
    let err = probe_manifest_with_timeout(
        &manifest,
        Some(&fake_python.display().to_string()),
        Duration::from_millis(150),
    )
    .expect_err("hanging python probe must time out");
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "python probe timeout was not bounded: {:?}",
        start.elapsed()
    );
    assert!(err.contains("missing toy interpreter:"), "{err}");
    assert!(err.contains("timed out after"), "{err}");
    let pid = std::fs::read_to_string(&pid_file)
        .expect("hanging script wrote pid")
        .trim()
        .to_string();
    assert!(!pid.is_empty());
    let deadline = Instant::now() + Duration::from_secs(1);
    while process_alive(&pid) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        !process_alive(&pid),
        "timed-out python probe process {pid} must be killed and reaped"
    );
}

#[test]
fn probe_manifest_never_interprets_shell_metacharacters() {
    let dir = TempDir::new("probe-noshell");
    let marker = dir.path.join("shell-marker");
    let fake_python = dir.path.join("fake-python.sh");
    let args_log = dir.path.join("probe-args.log");
    write_executable(
        &fake_python,
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\nexit 0\n",
            args_log.display()
        ),
    );
    let probe_code = format!(
        "import toy; touch {} ; $(touch {})",
        marker.display(),
        marker.display()
    );
    let mut manifest = load_manifest(&base_manifest_toml(
        "toy_probe_noshell",
        "Toy Probe NoShell",
        &python_probe_discovery("/nonexistent/default-python"),
        "embedded_script = \"worker.py\"",
        5,
        "[]",
        "",
    ))
    .expect("noshell python manifest");
    manifest.discovery.probe = Some(probe_code.clone());

    probe_manifest(&manifest, Some(&fake_python.display().to_string()))
        .expect("fake python probe succeeds");
    let args = std::fs::read_to_string(&args_log).expect("probe args log");
    assert_eq!(args, format!("-c\n{probe_code}\n"));
    assert!(
        !marker.exists(),
        "probe code must be passed as one argv element, never through a shell"
    );

    // Executable paths with shell metacharacters go through argv only too.
    let weird_target = dir.path.join("toy; touch shell-marker-weird.sh");
    write_executable(
        &weird_target,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then printf 'ToyTool 4.5.6\\n'; exit 0; fi\nexit 1\n",
    );
    let env_var = unique_override_env("PROBE_NOSHELL");
    let discovery = format!(
        "{}\n{}",
        direct_discovery(),
        target_validation_block(&env_var)
    );
    let direct = load_manifest(&base_manifest_toml(
        "toy_probe_noshell_target",
        "Toy NoShell Target",
        &discovery,
        "external_script = \"worker.sh\"",
        5,
        "[]",
        "",
    ))
    .expect("noshell direct manifest");
    let probe = probe_manifest(&direct, Some(&weird_target.display().to_string()))
        .expect("metacharacter executable path runs via argv");
    assert_eq!(probe.version.as_deref(), Some("Toy NoShell Target 4.5.6"));
    assert!(!Path::new("shell-marker-weird.sh").exists());

    let marker_name = format!(
        "localcas-probe-injection-{}-{}.sh",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::Relaxed)
    );
    let bad_override = format!("/nonexistent/toy $(touch {marker_name}) ; touch {marker_name}");
    let _ = probe_manifest(&direct, Some(&bad_override)).expect_err("missing executable fails");
    let existed = Path::new(&marker_name).exists();
    let _ = std::fs::remove_file(&marker_name);
    assert!(
        !existed,
        "executable path must never be evaluated by a shell"
    );
}

#[test]
fn octave_manifest_runtime_fake_executable_handshakes_constants_and_replays() {
    if !python3_available() {
        return;
    }
    let dir = TempDir::new("octave-runtime");
    let log = dir.path.join("fake-octave.log");
    let fake_octave = dir.path.join("fake-octave.py");
    write_executable(&fake_octave, &fake_octave_runtime_script(&log));
    let manifest =
        load_manifest(crate::cas::manifest::OCTAVE_MANIFEST_TOML).expect("octave manifest");
    let handle = BackendHandle::spawn_manifest(
        &manifest,
        None,
        Some(fake_octave.display().to_string()),
        dir.path.join("plot"),
        Arc::new(|| {}),
    )
    .expect("spawn GNU Octave manifest worker");
    assert_eq!(handle.id(), BackendId::custom("octave").expect("octave id"));
    assert_eq!(
        handle.descriptor().display_name,
        "GNU Octave",
        "manifest descriptor display name"
    );
    wait_for_event(&handle, "Status(Starting)", |event| {
        matches!(event, BackendEvent::Status(BackendStatus::Starting))
    });
    wait_ready(&handle, "GNU Octave 11.3.0");
    match wait_for_event(&handle, "ConstantsLoaded", |event| {
        matches!(event, BackendEvent::ConstantsLoaded { .. })
    }) {
        BackendEvent::ConstantsLoaded { outcome } => {
            let catalog = outcome.expect("unavailable GNU Octave catalog is Ok");
            assert!(!catalog.available);
            assert!(catalog.entries.is_empty());
            assert_eq!(
                catalog.error.as_deref(),
                Some(
                    "Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants."
                )
            );
        }
        _ => unreachable!(),
    }

    handle.submit(request(1, EvalKind::Assignment, "1", Some("x")));
    wait_for_event(&handle, "Started 1", |event| {
        matches!(event, BackendEvent::Started { id: 1 })
    });
    match wait_for_event(&handle, "Completed 1", |event| {
        matches!(event, BackendEvent::Completed { id: 1, .. })
    }) {
        BackendEvent::Completed { outcome, .. } => {
            let result = outcome.expect("assignment result");
            assert!(result.ok, "{result:?}");
            assert_eq!(result.text.as_deref(), Some("x = 1"));
            assert_eq!(result.latex.as_deref(), Some("x = 1"));
        }
        _ => unreachable!(),
    }
    handle.submit(request(2, EvalKind::Expression, "x+1", None));
    wait_for_event(&handle, "Started 2", |event| {
        matches!(event, BackendEvent::Started { id: 2 })
    });
    match wait_for_event(&handle, "Completed 2", |event| {
        matches!(event, BackendEvent::Completed { id: 2, .. })
    }) {
        BackendEvent::Completed { outcome, .. } => {
            let result = outcome.expect("expression result");
            assert!(result.ok, "{result:?}");
            assert_eq!(result.text.as_deref(), Some("2"));
            assert_eq!(result.latex.as_deref(), Some("2"));
        }
        _ => unreachable!(),
    }

    for (id, kind, feature) in [
        (3_u64, EvalKind::Raw, "raw backend code"),
        (4, EvalKind::Plot, "plots"),
    ] {
        handle.submit(request(id, kind, "1+1", None));
        wait_for_event(
            &handle,
            &format!("Started {id}"),
            |event| matches!(event, BackendEvent::Started { id: got } if *got == id),
        );
        match wait_for_event(
            &handle,
            &format!("Completed {id}"),
            |event| matches!(event, BackendEvent::Completed { id: got, .. } if *got == id),
        ) {
            BackendEvent::Completed { outcome, .. } => {
                let result = outcome.expect("unsupported result");
                assert!(!result.ok);
                let error = result.error.expect("unsupported error");
                assert_eq!(error.kind, "UnsupportedCapability");
                assert!(error.message.contains(feature), "{}", error.message);
                assert!(error.message.contains("GNU Octave"), "{}", error.message);
                assert!(error.message.contains("SageMath"), "{}", error.message);
                assert!(error.message.contains("Settings"), "{}", error.message);
            }
            _ => unreachable!(),
        }
    }
    let log_text = std::fs::read_to_string(&log).expect("read fake octave log");
    assert!(
        !log_text.contains("CODE:1+1"),
        "raw/plot must be rejected before Octave evaluation:\n{log_text}"
    );

    // Cancelling a running evaluation kills and restarts the worker generation;
    // the new generation replays the successful assignment.
    handle.submit(request(5, EvalKind::Expression, "slow", None));
    wait_for_event(&handle, "Started 5", |event| {
        matches!(event, BackendEvent::Started { id: 5 })
    });
    handle.cancel(5);
    wait_for_event(&handle, "Cancelled 5", |event| {
        matches!(event, BackendEvent::Cancelled { id: 5 })
    });
    wait_for_event(&handle, "Status(Restarting)", |event| {
        matches!(event, BackendEvent::Status(BackendStatus::Restarting))
    });
    wait_ready(&handle, "GNU Octave 11.3.0");
    handle.submit(request(6, EvalKind::Expression, "x+1", None));
    wait_for_event(&handle, "Started 6", |event| {
        matches!(event, BackendEvent::Started { id: 6 })
    });
    match wait_for_event(&handle, "Completed 6", |event| {
        matches!(event, BackendEvent::Completed { id: 6, .. })
    }) {
        BackendEvent::Completed { outcome, .. } => {
            let result = outcome.expect("post-cancel result");
            assert!(result.ok, "{result:?}");
            assert_eq!(result.text.as_deref(), Some("2"));
        }
        _ => unreachable!(),
    }
    handle.shutdown();
    let log_text = std::fs::read_to_string(&log).expect("read fake octave log");
    assert!(
        log_text.matches("START:").count() >= 2,
        "expected restarted fake octave process:\n{log_text}"
    );
    assert!(
        log_text.matches("CODE:1\n").count() >= 2,
        "expected assignment replay after cancellation:\n{log_text}"
    );
    assert!(
        log_text.contains("START:--quiet --no-init-all --no-history --no-line-editing"),
        "unexpected octave argv:\n{log_text}"
    );
}

#[test]
fn octave_worker_timeout_death_and_replay_restart_without_real_octave() {
    if !python3_available() {
        return;
    }
    let dir = TempDir::new("octave-timeout");
    let log = dir.path.join("fake-octave.log");
    let fake_octave = dir.path.join("fake-octave.py");
    write_executable(&fake_octave, &fake_octave_runtime_script(&log));
    let worker_script =
        crate::cas::manifest::builtin_worker_script("src/cas/worker/octave_worker.py")
            .expect("octave embedded script")
            .to_string();
    std::fs::write(dir.path.join("worker.py"), worker_script).expect("write embedded copy");
    let source = crate::cas::manifest::OCTAVE_MANIFEST_TOML
        .replace(
            "embedded_script = \"src/cas/worker/octave_worker.py\"",
            "embedded_script = \"worker.py\"",
        )
        .replace(
            "[capabilities]",
            "[worker.env]\nLOCALCAS_OCTAVE_TIMEOUT_MS = \"150\"\n\n[capabilities]",
        );
    let manifest = load_manifest(&source).expect("modified octave manifest validates");
    let handle = BackendHandle::spawn_manifest(
        &manifest,
        Some(&dir.path),
        Some(fake_octave.display().to_string()),
        dir.path.join("plot"),
        Arc::new(|| {}),
    )
    .expect("spawn GNU Octave timeout worker");
    wait_ready(&handle, "GNU Octave 11.3.0");

    handle.submit(request(1, EvalKind::Assignment, "1", Some("x")));
    wait_for_event(&handle, "Started 1", |event| {
        matches!(event, BackendEvent::Started { id: 1 })
    });
    match wait_for_event(&handle, "Completed 1", |event| {
        matches!(event, BackendEvent::Completed { id: 1, .. })
    }) {
        BackendEvent::Completed { outcome, .. } => {
            let result = outcome.expect("assignment result");
            assert!(result.ok, "{result:?}");
            assert_eq!(result.text.as_deref(), Some("x = 1"));
        }
        _ => unreachable!(),
    }

    let started = Instant::now();
    handle.submit(request(2, EvalKind::Expression, "slow", None));
    wait_for_event(&handle, "Started 2", |event| {
        matches!(event, BackendEvent::Started { id: 2 })
    });
    match wait_for_event(&handle, "Completed 2", |event| {
        matches!(event, BackendEvent::Completed { id: 2, .. })
    }) {
        BackendEvent::Completed { outcome, .. } => {
            let result = outcome.expect("timeout result");
            assert!(!result.ok);
            let error = result.error.expect("timeout error");
            assert_eq!(error.kind, "Timeout");
            assert!(
                error
                    .message
                    .contains("GNU Octave error: evaluation timed out after 150 ms"),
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
        }
        _ => unreachable!(),
    }
    assert!(
        started.elapsed() < Duration::from_secs(4),
        "timeout took {:?}",
        started.elapsed()
    );
    handle.submit(request(3, EvalKind::Expression, "x+1", None));
    wait_for_event(&handle, "Started 3", |event| {
        matches!(event, BackendEvent::Started { id: 3 })
    });
    match wait_for_event(&handle, "Completed 3", |event| {
        matches!(event, BackendEvent::Completed { id: 3, .. })
    }) {
        BackendEvent::Completed { outcome, .. } => {
            let result = outcome.expect("post-timeout result");
            assert!(result.ok, "{result:?}");
            assert_eq!(result.text.as_deref(), Some("2"));
        }
        _ => unreachable!(),
    }

    // An unexpected fake-octave exit is also recovered with replay.
    handle.submit(request(4, EvalKind::Expression, "die", None));
    wait_for_event(&handle, "Started 4", |event| {
        matches!(event, BackendEvent::Started { id: 4 })
    });
    match wait_for_event(&handle, "Completed 4", |event| {
        matches!(event, BackendEvent::Completed { id: 4, .. })
    }) {
        BackendEvent::Completed { outcome, .. } => {
            let result = outcome.expect("unexpected-death result");
            assert!(!result.ok);
            let error = result.error.expect("unexpected-death error");
            assert_eq!(error.kind, "OctaveError");
            assert!(
                error.message.contains("GNU Octave error:"),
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
        }
        _ => unreachable!(),
    }
    handle.submit(request(5, EvalKind::Expression, "x+1", None));
    wait_for_event(&handle, "Started 5", |event| {
        matches!(event, BackendEvent::Started { id: 5 })
    });
    match wait_for_event(&handle, "Completed 5", |event| {
        matches!(event, BackendEvent::Completed { id: 5, .. })
    }) {
        BackendEvent::Completed { outcome, .. } => {
            let result = outcome.expect("post-death result");
            assert!(result.ok, "{result:?}");
            assert_eq!(result.text.as_deref(), Some("2"));
        }
        _ => unreachable!(),
    }
    handle.shutdown();
    let log_text = std::fs::read_to_string(&log).expect("read fake octave log");
    assert!(
        log_text.matches("START:").count() >= 3,
        "expected timeout and death restarts:\n{log_text}"
    );
    assert!(
        log_text.matches("CODE:1\n").count() >= 3,
        "expected assignment replay after timeout and death:\n{log_text}"
    );
}
