use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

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

fn default_color_scheme_id() -> String {
    crate::app::scheme::default_scheme().id.to_string()
}

fn default_plot_background() -> [u8; 3] {
    crate::app::scheme::plot_style(&crate::app::scheme::default_scheme()).background
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub layout: LayoutMode,
    #[serde(default = "default_color_scheme_id")]
    pub color_scheme: String,
    pub sage_python: Option<String>,
    #[serde(default)]
    pub pandoc: Option<String>,
    #[serde(default)]
    pub tour_completed: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            layout: LayoutMode::Rail,
            color_scheme: default_color_scheme_id(),
            sage_python: None,
            pandoc: None,
            tour_completed: false,
        }
    }
}

impl Settings {
    /// Canonicalize persisted values: unknown or stale scheme ids fall back to
    /// the dark default without failing startup.
    pub fn sanitized(mut self) -> Self {
        self.color_scheme = crate::app::scheme::scheme_by_id(&self.color_scheme)
            .id
            .to_string();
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
        let entry = HistoryEntry {
            id,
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
    match result {
        Err(message) => Outcome::Error { message },
        Ok(result) if !result.ok => Outcome::Error {
            message: result
                .error
                .map(|error| error.message)
                .unwrap_or_else(|| "Sage error".to_string()),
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
mod tests {
    use super::*;
    use crate::sage::ErrorInfo;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(name: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let dir = std::env::temp_dir().join(format!(
                "localcas-test-{}-{}-{}",
                std::process::id(),
                name,
                nanos
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn value_entry(id: u64, text: &str) -> HistoryEntry {
        HistoryEntry {
            id,
            input: format!("input {id}"),
            latex: None,
            sage_display: format!("sage_display {id}"),
            kind: CalculationKind::Expression,
            outcome: Outcome::Value {
                latex: None,
                text: text.to_string(),
                stdout: String::new(),
            },
            created_at_secs: id,
        }
    }

    fn pending_entry(id: u64) -> HistoryEntry {
        HistoryEntry {
            outcome: Outcome::Pending,
            ..value_entry(id, "")
        }
    }

    #[test]
    fn selected_entry_falls_back_to_latest() {
        let empty = Session::new(Vec::new());
        assert!(selected_entry(&empty).is_none());

        let mut session = Session::new(vec![value_entry(1, "a"), value_entry(2, "b")]);
        assert_eq!(selected_entry(&session).map(|entry| entry.id), Some(2));

        session.select(Some(1));
        assert_eq!(selected_entry(&session).map(|entry| entry.id), Some(1));

        session.select(Some(99));
        assert_eq!(selected_entry(&session).map(|entry| entry.id), Some(2));

        session.select(None);
        assert_eq!(selected_entry(&session).map(|entry| entry.id), Some(2));

        session.select(Some(2));
        assert_eq!(selected_entry(&session).map(|entry| entry.id), Some(2));
    }

    #[test]
    fn copy_helpers_and_status_labels_cover_outcomes() {
        assert_eq!(copy_latex_text(Some(r"\frac{1}{2}"), "1/2"), r"\frac{1}{2}");
        assert_eq!(copy_latex_text(Some(""), "1/2"), "1/2");
        assert_eq!(copy_latex_text(None, "1/2"), "1/2");

        assert_eq!(copy_plain_text(Some(r"x^2"), "x^2", "out"), "x^2");
        assert_eq!(copy_plain_text(Some(r"x^2"), "  ", "out"), r"x^2");
        assert_eq!(copy_plain_text(None, "", "out"), "out");
        assert_eq!(copy_plain_text(None, "", ""), "");

        assert_eq!(outcome_status_label(&Outcome::Pending), "Pending");
        assert_eq!(
            outcome_status_label(&Outcome::Value {
                latex: None,
                text: String::new(),
                stdout: String::new(),
            }),
            "Result"
        );
        assert_eq!(
            outcome_status_label(&Outcome::Plot {
                image_path: PathBuf::from("plot.png"),
                background: default_plot_background(),
            }),
            "Plot"
        );
        assert_eq!(
            outcome_status_label(&Outcome::Error {
                message: "boom".to_string(),
            }),
            "Error"
        );
        assert_eq!(outcome_status_label(&Outcome::Cancelled), "Cancelled");
    }

    #[test]
    fn settings_roundtrip_defaults_and_corrupt() {
        let root = TestDir::new("settings");
        let missing = root.path().join("missing");

        assert_eq!(
            Settings::default(),
            Settings {
                layout: LayoutMode::Rail,
                color_scheme: "dark_laboratory".to_string(),
                sage_python: None,
                pandoc: None,
                tour_completed: false,
            }
        );
        assert_eq!(load_settings(&missing), Settings::default());

        let dir = root.path().join("nested").join("settings");
        let settings = Settings {
            layout: LayoutMode::Desk,
            color_scheme: "nord".to_string(),
            sage_python: Some("/usr/bin/python".to_string()),
            pandoc: None,
            tour_completed: false,
        };
        save_settings(&dir, &settings).unwrap();
        assert!(dir.join("settings.json").exists());
        assert_eq!(load_settings(&dir), settings);

        fs::write(dir.join("settings.json"), "not json").unwrap();
        assert_eq!(load_settings(&dir), Settings::default());
    }

    #[test]
    fn settings_color_scheme_defaults_roundtrip_and_unknown_fallback() {
        use crate::app::scheme::{default_scheme, plot_style};

        assert_eq!(Settings::default().color_scheme, "dark_laboratory");
        assert_eq!(
            Settings::default().color_scheme,
            default_scheme().id.to_string()
        );

        let root = TestDir::new("scheme-settings");
        let dir = root.path().join("dir");
        fs::create_dir_all(&dir).unwrap();

        // Old settings JSON without the field loads the default scheme.
        fs::write(
            dir.join("settings.json"),
            r#"{"layout":"Desk","sage_python":null}"#,
        )
        .unwrap();
        let loaded = load_settings(&dir);
        assert_eq!(loaded.layout, LayoutMode::Desk);
        assert_eq!(loaded.color_scheme, "dark_laboratory");

        // Known scheme persists across save/load.
        let settings = Settings {
            layout: LayoutMode::Rail,
            color_scheme: "tokyo_night".to_string(),
            sage_python: None,
            pandoc: None,
            tour_completed: false,
        };
        save_settings(&dir, &settings).unwrap();
        assert_eq!(load_settings(&dir), settings);

        // Unknown id falls back to the dark default on load and apply.
        fs::write(
            dir.join("settings.json"),
            r#"{"layout":"Rail","color_scheme":"neon_unknown","sage_python":null}"#,
        )
        .unwrap();
        let loaded = load_settings(&dir);
        assert_eq!(loaded.color_scheme, "dark_laboratory");

        // Settings::sanitized canonicalizes too, for arbitrary in-memory ids.
        let mut unknown = Settings {
            color_scheme: "nope".to_string(),
            ..Settings::default()
        };
        unknown = unknown.sanitized();
        assert_eq!(unknown.color_scheme, "dark_laboratory");

        let _ = plot_style(&default_scheme());
    }

    #[test]
    fn settings_pandoc_defaults_roundtrips_and_legacy_missing() {
        assert_eq!(Settings::default().pandoc, None);

        let root = TestDir::new("pandoc-settings");
        let dir = root.path().join("dir");
        fs::create_dir_all(&dir).unwrap();

        // Old settings JSON without the field loads None.
        fs::write(
            dir.join("settings.json"),
            r#"{"layout":"Desk","color_scheme":"nord","sage_python":null}"#,
        )
        .unwrap();
        let legacy = load_settings(&dir);
        assert_eq!(legacy.layout, LayoutMode::Desk);
        assert_eq!(legacy.color_scheme, "nord");
        assert_eq!(legacy.pandoc, None);

        // Some path round-trips through save/load.
        let with_override = Settings {
            layout: LayoutMode::Rail,
            color_scheme: "dark_laboratory".to_string(),
            sage_python: Some("/usr/bin/python".to_string()),
            pandoc: Some("/usr/bin/pandoc".to_string()),
            tour_completed: false,
        };
        save_settings(&dir, &with_override).unwrap();
        let saved_json = fs::read_to_string(dir.join("settings.json")).unwrap();
        let saved_value: serde_json::Value = serde_json::from_str(&saved_json).unwrap();
        assert_eq!(saved_value["pandoc"], "/usr/bin/pandoc");
        assert_eq!(load_settings(&dir), with_override);

        // None round-trips too, including clearing a previous override.
        let no_override = Settings {
            pandoc: None,
            ..with_override
        };
        save_settings(&dir, &no_override).unwrap();
        assert_eq!(load_settings(&dir).pandoc, None);

        // Sanitization leaves the override intact.
        let cleared = Settings {
            pandoc: Some("/opt/pandoc".to_string()),
            color_scheme: "unknown".to_string(),
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(cleared.pandoc.as_deref(), Some("/opt/pandoc"));
        assert_eq!(cleared.color_scheme, "dark_laboratory");
    }

    #[test]
    fn settings_tour_completed_defaults_legacy_and_roundtrip() {
        assert!(!Settings::default().tour_completed);

        let root = TestDir::new("tour-settings");
        let dir = root.path().join("dir");
        fs::create_dir_all(&dir).unwrap();

        // Legacy settings JSON without tour_completed means false (first run).
        fs::write(
            dir.join("settings.json"),
            r#"{"layout":"Desk","color_scheme":"nord","sage_python":null,"pandoc":null}"#,
        )
        .unwrap();
        let legacy = load_settings(&dir);
        assert_eq!(legacy.layout, LayoutMode::Desk);
        assert_eq!(legacy.color_scheme, "nord");
        assert!(!legacy.tour_completed);

        // true round-trips through save/load and survives sanitization.
        let completed = Settings {
            layout: LayoutMode::Rail,
            color_scheme: "dark_laboratory".to_string(),
            sage_python: None,
            pandoc: None,
            tour_completed: true,
        };
        save_settings(&dir, &completed).unwrap();
        let saved: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(dir.join("settings.json")).unwrap()).unwrap();
        assert_eq!(saved["tour_completed"], true);
        assert_eq!(load_settings(&dir), completed);
        assert!(completed.clone().sanitized().tour_completed);

        // false round-trips too.
        let reset = Settings {
            tour_completed: false,
            ..completed
        };
        save_settings(&dir, &reset).unwrap();
        assert!(!load_settings(&dir).tour_completed);
    }

    #[test]
    fn plot_outcome_background_defaults_and_roundtrips() {
        use crate::app::scheme::{default_scheme, plot_style};

        let default_background = plot_style(&default_scheme()).background;
        let legacy: Outcome =
            serde_json::from_str(r#"{"Plot":{"image_path":"plots/1.png"}}"#).unwrap();
        assert_eq!(
            legacy,
            Outcome::Plot {
                image_path: PathBuf::from("plots/1.png"),
                background: default_background,
            }
        );

        let styled = Outcome::Plot {
            image_path: PathBuf::from("plots/2.png"),
            background: [1, 2, 3],
        };
        let json = serde_json::to_string(&styled).unwrap();
        let parsed: Outcome = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, styled);
        assert!(json.contains("\"background\":[1,2,3]"));
    }

    #[test]
    fn session_prunes_in_memory_entries_to_cap_and_keeps_selection_sensible() {
        let compiled = crate::mathlang::compile("sin(x)").unwrap();

        let mut session = Session::new(Vec::new());
        for id in 0..205u64 {
            session.push_pending(id, format!("sin(x) # {id}"), &compiled);
            session.complete(
                id,
                Outcome::Value {
                    latex: None,
                    text: id.to_string(),
                    stdout: String::new(),
                },
            );
        }
        assert_eq!(session.entries.len(), HISTORY_CAP);
        assert_eq!(session.entries.first().unwrap().id, 5);
        assert_eq!(session.entries.last().unwrap().id, 204);
        assert_eq!(session.selected, Some(204));

        // Loading oversized history also prunes in memory (not only on save).
        let oversized: Vec<_> = (0..205).map(|id| value_entry(id, "v")).collect();
        let loaded = Session::new(oversized);
        assert_eq!(loaded.entries.len(), HISTORY_CAP);
        assert_eq!(loaded.entries.first().unwrap().id, 5);

        // If the selected entry gets dropped by pruning, selection falls back
        // to the newest remaining entry.
        let entries: Vec<_> = (0..HISTORY_CAP as u64)
            .map(|id| value_entry(id, "v"))
            .collect();
        let mut session = Session::new(entries);
        session.entries.push(value_entry(999, "new"));
        session.select(Some(0));
        session.prune_to_cap();
        assert_eq!(session.entries.len(), HISTORY_CAP);
        assert_eq!(session.selected, Some(999));
        assert_eq!(session.entries.last().unwrap().id, 999);
    }

    #[test]
    fn history_roundtrip_cap_and_filters_pending() {
        let root = TestDir::new("history");
        let missing = root.path().join("missing");
        assert!(load_history(&missing).is_empty());

        let dir = root.path().join("nested");
        let entries: Vec<HistoryEntry> = (0..205)
            .map(|id| value_entry(id, &format!("r{id}")))
            .collect();
        save_history(&dir, &entries).unwrap();
        let loaded = load_history(&dir);
        assert_eq!(loaded.len(), HISTORY_CAP);
        assert_eq!(loaded, entries[5..].to_vec());
        assert_eq!(loaded.first().unwrap().id, 5);
        assert_eq!(loaded.last().unwrap().id, 204);

        let with_pending = vec![
            value_entry(1, "one"),
            pending_entry(2),
            HistoryEntry {
                outcome: Outcome::Cancelled,
                ..value_entry(3, "three")
            },
        ];
        save_history(&dir, &with_pending).unwrap();
        let loaded = load_history(&dir);
        assert_eq!(loaded.iter().map(|e| e.id).collect::<Vec<_>>(), vec![1, 3]);
        assert!(loaded.iter().all(|e| e.outcome != Outcome::Pending));

        fs::write(dir.join("history.json"), "{ definitely not json").unwrap();
        assert!(load_history(&dir).is_empty());
    }

    #[test]
    fn session_transitions_and_outcome_mapping() {
        let compiled = crate::mathlang::compile("sin(x)").unwrap();

        let mut session = Session::new(Vec::new());
        assert_eq!(session.next_id, 0);
        assert_eq!(session.selected, None);

        session.push_pending(0, "sin(x)".to_string(), &compiled);
        assert_eq!(session.entries.len(), 1);
        let first = &session.entries[0];
        assert_eq!(first.id, 0);
        assert_eq!(first.input, "sin(x)");
        assert_eq!(first.latex, compiled.latex);
        assert_eq!(first.sage_display, compiled.sage_display);
        assert_eq!(first.kind, compiled.kind);
        assert_eq!(first.outcome, Outcome::Pending);
        assert!(first.created_at_secs > 0);
        assert_eq!(session.selected, Some(0));
        assert_eq!(session.next_id, 1);

        session.push_pending(5, "sin(x)".to_string(), &compiled);
        assert_eq!(session.next_id, 6);
        assert_eq!(session.selected, Some(5));
        assert_eq!(session.entries[1].outcome, Outcome::Pending);

        // Completing another entry leaves selection pointing elsewhere and leaves
        // other entries untouched.
        session.select(Some(0));
        let completed = Outcome::Value {
            latex: Some("x".to_string()),
            text: "1".to_string(),
            stdout: "out".to_string(),
        };
        session.complete(5, completed.clone());
        assert_eq!(session.entries[1].outcome, completed);
        assert_eq!(session.entries[0].outcome, Outcome::Pending);
        assert_eq!(session.selected, Some(0));

        session.cancel(0);
        assert_eq!(session.entries[0].outcome, Outcome::Cancelled);
        assert_eq!(session.entries[1].outcome, completed);
        assert_eq!(session.selected, Some(0));

        session.select(None);
        assert_eq!(session.selected, None);

        // history_for_save excludes Pending entries and preserves order.
        session.push_pending(6, "sin(x)".to_string(), &compiled);
        let saved = session.history_for_save();
        assert_eq!(saved.iter().map(|e| e.id).collect::<Vec<_>>(), vec![0, 5]);
        assert!(saved.iter().all(|e| e.outcome != Outcome::Pending));

        // Loading existing entries advances next_id past the max id.
        let restored = Session::new(vec![value_entry(3, "a"), value_entry(7, "b")]);
        assert_eq!(restored.next_id, 8);
        assert_eq!(restored.selected, None);

        // outcome_from_result mappings.
        let ok_result =
            |latex: Option<&str>, text: Option<&str>, image_path: Option<&str>| BridgeResult {
                ok: true,
                latex: latex.map(str::to_string),
                text: text.map(str::to_string),
                stdout: "out".to_string(),
                stderr: String::new(),
                image_path: image_path.map(str::to_string),
                error: None,
            };

        assert_eq!(
            outcome_from_result(
                &CalculationKind::Plot,
                Ok(ok_result(Some("plot"), Some("text"), Some("plots/7.png")))
            ),
            Outcome::Plot {
                image_path: PathBuf::from("plots/7.png"),
                background: default_plot_background(),
            }
        );
        assert_eq!(
            outcome_from_result_with_background(
                &CalculationKind::Plot,
                Ok(ok_result(Some("plot"), Some("text"), Some("plots/8.png"))),
                [10, 20, 30],
            ),
            Outcome::Plot {
                image_path: PathBuf::from("plots/8.png"),
                background: [10, 20, 30],
            }
        );

        // Plot without a path falls back to a normal Value outcome.
        assert_eq!(
            outcome_from_result(
                &CalculationKind::Plot,
                Ok(ok_result(None, Some("fallback"), None))
            ),
            Outcome::Value {
                latex: None,
                text: "fallback".to_string(),
                stdout: "out".to_string(),
            }
        );

        assert_eq!(
            outcome_from_result(
                &CalculationKind::Expression,
                Ok(ok_result(Some(r"\sin\left(x\right)"), Some("sin(x)"), None))
            ),
            Outcome::Value {
                latex: Some(r"\sin\left(x\right)".to_string()),
                text: "sin(x)".to_string(),
                stdout: "out".to_string(),
            }
        );

        // Missing text falls back to an empty string.
        assert_eq!(
            outcome_from_result(
                &CalculationKind::Expression,
                Ok(ok_result(None, None, None))
            ),
            Outcome::Value {
                latex: None,
                text: String::new(),
                stdout: "out".to_string(),
            }
        );

        let mut error_result = ok_result(None, None, None);
        error_result.ok = false;
        error_result.error = Some(ErrorInfo {
            kind: "sage".to_string(),
            message: "boom".to_string(),
        });
        assert_eq!(
            outcome_from_result(&CalculationKind::Expression, Ok(error_result)),
            Outcome::Error {
                message: "boom".to_string()
            }
        );

        let mut bare_error = ok_result(None, None, None);
        bare_error.ok = false;
        assert_eq!(
            outcome_from_result(&CalculationKind::Expression, Ok(bare_error)),
            Outcome::Error {
                message: "Sage error".to_string()
            }
        );

        assert_eq!(
            outcome_from_result(&CalculationKind::Expression, Err("died".to_string())),
            Outcome::Error {
                message: "died".to_string()
            }
        );
    }
}
