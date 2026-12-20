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
