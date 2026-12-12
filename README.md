# Noura

The open workspace for humans and AI.

Noura is an open-source, local-first desktop workspace built on a tiny Rust core and WebAssembly plugins. Open a folder to write right away in a clean Markdown notes editor, then turn on Tasks, Projects, Calendar, Dictation, Meeting Transcription, and AI per workspace. Your work stays in ordinary files on your computer that you can read, back up, and use without Noura.

[![Status: Local Alpha](https://img.shields.io/badge/status-Local%20Alpha-8b5cf6)](#try-noura) [![Continuous integration](https://github.com/lobbystack/noura/actions/workflows/ci.yml/badge.svg)](https://github.com/lobbystack/noura/actions/workflows/ci.yml) [![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

![Noura with a project note open in the editor, beside the folders of a design studio's workspace](apps/website/static/screens/files.webp)

[Try Noura](#try-noura) · [Documentation](#documentation) · [Contribute](#contributing)

## A tiny Rust core. Everything else is a plugin.

Files, search, and the Markdown editor are always on. Tasks, Projects, Calendar, Dictation, Transcription, and AI ship as first-party WebAssembly plugins running inside Wasmtime on the exact same capability boundary as third-party plugins.

Strong workflows work out of the box without setup, and nothing is forced on you. Turn plugins on or off for each folder in **Settings** > **Plugins**:

- **Built-in features are replaceable**: switch a plugin off to hide its views while leaving its Markdown files intact, or swap it for another plugin
- **You and your AI share the same tools**: enabling Tasks, Calendar, or Transcription for a folder gives both your sidebar and your AI those capabilities right away
- **Open ecosystem**: install plugins from a local folder or GitHub, or [write your own](docs/plugins/README.md) in TypeScript or Rust with explicit user-approved capabilities

## One folder instead of scattered apps

Notes, tasks, project boards, calendars, voice dictation, and meeting transcripts usually end up split across separate apps and locked databases, leaving both you and your AI switching tabs. Noura brings them into one plain-file folder with shared context:

- **Notes**: write and edit Markdown directly, and open PDFs and images beside your notes
- **Tasks and projects**: track priorities, due dates, and progress on project boards linked back to your notes
- **Calendar**: view events and due tasks by month, week, or day
- **Dictation**: local on-device voice typing into Noura or other apps
- **Meeting transcription**: capture and transcribe meetings and lectures into searchable Markdown notes
- **AI chat and Orbs**: connect ten AI providers, local models through Ollama, or your ChatGPT plan. In chat, Noura asks before each tool call that may change your workspace, unless you turn asking off. An Orb, defined in a workspace file, runs on a schedule or after a meeting with the exact tools it may use
- **External AI tools (MCP)**: connect tools like Claude Desktop or Cursor through the [Model Context Protocol (MCP)](https://modelcontextprotocol.io/docs/getting-started/intro). MCP actions run without per-call prompts, so connect only tools you trust
- **Search**: jump to file names, notes, tasks, and transcripts across your workspace with full-text search

## Keep control of your work

Use Noura alongside the tools you already rely on:

- **Open files**: notes, tasks, projects, Orbs, and chat history stay Markdown files with structured metadata
- **Offline by default**: read and edit your workspace without an account or internet connection
- **External editing**: edit, move, and rename files with any other app, and review conflicts when changes overlap
- **AI permissions**: choose your provider, allow workspace reads before the first request, and approve chat edits by default
- **OS credentials**: Noura stores provider keys in your operating system's credential store
- **Encrypted sync**: optional end-to-end encrypted sync encrypts files on your device before upload, or you can [self-host the MIT-licensed sync server](docs/self-hosting.md)

## Try Noura

Download the installer for macOS, Windows, or Linux from [noura.app](https://noura.app/#download) or the [releases page](https://github.com/lobbystack/noura/releases). Noura is an early alpha, so keep backups of important files.

### Run Noura from source

Install these tools first:

- **[rustup](https://www.rust-lang.org/tools/install)**: it installs the Rust version that `rust-toolchain.toml` pins
- **[NASM](https://nasm.us) 2.14 or newer**, on an Intel or AMD computer only: the AVIF decoder assembles its x86 code with it. Run `brew install nasm`, `sudo apt-get install nasm`, or `choco install nasm`, and make sure it's on your `PATH`.
- **Git Bash**, on Windows only: it runs the repository's scripts

Clone the repository, install the pinned toolchain with its WebAssembly target, build the plugins that ship with Noura, and start the app:

```sh
git clone https://github.com/lobbystack/noura.git
cd noura
rustup toolchain install
rustup target add wasm32-wasip2
scripts/build-shipped-plugins.sh
cargo run -p desktop
```

`scripts/build-shipped-plugins.sh` builds the Tasks, Projects, Calendar, Dictation, Transcription, and AI plugins into `apps/desktop/packaging/plugins`, and `cargo run` loads them from there.

Create a workspace, add a note, and open the note's Markdown file in your editor.

## Develop Noura

Run the checks CI runs from the repository root:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
cargo deny check
```

Some plugin tests load the plugins as WebAssembly components and skip themselves when the components are missing. Build them first with `crates/plugin-sdk/build-plugins.sh`. Follow the [contributor guide](CONTRIBUTING.md) for the rest of the checks, and the [desktop verification guide](docs/testing/local-alpha-acceptance.md) for the manual workflows.

The TypeScript plugin kit in `sdk/typescript` uses Node and npm. The marketing website uses [Bun](https://bun.sh/docs/installation). To work on the website, install its packages and start its development server:

```sh
bun install
bun run dev:website
```

Then open `http://127.0.0.1:5174` in your browser.

## How Noura stores your workspace

Your workspace is a folder with a [manifest](docs/workspace-format/v1.md#manifest) at `.noura/workspace.yaml`. Notes, tasks, projects, and chats use Markdown with structured metadata in [frontmatter](docs/workspace-format/v1.md#managed-markdown). You can move or rename a file without changing its stable identifier.

Noura writes workspace files to disk before it reports a change as saved. You can delete its SQLite search index and metadata cache, and Noura rebuilds them from those files. The desktop app and the MCP server use the same Rust services:

```mermaid
flowchart LR
    desktop["Noura desktop"] --> core["Local core"]
    tools["MCP tools"] --> core
    core <--> files["Workspace files"]
    core --> index["Rebuildable SQLite index"]
```

Read the [workspace format](docs/workspace-format/v1.md) for file layouts and the [local-core architecture](docs/architecture/local-core.md) for write and recovery behavior.

## Repository structure

Start with the directory for the part you want to work on:

| Directory | Purpose |
| --- | --- |
| [`apps/desktop`](apps/desktop) | The desktop binary: windows, menus, drag and drop, packaging, and updates |
| [`apps/website`](apps/website) | Marketing website and legal pages for noura.app |
| [`crates/app-core`](crates/app-core) | Product behavior and view state, with no UI dependency |
| [`crates/app-ui`](crates/app-ui) | egui screens and the widget kit that draws plugin views |
| [`crates/editor-core`](crates/editor-core), [`crates/editor-egui`](crates/editor-egui) | The Markdown editor's buffer and parsing, and the egui editor that draws it |
| [`crates/local-core`](crates/local-core) | File operations, validation, indexing, watching, and credentials |
| [`crates/workspace-format`](crates/workspace-format) | Parsing, validation, and canonical serialization of workspace files |
| [`crates/plugin-host`](crates/plugin-host), [`crates/plugin-sdk`](crates/plugin-sdk) | The Wasmtime plugin host, and the WIT interfaces with the Rust author library |
| [`crates/plugins`](crates/plugins) | First-party plugins: AI, calendar, dictation, projects, tasks, transcription, and a hello sample |
| [`crates/speech`](crates/speech) | Microphone and system audio capture, local speech-to-text, model downloads, and pasting into other apps |
| [`crates/mcp-server`](crates/mcp-server) | MCP adapter over the shared services |
| [`crates/collab-sandbox`](crates/collab-sandbox), [`crates/collab-sandbox-guest`](crates/collab-sandbox-guest) | The sandbox that checks and applies collaborative text edits |
| [`crates/sync-protocol`](crates/sync-protocol), [`crates/sync-key-envelope`](crates/sync-key-envelope) | Sync wire types, signing, key envelopes, and device formats |
| [`crates/sync-server`](crates/sync-server), [`crates/sync-store`](crates/sync-store), [`crates/sync-store-sqlite`](crates/sync-store-sqlite), [`crates/sync-store-postgres`](crates/sync-store-postgres) | The sync service and its SQLite and PostgreSQL stores |
| [`crates/account-web`](crates/account-web) | WebAssembly module for passkey sign-in and the encrypted share viewer |
| [`crates/spell-check`](crates/spell-check) | The system spell checker on macOS and Windows |
| [`crates/kit-host`](crates/kit-host), [`crates/live-tests`](crates/live-tests) | Test drivers for the TypeScript kit and for two desktops syncing |
| [`sdk/typescript`](sdk/typescript) | The TypeScript plugin author kit |
| [`docs`](docs) | Workspace format, architecture, plugin, and security documentation |
| [`scripts`](scripts) | Build, packaging, and check scripts |

## Documentation

Start with the [documentation guide](docs/README.md), or use these references for implementation details:

- [Workspace format](docs/workspace-format/v1.md)
- [Local-core architecture](docs/architecture/local-core.md)
- [AI runtime and permissions](docs/architecture/ai-runtime.md)
- [Plugin runtime](docs/architecture/plugin-runtime.md)
- [Plugin author guide](docs/plugins/README.md)
- [Desktop verification guide](docs/testing/local-alpha-acceptance.md)
- [Sync server self-hosting](docs/self-hosting.md)

## Contributing

Read the [contributor guide](CONTRIBUTING.md) and the [conventions](AGENTS.md) reviewers enforce before changing code. Keep pull requests focused, include tests for behavior changes, and run the development checks.

For workspace-format changes, update the shared [conformance fixtures](docs/workspace-format/fixtures/) in the same commit.

## Support and security

Use [GitHub issues](https://github.com/lobbystack/noura/issues) for questions, bug reports, and feature requests. For anything else, email [hello@noura.app](mailto:hello@noura.app). Follow the [security policy](SECURITY.md) to report a vulnerability.

## License

Noura uses the [MIT license](LICENSE). See [third-party notices](THIRD_PARTY_NOTICES.md) for dependency attributions.
