use super::*;
use std::time::{Duration, Instant};

#[test]
fn math_input_wraps_latex_in_dollars() {
    assert_eq!(typst_math_input(r"\frac{1}{2}"), r"$\frac{1}{2}$");
    assert_eq!(typst_math_input(""), "$$");
}

#[test]
fn strip_delimiters_trims_and_removes_outer_dollar_pair() {
    assert_eq!(
        strip_typst_delimiters("  $frac(1, 1 + x^2)$  "),
        "frac(1, 1 + x^2)"
    );
    assert_eq!(strip_typst_delimiters("$\n  x^2\n$"), "x^2");
    assert_eq!(strip_typst_delimiters("  x^2  "), "x^2");
    assert_eq!(strip_typst_delimiters("$x^2"), "$x^2");
    assert_eq!(strip_typst_delimiters("x^2$"), "x^2$");
    assert_eq!(strip_typst_delimiters("$"), "$");
    assert_eq!(strip_typst_delimiters("$$"), "");
    assert_eq!(strip_typst_delimiters(""), "");
}

fn pandoc_available() -> bool {
    std::process::Command::new(PANDOC_DEFAULT)
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn require_pandoc() {
    assert!(
        pandoc_available(),
        "pandoc is required for real-pandoc acceptance tests; install pandoc"
    );
}

#[test]
fn real_pandoc_converts_acceptance_expressions() {
    require_pandoc();
    assert_eq!(
        convert_latex_to_typst(PANDOC_DEFAULT, r"\frac{1}{1 + x^{2}}"),
        Ok("frac(1, 1 + x^2)".to_string())
    );
    assert_eq!(
        convert_latex_to_typst(PANDOC_DEFAULT, r"\frac{d}{dx}\left(x^{3} e^{x}\right)"),
        Ok("frac(d, d x) (x^3 e^x)".to_string())
    );
    assert_eq!(
        convert_latex_to_typst(
            PANDOC_DEFAULT,
            r"\int_{0}^{\pi} x^{2} \sin\left(x\right)\,dx"
        ),
        Ok("integral_0^pi x^2 sin (x) thin d x".to_string())
    );
}

#[test]
fn missing_pandoc_reports_install_or_settings_hint() {
    let err = convert_latex_to_typst("/nonexistent/localcas-pandoc", "x").unwrap_err();
    assert!(err.contains("/nonexistent/localcas-pandoc"), "err: {err}");
    assert!(err.to_lowercase().contains("install"), "err: {err}");
    assert!(err.contains("Settings"), "err: {err}");
}

#[cfg(unix)]
#[test]
fn hanging_pandoc_times_out_and_is_killed() {
    let executable = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/hanging-pandoc");

    let started = Instant::now();
    let err = convert_latex_to_typst_with_timeout(executable, "x^2", Duration::from_millis(200))
        .unwrap_err();
    let elapsed = started.elapsed();

    assert!(err.contains("timed out"), "err: {err}");
    assert!(err.contains(executable), "err: {err}");
    assert!(err.contains("Settings"), "err: {err}");
    assert!(
        elapsed < Duration::from_secs(5),
        "timed-out conversion should return promptly, elapsed: {elapsed:?}"
    );
}

#[test]
fn non_zero_exit_is_an_error() {
    let err = convert_latex_to_typst("/bin/false", "x").unwrap_err();
    assert!(err.contains("pandoc"), "err: {err}");
}

#[test]
fn empty_output_is_an_error() {
    let err = convert_latex_to_typst("/bin/true", "x").unwrap_err();
    assert_eq!(err, "pandoc produced no Typst output");
}

#[test]
fn cache_tracks_pending_ready_and_reuses_entries() {
    let mut cache = TypstCache::new();
    assert_eq!(cache.status(1, "x"), None);

    assert!(cache.begin(1, "x"));
    assert_eq!(cache.status(1, "x"), Some(&TypstStatus::Pending));
    assert!(!cache.begin(1, "x"), "pending request is reused");

    assert_eq!(
        cache.apply(1, "x", Ok("x".to_string())),
        Some("x".to_string())
    );
    assert_eq!(
        cache.status(1, "x"),
        Some(&TypstStatus::Ready("x".to_string()))
    );
    assert!(!cache.begin(1, "x"), "ready result is reused");
    assert_eq!(cache.apply(1, "x", Ok("other".to_string())), None);
    assert_eq!(
        cache.status(1, "x"),
        Some(&TypstStatus::Ready("x".to_string()))
    );
}

#[test]
fn cache_failed_entries_can_retry_and_changed_latex_replaces() {
    let mut cache = TypstCache::new();
    assert!(cache.begin(1, "x"));
    assert_eq!(cache.apply(1, "x", Err("boom".to_string())), None);
    assert_eq!(
        cache.status(1, "x"),
        Some(&TypstStatus::Failed("boom".to_string()))
    );
    assert!(cache.begin(1, "x"), "failed requests retry");
    assert_eq!(cache.status(1, "x"), Some(&TypstStatus::Pending));
    assert_eq!(
        cache.apply(1, "x", Ok("x".to_string())),
        Some("x".to_string())
    );

    // Status is keyed by id + latex; different latex is absent.
    assert_eq!(cache.status(1, "y"), None);
    assert!(cache.begin(1, "y"), "changed latex starts a new request");
    assert_eq!(cache.status(1, "x"), None);
    assert_eq!(cache.status(1, "y"), Some(&TypstStatus::Pending));
    // A pending entry with changed latex is replaced too.
    assert!(cache.begin(1, "z"));
    assert_eq!(cache.status(1, "y"), None);
    assert_eq!(cache.status(1, "z"), Some(&TypstStatus::Pending));
}

#[test]
fn cache_ignores_stale_apply_results() {
    let mut cache = TypstCache::new();
    assert_eq!(cache.apply(99, "x", Ok("x".into())), None);

    assert!(cache.begin(1, "x"));
    // Wrong latex for a pending entry is ignored.
    assert_eq!(cache.apply(1, "y", Ok("y".into())), None);
    assert_eq!(cache.status(1, "x"), Some(&TypstStatus::Pending));

    // Result for old latex after the entry moved on is ignored.
    assert!(cache.begin(1, "new"));
    assert_eq!(cache.apply(1, "x", Ok("stale".into())), None);
    assert_eq!(cache.status(1, "new"), Some(&TypstStatus::Pending));

    // Result after Failed is ignored.
    assert_eq!(cache.apply(1, "new", Err("bad".into())), None);
    assert_eq!(
        cache.status(1, "new"),
        Some(&TypstStatus::Failed("bad".to_string()))
    );
    assert_eq!(cache.apply(1, "new", Ok("late".into())), None);
    assert_eq!(
        cache.status(1, "new"),
        Some(&TypstStatus::Failed("bad".to_string()))
    );
}

#[test]
fn changing_pandoc_invalidates_finished_cache_entries_but_keeps_pending() {
    let mut manager = TypstManager::new();
    assert!(manager.cache.begin(1, "ready"));
    assert_eq!(
        manager.cache.apply(1, "ready", Ok("body".into())),
        Some("body".to_string())
    );
    assert!(manager.cache.begin(2, "pending"));
    assert!(manager.cache.begin(3, "failed"));
    manager.cache.apply(3, "failed", Err("boom".into()));

    manager.set_pandoc(Some("/opt/pandoc".into()));
    assert_eq!(manager.status(1, "ready"), None);
    assert_eq!(manager.status(3, "failed"), None);
    assert_eq!(manager.status(2, "pending"), Some(&TypstStatus::Pending));

    // Setting the same effective executable keeps finished results.
    assert!(manager.cache.begin(4, "keep"));
    manager.cache.apply(4, "keep", Ok("kept".into()));
    manager.set_pandoc(Some("  /opt/pandoc  ".into()));
    assert_eq!(
        manager.status(4, "keep"),
        Some(&TypstStatus::Ready("kept".to_string()))
    );

    manager.set_pandoc(None);
    assert_eq!(manager.status(4, "keep"), None);
    assert_eq!(manager.status(2, "pending"), Some(&TypstStatus::Pending));
}

#[test]
fn manager_converts_real_pandoc_off_the_ui_thread_and_polls_to_ready() {
    require_pandoc();
    let ctx = egui::Context::default();
    let mut manager = TypstManager::new();
    let latex = r"\frac{1}{1 + x^{2}}";

    manager.request(&ctx, 7, latex);
    assert_eq!(manager.status(7, latex), Some(&TypstStatus::Pending));
    // Duplicate request while pending is a no-op and never blocks.
    manager.request(&ctx, 7, latex);

    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        manager.poll(&ctx);
        if matches!(
            manager.status(7, latex),
            Some(TypstStatus::Ready(text)) if text.as_str() == "frac(1, 1 + x^2)"
        ) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for Typst conversion; status: {:?}",
            manager.status(7, latex)
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn manager_poll_auto_copies_finished_typst_result() {
    require_pandoc();
    let ctx = egui::Context::default();
    let mut manager = TypstManager::new();
    let latex = r"\frac{1}{1 + x^{2}}";
    manager.request(&ctx, 5, latex);

    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let output = ctx.run_ui(Default::default(), |ui| {
            manager.poll(ui.ctx());
        });
        let copied = output.platform_output.commands.iter().any(|cmd| {
            matches!(
                cmd,
                egui::OutputCommand::CopyText(text) if text == "frac(1, 1 + x^2)"
            )
        });
        output.drop_without_applying_deltas();
        if copied {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for Typst auto-copy"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn manager_uses_override_and_records_failures_for_retry() {
    require_pandoc();
    let ctx = egui::Context::default();
    let mut manager = TypstManager::new();
    manager.set_pandoc(Some("  /nonexistent/localcas-pandoc  ".to_string()));
    let latex = "x^2";
    manager.request(&ctx, 3, latex);

    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        manager.poll(&ctx);
        if let Some(TypstStatus::Failed(message)) = manager.status(3, latex) {
            assert!(message.contains("`/nonexistent/localcas-pandoc`"));
            assert!(message.contains("Settings"));
            break;
        }
        assert!(Instant::now() < deadline, "timed out waiting for failure");
        std::thread::sleep(Duration::from_millis(10));
    }

    // Failed entry can be retried after fixing the override; changing the
    // override also invalidates the stale failure immediately.
    manager.set_pandoc(None);
    assert_eq!(manager.status(3, latex), None);
    manager.request(&ctx, 3, latex);
    assert_eq!(manager.status(3, latex), Some(&TypstStatus::Pending));
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        manager.poll(&ctx);
        if matches!(
            manager.status(3, latex),
            Some(TypstStatus::Ready(text)) if text.as_str() == "x^2"
        ) {
            break;
        }
        assert!(Instant::now() < deadline, "timed out waiting for retry");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn manager_poll_reports_finished_outcomes() {
    let ctx = egui::Context::default();
    let mut manager = TypstManager::new();
    manager.set_pandoc(Some("/nonexistent/localcas-pandoc".to_string()));
    manager.request(&ctx, 4, "x^2");

    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let outcomes = manager.poll(&ctx);
        if let Some(TypstOutcome::Failed { id, latex, message }) = outcomes.first() {
            assert_eq!(*id, 4);
            assert_eq!(latex, "x^2");
            assert!(message.contains("`/nonexistent/localcas-pandoc`"));
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for failure outcome"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(unix)]
#[test]
fn run_command_retries_transient_executable_busy() {
    use std::os::unix::fs::PermissionsExt;

    let dir = std::env::temp_dir().join(format!(
        "localcas-typst-busy-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let script = dir.join("fake-pandoc");
    std::fs::write(&script, "#!/bin/sh\necho ready\n").expect("write script");
    let mut perms = std::fs::metadata(&script).expect("metadata").permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&script, perms).expect("chmod script");

    // Holding the script open for writing makes the first exec return ETXTBSY.
    let held = std::fs::OpenOptions::new()
        .write(true)
        .open(&script)
        .expect("hold script open for writing");
    let releaser = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(30));
        drop(held);
    });
    let result = convert_latex_to_typst_with_timeout(
        script.to_str().expect("script path"),
        "x",
        Duration::from_secs(2),
    );
    releaser.join().expect("release handle");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(result, Ok("ready".to_string()));
}
