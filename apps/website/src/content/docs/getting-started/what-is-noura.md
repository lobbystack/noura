---
title: What is Noura
navLabel: What is Noura
description: Learn how Noura keeps notes, tasks, projects, calendar, voice, and AI in one ordinary folder you own, where everything is a plugin.
tab: getting-started
group: Start Here
order: 2
contentType: Conceptual
---

Noura is an open-source, MIT-licensed desktop workspace for humans and AI. Open any folder on your computer and start writing notes in Markdown right away. New workspaces start with Tasks, Projects, Calendar, Dictation, and Meeting Transcription enabled as plugins, and you can turn on AI or toggle any plugin per folder.

Most people keep those jobs in separate apps: notes in one place, tasks and a project board in another, plus a calendar, a dictation tool, and a meeting transcription app. Each keeps its own account and database, so an AI assistant can’t see across them. Noura puts all six in one folder on your computer, giving your notes, deadlines, transcripts, and AI the same files to work from.

> [!NOTE] To try Noura, follow [Install and Start](/docs/getting-started/quickstart/) to open your first folder. For details on the folder layout and `.noura/`, see [How Workspaces Work](/docs/getting-started/how-workspaces-work/).

## One folder, files you own

Every note, task, project, event, transcript, and chat sits on your computer as a plain file that stays readable outside Noura. You don’t need an account or an internet connection to work locally, and you can open, back up, version in Git, or edit those files in any other app.

A save only finishes once the updated bytes are written to disk. Local search indexes stay outside your workspace folder, so if you delete them, Noura rebuilds them from your files on the next open. Stable object IDs keep links working after moves and renames. The public [Workspace Format](/docs/reference/workspace-format/) covers the folder layout and rules in full.

## Built on plugins

Noura keeps a small core for files and the Markdown editor. Tasks, Projects, Calendar, Dictation, Meeting Transcription, and AI ship as optional, replaceable plugins under the same capability limits as community plugins.

You can change what’s turned on per folder in **Settings > Plugins** without touching a terminal. Turning a plugin on adds its views to the app and makes its tools available to AI under your approval rules. The active list is saved under `enabled_plugins` in `.noura/workspace.yaml`. New workspaces enable `calendar`, `dictation`, `projects`, `tasks`, and `transcription` by default, while `ai` stays off until you turn it on.

Permission approvals stay in your device’s app data folder, never inside the workspace itself, so someone else editing a synced folder can’t grant permissions on your computer. Turning a plugin off hides its views and stops its tools, and leaves its files on disk. See [Plugins Overview](/docs/plugins/overview/) to manage or install plugins, or [Build a Plugin](/docs/plugins/build/) to write one in TypeScript or Rust.

## Humans and AI in the same folder

Because your notes, tasks, projects, dates, and transcripts live in one folder, AI can read and act on them directly without you copying text between tabs. Turning on the **AI** plugin adds workspace chat and **Orbs** (AI routines stored as Markdown files with declared tools, an approval mode, and optional schedule or event triggers such as `transcription.finished`).

You can add API keys for any of the 303 text-capable providers bundled from `models.dev`, sign in with a ChatGPT Plus or Pro plan, or run local models offline through Ollama or an OpenAI-compatible server. API keys stay in your operating system’s credential store, never in workspace files, indexes, logs, or sync snapshots.

Noura’s kernel checks every tool call outside the plugin sandbox. Chats start in **Auto**, which runs reads and reversible edits and pauses for consequential actions. Switch to **Ask** if you want a prompt before every change. Taint tracking marks untrusted outputs from sources such as `web`, `member`, `plugin`, `mcp`, `command`, `download`, and `browser`, and pauses before outbound calls that include workspace text.

For external AI clients, Noura ships a built-in Model Context Protocol (MCP) server over stdio (`noura mcp` and `noura-mcp`). It exposes 7 kernel tools plus approved tools from enabled plugins for one workspace at a time. External MCP clients run without per-call prompts, so only connect apps you trust. See [AI Chat and Providers](/docs/guide/ai-chat/), [Orbs](/docs/guide/orbs/), and [MCP Server](/docs/guide/mcp-server/) for details.

## Optional encrypted sync

Local workspaces don’t need an account and have no workspace or file size limits. To sync across devices or work with other people, turn on end-to-end encrypted sync using Noura’s hosted service (`https://sync.noura.app`) or your own instance of the MIT-licensed sync server.

Devices encrypt every file before upload and hold all decryption keys. The server only stores ciphertext and routing metadata. Hosted plans allow unlimited devices per account, up to 4 members per workspace on Free, and up to 20 members on Standard and Plus. Self-hosting runs on SQLite or PostgreSQL with no hosted plan limits. Owners and admins can assign roles (Owner, Admin, Editor, Viewer), limit access to specific subfolders, and share expiring read-only note links. See [Encrypted Sync](/docs/guide/encrypted-sync/) and [Self-Hosting Overview](/docs/self-hosting/overview/).

## Where to go next

- [Install and Start](/docs/getting-started/quickstart/): download Noura, open a folder, and write your first note.
- [How Workspaces Work](/docs/getting-started/how-workspaces-work/): see what lives in `.noura/`, how IDs survive moves, and how Noura handles external edits.
- [Tasks](/docs/guide/tasks/), [Projects](/docs/guide/projects/), and [Calendar](/docs/guide/calendar/): work with tasks, project boards, and events in plain Markdown.
- [Encrypted Sync](/docs/guide/encrypted-sync/): compare hosted plans, set up devices, and manage recovery kits.
- [Build a Plugin](/docs/plugins/build/): write and test your own WebAssembly plugin.
