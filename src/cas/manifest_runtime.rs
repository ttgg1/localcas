//! Generic manifest-driven backend runtime: discovery, script/command launch
//! compilation, and `BackendHandle` construction.
//!
//! Loading and compiling never execute anything. Processes are started only
//! by the existing worker supervisor, using argv-only `std::process::Command`
//! calls (no shell interpolation). Built-in manifests resolve their embedded
//! worker scripts through [`builtin_worker_script`]; user manifests resolve
//! script paths strictly relative to their manifest directory and confined to
//! that directory.
//!
//! Schema v2 has no manifest result-normalization rules; embedded, external,
//! and command workers speak the existing JSON-lines protocol directly and
//! own any text/LaTeX normalization or wrapper stripping in their scripts.

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use crate::cas::manifest::{
    builtin_manifests, builtin_worker_script, BackendManifest, DiscoveryMode, DiscoveryTarget,
    Template, VersionSource, WorkerEntryPoint,
};
use crate::cas::worker::{self, Interpreter, RuntimeWorkerSpec, WorkerBackend};
use crate::cas::{BackendHandle, BackendId};

/// Result of manifest discovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestDiscovery {
    Python(Interpreter),
    Direct,
}

enum ResolvedEntry {
    EmbeddedPython(Arc<String>),
    ExternalScript { path: PathBuf, relative: String },
    Command(Vec<String>),
}

static BUILTIN_MANIFESTS: OnceLock<Vec<BackendManifest>> = OnceLock::new();

/// Cached canonical built-in manifest for a built-in backend id.
pub(crate) fn builtin_manifest(id: BackendId) -> Option<&'static BackendManifest> {
    let manifests = BUILTIN_MANIFESTS.get_or_init(|| {
        builtin_manifests().expect("canonical built-in manifests must remain valid")
    });
    manifests
        .iter()
        .find(|manifest| manifest.backend_id() == Some(id))
}

/// Extract the first version token from manifest target probe output.
///
/// When `marker` is present, the first line containing the marker is used;
/// otherwise the first line of the output is used. The first whitespace token
/// starting with an ASCII digit and containing only `0-9 . - _ +` wins, with
/// trailing punctuation trimmed.
pub fn parse_target_version(output: &str, marker: Option<&str>) -> Option<String> {
    for line in output.lines() {
        if let Some(marker) = marker {
            if !line.contains(marker) {
                continue;
            }
        }
        for raw in line.split_whitespace() {
            let trimmed = raw.trim_end_matches(|ch: char| {
                !ch.is_ascii_alphanumeric() && !matches!(ch, '.' | '-' | '_' | '+')
            });
            let token = trimmed.trim_end_matches('.');
            if !token.starts_with(|ch: char| ch.is_ascii_digit()) {
                continue;
            }
            if !token
                .chars()
                .all(|ch| ch.is_ascii_digit() || matches!(ch, '.' | '-' | '_' | '+'))
            {
                continue;
            }
            if !token.is_empty() {
                return Some(token.to_string());
            }
        }
    }
    None
}

/// Validate a manifest's target executable (override/env/candidates) and return
/// `(program path, "<display_name> <version>")`.
pub fn discover_manifest_target(
    target: &DiscoveryTarget,
    display_name: &str,
    override_exe: Option<&str>,
) -> Result<(String, String), String> {
    let env_program = target
        .program_env
        .as_ref()
        .and_then(|key| std::env::var(key).ok());
    let explicit = override_exe
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or_else(|| {
            env_program
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
        });
    if let Some(path) = explicit {
        let version = probe_target_version(path, target, display_name).map_err(|err| {
            target
                .override_error
                .as_ref()
                .and_then(|template| template.render(&[("path", path), ("err", &err)]))
                .unwrap_or_else(|| {
                    format!(
                        "failed to find a {display_name} interpreter at `{path}`: {err}; install {display_name} or set a valid override path in Settings ({display_name} executable)"
                    )
                })
        })?;
        return Ok((path.to_string(), version));
    }

    let mut failures = Vec::new();
    for candidate in &target.program_candidates {
        match probe_target_version(candidate, target, display_name) {
            Ok(version) => return Ok((candidate.clone(), version)),
            Err(err) => failures.push(format!("{candidate}: {err}")),
        }
    }
    let rendered = target
        .missing_error
        .render(&[("failures", &failures.join("; "))])
        .ok_or_else(|| {
            format!("{display_name} discovery target missing_error template could not be rendered")
        })?;
    Err(rendered)
}

