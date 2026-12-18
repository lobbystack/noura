---
title: What is Noura
navLabel: What is Noura
description: Learn how Noura brings notes, tasks, projects, calendar, voice, and AI together in one ordinary folder you own, with everything built as optional plugins.
tab: getting-started
group: Start Here
order: 2
contentType: Conceptual
---

Noura is an open-source, MIT-licensed desktop workspace for humans and AI. Open any folder on your computer and start writing notes right away. When you want more, turn on Tasks, Projects, Calendar, Dictation, Meeting Transcription, and AI as plugins for that folder.

Most people split their work across six separate apps: one for notes, another for tasks, a project board, a calendar, a dictation tool, and a meeting recorder. Each one keeps its own account and database, leaving AI blind across tabs. Noura puts all six in one ordinary folder you own, so your notes, deadlines, transcripts, and AI share the same context.

> [!NOTE] Ready to try Noura? Follow [Install and Start](/docs/getting-started/quickstart/) to open your first folder, or read [How Workspaces Work](/docs/getting-started/how-workspaces-work/) for the folder layout and `.noura/` rules.

## One folder, files you own

Every note, task, project, event, transcript, and chat lives on your computer as a readable file that stays useful outside Noura.

- **Local first**: Working on your computer needs no account or internet connection. You can open, back up, version in Git, or edit your files in another app at any time.
- **Files always win**: A save finishes only after the updated bytes reach disk. Local search indexes stay outside your workspace folder and rebuild from your files whenever you delete them.
- **Open and documented**: Stable object IDs keep links working after moves and renames. Read the full public [Workspace Format](/docs/reference/workspace-format/) specification for the folder layout and rules.

## Everything is a plugin

Noura keeps a tiny core for files and the visual Markdown editor. Tasks, Projects, Calendar, Dictation, Meeting Transcription, and AI all ship as optional, replaceable plugins built on the same capability boundary as community plugins.

You don’t need a terminal or code to customize a workspace. Flipping a switch in **Settings > Plugins** equips both you with native views and your AI with approval-checked tools for that folder. Each workspace stores its active list under `enabled_plugins` in `.noura/workspace.yaml`. New workspaces turn on `calendar`, `dictation`, `projects`, `tasks`, and `transcription` by default, while `ai` stays off until you enable it. Capability approvals live in your device’s app data folder rather than inside the workspace, so another member editing a synced folder can’t grant permissions on your computer. Turning a plugin off hides its views and stops its tools while leaving its files intact. See [Plugins Overview](/docs/plugins/overview/) to manage or install plugins, or [Build a Plugin](/docs/plugins/build/) to write your own in TypeScript or Rust.

## Built for humans and AI together

Because your notes, tasks, projects, dates, and transcripts sit in one folder, AI works directly with your context instead of waiting for you to copy and paste between tabs. Enabling the **AI** plugin adds workspace chat and **Orbs**, which are AI routines defined as Markdown files with declared tools, an approval mode, and optional schedule or event triggers such as `transcription.finished`.

You can connect API keys for any of the 303 text-capable providers bundled from `models.dev`, sign in with a ChatGPT Plus or Pro plan, or run local models offline through Ollama or an OpenAI-compatible server. Noura stores API keys in your operating system credential store and keeps them out of workspace files, indexes, logs, and sync snapshots.

Noura’s kernel evaluates every tool call outside the plugin sandbox. Chats start in **Auto**, which runs reads and reversible edits while pausing for consequential actions; **Ask** prompts before every change. Taint tracking labels untrusted outputs from sources such as `web`, `member`, `plugin`, `mcp`, `command`, `download`, and `browser` and pauses before outbound calls that carry workspace text. For external AI clients, Noura includes a built-in Model Context Protocol (MCP) server over stdio (`noura mcp` and `noura-mcp`) that exposes 7 kernel tools plus approved tools from enabled plugins for one workspace at a time. Because external MCP clients act without per-call prompts, connect only apps you trust. Read [AI Chat and Providers](/docs/guide/ai-chat/), [Orbs](/docs/guide/orbs/), and [MCP Server](/docs/guide/mcp-server/) for details.

## Optional encrypted sync

Local workspaces require no account and impose no workspace or file size limits. When you want to sync across devices or collaborate, turn on end-to-end encrypted sync through Noura’s hosted service (`https://sync.noura.app`) or your own self-hosted instance of the MIT-licensed sync server.

Member devices encrypt every file before upload and keep every decryption key; the server stores ciphertext and routing metadata only. Hosted plans support unlimited devices per account and up to 4 members per workspace on Free or up to 20 members on Standard and Plus, while self-hosting removes hosted plan limits and runs on SQLite or PostgreSQL. Owners and admins can assign roles (Owner, Admin, Editor, Viewer), restrict access to specific subfolders, and publish expiring read-only note links. See [Encrypted Sync](/docs/guide/encrypted-sync/) and [Self-Hosting Overview](/docs/self-hosting/overview/).

## Where to go next

- [Install and Start](/docs/getting-started/quickstart/): download Noura, open a folder, and write your first note.
- [How Workspaces Work](/docs/getting-started/how-workspaces-work/): learn what lives in `.noura/`, how IDs survive moves, and how Noura resolves external edits.
- [Tasks](/docs/guide/tasks/), [Projects](/docs/guide/projects/), and [Calendar](/docs/guide/calendar/): manage tasks, project boards, and dated events in plain Markdown files.
- [Encrypted Sync](/docs/guide/encrypted-sync/): compare hosted plans, configure devices, and manage recovery kits.
- [Build a Plugin](/docs/plugins/build/): build and test your own WebAssembly plugin.
