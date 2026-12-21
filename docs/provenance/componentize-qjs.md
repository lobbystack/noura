# componentize-qjs (optional plugin compiler toolchain)

Noura downloads prebuilt `componentize-qjs` v0.6.2 binaries on demand through the signed toolchain manifest (`toolchains/source.json`) so users can compile JavaScript plugins into WebAssembly components without installing Rust, Node, or a C linker.

## Source

- Repository: https://github.com/andreiltd/componentize-qjs
- Release tag: `v0.6.2`
- License: Apache-2.0 (`Cargo.toml` declares `license = "Apache-2.0"`; `LICENSE` at the repository root holds the standard Apache License 2.0 text without a filled-in copyright line).
- Notice: the repository has no `NOTICE` file.
- Usage: external prebuilt binary fetched on demand by `crates/orb-runtime` when listed in the signed toolchain manifest. No source code from `componentize-qjs` is copied into this repository or linked into Noura binaries.

## Verification

Every platform archive URL and SHA-256 digest in `toolchains/source.json` was verified against the `v0.6.2` GitHub release assets on 2026-12-21.