fn probe_target_version(
    path: &str,
    target: &DiscoveryTarget,
    display_name: &str,
) -> Result<String, String> {
    let output = Command::new(path)
        .args(&target.version_args)
        .stdin(Stdio::null())
        .output()
        .map_err(|err| err.to_string())?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let mut combined = stdout.to_string();
    if !stderr.is_empty() {
        if !combined.is_empty() {
            combined.push('\n');
        }
        combined.push_str(&stderr);
    }
    let selected = match target.version_source {
        VersionSource::Stdout => stdout.into_owned(),
        VersionSource::Stderr => stderr.into_owned(),
        VersionSource::Both => combined.clone(),
    };
    let label = target
        .command_label
        .as_deref()
        .filter(|label| !label.is_empty())
        .or_else(|| {
            Path::new(path)
                .file_name()
                .and_then(|name| name.to_str())
                .filter(|name| !name.is_empty())
        })
        .unwrap_or(path);
    let args = target.version_args.join(" ");
    if !output.status.success() {
        let detail = combined.trim();
        return Err(if detail.is_empty() {
            format!("{label} {args} exited with {}", output.status)
        } else {
            format!("{label} {args} exited with {}: {detail}", output.status)
        });
    }
    let token =
        parse_target_version(&selected, target.version_marker.as_deref()).ok_or_else(|| {
            let detail = combined.trim();
            if detail.is_empty() {
                format!("{label} {args} produced no version output")
            } else {
                format!("unexpected {label} {args} output: {detail}")
            }
        })?;
    Ok(format!("{display_name} {token}"))
}

/// Run generic discovery for a manifest.
///
/// The returned error is the raw discovery failure (missing interpreter
/// template, target failure, or invalid backend name). The worker supervisor
/// applies the manifest's `discovery_error` template on top of it.
pub fn discover_manifest(
    manifest: &BackendManifest,
    override_exe: Option<&str>,
) -> Result<ManifestDiscovery, String> {
    match manifest.discovery.mode {
        DiscoveryMode::Direct => Ok(ManifestDiscovery::Direct),
        DiscoveryMode::PythonProbe => {
            discover_python_probe(manifest, override_exe).map(ManifestDiscovery::Python)
        }
    }
}

fn discover_python_probe(
    manifest: &BackendManifest,
    override_exe: Option<&str>,
) -> Result<Interpreter, String> {
    let display = manifest.backend.display_name.as_str();
    let probe = manifest
        .discovery
        .probe
        .as_deref()
        .ok_or_else(|| format!("{display} manifest is missing discovery.probe"))?;
    let mut target_env: Vec<(String, String)> = Vec::new();
    let target_present = manifest.discovery.target.is_some();
    if let Some(target) = &manifest.discovery.target {
        let (path, version) = discover_manifest_target(target, display, override_exe)?;
        if let Some(key) = &target.program_env {
            target_env.push((key.clone(), path));
        }
        if let Some(key) = &target.version_env {
            target_env.push((key.clone(), version));
        }
    }
    let mut candidates = Vec::new();
    if !target_present {
        if let Some(exe) = override_exe {
            candidates.push(Interpreter {
                program: exe.to_string(),
                prefix_args: Vec::new(),
                env: Vec::new(),
            });
        }
    }
    for candidate in &manifest.discovery.candidates {
        candidates.push(Interpreter {
            program: candidate.program.clone(),
            prefix_args: candidate.args.clone(),
            env: Vec::new(),
        });
    }

    let mut failures = Vec::new();
    for candidate in &candidates {
        match worker::probe_python(candidate, probe) {
            Ok(()) => {
                let mut found = candidate.clone();
                if target_present {
                    found.env = target_env;
                }
                return Ok(found);
            }
            Err(err) => failures.push(format!(
                "{} {}: {}",
                candidate.program,
                candidate.prefix_args.join(" "),
                err
            )),
        }
    }
    let rendered = manifest
        .discovery
        .missing_interpreter_error
        .as_ref()
        .ok_or_else(|| {
            format!("{display} manifest is missing discovery.missing_interpreter_error")
        })?
        .render(&[("failures", &failures.join("; "))])
        .ok_or_else(|| {
            format!("{display} discovery missing_interpreter_error template could not be rendered")
        })?;
    Err(rendered)
}

