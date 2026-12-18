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
mod tests {
    use super::*;

    #[test]
    fn xdg_resolution_uses_env_then_home_fallback() {
        let home = Some(OsString::from("/home/example"));

        assert_eq!(
            resolve_app_dir(
                Some(OsString::from("/tmp/custom-config")),
                home.clone(),
                ".config"
            ),
            PathBuf::from("/tmp/custom-config/localcas")
        );
        assert_eq!(
            resolve_app_dir(None, home.clone(), ".config"),
            PathBuf::from("/home/example/.config/localcas")
        );
        assert_eq!(
            resolve_app_dir(Some(OsString::new()), home, ".cache"),
            PathBuf::from("/home/example/.cache/localcas")
        );
        assert_eq!(
            resolve_app_dir(None, None, ".local/share"),
            PathBuf::from(".local/share/localcas")
        );
    }

    #[test]
    fn public_dirs_end_with_localcas() {
        assert_eq!(
            config_dir().file_name().and_then(|s| s.to_str()),
            Some("localcas")
        );
        assert_eq!(
            data_dir().file_name().and_then(|s| s.to_str()),
            Some("localcas")
        );
        assert_eq!(
            cache_dir().file_name().and_then(|s| s.to_str()),
            Some("localcas")
        );
    }
}
