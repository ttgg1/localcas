//! Read-only backend registry loading, manifest selection, and discovery
//! listing for the CLI.
//!
//! Nothing in this module spawns a worker or reads/writes GUI settings,
//! history, usage, or plot caches. Discovery uses the existing bounded
//! `probe_manifest` path.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::cas::{
    manifest_uses_override, probe_manifest, BackendCapabilities, BackendFeature, BackendId,
    BackendManifest, BackendRegistry, CancellationStrategy, ManifestProbe,
};

use super::error::{CliError, CliFailure};

static NEXT_PLOT_DIR: AtomicU64 = AtomicU64::new(0);

/// Load built-in manifests plus valid user manifests from the read-only
/// config manifest directory. A missing directory is normal.
pub fn load_registry() -> Result<BackendRegistry, CliFailure> {
    BackendRegistry::load_from_config_dir(&crate::app::config_dir()).map_err(|errors| {
        let message = errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ");
        CliFailure::operation(CliError::backend(format!(
            "failed to load backend manifests: {message}"
        )))
    })
}

/// Resolve an explicit `--backend` value against loaded manifests.
pub fn resolve_manifest<'a>(
    registry: &'a BackendRegistry,
    requested: &str,
) -> Result<(BackendId, &'a BackendManifest), CliFailure> {
    let requested = requested.trim();
    let available = registry
        .manifests()
        .iter()
        .filter_map(|manifest| manifest.backend_id())
        .map(BackendId::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    let Some(id) = BackendId::from_stable_id(requested) else {
        return Err(CliFailure::usage(CliError::backend(format!(
            "unknown backend `{requested}`; available backends: {available}"
        ))));
    };
    let Some(manifest) = registry.get(id) else {
        return Err(CliFailure::usage(CliError::backend(format!(
            "unknown backend `{requested}`; available backends: {available}"
        ))));
    };
    Ok((id, manifest))
}

/// Resolve the effective explicit executable override for a manifest, applying
/// the same manifest eligibility rule as the app and trimming empty values.
pub fn effective_override_exe(
    manifest: &BackendManifest,
    requested: Option<&str>,
) -> Option<String> {
    if !manifest_uses_override(manifest) {
        return None;
    }
    requested
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

/// Availability state serialized as `available`/`unavailable`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackendAvailabilityStatus {
    Available,
    Unavailable,
}

impl BackendAvailabilityStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::Unavailable => "unavailable",
        }
    }
}

/// One backend row in the `localcas backends` listing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackendListEntry {
    pub id: String,
    pub display_name: String,
    pub availability: BackendAvailabilityStatus,
    pub version: Option<String>,
    pub detail: Option<String>,
    pub error: Option<String>,
    pub capabilities: BackendCapabilities,
}

/// Build backend listing rows using an injected probe function.
///
/// The production caller passes [`probe_manifest`]; unit tests can pass a
/// deterministic probe without spawning any process. Listing never spawns a
/// worker, and unavailable backends still produce rows.
pub fn list_backend_entries<F>(
    registry: &BackendRegistry,
    filter: Option<&str>,
    requested_override: Option<&str>,
    probe: F,
) -> Result<Vec<BackendListEntry>, CliFailure>
where
    F: Fn(&BackendManifest, Option<&str>) -> Result<ManifestProbe, String>,
{
    let selected: Vec<(BackendId, &BackendManifest)> = match filter {
        Some(requested) => vec![resolve_manifest(registry, requested)?],
        None => registry
            .manifests()
            .into_iter()
            .filter_map(|manifest| manifest.backend_id().map(|id| (id, manifest)))
            .collect(),
    };

    let mut entries = Vec::with_capacity(selected.len());
    for (id, manifest) in selected {
        let override_exe = effective_override_exe(manifest, requested_override);
        let capabilities = registry
            .capabilities(id)
            .unwrap_or_else(|| BackendCapabilities::for_backend(id));
        let entry = match probe(manifest, override_exe.as_deref()) {
            Ok(probe) => BackendListEntry {
                id: id.as_str().to_string(),
                display_name: manifest.backend.display_name.clone(),
                availability: BackendAvailabilityStatus::Available,
                version: probe.version,
                detail: probe.detail,
                error: None,
                capabilities,
            },
            Err(error) => BackendListEntry {
                id: id.as_str().to_string(),
                display_name: manifest.backend.display_name.clone(),
                availability: BackendAvailabilityStatus::Unavailable,
                version: None,
                detail: None,
                error: Some(error),
                capabilities,
            },
        };
        entries.push(entry);
    }
    Ok(entries)
}

/// Production backend listing using the existing bounded discovery probes.
pub fn probe_backend_entries(
    registry: &BackendRegistry,
    filter: Option<&str>,
    requested_override: Option<&str>,
) -> Result<Vec<BackendListEntry>, CliFailure> {
    list_backend_entries(registry, filter, requested_override, probe_manifest)
}

/// Human-readable backend listing entry including capability names and
/// explicit capability limits.
pub fn format_backend_entry(entry: &BackendListEntry) -> String {
    let mut out = format!(
        "{} ({}): {}\n",
        entry.display_name,
        entry.id,
        entry.availability.as_str()
    );
    if let Some(version) = &entry.version {
        out.push_str(&format!("  version: {version}\n"));
    }
    if let Some(detail) = &entry.detail {
        out.push_str(&format!("  detail: {detail}\n"));
    }
    if let Some(error) = &entry.error {
        out.push_str(&format!("  error: {error}\n"));
    }

    let supported = BackendFeature::ALL
        .iter()
        .filter(|feature| entry.capabilities.supports(**feature))
        .map(|feature| feature.label())
        .collect::<Vec<_>>();
    let limits = BackendFeature::ALL
        .iter()
        .filter(|feature| !entry.capabilities.supports(**feature))
        .map(|feature| feature.label())
        .collect::<Vec<_>>();
    let supported = if supported.is_empty() {
        "none".to_string()
    } else {
        supported.join(", ")
    };
    let limits = if limits.is_empty() {
        "none".to_string()
    } else {
        limits.join(", ")
    };
    let cancellation = match entry.capabilities.cancellation_strategy {
        CancellationStrategy::KillAndReplay => "kill_and_replay",
        CancellationStrategy::None => "none",
    };
    out.push_str(&format!("  capabilities: {supported}\n"));
    out.push_str(&format!("  limits: {limits}\n"));
    out.push_str(&format!("  cancellation: {cancellation}\n"));
    out
}

/// Unique temporary plot directory cleaned up on drop.
#[derive(Debug)]
pub struct TempPlotDir {
    path: PathBuf,
}

impl TempPlotDir {
    pub fn create() -> Result<Self, CliFailure> {
        let n = NEXT_PLOT_DIR.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let path =
            std::env::temp_dir().join(format!("localcas-cli-{}-{nanos}-{n}", std::process::id()));
        std::fs::create_dir_all(&path).map_err(|err| {
            CliFailure::operation(CliError::backend(format!(
                "failed to create temporary plot directory `{}`: {err}",
                path.display()
            )))
        })?;
        Ok(Self { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempPlotDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}