/// Run generic discovery for a manifest that requires a Python interpreter
/// (`python_probe` mode), rejecting `direct` manifests.
pub fn discover_manifest_interpreter(
    manifest: &BackendManifest,
    override_exe: Option<&str>,
) -> Result<Interpreter, String> {
    let display = manifest.backend.display_name.as_str();
    match discover_manifest(manifest, override_exe)? {
        ManifestDiscovery::Python(interpreter) => Ok(interpreter),
        ManifestDiscovery::Direct => Err(format!(
            "{display} uses direct discovery and has no Python interpreter to discover"
        )),
    }
}

fn discovery_error_formatter(
    manifest: &BackendManifest,
) -> impl Fn(&str) -> String + Send + Sync + 'static {
    let display = manifest.backend.display_name.clone();
    let template = manifest.discovery.discovery_error.clone();
    move |err: &str| {
        let prefix = format!("failed to find a {display} interpreter");
        if err.starts_with(&prefix) {
            return err.to_string();
        }
        match &template {
            Some(template) => template
                .render(&[("err", err)])
                .unwrap_or_else(|| format!("{prefix}: {err}")),
            None => err.to_string(),
        }
    }
}

fn validate_env_runtime(
    env: &std::collections::BTreeMap<String, String>,
    display: &str,
) -> Result<Vec<(String, String)>, String> {
    let mut values = Vec::with_capacity(env.len());
    for (key, value) in env {
        let mut chars = key.chars();
        let Some(first) = chars.next() else {
            return Err(format!(
                "{display} worker environment variable name is empty"
            ));
        };
        if !(first.is_ascii_alphabetic() || first == '_')
            || !chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            return Err(format!(
                "{display} worker environment variable name `{key}` is invalid"
            ));
        }
        if value.chars().any(|ch| ch == '\0' || ch.is_control()) {
            return Err(format!(
                "{display} worker environment variable `{key}` contains control characters"
            ));
        }
        values.push((key.clone(), value.clone()));
    }
    Ok(values)
}

fn validate_worker_args_runtime(args: &[String], display: &str) -> Result<(), String> {
    for (index, arg) in args.iter().enumerate() {
        if arg.chars().any(|ch| ch == '\0' || ch.is_control()) {
            return Err(format!(
                "{display} worker.args[{index}] contains control characters"
            ));
        }
    }
    Ok(())
}

fn validate_relative_script_path(path: &str, display: &str, kind: &str) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err(format!("{display} {kind} path must not be empty"));
    }
    if path.chars().any(|ch| ch == '\0' || ch.is_control()) {
        return Err(format!("{display} {kind} path contains control characters"));
    }
    let candidate = Path::new(path);
    if candidate.is_absolute() {
        return Err(format!(
            "{display} {kind} path `{path}` must be relative to the manifest directory"
        ));
    }
    if candidate.components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_) | Component::CurDir
        )
    }) {
        return Err(format!(
            "{display} {kind} path `{path}` must not contain current, parent, or root path components"
        ));
    }
    Ok(())
}

