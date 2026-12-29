use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

const READ_TIMEOUT: Duration = Duration::from_secs(10);
const EXIT_TIMEOUT: Duration = Duration::from_secs(10);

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
            "localcas-serve-test-{label}-{}-{nanos}-{n}",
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

fn make_executable(path: &Path) {
    let mut permissions = fs::metadata(path).expect("script metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).expect("chmod script");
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

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_localcas"));
        command
            .args(args)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("XDG_SESSION_TYPE")
            .env("HOME", &self.home)
            .env("XDG_CONFIG_HOME", &self.config)
            .env("XDG_DATA_HOME", &self.data)
            .env("XDG_CACHE_HOME", &self.cache)
            .env("TMPDIR", &self.tmp);
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().expect("run localcas CLI")
    }

    fn spawn_serve(&self, args: &[&str]) -> ServeSession {
        ServeSession::spawn(self.command(args))
    }

    fn assert_no_state_files(&self) {
        let config_app = self.config.join("localcas");
        for file in ["settings.json", "usage.json"] {
            assert!(
                !config_app.join(file).exists(),
                "serve wrote forbidden config state {file}"
            );
        }
        assert!(
            !config_app.join("plot_data").exists(),
            "serve wrote GUI plot data cache"
        );
        let data_app = self.data.join("localcas");
        assert!(
            !data_app.join("history.json").exists(),
            "serve wrote GUI history"
        );
        let cache_app = self.cache.join("localcas");
        assert!(
            !cache_app.join("plots").exists(),
            "serve created GUI plots directory"
        );
        let leftovers = fs::read_dir(&self.tmp)
            .expect("read TMPDIR")
            .map(|entry| entry.expect("tmp entry").file_name())
            .collect::<Vec<_>>();
        assert!(
            leftovers.is_empty(),
            "serve left temporary plot dirs behind: {leftovers:?}"
        );
    }
}

struct ServeSession {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    stdout_all: Arc<Mutex<Vec<String>>>,
    reader_thread: Option<JoinHandle<()>>,
    stderr_all: Arc<Mutex<Vec<u8>>>,
    stderr_thread: Option<JoinHandle<()>>,
    consumed: usize,
    status: Option<ExitStatus>,
}

