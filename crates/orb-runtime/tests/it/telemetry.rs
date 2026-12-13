//! mxc-sdk sends Microsoft nothing from Noura's builds (ADR 0011).

/// `.cargo/config.toml` sets `MXC_TELEMETRY_COMPONENT_PATH` empty, so no
/// build links Microsoft's telemetry component. On Windows the release
/// job also runs this test in a release build while it captures the
/// runner's outbound traffic.
#[test]
fn builds_route_no_telemetry() {
    assert!(!orb_runtime::mxc_telemetry_routed());
    let app_data = crate::support::app_data();
    if let Some(sandbox) = crate::support::sandbox(crate::support::policy(&app_data)) {
        let finished = crate::support::run(
            &sandbox,
            crate::support::shell("echo sandboxed", "echo sandboxed"),
        );
        assert!(finished.exit.success(), "{finished:?}");
    }
}