fn resolve_confined_file(
    manifest_dir: Option<&Path>,
    relative: &str,
    display: &str,
    kind: &str,
) -> Result<PathBuf, String> {
    validate_relative_script_path(relative, display, kind)?;
    let Some(manifest_dir) = manifest_dir else {
        return Err(format!(
            "{display} {kind} `{relative}` requires a manifest directory"
        ));
    };
    let base = fs::canonicalize(manifest_dir).map_err(|err| {
        format!(
            "{display} manifest directory `{}` cannot be resolved: {err}",
            manifest_dir.display()
        )
    })?;
    let candidate = base.join(relative);
    let resolved = fs::canonicalize(&candidate).map_err(|err| {
        format!(
            "{display} {kind} `{relative}` cannot be resolved from the manifest directory: {err}"
        )
    })?;
    if !resolved.starts_with(&base) {
        return Err(format!(
            "{display} {kind} `{relative}` escapes the manifest directory"
        ));
    }
    let metadata = fs::metadata(&resolved)
        .map_err(|err| format!("{display} {kind} `{relative}` cannot be inspected: {err}"))?;
    if !metadata.is_file() {
        return Err(format!(
            "{display} {kind} `{relative}` is not a regular file"
        ));
    }
    Ok(resolved)
}

fn is_canonical_builtin_manifest(manifest: &BackendManifest) -> bool {
    manifest
        .backend_id()
        .and_then(builtin_manifest)
        .is_some_and(|canonical| canonical == manifest)
}

fn resolve_embedded_script(
    manifest: &BackendManifest,
    manifest_dir: Option<&Path>,
    relative: &str,
    display: &str,
) -> Result<String, String> {
    if is_canonical_builtin_manifest(manifest) {
        if let Some(script) = builtin_worker_script(relative) {
            return Ok(script.to_string());
        }
    }
    let resolved = resolve_confined_file(manifest_dir, relative, display, "embedded script")?;
    fs::read_to_string(&resolved)
        .map_err(|err| format!("{display} failed to read embedded script `{relative}`: {err}"))
}

