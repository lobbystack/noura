# Noura plugins

A Noura plugin is a WebAssembly component built against `noura:plugin@0.1.0`. It runs in Wasmtime with no filesystem, socket, or console access outside the capabilities declared in `plugin.toml` and approved by the user.

## Manifest (`plugin.toml`)

```toml
id = "bookmarks"
name = "Bookmarks"
version = "0.1.0"
interface-version = "0.1.0"
entry = "dist/plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "workspace-read"

[[capabilities]]
name = "views"
```

Required fields:
- `id`: lowercase letters, digits, and hyphens (max 64 chars, starts with a letter).
- `name`: display name.
- `version`: semver string (for example, `"0.1.0"`).
- `interface-version`: `"0.1.0"`.
- `entry`: relative path to the compiled `.wasm` component (for example, `"dist/plugin.wasm"`).
- `platforms`: array containing `"desktop"`, `"ios"`, `"android"`, and so on.

Exact capability names (`[[capabilities]]` with `name = "..."`):
`workspace-read`, `views`, `object-types`, `network`, `commands`, `inbox-sections`, `settings`, `tools`, `ai`, `speech`, `global-shortcuts`, `paste`, `menu-bar-items`, `notifications`, `events`.

## Build a JavaScript plugin with `componentize-qjs` (recommended)

Use plain ES modules and `componentize-qjs`. It needs no Rust, Node, or C linker, and compiles a component in roughly 0.2 seconds.

Starter files live in `$NOURA_DOCS/examples/plugin-js/`. The WIT definition lives at `$NOURA_DOCS/plugins/js/wit/plugin.wit`, and the default-exports helper lives at `$NOURA_DOCS/plugins/js/defaults.js`.

1. Copy the starter and `defaults.js` into `$NOURA_SCRATCH/<id>`:

```sh
mkdir -p "$NOURA_SCRATCH/bookmarks/src" "$NOURA_SCRATCH/bookmarks/dist"
cp "$NOURA_DOCS/examples/plugin-js/plugin.toml" "$NOURA_SCRATCH/bookmarks/"
cp "$NOURA_DOCS/examples/plugin-js/src/entry.js" "$NOURA_SCRATCH/bookmarks/src/"
cp "$NOURA_DOCS/examples/plugin-js/src/plugin.js" "$NOURA_SCRATCH/bookmarks/src/"
cp "$NOURA_DOCS/plugins/js/defaults.js" "$NOURA_SCRATCH/bookmarks/src/"
```

2. Edit `plugin.toml` and `src/plugin.js`. Keep `src/entry.js` and `src/defaults.js` as-is so unused plugin interfaces get safe default exports.
3. Compile the component:

```sh
cd "$NOURA_SCRATCH/bookmarks"
componentize-qjs \
  --wit "$NOURA_DOCS/plugins/js/wit/plugin.wit" \
  --world plugin \
  --js src/entry.js \
  --module-root src \
  --sync \
  --stub-wasi \
  --opt-size \
  --output dist/plugin.wasm
```

4. Call `propose_plugin` with `{ "folder": "$NOURA_SCRATCH/bookmarks" }`.
   - Noura validates `plugin.toml` and checks `dist/plugin.wasm` in Wasmtime without running plugin code.
   - If validation fails, fix the reported error, rebuild, and call `propose_plugin` again.
   - Once valid, it waits for the user to approve capabilities and install. Never try to write into `.noura/` or app plugin folders directly.

## Key JavaScript APIs

Full interface definition: `$NOURA_DOCS/plugins/js/wit/plugin.wit`.

Workspace imports (`import { listEntries, readFile } from 'noura:plugin/workspace@0.1.0';`, requires `workspace-read`):
- `listEntries()` throws on an outer error and returns an array of `{ tag: 'ok', val: { path, kind, objectId, objectType, revision } }` or `{ tag: 'err', val }` items (`kind` is `'file'` or `'folder'`).
- `readFile(path)` returns `{ path, bytes, revision }`. Decode `bytes` with `new TextDecoder().decode(file.bytes)`.

View export (`export const view = { pages, sidebar, render, handleEvent }`, requires `views`):
- `pages()` returns `[{ id, title }]`.
- `sidebar(page)` and `render(page)` return arrays of `{ id, kind, children: new Uint32Array([...]) }`. Node IDs in `sidebar` must not repeat node IDs in `render`. The root node goes at index `0`, and `children` lists child indices in that array.
- Common `kind` shapes:
  - `{ tag: 'panel', val: 'Title' }` (or `val: undefined`)
  - `{ tag: 'text', val: 'Line of text' }`
  - `{ tag: 'button', val: 'Label' }`
  - `{ tag: 'list', val: { label: 'Notes', reorder: false, selected: undefined, opensOnClick: false } }`
  - `{ tag: 'item', val: { label: 'Title', detail: 'path.md', checked: undefined, warning: undefined, color: undefined, avatar: undefined, status: undefined } }`
- `handleEvent(page, event)` receives `{ tag: 'pressed', val: nodeId }`, `{ tag: 'selected', val: { node, item } }`, and other events defined in `plugin.wit`.

## Build a Rust plugin offline (optional)

When `cargo` and `wasm32-wasip2` are installed, you can also build in Rust against `$NOURA_DOCS/plugins/rust-sdk` (`CARGO_NET_OFFLINE=true`). Starter files live in `$NOURA_DOCS/examples/plugin-rust/`.

```sh
cd "$NOURA_SCRATCH/bookmarks"
CARGO_PROFILE_DEV_DEBUG=false CARGO_PROFILE_DEV_STRIP=debuginfo \
  cargo build --target wasm32-wasip2 --offline
mkdir -p dist
cp target/wasm32-wasip2/debug/bookmarks.wasm dist/plugin.wasm
```

Hyphens in the crate name become underscores in the compiled `.wasm` file. Call `propose_plugin` the same way after building.

## TypeScript SDK (local repo)

Authors working inside the Noura repository can use `@nouraapp/create-plugin`, `@nouraapp/plugin-cli`, `@nouraapp/plugin-types`, and `@nouraapp/mock-host` under `sdk/typescript`. See `$NOURA_DOCS/examples/plugin-example.ts`.