impl ServeSession {
    fn spawn(mut command: Command) -> Self {
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().expect("spawn localcas serve");
        let stdin = child.stdin.take().expect("serve stdin piped");
        let stdout = child.stdout.take().expect("serve stdout piped");
        let stderr = child.stderr.take().expect("serve stderr piped");

        let (tx, lines) = mpsc::channel();
        let stdout_all = Arc::new(Mutex::new(Vec::new()));
        let stdout_all_reader = Arc::clone(&stdout_all);
        let reader_thread = thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut buffer = Vec::new();
            loop {
                buffer.clear();
                match reader.read_until(b'\n', &mut buffer) {
                    Ok(0) => break,
                    Ok(_) => {
                        while matches!(buffer.last(), Some(b'\n') | Some(b'\r')) {
                            buffer.pop();
                        }
                        let line = String::from_utf8_lossy(&buffer).into_owned();
                        stdout_all_reader
                            .lock()
                            .expect("stdout collection lock")
                            .push(line.clone());
                        if tx.send(line).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });

        let stderr_all = Arc::new(Mutex::new(Vec::new()));
        let stderr_all_reader = Arc::clone(&stderr_all);
        let stderr_thread = thread::spawn(move || {
            let mut reader = stderr;
            let mut buffer = Vec::new();
            let _ = reader.read_to_end(&mut buffer);
            stderr_all_reader
                .lock()
                .expect("stderr collection lock")
                .extend(buffer);
        });

        Self {
            child,
            stdin: Some(stdin),
            lines,
            stdout_all,
            reader_thread: Some(reader_thread),
            stderr_all,
            stderr_thread: Some(stderr_thread),
            consumed: 0,
            status: None,
        }
    }

    fn send_line(&mut self, line: &str) {
        let stdin = self.stdin.as_mut().expect("serve stdin still open");
        stdin
            .write_all(line.as_bytes())
            .expect("write stdin line bytes");
        stdin.write_all(b"\n").expect("write stdin newline");
        stdin.flush().expect("flush stdin line");
    }

    fn send_json(&mut self, value: &Value) {
        let line = serde_json::to_string(value).expect("serialize request");
        self.send_line(&line);
    }

    fn close_stdin(&mut self) {
        self.stdin.take();
    }

    fn read_line(&mut self, timeout: Duration) -> String {
        match self.lines.recv_timeout(timeout) {
            Ok(line) => {
                self.consumed += 1;
                line
            }
            Err(err) => panic!(
                "timed out waiting for stdout line ({err}); stderr: {:?}",
                self.stderr_text()
            ),
        }
    }

    fn read_json_timeout(&mut self, timeout: Duration) -> Value {
        let line = self.read_line(timeout);
        assert!(
            !line.contains('\x1b'),
            "ANSI escape in serve stdout: {line:?}"
        );
        serde_json::from_str(&line).unwrap_or_else(|err| {
            panic!(
                "stdout line is not JSON ({err}): {line:?}; stderr: {:?}",
                self.stderr_text()
            )
        })
    }

    fn read_json(&mut self) -> Value {
        self.read_json_timeout(READ_TIMEOUT)
    }

    fn stderr_text(&self) -> String {
        String::from_utf8_lossy(&self.stderr_all.lock().expect("stderr collection lock"))
            .into_owned()
    }

    fn wait_exit(&mut self, timeout: Duration) -> ExitStatus {
        if let Some(status) = self.status {
            return status;
        }
        let deadline = Instant::now() + timeout;
        loop {
            match self.child.try_wait().expect("poll localcas serve") {
                Some(status) => {
                    self.status = Some(status);
                    break;
                }
                None => {
                    if Instant::now() >= deadline {
                        let _ = self.child.kill();
                        let _ = self.child.wait();
                        panic!(
                            "localcas serve did not exit within {timeout:?}; stderr: {:?}",
                            self.stderr_text()
                        );
                    }
                    thread::sleep(Duration::from_millis(5));
                }
            }
        }
        self.finish_threads();
        self.status.expect("exit status")
    }

    fn finish_threads(&mut self) {
        if let Some(handle) = self.reader_thread.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.stderr_thread.take() {
            let _ = handle.join();
        }
    }

    fn assert_clean_protocol_stdout(&self) {
        let lines = self.stdout_all.lock().expect("stdout collection lock");
        assert!(!lines.is_empty(), "serve produced no stdout lines");
        for line in lines.iter() {
            assert!(!line.is_empty(), "serve emitted an empty stdout line");
            assert!(
                !line.contains('\x1b'),
                "serve emitted ANSI escape on stdout: {line:?}"
            );
            let value: Value = serde_json::from_str(line)
                .unwrap_or_else(|err| panic!("non-JSON stdout line {line:?}: {err}"));
            assert!(
                value.is_object(),
                "stdout line is not a JSON object: {line:?}"
            );
        }
    }

    fn assert_all_lines_consumed(&self) {
        let total = self
            .stdout_all
            .lock()
            .expect("stdout collection lock")
            .len();
        assert_eq!(
            self.consumed,
            total,
            "unexpected extra stdout lines: {:?}",
            self.stdout_all.lock().expect("stdout collection lock")
        );
    }
}

impl Drop for ServeSession {
    fn drop(&mut self) {
        self.stdin.take();
        if self.status.is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
        self.finish_threads();
    }
}

fn hello_request(id: u64) -> Value {
    json!({"id": id, "method": "hello", "params": {"protocol_version": 1}})
}

fn shutdown_request(id: u64) -> Value {
    json!({"id": id, "method": "shutdown"})
}

fn eval_request(id: u64, input: &str) -> Value {
    json!({"id": id, "method": "eval", "params": {"input": input}})
}

fn cancel_request(id: u64, target_id: u64) -> Value {
    json!({"id": id, "method": "cancel", "params": {"target_id": target_id}})
}

fn handshake(session: &mut ServeSession, id: u64) -> Value {
    session.send_json(&hello_request(id));
    let ready = session.read_json();
    assert_eq!(ready["id"], id);
    assert_eq!(ready["ok"], true);
    assert_eq!(ready["result"]["type"], "ready");
    ready
}

const SERVE_FAKE_WORKER: &str = r#"#!/bin/sh
if [ "$1" = "-c" ]; then
  exit 0
fi
if [ "$1" = "--version" ]; then
  exit 0
fi
printf 'start\n' >> '__LOG__'
session_a=""
while IFS= read -r line; do
  printf '%s\n' "$line" >> '__LOG__'
  case "$line" in
    *'"type":"ping"'*)
      printf '%s\n' '{"type":"pong","id":18446744073709551615,"sage_version":"10.10"}'
      ;;
    *'"type":"constants"'*)
      printf '%s\n' '{"type":"constants","id":18446744073709551615,"ok":true,"available":false,"entries":[]}'
      ;;
    *'"type":"eval"'*)
      id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
      case "$line" in
        *'"code":"a = 5"'*)
          session_a=5
          printf '%s\n' "{\"type\":\"result\",\"id\":$id,\"ok\":true,\"latex\":\"5\",\"text\":\"5\",\"stdout\":\"\",\"stderr\":\"\"}"
          ;;
        *'"code":"a + 1"'*)
          if [ -n "$session_a" ]; then
            printf '%s\n' "{\"type\":\"result\",\"id\":$id,\"ok\":true,\"latex\":\"6\",\"text\":\"6\",\"stdout\":\"\",\"stderr\":\"\"}"
          else
            printf '%s\n' "{\"type\":\"result\",\"id\":$id,\"ok\":false,\"error\":{\"kind\":\"Error\",\"message\":\"missing session variable a\"}}"
          fi
          ;;
        *'"code":"1+1"'*)
          printf '%s\n' "{\"type\":\"result\",\"id\":$id,\"ok\":true,\"latex\":\"2\",\"text\":\"2\",\"stdout\":\"\",\"stderr\":\"\"}"
          ;;
        *'"code":"1 + 1"'*)
          printf '%s\n' "{\"type\":\"result\",\"id\":$id,\"ok\":true,\"latex\":\"2\",\"text\":\"2\",\"stdout\":\"\",\"stderr\":\"\"}"
          ;;
        *'"code":"1+2"'*)
          printf '%s\n' "{\"type\":\"result\",\"id\":$id,\"ok\":true,\"latex\":\"3\",\"text\":\"3\",\"stdout\":\"\",\"stderr\":\"\"}"
          ;;
        *'"code":"1 + 2"'*)
          printf '%s\n' "{\"type\":\"result\",\"id\":$id,\"ok\":true,\"latex\":\"3\",\"text\":\"3\",\"stdout\":\"\",\"stderr\":\"\"}"
          ;;
        *'"code":"stdout_only()"'*)
          printf '%s\n' "{\"type\":\"result\",\"id\":$id,\"ok\":true,\"latex\":null,\"text\":\"\",\"stdout\":\"stdout-only\\n\",\"stderr\":\"\"}"
          ;;
        *'"code":"fail()"'*)
          printf '%s\n' "{\"type\":\"result\",\"id\":$id,\"ok\":false,\"error\":{\"kind\":\"Error\",\"message\":\"boom\"}}"
          ;;
        *'"code":"block_late()"'*)
          late_id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
          setsid sh -c 'sleep 0.8; printf "{\"type\":\"result\",\"id\":%s,\"ok\":true,\"latex\":\"late\",\"text\":\"LATE\",\"stdout\":\"\",\"stderr\":\"\"}\n" "$1" && printf "%s\n" "late-result-sent" >> "$2"' sh "$late_id" '__LOG__' &
          ;;
        *'"code":"block()"'*)
          ;;
        *'"code":"large()"'*)
          large=$(printf '%2000s' '' | tr ' ' 'z')
          printf '%s\n' "{\"type\":\"result\",\"id\":$id,\"ok\":true,\"latex\":null,\"text\":\"$large\",\"stdout\":\"\",\"stderr\":\"\"}"
          ;;
        *)
          printf '%s\n' "{\"type\":\"result\",\"id\":$id,\"ok\":false,\"error\":{\"kind\":\"Error\",\"message\":\"unexpected code\"}}"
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
        let body = SERVE_FAKE_WORKER.replace("__LOG__", &log.display().to_string());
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

    fn start_count(&self) -> usize {
        self.log_text()
            .lines()
            .filter(|line| *line == "start")
            .count()
    }

    fn wait_log_contains(&self, needle: &str) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let text = self.log_text();
            if text.contains(needle) {
                return;
            }
            if Instant::now() >= deadline {
                panic!("fake worker log never contained {needle:?}: {text:?}");
            }
            thread::sleep(Duration::from_millis(5));
        }
    }
}

