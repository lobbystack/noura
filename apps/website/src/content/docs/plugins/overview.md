---
title: Plugins Overview
navLabel: Overview
description: How Noura’s sandboxed WebAssembly plugins work, how to manage built-in and third-party plugins, and how per-device permissions apply.
tab: plugins
group: Plugins
order: 1
contentType: Conceptual
---

Noura keeps files and the Markdown editor in a small Rust core. Everything else is a WebAssembly plugin on the same capability boundary. The eight built-in plugins (Tasks, Projects, Calendar, Graph, Dictation, Meeting Transcription, Chat, and Orbs) are what ship out of the box today, and every one is optional and replaceable per workspace.

Because every feature beyond files and the editor is a plugin, one app can expand to cover whatever you or your company need. Community and custom plugins can add Pomodoro timers, team chat, calls, CRMs, or internal company tools. Every plugin stores its durable state as plain Markdown in the same folder. You can write plugins yourself in TypeScript or Rust, or use [Orbs](/docs/guide/orbs/) to help build new plugins for your workspace.

## How the plugin system works

When you turn a plugin on, it can add desktop views for you and approval-checked tools for AI chats in that workspace. Built-in and third-party plugins compile to WebAssembly components and run inside Wasmtime without direct access to your filesystem, OS credentials, or network. You choose which plugins each workspace enables, review every requested capability before third-party code runs, and revoke grants at any time in **Settings > Plugins**.

Plugins use declared `noura:plugin` interfaces to add:

- Pages and sidebar sections in the navigation rail and sidebar
- Custom object types with validated frontmatter schemas and properties panels
- Palette commands and cross-plugin command calls
- Settings pages under **Settings > Plugins**
- Tools exposed to Noura’s AI chats and connected MCP clients
- Speech capture and local transcription through the kernel speech service
- Global keyboard shortcuts, menu bar or tray items, and OS notifications
- Named events that trigger matching Orbs

## Built-in plugins

Noura ships eight signed first-party plugins compiled against the same `noura:plugin` interface as community plugins. Because they ship with the desktop binary, Noura installs them at launch with their declared capabilities approved, and it keeps any grant you later revoke turned off. New workspaces start with `tasks` and `calendar` on. The other six stay off until you turn them on, either when you create the workspace or in **Settings > Plugins**.

| Plugin | What it adds |
| --- | --- |
| **Chat** | AI chat, provider connections, web search, and skills |
| **Orbs** | AI agents that run on request, on a schedule, or after an event |
| **Tasks** | Task views, properties panel, and AI/MCP task tools |
| **Projects** | Project boards, lists, folder file tabs, and AI/MCP project tools |
| **Calendar** | Month, week, and day views, calendars, and events |
| **Graph** | A page with every file as a dot and every link as a line |
| **Dictation** | Local voice-to-text, global shortcut, custom words, and paste settings |
| **Transcription** | Mic and system audio meeting capture, transcripts, and summaries |

Every plugin’s settings live on its own page inside **Settings > Plugins**. Select any row in the list to open its settings, permissions, version details, and uninstall controls.

## Enable or disable plugins per workspace

Enabled plugins are listed in `.noura/workspace.yaml` under `enabled_plugins`. That manifest stays local to your computer rather than syncing through Noura Sync, though a folder copied or versioned in Git keeps its list.

1. Open **Settings > Plugins**.
2. Flip the switch next to any installed plugin.

When you open a workspace, Noura stops plugins from the previous workspace and starts only those listed in `enabled_plugins` that are installed on your computer. If a workspace lists a plugin you haven’t installed on this device, it appears in **Settings > Plugins** labeled **Not installed on this computer** and runs no code.

## Ask the AI for a plugin

Describe the tool you want in **Chat**, or to an Orb that can run code and use `install_plugin`. Noura writes the plugin, compiles it on your computer and installs it, and its page appears in the rail.

In **Auto**, a plugin you ask for in Chat or in a message to an Orb installs without a question, and so do its updates. The chat then says what it can do, such as “Reads your notes. Connects to api.sunrise-sunset.org.” Text hidden in a web page or file that the AI reads while it builds could shape the plugin, and Noura tells you what the plugin can reach only after it installs. To decide first, choose **Ask first**, which asks before each new plugin and update. **Full access** never asks. In every mode, Noura first starts the plugin once without permissions to check it, so its code runs before you’re asked but can’t read or change anything.

