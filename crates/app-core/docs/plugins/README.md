# Noura plugins

A Noura plugin is a WebAssembly component built against `noura:plugin@0.1.0`. It runs in Wasmtime with no filesystem, socket, or console access outside the capabilities declared in `plugin.toml` and approved by the user.

## Manifest (`plugin.toml`)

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

Common capabilities: `workspace-read`, `object-types`, `views`, `network` (with `hosts`), `commands` (with optional `targets`), `inbox-sections`, `settings`, `tools`, `ai`, `events`, `notifications`.

## TypeScript SDK

The author kit lives in `sdk/typescript`:

- `@noura/create-plugin`: scaffolds a new plugin project
- `@noura/plugin-cli`: builds, watches (`dev`), and packages (`package`)
- `@noura/plugin-types`: WIT-generated TypeScript interfaces
- `@noura/mock-host`: Vitest mock host

Build and run from source:

```sh
cd sdk/typescript && npm ci && npm run build
node packages/create-plugin/dist/cli.js ~/word-count
cd ~/word-count && npm install && npm run dev
```

See `examples/plugin-example.ts` for a minimal view export.

## Rust SDK

First-party plugins live in `crates/plugins/` and compile to `wasm32-wasip2` against `crates/plugin-sdk`. Build them with `crates/plugin-sdk/build-plugins.sh`.

## Install and test

1. Open Settings > Plugins and choose Install from folder.
2. Approve the declared capabilities.
3. For releases, run `npm run package` to build `dist/<id>-<version>.noura-plugin.zip` containing `plugin.toml` and the `.wasm` component.
