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

## Start with the desktop app

Follow these pages to install Noura, see how your folder stays portable, and learn the default keyboard shortcuts.

- [Install and start](/docs/getting-started/quickstart/): download the installer for macOS, Windows, or Linux, open a folder, and write your first note.
- [How workspaces work](/docs/getting-started/how-workspaces-work/): learn what lives in `.noura/`, what stays on your device, and how Noura handles moves and external edits.
- [Keyboard shortcuts](/docs/getting-started/keyboard-shortcuts/): check every default key combination across macOS, Windows, and Linux.

## Daily workspace guides

Use these guides when you write notes, organize files, manage plugins, work with AI, record speech, or sync across devices.

- [Notes and Markdown](/docs/guide/notes-and-markdown/): format text in the live preview editor, add links and embeds, use callouts, and resolve edit conflicts.
- [Search and files](/docs/guide/search-and-files/): search by file name or full text, filter results, ignore folders, and inspect PDFs and images.
- [Tasks, projects, and calendar](/docs/guide/tasks-projects-calendar/): track work, organize project folders, and view dated items in Calendar.
- [Plugins](/docs/plugins/overview/): enable, disable, install, and configure WebAssembly plugins per workspace.
- [AI and Orbs](/docs/guide/ai-and-orbs/): connect providers, approve tool calls, and run scheduled or post-meeting Orbs.
- [Dictation and transcription](/docs/guide/dictation-and-transcription/): type with your voice and turn meeting audio into Markdown transcripts.
- [Encrypted sync](/docs/guide/encrypted-sync/): synchronize workspaces with end-to-end encryption and invite other members.
- [Troubleshooting](/docs/guide/troubleshooting/): fix common file, sync, indexing, plugin, and launch issues.

## Core and plugins at a glance

Files, search, the Markdown editor, and the PDF and image viewers always run in Noura’s Rust core. Every other workflow ships as an optional WebAssembly plugin that runs inside the same capability boundary as third-party plugins.

| Layer | Features | Default in new workspaces |
| --- | --- | --- |
| Rust core | File tree, full-text and name search, live Markdown editor, PDF viewer, image viewer, **Settings**, **Inbox** | Always on |
| Built-in plugins | Tasks, Projects, Calendar, Dictation, Transcription | Enabled |
| AI plugin | AI chat, provider settings, Orbs | Off until you turn it on in `Settings > Plugins` |

## Self-hosting and developer docs

Run your own sync server, inspect the file format specification, or build plugins and external tool integrations.

- [Self-hosting overview](/docs/self-hosting/overview/): run the MIT-licensed sync server for your own devices or team.
- [Self-hosting configuration](/docs/self-hosting/configuration/): review environment variables, storage options, and deployment checks.
- [Plugins overview](/docs/plugins/overview/): learn how Noura’s sandboxed plugins work and how permissions are managed.
- [Build a plugin](/docs/plugins/build/): create, test, and package a WebAssembly plugin in TypeScript or Rust.
- [Capabilities and interfaces](/docs/plugins/capabilities-and-interfaces/): see the permissions plugins declare and the host APIs they call.
- [MCP server](/docs/developers/mcp-server/): connect external AI tools through the Model Context Protocol.
- [Workspace format](/docs/developers/workspace-format/): read the canonical manifest, frontmatter, link, and settings rules.
- [Architecture and security](/docs/developers/architecture-and-security/): understand Noura’s trust boundaries, sandboxes, and storage invariants.