#[test]
fn serve_handshake_ready_stdout_protocol_only_and_shutdown() {
    let sandbox = Sandbox::new("serve-handshake");
    let worker = FakeWorker::new();
    let py = worker.path();
    let mut session = sandbox.spawn_serve(&["serve", "--stdio", "--python", &py]);

    let ready = handshake(&mut session, 1);
    let result = &ready["result"];
    assert_eq!(result["protocol_version"], 1);
    assert_eq!(result["localcas_version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(result["backend_id"], "sage");
    assert_eq!(result["backend_version"], "10.10");
    let capabilities = result["capabilities"]
        .as_object()
        .expect("serialized capabilities object");
    assert_eq!(capabilities["backend"], "sage");
    assert_eq!(capabilities["symbolic_evaluation"], true);
    assert_eq!(capabilities["raw_code"], true);
    assert_eq!(capabilities["cancellation_strategy"], "kill_and_replay");

    session.send_json(&json!({"id": 2, "method": "capabilities"}));
    let caps = session.read_json();
    assert_eq!(caps["id"], 2);
    assert_eq!(caps["ok"], true);
    assert_eq!(caps["result"]["type"], "capabilities");
    assert_eq!(caps["result"]["capabilities"], result["capabilities"]);

    session.send_json(&shutdown_request(3));
    let shutdown = session.read_json();
    assert_eq!(shutdown["id"], 3);
    assert_eq!(shutdown["ok"], true);
    assert_eq!(shutdown["result"]["type"], "shutdown");

    // Shutdown exits even though stdin stays open.
    let status = session.wait_exit(EXIT_TIMEOUT);
    assert_eq!(status.code(), Some(0));
    assert_clean_exit(&session);
    assert!(
        session.stderr_text().is_empty(),
        "unexpected stderr: {:?}",
        session.stderr_text()
    );
    sandbox.assert_no_state_files();
}

fn assert_clean_exit(session: &ServeSession) {
    session.assert_clean_protocol_stdout();
    session.assert_all_lines_consumed();
}

#[test]
fn serve_rejects_unsupported_and_missing_protocol_version_exit_2() {
    let sandbox = Sandbox::new("serve-version");
    let worker = FakeWorker::new();
    let py = worker.path();

    let cases = [
        (
            3,
            json!({"id": 3, "method": "hello", "params": {"protocol_version": 2}}),
        ),
        (
            4,
            json!({"id": 4, "method": "hello", "params": {"protocol_version": "1"}}),
        ),
        (5, json!({"id": 5, "method": "hello"})),
    ];
    for (id, request) in cases {
        let mut session = sandbox.spawn_serve(&["serve", "--stdio", "--python", &py]);
        session.send_json(&request);
        let reply = session.read_json();
        assert_eq!(reply["id"], id);
        assert_eq!(reply["ok"], false);
        assert_eq!(reply["error"]["kind"], "protocol");
        let message = reply["error"]["message"].as_str().expect("error message");
        assert!(message.contains("version 1"), "{message}");
        assert_eq!(reply["result"], Value::Null);

        let status = session.wait_exit(EXIT_TIMEOUT);
        assert_eq!(
            status.code(),
            Some(2),
            "stderr: {:?}",
            session.stderr_text()
        );
        assert_clean_exit(&session);
        assert!(
            session.stderr_text().is_empty(),
            "unexpected stderr: {:?}",
            session.stderr_text()
        );
    }
    sandbox.assert_no_state_files();
}

#[test]
fn serve_prehello_malformed_and_oversized_lines_return_bounded_errors_and_accept_hello() {
    let sandbox = Sandbox::new("serve-prehello");
    let worker = FakeWorker::new();
    let py = worker.path();
    let mut session = sandbox.spawn_serve(&["serve", "--stdio", "--python", &py]);

    session.send_line("not json");
    let malformed_line = session.read_line(READ_TIMEOUT);
    assert!(
        malformed_line.len() < 512,
        "malformed error line not bounded: {} bytes",
        malformed_line.len()
    );
    let malformed: Value = serde_json::from_str(&malformed_line).expect("malformed error JSON");
    assert_eq!(malformed["id"], Value::Null);
    assert_eq!(malformed["ok"], false);
    assert_eq!(malformed["error"]["kind"], "protocol");

    let oversized = "x".repeat(1_048_577);
    session.send_line(&oversized);
    let oversized_line = session.read_line(READ_TIMEOUT);
    assert!(
        oversized_line.len() < 512,
        "oversized error line not bounded: {} bytes",
        oversized_line.len()
    );
    let over: Value = serde_json::from_str(&oversized_line).expect("oversized error JSON");
    assert_eq!(over["id"], Value::Null);
    assert_eq!(over["ok"], false);
    assert_eq!(over["error"]["kind"], "oversized");
    assert!(over["error"]["message"]
        .as_str()
        .expect("oversized message")
        .contains("1048576"));

    // A valid non-hello request before the handshake is also rejected without
    // closing the server; a later hello still succeeds.
    session.send_json(&json!({"id": 7, "method": "capabilities"}));
    let non_hello = session.read_json();
    assert_eq!(non_hello["id"], 7);
    assert_eq!(non_hello["ok"], false);
    assert_eq!(non_hello["error"]["kind"], "protocol");
    assert!(non_hello["error"]["message"]
        .as_str()
        .expect("non-hello message")
        .contains("hello"));

    let ready = handshake(&mut session, 8);
    assert_eq!(ready["result"]["backend_id"], "sage");

    session.send_json(&shutdown_request(9));
    let shutdown = session.read_json();
    assert_eq!(shutdown["result"]["type"], "shutdown");
    let status = session.wait_exit(EXIT_TIMEOUT);
    assert_eq!(status.code(), Some(0));
    assert_clean_exit(&session);
    assert!(
        session.stderr_text().is_empty(),
        "unexpected stderr: {:?}",
        session.stderr_text()
    );
    sandbox.assert_no_state_files();
}

#[test]
fn serve_oversized_runtime_request_line_returns_bounded_error_and_continues() {
    let sandbox = Sandbox::new("serve-oversized-request");
    let worker = FakeWorker::new();
    let py = worker.path();
    let mut session = sandbox.spawn_serve(&["serve", "--stdio", "--python", &py]);
    handshake(&mut session, 1);

    let oversized = "y".repeat(1_048_577);
    session.send_line(&oversized);
    let line = session.read_line(READ_TIMEOUT);
    assert!(
        line.len() < 512,
        "oversized runtime error line not bounded: {} bytes",
        line.len()
    );
    let over: Value = serde_json::from_str(&line).expect("oversized JSON");
    assert_eq!(over["id"], Value::Null);
    assert_eq!(over["ok"], false);
    assert_eq!(over["error"]["kind"], "oversized");

    session.send_json(&eval_request(2, "1 + 1"));
    let eval = session.read_json();
    assert_eq!(eval["id"], 2);
    assert_eq!(eval["ok"], true);
    assert_eq!(eval["result"]["text"], "2");

    session.send_json(&shutdown_request(3));
    let shutdown = session.read_json();
    assert_eq!(shutdown["result"]["type"], "shutdown");
    assert_eq!(session.wait_exit(EXIT_TIMEOUT).code(), Some(0));
    assert_clean_exit(&session);
    assert!(session.stderr_text().is_empty());
    sandbox.assert_no_state_files();
}

#[test]
fn serve_eval_success_persistent_session_errors_and_capabilities() {
    let sandbox = Sandbox::new("serve-eval");
    let worker = FakeWorker::new();
    let py = worker.path();
    let mut session = sandbox.spawn_serve(&["serve", "--stdio", "--python", &py]);
    let ready = handshake(&mut session, 1);

    session.send_json(&eval_request(2, "1 + 1"));
    let eval = session.read_json();
    assert_eq!(eval["id"], 2);
    assert_eq!(eval["ok"], true);
    assert!(eval.get("error").is_none());
    let result = &eval["result"];
    assert_eq!(result["type"], "eval");
    assert_eq!(result["text"], "2");
    assert_eq!(result["latex"], "2");
    assert_eq!(result["stdout"], "");
    assert_eq!(result["stderr"], "");
    assert_eq!(result["image_path"], Value::Null);
    assert_eq!(result["plot_data"], Value::Null);

    session.send_json(&eval_request(3, "sage: stdout_only()"));
    let stdout_only = session.read_json();
    assert_eq!(stdout_only["id"], 3);
    assert_eq!(stdout_only["ok"], true);
    assert_eq!(stdout_only["result"]["text"], "");
    assert_eq!(stdout_only["result"]["latex"], Value::Null);
    assert_eq!(stdout_only["result"]["stdout"], "stdout-only\n");

    // Raw assignments and expressions share one persistent worker session.
    session.send_json(&eval_request(4, "sage: a = 5"));
    let assign = session.read_json();
    assert_eq!(assign["id"], 4);
    assert_eq!(assign["ok"], true);
    assert_eq!(assign["result"]["text"], "5");

    session.send_json(&eval_request(5, "sage: a + 1"));
    let session_eval = session.read_json();
    assert_eq!(session_eval["id"], 5);
    assert_eq!(session_eval["ok"], true);
    assert_eq!(session_eval["result"]["text"], "6");
    assert_eq!(worker.start_count(), 1, "session persisted without restart");

    session.send_json(&eval_request(6, "x +"));
    let parse_error = session.read_json();
    assert_eq!(parse_error["id"], 6);
    assert_eq!(parse_error["ok"], false);
    assert_eq!(parse_error["error"]["kind"], "parse");
    assert!(!parse_error["error"]["message"]
        .as_str()
        .expect("parse message")
        .is_empty());

    session.send_json(&eval_request(7, "sage: fail()"));
    let backend_error = session.read_json();
    assert_eq!(backend_error["id"], 7);
    assert_eq!(backend_error["ok"], false);
    assert_eq!(backend_error["error"]["kind"], "backend");
    assert_eq!(backend_error["error"]["message"], "boom");

    session.send_json(&json!({"id": 8, "method": "bogus"}));
    let unknown = session.read_json();
    assert_eq!(unknown["id"], 8);
    assert_eq!(unknown["ok"], false);
    assert_eq!(unknown["error"]["kind"], "protocol");
    assert!(unknown["error"]["message"]
        .as_str()
        .expect("unknown method message")
        .contains("unknown method"));

    session.send_json(&json!({"id": 9, "method": "eval", "params": {}}));
    let missing_input = session.read_json();
    assert_eq!(missing_input["id"], 9);
    assert_eq!(missing_input["ok"], false);
    assert_eq!(missing_input["error"]["kind"], "protocol");
    assert!(missing_input["error"]["message"]
        .as_str()
        .expect("missing input message")
        .contains("input"));

    session.send_json(&json!({"id": 10, "method": "capabilities"}));
    let caps = session.read_json();
    assert_eq!(caps["id"], 10);
    assert_eq!(caps["ok"], true);
    assert_eq!(caps["result"]["type"], "capabilities");
    assert_eq!(
        caps["result"]["capabilities"],
        ready["result"]["capabilities"]
    );

    session.send_json(&shutdown_request(11));
    let shutdown = session.read_json();
    assert_eq!(shutdown["id"], 11);
    assert_eq!(shutdown["ok"], true);
    assert_eq!(shutdown["result"]["type"], "shutdown");
    assert_eq!(session.wait_exit(EXIT_TIMEOUT).code(), Some(0));
    assert_clean_exit(&session);
    assert!(
        session.stderr_text().is_empty(),
        "unexpected stderr: {:?}",
        session.stderr_text()
    );
    sandbox.assert_no_state_files();
}

#[test]
fn serve_sympy_unsupported_lowering_and_capabilities() {
    let sandbox = Sandbox::new("serve-sympy");
    let worker = FakeWorker::new();
    let py = worker.path();
    let mut session =
        sandbox.spawn_serve(&["serve", "--stdio", "--backend", "sympy", "--python", &py]);
    let ready = handshake(&mut session, 1);
    assert_eq!(ready["result"]["backend_id"], "sympy");
    let capabilities = &ready["result"]["capabilities"];
    assert_eq!(capabilities["backend"], "sympy");
    assert_eq!(capabilities["symbolic_evaluation"], true);
    assert_eq!(capabilities["plots"], false);
    assert_eq!(capabilities["raw_code"], false);
    assert_eq!(capabilities["cancellation_strategy"], "kill_and_replay");

    session.send_json(&eval_request(2, "sage: 1 + 1"));
    let unsupported = session.read_json();
    assert_eq!(unsupported["id"], 2);
    assert_eq!(unsupported["ok"], false);
    assert_eq!(unsupported["error"]["kind"], "unsupported");
    assert!(!unsupported["error"]["message"]
        .as_str()
        .expect("unsupported message")
        .is_empty());

    session.send_json(&eval_request(3, "1 + 1"));
    let eval = session.read_json();
    assert_eq!(eval["id"], 3);
    assert_eq!(eval["ok"], true);
    assert_eq!(eval["result"]["text"], "2");

    session.send_json(&shutdown_request(4));
    let shutdown = session.read_json();
    assert_eq!(shutdown["result"]["type"], "shutdown");
    assert_eq!(session.wait_exit(EXIT_TIMEOUT).code(), Some(0));
    assert_clean_exit(&session);
    assert!(session.stderr_text().is_empty());
    sandbox.assert_no_state_files();
}

#[test]
fn serve_duplicate_pending_id_is_protocol_error_and_keeps_original_pending() {
    let sandbox = Sandbox::new("serve-duplicate");
    let worker = FakeWorker::new();
    let py = worker.path();
    let mut session = sandbox.spawn_serve(&["serve", "--stdio", "--python", &py]);
    handshake(&mut session, 1);

    session.send_json(&eval_request(40, "sage: block()"));
    worker.wait_log_contains("\"code\":\"block()\"");
    session.send_json(&eval_request(40, "1 + 1"));
    let duplicate = session.read_json();
    assert_eq!(duplicate["id"], 40);
    assert_eq!(duplicate["ok"], false);
    assert_eq!(duplicate["error"]["kind"], "protocol");
    assert!(duplicate["error"]["message"]
        .as_str()
        .expect("duplicate message")
        .contains("duplicate pending request id 40"));

    session.send_json(&cancel_request(41, 40));
    let cancelled = session.read_json();
    assert_eq!(cancelled["id"], 40);
    assert_eq!(cancelled["ok"], false);
    assert_eq!(cancelled["error"]["kind"], "cancelled");
    let cancel = session.read_json();
    assert_eq!(cancel["id"], 41);
    assert_eq!(cancel["ok"], true);
    assert_eq!(cancel["result"]["type"], "cancel");
    assert_eq!(cancel["result"]["target_id"], 40);
    assert_eq!(cancel["result"]["cancelled"], true);

    session.send_json(&eval_request(42, "1 + 1"));
    let next = session.read_json();
    assert_eq!(next["id"], 42);
    assert_eq!(next["ok"], true);
    assert_eq!(next["result"]["text"], "2");

    session.send_json(&shutdown_request(43));
    let shutdown = session.read_json();
    assert_eq!(shutdown["result"]["type"], "shutdown");
    assert_eq!(session.wait_exit(EXIT_TIMEOUT).code(), Some(0));
    assert_clean_exit(&session);
    assert!(session.stderr_text().is_empty());
    sandbox.assert_no_state_files();
}

#[test]
fn serve_cancel_pending_eval_reports_cancelled_orders_reply_replays_and_ignores_late_events() {
    let sandbox = Sandbox::new("serve-cancel");
    let worker = FakeWorker::new();
    let py = worker.path();
    let mut session = sandbox.spawn_serve(&["serve", "--stdio", "--python", &py]);
    handshake(&mut session, 1);

    session.send_json(&eval_request(2, "sage: a = 5"));
    let assign = session.read_json();
    assert_eq!(assign["id"], 2);
    assert_eq!(assign["ok"], true);

    session.send_json(&eval_request(3, "sage: block_late()"));
    worker.wait_log_contains("\"code\":\"block_late()\"");

    session.send_json(&cancel_request(4, 3));
    let target_cancelled = session.read_json();
    assert_eq!(target_cancelled["id"], 3);
    assert_eq!(target_cancelled["ok"], false);
    assert_eq!(target_cancelled["error"]["kind"], "cancelled");
    let cancel = session.read_json();
    assert_eq!(cancel["id"], 4);
    assert_eq!(cancel["ok"], true);
    assert_eq!(cancel["result"]["type"], "cancel");
    assert_eq!(cancel["result"]["target_id"], 3);
    assert_eq!(cancel["result"]["cancelled"], true);

    // Wait until the detached old worker actually emits a stale result for the
    // cancelled request's internal id; the server must suppress it rather than
    // emitting a second completion or disrupting the next eval.
    worker.wait_log_contains("late-result-sent");

    // The next response must belong to the new eval, not a late cancelled
    // worker event; replaying `a = 5` restores the session after restart.
    session.send_json(&eval_request(5, "sage: a + 1"));
    let next_eval = session.read_json();
    assert_eq!(next_eval["id"], 5);
    assert_eq!(next_eval["ok"], true);
    assert_eq!(next_eval["result"]["text"], "6");
    worker.wait_log_contains("\"replay\":true");
    assert!(worker.start_count() >= 2, "worker restarted after cancel");

    session.send_json(&cancel_request(6, 5));
    let cancel_completed = session.read_json();
    assert_eq!(cancel_completed["id"], 6);
    assert_eq!(cancel_completed["ok"], true);
    assert_eq!(cancel_completed["result"]["type"], "cancel");
    assert_eq!(cancel_completed["result"]["target_id"], 5);
    assert_eq!(cancel_completed["result"]["cancelled"], false);

    session.send_json(&cancel_request(7, 999));
    let cancel_unknown = session.read_json();
    assert_eq!(cancel_unknown["id"], 7);
    assert_eq!(cancel_unknown["ok"], true);
    assert_eq!(cancel_unknown["result"]["target_id"], 999);
    assert_eq!(cancel_unknown["result"]["cancelled"], false);

    session.send_json(&shutdown_request(8));
    let shutdown = session.read_json();
    assert_eq!(shutdown["result"]["type"], "shutdown");
    assert_eq!(session.wait_exit(EXIT_TIMEOUT).code(), Some(0));
    assert_clean_exit(&session);
    assert!(session.stderr_text().is_empty());
    sandbox.assert_no_state_files();
}

#[test]
fn serve_eval_timeout_cancels_worker_ignores_late_result_and_stays_usable() {
    let sandbox = Sandbox::new("serve-timeout");
    let worker = FakeWorker::new();
    let py = worker.path();
    let mut session =
        sandbox.spawn_serve(&["serve", "--stdio", "--timeout-ms", "300", "--python", &py]);
    handshake(&mut session, 1);

    session.send_json(&eval_request(2, "sage: block_late()"));
    worker.wait_log_contains("\"code\":\"block_late()\"");
    let timeout = session.read_json_timeout(Duration::from_secs(10));
    assert_eq!(timeout["id"], 2);
    assert_eq!(timeout["ok"], false);
    assert_eq!(timeout["error"]["kind"], "timeout");
    assert!(timeout["error"]["message"]
        .as_str()
        .expect("timeout message")
        .contains("timed out after 300 ms"));

    // Wait for the detached old worker to emit its stale result after the
    // timeout/cancel; it must be suppressed and not complete id 2 or corrupt
    // the next eval.
    worker.wait_log_contains("late-result-sent");

    session.send_json(&eval_request(3, "1 + 2"));
    let next_eval = session.read_json();
    assert_eq!(next_eval["id"], 3);
    assert_eq!(next_eval["ok"], true);
    assert_eq!(next_eval["result"]["text"], "3");
    assert!(
        worker.start_count() >= 2,
        "timeout cancelled and restarted worker"
    );

    session.send_json(&shutdown_request(4));
    let shutdown = session.read_json();
    assert_eq!(shutdown["result"]["type"], "shutdown");
    assert_eq!(session.wait_exit(EXIT_TIMEOUT).code(), Some(0));
    assert_clean_exit(&session);
    assert!(session.stderr_text().is_empty());
    sandbox.assert_no_state_files();
}

#[test]
fn serve_oversized_output_returns_bounded_error_without_crashing_and_next_request_succeeds() {
    let sandbox = Sandbox::new("serve-oversized-output");
    let worker = FakeWorker::new();
    let py = worker.path();
    let mut session = sandbox.spawn_serve(&[
        "serve",
        "--stdio",
        "--max-output-bytes",
        "1024",
        "--python",
        &py,
    ]);
    session.send_json(&hello_request(1));
    let ready_line = session.read_line(READ_TIMEOUT);
    assert!(
        ready_line.len() < 1024,
        "ready line exceeded configured cap: {} bytes",
        ready_line.len() + 1
    );
    let ready: Value = serde_json::from_str(&ready_line).expect("ready JSON");
    assert_eq!(ready["id"], 1);
    assert_eq!(ready["ok"], true);
    assert_eq!(ready["result"]["type"], "ready");

    session.send_json(&eval_request(2, "sage: large()"));
    let oversized_line = session.read_line(READ_TIMEOUT);
    assert!(
        oversized_line.len() < 1024,
        "oversized error line exceeded cap: {} bytes",
        oversized_line.len() + 1
    );
    let oversized: Value = serde_json::from_str(&oversized_line).expect("oversized JSON");
    assert_eq!(oversized["id"], 2);
    assert_eq!(oversized["ok"], false);
    assert_eq!(oversized["error"]["kind"], "oversized");
    assert!(oversized["error"]["message"]
        .as_str()
        .expect("oversized message")
        .contains("1024"));

    session.send_json(&eval_request(3, "1 + 1"));
    let next_line = session.read_line(READ_TIMEOUT);
    assert!(next_line.len() < 1024);
    let next: Value = serde_json::from_str(&next_line).expect("next eval JSON");
    assert_eq!(next["id"], 3);
    assert_eq!(next["ok"], true);
    assert_eq!(next["result"]["text"], "2");

    session.send_json(&shutdown_request(4));
    let shutdown = session.read_json();
    assert_eq!(shutdown["result"]["type"], "shutdown");
    assert_eq!(session.wait_exit(EXIT_TIMEOUT).code(), Some(0));
    assert_clean_exit(&session);
    assert!(session.stderr_text().is_empty());
    sandbox.assert_no_state_files();
}

#[test]
fn serve_handshake_succeeds_at_minimum_max_output_bytes() {
    let sandbox = Sandbox::new("serve-min-output");
    let worker = FakeWorker::new();
    let py = worker.path();
    let mut session = sandbox.spawn_serve(&[
        "serve",
        "--stdio",
        "--max-output-bytes",
        "1024",
        "--python",
        &py,
    ]);

    session.send_json(&hello_request(1));
    let ready_line = session.read_line(READ_TIMEOUT);
    assert!(
        ready_line.len() < 1024,
        "ready line at minimum cap was {} bytes",
        ready_line.len() + 1
    );
    let ready: Value = serde_json::from_str(&ready_line).expect("ready JSON");
    assert_eq!(ready["id"], 1);
    assert_eq!(ready["ok"], true);
    assert_eq!(ready["result"]["type"], "ready");

    session.send_json(&json!({"id": 2, "method": "capabilities"}));
    let caps_line = session.read_line(READ_TIMEOUT);
    assert!(
        caps_line.len() < 1024,
        "capabilities line at minimum cap was {} bytes",
        caps_line.len() + 1
    );
    let caps: Value = serde_json::from_str(&caps_line).expect("capabilities JSON");
    assert_eq!(caps["id"], 2);
    assert_eq!(caps["ok"], true);
    assert_eq!(caps["result"]["type"], "capabilities");

    session.send_json(&shutdown_request(3));
    let shutdown = session.read_json();
    assert_eq!(shutdown["result"]["type"], "shutdown");
    assert_eq!(session.wait_exit(EXIT_TIMEOUT).code(), Some(0));
    assert_clean_exit(&session);
    assert!(session.stderr_text().is_empty());
    sandbox.assert_no_state_files();
}

#[test]
fn serve_malformed_runtime_json_line_returns_protocol_error_and_continues() {
    let sandbox = Sandbox::new("serve-malformed");
    let worker = FakeWorker::new();
    let py = worker.path();
    let mut session = sandbox.spawn_serve(&["serve", "--stdio", "--python", &py]);
    handshake(&mut session, 1);

    session.send_line("{broken");
    let malformed = session.read_json();
    assert_eq!(malformed["id"], Value::Null);
    assert_eq!(malformed["ok"], false);
    assert_eq!(malformed["error"]["kind"], "protocol");

    session.send_json(&eval_request(2, "1 + 1"));
    let eval = session.read_json();
    assert_eq!(eval["id"], 2);
    assert_eq!(eval["ok"], true);
    assert_eq!(eval["result"]["text"], "2");

    session.send_json(&shutdown_request(3));
    let shutdown = session.read_json();
    assert_eq!(shutdown["result"]["type"], "shutdown");
    assert_eq!(session.wait_exit(EXIT_TIMEOUT).code(), Some(0));
    assert_clean_exit(&session);
    assert!(session.stderr_text().is_empty());
    sandbox.assert_no_state_files();
}

#[test]
fn serve_shutdown_cancels_pending_eval_first_and_exits_0() {
    let sandbox = Sandbox::new("serve-shutdown");
    let worker = FakeWorker::new();
    let py = worker.path();
    let mut session = sandbox.spawn_serve(&["serve", "--stdio", "--python", &py]);
    handshake(&mut session, 1);

    session.send_json(&eval_request(2, "sage: block()"));
    worker.wait_log_contains("\"code\":\"block()\"");
    session.send_json(&shutdown_request(3));

    let cancelled = session.read_json();
    assert_eq!(cancelled["id"], 2);
    assert_eq!(cancelled["ok"], false);
    assert_eq!(cancelled["error"]["kind"], "cancelled");
    let shutdown = session.read_json();
    assert_eq!(shutdown["id"], 3);
    assert_eq!(shutdown["ok"], true);
    assert_eq!(shutdown["result"]["type"], "shutdown");

    // Shutdown exits even though stdin stays open.
    assert_eq!(session.wait_exit(EXIT_TIMEOUT).code(), Some(0));
    assert_clean_exit(&session);
    assert!(session.stderr_text().is_empty());
    sandbox.assert_no_state_files();
}

#[test]
fn serve_eof_exits_0_and_cancels_pending_eval() {
    let sandbox = Sandbox::new("serve-eof");
    let worker = FakeWorker::new();
    let py = worker.path();

    let mut session = sandbox.spawn_serve(&["serve", "--stdio", "--python", &py]);
    handshake(&mut session, 1);
    session.send_json(&eval_request(2, "sage: block()"));
    worker.wait_log_contains("\"code\":\"block()\"");
    session.close_stdin();
    let cancelled = session.read_json();
    assert_eq!(cancelled["id"], 2);
    assert_eq!(cancelled["ok"], false);
    assert_eq!(cancelled["error"]["kind"], "cancelled");
    assert_eq!(session.wait_exit(EXIT_TIMEOUT).code(), Some(0));
    assert_clean_exit(&session);
    assert!(session.stderr_text().is_empty());

    let mut idle = sandbox.spawn_serve(&["serve", "--stdio", "--python", &py]);
    handshake(&mut idle, 1);
    idle.close_stdin();
    assert_eq!(idle.wait_exit(EXIT_TIMEOUT).code(), Some(0));
    assert_clean_exit(&idle);
    assert!(idle.stderr_text().is_empty());
    sandbox.assert_no_state_files();
}

#[test]
fn serve_backend_startup_failure_exits_3() {
    let sandbox = Sandbox::new("serve-startup-fail");
    let fail_dir = TempDir::new("serve-startup-script");
    let script = fail_dir.path().join("startup-fail.sh");
    fs::write(
        &script,
        "#!/bin/sh\nif [ \"$1\" = \"-c\" ]; then exit 0; fi\nexit 1\n",
    )
    .expect("write startup-fail script");
    make_executable(&script);
    let py = script.display().to_string();

    let output = sandbox.run(&["serve", "--stdio", "--python", &py]);
    assert_eq!(
        output.status.code(),
        Some(3),
        "stdout: {:?}; stderr: {:?}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stdout.is_empty(),
        "serve wrote stdout on startup failure"
    );
    assert!(
        !output.stderr.is_empty(),
        "startup failure needs stderr diagnostic"
    );
    sandbox.assert_no_state_files();
}

#[test]
fn serve_bad_args_and_missing_stdio_exit_2() {
    let sandbox = Sandbox::new("serve-usage");
    let cases: &[&[&str]] = &[
        &["serve"],
        &["serve", "--stdio", "--backend", "maxima"],
        &["serve", "--stdio", "--backend", "nope"],
        &["serve", "--stdio", "--timeout-ms", "0"],
        &["serve", "--stdio", "--max-output-bytes", "1023"],
        &["serve", "--stdio", "--max-output-bytes", "not-a-number"],
        &[
            "serve",
            "--stdio",
            "--python",
            "/tmp/a",
            "--executable",
            "/tmp/b",
        ],
    ];
    for args in cases {
        let output = sandbox.run(args);
        assert_eq!(
            output.status.code(),
            Some(2),
            "args {args:?} should exit 2; stdout: {:?}; stderr: {:?}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            output.stdout.is_empty(),
            "args {args:?} wrote stdout: {:?}",
            String::from_utf8_lossy(&output.stdout)
        );
        assert!(
            !output.stderr.is_empty(),
            "args {args:?} should print a diagnostic"
        );
    }
    sandbox.assert_no_state_files();
}

#[test]
fn serve_ready_works_with_short_request_timeout_and_leaves_no_state() {
    let sandbox = Sandbox::new("serve-short-timeout");
    let worker = FakeWorker::new();
    let py = worker.path();
    let mut session =
        sandbox.spawn_serve(&["serve", "--stdio", "--timeout-ms", "1", "--python", &py]);

    let ready = handshake(&mut session, 1);
    assert_eq!(ready["result"]["backend_id"], "sage");
    assert_eq!(ready["result"]["backend_version"], "10.10");

    session.send_json(&json!({"id": 2, "method": "capabilities"}));
    let caps = session.read_json();
    assert_eq!(caps["ok"], true);
    assert_eq!(caps["result"]["type"], "capabilities");

    session.send_json(&shutdown_request(3));
    let shutdown = session.read_json();
    assert_eq!(shutdown["result"]["type"], "shutdown");
    assert_eq!(session.wait_exit(EXIT_TIMEOUT).code(), Some(0));
    assert_clean_exit(&session);
    assert!(session.stderr_text().is_empty());
    sandbox.assert_no_state_files();
}