When a schedule or an event starts an Orb, Auto asks before it installs or updates a plugin that wants to connect to a website, use your AI providers and Orbs, record audio, paste into other apps, or run commands of plugins other than Tasks and Projects. It also asks before a plugin takes over files you already have and, in a synced workspace with private folders, before one that would both read and write files.

The line in the chat that says Noura added or updated the plugin opens its page. **Undo run** removes a plugin the run added and brings back the version it updated.

Plugins made this way carry a **Built by AI** badge beside the version in **Settings > Plugins**, where you can revoke a permission, turn the plugin off or uninstall it. A link on the plugin’s page shows its full address before it opens, unless you allowed that site. The plugin runs only on the computer that built it, and AI apps you connect over MCP can’t use its tools.

## Install a third-party plugin

You can install plugins from a local build folder during development or from a GitHub release URL.

### Install from a folder

1. Open **Settings > Plugins**.
2. Click **Install from folder…** and pick the directory containing `plugin.toml` and the `.wasm` component.
3. Review every requested capability in the install dialog, then click **Install** (focus starts on **Cancel**).

Folder installs run in development mode. Whenever you rebuild the component in that folder, Noura reloads it automatically.

### Install from GitHub

1. Open **Settings > Plugins**.
2. Paste the release URL (such as `https://github.com/owner/plugin/releases/tag/v1.0.0`) into the **Release address** field.
3. Click **Install from GitHub…** and wait for the download to finish. Noura downloads one `.noura-plugin.zip` asset up to `10 MiB`.
4. Read the unreviewed-plugin warning and inspect each requested capability before clicking **Install**.

> [!WARNING] Noura doesn’t review third-party plugins hosted on GitHub. Install a release only if you trust its author, and pay close attention to `network` hosts and `tools` listed under **Run without asking**.

## Review, revoke, and update permissions

Capability approvals live in your device’s app data folder, never inside the synced workspace. Another member can’t grant a plugin permission on your computer by editing a workspace file.

Open a plugin’s page under **Settings > Plugins** to manage its grants.

**Permissions** lists every approved capability, network host, command target, and read-only tool. Click **Revoke** beside any row to withdraw that grant immediately. **Revoked permissions** lists withdrawn grants with an **Allow** button to restore them later.

For GitHub releases, click **Check for updates** under **Pending update** or **Update available**. If a newer release asks for no new capabilities, click **Install version…**. If it adds capabilities or marks a new tool read-only, Noura pauses and shows **Allow and install** alongside **Keep version…**.

A read-only tool runs during chat without prompting only when you approved it in **Permissions**. If a plugin crashes or hits a timeout three times within a minute, Noura stops it until you click **Try again** on its page or restart the app.

## Sandbox boundaries and data storage

Each plugin runs on its own thread inside Wasmtime with `256 MiB` of memory, `1s` of plugin CPU work per call, and `120s` total call wall time, so a broken plugin can’t freeze the window or reach your filesystem directly.

WASI imports trap, so plugins reach files, speech, AI, shortcuts, and the network only through approved `noura:plugin` host calls. API keys and sync credentials stay in your operating system credential store and never cross into a plugin. Plugins also can’t write under `.noura`, `.git`, `node_modules`, or `target`.

Durable plugin objects live as Markdown files in your workspace. Plugin settings use Noura’s scoped config API. Workspace settings save to `.noura/settings/<plugin-id>.yaml` and sync with the workspace; device settings save to `plugin-settings/<plugin-id>.yaml` in your local app data folder and never sync.

## Uninstall a plugin

Uninstalling removes a plugin’s compiled component and device approvals while leaving your workspace’s `enabled_plugins` entry and Markdown files intact. A plugin built by AI also leaves `enabled_plugins`, since no other computer has it.

1. Open **Settings > Plugins** and select the plugin.
2. Click **Uninstall**, then confirm in the dialog.

## Next steps

- Follow [Build a Plugin](/docs/plugins/build/) to create, test, and package a plugin in TypeScript or Rust.
- Read [Capabilities and Interfaces](/docs/plugins/capabilities-and-interfaces/) for the full list of capabilities, WIT interfaces, tool effects, and limits.
- Configure built-in plugins in [AI Chat and Providers](/docs/guide/ai-chat/), [Orbs](/docs/guide/orbs/), [Dictation](/docs/guide/dictation/), and [Meeting Transcription](/docs/guide/meeting-transcription/).
