use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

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
            "localcas-cli-test-{label}-{}-{nanos}-{n}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create test temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

struct Sandbox {
    _work: TempDir,
    home: PathBuf,
    config: PathBuf,
    data: PathBuf,
    cache: PathBuf,
    tmp: PathBuf,
}

impl Sandbox {
    fn new(label: &str) -> Self {
        let work = TempDir::new(label);
        let home = work.path().join("home");
        let config = work.path().join("config");
        let data = work.path().join("data");
        let cache = work.path().join("cache");
        let tmp = work.path().join("tmp");
        fs::create_dir_all(&tmp).expect("create TMPDIR");
        Self {
            _work: work,
            home,
            config,
            data,
            cache,
            tmp,
        }
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_localcas"))
            .args(args)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("XDG_SESSION_TYPE")
            .env("HOME", &self.home)
            .env("XDG_CONFIG_HOME", &self.config)
            .env("XDG_DATA_HOME", &self.data)
            .env("XDG_CACHE_HOME", &self.cache)
            .env("TMPDIR", &self.tmp)
            .output()
            .expect("run localcas CLI")
    }

    fn assert_no_state_files(&self) {
        let config_app = self.config.join("localcas");
        for file in ["settings.json", "usage.json"] {
            assert!(
                !config_app.join(file).exists(),
                "CLI wrote forbidden config state {file}"
            );
        }
        assert!(
            !config_app.join("plot_data").exists(),
            "CLI wrote GUI plot data cache"
        );
        let data_app = self.data.join("localcas");
        assert!(
            !data_app.join("history.json").exists(),
            "CLI wrote GUI history"
        );
        let cache_app = self.cache.join("localcas");
        assert!(
            !cache_app.join("plots").exists(),
            "CLI created GUI plots directory"
        );
        let leftovers = fs::read_dir(&self.tmp)
            .expect("read TMPDIR")
            .map(|entry| entry.expect("tmp entry").file_name())
            .collect::<Vec<_>>();
        assert!(
            leftovers.is_empty(),
            "CLI left temporary plot dirs behind: {leftovers:?}"
        );
    }

    fn write_user_manifest(&self, id: &str, display: &str) {
        let manifests = self.config.join("localcas").join("manifests");
        fs::create_dir_all(&manifests).expect("create user manifests dir");
        fs::write(manifests.join("worker.sh"), "#!/bin/sh\nexit 1\n").expect("write worker script");
        make_executable(&manifests.join("worker.sh"));
        let toml = format!(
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
mode = "python_probe"
probe = "import toy"
missing_interpreter_error = "missing toy interpreter: {{failures}}"
discovery_error = "discovery failed: {{err}}"

[[discovery.candidates]]
program = "/nonexistent/localcas-missing-python"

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

[catalog]
kind = "none"

[syntax]
raw_prefix = "toy:"
assignment_template = "{{name}} := {{value}}"
constant_template = "symbol({{name}})"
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
        fs::write(manifests.join(format!("{id}.toml")), toml).expect("write user manifest");
    }
}

fn make_executable(path: &Path) {
    let mut permissions = fs::metadata(path).expect("script metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).expect("chmod script");
}

const FAKE_WORKER_TEMPLATE: &str = r#"#!/bin/sh
if [ "$1" = "-c" ]; then
  exit 0
fi
if [ "$1" = "--version" ]; then
  printf '%s\n' 'Maxima 5.50.0' 'Qalculate! 5.13.1' 'GNU Octave 11.3.0' 'julia version 1.12.3'
  printf '%s\n' 'GP/PARI CALCULATOR Version 2.19.1' >&2
  exit 0
fi
while IFS= read -r line; do
  printf '%s\n' "$line" >> '__LOG__'
  case "$line" in
    *'"type":"ping"'*)
      printf '%s\n' '{"type":"pong","id":18446744073709551615,"sage_version":"10.10"}'
      ;;
    *'"type":"constants"'*)
      printf '%s\n' '{"type":"constants","id":18446744073709551615,"ok":true,"available":false,"codata":null,"entries":[],"error":{"kind":"ImportError","message":"SciPy is not available in the configured Sage Python; physical constants are unavailable."}}'
      ;;
    *'"type":"eval"'*)
      id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
      case "$line" in
        *'"code":"block()"'*)
          ;;
        *'"code":"fail()"'*)
          printf '%s\n' "{\"type\":\"result\",\"id\":$id,\"ok\":false,\"error\":{\"kind\":\"Error\",\"message\":\"boom\"}}"
          ;;
        *'"code":"stdout_only()"'*)
          printf '%s\n' "{\"type\":\"result\",\"id\":$id,\"ok\":true,\"latex\":null,\"text\":\"\",\"stdout\":\"stdout-only\\n\"}"
          ;;
        *)
          printf '%s\n' "{\"type\":\"result\",\"id\":$id,\"ok\":true,\"latex\":\"2\",\"text\":\"2\"}"
          ;;
      esac
      ;;
  esac