fn check_external_script(path: &Path, relative: &str, display: &str) -> Result<(), String> {
    let metadata = fs::metadata(path).map_err(|err| {
        format!("{display} external script `{relative}` cannot be inspected: {err}")
    })?;
    if !metadata.is_file() {
        return Err(format!(
            "{display} external script `{relative}` is not a regular file"
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o111 == 0 {
            return Err(format!(
                "{display} external script `{relative}` is not executable"
            ));
        }
    }
    Ok(())
}

fn validate_command_runtime(argv: &[String], display: &str) -> Result<(), String> {
    let Some(program) = argv.first() else {
        return Err(format!("{display} worker.command must not be empty"));
    };
    if program.trim().is_empty() || program.chars().any(|ch| ch == '\0' || ch.is_control()) {
        return Err(format!(
            "{display} worker command program must be a non-empty string without control characters"
        ));
    }
    if program == "." || program == ".." {
        return Err(format!(
            "{display} worker command program must not be `.` or `..`"
        ));
    }
    for (index, arg) in argv.iter().enumerate().skip(1) {
        if arg.trim().is_empty() || arg.chars().any(|ch| ch == '\0' || ch.is_control()) {
            return Err(format!(
                "{display} worker.command[{index}] must be a non-empty string without control characters"
            ));
        }
    }
    Ok(())
}

fn resolve_entry(
    manifest: &BackendManifest,
    manifest_dir: Option<&Path>,
    display: &str,
) -> Result<ResolvedEntry, String> {
    match &manifest.worker.entry_point {
        WorkerEntryPoint::EmbeddedScript(path) => {
            let script = resolve_embedded_script(manifest, manifest_dir, path, display)?;
            Ok(ResolvedEntry::EmbeddedPython(Arc::new(script)))
        }
        WorkerEntryPoint::EmbeddedScripts(paths) => {
            if paths.is_empty() {
                return Err(format!(
                    "{display} worker.embedded_scripts must contain at least one script"
                ));
            }
            let mut combined = String::new();
            for path in paths {
                combined.push_str(&resolve_embedded_script(
                    manifest,
                    manifest_dir,
                    path,
                    display,
                )?);
            }
            Ok(ResolvedEntry::EmbeddedPython(Arc::new(combined)))
        }
        WorkerEntryPoint::ExternalScript(relative) => {
            let path = resolve_confined_file(manifest_dir, relative, display, "external script")?;
            check_external_script(&path, relative, display)?;
            Ok(ResolvedEntry::ExternalScript {
                path,
                relative: relative.clone(),
            })
        }
        WorkerEntryPoint::Command(argv) => {
            validate_command_runtime(argv, display)?;
            Ok(ResolvedEntry::Command(argv.clone()))
        }
    }
}

fn format_spawn_error(
    template: Option<&Template>,
    display: &str,
    program: &str,
    err: &str,
) -> String {
    if let Some(template) = template {
        if let Some(rendered) = template.render(&[("program", program), ("err", err)]) {
            return rendered;
        }
    }
    format!(
        "failed to start {display} proxy worker: failed to spawn worker with {program}: {err}; install Python 3 or check the {display} executable override in Settings ({display} executable)"
    )
}

fn apply_launch_env(
    command: &mut Command,
    manifest_env: &[(String, String)],
    interp: &Interpreter,
) {
    for (key, value) in manifest_env {
        command.env(key, value);
    }
    for (key, value) in &interp.env {
        command.env(key, value);
    }
}

/// Compile an owned runtime worker spec for a manifest without executing it.
///
/// For user manifests `manifest_dir` is the directory containing the manifest
/// file; script paths must resolve inside it. Built-in manifests pass `None`
/// and resolve embedded scripts through the compile-time built-in script map.
pub fn manifest_runtime_spec(
    manifest: &BackendManifest,
    manifest_dir: Option<&Path>,
) -> Result<Arc<RuntimeWorkerSpec>, String> {
    let id = manifest
        .backend_id()
        .ok_or_else(|| format!("invalid backend id `{}`", manifest.backend.id))?;
    let display = manifest.backend.display_name.clone();
    let descriptor = manifest.descriptor().ok_or_else(|| {
        format!("{display} manifest does not describe a valid backend descriptor")
    })?;
    let capabilities = manifest.capabilities.to_backend_capabilities(id);
    if manifest.worker.startup_timeout_secs == 0 {
        return Err(format!(
            "{display} worker.startup_timeout_secs must be at least 1"
        ));
    }
    validate_worker_args_runtime(&manifest.worker.args, &display)?;
    let manifest_env = validate_env_runtime(&manifest.worker.env, &display)?;
    let args = manifest.worker.args.clone();
    let spawn_error_template = manifest.worker.spawn_error.clone();
    let entry = resolve_entry(manifest, manifest_dir, &display)?;

    let discovery_manifest = manifest.clone();
    let discover = Box::new(move |override_exe: Option<&str>| {
        match discover_manifest(&discovery_manifest, override_exe)? {
            ManifestDiscovery::Python(interpreter) => Ok(interpreter),
            ManifestDiscovery::Direct => Ok(Interpreter {
                program: String::new(),
                prefix_args: Vec::new(),
                env: Vec::new(),
            }),
        }
    });
    let discovery_error = Box::new(discovery_error_formatter(manifest));

    let spawn_display = display.clone();
    let spawn = Box::new(move |interp: &Interpreter| -> Result<Child, String> {
        match &entry {
            ResolvedEntry::EmbeddedPython(script) => {
                if interp.program.trim().is_empty() {
                    return Err(format!(
                        "failed to start {spawn_display} worker: embedded scripts require discovery.mode = \"python_probe\" (no Python interpreter was selected)"
                    ));
                }
                worker::spawn_python_worker_owned_detailed(interp, script, &manifest_env, &args)
                    .map_err(|failure| {
                        format_spawn_error(
                            spawn_error_template.as_ref(),
                            &spawn_display,
                            &failure.program,
                            &failure.message,
                        )
                    })
            }
            ResolvedEntry::ExternalScript { path, relative } => {
                check_external_script(path, relative, &spawn_display)?;
                let mut command = Command::new(path);
                command.args(&args);
                apply_launch_env(&mut command, &manifest_env, interp);
                command
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped());
                command.spawn().map_err(|err| {
                    if spawn_error_template.is_some() {
                        format_spawn_error(
                            spawn_error_template.as_ref(),
                            &spawn_display,
                            &path.display().to_string(),
                            &err.to_string(),
                        )
                    } else {
                        format!("failed to start {spawn_display} worker script `{relative}`: {err}")
                    }
                })
            }
            ResolvedEntry::Command(argv) => {
                validate_command_runtime(argv, &spawn_display)?;
                let program = &argv[0];
                let mut command = Command::new(program);
                command.args(&argv[1..]).args(&args);
                apply_launch_env(&mut command, &manifest_env, interp);
                command
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped());
                command.spawn().map_err(|err| {
                    if spawn_error_template.is_some() {
                        format_spawn_error(
                            spawn_error_template.as_ref(),
                            &spawn_display,
                            program,
                            &err.to_string(),
                        )
                    } else {
                        format!("failed to start {spawn_display} worker command `{program}`: {err}")
                    }
                })
            }
        }
    });
    Ok(Arc::new(RuntimeWorkerSpec::new(
        id,
        descriptor,
        capabilities,
        manifest.backend.raw_code_label.clone(),
        manifest.backend.thread_prefix.clone(),
        Duration::from_secs(manifest.worker.startup_timeout_secs),
        discover,
        discovery_error,
        spawn,
    )))
}

