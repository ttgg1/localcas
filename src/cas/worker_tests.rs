use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::cas::protocol::EvalKind;
use crate::cas::{
    BackendCapabilities, BackendEvent, BackendHandle, BackendId, BackendRequest, BackendStatus,
};

const EVENT_TIMEOUT: Duration = Duration::from_secs(5);
static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

const FAKE_WORKER_TEMPLATE: &str = r#"#!/bin/sh
if [ "$1" = "-c" ]; then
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
        *'"code":"die()"'*)
          exit 1
          ;;
        *'"code":"mismatch()"'*)
          printf '%s\n' '{"type":"result","id":999,"ok":true}'
          ;;
        *)
          printf '%s\n' "{\"type\":\"result\",\"id\":$id,\"ok\":true,\"latex\":\"2\",\"text\":\"ok\"}"
          ;;
      esac
      ;;
  esac
done
"#;

struct FakeSageWorker {
    dir: PathBuf,
    script: PathBuf,
    log: PathBuf,
}

impl FakeSageWorker {
    fn new() -> Self {
        use std::os::unix::fs::PermissionsExt;

        let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "localcas-worker-test-{}-{nanos}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("fake-worker.sh");
        let log = dir.join("requests.log");
        let body = FAKE_WORKER_TEMPLATE.replace("__LOG__", &log.display().to_string());
        std::fs::write(&script, body).expect("write fake worker");
        let mut permissions = std::fs::metadata(&script).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&script, permissions).unwrap();
        Self { dir, script, log }
    }

    fn spawn(&self) -> BackendHandle {
        BackendHandle::spawn_sage(
            Some(self.script.to_string_lossy().into_owned()),
            self.dir.clone(),
            Arc::new(|| {}),
        )
    }

    fn log_text(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_default()
    }
}

impl Drop for FakeSageWorker {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn next_event(handle: &BackendHandle) -> BackendEvent {
    handle
        .events()
        .recv_timeout(EVENT_TIMEOUT)
        .expect("timed out waiting for backend event")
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

fn expect_sage_startup(handle: &BackendHandle) {
    assert!(matches!(
        next_event(handle),
        BackendEvent::Status(BackendStatus::Starting)
    ));
    match next_event(handle) {
        BackendEvent::Status(BackendStatus::Ready { version }) => assert_eq!(version, "10.10"),
        other => panic!("expected Ready status, got {other:?}"),
    }
    match next_event(handle) {
        BackendEvent::ConstantsLoaded { outcome } => {
            let catalog = outcome.expect("unavailable catalog is Ok");
            assert!(!catalog.available);
            assert_eq!(catalog.scipy_entries().count(), 0);
            assert_eq!(catalog.sage_entries().count(), 12);
        }
        other => panic!("expected ConstantsLoaded, got {other:?}"),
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

#[test]
fn sage_adapter_reports_descriptor_and_preserves_lifecycle_and_constants() {
    let worker = FakeSageWorker::new();
    let handle = worker.spawn();

    assert_eq!(handle.id(), BackendId::Sage);
    assert_eq!(handle.descriptor().id, BackendId::Sage);
    assert_eq!(handle.descriptor().display_name, "SageMath");
    assert_eq!(handle.capabilities(), BackendCapabilities::sage());
    assert_eq!(
        handle.descriptor().capabilities,
        BackendCapabilities::sage()
    );
    assert_eq!(handle.submitted_count(), 0);

    expect_sage_startup(&handle);

    handle.submit(request(1, EvalKind::Expression, "1+1", None));
    handle.submit(request(2, EvalKind::Expression, "2+2", None));
    for expected_id in [1_u64, 2] {
        assert!(matches!(
            next_event(&handle),
            BackendEvent::Started { id } if id == expected_id
        ));
        match next_event(&handle) {
            BackendEvent::Completed { id, outcome } => {
                assert_eq!(id, expected_id);
                let result = outcome.expect("result");
                assert!(result.ok);
                assert_eq!(result.latex.as_deref(), Some("2"));
            }
            other => panic!("expected Completed for {expected_id}, got {other:?}"),
        }
    }
    assert_eq!(handle.submitted_count(), 2);

    // Explicit refresh fetches once more for the same generation.
    handle.refresh_constants();
    match next_event(&handle) {
        BackendEvent::ConstantsLoaded { outcome } => {
            assert!(!outcome.expect("catalog").available);
        }
        other => panic!("expected ConstantsLoaded, got {other:?}"),
    }
    assert!(handle.events().try_recv().is_err());

    let log = worker.log_text();
    assert_eq!(
        log.matches(r#""type":"constants""#).count(),
        2,
        "expected one automatic and one explicit constants request:\n{log}"
    );
    assert!(log.contains(r#""type":"ping""#));
    assert!(log.contains(r#""code":"1+1""#));
    assert!(log.contains(r#""code":"2+2""#));

    handle.shutdown();
}

#[test]
fn sage_adapter_cancel_replays_assignment_strictly_and_runs_fifo_queue() {
    let worker = FakeSageWorker::new();
    let handle = worker.spawn();
    expect_sage_startup(&handle);

    handle.submit(request(1, EvalKind::Assignment, "a = 1", Some("a")));
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Started { id: 1 }
    ));
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Completed {
            id: 1,
            outcome: Ok(_)
        }
    ));

    // id 2 blocks in the worker; id 3 waits in the FIFO queue.
    handle.submit(request(2, EvalKind::Expression, "block()", None));
    handle.submit(request(3, EvalKind::Expression, "1+1", None));
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Started { id: 2 }
    ));

    handle.cancel(2);
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Cancelled { id: 2 }
    ));
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Status(BackendStatus::Restarting)
    ));

