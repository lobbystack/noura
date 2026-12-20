# Noura

The open workspace for humans and AI.

Noura is an open-source, MIT-licensed desktop workspace written in Rust. Open any folder on your computer and start writing notes in Markdown right away. Closed-source, closed-format tools lock personal second brains and company knowledge inside proprietary clouds and databases. Noura keeps all of it as plain Markdown files in one folder you own.

[![Status: Local Alpha](https://img.shields.io/badge/status-Local%20Alpha-8b5cf6)](#try-noura) [![Continuous integration](https://github.com/lobbystack/noura/actions/workflows/ci.yml/badge.svg)](https://github.com/lobbystack/noura/actions/workflows/ci.yml) [![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

![Noura with a project note open in the editor, beside the folders of a design studio's workspace](apps/website/static/screens/files.webp)

[Website](https://noura.app) · [Docs](https://noura.app/docs) · [Try Noura](#try-noura) · [Develop](#develop-noura) · [Contribute](#contributing)

## Everything is Markdown, so AI can run your workspace

Every note, task, project, calendar event, transcript, and plugin in Noura stores its data as plain Markdown in a single folder. Because AI models read and write Markdown well, they can work across your entire personal second brain or company workspace without fragile API connectors.

In chat or through automated agents, AI can create and assign tasks, write and update documentation, organize projects, and save things you want it to remember right alongside your notes. Connect API keys for cloud providers, sign in with a ChatGPT Plus or Pro plan, or run local models offline through Ollama.

If you prefer another AI client, Noura ships a built-in Model Context Protocol (MCP) server (`noura mcp` and `noura-mcp`) backed by the same Rust core, or you can point any tool straight at the folder. External MCP clients run without per-call prompts, so connect only tools you trust.

## One app, because everything is a plugin

Noura keeps a small Rust core for files, full-text search, the visual Markdown editor, PDF and image viewing, and **Settings**. Everything else runs as a WebAssembly plugin inside a Wasmtime sandbox on the exact same permission boundary.

Six built-in plugins ship today:

- **Tasks**: track priorities, due dates, subtasks, and custom views linked to your notes
- **Projects**: organize tasks and files on boards, lists, and project folders
- **Calendar**: view events and dated tasks by month, week, or day
- **Dictation**: offline on-device voice typing into Noura or other desktop apps
- **Meeting transcription**: capture microphone and system audio locally into searchable Markdown transcripts and summaries
- **AI**: workspace chat and **Orbs**, which are Markdown-defined agents you run on demand, on a schedule, or when an event fires (such as a meeting transcript finishing)

You can turn any plugin on or off per folder in **Settings > Plugins**, replace built-in plugins, install community plugins from a local folder or GitHub, or [write your own](docs/plugins/README.md) in TypeScript or Rust. Orbs can also help build new plugins when you need something that doesn't exist yet. On that same boundary, one app can grow to include Pomodoro timers, team chat, calls, CRMs, or custom company tools, with every plugin storing its state as Markdown in the same folder.

Turning a plugin on adds its native views to the app and exposes its tools to AI under your approval rules. Turning it off hides its views and stops its tools while leaving its files on disk.

## Files you own, offline and synced

Your workspace works offline with no account, and every file stays readable outside Noura. Edit, move, or rename files in any other editor, back them up anywhere, or version the folder in Git.

A save finishes only after the updated bytes reach disk. The local SQLite search index lives outside your workspace folder, so you can delete it at any time and Noura rebuilds the workspace from disk. Stable object IDs keep links working across moves and renames.

API keys stay in your operating system's credential store, never in workspace files, indexes, logs, or sync snapshots. In chat, Noura runs reads and reversible edits automatically and pauses for consequential actions; you can switch to asking before every change. Orbs follow the explicit per-Orb grants declared in their Markdown files.

When you want multi-device access or collaboration, turn on optional end-to-end encrypted sync. Devices encrypt every file before upload and hold all decryption keys. Use Noura's hosted sync service (free for 1 workspace and up to 4 members, paid plans from $4/month billed yearly) or [self-host the MIT-licensed sync server](docs/self-hosting.md) on SQLite or PostgreSQL.

## Try Noura

Download the desktop app for macOS, Windows, or Linux from [noura.app](https://noura.app/#download) or the [releases page](https://github.com/lobbystack/noura/releases). Noura is still in alpha, so back up important folders before trying it.

### Run from source

Install these tools first:

- **[rustup](https://www.rust-lang.org/tools/install)**: installs the Rust version pinned in `rust-toolchain.toml`
- **[NASM](https://nasm.us) 2.14 or newer** (Intel or AMD computers only): assembles x86 code for the AVIF image decoder (`brew install nasm`, `sudo apt-get install nasm`, or `choco install nasm`, on your `PATH`)
- **Git Bash** (Windows only): runs the repository's shell scripts

Clone the repository, install the pinned toolchain and its WebAssembly target, build the shipped plugins, and launch the app:

```sh
git clone https://github.com/lobbystack/noura.git
cd noura
rustup toolchain install
rustup target add wasm32-wasip2
scripts/build-shipped-plugins.sh
cargo run -p desktop
```

`scripts/build-shipped-plugins.sh` builds the Tasks, Projects, Calendar, Dictation, Transcription, and AI plugins into `apps/desktop/packaging/plugins`, and `cargo run` loads them from there. Open any folder, create a note, and inspect its `.md` file in another editor.

## Develop Noura

Run the repository checks from the root directory:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
cargo deny check
```

Plugin integration tests load debug WebAssembly components built by `crates/plugin-sdk/build-plugins.sh` and skip themselves when those files are missing. Build them first and set `NOURA_REQUIRE_PLUGINS=1` when running plugin tests. See the [contributor guide](CONTRIBUTING.md) for the full check list and the [desktop verification guide](docs/testing/local-alpha-acceptance.md) for manual test flows.

The TypeScript plugin kit in `sdk/typescript` uses Node and npm. The marketing site and docs in `apps/website` use [Bun](https://bun.sh/docs/installation):

```sh
bun install
bun run dev:website
```

Then open `http://127.0.0.1:5174` in your browser.

## How Noura stores your workspace

Every workspace is an ordinary folder with a [manifest](docs/workspace-format/v1.md#manifest) at `.noura/workspace.yaml`. Notes, tasks, projects, calendar events, Orbs, and chats are Markdown files with structured metadata in [frontmatter](docs/workspace-format/v1.md#managed-markdown).

Both the desktop app and the MCP server call the same Rust services in `local-core`, writing files to disk before updating the derived SQLite index:

```mermaid
flowchart LR
    desktop["Noura desktop"] --> core["Local core"]
    tools["MCP tools"] --> core
    core <--> files["Workspace files"]
    core --> index["Rebuildable SQLite index"]
```

Read the [workspace format](docs/workspace-format/v1.md) for file layouts and the [local-core architecture](docs/architecture/local-core.md) for write and recovery rules.

## Repository structure

Start in the directory that owns the area you're changing:

| Directory | Purpose |
| --- | --- |
| [`apps/desktop`](apps/desktop) | Desktop binary: windows, menus, drag and drop, packaging, and updates |
| [`apps/website`](apps/website) | Marketing site, documentation site, and legal pages for noura.app |
| [`crates/app-core`](crates/app-core) | Product behavior and view state, with no UI dependency |
| [`crates/app-ui`](crates/app-ui) | egui screens and the widget kit that draws plugin views |
| [`crates/editor-core`](crates/editor-core), [`crates/editor-egui`](crates/editor-egui) | Markdown editor buffer, parsing, and egui renderer |
| [`crates/local-core`](crates/local-core) | File operations, validation, indexing, watching, and credentials |
| [`crates/workspace-format`](crates/workspace-format) | Parsing, validation, and canonical serialization of workspace files |
| [`crates/plugin-host`](crates/plugin-host), [`crates/plugin-sdk`](crates/plugin-sdk) | Wasmtime plugin host, WIT interfaces, and Rust plugin SDK |
| [`crates/plugins`](crates/plugins) | First-party plugins: AI, calendar, dictation, projects, tasks, transcription, and a hello sample |
| [`crates/orb-runtime`](crates/orb-runtime) | Sandboxed command execution and scratch directories for Orbs |
| [`crates/speech`](crates/speech) | Microphone and system audio capture, local speech-to-text, model downloads, and pasting into other apps |
| [`crates/mcp-server`](crates/mcp-server) | MCP adapter over shared workspace services |
| [`crates/collab-sandbox`](crates/collab-sandbox), [`crates/collab-sandbox-guest`](crates/collab-sandbox-guest) | Wasmtime sandbox that checks and applies collaborative text edits |
| [`crates/sync-protocol`](crates/sync-protocol), [`crates/sync-key-envelope`](crates/sync-key-envelope) | Sync wire types, signing, key envelopes, and device formats |
| [`crates/sync-server`](crates/sync-server), [`crates/sync-store`](crates/sync-store), [`crates/sync-store-sqlite`](crates/sync-store-sqlite), [`crates/sync-store-postgres`](crates/sync-store-postgres) | Sync service and its SQLite and PostgreSQL stores |
| [`crates/account-web`](crates/account-web) | WebAssembly module for passkey sign-in and the encrypted share viewer |
| [`crates/spell-check`](crates/spell-check) | System spell checker on macOS and Windows |
| [`crates/kit-host`](crates/kit-host), [`crates/live-tests`](crates/live-tests) | Test hosts for the TypeScript kit and multi-desktop sync tests |
| [`sdk/typescript`](sdk/typescript) | TypeScript plugin author kit (`@noura/*`) |
| [`docs`](docs) | Workspace format, architecture, plugin, and security documentation |
| [`scripts`](scripts) | Build, packaging, screenshot, and verification scripts |

## Documentation

Read the user and developer guides at [noura.app/docs](https://noura.app/docs), or browse the repository specifications directly:

- [Documentation index](docs/README.md)
- [Workspace format](docs/workspace-format/v1.md)
- [Local-core architecture](docs/architecture/local-core.md)
- [AI runtime and permissions](docs/architecture/ai-runtime.md)
- [Plugin runtime](docs/architecture/plugin-runtime.md)
- [Plugin author guide](docs/plugins/README.md)
- [Desktop verification guide](docs/testing/local-alpha-acceptance.md)
- [Sync server self-hosting](docs/self-hosting.md)

## Contributing

Read the [contributor guide](CONTRIBUTING.md) and the [project conventions](AGENTS.md) before opening a pull request. Keep pull requests focused, add tests for behavior changes, and run the development checks.

When you change the workspace format, update the shared [conformance fixtures](docs/workspace-format/fixtures/) in the same commit.

## Support and security

Use [GitHub issues](https://github.com/lobbystack/noura/issues) for questions, bug reports, and feature requests. For anything else, email [hello@noura.app](mailto:hello@noura.app). Follow the [security policy](SECURITY.md) to report a vulnerability.

## License

Noura uses the [MIT license](LICENSE). See [third-party notices](THIRD_PARTY_NOTICES.md) for dependency attributions.
