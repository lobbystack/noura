---
title: Noura documentation
navLabel: Overview
description: Learn how to install Noura, organize a plain-file workspace, turn on plugins, sync across devices, and extend the app.
tab: getting-started
group: Overview
order: 1
contentType: Landing
---

Noura is an open-source, local-first desktop workspace. It keeps your notes, tasks, projects, calendar events, transcripts, and chats as ordinary files in one folder. Start with the Markdown editor, then turn on the plugins you want for each workspace.

## Get Started

Follow these pages to install Noura and see how your folder stays portable.

- [What is Noura](/docs/getting-started/what-is-noura/): see how plain files, a small Rust core, WebAssembly plugins, AI, and encrypted sync fit together.
- [Install and start](/docs/getting-started/quickstart/): download the installer for macOS, Windows, or Linux, open a folder, and write your first note.
- [How workspaces work](/docs/getting-started/how-workspaces-work/): learn what lives in `.noura/`, what stays on your device, and how Noura handles moves and external edits.

## Using Noura

Use these guides for notes, files, planning, voice, AI, Orbs, MCP, sync, and collaboration.

- [Notes and Markdown](/docs/guide/notes-and-markdown/): format text in the live preview editor, add links and embeds, use callouts, and resolve edit conflicts.
- [Files and search](/docs/guide/files-and-search/): search by file name or full text, filter results, ignore folders, and inspect PDFs and images.
- [Keyboard shortcuts](/docs/guide/keyboard-shortcuts/): check every default key combination across macOS, Windows, and Linux.
- [Tasks](/docs/guide/tasks/): capture tasks, filter views, edit details and subtasks, and inspect the task file format.
- [Projects](/docs/guide/projects/): group existing tasks and supporting files into boards, lists, and project folders.
- [Calendar](/docs/guide/calendar/): manage calendars and events and display dated tasks across month, week, and day views.
- [Dictation](/docs/guide/dictation/): download local speech models and dictate into Noura or any desktop app offline.
- [Meeting transcription](/docs/guide/meeting-transcription/): record microphone and system audio locally and save transcripts and summaries as Markdown files.
- [AI chat and providers](/docs/guide/ai-chat/): connect cloud providers, ChatGPT Plus or Pro, or Ollama and chat with your workspace.
- [Orbs](/docs/guide/orbs/): define scheduled or event-driven AI routines in Markdown with signed grants and Rule of Two protections.
- [MCP server](/docs/guide/mcp-server/): connect external AI tools through the Model Context Protocol over stdio.
- [Encrypted sync](/docs/guide/encrypted-sync/): synchronize workspaces with end-to-end encryption, compare hosted plans, and manage recovery kits.
- [Sharing and permissions](/docs/guide/sharing-and-permissions/): invite members, assign roles, restrict subfolders, and share expiring read-only note links.

## Core and plugins at a glance

Files, search, the Markdown editor, and the PDF and image viewers always run in Noura’s Rust core. Every other workflow ships as an optional WebAssembly plugin that runs inside the same capability boundary as third-party plugins.

| Layer | Features | Default in new workspaces |
| --- | --- | --- |
| Rust core | File tree, full-text and name search, live Markdown editor, PDF viewer, image viewer, **Settings**, **Inbox** | Always on |
| Built-in plugins | Tasks, Projects, Calendar, Dictation, Transcription | Enabled |
| AI plugin | AI chat, provider settings, Orbs | Off until you turn it on in `Settings > Plugins` |

## Plugins, self-hosting, and reference

Extend Noura with WebAssembly plugins, deploy your own sync server, or inspect specifications and troubleshooting steps.

- [Plugins overview](/docs/plugins/overview/): learn how Noura’s sandboxed plugins work and how permissions are managed.
- [Build a plugin](/docs/plugins/build/): create, test, and package a WebAssembly plugin in TypeScript or Rust.
- [Capabilities and interfaces](/docs/plugins/capabilities-and-interfaces/): see the permissions plugins declare and the host APIs they call.
- [Self-hosting overview](/docs/self-hosting/overview/): run the MIT-licensed sync server for your own devices or team.
- [Server configuration](/docs/self-hosting/configuration/): review environment variables, storage options, and deployment checks.
- [Workspace format](/docs/reference/workspace-format/): read the canonical manifest, frontmatter, link, and settings rules.
- [Architecture and security](/docs/reference/architecture-and-security/): understand Noura’s trust boundaries, sandboxes, and storage invariants.
- [Troubleshooting](/docs/reference/troubleshooting/): fix common file, sync, indexing, plugin, speech, AI, and launch issues.
