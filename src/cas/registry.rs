//! Pure backend-manifest registry: built-in manifests plus user manifests
//! loaded from `<config_dir>/manifests`.
//!
//! Loading performs no process execution, script execution, or network access.
//! Built-in manifests are always available and their backend ids are reserved;
//! user manifests cannot shadow built-ins, cannot duplicate another user
//! manifest, and cannot duplicate an override persistence key. Per-file errors
//! are collected without discarding valid manifests.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use crate::cas::manifest::{
    builtin_manifests, load_manifests_from_dir, BackendManifest, BackendMetadata, ManifestError,
    ManifestFileError,
};
use crate::cas::{BackendCapabilities, BackendDescriptor, BackendId};

/// One loaded manifest together with its optional user source file.
#[derive(Debug, Clone, PartialEq, Eq)]
struct RegistryEntry {
    id: BackendId,
    manifest: BackendManifest,
    source: Option<PathBuf>,
}

/// Immutable set of built-in and user backend manifests.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BackendRegistry {
    entries: Vec<RegistryEntry>,
    user_errors: Vec<ManifestFileError>,
}

impl BackendRegistry {
    /// Build a registry containing only the canonical built-in manifests.
    pub fn builtins() -> Result<Self, Vec<ManifestError>> {
        let manifests = builtin_manifests()?;
        let entries = manifests
            .into_iter()
            .map(|manifest| {
                let id = manifest
                    .backend_id()
                    .expect("built-in manifest ids are validated built-ins");
                RegistryEntry {
                    id,
                    manifest,
                    source: None,
                }
            })
            .collect();
        Ok(Self {
            entries,
            user_errors: Vec::new(),
        })
    }

    /// Load built-ins plus user manifests from `<config_dir>/manifests`.
    ///
    /// A missing `manifests` directory is normal and yields no errors. Invalid
    /// user files, reserved ids, duplicate ids, and duplicate override keys are
    /// reported per file in [`Self::user_errors`] while valid manifests remain
    /// loaded.
    pub fn load_from_config_dir(config_dir: &Path) -> Result<Self, Vec<ManifestError>> {
        let mut registry = Self::builtins()?;
        registry.load_user_manifests(&config_dir.join("manifests"));
        Ok(registry)
    }

    fn load_user_manifests(&mut self, manifests_dir: &Path) {
        if !manifests_dir.exists() {
            return;
        }
        let load = load_manifests_from_dir(manifests_dir);
        self.user_errors.extend(load.errors);

        let mut occupied_ids: BTreeMap<BackendId, String> = self
            .entries
            .iter()
            .map(|entry| {
                (
                    entry.id,
                    entry
                        .source
                        .as_ref()
                        .map(|path| path.display().to_string())
                        .unwrap_or_else(|| "a built-in manifest".to_string()),
                )
            })
            .collect();
        let mut occupied_override_keys: BTreeMap<String, String> = self
            .entries
            .iter()
            .map(|entry| {
                (
                    entry.manifest.backend.override_key.clone(),
                    entry
                        .source
                        .as_ref()
                        .map(|path| path.display().to_string())
                        .unwrap_or_else(|| format!("built-in `{}`", entry.id.as_str())),
                )
            })
            .collect();

        for loaded in load.manifests {
            let Some(id) = loaded.manifest.backend_id() else {
                self.user_errors.push(ManifestFileError {
                    file: loaded.file,
                    errors: vec![ManifestError {
                        path: "backend.id".to_string(),
                        line: None,
                        column: None,
                        message: "manifest backend id is not a valid backend identifier"
                            .to_string(),
                    }],
                });
                continue;
            };
            if id.is_builtin() {
                self.user_errors.push(ManifestFileError {
                    file: loaded.file,
                    errors: vec![ManifestError {
                        path: "backend.id".to_string(),
                        line: None,
                        column: None,
                        message: format!(
                            "backend id `{}` is reserved by a built-in manifest",
                            id.as_str()
                        ),
                    }],
                });
                continue;
            }
            if let Some(first) = occupied_ids.get(&id) {
                self.user_errors.push(ManifestFileError {
                    file: loaded.file,
                    errors: vec![ManifestError {
                        path: "backend.id".to_string(),
                        line: None,
                        column: None,
                        message: format!(
                            "duplicate backend id `{}` (already defined in {first})",
                            id.as_str()
                        ),
                    }],
                });
                continue;
            }
            let override_key = loaded.manifest.backend.override_key.clone();
            if let Some(first) = occupied_override_keys.get(&override_key) {
                self.user_errors.push(ManifestFileError {
                    file: loaded.file,
                    errors: vec![ManifestError {
                        path: "backend.override_key".to_string(),
                        line: None,
                        column: None,
                        message: format!(
                            "override_key `{override_key}` is already used by {first}"
                        ),
                    }],
                });
                continue;
            }
            occupied_ids.insert(id, loaded.file.display().to_string());
            occupied_override_keys.insert(override_key, loaded.file.display().to_string());
            self.entries.push(RegistryEntry {
                id,
                manifest: loaded.manifest,
                source: Some(loaded.file),
            });
        }
        self.user_errors.sort_by(|a, b| a.file.cmp(&b.file));
    }

    /// All loaded manifests in deterministic order: five built-ins in canonical
    /// order, then user manifests sorted by file name.
    pub fn manifests(&self) -> Vec<&BackendManifest> {
        self.entries.iter().map(|entry| &entry.manifest).collect()
    }

    /// Look up one manifest by runtime backend id.
    pub fn get(&self, id: BackendId) -> Option<&BackendManifest> {
        self.entries
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| &entry.manifest)
    }

    /// Metadata for one manifest.
    pub fn metadata(&self, id: BackendId) -> Option<&BackendMetadata> {
        self.get(id).map(|manifest| &manifest.backend)
    }

    /// Runtime descriptor for one manifest, including custom backend ids.
    pub fn descriptor(&self, id: BackendId) -> Option<BackendDescriptor> {
        self.get(id).and_then(BackendManifest::descriptor)
    }

    /// Runtime capability table for one manifest.
    pub fn capabilities(&self, id: BackendId) -> Option<BackendCapabilities> {
        let manifest = self.get(id)?;
        Some(manifest.capabilities.to_backend_capabilities(id))
    }

    /// Source file for a user manifest; `None` for built-ins and unknown ids.
    pub fn manifest_source(&self, id: BackendId) -> Option<&Path> {
        self.entries
            .iter()
            .find(|entry| entry.id == id)
            .and_then(|entry| entry.source.as_deref())
    }

    /// Per-file errors encountered while loading user manifests.
    pub fn user_errors(&self) -> &[ManifestFileError] {
        &self.user_errors
    }

    /// Number of loaded manifests (built-ins plus accepted user manifests).
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when no manifests are loaded (never true for a valid built-in registry).
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl fmt::Display for BackendRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "BackendRegistry({} manifests, {} user errors)",
            self.entries.len(),
            self.user_errors.len()
        )
    }
}
