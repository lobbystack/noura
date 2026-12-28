# A plugin of Noura 0.8.0 with a picker

`urgency.wasm` is `src/lib.rs` built against `noura:plugin@0.1.1` with the `plugin-sdk` of the tag `v0.8.0`. `crates/app-core/tests/it/plugin_interface.rs` installs it to check that a picker drawn before `set-picker-mark` existed keeps its flags.

Don't rebuild it with a newer SDK, which would hide a change to that. To make the same file again, follow the steps in `../interface-0.1.1/README.md` with this folder's `src/lib.rs`.
