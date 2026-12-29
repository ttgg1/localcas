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

    #[cfg(test)]
    pub(crate) fn set_ready_for_test(&mut self, id: u64, latex: &str, text: &str) {
        self.cache.begin(id, latex);
        self.cache.apply(id, latex, Ok(text.to_string()));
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
#[path = "typst_tests.rs"]
mod tests;
