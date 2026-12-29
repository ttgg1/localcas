use std::collections::HashMap;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use egui::Context;

use crate::cas::manifest_runtime::spawn_child_with_retry;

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

// ---------------------------------------------------------------------------
// External command execution (shared by Copy Typst and history export)
// ---------------------------------------------------------------------------

pub(super) struct CommandOutput {
    pub(super) stdout: Vec<u8>,
}

pub(super) struct CommandRequest<'a> {
    pub(super) program: &'a str,
    pub(super) args: &'a [String],
    pub(super) stdin: Option<&'a [u8]>,
    pub(super) timeout: Duration,
    pub(super) cancel: Option<&'a AtomicBool>,
    pub(super) label: &'a str,
    pub(super) install_hint: &'a str,
}

pub(super) fn summarize_stderr(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let mut summary: String = trimmed.chars().take(800).collect();
    if trimmed.chars().count() > 800 {
        summary.push('…');
    }
    summary
}

pub(super) fn is_cancelled(cancel: Option<&AtomicBool>) -> bool {
    cancel
        .map(|flag| flag.load(Ordering::Relaxed))
        .unwrap_or(false)
}

pub(super) fn run_command(request: CommandRequest<'_>) -> Result<CommandOutput, String> {
    if is_cancelled(request.cancel) {
        return Err(format!("{} export cancelled", request.label));
    }
    let mut command = Command::new(request.program);
    command
        .args(request.args)
        .stdin(if request.stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = spawn_child_with_retry(&mut command).map_err(|err| {
        format!(
            "failed to run {} executable `{}`: {err}; {}",
            request.label, request.program, request.install_hint
        )
    })?;

    let stdin_writer = if let Some(data) = request.stdin {
        match child.stdin.take() {
            Some(mut stdin) => {
                let data = data.to_vec();
                Some(thread::spawn(move || {
                    let _ = stdin.write_all(&data);
                }))
            }
            None => None,
        }
    } else {
        None
    };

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

    let deadline = Instant::now() + request.timeout;
    let status = loop {
        if is_cancelled(request.cancel) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("{} export cancelled", request.label));
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!(
                        "{} executable `{}` timed out after {:?} and was stopped; {}",
                        request.label, request.program, request.timeout, request.install_hint
                    ));
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err(err) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "failed to wait for {} executable `{}`: {err}",
                    request.label, request.program
                ));
            }
        }
    };

    let stdout = stdout_reader.join().unwrap_or_default();
    let stderr = stderr_reader.join().unwrap_or_default();
    if let Some(writer) = stdin_writer {
        let _ = writer.join();
    }

    if !status.success() {
        let stderr = summarize_stderr(&stderr);
        if stderr.is_empty() {
            return Err(format!("{} exited with {status}", request.label));
        }
        return Err(format!("{} failed: {stderr}", request.label));
    }
    Ok(CommandOutput { stdout })
}

pub(super) fn effective_pandoc(pandoc: Option<&str>) -> &str {
    pandoc
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(PANDOC_DEFAULT)
}

fn convert_latex_to_typst_with_timeout(
    pandoc: &str,
    latex: &str,
    timeout: Duration,
) -> Result<String, String> {
    convert_latex_to_typst_command(pandoc, latex, timeout, None)
}

pub(super) fn convert_latex_to_typst_command(
    program: &str,
    latex: &str,
    timeout: Duration,
    cancel: Option<&AtomicBool>,
) -> Result<String, String> {
    let args = vec![
        "-f".to_string(),
        "latex".to_string(),
        "-t".to_string(),
        "typst".to_string(),
    ];
    let input = typst_math_input(latex);
    let output = run_command(CommandRequest {
        program,
        args: &args,
        stdin: Some(input.as_bytes()),
        timeout,
        cancel,
        label: "pandoc",
        install_hint: "install pandoc or set its path in Settings",
    })?;
    let stdout = String::from_utf8_lossy(&output.stdout);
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
