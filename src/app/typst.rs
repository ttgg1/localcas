use std::collections::HashMap;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use egui::Context;

pub const PANDOC_DEFAULT: &str = "pandoc";
/// Maximum time a pandoc conversion may run before it is killed.
const PANDOC_TIMEOUT: Duration = Duration::from_secs(10);

/// Outcome reported by [`TypstManager::poll`] for a conversion that finished.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypstOutcome {
    /// Conversion succeeded and the Typst body was copied automatically.
    Copied { id: u64, latex: String },
    /// Conversion failed; the error is cached for inline display and retry.
    Failed {
        id: u64,
        latex: String,
        message: String,
    },
}

/// LaTeX math input accepted by pandoc's LaTeX reader (wrapped in `$...$`).
pub fn typst_math_input(latex: &str) -> String {
    format!("${latex}$")
}

/// Trim pandoc output and remove one outer `$...$` pair so the copied Typst is
/// the math body without delimiters.
pub fn strip_typst_delimiters(output: &str) -> String {
    let trimmed = output.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('$') && trimmed.ends_with('$') {
        trimmed[1..trimmed.len() - 1].trim().to_string()
    } else {
        trimmed.to_string()
    }
}

/// Convert LaTeX math to Typst math using the local pandoc executable.
///
/// The LaTeX is wrapped in `$...$` for pandoc's LaTeX reader and the outer
/// `$...$` pair is stripped from pandoc's Typst output, returning the math
/// body users wrap in `$...$` in Typst documents.
pub fn convert_latex_to_typst(pandoc: &str, latex: &str) -> Result<String, String> {
    convert_latex_to_typst_with_timeout(pandoc, latex, PANDOC_TIMEOUT)
}

