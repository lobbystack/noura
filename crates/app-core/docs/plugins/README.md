# Noura plugins

A Noura plugin is a WebAssembly component (`wasm32-wasip2`) built against `noura:plugin@0.1.0`. It runs in Wasmtime with no filesystem, socket, or console access outside the capabilities declared in `plugin.toml` and approved by the user.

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
- `version`: semver string (e.g. `"0.1.0"`).
- `interface-version`: `"0.1.0"`.
- `entry`: relative path to the compiled `.wasm` component (e.g. `"dist/plugin.wasm"`).
- `platforms`: array containing `"desktop"`, `"ios"`, `"android"`, etc.

Exact capability names (`[[capabilities]]` with `name = "..."`):
`workspace-read`, `views`, `object-types`, `network`, `commands`, `inbox-sections`, `settings`, `tools`, `ai`, `speech`, `global-shortcuts`, `paste`, `menu-bar-items`, `notifications`, `events`.

## Build a Rust plugin offline (recommended in Chat)

Noura bundles the complete `plugin-sdk` crate (including `wit/plugin.wit`) read-only at `$NOURA_DOCS/plugins/rust-sdk`. The sandbox exposes `rustc`, `cargo`, and the cached crates offline (`CARGO_NET_OFFLINE=true`).

1. Copy or create the plugin folder inside `$NOURA_SCRATCH/<id>`:
   - `Cargo.toml` — `crate-type = ["cdylib"]`, `[workspace]` (to stay standalone), and `plugin-sdk = { path = "<absolute $NOURA_DOCS>/plugins/rust-sdk" }`.
   - `plugin.toml` — manifest pointing `entry = "dist/plugin.wasm"`.
   - `src/lib.rs` — implement `plugin_sdk::Plugin` and finish with `plugin_sdk::export!(YourStruct);`.
   Starter files live in `$NOURA_DOCS/examples/plugin-rust/`.
2. Build and copy the component (use `debug` with stripped debug info for speed; hyphens in crate name become underscores in `.wasm`):

```sh
cd "$NOURA_SCRATCH/bookmarks"
CARGO_PROFILE_DEV_DEBUG=false CARGO_PROFILE_DEV_STRIP=debuginfo \
  cargo build --target wasm32-wasip2 --offline
mkdir -p dist
cp target/wasm32-wasip2/debug/bookmarks.wasm dist/plugin.wasm
```

3. Call `propose_plugin` with `{ "folder": "$NOURA_SCRATCH/bookmarks" }`.
   - Noura validates `plugin.toml` and compiles/ABI-checks `dist/plugin.wasm` in Wasmtime without running any plugin code.
   - If validation fails, fix the reported error, rebuild, and call `propose_plugin` again.
   - Once valid, it waits for the user to approve capabilities and install. Never try to write into `.noura/` or app plugin folders directly.

## Key `plugin_sdk` APIs (Rust)

Full interface definition: `$NOURA_DOCS/plugins/rust-sdk/wit/plugin.wit` (and `$NOURA_DOCS/plugins/rust-sdk/src/lib.rs`).

`Plugin` trait (`use plugin_sdk::{Event, Node, Page, Plugin, View, workspace};`):
- `fn pages() -> Vec<Page>` — rail pages (`Page { id, title }`). Needs `views`.
- `fn sidebar(page: String) -> Vec<Node>` — nodes shown in the sidebar while `page` is active. Node IDs must not repeat `render`'s node IDs. Needs `views`.
- `fn render(page: String) -> Vec<Node>` — main page nodes. Needs `views`.
- `fn handle_event(page: String, event: Event)` — handle `Event::Pressed(id)`, `Event::Selected { node, item }`, etc. Needs `views`.

`workspace` module (needs `workspace-read`):
- `workspace::list_entries() -> Result<Vec<Result<Entry, Error>>, Error>`
  - `Entry { path: String, kind: EntryKind, object_id: Option<String>, object_type: Option<String>, revision: Option<String> }`
  - `EntryKind::File | EntryKind::Folder`
- `workspace::read_file(path: &str) -> Result<File, Error>`
  - `File { path: String, bytes: Vec<u8>, revision: String }`

`View` builder helpers:
- `let mut view = View::panel("root", Some("Title"));` (root handle is `View::ROOT`).
- `view.text(parent, id, "text")`
- `view.button(parent, id, "Label")`
- `let list = view.list(parent, id, "Label");`
- `view.item(list, id, "Title", Some("detail"))`
- `view.empty_state(...)` / `view.section_heading(parent, id, "Heading", None)`
- Finish with `view.into_nodes()`.

## TypeScript SDK (local repo)

For authors working inside the Noura repository, `sdk/typescript` provides `@noura/create-plugin`, `@noura/plugin-cli`, `@noura/plugin-types`, and `@noura/mock-host`. See `examples/plugin-example.ts`.
