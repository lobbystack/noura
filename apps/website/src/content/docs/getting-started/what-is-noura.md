---
title: What is Noura
navLabel: What is Noura
description: Learn how Noura keeps notes, tasks, projects, calendar, voice, and AI in one ordinary folder you own, where everything is a plugin.
tab: getting-started
group: Start Here
order: 2
contentType: Conceptual
---

Noura is an open-source, MIT-licensed desktop workspace for humans and AI. Open any folder on your computer and start writing notes in Markdown right away. Closed-source, closed-format workspaces lock your personal second brain or company knowledge inside proprietary clouds and databases. Noura keeps all of it as plain Markdown files in one folder you own.

Everything beyond files and the editor is a plugin. Noura ships with eight built-in plugins: Tasks, Projects, Calendar, Graph, Dictation, Meeting Transcription, Chat, and Orbs. Toggle them per folder, install community plugins, or add custom ones so one app can grow to cover what you or your company need, such as Pomodoro timers, team chat, calls, CRMs, or internal tools. Every plugin stores its data as plain Markdown in the same folder.

Because everything is Markdown and AI reads and writes Markdown well, AI can manage your entire personal second brain or company directly in one folder. It can create and assign tasks, write and update documentation, organize projects, save things you want it to remember, and help build new plugins for your workspace.

> [!NOTE] To try Noura, follow [Install and Start](/docs/getting-started/quickstart/) to open your first folder. For details on the folder layout and `.noura/`, see [How Workspaces Work](/docs/getting-started/how-workspaces-work/).

## One folder, files you own

Your personal second brain or company workspace lives on disk as plain files that stay readable outside Noura. Every note, task, project, event, transcript, chat, and plugin record sits in the same folder. You don’t need an account or an internet connection to work locally, and you can back up, version in Git, or edit those files in any other app.

A save only finishes once the updated bytes are written to disk. Local search indexes stay outside your workspace folder, so if you delete them, Noura rebuilds them from your files on the next open. Stable object IDs keep links working after moves and renames. The public [Workspace Format](/docs/reference/workspace-format/) covers the folder layout and rules in full.

## Built on plugins

Noura keeps a small core for files and the Markdown editor. Everything else is a WebAssembly plugin under the same capability limits. Eight built-in plugins ship today: Tasks, Projects, Calendar, Graph, Dictation, Meeting Transcription, Chat, and Orbs. Each one is optional and replaceable per workspace.

Because every feature beyond files and the editor lives in plugins, Noura can expand to fit how you or your company work. Install community plugins, write your own in TypeScript or Rust, or ask an Orb to help build a new plugin for your workspace. Plugins can add Pomodoro timers, team chat, calls, CRMs, or custom internal tools. Every plugin stores its durable state as Markdown in the same folder.

You can change what’s turned on per folder in **Settings > Plugins** without touching a terminal. Turning a plugin on adds its views to the app and makes its tools available to AI under your approval rules. The active list is saved under `enabled_plugins` in `.noura/workspace.yaml`. New workspaces enable `calendar`, `dictation`, `graph`, `projects`, `tasks`, and `transcription` by default, while `chat` and `orbs` stay off until you turn them on.

Permission approvals stay in your device’s app data folder, never inside the workspace itself, so someone else editing a synced folder can’t grant permissions on your computer. Turning a plugin off hides its views and stops its tools, while leaving its files on disk. See [Plugins Overview](/docs/plugins/overview/) to manage or install plugins, or [Build a Plugin](/docs/plugins/build/) to create one in TypeScript or Rust.

## Humans and AI in the same folder

AI models read, edit, and write plain Markdown reliably. Because every note, task, project, document, transcript, and plugin in Noura stores its state as Markdown in a single folder, AI can manage your entire personal second brain or company workspace directly in that folder. In chat or through automated routines, AI can:

- Create, update, and assign tasks alongside your notes and meeting transcripts
- Write and update documentation and organize projects across folders
- Save facts, decisions, and preferences you want it to remember in plain Markdown files
- Help customize Noura by building new plugins for your workspace

The **Chat** plugin adds workspace chat, and the **Orbs** plugin adds Orbs. Orbs are AI routines stored as Markdown files with declared tools, an approval mode, and optional schedule or event triggers such as `transcription.finished`. Alongside running recurring routines across your folder, Orbs can help you build new plugins tailored to your workspace.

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
