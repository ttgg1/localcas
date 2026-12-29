use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use image::ImageEncoder;

use super::state::{ExportFormat, HistoryEntry, Outcome, Session, Settings};
use super::typst::{strip_typst_delimiters, typst_math_input, PANDOC_DEFAULT};
use crate::cas::registry::builtin_registry;
use crate::cas::{BackendId, BackendRegistry};
use crate::mathlang::CalculationKind;

pub const TYPST_TEMPLATE_MARKER: &str = "// LOCALCAS_HISTORY_BODY";
pub const BUNDLED_TYPST_TEMPLATE: &str =
    include_str!("../../packaging/export/localcas-history.typ");
pub const DEFAULT_TYPST_PROGRAM: &str = "typst";
pub const DEFAULT_COMMAND_TIMEOUT: Duration = Duration::from_secs(30);

pub const DEFAULT_LATEX_PREAMBLE: &str = r"\documentclass[11pt]{article}
\usepackage[T1]{fontenc}
\usepackage[utf8]{inputenc}
\usepackage{amsmath}
\usepackage{amssymb}
\usepackage[margin=1in]{geometry}
\usepackage{graphicx}
\usepackage{lmodern}
\setlength{\parindent}{0pt}
\setlength{\parskip}{0.75em}
\title{localcas --- Calculation history}
\author{}
\date{}
\AtBeginDocument{\maketitle}";

static UNIQUE_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportOutputConfig {
    pub downloads_dir: Option<PathBuf>,
    pub fallback_dir: PathBuf,
    pub timestamp_override: Option<u64>,
}

