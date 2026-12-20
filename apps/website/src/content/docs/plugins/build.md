---
title: Build a Plugin
navLabel: Build a Plugin
description: Create, test, reload, and package a sandboxed WebAssembly plugin for Noura in TypeScript or Rust.
tab: plugins
group: Plugins
order: 2
contentType: Tutorial
---

A Noura plugin is a WebAssembly component built against `noura:plugin@0.1.0`. Because everything beyond files and the editor is a plugin, you can add a Pomodoro timer, team chat, calls, a CRM, or custom company tools. Every plugin stores its durable data as plain Markdown in the workspace folder.

You can write plugins yourself in TypeScript or Rust, or use [Orbs](/docs/guide/orbs/) to help build and customize plugins for your workspace. Plugins in both languages run inside the same Wasmtime sandbox under the same resource limits, and reach workspace files, AI, speech, and the network only through capabilities declared in `plugin.toml` and approved on each device.

## Shared plugin contract

Every plugin ships a `plugin.toml` manifest beside its compiled WebAssembly component. The manifest names the plugin, pins the `noura:plugin` interface version, points to the output component, and lists requested capabilities.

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

When editing `plugin.toml`:

- Use lowercase letters, digits, and hyphens for `id`, starting with a letter. The IDs `folders`, `notes`, and `sync` are reserved for Noura itself.
- Keep `entry` ending in `.wasm`, inside the plugin folder, and outside `src/`. The build refuses to overwrite a file at `entry` that isn’t already a WebAssembly component.
- Match `interface-version` to the version in every imported module name, such as `noura:plugin/workspace@0.1.0`.

## TypeScript vs Rust

Pick whichever language you prefer. Both compile to the same component interface and install the same way in Noura.

| Aspect | TypeScript | Rust |
| --- | --- | --- |
| SDK location | `sdk/typescript` | `crates/plugin-sdk` |
| Starter template | `create-noura-plugin` (`@noura/create-plugin`) | `crates/plugin-sdk/template` |
| Toolchain | Node `22.20+` (22 line), `24.12+` (24 line), or `26+` (CI tests Node 24) | Rust `1.99.1` (`rust-toolchain.toml`) with `wasm32-wasip2` |
| Entry API | Export typed objects such as `ViewExports` | Implement `Plugin` and register with `plugin_sdk::export!` |
| Local testing | `@noura/mock-host` with Vitest | `cargo doc --open -p plugin-sdk` and live folder reload |
| Build and watch | `noura-plugin` (`build`, `dev`, `package`) | `cargo build --release --target wasm32-wasip2` |
| Distribution | Not on npm yet (use clone or `npm pack --workspaces`) | Not on crates.io yet (path dependency to clone) |

## Build with TypeScript

The TypeScript author kit lives in `sdk/typescript` and requires Node `22.20` or later in the 22 line, `24.12` or later in the 24 line, or Node `26` or later. CI tests the kit on Node 24.

- `@noura/create-plugin` scaffolds a new plugin project with `create-noura-plugin`.
- `@noura/plugin-cli` builds, watches, and packages plugins with `noura-plugin`.
- `@noura/plugin-types` exports TypeScript types generated directly from the WIT contract.
- `@noura/mock-host` runs your built component inside automated tests.

> [!NOTE] The `@noura` packages aren’t published to npm yet. Run the kit from a clone of the repository, or pack the workspace tarballs with `npm pack --workspaces`.

### Create a project

Build the kit once, then create a plugin folder outside the repository. The folder name becomes the plugin ID.

```sh
git clone https://github.com/lobbystack/noura
cd noura/sdk/typescript
npm ci
npm run build
node packages/create-plugin/dist/cli.js ~/word-count
```

To install the kit packages directly into your plugin directory instead, run `npm pack --workspaces` inside `sdk/typescript` and install the four generated `.tgz` files with `npm install`.

The template contains `plugin.toml`, `src/plugin.ts`, `test/plugin.test.ts`, `package.json`, `tsconfig.json`, and `vitest.config.ts`.

### Implement a view

Import functions from `noura:plugin/<interface>@0.1.0` and export typed objects from `@noura/plugin-types/0.1.0`. Every function on an exported interface is optional; the build supplies no-op defaults for anything you omit.