/// Spawn the generic worker backend described by a validated manifest.
#[allow(clippy::too_many_arguments)]
pub fn spawn_worker_from_manifest(
    manifest: &BackendManifest,
    manifest_dir: Option<&Path>,
    override_exe: Option<String>,
    plot_dir: PathBuf,
    notify: Arc<dyn Fn() + Send + Sync>,
) -> Result<BackendHandle, String> {
    let spec = manifest_runtime_spec(manifest, manifest_dir)?;
    Ok(BackendHandle::new(Box::new(WorkerBackend::spawn_runtime(
        spec,
        override_exe,
        plot_dir,
        notify,
    ))))
}

pub(crate) fn builtin_runtime_spec(id: BackendId) -> Result<Arc<RuntimeWorkerSpec>, String> {
    let manifest = builtin_manifest(id)
        .ok_or_else(|| format!("built-in backend `{}` has no manifest", id.as_str()))?;
    manifest_runtime_spec(manifest, None)
}

pub(crate) fn spawn_builtin_manifest(
    id: BackendId,
    override_exe: Option<String>,
    plot_dir: PathBuf,
    notify: Arc<dyn Fn() + Send + Sync>,
) -> BackendHandle {
    let Some(manifest) = builtin_manifest(id) else {
        return BackendHandle::spawn_error(
            id,
            format!("built-in backend `{}` has no manifest", id.as_str()),
        );
    };
    match spawn_worker_from_manifest(manifest, None, override_exe, plot_dir, notify) {
        Ok(handle) => handle,
        Err(message) => BackendHandle::spawn_error(id, message),
    }
}

pub(crate) fn discover_builtin_interpreter(
    id: BackendId,
    override_exe: Option<&str>,
) -> Result<Interpreter, String> {
    let manifest = builtin_manifest(id)
        .ok_or_else(|| format!("built-in backend `{}` has no manifest", id.as_str()))?;
    discover_manifest_interpreter(manifest, override_exe)
}

pub(crate) fn builtin_embedded_script(id: BackendId) -> Result<String, String> {
    let manifest = builtin_manifest(id)
        .ok_or_else(|| format!("built-in backend `{}` has no manifest", id.as_str()))?;
    let display = manifest.backend.display_name.clone();
    match &manifest.worker.entry_point {
        WorkerEntryPoint::EmbeddedScript(path) => {
            resolve_embedded_script(manifest, None, path, &display)
        }
        WorkerEntryPoint::EmbeddedScripts(paths) => {
            let mut combined = String::new();
            for path in paths {
                combined.push_str(&resolve_embedded_script(manifest, None, path, &display)?);
            }
            Ok(combined)
        }
        other => Err(format!(
            "built-in backend `{}` does not use an embedded script (found {other:?})",
            id.as_str()
        )),
    }
}

#[cfg(test)]
#[path = "manifest_runtime_tests.rs"]
mod tests;
