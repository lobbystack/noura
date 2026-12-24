# A plugin of Noura 0.7.1

`pins.wasm` is `src/lib.rs` built against `noura:plugin@0.1.0` with the `plugin-sdk` of the tag `v0.7.1`. `crates/app-core/tests/it/plugin_interface.rs` installs it, so a change that breaks plugins people already have fails in CI.

Don't rebuild it with a newer SDK, which would hide such a change. To make the same file again, check out `v0.7.1`, put `src/lib.rs` in a `cdylib` crate that depends on that checkout's `crates/plugin-sdk`, and build it for `wasm32-wasip2` in release mode with `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"` and `strip = true`.
