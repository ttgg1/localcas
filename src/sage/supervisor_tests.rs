use super::*;

#[test]
fn disconnected_refresh_constants_is_noop() {
    let handle = BridgeHandle::disconnected();
    handle.refresh_constants();
    handle.refresh_constants();
    assert!(handle.events().try_recv().is_err());
}
