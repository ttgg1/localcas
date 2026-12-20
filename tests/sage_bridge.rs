use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::Arc;
use std::time::{Duration, Instant};

use localcas::app::scheme::{plot_style, scheme_by_id};
use localcas::render::decode_png;
use localcas::sage::{
    BridgeEvent, BridgeHandle, BridgeResult, BridgeStatus, EvalKind, EvalRequest,
};

const WAIT_TIMEOUT: Duration = Duration::from_secs(90);

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct Harness {
    bridge: BridgeHandle,
    plot_dir: PathBuf,
    log: Vec<BridgeEvent>,
}

impl Harness {
    fn spawn() -> Self {
        let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let plot_dir =
            std::env::temp_dir().join(format!("localcas-sage-bridge-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&plot_dir);
        let bridge = BridgeHandle::spawn(None, plot_dir.clone(), Arc::new(|| {}));
        Self {
            bridge,
            plot_dir,
            log: Vec::new(),
        }
    }

    fn wait_for(&mut self, description: &str, pred: impl Fn(&BridgeEvent) -> bool) -> BridgeEvent {
        let deadline = Instant::now() + WAIT_TIMEOUT;
        loop {
            let now = Instant::now();
            if now >= deadline {
                panic!(
                    "timed out waiting for {description}; events so far: {:#?}",
                    self.log
                );
            }
            match self.bridge.events().recv_timeout(deadline - now) {
                Ok(event) => {
                    self.log.push(event.clone());
                    if pred(&event) {
                        return event;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    panic!(
                        "timed out waiting for {description}; events so far: {:#?}",
                        self.log
                    );
                }
                Err(RecvTimeoutError::Disconnected) => {
                    panic!(
                        "bridge event channel disconnected while waiting for {description}; events so far: {:#?}",
                        self.log
                    );
                }
            }
        }
    }

    fn submit(&self, request: EvalRequest) {
        self.bridge.submit(request);
    }

    fn cancel(&self, id: u64) {
        self.bridge.cancel(id);
    }

    fn drain_for(&mut self, duration: Duration) -> Vec<BridgeEvent> {
        let deadline = Instant::now() + duration;
        let mut extra = Vec::new();
        loop {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            match self.bridge.events().recv_timeout(deadline - now) {
                Ok(event) => {
                    self.log.push(event.clone());
                    extra.push(event);
                }
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        extra
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.bridge.shutdown();
        let _ = std::fs::remove_dir_all(&self.plot_dir);
    }
}

fn eval_req(id: u64, kind: EvalKind, code: &str, name: Option<&str>) -> EvalRequest {
    EvalRequest {
        id,
        kind,
        code: code.to_string(),
        name: name.map(str::to_string),
        plot_path: None,
        plot_style: None,
    }
}

fn expect_ready(h: &mut Harness) -> String {
    let event = h.wait_for("Status(Ready)", |e| {
        matches!(e, BridgeEvent::Status(BridgeStatus::Ready { .. }))
    });
    match event {
        BridgeEvent::Status(BridgeStatus::Ready { version }) => version,
        _ => unreachable!(),
    }
}

fn expect_started(h: &mut Harness, id: u64) {
    h.wait_for(
        &format!("Started id {id}"),
        |e| matches!(e, BridgeEvent::Started { id: got } if *got == id),
    );
}

fn expect_cancelled(h: &mut Harness, id: u64) {
    h.wait_for(
        &format!("Cancelled id {id}"),
        |e| matches!(e, BridgeEvent::Cancelled { id: got } if *got == id),
    );
}

fn expect_completed(h: &mut Harness, id: u64) -> Result<BridgeResult, String> {
    let event = h.wait_for(
        &format!("Completed id {id}"),
        |e| matches!(e, BridgeEvent::Completed { id: got, .. } if *got == id),
    );
    match event {
        BridgeEvent::Completed { id: got, outcome } => {
            assert_eq!(got, id);
            outcome
        }
        _ => unreachable!(),
    }
}

#[test]
fn evaluates_and_survives_protocol_errors() {
    let mut h = Harness::spawn();
    let version = expect_ready(&mut h);
    assert!(!version.is_empty(), "Sage version must be non-empty");

    h.submit(eval_req(
        1,
        EvalKind::Expression,
        "integrate(1/(1+x**2), x)",
        None,
    ));
    expect_started(&mut h, 1);
    let result = expect_completed(&mut h, 1).expect("integral should complete Ok");
    assert!(result.ok, "integral failed: {:?}", result.error);
    assert_eq!(result.latex.as_deref(), Some(r"\arctan\left(x\right)"));

    h.submit(eval_req(2, EvalKind::Expression, "1/0", None));
    expect_started(&mut h, 2);
    let result = expect_completed(&mut h, 2).expect("1/0 is a protocol-level failure, not Err");
    assert!(!result.ok, "1/0 must fail");
    let error = result.error.expect("failed eval must include error");
    assert_eq!(error.kind, "ZeroDivisionError");

    h.submit(eval_req(3, EvalKind::Expression, "2+2", None));
    expect_started(&mut h, 3);
    let result = expect_completed(&mut h, 3).expect("worker should survive evaluation error");
    assert!(result.ok, "2+2 failed: {:?}", result.error);
    assert_eq!(result.latex.as_deref(), Some("4"));
}

#[test]
fn cancel_running_replays_assignments_and_runs_queue_in_order() {
    let mut h = Harness::spawn();
    expect_ready(&mut h);

    h.submit(eval_req(1, EvalKind::Assignment, "5", Some("a")));
    expect_started(&mut h, 1);
    let result = expect_completed(&mut h, 1).expect("assignment should complete Ok");
    assert!(result.ok, "assignment failed: {:?}", result.error);

    h.submit(eval_req(
        2,
        EvalKind::Raw,
        "import time; time.sleep(30)",
        None,
    ));
    expect_started(&mut h, 2);

    h.submit(eval_req(3, EvalKind::Expression, "a+1", None));
    h.submit(eval_req(4, EvalKind::Expression, "a+2", None));

    // Cancelling queued id 3 must not disturb running id 2 or trigger a restart.
    h.cancel(3);
    expect_cancelled(&mut h, 3);
    let events_between = h.drain_for(Duration::from_millis(200));
    assert!(
        events_between.is_empty(),
        "cancelling queued id 3 emitted unexpected events: {events_between:#?}"
    );

    // Cancelling running id 2 kills the worker; the supervisor restarts, replays
    // `a = 5` silently, and then runs queued id 4.
    h.cancel(2);
    expect_cancelled(&mut h, 2);
    expect_started(&mut h, 4);
    let result = expect_completed(&mut h, 4).expect("queued request should complete Ok");
    assert!(result.ok, "a+2 failed: {:?}", result.error);
    assert_eq!(result.latex.as_deref(), Some("7"));

    let stale = h.drain_for(Duration::from_millis(200));
    assert!(
        stale.is_empty(),
        "unexpected stale events after id 4 completed: {stale:#?}"
    );

    let cancel_2 = h
        .log
        .iter()
        .position(|e| matches!(e, BridgeEvent::Cancelled { id } if *id == 2))
        .expect("Cancelled id 2 must be logged");
    let tail = &h.log[cancel_2 + 1..];
    assert!(matches!(
        tail.first(),
        Some(BridgeEvent::Status(BridgeStatus::Restarting))
    ));
    assert!(matches!(
        tail.get(1),
        Some(BridgeEvent::Status(BridgeStatus::Ready { .. }))
    ));
    assert!(matches!(tail.get(2), Some(BridgeEvent::Started { id }) if *id == 4));
    assert!(matches!(
        tail.get(3),
        Some(BridgeEvent::Completed { id: 4, .. })
    ));
    assert_eq!(
        tail.len(),
        4,
        "unexpected events after cancelling running id 2: {tail:#?}"
    );

    assert!(
        !h.log
            .iter()
            .any(|e| matches!(e, BridgeEvent::Started { id } if *id == 3)),
        "cancelled queued request must not start: {:#?}",
        h.log
    );
    assert!(
        !h.log
            .iter()
            .any(|e| matches!(e, BridgeEvent::Completed { id, .. } if *id == 2 || *id == 3)),
        "stale completion for cancelled request: {:#?}",
        h.log
    );
}

#[test]
fn unexpected_worker_death_fails_running_request_restarts_and_continues_queue() {
    let mut h = Harness::spawn();
    expect_ready(&mut h);

    h.submit(eval_req(20, EvalKind::Assignment, "5", Some("a")));
    expect_started(&mut h, 20);
    let result = expect_completed(&mut h, 20).expect("assignment should complete Ok");
    assert!(result.ok, "assignment failed: {:?}", result.error);

    h.submit(eval_req(21, EvalKind::Raw, "import os; os._exit(0)", None));
    expect_started(&mut h, 21);
    h.submit(eval_req(22, EvalKind::Expression, "a+3", None));

    let outcome = expect_completed(&mut h, 21);
    assert!(
        outcome.is_err(),
        "worker death must complete the running request with Err, got {outcome:?}"
    );
    expect_started(&mut h, 22);
    let result =
        expect_completed(&mut h, 22).expect("queued request should complete after restart");
    assert!(result.ok, "a+3 failed: {:?}", result.error);
    assert_eq!(result.latex.as_deref(), Some("8"));

    let stale = h.drain_for(Duration::from_millis(200));
    assert!(
        stale.is_empty(),
        "unexpected events after id 22 completed: {stale:#?}"
    );

    let completed_21 = h
        .log
        .iter()
        .position(|e| matches!(e, BridgeEvent::Completed { id, .. } if *id == 21))
        .expect("Completed id 21 must be logged");
    let tail = &h.log[completed_21 + 1..];
    assert!(matches!(
        tail.first(),
        Some(BridgeEvent::Status(BridgeStatus::Error(_)))
    ));
    assert!(matches!(
        tail.get(1),
        Some(BridgeEvent::Status(BridgeStatus::Restarting))
    ));
    assert!(matches!(
        tail.get(2),
        Some(BridgeEvent::Status(BridgeStatus::Ready { .. }))
    ));
    assert!(matches!(tail.get(3), Some(BridgeEvent::Started { id }) if *id == 22));
    assert!(matches!(
        tail.get(4),
        Some(BridgeEvent::Completed { id: 22, .. })
    ));
    assert_eq!(
        tail.len(),
        5,
        "unexpected events after unexpected worker death: {tail:#?}"
    );
}

#[test]
fn styled_plot_roundtrip_follows_requested_style_and_legacy_default_works() {
    let mut h = Harness::spawn();
    expect_ready(&mut h);

    let dark = plot_style(&scheme_by_id("dark_laboratory"));
    let light = plot_style(&scheme_by_id("white_paper"));
    assert_ne!(dark.background, light.background);
    assert_ne!(dark.curve, light.curve);
    for (name, style) in [("dark", dark), ("light", light)] {
        assert!(
            style.curve[0] != style.curve[1] || style.curve[1] != style.curve[2],
            "{name} curve should be colored, not grayscale"
        );
    }

    let dark_path = h.plot_dir.join("styled-dark.png");
    h.submit(EvalRequest {
        id: 30,
        kind: EvalKind::Plot,
        code: "plot(sin(x), (x, -5, 5))".into(),
        name: None,
        plot_path: Some(dark_path.to_string_lossy().into_owned()),
        plot_style: Some(dark),
    });
    expect_started(&mut h, 30);
    let result = expect_completed(&mut h, 30).expect("styled dark plot should complete Ok");
    assert!(result.ok, "styled dark plot failed: {:?}", result.error);
    assert_eq!(
        result.image_path.as_deref(),
        Some(dark_path.to_string_lossy().as_ref())
    );
    let dark_img = decode_png(&dark_path).expect("styled dark plot decodes");
    assert!(
        dark_img.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255),
        "worker must composite the plot onto its background"
    );
    assert!(dark_img
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .any(|p| p[3] == 255 && p[..3] == dark.background));
    assert!(dark_img.rgba.as_chunks::<4>().0.iter().any(|p| {
        p[3] == 255 && p[0] == dark.curve[0] && p[1] == dark.curve[1] && p[2] == dark.curve[2]
    }));

    let light_path = h.plot_dir.join("styled-light.png");
    h.submit(EvalRequest {
        id: 31,
        kind: EvalKind::Plot,
        code: "plot(sin(x), (x, -5, 5))".into(),
        name: None,
        plot_path: Some(light_path.to_string_lossy().into_owned()),
        plot_style: Some(light),
    });
    expect_started(&mut h, 31);
    let result = expect_completed(&mut h, 31).expect("styled light plot should complete Ok");
    assert!(result.ok, "styled light plot failed: {:?}", result.error);
    assert_eq!(
        result.image_path.as_deref(),
        Some(light_path.to_string_lossy().as_ref())
    );
    let light_img = decode_png(&light_path).expect("styled light plot decodes");
    assert!(light_img
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .all(|p| p[3] == 255));
    assert!(light_img
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .any(|p| p[3] == 255 && p[..3] == light.background));
    assert!(light_img.rgba.as_chunks::<4>().0.iter().any(|p| {
        p[3] == 255 && p[0] == light.curve[0] && p[1] == light.curve[1] && p[2] == light.curve[2]
    }));
    assert!(
        !light_img
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[3] == 255 && p[..3] == dark.background),
        "light plot must not use the dark background"
    );
    assert_ne!(dark_img.rgba, light_img.rgba);

    // Default/legacy styling still works when no plot_style is sent.
    let legacy_path = h.plot_dir.join("legacy.png");
    h.submit(EvalRequest {
        id: 32,
        kind: EvalKind::Plot,
        code: "plot(sin(x), (x, -5, 5))".into(),
        name: None,
        plot_path: Some(legacy_path.to_string_lossy().into_owned()),
        plot_style: None,
    });
    expect_started(&mut h, 32);
    let result = expect_completed(&mut h, 32).expect("legacy plot should complete Ok");
    assert!(result.ok, "legacy plot failed: {:?}", result.error);
    let legacy_img = decode_png(&legacy_path).expect("legacy plot decodes");
    assert!(legacy_img.width > 0 && legacy_img.height > 0);
}

#[test]
fn cancel_running_replays_raw_variables_and_functions() {
    let mut h = Harness::spawn();
    expect_ready(&mut h);

    // Raw successful runs define state that friendly assignments depend on.
    h.submit(eval_req(40, EvalKind::Raw, "rawvar = 2", None));
    expect_started(&mut h, 40);
    assert!(
        expect_completed(&mut h, 40)
            .expect("raw assignment should complete Ok")
            .ok
    );

    h.submit(eval_req(41, EvalKind::Assignment, "rawvar+1", Some("a")));
    expect_started(&mut h, 41);
    let result = expect_completed(&mut h, 41).expect("friendly assignment should complete Ok");
    assert!(result.ok, "a = rawvar + 1 failed: {:?}", result.error);
    assert_eq!(result.latex.as_deref(), Some("3"));

    h.submit(eval_req(
        42,
        EvalKind::Raw,
        "def rawf(t): return t**2",
        None,
    ));
    expect_started(&mut h, 42);
    let result = expect_completed(&mut h, 42).expect("raw function definition should complete Ok");
    assert!(result.ok, "raw def failed: {:?}", result.error);

    h.submit(eval_req(43, EvalKind::Assignment, "rawf(3)", Some("b")));
    expect_started(&mut h, 43);
    let result = expect_completed(&mut h, 43).expect("friendly assignment should complete Ok");
    assert!(result.ok, "b = rawf(3) failed: {:?}", result.error);
    assert_eq!(result.latex.as_deref(), Some("9"));

    // Cancel a slow raw request, forcing restart + replay of raw and friendly state.
    h.submit(eval_req(
        44,
        EvalKind::Raw,
        "import time; time.sleep(30)",
        None,
    ));
    expect_started(&mut h, 44);
    h.submit(eval_req(45, EvalKind::Expression, "a+rawvar", None));
    h.cancel(44);
    expect_cancelled(&mut h, 44);
    expect_started(&mut h, 45);
    let result =
        expect_completed(&mut h, 45).expect("queued compatible expression should complete Ok");
    assert!(
        result.ok,
        "a+rawvar after replay failed: {:?}",
        result.error
    );
    assert_eq!(result.latex.as_deref(), Some("5"));

    h.submit(eval_req(46, EvalKind::Expression, "b", None));
    expect_started(&mut h, 46);
    let result = expect_completed(&mut h, 46).expect("replayed function should be usable");
    assert!(result.ok, "b after replay failed: {:?}", result.error);
    assert_eq!(result.latex.as_deref(), Some("9"));

    h.submit(eval_req(47, EvalKind::Expression, "rawvar", None));
    expect_started(&mut h, 47);
    let result = expect_completed(&mut h, 47).expect("replayed raw variable should be usable");
    assert!(result.ok, "rawvar after replay failed: {:?}", result.error);
    assert_eq!(result.latex.as_deref(), Some("2"));
}

#[test]
fn cancel_running_replays_ode_assignment() {
    let mut h = Harness::spawn();
    expect_ready(&mut h);

    let compiled = localcas::mathlang::compile("a = ode(y' = k*y, y, x)")
        .expect("ODE assignment should compile");
    h.submit(eval_req(
        70,
        EvalKind::Assignment,
        &compiled.sage_code,
        Some("a"),
    ));
    expect_started(&mut h, 70);
    let result = expect_completed(&mut h, 70).expect("ODE assignment should complete Ok");
    assert!(result.ok, "ODE assignment failed: {:?}", result.error);
    assert_eq!(result.text.as_deref(), Some("y(x) = C1*e^(k*x)"));

    h.submit(eval_req(
        71,
        EvalKind::Raw,
        "import time; time.sleep(30)",
        None,
    ));
    expect_started(&mut h, 71);
    h.submit(eval_req(72, EvalKind::Expression, "a", None));

    // Cancelling running raw work restarts the worker and replays the ODE
    // assignment silently before running the queued expression.
    h.cancel(71);
    expect_cancelled(&mut h, 71);
    expect_started(&mut h, 72);
    let result = expect_completed(&mut h, 72).expect("queued expression should complete Ok");
    assert!(
        result.ok,
        "ODE assignment after replay failed: {:?}",
        result.error
    );
    assert_eq!(result.text.as_deref(), Some("y(x) = C1*e^(k*x)"));
    assert!(
        !h.log
            .iter()
            .any(|e| matches!(e, BridgeEvent::ReplayWarning { .. })),
        "ODE replay unexpectedly warned: {:#?}",
        h.log
    );
    let stale = h.drain_for(Duration::from_millis(200));
    assert!(stale.is_empty(), "unexpected stale events: {stale:#?}");
}

#[test]
fn replay_failure_fails_queued_work_drops_poison_entry_and_recovers() {
    let mut h = Harness::spawn();
    expect_ready(&mut h);

    // This raw run succeeds once and is recorded for replay; replaying it will
    // fail with FileExistsError, simulating a non-replayable/lost state entry.
    let marker = h.plot_dir.join("replay-marker-dir");
    let code = format!("import os; os.mkdir('{}')", marker.display());
    h.submit(eval_req(60, EvalKind::Raw, &code, None));
    expect_started(&mut h, 60);
    let result = expect_completed(&mut h, 60).expect("raw mkdir should complete Ok");
    assert!(result.ok, "raw mkdir failed: {:?}", result.error);

    h.submit(eval_req(
        61,
        EvalKind::Raw,
        "import time; time.sleep(30)",
        None,
    ));
    expect_started(&mut h, 61);
    h.submit(eval_req(62, EvalKind::Expression, "1+1", None));

    h.cancel(61);
    expect_cancelled(&mut h, 61);

    // The failed replay entry is reported/dropped without wedging the queued
    // request, which must still reach a terminal outcome.
    let warning = h.wait_for("ReplayWarning", |e| {
        matches!(e, BridgeEvent::ReplayWarning { .. })
    });
    match warning {
        BridgeEvent::ReplayWarning { message } => {
            assert!(
                message.contains("Could not restore session state"),
                "unexpected replay warning: {message}"
            );
        }
        _ => unreachable!(),
    }
    expect_started(&mut h, 62);
    let result = expect_completed(&mut h, 62).expect("queued request should complete after replay");
    assert!(
        result.ok,
        "queued request after replay failure failed: {:?}",
        result.error
    );
    assert_eq!(result.latex.as_deref(), Some("2"));

    // Future submits work promptly (no poisoned replay loop).
    h.submit(eval_req(63, EvalKind::Expression, "2+3", None));
    expect_started(&mut h, 63);
    let result = expect_completed(&mut h, 63).expect("future submit should complete");
    assert!(result.ok, "future submit failed: {:?}", result.error);
    assert_eq!(result.latex.as_deref(), Some("5"));

    // The poison entry was dropped from the replay log: a later cancel works
    // without replaying/failing the mkdir entry again.
    h.submit(eval_req(
        64,
        EvalKind::Raw,
        "import time; time.sleep(30)",
        None,
    ));
    expect_started(&mut h, 64);
    h.submit(eval_req(65, EvalKind::Expression, "3+3", None));
    h.cancel(64);
    expect_cancelled(&mut h, 64);
    let cancel_pos = h
        .log
        .iter()
        .position(|e| matches!(e, BridgeEvent::Cancelled { id } if *id == 64))
        .expect("Cancelled id 64 logged");
    expect_started(&mut h, 65);
    let result = expect_completed(&mut h, 65).expect("request after clean replay should complete");
    assert!(
        result.ok,
        "3+3 after clean replay failed: {:?}",
        result.error
    );
    assert_eq!(result.latex.as_deref(), Some("6"));
    let warnings_after_cancel = h.log[cancel_pos + 1..]
        .iter()
        .filter(|e| matches!(e, BridgeEvent::ReplayWarning { .. }))
        .count();
    assert_eq!(
        warnings_after_cancel,
        0,
        "dropped poison entry must not be replayed again: {:?}",
        &h.log[cancel_pos + 1..]
    );
}

#[test]
fn cancel_queued_only_drops_that_request() {
    let mut h = Harness::spawn();
    expect_ready(&mut h);

    h.submit(eval_req(
        10,
        EvalKind::Raw,
        "import time; time.sleep(30)",
        None,
    ));
    expect_started(&mut h, 10);

    h.submit(eval_req(11, EvalKind::Expression, "1+1", None));
    h.cancel(11);
    expect_cancelled(&mut h, 11);

    let events = h.drain_for(Duration::from_millis(200));
    assert!(
        events.is_empty(),
        "cancelling queued id 11 emitted unexpected events: {events:#?}"
    );

    h.cancel(10);
    expect_cancelled(&mut h, 10);
    expect_ready(&mut h);

    let stale = h.drain_for(Duration::from_millis(300));
    assert!(
        stale.is_empty(),
        "unexpected events after cancelling running id 10: {stale:#?}"
    );

    assert!(
        !h.log
            .iter()
            .any(|e| matches!(e, BridgeEvent::Started { id } if *id == 11)),
        "queued request id 11 must never start: {:#?}",
        h.log
    );
    assert!(
        !h.log
            .iter()
            .any(|e| matches!(e, BridgeEvent::Completed { id, .. } if *id == 10 || *id == 11)),
        "cancelled requests must not complete: {:#?}",
        h.log
    );
}
