---
title: Noura documentation
navLabel: Overview
description: Install Noura, organize a plain-file workspace, turn on plugins, sync across devices, and extend the app.
tab: getting-started
group: Overview
order: 1
contentType: Landing
---

Noura is the open, MIT-licensed desktop workspace for humans and AI. Keep your personal second brain or company knowledge as plain Markdown files in one folder you own. Because everything is Markdown, AI can manage that folder directly to create and assign tasks, write documentation, organize projects, and save what you want it to remember.

Everything beyond files and the editor is a plugin. Noura ships with seven built-in plugins for Tasks, Projects, Calendar, Graph, Dictation, Meeting Transcription, and AI, and grows through community, custom, or Orb-built plugins for tools such as Pomodoro timers, team chat, calls, or CRMs.

## Get Started

Start here to install Noura and see how a workspace folder works.

- [What is Noura](/docs/getting-started/what-is-noura/): how one plain-Markdown folder, a small Rust core, WebAssembly plugins, Markdown-native AI, and encrypted sync form an open brain for your life or company.
- [Install and start](/docs/getting-started/quickstart/): download Noura for macOS, Windows, or Linux, open a folder, and write your first note.
- [How workspaces work](/docs/getting-started/how-workspaces-work/): what lives in `.noura/`, what stays on your device, and how Noura handles moves and external edits.

## Using Noura

Guides for notes, files, planning, voice, AI, Orbs, MCP, sync, and sharing.

- [Notes and Markdown](/docs/guide/notes-and-markdown/): format text in the live preview editor, add links and embeds, use callouts, and resolve edit conflicts.
- [Files and search](/docs/guide/files-and-search/): search by file name or full text, filter results, ignore folders, and view PDFs and images.
- [Keyboard shortcuts](/docs/guide/keyboard-shortcuts/): default key combinations for macOS, Windows, and Linux.
- [Graph](/docs/guide/graph/): see how your files link, search the map, and choose which kinds of file show.
- [Tasks](/docs/guide/tasks/): capture tasks, filter views, edit details and subtasks, and see the task file format.
- [Projects](/docs/guide/projects/): group existing tasks and files into boards, lists, and project folders.
- [Calendar](/docs/guide/calendar/): manage calendars and events and see dated tasks by month, week, or day.
- [Dictation](/docs/guide/dictation/): download local speech models and dictate into Noura or any desktop app offline.
- [Meeting transcription](/docs/guide/meeting-transcription/): record microphone and system audio locally and save transcripts and summaries as Markdown files.
- [AI chat and providers](/docs/guide/ai-chat/): connect cloud providers, ChatGPT Plus or Pro, or Ollama to chat with your workspace.
- [Orbs](/docs/guide/orbs/): define scheduled or event-driven AI routines in Markdown to manage tasks, docs, memory, and new plugins under signed grants and Rule of Two protections.
- [MCP server](/docs/guide/mcp-server/): connect external AI tools over stdio with the Model Context Protocol.
- [Encrypted sync](/docs/guide/encrypted-sync/): sync workspaces with end-to-end encryption, compare hosted plans, and manage recovery kits.
- [Sharing and permissions](/docs/guide/sharing-and-permissions/): invite members, assign roles, restrict subfolders, and share expiring read-only note links.

## Core and plugins at a glance

Files, search, the Markdown editor, and the PDF and image viewers always run in Noura’s Rust core. Everything else ships as an optional WebAssembly plugin under the same capability limits as third-party plugins.

| Layer | Features | Default in new workspaces |
| --- | --- | --- |
| Rust core | File tree, full-text and name search, live Markdown editor, PDF viewer, image viewer, **Settings** | Always on |
| Built-in plugins | Tasks, Projects, Calendar, Graph, Dictation, Transcription | Enabled |
| AI plugin | AI chat, provider settings, Orbs | Off until you turn it on in `Settings > Plugins` |

## Plugins, self-hosting, and reference

Build WebAssembly plugins, run your own sync server, or check the format specs and troubleshooting guide.

- [Plugins overview](/docs/plugins/overview/): how built-in, community, and custom WebAssembly plugins expand Noura in Markdown, and how per-device permissions work.
- [Build a plugin](/docs/plugins/build/): write, test, and package a WebAssembly plugin in TypeScript or Rust, or use Orbs to help customize plugins for your workspace.
- [Capabilities and interfaces](/docs/plugins/capabilities-and-interfaces/): the permissions plugins declare and the host APIs they call.
- [Self-hosting overview](/docs/self-hosting/overview/): run the MIT-licensed sync server for your devices or team.
- [Server configuration](/docs/self-hosting/configuration/): environment variables, storage options, and deployment checks.
- [Workspace format](/docs/reference/workspace-format/): manifest, frontmatter, link, and settings rules.
- [Architecture and security](/docs/reference/architecture-and-security/): trust boundaries, sandboxes, and storage rules.
- [Troubleshooting](/docs/reference/troubleshooting/): fix common file, sync, indexing, plugin, speech, AI, and launch problems.
