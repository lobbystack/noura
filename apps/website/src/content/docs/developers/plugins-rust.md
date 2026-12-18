---
title: Build a Rust Plugin
navLabel: Rust Plugins
description: Compile a cdylib crate to wasm32-wasip2 with plugin-sdk and package it for Noura.
tab: developers
group: Plugins
order: 2
contentType: How-to
---

A Rust plugin is a `cdylib` crate compiled to `wasm32-wasip2` against `plugin-sdk`. It runs inside the exact same Wasmtime sandbox, resource limits, and per-device capability approval boundary as a TypeScript plugin.

## Set up your toolchain

The repository pins Rust `1.99.1` in `rust-toolchain.toml`. Add the WebAssembly component target before building your first plugin.

```sh
rustup target add wasm32-wasip2
```

> [!NOTE] `plugin-sdk` isn’t published to crates.io yet, so your plugin references a local clone of the Noura repository.

## Create a plugin from the template

Clone Noura next to your plugin folder and copy the starter crate from `crates/plugin-sdk/template`.

```sh
git clone https://github.com/lobbystack/noura
cp -r noura/crates/plugin-sdk/template word-count
cd word-count
mv gitignore .gitignore
```

Update `name` in `Cargo.toml`, then update `id` and `name` in `plugin.toml`. Rebuild whenever you change either file.

## Review the project files

`Cargo.toml` builds a `cdylib`, strips debug symbols in release builds, and declares an empty workspace table so Cargo doesn’t attach your plugin to a parent workspace.

```toml
[package]
name = "word-count"
version = "0.1.0"
edition = "2024"
publish = false

[lib]
crate-type = ["cdylib"]

[dependencies]
plugin-sdk = { path = "../noura/crates/plugin-sdk" }

[profile.release]
opt-level = "s"
strip = "debuginfo"

[workspace]
```

`plugin.toml` declares the manifest and required capabilities identically to a TypeScript plugin:

```toml
id = "word-count"
name = "Word count"
version = "0.1.0"
interface-version = "0.1.0"
entry = "dist/plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "workspace-read"

[[capabilities]]
name = "views"
```

## Implement the Plugin trait

Implement `Plugin` for a unit struct and register it once with `plugin_sdk::export!`. Every trait method has a default implementation, so implement only the callbacks tied to your manifest’s capabilities.

```rust
use std::sync::atomic::{AtomicU32, Ordering};

use plugin_sdk::{Event, Node, Page, Plugin, View, workspace};

static PRESSES: AtomicU32 = AtomicU32::new(0);

struct WordCount;

impl Plugin for WordCount {
    fn pages() -> Vec<Page> {
        vec![Page {
            id: "main".into(),
            title: "Word count".into(),
        }]
    }

    fn render(_page: String) -> Vec<Node> {
        let files = workspace::list_entries().map_or(0, |entries| entries.len());
        let presses = PRESSES.load(Ordering::Relaxed);
        let mut view = View::panel("root", Some("Word count"));
        view.text(View::ROOT, "files", &format!("Files: {files}"));
        view.text(View::ROOT, "presses", &format!("Presses: {presses}"));
        view.button(View::ROOT, "press", "Press me");
        view.into_nodes()
    }

    fn handle_event(_page: String, event: Event) {
        if matches!(event, Event::Pressed(node) if node == "press") {
            PRESSES.fetch_add(1, Ordering::Relaxed);
        }
    }
}

plugin_sdk::export!(WordCount);
```

Run `cargo doc --open -p plugin-sdk` inside your Noura clone to browse the Rust module names and signatures. Interface behavior matches the TypeScript examples under [docs/plugins/interfaces/](https://github.com/lobbystack/noura/tree/main/docs/plugins/interfaces).

## Build and install

Cargo replaces `-` with `_` in the output `.wasm` filename. Compile in release mode and copy the component to the `entry` path declared in `plugin.toml`.

```sh
cargo build --release --target wasm32-wasip2
mkdir -p dist
cp target/wasm32-wasip2/release/word_count.wasm dist/plugin.wasm
```

Open **Settings > Plugins** in Noura, choose **Install from folder**, and select `word-count`. Approve the requested capabilities to show the plugin’s page in the rail. Noura watches the installed folder and reloads the plugin each time you overwrite `dist/plugin.wasm`.

## Package a release archive

Bundle `plugin.toml` at the zip root alongside the component at its `entry` path, using the naming pattern `your_plugin_id-0.1.0.noura-plugin.zip`.

```sh
zip word-count-0.1.0.noura-plugin.zip plugin.toml dist/plugin.wasm
```

Attach the archive to a GitHub release so users can install it from **Settings > Plugins > Install from GitHub** (maximum download size `10 MB`). Noura rejects symlinks, path traversal, and duplicate zip entries, and it compiles the component locally on each device.

Review all capability flags and runtime constraints in [Capabilities and Interfaces](/docs/developers/capabilities-and-interfaces/), or see [docs/plugins/rust.md](https://github.com/lobbystack/noura/blob/main/docs/plugins/rust.md).
