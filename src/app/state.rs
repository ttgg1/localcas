use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::cas::registry::builtin_registry;
use crate::cas::BackendId;
use crate::mathlang::{CalculationKind, CompiledCalculation};
use crate::sage::BridgeResult;

const SETTINGS_FILE: &str = "settings.json";
const HISTORY_FILE: &str = "history.json";

pub const HISTORY_CAP: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayoutMode {
    Rail,
    Desk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ExportFormat {
    #[default]
    Pdf,
    Typst,
    Latex,
}

fn default_export_format() -> ExportFormat {
    ExportFormat::Pdf
}

fn default_color_scheme_id() -> String {
    crate::app::scheme::default_scheme().id.to_string()
}

fn default_plot_background() -> [u8; 3] {
    crate::app::scheme::plot_style(&crate::app::scheme::default_scheme()).background
}

fn deserialize_backend<'de, D>(deserializer: D) -> Result<BackendId, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<String>::deserialize(deserializer)?;
    Ok(value
        .as_deref()
        .and_then(BackendId::from_stable_id)
        .unwrap_or(BackendId::Sage))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub layout: LayoutMode,
    #[serde(default = "default_color_scheme_id")]
    pub color_scheme: String,
    #[serde(default, deserialize_with = "deserialize_backend")]
    pub backend: BackendId,
    /// Canonical per-manifest executable/interpreter overrides keyed by
    /// manifest `override_key` (for example `sage_python`, `maxima_path`, or
    /// a custom manifest key). Legacy fields below are migrated into and
    /// mirrored from this map.
    #[serde(default)]
    pub backend_overrides: BTreeMap<String, String>,
    #[serde(default)]
    pub sage_python: Option<String>,
    #[serde(default)]
    pub sympy_python: Option<String>,
    #[serde(default)]
    pub maxima_path: Option<String>,
    #[serde(default)]
    pub qalc_path: Option<String>,
    #[serde(default)]
    pub gp_path: Option<String>,
    #[serde(default)]
    pub pandoc: Option<String>,
    #[serde(default)]
    pub tour_completed: bool,
    #[serde(default = "default_export_format")]
    pub export_format: ExportFormat,
    #[serde(default)]
    pub export_typst_template: Option<String>,
    #[serde(default)]
    pub export_latex_preamble: Option<String>,
    #[serde(default)]
    pub export_clean: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            layout: LayoutMode::Rail,
            color_scheme: default_color_scheme_id(),
            backend: BackendId::Sage,
            backend_overrides: BTreeMap::new(),
            sage_python: None,
            sympy_python: None,
            maxima_path: None,
            qalc_path: None,
            gp_path: None,
            pandoc: None,
            tour_completed: false,
            export_format: ExportFormat::Pdf,
            export_typst_template: None,
            export_latex_preamble: None,
            export_clean: false,
        }
    }
}

impl Settings {
    /// Legacy override keys mirrored for backwards compatibility.
    pub const LEGACY_OVERRIDE_KEYS: [&'static str; 5] = [
        "sage_python",
        "sympy_python",
        "maxima_path",
        "qalc_path",
        "gp_path",
    ];

    /// Trimmed override for `key`, honoring both the canonical map and the
    /// legacy fields when an in-memory Settings was constructed by hand.
    pub fn effective_override(&self, key: &str) -> Option<String> {
        if let Some(value) = self.backend_overrides.get(key) {
            if let Some(value) = normalize_interpreter_override(value) {
                return Some(value);
            }
        }
        let legacy = match key {
            "sage_python" => self.sage_python.as_deref(),
            "sympy_python" => self.sympy_python.as_deref(),
            "maxima_path" => self.maxima_path.as_deref(),
            "qalc_path" => self.qalc_path.as_deref(),
            "gp_path" => self.gp_path.as_deref(),
            _ => None,
        };
        legacy.and_then(normalize_interpreter_override)
    }

    /// Legacy field accessor naming for a backend override key.
    pub fn override_accessor(&self, key: &str) -> Option<String> {
        self.effective_override(key)
    }

    /// Canonical trimmed override map merged with any non-empty legacy fields.
    pub fn effective_overrides(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        for (key, value) in &self.backend_overrides {
            if let Some(value) = normalize_interpreter_override(value) {
                map.insert(key.clone(), value);
            }
        }
        for key in Self::LEGACY_OVERRIDE_KEYS {
            if !map.contains_key(key) {
                if let Some(value) = self.effective_override(key) {
                    map.insert(key.to_string(), value);
                }
            }
        }
        map
    }

    /// Set/clear one override key, keeping the legacy mirror in sync.
    pub fn set_override(&mut self, key: &str, value: Option<&str>) {
        let normalized = value.and_then(normalize_interpreter_override);
        match normalized {
            Some(value) => {
                self.backend_overrides.insert(key.to_string(), value);
            }
            None => {
                self.backend_overrides.remove(key);
            }
        }
        self.mirror_legacy_override(key);
    }

