//! Fails a Windows build of the runtime when `mxc-sdk` could route its
//! telemetry. `mxc-sdk`'s build script links Microsoft's signed telemetry
//! component into a Windows release build unless `MXC_TELEMETRY_COMPONENT_PATH`
//! is set and empty, which `.cargo/config.toml` does for every build in this
//! repository (ADR 0011).

fn main() {
    println!("cargo::rerun-if-env-changed=MXC_TELEMETRY_COMPONENT_PATH");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    match std::env::var_os("MXC_TELEMETRY_COMPONENT_PATH") {
        Some(path) if path.is_empty() => {}
        Some(_) => panic!(
            "MXC_TELEMETRY_COMPONENT_PATH names a telemetry component; Noura builds mxc-sdk \
             with it set and empty"
        ),
        None => panic!(
            "MXC_TELEMETRY_COMPONENT_PATH isn't set; build from the repository so \
             .cargo/config.toml sets it empty"
        ),
    }
}
