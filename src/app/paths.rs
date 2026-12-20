use std::ffi::OsString;
use std::path::PathBuf;

const APP_DIR: &str = "localcas";

fn resolve_app_dir(xdg: Option<OsString>, home: Option<OsString>, fallback_rel: &str) -> PathBuf {
    let base = xdg
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            home.filter(|value| !value.is_empty())
                .map(|home| PathBuf::from(home).join(fallback_rel))
        })
        .unwrap_or_else(|| PathBuf::from(fallback_rel));
    base.join(APP_DIR)
}

pub fn config_dir() -> PathBuf {
    resolve_app_dir(
        std::env::var_os("XDG_CONFIG_HOME"),
        std::env::var_os("HOME"),
        ".config",
    )
}

pub fn data_dir() -> PathBuf {
    resolve_app_dir(
        std::env::var_os("XDG_DATA_HOME"),
        std::env::var_os("HOME"),
        ".local/share",
    )
}

pub fn cache_dir() -> PathBuf {
    resolve_app_dir(
        std::env::var_os("XDG_CACHE_HOME"),
        std::env::var_os("HOME"),
        ".cache",
    )
}

#[cfg(test)]
#[path = "paths_tests.rs"]
mod tests;