    /// Replace the whole override map and mirror known legacy fields.
    pub fn replace_overrides(&mut self, overrides: BTreeMap<String, String>) {
        self.backend_overrides = overrides
            .into_iter()
            .filter_map(|(key, value)| {
                normalize_interpreter_override(&value).map(|value| (key, value))
            })
            .collect();
        for key in Self::LEGACY_OVERRIDE_KEYS {
            self.mirror_legacy_override(key);
        }
    }

    fn mirror_legacy_override(&mut self, key: &str) {
        let value = self.backend_overrides.get(key).cloned();
        match key {
            "sage_python" => self.sage_python = value,
            "sympy_python" => self.sympy_python = value,
            "maxima_path" => self.maxima_path = value,
            "qalc_path" => self.qalc_path = value,
            "gp_path" => self.gp_path = value,
            _ => {}
        }
    }

    /// Canonicalize persisted values: unknown or stale scheme ids fall back to
    /// the dark default without failing startup. Legacy override fields are
    /// migrated into `backend_overrides`; blank values clear both.
    pub fn sanitized(mut self) -> Self {
        self.color_scheme = crate::app::scheme::scheme_by_id(&self.color_scheme)
            .id
            .to_string();
        let overrides = self.effective_overrides();
        self.replace_overrides(overrides);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Pending,
    Value {
        latex: Option<String>,
        text: String,
        stdout: String,
    },
    Plot {
        image_path: PathBuf,
        #[serde(default = "default_plot_background")]
        background: [u8; 3],
    },
    Error {
        message: String,
    },
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: u64,
    #[serde(default, deserialize_with = "deserialize_backend")]
    pub backend: BackendId,
    pub input: String,
    pub latex: Option<String>,
    pub sage_display: String,
    pub kind: CalculationKind,
    pub outcome: Outcome,
    pub created_at_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub entries: Vec<HistoryEntry>,
    pub selected: Option<u64>,
    pub next_id: u64,
}

impl Session {
    pub fn new(entries: Vec<HistoryEntry>) -> Self {
        let next_id = entries
            .iter()
            .map(|entry| entry.id.saturating_add(1))
            .max()
            .unwrap_or(0);
        let mut session = Self {
            entries,
            selected: None,
            next_id,
        };
        session.prune_to_cap();
        session
    }

    fn prune_to_cap(&mut self) {
        if self.entries.len() <= HISTORY_CAP {
            return;
        }
        let overflow = self.entries.len() - HISTORY_CAP;
        self.entries.drain(..overflow);
        if let Some(selected) = self.selected {
            if !self.entries.iter().any(|entry| entry.id == selected) {
                self.selected = self.entries.last().map(|entry| entry.id);
            }
        }
    }

    pub fn push_pending(&mut self, id: u64, input: String, compiled: &CompiledCalculation) {
        self.push_pending_for_backend(id, input, compiled, BackendId::Sage);
    }

    /// Push a pending history entry stamped with the backend that produced it.
    pub fn push_pending_for_backend(
        &mut self,
        id: u64,
        input: String,
        compiled: &CompiledCalculation,
        backend: BackendId,
    ) {
        let entry = HistoryEntry {
            id,
            backend,
            input,
            latex: compiled.latex.clone(),
            sage_display: compiled.sage_display.clone(),
            kind: compiled.kind.clone(),
            outcome: Outcome::Pending,
            created_at_secs: now_secs(),
        };
        self.entries.push(entry);
        self.next_id = self.next_id.max(id.saturating_add(1));
        self.selected = Some(id);
        self.prune_to_cap();
    }

    /// Mark every still-pending entry terminal (cancelled). Completed entries
    /// and selection are preserved. Returns true when any entry changed.
    pub fn cancel_pending(&mut self) -> bool {
        let mut changed = false;
        for entry in &mut self.entries {
            if matches!(entry.outcome, Outcome::Pending) {
                entry.outcome = Outcome::Cancelled;
                changed = true;
            }
        }
        changed
    }

    pub fn complete(&mut self, id: u64, outcome: Outcome) {
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) {
            entry.outcome = outcome;
        }
    }

    pub fn cancel(&mut self, id: u64) {
        self.complete(id, Outcome::Cancelled);
    }

    pub fn select(&mut self, id: Option<u64>) {
        self.selected = id;
    }

    pub fn history_for_save(&self) -> Vec<HistoryEntry> {
        normalize_history(&self.entries)
    }
}

pub fn selected_entry(session: &Session) -> Option<&HistoryEntry> {
    match session.selected {
        Some(id) => session
            .entries
            .iter()
            .find(|entry| entry.id == id)
            .or_else(|| session.entries.last()),
        None => session.entries.last(),
    }
}

/// Human-readable status label used for history dots and tooltips.
pub(super) fn outcome_status_label(outcome: &Outcome) -> &'static str {
    match outcome {
        Outcome::Pending => "Pending",
        Outcome::Value { .. } => "Result",
        Outcome::Plot { .. } => "Plot",
        Outcome::Error { .. } => "Error",
        Outcome::Cancelled => "Cancelled",
    }
}