```ts
import type { ViewExports } from '@noura/plugin-types/0.1.0';
import type { Node } from 'noura:plugin/ui@0.1.0';

export const view: ViewExports = {
	pages: () => [{ id: 'hello', title: 'Hello' }],
	render: (): Node[] => [
		{
			id: 'root',
			kind: { tag: 'text', val: 'Hello from a plugin.' },
			children: new Uint32Array(),
		},
	],
};
```

### Test with the mock host

The mock host implements every `noura:plugin` interface from the same WIT file that builds your plugin and rejects undeclared capabilities with the same error Noura raises.

```ts
import { createMockHost } from '@noura/mock-host';
import { expect, test } from 'vitest';

test('counts files in the workspace', async () => {
	const host = await createMockHost({ files: { 'Plan.md': 'plan' } });
	expect(await host.texts('main')).toContain('Your workspace holds 1 file.');
	await host.press('main', 'press');
	await host.close();
});
```

Configure `files`, `clock`, `fetch`, `commands`, `providers`, and `settings` in `createMockHost` options to simulate host inputs. The mock host doesn’t validate UI drawing rules or schema defaults, doesn’t call real AI providers, and has no microphone or speech model. Test those behaviors inside Noura.

### Watch and rebuild

Start dev mode so every save under `src/` or `plugin.toml` rebuilds `dist/plugin.wasm`:

```sh
node packages/plugin-cli/dist/cli.js dev ~/word-count
```

## Build with Rust

A Rust plugin is a `cdylib` crate compiled to `wasm32-wasip2` against `plugin-sdk`.

### Set up your toolchain

The repository pins Rust `1.99.1` in `rust-toolchain.toml`. Add the WebAssembly component target before building your first plugin.

```sh
rustup target add wasm32-wasip2
```

> [!NOTE] `plugin-sdk` isn’t published to crates.io yet, so your plugin references a local clone of the Noura repository.

### Create a crate from the template

Clone Noura next to your plugin folder and copy the starter crate from `crates/plugin-sdk/template`.

```sh
git clone https://github.com/lobbystack/noura
cp -r noura/crates/plugin-sdk/template word-count
cd word-count
mv gitignore .gitignore
```

Update `name` in `Cargo.toml`, then update `id` and `name` in `plugin.toml`. Rebuild whenever you change either file.

### Review Cargo.toml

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

### Implement the Plugin trait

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

### Compile the component

Cargo replaces `-` with `_` in the output `.wasm` filename. Compile in release mode and copy the component to the `entry` path declared in `plugin.toml`.

```sh
cargo build --release --target wasm32-wasip2
mkdir -p dist
cp target/wasm32-wasip2/release/word_count.wasm dist/plugin.wasm
```

## Install and reload in Noura

Open **Settings > Plugins** in Noura, choose **Install from folder…**, and select your plugin directory (`~/word-count` or `word-count`). Noura shows every requested capability before running any plugin code. After you approve them, the plugin’s page appears in the rail and reloads each time `dist/plugin.wasm` updates without closing open pages. If a new build adds a capability or read-only tool, it waits in **Settings > Plugins** until you approve the change.

## Package for GitHub releases

Release archives hold `plugin.toml` at the zip root and the component at its `entry` path, using the naming pattern `your_plugin_id-0.1.0.noura-plugin.zip`.

In a TypeScript plugin project, run `noura-plugin package` (or `npm run package` in a packed project) to build and emit `dist/your_plugin_id-0.1.0.noura-plugin.zip`.

In a Rust plugin project, zip the manifest and component directly:

```sh
zip word-count-0.1.0.noura-plugin.zip plugin.toml dist/plugin.wasm
```

Attach the archive to a GitHub release so users can paste the release URL under **Install from GitHub…** in **Settings > Plugins**. Noura downloads one `.noura-plugin.zip` asset up to `10 MiB`, rejects archives containing symlinks, traversal paths, or duplicate entries, and compiles the WebAssembly component locally on each device.

## Next steps

- Look up every capability, interface, tool rule, and limit in [Capabilities and Interfaces](/docs/plugins/capabilities-and-interfaces/).
- Read [Plugins Overview](/docs/plugins/overview/) to see how permissions, updates, and scoped settings behave at runtime.
- Browse the full repository guides in [docs/plugins/README.md](https://github.com/lobbystack/noura/blob/main/docs/plugins/README.md) and [docs/plugins/rust.md](https://github.com/lobbystack/noura/blob/main/docs/plugins/rust.md).
