use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

pub const READ_TIMEOUT: Duration = Duration::from_secs(60);
pub const EXIT_TIMEOUT: Duration = Duration::from_secs(30);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        // Keep the sandbox root short: SageMath's GAP probe wraps long paths
        // at terminal width and misparses HOME paths that exceed 80 columns.
        let tag: String = label.chars().take(8).collect();
        let path = std::env::temp_dir().join(format!("lc-{tag}-{}-{n}", std::process::id()));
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

pub struct Sandbox {
    _work: TempDir,
    home: PathBuf,
    config: PathBuf,
    data: PathBuf,
    cache: PathBuf,
    tmp: PathBuf,
}

impl Sandbox {
    pub fn new(label: &str) -> Self {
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

    pub fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().expect("run localcas CLI")
    }

    pub fn spawn_serve(&self, args: &[&str]) -> ServeSession {
        ServeSession::spawn(self.command(args))
    }

    pub fn assert_no_state_files(&self) {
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
            .filter(|name| name.to_string_lossy().starts_with("localcas-cli-"))
            .collect::<Vec<_>>();
        assert!(
            leftovers.is_empty(),
            "CLI left temporary plot dirs behind: {leftovers:?}"
        );
    }
}

pub struct ServeSession {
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

    pub fn send_json(&mut self, value: &Value) {
        let line = serde_json::to_string(value).expect("serialize request");
        let stdin = self.stdin.as_mut().expect("serve stdin still open");
        stdin
            .write_all(line.as_bytes())
            .expect("write stdin line bytes");
        stdin.write_all(b"\n").expect("write stdin newline");
        stdin.flush().expect("flush stdin line");
    }

    pub fn read_json(&mut self) -> Value {
        let line = match self.lines.recv_timeout(READ_TIMEOUT) {
            Ok(line) => {
                self.consumed += 1;
                line
            }
            Err(err) => panic!(
                "timed out waiting for stdout line ({err}); stderr: {:?}",
                self.stderr_text()
            ),
        };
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

    pub fn stderr_text(&self) -> String {
        String::from_utf8_lossy(&self.stderr_all.lock().expect("stderr collection lock"))
            .into_owned()
    }

    pub fn wait_exit(&mut self, timeout: Duration) -> ExitStatus {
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

    pub fn assert_clean_protocol_stdout(&self) {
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
        let total = lines.len();
        assert_eq!(
            self.consumed, total,
            "unexpected extra stdout lines: {lines:?}"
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

pub fn hello_request(id: u64) -> Value {
    json!({"id": id, "method": "hello", "params": {"protocol_version": 1}})
}

pub fn shutdown_request(id: u64) -> Value {
    json!({"id": id, "method": "shutdown"})
}

pub fn eval_request(id: u64, input: &str) -> Value {
    json!({"id": id, "method": "eval", "params": {"input": input}})
}

pub fn cancel_request(id: u64, target_id: u64) -> Value {
    json!({"id": id, "method": "cancel", "params": {"target_id": target_id}})
}

pub fn handshake(session: &mut ServeSession, id: u64) -> Value {
    session.send_json(&hello_request(id));
    let ready = session.read_json();
    assert_eq!(ready["id"], id);
    assert_eq!(ready["ok"], true);
    assert_eq!(ready["result"]["type"], "ready");
    ready
}

pub fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

pub fn json_line(output: &Output) -> Value {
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

pub fn probe_backend(backend: &str) -> Result<(), String> {
    match backend {
        "sage" => localcas::sage::discover_interpreter(None).map(|_| ()),
        "sympy" => localcas::cas::sympy::discover_interpreter(None).map(|_| ()),
        other => Err(format!("unknown backend {other}")),
    }
}