/// Text copied by the `Copy LaTeX` action: the result LaTeX when present,
/// otherwise the plain-text fallback.
pub(super) fn copy_latex_text(latex: Option<&str>, fallback: &str) -> String {
    latex
        .filter(|value| !value.is_empty())
        .unwrap_or(fallback)
        .to_string()
}

/// Text copied by the `Copy text` action: the plain-text result when present,
/// otherwise the LaTeX fallback, then stdout.
pub(super) fn copy_plain_text(latex: Option<&str>, text: &str, stdout: &str) -> String {
    if !text.trim().is_empty() {
        text.to_string()
    } else if let Some(latex) = latex.filter(|value| !value.trim().is_empty()) {
        latex.to_string()
    } else {
        stdout.to_string()
    }
}

fn normalize_interpreter_override(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// Drop pending entries and keep at most the last [`HISTORY_CAP`] in order.
fn normalize_history(entries: &[HistoryEntry]) -> Vec<HistoryEntry> {
    let finished: Vec<HistoryEntry> = entries
        .iter()
        .filter(|entry| !matches!(entry.outcome, Outcome::Pending))
        .cloned()
        .collect();
    let start = finished.len().saturating_sub(HISTORY_CAP);
    finished[start..].to_vec()
}

pub fn load_settings(dir: &Path) -> Settings {
    fs::read_to_string(dir.join(SETTINGS_FILE))
        .ok()
        .and_then(|contents| serde_json::from_str::<Settings>(&contents).ok())
        .unwrap_or_default()
        .sanitized()
}

pub fn save_settings(dir: &Path, s: &Settings) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let s = s.clone().sanitized();
    let json = serde_json::to_string_pretty(&s)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    fs::write(dir.join(SETTINGS_FILE), json)
}

#[derive(Debug, Serialize, Deserialize, Default)]
struct HistoryFile {
    #[serde(default)]
    entries: Vec<HistoryEntry>,
}

pub fn load_history(dir: &Path) -> Vec<HistoryEntry> {
    fs::read_to_string(dir.join(HISTORY_FILE))
        .ok()
        .and_then(|contents| serde_json::from_str::<HistoryFile>(&contents).ok())
        .map(|file| file.entries)
        .unwrap_or_default()
}

pub fn save_history(dir: &Path, entries: &[HistoryEntry]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let file = HistoryFile {
        entries: normalize_history(entries),
    };
    let json = serde_json::to_string_pretty(&file)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    fs::write(dir.join(HISTORY_FILE), json)
}

/// Map a bridge result to a history outcome with the default scheme's plot
/// background.
pub fn outcome_from_result(
    kind: &CalculationKind,
    result: Result<BridgeResult, String>,
) -> Outcome {
    outcome_from_result_with_background(kind, result, default_plot_background())
}

/// Map a bridge result to a history outcome.
///
/// A successful plot with an image path becomes [`Outcome::Plot`] carrying
/// `plot_background` (the active scheme's plot background at submit time);
/// a plot result without a path falls back to [`Outcome::Value`] so any text
/// still reaches the history.
pub fn outcome_from_result_with_background(
    kind: &CalculationKind,
    result: Result<BridgeResult, String>,
    plot_background: [u8; 3],
) -> Outcome {
    outcome_from_result_for_backend(kind, result, plot_background, BackendId::Sage)
}

/// Map a backend result to a history outcome using the producing backend's
/// display name for bare worker errors.
pub fn outcome_from_result_for_backend(
    kind: &CalculationKind,
    result: Result<BridgeResult, String>,
    plot_background: [u8; 3],
    backend: BackendId,
) -> Outcome {
    let error_label = builtin_registry().error_label(backend);
    outcome_from_result_for_backend_with_error_label(
        kind,
        result,
        plot_background,
        error_label.as_str(),
    )
}

/// Map a backend result to a history outcome using the manifest-provided
/// error label for bare worker errors.
pub fn outcome_from_result_for_backend_with_error_label(
    kind: &CalculationKind,
    result: Result<BridgeResult, String>,
    plot_background: [u8; 3],
    error_label: &str,
) -> Outcome {
    match result {
        Err(message) => Outcome::Error { message },
        Ok(result) if !result.ok => Outcome::Error {
            message: result
                .error
                .map(|error| error.message)
                .unwrap_or_else(|| error_label.to_string()),
        },
        Ok(result) => {
            if matches!(kind, CalculationKind::Plot) {
                if let Some(path) = result.image_path.filter(|path| !path.is_empty()) {
                    return Outcome::Plot {
                        image_path: PathBuf::from(path),
                        background: plot_background,
                    };
                }
            }
            Outcome::Value {
                latex: result.latex,
                text: result.text.unwrap_or_default(),
                stdout: result.stdout,
            }
        }
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