fn convert_latex_to_typst_with_timeout(
    pandoc: &str,
    latex: &str,
    timeout: Duration,
) -> Result<String, String> {
    let mut child = Command::new(pandoc)
        .args(["-f", "latex", "-t", "typst"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| {
            format!(
                "failed to run pandoc executable `{pandoc}`: {err}; \
                 install pandoc or set its path in Settings"
            )
        })?;

    if let Some(mut stdin) = child.stdin.take() {
        // Ignore write errors (e.g. a process that exits without reading
        // stdin); the exit status/empty-output checks report the failure.
        let _ = stdin.write_all(typst_math_input(latex).as_bytes());
    }

    // Drain stdout/stderr on helper threads so a chatty or hung child cannot
    // fill the pipes while we wait, and so a timed-out child can be killed
    // without blocking on the output handles.
    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let stdout_reader = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = stdout_pipe {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    });
    let stderr_reader = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = stderr_pipe {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    });

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!(
                        "pandoc executable `{pandoc}` timed out after {timeout:?} and was stopped; \
                         install pandoc or set its path in Settings"
                    ));
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err(err) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "failed to wait for pandoc executable `{pandoc}`: {err}"
                ));
            }
        }
    };

    let stdout = stdout_reader.join().unwrap_or_default();
    let stderr = stderr_reader.join().unwrap_or_default();

    if !status.success() {
        let stderr = String::from_utf8_lossy(&stderr);
        let stderr = stderr.trim();
        if stderr.is_empty() {
            return Err(format!("pandoc exited with {status}"));
        }
        return Err(format!("pandoc failed: {stderr}"));
    }

    let stdout = String::from_utf8_lossy(&stdout);
    let typst = strip_typst_delimiters(&stdout);
    if typst.is_empty() {
        return Err("pandoc produced no Typst output".to_string());
    }
    Ok(typst)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypstStatus {
    Pending,
    Ready(String),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypstEntry {
    latex: String,
    status: TypstStatus,
}

#[derive(Debug, Default)]
pub struct TypstCache {
    entries: HashMap<u64, TypstEntry>,
}

impl TypstCache {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    pub fn status(&self, id: u64, latex: &str) -> Option<&TypstStatus> {
        self.entries
            .get(&id)
            .filter(|entry| entry.latex == latex)
            .map(|entry| &entry.status)
    }

    /// Start a conversion for `id` + `latex` unless that exact pair is already
    /// pending or ready. Failed conversions return `true` so they can retry.
    pub fn begin(&mut self, id: u64, latex: &str) -> bool {
        if let Some(entry) = self.entries.get(&id) {
            if entry.latex == latex
                && matches!(entry.status, TypstStatus::Pending | TypstStatus::Ready(_))
            {
                return false;
            }
        }
        self.entries.insert(
            id,
            TypstEntry {
                latex: latex.to_string(),
                status: TypstStatus::Pending,
            },
        );
        true
    }

    /// Drop cached `Ready`/`Failed` entries (for example after changing the
    /// pandoc executable) while leaving in-flight `Pending` conversions alone.
    pub fn invalidate_finished(&mut self) {
        self.entries
            .retain(|_, entry| matches!(entry.status, TypstStatus::Pending));
    }

    /// Apply an async conversion result if it matches a pending entry for the
    /// same id and LaTeX. Returns the Typst body on success for auto-copy.
    pub fn apply(
        &mut self,
        id: u64,
        latex: &str,
        result: Result<String, String>,
    ) -> Option<String> {
        let entry = self.entries.get_mut(&id)?;
        if entry.latex != latex || !matches!(entry.status, TypstStatus::Pending) {
            return None;
        }
        match result {
            Ok(text) => {
                entry.status = TypstStatus::Ready(text.clone());
                Some(text)
            }
            Err(message) => {
                entry.status = TypstStatus::Failed(message);
                None
            }
        }
    }
}

pub struct TypstResult {
    pub id: u64,
    pub latex: String,
    pub result: Result<String, String>,
}

pub struct TypstManager {
    pandoc: Option<String>,
    cache: TypstCache,
    tx: Sender<TypstResult>,
    rx: Receiver<TypstResult>,
}

impl Default for TypstManager {
    fn default() -> Self {
        Self::new()
    }
}

fn effective_pandoc(pandoc: Option<&str>) -> &str {
    pandoc
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(PANDOC_DEFAULT)
}

impl TypstManager {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            pandoc: None,
            cache: TypstCache::new(),
            tx,
            rx,
        }
    }

    pub fn set_pandoc(&mut self, pandoc: Option<String>) {
        let changed =
            effective_pandoc(self.pandoc.as_deref()) != effective_pandoc(pandoc.as_deref());
        self.pandoc = pandoc;
        if changed {
            self.cache.invalidate_finished();
        }
    }

    pub fn status(&self, id: u64, latex: &str) -> Option<&TypstStatus> {
        self.cache.status(id, latex)
    }

    /// Request conversion for `id` + `latex`. Conversion runs on a background
    /// thread so the UI never blocks; results are picked up by [`Self::poll`].
    pub fn request(&mut self, ctx: &Context, id: u64, latex: &str) {
        if !self.cache.begin(id, latex) {
            return;
        }

        let pandoc = effective_pandoc(self.pandoc.as_deref()).to_string();
        let latex_owned = latex.to_string();
        let tx = self.tx.clone();
        let repaint_ctx = ctx.clone();
        let spawn_result = thread::Builder::new()
            .name("localcas-typst".to_string())
            .spawn(move || {
                let result = convert_latex_to_typst(&pandoc, &latex_owned);
                let _ = tx.send(TypstResult {
                    id,
                    latex: latex_owned,
                    result,
                });
                repaint_ctx.request_repaint();
            });
        if let Err(err) = spawn_result {
            self.cache.apply(
                id,
                latex,
                Err(format!("Could not start Typst conversion thread: {err}")),
            );
        }
    }

    /// Drain finished conversions. Successful results are copied to the
    /// clipboard automatically the frame they arrive.
    pub fn poll(&mut self, ctx: &Context) -> Vec<TypstOutcome> {
        let mut outcomes = Vec::new();
        while let Ok(done) = self.rx.try_recv() {
            if let Some(text) = self.cache.apply(done.id, &done.latex, done.result) {
                ctx.copy_text(text);
                outcomes.push(TypstOutcome::Copied {
                    id: done.id,
                    latex: done.latex,
                });
            } else if let Some(TypstStatus::Failed(message)) =
                self.cache.status(done.id, &done.latex)
            {
                outcomes.push(TypstOutcome::Failed {
                    id: done.id,
                    latex: done.latex,
                    message: message.clone(),
                });
            }
        }
        outcomes
    }
}

#[cfg(test)]
mod tests {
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
        let err =
            convert_latex_to_typst_with_timeout(executable, "x^2", Duration::from_millis(200))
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
}
