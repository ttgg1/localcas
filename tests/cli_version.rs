use std::process::Command;

fn run_version(flag: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_localcas"))
        .arg(flag)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("XDG_SESSION_TYPE")
        .output()
        .expect("failed to run localcas")
}

#[test]
fn version_flags_print_version_and_exit_zero_without_display() {
    let expected = format!("localcas {}\n", env!("CARGO_PKG_VERSION"));

    for flag in ["--version", "-V"] {
        let output = run_version(flag);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);

        assert_eq!(
            output.status.code(),
            Some(0),
            "localcas {flag} should exit 0; stderr: {stderr:?}"
        );
        assert_eq!(stdout, expected, "stdout mismatch for localcas {flag}");
        assert!(
            output.stderr.is_empty(),
            "localcas {flag} wrote to stderr: {stderr:?}"
        );
    }
}
