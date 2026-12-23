# Noura

**The open workspace for teams and AI agents.**

Noura is a native Rust workspace that works offline and uses ~60% less RAM than Electron apps. Notes, tasks, projects, calendar events, transcripts, and autonomous AI agents are plain Markdown files in one folder you own. Adapt Noura to how you work, not the other way around. Everything is a plugin on top of a small core, and you can ask the built-in AI to build any new tool you want.

[![CI](https://github.com/lobbystack/noura/actions/workflows/ci.yml/badge.svg)](https://github.com/lobbystack/noura/actions/workflows/ci.yml) [![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE) [![Latest release](https://img.shields.io/github/v/release/lobbystack/noura?label=release&color=6366f1)](https://github.com/lobbystack/noura/releases) [![Website: noura.app](https://img.shields.io/badge/website-noura.app-6366f1)](https://noura.app)

[Website](https://noura.app) · [Docs](https://noura.app/docs) · [Download](#try-noura) · [Self-hosting](docs/self-hosting.md) · [Contributing](#contributing)

![Noura demo: writing a note, linking it to a task, asking an Orb to turn it into tasks on a project board, moving one to In progress and opening the calendar to see the due dates](docs/assets/readme-demo.webp)

## One shared brain in plain Markdown

Every note, task, project, calendar event, transcript, and agent memory in Noura is an ordinary Markdown file in one folder on disk. You can edit files in any other editor, back them up anywhere, or version the folder in Git.

A save finishes only after the updated bytes reach disk. Delete the local cache at any time and Noura rebuilds the entire workspace from your files. Stable object IDs keep internal links intact across moves and renames.

## Autonomous AI teammates (Orbs) and Chat

Because your workspace is plain Markdown, AI reads and updates your notes, tasks, projects, and schedules directly. Noura has two ways to work with AI:

- **Orbs**: autonomous AI teammates like OpenClaw, Grok Bot, and Meta Muse. Each Orb is defined in a Markdown file that runs on schedules, when files change (such as a finished meeting transcript), or on demand. They pick up open tasks, check folders and logs, run shell commands inside an operating system sandbox, send briefings, and keep persistent Markdown memory. Before deleting files or contacting a new host, an Orb pauses behind a device-signed approval gate you can review on desktop or mobile.
- **Chat**: a minimal AI harness like Pi running directly on your folder. Give it a task and it reads and edits files, runs shell commands in an operating system sandbox, calls external tools over MCP, and builds new plugins for Noura.

Connect your own API keys for 300+ providers, sign in with ChatGPT Plus or Pro, or run local models offline through Ollama. Noura charges no AI credit markup. Credentials stay in your operating system keychain, never in workspace files, caches, logs, or sync snapshots.

Both plugins start in **Auto** mode: reads and reversible edits inside scope run automatically, while deletes, scope expansions, and unseen hosts wait for approval. Switch to **Ask** mode to confirm every change. Cloud providers receive the context an agent reads, while Ollama keeps everything on your computer.

## Two-way Model Context Protocol (MCP)

Noura works as both an MCP client and an MCP server:

- **Outbound Code Mode MCP**: Chat and Orbs discover and call external work tools on demand, keeping tool schemas out of context until a run needs them.
- **Inbound MCP server**: connect external coding agents or desktop clients to your folder through `noura mcp` or the standalone `noura-mcp` binary. Both call the same Rust services and enabled plugin tools as the desktop app.

External MCP clients run without per-call prompts, so connect only tools you trust.

## Everything is a plugin

Files, full-text search, speech capture, the Markdown editor, and PDF viewing form a small Rust core. Everything else ships as an optional, replaceable sandboxed plugin on the same permission boundary.

Eight built-in plugins ship with Noura:

- **Tasks**: priorities, due dates, subtasks, and custom views linked to your notes
- **Projects**: boards, lists, and project folders grouping tasks and files
- **Calendar**: month, week, and day views combining events and dated tasks
- **Graph**: every file as a dot and every link as a line, on a map you can search and explore
- **Dictation**: offline on-device voice typing into Noura or other desktop apps
- **Meeting transcription**: local microphone and system audio capture into searchable Markdown transcripts and summaries
- **Chat**: minimal AI harness like Pi with file editing, sandboxed shell access, outbound MCP, and plugin building
- **Orbs**: autonomous AI teammates like OpenClaw, Grok Bot, and Meta Muse, with schedules, file watchers, Markdown memory, and approval gates

New workspaces start with Tasks and Calendar on. Turn any plugin on or off per folder in **Settings > Plugins**. Enabling a plugin adds its views to your sidebar while keeping all of its data in plain Markdown files your agents can read and edit directly. Disabling it hides those views while leaving every file untouched on disk.

Want a Pomodoro timer, a habit tracker, or a team CRM? Ask the built-in AI to build it. The plugin works as soon as it's done, and the chat says what it can do, such as read your notes or connect to a website. You can also install community plugins or [write your own](docs/plugins/README.md) in Rust or TypeScript. The same plugin boundary can grow to hold future team chat, calls, and internal company tools in your folder.

## Native Rust with end-to-end encrypted sync

Noura runs natively in Rust with `egui` on macOS, Windows, and Linux. Local use is free forever under the MIT license, requires no account, and collects zero telemetry.

When you want multi-device access or team collaboration, enable optional end-to-end encrypted sync. Devices encrypt every file before upload and hold all decryption keys, so the sync server stores only ciphertext:

- **Hosted sync**: starts at $0 for 1 workspace (100 MB, up to 4 members). Paid plans start at $4/month billed yearly ($5/month monthly) for up to 20 members (1 GB), and invited teammates join free under one owner plan. See [sync plans](https://noura.app/pricing) for full limits.
- **Self-hosted sync**: deploy the [MIT-licensed sync server](docs/self-hosting.md) on SQLite or PostgreSQL at no license cost.

## Try Noura

Download installers for macOS (Apple silicon and Intel), Windows (10 and 11), or Linux (AppImage and `.deb`) from [noura.app](https://noura.app/#download) or the [releases page](https://github.com/lobbystack/noura/releases). Noura is in alpha, so back up important folders before opening them.

### Run from source

Install these prerequisites first:

- **[rustup](https://www.rust-lang.org/tools/install)**: installs the Rust toolchain pinned in `rust-toolchain.toml`
- **[NASM](https://nasm.us) 2.14 or newer** (Intel and AMD computers only): assembles x86 code for the AVIF image decoder (`brew install nasm`, `sudo apt-get install nasm`, or `choco install nasm`, on your `PATH`)
- **Git Bash** (Windows only): runs the repository shell scripts

Clone the repository, install the pinned toolchain and its `wasm32-wasip2` target, build the eight shipped plugins, and launch the desktop app:

```sh
git clone https://github.com/lobbystack/noura.git
cd noura
rustup toolchain install
rustup target add wasm32-wasip2
scripts/build-shipped-plugins.sh
cargo run -p desktop
```

`scripts/build-shipped-plugins.sh` builds the Calendar, Chat, Dictation, Graph, Orbs, Projects, Tasks, and Transcription plugins into `apps/desktop/packaging/plugins`, and `cargo run` loads them from there. Open any folder, create a note, and inspect its `.md` file in another editor.

## Develop Noura

Run the repository checks from the workspace root:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
cargo deny check
```

Plugin integration tests load debug components built by `crates/plugin-sdk/build-plugins.sh` and skip themselves when those files are missing. Build them first and set `NOURA_REQUIRE_PLUGINS=1` when running plugin tests. Read the [contributor guide](CONTRIBUTING.md) for focused test commands and the [desktop verification guide](docs/testing/local-alpha-acceptance.md) for manual checks.

The TypeScript plugin kit in `sdk/typescript` uses Node and npm. The marketing site and docs in `apps/website` use [Bun](https://bun.sh/docs/installation):

```sh
bun install
bun run dev:website
```

Open `http://127.0.0.1:5174` in your browser to preview the site locally.

## How Noura stores your workspace

Every workspace is an ordinary folder with a [manifest](docs/workspace-format/v1.md#manifest) at `.noura/workspace.yaml`. Notes, tasks, projects, calendar events, transcripts, chats, and Orbs are Markdown files with structured metadata in [frontmatter](docs/workspace-format/v1.md#managed-markdown).

Both the desktop app and the MCP server call the same Rust services in `local-core`, writing canonical files to disk before updating the derived SQLite index:

```mermaid
flowchart LR
    desktop["Noura desktop"] --> core["Local core"]
    tools["MCP tools"] --> core
    core <--> files["Workspace files"]
    core --> index["Rebuildable SQLite index"]
```

Read the [workspace format specification](docs/workspace-format/v1.md) for file layouts and the [local-core architecture](docs/architecture/local-core.md) for write and recovery rules.

## Repository structure

Start in the directory that owns the area you're changing:

| Directory | Purpose |
| --- | --- |
| [`apps/desktop`](apps/desktop) | Desktop binary: windows, menus, drag and drop, packaging, and updates |
| [`apps/website`](apps/website) | Marketing site, documentation portal, and legal pages for noura.app |
| [`crates/app-core`](crates/app-core) | Product behavior and view state, with no UI dependency |
| [`crates/app-ui`](crates/app-ui) | `egui` screens and the widget kit that draws plugin views |
| [`crates/editor-core`](crates/editor-core), [`crates/editor-egui`](crates/editor-egui) | Markdown editor buffer, parsing, and `egui` renderer |
| [`crates/local-core`](crates/local-core) | Filesystem safety, atomic writes, indexing, watching, and OS credential store |
| [`crates/workspace-format`](crates/workspace-format) | Parsing, validation, and canonical serialization of workspace files |
| [`crates/plugin-host`](crates/plugin-host), [`crates/plugin-sdk`](crates/plugin-sdk) | Wasmtime plugin host, WIT interfaces, and Rust plugin SDK |
| [`crates/plugins`](crates/plugins) | First-party plugins: calendar, chat, dictation, graph, orbs, projects, tasks, transcription, and a hello sample |
| [`crates/orb-runtime`](crates/orb-runtime) | OS-sandboxed command execution and scratch directories for Orbs |
| [`crates/speech`](crates/speech) | Microphone and system audio capture, local speech-to-text, model downloads, and desktop pasting |
| [`crates/mcp-server`](crates/mcp-server) | Inbound MCP server (`noura-mcp`) over shared workspace services |
| [`crates/collab-sandbox`](crates/collab-sandbox), [`crates/collab-sandbox-guest`](crates/collab-sandbox-guest) | Wasmtime sandbox that verifies and applies collaborative text edits |
| [`crates/sync-protocol`](crates/sync-protocol), [`crates/sync-key-envelope`](crates/sync-key-envelope) | Sync wire types, signing, key envelopes, and device formats |
| [`crates/sync-server`](crates/sync-server), [`crates/sync-store`](crates/sync-store), [`crates/sync-store-sqlite`](crates/sync-store-sqlite), [`crates/sync-store-postgres`](crates/sync-store-postgres) | End-to-end encrypted sync server and its SQLite and PostgreSQL stores |
| [`crates/account-web`](crates/account-web) | Browser WebAssembly module for passkey sign-in and the encrypted share viewer |
| [`crates/spell-check`](crates/spell-check) | System spell checker on macOS and Windows |
| [`crates/kit-host`](crates/kit-host), [`crates/live-tests`](crates/live-tests) | Test hosts for the TypeScript plugin kit and multi-desktop sync tests |
| [`sdk/typescript`](sdk/typescript) | TypeScript plugin author kit (`@noura/*`) |
| [`docs`](docs) | Workspace format, architecture, plugin, self-hosting, and security documentation |
| [`scripts`](scripts) | Build, packaging, screenshot, and verification scripts |

## Documentation

Read the user and developer guides at [noura.app/docs](https://noura.app/docs), or browse the repository specifications directly:

- [Documentation index](docs/README.md)
- [Workspace format](docs/workspace-format/v1.md)
- [Encrypted sync protocol](docs/workspace-format/sync-v2.md)
- [Local-core architecture](docs/architecture/local-core.md)
- [AI runtime and permissions](docs/architecture/ai-runtime.md)
- [Orb runtime architecture](docs/architecture/orb-runtime.md)
- [Plugin runtime](docs/architecture/plugin-runtime.md)
- [Plugin author guide](docs/plugins/README.md)
- [Desktop verification guide](docs/testing/local-alpha-acceptance.md)
- [Sync server self-hosting](docs/self-hosting.md)

## Contributing

Read the [contributor guide](CONTRIBUTING.md) and the [project conventions](AGENTS.md) before opening a pull request. Keep pull requests focused, add tests for behavior changes, and run the development checks.

When you change the workspace format, update the shared [conformance fixtures](docs/workspace-format/fixtures/) in the same commit.

## Support and security

Open a [GitHub issue](https://github.com/lobbystack/noura/issues) for bug reports, questions, and feature requests. For anything else, email [hello@noura.app](mailto:hello@noura.app). Follow the [security policy](SECURITY.md) to report a vulnerability privately.

## License

Noura uses the [MIT license](LICENSE). See [third-party notices](THIRD_PARTY_NOTICES.md) for dependency attributions.