impl ExportOutputConfig {
    pub fn from_env() -> Self {
        Self {
            downloads_dir: resolve_downloads_dir(
                std::env::var_os("XDG_DOWNLOAD_DIR"),
                std::env::var_os("HOME"),
            ),
            fallback_dir: super::data_dir(),
            timestamp_override: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExportRequest {
    pub format: ExportFormat,
    pub entries: Vec<HistoryEntry>,
    pub typst_template: Option<String>,
    pub latex_preamble: Option<String>,
    pub pandoc: Option<String>,
    pub typst_program: String,
    pub timeout: Duration,
    pub clean: bool,
    pub output: ExportOutputConfig,
}

impl ExportRequest {
    pub fn from_settings(
        session: &Session,
        settings: &Settings,
        output: ExportOutputConfig,
    ) -> Self {
        Self {
            format: settings.export_format,
            entries: session.entries.clone(),
            typst_template: settings.export_typst_template.clone(),
            latex_preamble: settings.export_latex_preamble.clone(),
            pandoc: settings.pandoc.clone(),
            typst_program: DEFAULT_TYPST_PROGRAM.to_string(),
            timeout: DEFAULT_COMMAND_TIMEOUT,
            clean: settings.export_clean,
            output,
        }
    }
}

pub fn resolve_downloads_dir(
    xdg_download_dir: Option<OsString>,
    home: Option<OsString>,
) -> Option<PathBuf> {
    let non_blank =
        |value: Option<OsString>| value.filter(|value| !value.to_string_lossy().trim().is_empty());
    if let Some(dir) = non_blank(xdg_download_dir) {
        return Some(PathBuf::from(dir));
    }
    non_blank(home).map(|home| PathBuf::from(home).join("Downloads"))
}

pub fn has_exportable_history(entries: &[HistoryEntry]) -> bool {
    entries
        .iter()
        .any(|entry| !matches!(entry.outcome, Outcome::Pending))
}

fn extension_for(format: ExportFormat) -> &'static str {
    match format {
        ExportFormat::Pdf => "pdf",
        ExportFormat::Typst => "typ",
        ExportFormat::Latex => "tex",
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn unique_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let count = UNIQUE_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{}-{}-{}", std::process::id(), nanos, count)
}

struct TempExportDir(PathBuf);

impl Drop for TempExportDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl TempExportDir {
    fn new() -> Result<Self, String> {
        let base = std::env::temp_dir();
        for _ in 0..8 {
            let path = base.join(format!("localcas-export-{}", unique_token()));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(err) => {
                    return Err(format!(
                        "Could not create temporary export directory: {err}"
                    ))
                }
            }
        }
        Err("Could not create a unique temporary export directory".to_string())
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
enum RenderedExpr {
    Math(String),
    Text(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Relation {
    Equals,
    Implies,
}

impl Relation {
    fn latex(self) -> &'static str {
        match self {
            Self::Equals => "=",
            Self::Implies => r"\Rightarrow",
        }
    }

    fn typst(self) -> &'static str {
        match self {
            Self::Equals => "=",
            Self::Implies => "=>",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ExportLine {
    Value {
        input: RenderedExpr,
        relation: Relation,
        result: RenderedExpr,
    },
    Error {
        input: RenderedExpr,
        message: String,
    },
    Cancelled {
        input: RenderedExpr,
    },
    Plot {
        entry_id: u64,
        input: Option<RenderedExpr>,
        input_text: String,
        image_path: Option<PathBuf>,
    },
}

#[derive(Debug, Clone, Default)]
struct RawPrefixes {
    map: BTreeMap<BackendId, String>,
}

impl RawPrefixes {
    fn builtins() -> Self {
        Self::from_registry(builtin_registry())
    }

    fn from_registry(registry: &BackendRegistry) -> Self {
        let map = registry
            .manifests()
            .into_iter()
            .filter_map(|manifest| {
                Some((manifest.backend_id()?, manifest.syntax.raw_prefix.clone()))
            })
            .collect();
        Self { map }
    }

    fn prefix(&self, backend: BackendId) -> Option<&str> {
        self.map.get(&backend).map(String::as_str)
    }
}

fn has_raw_prefix_syntax(input: &str) -> bool {
    let trimmed = input.trim_start();
    let Some(end) = trimmed.find(':') else {
        return false;
    };
    let prefix = &trimmed[..end];
    !prefix.is_empty()
        && prefix
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic())
        && prefix
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
}

fn input_expr(entry: &HistoryEntry, prefixes: &RawPrefixes) -> RenderedExpr {
    let trimmed_input = entry.input.trim();
    let manifest_prefix = prefixes.prefix(entry.backend);
    let raw_input = matches!(entry.kind, CalculationKind::RawSage)
        || manifest_prefix
            .is_some_and(|prefix| !prefix.is_empty() && trimmed_input.starts_with(prefix))
        || has_raw_prefix_syntax(trimmed_input);
    if raw_input {
        let raw = if !trimmed_input.is_empty() {
            trimmed_input.to_string()
        } else if !entry.sage_display.trim().is_empty() {
            let prefix = manifest_prefix
                .filter(|prefix| !prefix.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| format!("{}:", entry.backend.as_str()));
            format!("{prefix} {}", entry.sage_display.trim())
        } else {
            String::new()
        };
        return RenderedExpr::Text(raw);
    }
    if let Some(latex) = entry
        .latex
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        return RenderedExpr::Math(latex.trim().to_string());
    }
    if !entry.sage_display.trim().is_empty() {
        RenderedExpr::Text(entry.sage_display.clone())
    } else {
        RenderedExpr::Text(entry.input.clone())
    }
}

fn result_expr(latex: Option<&str>, text: &str, stdout: &str) -> RenderedExpr {
    if let Some(latex) = latex.filter(|value| !value.trim().is_empty()) {
        return RenderedExpr::Math(latex.trim().to_string());
    }
    if !text.trim().is_empty() {
        return RenderedExpr::Text(text.to_string());
    }
    if !stdout.trim().is_empty() {
        return RenderedExpr::Text(stdout.trim_end().to_string());
    }
    RenderedExpr::Text(String::new())
}

fn expression_text(expr: &RenderedExpr) -> String {
    match expr {
        RenderedExpr::Math(value) | RenderedExpr::Text(value) => value.clone(),
    }
}

fn has_relational_equals(value: &str) -> bool {
    let chars: Vec<char> = value.chars().collect();
    for (index, &ch) in chars.iter().enumerate() {
        if ch != '=' {
            continue;
        }
        let prev = index.checked_sub(1).and_then(|i| chars.get(i)).copied();
        if matches!(prev, Some('\\' | '<' | '>' | '!' | '=')) {
            continue;
        }
        return true;
    }
    false
}

fn is_word_byte(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn is_relational_operation(entry: &HistoryEntry) -> bool {
    let input = entry.input.trim().to_ascii_lowercase();
    if input.contains("==") {
        return true;
    }
    for command in [
        "solve",
        "ode",
        "laplace",
        "inverse_laplace",
        "fourier",
        "inverse_fourier",
    ] {
        let mut rest = input.as_str();
        let mut offset = 0usize;
        while let Some(found) = rest.find(command) {
            let start = offset + found;
            let before = input[..start].chars().next_back();
            let after = &input[start + command.len()..];
            let at_token_start = before.map(|ch| !is_word_byte(ch)).unwrap_or(true);
            let at_token_end = after
                .chars()
                .next()
                .map(|ch| !is_word_byte(ch))
                .unwrap_or(true);
            if at_token_start && at_token_end {
                let trimmed_after = after.trim_start();
                let followed_by_call = trimmed_after.starts_with('(');
                let leading_prefix_form =
                    start == 0 && after.chars().next().is_some_and(char::is_whitespace);
                if followed_by_call || leading_prefix_form {
                    return true;
                }
            }
            offset = start + command.len();
            rest = &input[offset..];
        }
    }
    false
}

fn relation_for(entry: &HistoryEntry, result: &RenderedExpr) -> Relation {
    if matches!(
        entry.kind,
        CalculationKind::Assignment { .. } | CalculationKind::Constant { .. }
    ) {
        return Relation::Equals;
    }
    let result_text = expression_text(result);
    if is_relational_operation(entry) || has_relational_equals(&result_text) {
        Relation::Implies
    } else {
        Relation::Equals
    }
}

fn build_lines(
    entries: &[HistoryEntry],
    clean: bool,
    prefixes: &RawPrefixes,
) -> Result<Vec<ExportLine>, String> {
    let mut lines = Vec::new();
    for entry in entries {
        let input = input_expr(entry, prefixes);
        match &entry.outcome {
            Outcome::Pending => continue,
            Outcome::Value {
                latex,
                text,
                stdout,
            } => {
                let result = result_expr(latex.as_deref(), text, stdout);
                if clean
                    && !(matches!(input, RenderedExpr::Math(_))
                        && matches!(result, RenderedExpr::Math(_)))
                {
                    continue;
                }
                lines.push(ExportLine::Value {
                    relation: relation_for(entry, &result),
                    input,
                    result,
                });
            }
            Outcome::Plot { image_path, .. } => {
                let image_path = if !image_path.as_os_str().is_empty() && image_path.is_file() {
                    Some(image_path.clone())
                } else {
                    None
                };
                if clean {
                    if image_path.is_none() {
                        continue;
                    }
                    let input = matches!(input, RenderedExpr::Math(_)).then_some(input);
                    lines.push(ExportLine::Plot {
                        entry_id: entry.id,
                        input,
                        input_text: entry.input.clone(),
                        image_path,
                    });
                } else {
                    lines.push(ExportLine::Plot {
                        entry_id: entry.id,
                        input: Some(input),
                        input_text: entry.input.clone(),
                        image_path,
                    });
                }
            }
            Outcome::Error { message } => {
                if !clean {
                    lines.push(ExportLine::Error {
                        input,
                        message: message.clone(),
                    });
                }
            }
            Outcome::Cancelled => {
                if !clean {
                    lines.push(ExportLine::Cancelled { input });
                }
            }
        }
    }
    if lines.is_empty() {
        let message = if clean {
            "Nothing to export: no typeset calculations or plot images for clean export"
        } else {
            "Nothing to export: calculation history has no completed entries"
        };
        return Err(message.to_string());
    }
    Ok(lines)
}

pub fn escape_latex_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str(r"\textbackslash{}"),
            '{' => out.push_str(r"\{"),
            '}' => out.push_str(r"\}"),
            '#' => out.push_str(r"\#"),
            '$' => out.push_str(r"\$"),
            '%' => out.push_str(r"\%"),
            '&' => out.push_str(r"\&"),
            '_' => out.push_str(r"\_"),
            '^' => out.push_str(r"\^{}"),
            '~' => out.push_str(r"\~{}"),
            '\n' | '\r' => out.push(' '),
            other => out.push(other),
        }
    }
    out
}

fn latex_expr(expr: &RenderedExpr) -> String {
    match expr {
        RenderedExpr::Math(value) => value.trim().to_string(),
        RenderedExpr::Text(value) => format!(r"\mbox{{\ttfamily {}}}", escape_latex_text(value)),
    }
}

fn render_latex_line<I>(line: &ExportLine, image_path: &I) -> String
where
    I: Fn(u64, &Path) -> String,
{
    match line {
        ExportLine::Value {
            input,
            relation,
            result,
        } => format!(
            r"\[ {} {} {} \]",
            latex_expr(input),
            relation.latex(),
            latex_expr(result)
        ),
        ExportLine::Error { input, message } => format!(
            r"\[ {} \Rightarrow \mbox{{\ttfamily {}}} \]",
            latex_expr(input),
            escape_latex_text(&format!("error: {message}"))
        ),
        ExportLine::Cancelled { input } => format!(
            r"\[ {} \Rightarrow \mbox{{\ttfamily cancelled}} \]",
            latex_expr(input)
        ),
        ExportLine::Plot {
            entry_id,
            input,
            input_text,
            image_path: plot_path,
            ..
        } => {
            let mut out = String::new();
            if let Some(input) = input {
                out.push_str(&format!(r"\[ {} \]", latex_expr(input)));
            }
            let block = match plot_path {
                Some(path) => format!(
                    "\\begin{{center}}\n\\includegraphics[width=0.7\\linewidth,keepaspectratio]{{\\detokenize{{{}}}}}\n\\end{{center}}",
                    image_path(*entry_id, path)
                ),
                None => format!(
                    "\\begin{{center}}\n\\fbox{{\\parbox{{0.8\\linewidth}}{{\\centering Plot unavailable: \\texttt{{{}}}}}}}\n\\end{{center}}",
                    escape_latex_text(input_text)
                ),
            };
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&block);
            out
        }
    }
}

pub fn resolve_latex_preamble(setting: Option<&str>) -> String {
    let Some(raw) = setting.map(str::trim).filter(|value| !value.is_empty()) else {
        return DEFAULT_LATEX_PREAMBLE.to_string();
    };
    let path = Path::new(raw);
    if path.is_file() {
        if let Ok(contents) = fs::read_to_string(path) {
            return contents;
        }
    }
    raw.to_string()
}

#[allow(dead_code)]
pub fn render_latex_document(
    entries: &[HistoryEntry],
    preamble_setting: Option<&str>,
) -> Result<String, String> {
    render_latex_document_with_clean(entries, preamble_setting, false)
}

pub fn render_latex_document_with_clean(
    entries: &[HistoryEntry],
    preamble_setting: Option<&str>,
    clean: bool,
) -> Result<String, String> {
    render_latex_document_with_clean_images(entries, preamble_setting, clean, |_, path| {
        path.display().to_string()
    })
}

pub fn render_latex_document_with_clean_images<I>(
    entries: &[HistoryEntry],
    preamble_setting: Option<&str>,
    clean: bool,
    image_path: I,
) -> Result<String, String>
where
    I: Fn(u64, &Path) -> String,
{
    let prefixes = RawPrefixes::builtins();
    render_latex_document_with_clean_images_prefixes(
        entries,
        preamble_setting,
        clean,
        image_path,
        &prefixes,
    )
}

fn render_latex_document_with_clean_images_prefixes<I>(
    entries: &[HistoryEntry],
    preamble_setting: Option<&str>,
    clean: bool,
    image_path: I,
    prefixes: &RawPrefixes,
) -> Result<String, String>
where
    I: Fn(u64, &Path) -> String,
{
    let lines = build_lines(entries, clean, prefixes)?;
    let preamble = resolve_latex_preamble(preamble_setting);
    let body = lines
        .iter()
        .map(|line| render_latex_line(line, &image_path))
        .collect::<Vec<_>>()
        .join("\n\n");
    Ok(format!(
        "{}\n\n\\begin{{document}}\n\n{}\n\n\\end{{document}}\n",
        preamble.trim_end(),
        body
    ))
}

pub fn resolve_typst_template(setting: Option<&str>) -> Result<String, String> {
    let Some(raw) = setting.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(BUNDLED_TYPST_TEMPLATE.to_string());
    };
    let path = Path::new(raw);
    let template = if path.is_file() {
        fs::read_to_string(path).unwrap_or_else(|_| raw.to_string())
    } else {
        raw.to_string()
    };
    if !template.contains(TYPST_TEMPLATE_MARKER) {
        return Err(format!(
            "Typst template must include the {TYPST_TEMPLATE_MARKER} marker line"
        ));
    }
    Ok(template)
}

fn typst_string_literal(value: &str) -> String {
    let mut out = String::from("\"");
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TypstExpr {
    Math(String),
    Raw(String),
}

impl TypstExpr {
    fn inline(&self) -> String {
        match self {
            Self::Math(value) => format!("$ {} $", value.trim()),
            Self::Raw(value) => format!("#raw({})", typst_string_literal(value)),
        }
    }
}

fn typst_expr<F>(expr: &RenderedExpr, convert: &mut F) -> Result<TypstExpr, String>
where
    F: FnMut(&str) -> Result<String, String>,
{
    match expr {
        RenderedExpr::Math(value) => Ok(TypstExpr::Math(convert(value)?)),
        RenderedExpr::Text(value) => Ok(TypstExpr::Raw(value.clone())),
    }
}

fn render_typst_value(input: TypstExpr, relation: Relation, result: TypstExpr) -> String {
    match (&input, &result) {
        (TypstExpr::Math(lhs), TypstExpr::Math(rhs)) => {
            format!("$ {} {} {} $", lhs.trim(), relation.typst(), rhs.trim())
        }
        _ => format!(
            "{} {} {}",
            input.inline(),
            relation.typst(),
            result.inline()
        ),
    }
}

fn render_typst_line<F, I>(
    line: &ExportLine,
    convert: &mut F,
    image_path: &I,
) -> Result<String, String>
where
    F: FnMut(&str) -> Result<String, String>,
    I: Fn(u64, &Path) -> String,
{
    match line {
        ExportLine::Value {
            input,
            relation,
            result,
        } => {
            let input = typst_expr(input, convert)?;
            let result = typst_expr(result, convert)?;
            Ok(render_typst_value(input, *relation, result))
        }
        ExportLine::Error { input, message } => {
            let input = typst_expr(input, convert)?;
            Ok(format!(
                "{} #raw({})",
                input.inline(),
                typst_string_literal(&format!("=> error: {message}"))
            ))
        }
        ExportLine::Cancelled { input } => {
            let input = typst_expr(input, convert)?;
            Ok(format!("{} #raw(\"=> cancelled\")", input.inline()))
        }
        ExportLine::Plot {
            entry_id,
            input,
            input_text,
            image_path: plot_path,
        } => {
            let input = match input {
                Some(input) => Some(typst_expr(input, convert)?),
                None => None,
            };
            match plot_path {
                Some(path) => {
                    let image = format!(
                        "#image({}, width: 70%)",
                        typst_string_literal(&image_path(*entry_id, path))
                    );
                    Ok(match input {
                        Some(input) => format!("{}\n{image}", input.inline()),
                        None => image,
                    })
                }
                None => {
                    let placeholder = format!(
                        "#raw({})",
                        typst_string_literal(&format!("Plot unavailable: {input_text}"))
                    );
                    Ok(match input {
                        Some(input) => format!("{} {placeholder}", input.inline()),
                        None => placeholder,
                    })
                }
            }
        }
    }
}

#[allow(dead_code)]
pub fn render_typst_document<F>(
    entries: &[HistoryEntry],
    template_setting: Option<&str>,
    mut convert: F,
) -> Result<String, String>
where
    F: FnMut(&str) -> Result<String, String>,
{
    render_typst_document_with_clean_images(
        entries,
        template_setting,
        false,
        &mut convert,
        |_, path| path.display().to_string(),
    )
}

#[allow(dead_code)]
pub fn render_typst_document_with_clean<F>(
    entries: &[HistoryEntry],
    template_setting: Option<&str>,
    clean: bool,
    mut convert: F,
) -> Result<String, String>
where
    F: FnMut(&str) -> Result<String, String>,
{
    render_typst_document_with_clean_images(
        entries,
        template_setting,
        clean,
        &mut convert,
        |_, path| path.display().to_string(),
    )
}

#[allow(dead_code)]
pub fn render_typst_document_with_images<F, I>(
    entries: &[HistoryEntry],
    template_setting: Option<&str>,
    convert: &mut F,
    image_path: I,
) -> Result<String, String>
where
    F: FnMut(&str) -> Result<String, String>,
    I: Fn(u64, &Path) -> String,
{
    render_typst_document_with_clean_images(entries, template_setting, false, convert, image_path)
}

pub fn render_typst_document_with_clean_images<F, I>(
    entries: &[HistoryEntry],
    template_setting: Option<&str>,
    clean: bool,
    convert: &mut F,
    image_path: I,
) -> Result<String, String>
where
    F: FnMut(&str) -> Result<String, String>,
    I: Fn(u64, &Path) -> String,
{
    let prefixes = RawPrefixes::builtins();
    render_typst_document_with_clean_images_prefixes(
        entries,
        template_setting,
        clean,
        convert,
        image_path,
        &prefixes,
    )
}

fn render_typst_document_with_clean_images_prefixes<F, I>(
    entries: &[HistoryEntry],
    template_setting: Option<&str>,
    clean: bool,
    convert: &mut F,
    image_path: I,
    prefixes: &RawPrefixes,
) -> Result<String, String>
where
    F: FnMut(&str) -> Result<String, String>,
    I: Fn(u64, &Path) -> String,
{
    let lines = build_lines(entries, clean, prefixes)?;
    let template = resolve_typst_template(template_setting)?;
    let mut rendered = Vec::with_capacity(lines.len());
    for line in &lines {
        rendered.push(render_typst_line(line, convert, &image_path)?);
    }
    let body = rendered.join("\n\n");
    Ok(template.replacen(TYPST_TEMPLATE_MARKER, &body, 1))
}

// ---------------------------------------------------------------------------
// External command execution
// ---------------------------------------------------------------------------

struct CommandOutput {
    stdout: Vec<u8>,
}

struct CommandRequest<'a> {
    program: &'a str,
    args: &'a [String],
    stdin: Option<&'a [u8]>,
    timeout: Duration,
    cancel: Option<&'a AtomicBool>,
    label: &'a str,
    install_hint: &'a str,
}

fn summarize_stderr(bytes: &[u8]) -> String {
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

fn is_cancelled(cancel: Option<&AtomicBool>) -> bool {
    cancel
        .map(|flag| flag.load(Ordering::Relaxed))
        .unwrap_or(false)
}

fn run_command(request: CommandRequest<'_>) -> Result<CommandOutput, String> {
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
    let mut child = command.spawn().map_err(|err| {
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

fn effective_pandoc(pandoc: Option<&str>) -> &str {
    pandoc
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(PANDOC_DEFAULT)
}

fn convert_latex_to_typst(
    pandoc: Option<&str>,
    latex: &str,
    timeout: Duration,
    cancel: Option<&AtomicBool>,
) -> Result<String, String> {
    let program = effective_pandoc(pandoc);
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

// ---------------------------------------------------------------------------
// Output location and atomic writes
// ---------------------------------------------------------------------------

fn probe_writable_dir(dir: &Path) -> bool {
    if fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(format!(".localcas-export-probe-{}", unique_token()));
    match OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(mut file) => {
            let _ = file.write_all(b"ok");
            drop(file);
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

fn select_output_dir(downloads_dir: Option<&Path>, fallback_dir: &Path) -> Result<PathBuf, String> {
    let mut candidates: Vec<&Path> = Vec::new();
    if let Some(downloads) = downloads_dir {
        candidates.push(downloads);
    }
    candidates.push(fallback_dir);
    for candidate in candidates {
        if probe_writable_dir(candidate) {
            return Ok(candidate.to_path_buf());
        }
    }
    Err(
        "Could not write export: no writable output directory (downloads and localcas data directory are unavailable)"
            .to_string(),
    )
}

fn output_candidate(dir: &Path, timestamp: u64, extension: &str, suffix: Option<u32>) -> PathBuf {
    match suffix {
        Some(suffix) => dir.join(format!("localcas-history-{timestamp}-{suffix}.{extension}")),
        None => dir.join(format!("localcas-history-{timestamp}.{extension}")),
    }
}

fn choose_output_path(dir: &Path, timestamp: u64, extension: &str) -> PathBuf {
    let mut suffix = None;
    let mut counter = 0u32;
    loop {
        let candidate = output_candidate(dir, timestamp, extension, suffix);
        if !candidate.exists() {
            return candidate;
        }
        counter += 1;
        suffix = Some(counter);
    }
}

fn choose_output_path_with_assets(
    dir: &Path,
    timestamp: u64,
    extension: &str,
) -> (PathBuf, PathBuf) {
    let mut suffix = None;
    let mut counter = 0u32;
    loop {
        let candidate = output_candidate(dir, timestamp, extension, suffix);
        let stem = candidate
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("localcas-history-{timestamp}"));
        let assets = dir.join(format!("{stem}-assets"));
        if !candidate.exists() && !assets.exists() {
            return (candidate, assets);
        }
        counter += 1;
        suffix = Some(counter);
    }
}

fn write_file_atomic(final_path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = final_path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "output path has no parent directory",
        )
    })?;
    fs::create_dir_all(parent)?;
    let temp = parent.join(format!(".localcas-export-{}.tmp", unique_token()));
    let result = (|| -> io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, final_path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[derive(Debug, Clone)]
struct PlotSource {
    path: PathBuf,
    background: [u8; 3],
}

fn composite_plot_png(source: &Path, background: [u8; 3]) -> Result<Vec<u8>, String> {
    let decoded = crate::render::decode_png_on_background(source, background)
        .map_err(|err| format!("Could not prepare plot image `{}`: {err}", source.display()))?;
    let mut bytes = Vec::new();
    image::codecs::png::PngEncoder::new(&mut bytes)
        .write_image(
            &decoded.rgba,
            decoded.width,
            decoded.height,
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|err| format!("Could not encode plot image `{}`: {err}", source.display()))?;
    Ok(bytes)
}

fn write_plot_asset_atomic(
    source: &Path,
    background: [u8; 3],
    destination: &Path,
) -> Result<(), String> {
    let bytes = composite_plot_png(source, background)?;
    write_file_atomic(destination, &bytes).map_err(|err| {
        format!(
            "Could not write plot image `{}`: {err}",
            destination.display()
        )
    })
}

fn plot_asset_name(entry_id: u64) -> String {
    format!("plot-{entry_id}.png")
}

fn available_plot_images(entries: &[HistoryEntry]) -> HashMap<u64, PlotSource> {
    entries
        .iter()
        .filter_map(|entry| match &entry.outcome {
            Outcome::Plot {
                image_path,
                background,
            } if !image_path.as_os_str().is_empty() && image_path.is_file() => Some((
                entry.id,
                PlotSource {
                    path: image_path.clone(),
                    background: *background,
                },
            )),
            _ => None,
        })
        .collect()
}

fn check_cancel(cancel: Option<&AtomicBool>) -> Result<(), String> {
    if is_cancelled(cancel) {
        Err("export cancelled".to_string())
    } else {
        Ok(())
    }
}

fn write_final_output(
    output: &ExportOutputConfig,
    timestamp: u64,
    extension: &str,
    bytes: &[u8],
) -> Result<PathBuf, String> {
    let dir = select_output_dir(output.downloads_dir.as_deref(), &output.fallback_dir)?;
    let path = choose_output_path(&dir, timestamp, extension);
    write_file_atomic(&path, bytes)
        .map_err(|err| format!("Could not write `{}`: {err}", path.display()))?;
    Ok(path)
}

// ---------------------------------------------------------------------------
// Export pipelines
// ---------------------------------------------------------------------------

pub fn run_export(request: &ExportRequest, cancel: Option<&AtomicBool>) -> Result<PathBuf, String> {
    run_export_with_registry(request, cancel, None)
}

/// Run an export using backend manifest metadata from `registry` (for example
/// custom raw-input prefixes); `None` uses the built-in manifests.
pub fn run_export_with_registry(
    request: &ExportRequest,
    cancel: Option<&AtomicBool>,
    registry: Option<&BackendRegistry>,
) -> Result<PathBuf, String> {
    if !has_exportable_history(&request.entries) {
        return Err("Nothing to export: calculation history has no completed entries".to_string());
    }
    check_cancel(cancel)?;
    let prefixes = registry
        .map(RawPrefixes::from_registry)
        .unwrap_or_else(RawPrefixes::builtins);
    let timestamp = request.output.timestamp_override.unwrap_or_else(now_secs);
    match request.format {
        ExportFormat::Latex => export_latex(request, timestamp, cancel, &prefixes),
        ExportFormat::Typst => export_typst(request, timestamp, cancel, &prefixes),
        ExportFormat::Pdf => export_pdf(request, timestamp, cancel, &prefixes),
    }
}

fn export_latex(
    request: &ExportRequest,
    timestamp: u64,
    cancel: Option<&AtomicBool>,
    prefixes: &RawPrefixes,
) -> Result<PathBuf, String> {
    let plots = available_plot_images(&request.entries);
    if plots.is_empty() {
        let content = render_latex_document_with_clean_images_prefixes(
            &request.entries,
            request.latex_preamble.as_deref(),
            request.clean,
            |_, path| path.display().to_string(),
            prefixes,
        )?;
        check_cancel(cancel)?;
        return write_final_output(
            &request.output,
            timestamp,
            extension_for(request.format),
            content.as_bytes(),
        );
    }

    let dir = select_output_dir(
        request.output.downloads_dir.as_deref(),
        &request.output.fallback_dir,
    )?;
    let dir = fs::canonicalize(&dir).unwrap_or(dir);
    let (output_path, assets_dir) = choose_output_path_with_assets(&dir, timestamp, "tex");
    let display_paths: HashMap<u64, String> = plots
        .keys()
        .map(|entry_id| {
            let asset_path = assets_dir.join(plot_asset_name(*entry_id));
            (*entry_id, asset_path.to_string_lossy().into_owned())
        })
        .collect();
    let content = render_latex_document_with_clean_images_prefixes(
        &request.entries,
        request.latex_preamble.as_deref(),
        request.clean,
        |entry_id, path| {
            display_paths
                .get(&entry_id)
                .cloned()
                .unwrap_or_else(|| path.display().to_string())
        },
        prefixes,
    )?;
    check_cancel(cancel)?;

    let cleanup_assets = |dir: &Path| {
        let _ = fs::remove_dir_all(dir);
    };
    if let Err(err) = fs::create_dir_all(&assets_dir) {
        return Err(format!(
            "Could not create plot assets directory `{}`: {err}",
            assets_dir.display()
        ));
    }
    for (entry_id, source) in &plots {
        if let Err(err) = check_cancel(cancel) {
            cleanup_assets(&assets_dir);
            return Err(err);
        }
        let destination = assets_dir.join(plot_asset_name(*entry_id));
        if let Err(err) = write_plot_asset_atomic(&source.path, source.background, &destination) {
            cleanup_assets(&assets_dir);
            return Err(err);
        }
    }
    check_cancel(cancel).inspect_err(|_| {
        cleanup_assets(&assets_dir);
    })?;
    if let Err(err) = write_file_atomic(&output_path, content.as_bytes()) {
        cleanup_assets(&assets_dir);
        return Err(format!(
            "Could not write `{}`: {err}",
            output_path.display()
        ));
    }
    Ok(output_path)
}

fn export_typst(
    request: &ExportRequest,
    timestamp: u64,
    cancel: Option<&AtomicBool>,
    prefixes: &RawPrefixes,
) -> Result<PathBuf, String> {
    // Validate the template (and marker) before touching the output directory.
    resolve_typst_template(request.typst_template.as_deref())?;
    let dir = select_output_dir(
        request.output.downloads_dir.as_deref(),
        &request.output.fallback_dir,
    )?;
    let (output_path, assets_dir) = choose_output_path_with_assets(&dir, timestamp, "typ");
    let assets_name = assets_dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "assets".to_string());
    let plots = available_plot_images(&request.entries);
    let mut convert = |latex: &str| {
        convert_latex_to_typst(request.pandoc.as_deref(), latex, request.timeout, cancel)
    };
    let content = if plots.is_empty() {
        render_typst_document_with_clean_images_prefixes(
            &request.entries,
            request.typst_template.as_deref(),
            request.clean,
            &mut convert,
            |_, path| path.display().to_string(),
            prefixes,
        )?
    } else {
        render_typst_document_with_clean_images_prefixes(
            &request.entries,
            request.typst_template.as_deref(),
            request.clean,
            &mut convert,
            |entry_id, _path| format!("{assets_name}/{}", plot_asset_name(entry_id)),
            prefixes,
        )?
    };
    check_cancel(cancel)?;

    let cleanup_assets = |dir: &Path| {
        let _ = fs::remove_dir_all(dir);
    };
    if !plots.is_empty() {
        if let Err(err) = fs::create_dir_all(&assets_dir) {
            return Err(format!(
                "Could not create plot assets directory `{}`: {err}",
                assets_dir.display()
            ));
        }
        for (entry_id, source) in &plots {
            if let Err(err) = check_cancel(cancel) {
                cleanup_assets(&assets_dir);
                return Err(err);
            }
            let destination = assets_dir.join(plot_asset_name(*entry_id));
            if let Err(err) = write_plot_asset_atomic(&source.path, source.background, &destination)
            {
                cleanup_assets(&assets_dir);
                return Err(err);
            }
        }
    }
    check_cancel(cancel).inspect_err(|_| {
        if !plots.is_empty() {
            cleanup_assets(&assets_dir);
        }
    })?;
    if let Err(err) = write_file_atomic(&output_path, content.as_bytes()) {
        if !plots.is_empty() {
            cleanup_assets(&assets_dir);
        }
        return Err(format!(
            "Could not write `{}`: {err}",
            output_path.display()
        ));
    }
    Ok(output_path)
}

fn export_pdf(
    request: &ExportRequest,
    timestamp: u64,
    cancel: Option<&AtomicBool>,
    prefixes: &RawPrefixes,
) -> Result<PathBuf, String> {
    resolve_typst_template(request.typst_template.as_deref())?;
    let temp = TempExportDir::new()?;
    let temp_dir = temp.path();
    let plots = available_plot_images(&request.entries);
    if !plots.is_empty() {
        let assets_dir = temp_dir.join("assets");
        fs::create_dir_all(&assets_dir).map_err(|err| {
            format!(
                "Could not create temporary plot assets directory `{}`: {err}",
                assets_dir.display()
            )
        })?;
        for (entry_id, source) in &plots {
            check_cancel(cancel)?;
            let destination = assets_dir.join(plot_asset_name(*entry_id));
            write_plot_asset_atomic(&source.path, source.background, &destination)?;
        }
    }
    let mut convert = |latex: &str| {
        convert_latex_to_typst(request.pandoc.as_deref(), latex, request.timeout, cancel)
    };
    let content = render_typst_document_with_clean_images_prefixes(
        &request.entries,
        request.typst_template.as_deref(),
        request.clean,
        &mut convert,
        |entry_id, path| {
            if plots.contains_key(&entry_id) {
                format!("assets/{}", plot_asset_name(entry_id))
            } else {
                path.display().to_string()
            }
        },
        prefixes,
    )?;
    check_cancel(cancel)?;
    let input_path = temp_dir.join("document.typ");
    let pdf_path = temp_dir.join("document.pdf");
    fs::write(&input_path, content.as_bytes())
        .map_err(|err| format!("Could not write temporary Typst document: {err}"))?;

    let root = temp_dir.to_string_lossy().into_owned();
    let input = input_path.to_string_lossy().into_owned();
    let output = pdf_path.to_string_lossy().into_owned();
    let args = vec![
        "compile".to_string(),
        "--root".to_string(),
        root,
        input,
        output,
    ];
    let program = request.typst_program.trim();
    let program = if program.is_empty() {
        DEFAULT_TYPST_PROGRAM
    } else {
        program
    };
    run_command(CommandRequest {
        program,
        args: &args,
        stdin: None,
        timeout: request.timeout,
        cancel,
        label: "typst",
        install_hint: "install typst to export PDF",
    })?;
    check_cancel(cancel)?;
    let pdf = fs::read(&pdf_path).map_err(|err| {
        format!(
            "typst did not produce a PDF at `{}`: {err}",
            pdf_path.display()
        )
    })?;
    if pdf.is_empty() || !pdf.starts_with(b"%PDF") {
        return Err("typst did not produce a valid PDF".to_string());
    }
    write_final_output(&request.output, timestamp, "pdf", &pdf)
}

// ---------------------------------------------------------------------------
// Background job manager
// ---------------------------------------------------------------------------

pub struct ExportManager {
    tx: Sender<Result<PathBuf, String>>,
    rx: Receiver<Result<PathBuf, String>>,
    running: bool,
    last_result: Option<Result<PathBuf, String>>,
    cancel: Option<Arc<AtomicBool>>,
    cancel_requested: bool,
    last_was_cancelled: bool,
}

impl Default for ExportManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ExportManager {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            running: false,
            last_result: None,
            cancel: None,
            cancel_requested: false,
            last_was_cancelled: false,
        }
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn is_cancelling(&self) -> bool {
        self.running && self.cancel_requested
    }

    pub fn last_result(&self) -> Option<&Result<PathBuf, String>> {
        self.last_result.as_ref()
    }

    pub fn last_was_cancelled(&self) -> bool {
        self.last_was_cancelled
    }

    pub fn dismiss(&mut self) {
        self.last_result = None;
        self.last_was_cancelled = false;
    }

    pub fn cancel(&mut self) {
        if let Some(flag) = &self.cancel {
            flag.store(true, Ordering::Relaxed);
            self.cancel_requested = true;
        }
    }

    pub fn start(&mut self, ctx: &egui::Context, request: ExportRequest) -> bool {
        self.start_inner(ctx, request, None)
    }

    /// Start an export with backend registry metadata for manifest raw
    /// prefixes and labels.
    pub fn start_with_registry(
        &mut self,
        ctx: &egui::Context,
        request: ExportRequest,
        registry: Arc<BackendRegistry>,
    ) -> bool {
        self.start_inner(ctx, request, Some(registry))
    }

    fn start_inner(
        &mut self,
        ctx: &egui::Context,
        request: ExportRequest,
        registry: Option<Arc<BackendRegistry>>,
    ) -> bool {
        if self.running || !has_exportable_history(&request.entries) {
            return false;
        }
        self.running = true;
        self.last_result = None;
        self.cancel_requested = false;
        self.last_was_cancelled = false;
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel = Some(cancel.clone());
        let tx = self.tx.clone();
        let repaint_ctx = ctx.clone();
        let spawn_result = thread::Builder::new()
            .name("localcas-export".to_string())
            .spawn(move || {
                let result = match registry {
                    Some(registry) => run_export_with_registry(
                        &request,
                        Some(cancel.as_ref()),
                        Some(registry.as_ref()),
                    ),
                    None => run_export(&request, Some(cancel.as_ref())),
                };
                let _ = tx.send(result);
                repaint_ctx.request_repaint();
            });
        if let Err(err) = spawn_result {
            self.running = false;
            self.cancel = None;
            self.cancel_requested = false;
            self.last_result = Some(Err(format!("Could not start export thread: {err}")));
            return false;
        }
        true
    }

    pub fn poll(&mut self) {
        while let Ok(mut result) = self.rx.try_recv() {
            let cancelled = self.cancel_requested
                && matches!(&result, Err(message) if message.contains("export cancelled"));
            if cancelled {
                result = Err("Export cancelled.".to_string());
            }
            self.running = false;
            self.cancel = None;
            self.cancel_requested = false;
            self.last_was_cancelled = cancelled;
            self.last_result = Some(result);
        }
    }
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
