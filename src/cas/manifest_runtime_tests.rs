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
    let cases: [(&str, &str, &str, &str); 3] = [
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
    let cases = [
        (BackendId::Sage, plain.clone()),
        (BackendId::SymPy, plain.clone()),
        (BackendId::Maxima, plain.clone()),
        (BackendId::Qalculate, qalc),
        (BackendId::PariGp, pari),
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
fn direct_embedded_manifest_reports_backend_error_at_launch() {
    let dir = TempDir::new("direct-embedded");
    let toml = base_manifest_toml(
        "toy_direct_embedded",
        "Toy Direct Embedded CAS",
        &direct_discovery(),
        "embedded_script = \"worker.py\"",
        5,
        "[]",
        "",
    );
    std::fs::write(dir.path.join("worker.py"), "pass\n").expect("write embedded");
    let manifest = load_manifest(&toml).expect("direct embedded manifest validates");
    let handle = BackendHandle::spawn_manifest(
        &manifest,
        Some(&dir.path),
        None,
        dir.path.join("plot"),
        Arc::new(|| {}),
    )
    .expect("runtime compiles; launch reports error asynchronously");
    wait_for_event(&handle, "Status(Starting)", |event| {
        matches!(event, BackendEvent::Status(BackendStatus::Starting))
    });
    let event = wait_for_event(&handle, "launch error", |event| {
        matches!(event, BackendEvent::Status(BackendStatus::Error(_)))
    });
    match event {
        BackendEvent::Status(BackendStatus::Error(message)) => {
            assert!(message.contains("Toy Direct Embedded CAS"), "{message}");
            assert!(message.contains("python_probe"), "{message}");
        }
        _ => unreachable!(),
    }
    handle.shutdown();
}

#[test]
fn builtin_manifests_compile_into_runtime_specs() {
    let manifests = crate::cas::manifest::builtin_manifests().expect("builtins");
    assert_eq!(manifests.len(), 5);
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
