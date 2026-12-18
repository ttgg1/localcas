use std::process::Command;

#[test]
fn install_script_test_suite_passes() {
    let status = Command::new("sh")
        .arg("scripts/test-install.sh")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .status()
        .expect("failed to run sh scripts/test-install.sh");

    assert!(
        status.success(),
        "scripts/test-install.sh failed with {status}"
    );
}