done
"#;

struct FakeWorker {
    _dir: TempDir,
    script: PathBuf,
    log: PathBuf,
}

impl FakeWorker {
    fn new() -> Self {
        let dir = TempDir::new("fake-worker");
        let script = dir.path().join("fake-python.sh");
        let log = dir.path().join("requests.log");
        let body = FAKE_WORKER_TEMPLATE.replace("__LOG__", &log.display().to_string());
        fs::write(&script, body).expect("write fake worker");
        make_executable(&script);
        Self {
            _dir: dir,
            script,
            log,
        }
    }

    fn path(&self) -> String {
        self.script.display().to_string()
    }

    fn log_text(&self) -> String {
        fs::read_to_string(&self.log).unwrap_or_default()
    }
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn json_line(output: &Output) -> serde_json::Value {
    let text = stdout(output);
    let trimmed = text.trim_end();
    assert!(
        !trimmed.contains('\n'),
        "expected one JSON line on stdout, got {text:?}"
    );
    serde_json::from_str(trimmed).unwrap_or_else(|err| {
        panic!(
            "stdout is not JSON ({err}): {text:?}; stderr: {:?}",
            stderr(output)
        )
    })
}

#[test]
fn eval_human_success_prints_result_text_and_cleans_state() {
    let sandbox = Sandbox::new("eval-success");
    let worker = FakeWorker::new();
    let py = worker.path();

    let output = sandbox.run(&["eval", "1 + 1", "--python", &py]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {:?}",
        stderr(&output)
    );
    assert_eq!(stdout(&output), "2\n");
    assert!(output.stderr.is_empty(), "stderr: {:?}", stderr(&output));
    assert!(worker.log_text().contains("\"type\":\"eval\""));

    let output = sandbox.run(&["eval", "sage: stdout_only()", "--python", &py]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {:?}",
        stderr(&output)
    );
    assert_eq!(stdout(&output), "stdout-only\n");
    assert!(output.stderr.is_empty());

    sandbox.assert_no_state_files();
}

#[test]
fn eval_json_success_envelope_is_stable() {
    let sandbox = Sandbox::new("eval-json");
    let worker = FakeWorker::new();
    let py = worker.path();

    let output = sandbox.run(&["eval", "1 + 1", "--python", &py, "--json"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {:?}",
        stderr(&output)
    );
    assert!(output.stderr.is_empty());
    let value = json_line(&output);
    assert_eq!(value["ok"], true);
    assert_eq!(value["backend"], "sage");
    assert_eq!(value["result"]["text"], "2");
    assert_eq!(value["result"]["latex"], "2");
    assert_eq!(value["result"]["stdout"], "");
    assert_eq!(value["result"]["stderr"], "");
    assert!(value.get("error").is_none());

    let output = sandbox.run(&["eval", "sage: stdout_only()", "--python", &py, "--json"]);
    assert_eq!(output.status.code(), Some(0));
    let value = json_line(&output);
    assert_eq!(value["result"]["text"], "");
    assert_eq!(value["result"]["stdout"], "stdout-only\n");

    sandbox.assert_no_state_files();
}

#[test]
fn eval_parse_and_unsupported_errors_use_exit_1_and_clear_kinds() {
    let sandbox = Sandbox::new("eval-lowering-errors");
    let worker = FakeWorker::new();
    let py = worker.path();

    let output = sandbox.run(&["eval", "x +", "--python", &py]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(
        stderr(&output).contains("parse"),
        "stderr: {:?}",
        stderr(&output)
    );

    let output = sandbox.run(&["eval", "x +", "--python", &py, "--json"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let value = json_line(&output);
    assert_eq!(value["ok"], false);
    assert_eq!(value["backend"], "sage");
    assert_eq!(value["error"]["kind"], "parse");
    assert!(!value["error"]["message"].as_str().unwrap().is_empty());

    let output = sandbox.run(&["eval", "sage: 1 + 1", "--backend", "sympy", "--python", &py]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(
        stderr(&output).contains("unsupported"),
        "stderr: {:?}",
        stderr(&output)
    );

    let output = sandbox.run(&[
        "eval",
        "sage: 1 + 1",
        "--backend",
        "sympy",
        "--python",
        &py,
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let value = json_line(&output);
    assert_eq!(value["ok"], false);
    assert_eq!(value["backend"], "sympy");
    assert_eq!(value["error"]["kind"], "unsupported");

    sandbox.assert_no_state_files();
}

#[test]
fn eval_backend_error_is_exit_1_and_reports_backend_kind() {
    let sandbox = Sandbox::new("eval-backend-error");
    let worker = FakeWorker::new();
    let py = worker.path();

    let output = sandbox.run(&["eval", "sage: fail()", "--python", &py]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(
        stderr(&output).contains("boom"),
        "stderr: {:?}",
        stderr(&output)
    );

    let output = sandbox.run(&["eval", "sage: fail()", "--python", &py, "--json"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let value = json_line(&output);
    assert_eq!(value["ok"], false);
    assert_eq!(value["backend"], "sage");
    assert_eq!(value["error"]["kind"], "backend");
    assert_eq!(value["error"]["message"], "boom");

    sandbox.assert_no_state_files();
}

#[test]
fn eval_timeout_cancels_worker_and_exits_1() {
    let sandbox = Sandbox::new("eval-timeout");
    let worker = FakeWorker::new();
    let py = worker.path();

    let output = sandbox.run(&[
        "eval",
        "sage: block()",
        "--python",
        &py,
        "--timeout-ms",
        "200",
        "--json",
    ]);
    assert_eq!(
        output.status.code(),
        Some(1),
        "stdout: {:?}; stderr: {:?}",
        stdout(&output),
        stderr(&output)
    );
    assert!(output.stderr.is_empty());
    let value = json_line(&output);
    assert_eq!(value["ok"], false);
    assert_eq!(value["error"]["kind"], "timeout");
    assert!(
        value["error"]["message"]
            .as_str()
            .unwrap()
            .contains("timed out"),
        "{value}"
    );
    assert!(worker.log_text().contains("\"code\":\"block()\""));

    sandbox.assert_no_state_files();
}

#[test]
fn eval_unavailable_and_startup_failure_exit_3() {
    let sandbox = Sandbox::new("eval-unavailable");

    let output = sandbox.run(&["eval", "1 + 1", "--backend", "nope", "--json"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stderr.is_empty());
    let value = json_line(&output);
    assert_eq!(value["ok"], false);
    assert_eq!(value["error"]["kind"], "backend");
    assert!(value["error"]["message"]
        .as_str()
        .unwrap()
        .contains("unknown backend"));

    let fail_dir = TempDir::new("startup-fail");
    let fail_script = fail_dir.path().join("startup-fail.sh");
    fs::write(
        &fail_script,
        "#!/bin/sh\nif [ \"$1\" = \"-c\" ]; then exit 0; fi\nexit 1\n",
    )
    .expect("write startup-fail script");
    make_executable(&fail_script);
    let fail_py = fail_script.display().to_string();

    let output = sandbox.run(&["eval", "1 + 1", "--python", &fail_py]);
    assert_eq!(
        output.status.code(),
        Some(3),
        "stdout: {:?}; stderr: {:?}",
        stdout(&output),
        stderr(&output)
    );
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());

    let output = sandbox.run(&["eval", "1 + 1", "--python", &fail_py, "--json"]);
    assert_eq!(output.status.code(), Some(3));
    assert!(output.stderr.is_empty());
    let value = json_line(&output);
    assert_eq!(value["ok"], false);
    assert_eq!(value["error"]["kind"], "backend");

    sandbox.assert_no_state_files();
}

#[test]
fn eval_probe_failure_and_invalid_python_exit_3_without_real_backends() {
    let sandbox = Sandbox::new("eval-probe-failure");
    sandbox.write_user_manifest("toy", "Toy CAS");

    let output = sandbox.run(&["eval", "1 + 1", "--backend", "toy", "--json"]);
    assert_eq!(
        output.status.code(),
        Some(3),
        "stdout: {:?}; stderr: {:?}",
        stdout(&output),
        stderr(&output)
    );
    assert!(output.stderr.is_empty());
    let value = json_line(&output);
    assert_eq!(value["ok"], false);
    assert_eq!(value["backend"], "toy");
    assert_eq!(value["error"]["kind"], "backend");
    assert!(value["error"]["message"]
        .as_str()
        .unwrap()
        .contains("unavailable"));

    let output = sandbox.run(&[
        "eval",
        "1 + 1",
        "--backend",
        "toy",
        "--python",
        "/nonexistent/localcas-missing-python",
    ]);
    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());

    sandbox.assert_no_state_files();
}

#[test]
fn eval_rejects_unknown_backend_usage_error_exit_2() {
    let sandbox = Sandbox::new("eval-usage");
    let worker = FakeWorker::new();
    let py = worker.path();

    let output = sandbox.run(&["eval", "1 + 1", "--backend", "nope"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(stderr(&output).contains("unknown backend"));

    let output = sandbox.run(&["eval", "1 + 1", "--python", &py, "--executable", &py]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());

    let output = sandbox.run(&["eval", "1 + 1", "--python", &py, "--timeout-ms", "0"]);
    assert_eq!(output.status.code(), Some(2));

    sandbox.assert_no_state_files();
}

#[test]
fn check_valid_and_invalid_never_launches_workers() {
    let sandbox = Sandbox::new("check");
    let worker = FakeWorker::new();

    let output = sandbox.run(&["check", "1 + 1"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {:?}",
        stderr(&output)
    );
    assert!(stdout(&output).starts_with("valid:"));
    assert!(output.stderr.is_empty());

    let output = sandbox.run(&["check", "1 + 1", "--json"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    let value = json_line(&output);
    assert_eq!(value["ok"], true);
    assert_eq!(value["backend"], "sage");
    assert_eq!(value["valid"], true);
    assert_eq!(value["result"]["input"], "1 + 1");
    assert_eq!(value["result"]["kind"], "Expression");
    assert!(!value["result"]["code"].as_str().unwrap().is_empty());

    let output = sandbox.run(&["check", "x +", "--json"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let value = json_line(&output);
    assert_eq!(value["ok"], false);
    assert_eq!(value["valid"], false);
    assert_eq!(value["error"]["kind"], "parse");

    let output = sandbox.run(&["check", "x +"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(stderr(&output).contains("parse"));

    let output = sandbox.run(&["check", "sage: 1 + 1", "--backend", "sympy", "--json"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let value = json_line(&output);
    assert_eq!(value["ok"], false);
    assert_eq!(value["valid"], false);
    assert_eq!(value["backend"], "sympy");
    assert_eq!(value["error"]["kind"], "unsupported");

    let output = sandbox.run(&["check", "1 + 1", "--backend", "nope"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("unknown backend"));

    // `check` never probes or spawns a worker, so the fake worker log stays
    // untouched.
    assert!(!worker.log.exists() || worker.log_text().is_empty());
    sandbox.assert_no_state_files();
}

#[test]
fn backends_json_lists_builtins_and_user_manifests_without_workers() {
    let sandbox = Sandbox::new("backends-json");
    let worker = FakeWorker::new();
    let py = worker.path();

    let output = sandbox.run(&["backends", "--backend", "sage", "--python", &py, "--json"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {:?}",
        stderr(&output)
    );
    assert!(output.stderr.is_empty());
    let value = json_line(&output);
    assert_eq!(value["ok"], true);
    let entries = value["backends"].as_array().expect("backends array");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["id"], "sage");
    assert_eq!(entries[0]["display_name"], "SageMath");
    assert_eq!(entries[0]["availability"], "available");
    assert!(entries[0]["detail"]
        .as_str()
        .unwrap()
        .contains("Python 3 available"));
    assert_eq!(entries[0]["capabilities"]["backend"], "sage");
    assert_eq!(entries[0]["capabilities"]["symbolic_evaluation"], true);
    assert_eq!(
        entries[0]["capabilities"]["cancellation_strategy"],
        "kill_and_replay"
    );

    let output = sandbox.run(&["backends", "--python", &py, "--json"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {:?}",
        stderr(&output)
    );
    assert!(output.stderr.is_empty());
    let value = json_line(&output);
    assert_eq!(value["ok"], true);
    let entries = value["backends"].as_array().expect("backends array");
    let ids = entries
        .iter()
        .map(|entry| entry["id"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        ids,
        vec![
            "sage",
            "sympy",
            "maxima",
            "qalculate",
            "pari_gp",
            "octave",
            "julia"
        ]
    );
    for entry in entries {
        assert!(entry["capabilities"].is_object(), "{entry}");
        assert!(
            entry["availability"] == "available" || entry["availability"] == "unavailable",
            "{entry}"
        );
    }

    let empty_dir = TempDir::new("empty-version");
    let empty = empty_dir.path().join("no-version.sh");
    fs::write(&empty, "#!/bin/sh\nexit 0\n").expect("write empty script");
    make_executable(&empty);
    let empty_py = empty.display().to_string();
    let output = sandbox.run(&[
        "backends",
        "--backend",
        "maxima",
        "--python",
        &empty_py,
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(0));
    let value = json_line(&output);
    let entry = &value["backends"][0];
    assert_eq!(entry["id"], "maxima");
    assert_eq!(entry["availability"], "unavailable");
    assert!(!entry["error"].as_str().unwrap().is_empty());

    let output = sandbox.run(&["backends", "--backend", "sage", "--python", &py]);
    assert_eq!(output.status.code(), Some(0));
    let human = stdout(&output);
    assert!(human.contains("SageMath (sage): available"), "{human}");
    assert!(human.contains("capabilities:"), "{human}");
    assert!(human.contains("limits:"), "{human}");
    assert!(human.contains("symbolic evaluation"), "{human}");
    assert!(output.stderr.is_empty());

    sandbox.write_user_manifest("toy", "Toy CAS");
    let output = sandbox.run(&["backends", "--backend", "toy", "--json"]);
    assert_eq!(output.status.code(), Some(0));
    let value = json_line(&output);
    let entry = &value["backends"][0];
    assert_eq!(entry["id"], "toy");
    assert_eq!(entry["display_name"], "Toy CAS");
    assert_eq!(entry["availability"], "unavailable");
    assert!(entry["error"]
        .as_str()
        .unwrap()
        .contains("missing toy interpreter"));

    let output = sandbox.run(&["backends", "--backend", "nope", "--json"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stderr.is_empty());
    let value = json_line(&output);
    assert_eq!(value["ok"], false);
    assert_eq!(value["error"]["kind"], "backend");
    assert!(value["error"]["message"]
        .as_str()
        .unwrap()
        .contains("unknown backend"));

    // backends only probes discovery; it never speaks JSON-lines to a worker.
    assert!(!worker.log.exists() || worker.log_text().is_empty());
    sandbox.assert_no_state_files();
}