    let mut saw_ready_replay = false;
    let mut completed_3 = None;
    let deadline = Instant::now() + EVENT_TIMEOUT;
    while completed_3.is_none() {
        let remaining = deadline.saturating_duration_since(Instant::now());
        assert!(!remaining.is_zero(), "timed out waiting for queued request");
        match handle.events().recv_timeout(remaining).unwrap() {
            BackendEvent::Status(BackendStatus::Ready { version }) => {
                assert_eq!(version, "10.10");
                saw_ready_replay = true;
            }
            BackendEvent::Started { id: 3 } => {
                assert!(
                    saw_ready_replay,
                    "queued request started before replay Ready"
                );
            }
            BackendEvent::Completed { id: 2, .. } => {
                panic!("cancelled running request must not complete")
            }
            BackendEvent::Completed { id: 3, outcome } => {
                completed_3 = Some(outcome);
            }
            _ => {}
        }
    }
    let result = completed_3.expect("completed outcome").expect("result");
    assert!(result.ok);
    assert_eq!(result.latex.as_deref(), Some("2"));

    let log = worker.log_text();
    let replays: Vec<&str> = log
        .lines()
        .filter(|line| line.contains(r#""replay":true"#))
        .collect();
    assert_eq!(
        replays.len(),
        1,
        "expected one replay request, got {replays:?}\n{log}"
    );
    assert!(replays[0].contains(r#""id":18446744073709551615"#));
    assert!(replays[0].contains(r#""code":"a = 1""#));
    assert!(replays[0].contains(r#""name":"a""#));

    handle.shutdown();
}

#[test]
fn sage_adapter_enforces_request_ids_and_recovers_from_unexpected_death() {
    let worker = FakeSageWorker::new();
    let handle = worker.spawn();
    expect_sage_startup(&handle);

    handle.submit(request(7, EvalKind::Expression, "mismatch()", None));
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Started { id: 7 }
    ));
    match next_event(&handle) {
        BackendEvent::Completed { id: 7, outcome } => {
            let message = outcome.expect_err("mismatched id must fail the request");
            assert!(
                message.contains("response id 999 did not match request id 7"),
                "unexpected mismatch message: {message}"
            );
        }
        other => panic!("expected Completed failure, got {other:?}"),
    }
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Status(BackendStatus::Error(message))
            if message.contains("response id 999 did not match request id 7")
    ));
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Status(BackendStatus::Restarting)
    ));
    wait_for_event(&handle, "ready after id mismatch", |event| {
        matches!(event, BackendEvent::Status(BackendStatus::Ready { .. }))
    });
    wait_for_event(&handle, "constants after id mismatch", |event| {
        matches!(event, BackendEvent::ConstantsLoaded { .. })
    });

    handle.submit(request(8, EvalKind::Expression, "die()", None));
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Started { id: 8 }
    ));
    match next_event(&handle) {
        BackendEvent::Completed { id: 8, outcome } => {
            assert_eq!(outcome, Err("worker closed stdout".to_string()));
        }
        other => panic!("expected Completed death failure, got {other:?}"),
    }
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Status(BackendStatus::Error(message))
            if message == "worker closed stdout"
    ));
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Status(BackendStatus::Restarting)
    ));
    wait_for_event(&handle, "ready after death", |event| {
        matches!(event, BackendEvent::Status(BackendStatus::Ready { .. }))
    });
    wait_for_event(&handle, "constants after death", |event| {
        matches!(event, BackendEvent::ConstantsLoaded { .. })
    });

    handle.submit(request(9, EvalKind::Expression, "1+1", None));
    assert!(matches!(
        next_event(&handle),
        BackendEvent::Started { id: 9 }
    ));
    match next_event(&handle) {
        BackendEvent::Completed { id: 9, outcome } => {
            assert!(outcome.expect("result").ok);
        }
        other => panic!("expected Completed after recovery, got {other:?}"),
    }

    let pings = worker.log_text().matches(r#""type":"ping""#).count();
    assert_eq!(pings, 3, "expected initial handshake plus two restarts");

    handle.shutdown();
}

#[test]
fn sage_spawn_accepts_temp_paths() {
    // Keep Path import used on all test builds and ensure plot dir creation.
    let dir: PathBuf = std::env::temp_dir().join(format!(
        "localcas-worker-plot-{}-{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let worker = FakeSageWorker::new();
    let handle = BackendHandle::spawn_sage(
        Some(worker.script.to_string_lossy().into_owned()),
        dir.clone(),
        Arc::new(|| {}),
    );
    expect_sage_startup(&handle);
    assert!(Path::new(&dir).is_dir());
    handle.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}
