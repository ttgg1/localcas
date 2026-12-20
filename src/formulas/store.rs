use std::collections::HashSet;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::{builtin_formulas, Formula};

pub const RECENT_CAP: usize = 12;
pub const CUSTOM_FORMULAS_FILE: &str = "formulas.json";
pub const FORMULA_META_FILE: &str = "formula_meta.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationError {
    pub field: &'static str,
    pub message: String,
}

impl ValidationError {
    fn new(field: &'static str, message: impl Into<String>) -> Self {
        Self {
            field,
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormulaMeta {
    #[serde(default)]
    pub favorites: Vec<String>,
    #[serde(default)]
    pub recent: Vec<String>,
}

impl FormulaMeta {
    fn sanitized(mut self) -> Self {
        let favorites: HashSet<String> = self.favorites.into_iter().collect();
        let mut favorites: Vec<String> = favorites.into_iter().collect();
        favorites.sort();
        self.favorites = favorites;
        let mut recent = Vec::new();
        for id in self.recent {
            if !id.trim().is_empty() && !recent.contains(&id) {
                recent.push(id);
            }
        }
        recent.truncate(RECENT_CAP);
        self.recent = recent;
        self
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FormulaStore {
    pub custom: Vec<Formula>,
    pub favorites: HashSet<String>,
    pub recent: Vec<String>,
}

pub fn validate_formula(formula: &Formula) -> Vec<ValidationError> {
    let mut errors = Vec::new();
    if formula.title.trim().is_empty() {
        errors.push(ValidationError::new("title", "Title is required."));
    }
    if formula.subject.trim().is_empty() {
        errors.push(ValidationError::new("subject", "Subject is required."));
    }
    if formula.topic.trim().is_empty() {
        errors.push(ValidationError::new("topic", "Topic is required."));
    }
    if formula.latex.trim().is_empty() {
        errors.push(ValidationError::new("latex", "LaTeX formula is required."));
    } else if let Err(error) = crate::render::validate_latex(&formula.latex) {
        errors.push(ValidationError::new(
            "latex",
            format!("LaTeX formula is not valid: {error}"),
        ));
    }
    if formula.description.trim().is_empty() {
        errors.push(ValidationError::new(
            "description",
            "Description is required.",
        ));
    }
    for variable in &formula.variables {
        if variable.symbol.trim().is_empty()
            || variable.meaning.trim().is_empty()
            || variable.units.trim().is_empty()
        {
            errors.push(ValidationError::new(
                "variables",
                "Each variable row needs a symbol, meaning, and units (remove blank rows).",
            ));
            break;
        }
    }
    errors
}

pub fn record_recent(recent: &mut Vec<String>, id: &str) {
    if id.trim().is_empty() {
        return;
    }
    recent.retain(|existing| existing != id);
    recent.insert(0, id.to_string());
    recent.truncate(RECENT_CAP);
}

pub fn toggle_favorite(favorites: &mut HashSet<String>, id: &str) -> bool {
    if favorites.remove(id) {
        false
    } else {
        favorites.insert(id.to_string());
        true
    }
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Write `bytes` to `path` atomically: write a sibling temp file, flush it,
/// and rename it over the destination. On any failure the temp file is removed
/// and the existing destination is left untouched.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("data");
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_path = parent.join(format!(
        ".{file_name}.tmp-{}-{stamp}-{counter}",
        std::process::id()
    ));

    let write_result = (|| -> io::Result<()> {
        let mut file = fs::File::create(&temp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(error) = write_result {
        let _ = fs::remove_file(&temp_path);
        return Err(error);
    }
    if let Err(error) = fs::rename(&temp_path, path) {
        let _ = fs::remove_file(&temp_path);
        return Err(error);
    }
    Ok(())
}

fn load_custom(dir: &Path) -> Vec<Formula> {
    fs::read_to_string(dir.join(CUSTOM_FORMULAS_FILE))
        .ok()
        .and_then(|raw| serde_json::from_str::<Vec<Formula>>(&raw).ok())
        .unwrap_or_default()
}

fn load_meta(dir: &Path) -> FormulaMeta {
    fs::read_to_string(dir.join(FORMULA_META_FILE))
        .ok()
        .and_then(|raw| serde_json::from_str::<FormulaMeta>(&raw).ok())
        .unwrap_or_default()
        .sanitized()
}

fn save_custom_list(dir: &Path, custom: &[Formula]) -> io::Result<()> {
    let json = serde_json::to_vec_pretty(custom)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    atomic_write(&dir.join(CUSTOM_FORMULAS_FILE), &json)
}

fn save_meta_values(dir: &Path, favorites: &HashSet<String>, recent: &[String]) -> io::Result<()> {
    let mut favorites: Vec<String> = favorites.iter().cloned().collect();
    favorites.sort();
    let meta = FormulaMeta {
        favorites,
        recent: recent.to_vec(),
    }
    .sanitized();
    let json = serde_json::to_vec_pretty(&meta)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    atomic_write(&dir.join(FORMULA_META_FILE), &json)
}

impl FormulaStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load(dir: &Path) -> Self {
        let meta = load_meta(dir);
        Self {
            custom: load_custom(dir),
            favorites: meta.favorites.into_iter().collect(),
            recent: meta.recent,
        }
    }

    pub fn save_custom(&self, dir: &Path) -> io::Result<()> {
        save_custom_list(dir, &self.custom)
    }

    pub fn save_meta(&self, dir: &Path) -> io::Result<()> {
        save_meta_values(dir, &self.favorites, &self.recent)
    }

    pub fn create_custom(&mut self, dir: &Path, mut formula: Formula) -> Result<Formula, String> {
        let errors = validate_formula(&formula);
        if !errors.is_empty() {
            return Err(errors
                .into_iter()
                .map(|error| error.message)
                .collect::<Vec<_>>()
                .join(" "));
        }
        formula.id = next_custom_id(&self.custom);
        let mut candidate = self.custom.clone();
        candidate.push(formula.clone());
        save_custom_list(dir, &candidate)
            .map_err(|error| format!("Could not save custom formulas: {error}"))?;
        self.custom = candidate;
        Ok(formula)
    }

    pub fn update_custom(&mut self, dir: &Path, formula: Formula) -> Result<Formula, String> {
        if is_builtin_id(&formula.id) && !self.custom.iter().any(|f| f.id == formula.id) {
            return Err("Built-in formulas are read-only and cannot be edited.".to_string());
        }
        if !self.custom.iter().any(|f| f.id == formula.id) {
            return Err("Formula not found. Only user-added formulas can be edited.".to_string());
        }
        let errors = validate_formula(&formula);
        if !errors.is_empty() {
            return Err(errors
                .into_iter()
                .map(|error| error.message)
                .collect::<Vec<_>>()
                .join(" "));
        }
        let mut candidate = self.custom.clone();
        let Some(slot) = candidate.iter_mut().find(|f| f.id == formula.id) else {
            return Err("Formula not found.".to_string());
        };
        *slot = formula.clone();
        save_custom_list(dir, &candidate)
            .map_err(|error| format!("Could not save custom formulas: {error}"))?;
        self.custom = candidate;
        Ok(formula)
    }

    pub fn delete_custom(&mut self, dir: &Path, id: &str) -> Result<(), String> {
        if !self.custom.iter().any(|f| f.id == id) {
            if is_builtin_id(id) {
                return Err("Built-in formulas are read-only and cannot be deleted.".to_string());
            }
            return Err("Formula not found.".to_string());
        }
        let candidate: Vec<Formula> = self
            .custom
            .iter()
            .filter(|formula| formula.id != id)
            .cloned()
            .collect();
        let mut new_favorites = self.favorites.clone();
        let favorites_changed = new_favorites.remove(id);
        let mut new_recent = self.recent.clone();
        let recent_len = new_recent.len();
        new_recent.retain(|recent_id| recent_id != id);
        let recent_changed = new_recent.len() != recent_len;
        save_custom_list(dir, &candidate)
            .map_err(|error| format!("Could not save custom formulas: {error}"))?;
        if favorites_changed || recent_changed {
            if let Err(error) = save_meta_values(dir, &new_favorites, &new_recent) {
                let _ = save_custom_list(dir, &self.custom);
                return Err(format!("Could not save formula metadata: {error}"));
            }
        }
        self.custom = candidate;
        self.favorites = new_favorites;
        self.recent = new_recent;
        Ok(())
    }

    pub fn toggle_favorite_persist(&mut self, dir: &Path, id: &str) -> Result<bool, String> {
        let mut favorites = self.favorites.clone();
        let favorite = toggle_favorite(&mut favorites, id);
        save_meta_values(dir, &favorites, &self.recent)
            .map_err(|error| format!("Could not save favorites: {error}"))?;
        self.favorites = favorites;
        Ok(favorite)
    }

    pub fn record_recent_persist(&mut self, dir: &Path, id: &str) -> Result<(), String> {
        let mut recent = self.recent.clone();
        record_recent(&mut recent, id);
        save_meta_values(dir, &self.favorites, &recent)
            .map_err(|error| format!("Could not save recent formulas: {error}"))?;
        self.recent = recent;
        Ok(())
    }

    pub fn find(&self, id: &str) -> Option<&Formula> {
        self.custom
            .iter()
            .find(|formula| formula.id == id)
            .or_else(|| builtin_formulas().iter().find(|formula| formula.id == id))
    }

    pub fn is_custom(&self, id: &str) -> bool {
        self.custom.iter().any(|formula| formula.id == id)
    }
}

fn is_builtin_id(id: &str) -> bool {
    builtin_formulas().iter().any(|formula| formula.id == id)
}

pub fn next_custom_id(existing: &[Formula]) -> String {
    let used = |candidate: &str| {
        existing.iter().any(|formula| formula.id == candidate)
            || builtin_formulas()
                .iter()
                .any(|formula| formula.id == candidate)
    };
    let mut n = 1u64;
    loop {
        let candidate = format!("user-{n}");
        if !used(&candidate) {
            return candidate;
        }
        n += 1;
    }
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
