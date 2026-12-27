use crate::sage::{BridgeEvent, BridgeHandle, BridgeStatus};

#[test]
fn disconnected_refresh_constants_is_noop() {
    let handle = BridgeHandle::disconnected();
    handle.refresh_constants();
    handle.refresh_constants();
    assert!(handle.events().try_recv().is_err());
}

#[test]
fn explicit_refresh_after_handshake_failure_reconnects_and_loads_catalog() {
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "localcas-supervisor-refresh-{}-{nanos}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let marker = dir.join("first-failure-marker");
    let script = dir.join("fake-worker.sh");
    let body = format!(
        r#"#!/bin/sh
if [ "$1" = "-c" ]; then
  exit 0
fi
while IFS= read -r line; do
  case "$line" in
    *'"type":"ping"'*)
      if [ ! -f '{marker}' ]; then
        : > '{marker}'
        printf '%s\n' 'not-json'
        exit 1
      fi
      printf '%s\n' '{{"type":"pong","id":18446744073709551615,"sage_version":"10.10"}}'
      ;;
    *'"type":"constants"'*)
      printf '%s\n' '{{"type":"constants","id":18446744073709551615,"ok":true,"available":false,"codata":null,"entries":[],"error":{{"kind":"ImportError","message":"SciPy is not available in the configured Sage Python; physical constants are unavailable."}}}}'
      ;;
  esac
done
"#,
        marker = marker.display()
    );
    std::fs::write(&script, body).expect("write fake worker");
    let mut permissions = std::fs::metadata(&script).unwrap().permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&script, permissions).unwrap();

    let handle = BridgeHandle::spawn(
        Some(script.to_string_lossy().into_owned()),
        dir.clone(),
        std::sync::Arc::new(|| {}),
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        assert!(
            !remaining.is_zero(),
            "timed out waiting for handshake failure status"
        );
        match handle.events().recv_timeout(remaining) {
            Ok(BridgeEvent::Status(BridgeStatus::Error(_))) => break,
            Ok(_) => {}
            Err(err) => panic!("bridge event error while waiting for handshake failure: {err}"),
        }
    }

    // A refresh while the supervisor is idle after a handshake failure must
    // start a new handshake generation, then auto-load the catalog on Ready.
    handle.refresh_constants();
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut ready = false;
    let mut catalog = None;
    while !ready || catalog.is_none() {
        let remaining = deadline.saturating_duration_since(Instant::now());
        assert!(
            !remaining.is_zero(),
            "timed out waiting for refreshed bridge; ready={ready}, catalog={catalog:?}"
        );
        match handle.events().recv_timeout(remaining) {
            Ok(BridgeEvent::Status(BridgeStatus::Ready { .. })) => ready = true,
            Ok(BridgeEvent::ConstantsLoaded { outcome }) => catalog = Some(outcome),
            Ok(_) => {}
            Err(err) => panic!("bridge event error while waiting for refresh recovery: {err}"),
        }
    }
    let catalog = catalog
        .expect("catalog outcome")
        .expect("unavailable is Ok");
    assert!(!catalog.available);
    assert_eq!(catalog.sage_entries().count(), 12);
    assert_eq!(catalog.scipy_entries().count(), 0);

    handle.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}
