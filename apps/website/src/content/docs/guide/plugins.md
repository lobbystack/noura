---
title: Managing Plugins
navLabel: Plugins
description: Enable built-in plugins per workspace, install custom WebAssembly plugins from a folder or GitHub, and review or revoke permissions.
tab: guide
group: Planning & Workflows
order: 4
contentType: How-to
---

Every built-in workflow in Noura beyond plain files and the Markdown editor runs as a WebAssembly plugin inside Wasmtime. You control which plugins each workspace enables, inspect every capability before third-party code runs, and revoke permissions at any time from **Settings > Plugins**.

## Built-in plugins

Noura ships six signed first-party plugins compiled against the same `noura:plugin` interface as community plugins. Because they ship with the desktop binary, Noura installs them at launch with their declared capabilities approved, while honoring any grant you later revoke.

| Plugin | What it adds | Where settings live |
| --- | --- | --- |
| **AI** | AI chat, Orbs, provider connections, web search, and skills | **Settings > Plugins > AI** |
| **Tasks** | Task views, Inbox **Due today**, properties panel, and AI/MCP task tools | None (stored in task files) |
| **Projects** | Project boards, lists, folder file tabs, and AI/MCP project tools | None (stored in project files) |
| **Calendar** | Month, week, and day views, calendars, events, and **Next 7 days** | None (stored in calendar/event files) |
| **Dictation** | Local voice-to-text, global shortcut, custom words, and paste settings | **Settings > Plugins > Dictation** |
| **Transcription** | Mic and system audio meeting capture, transcripts, and summaries | **Settings > Plugins > Transcription** |

Every plugin’s settings live on its own page inside **Settings > Plugins**. Click any row in the list to open its settings, permissions, version details, and uninstall controls.

## Turn plugins on or off

Enabled plugins are listed in `.noura/workspace.yaml` under `enabled_plugins`, which syncs with the workspace across devices.

1. Open **Settings > Plugins**.
2. Flip the switch next to any installed plugin.

When you open a workspace, Noura stops plugins from the previous workspace and starts only those listed in `enabled_plugins` that are installed and approved on your computer. If a synced workspace enables a plugin you haven’t installed on this device, the plugin appears in **Settings > Plugins** labeled **Not installed on this computer** and runs no code.

## Install a third-party plugin

You can install plugins either from a local build folder while developing or from a GitHub release URL.

### Install from a folder

1. Open **Settings > Plugins**.
2. Click **Install from folder…** and pick the directory containing `plugin.toml` and the `.wasm` component.
3. Review every requested capability in the install dialog, then click **Install** (focus starts on **Cancel**).

Folder installs run in development mode. Whenever you rebuild the component in that folder, Noura reloads it automatically.

### Install from GitHub

1. Open **Settings > Plugins**.
2. Paste the release URL (such as `https://github.com/owner/plugin/releases/tag/v1.0.0`) into the **Release address** field.
3. Click **Install from GitHub…** and wait for the download to finish.
4. Read the unreviewed-plugin warning and inspect each requested capability before clicking **Install**.

> [!WARNING] Noura doesn’t review third-party plugins hosted on GitHub. Install a release only if you trust its author, and pay close attention to `network` hosts and `tools` listed under **Run without asking**.

## Review, revoke, and update permissions

Capability approvals live in your device’s app data folder, never inside the synced workspace. Another member can’t grant a plugin permission on your computer by editing a workspace file.

Open a plugin’s page under **Settings > Plugins** to manage its grants:

- **Permissions**: Lists every approved capability, network host, command target, and read-only tool. Click **Revoke** beside any row to withdraw that grant immediately.
- **Revoked permissions**: Lists withdrawn grants with an **Allow** button to restore them later.
- **Pending update / Update available**: For GitHub releases, click **Check for updates**. If a newer release asks for no new capabilities, click **Install version…**. If it adds capabilities or marks a new tool read-only, Noura pauses and shows **Allow and install** alongside **Keep version…**.

A read-only tool runs during chat without prompting only when you approved it in **Permissions**. If a plugin crashes or hits a timeout three times in a short window, Noura stops it until you click **Try again** on its page or restart the app.

## Sandbox boundaries and data storage

Each plugin runs on its own thread inside Wasmtime with strict runtime limits, so a broken plugin can’t freeze the window or reach your filesystem directly.

- **Memory and time**: 256 MiB of memory per plugin, 1s of plugin CPU work per call, and 120s total call wall time.
- **No direct OS access**: WASI imports trap. Plugins reach files, speech, AI, shortcuts, and the network only through approved `noura:plugin` host calls.
- **No secret access**: API keys and sync credentials stay in your operating system credential store and never cross into a plugin.
- **Protected folders**: Plugins can’t write under `.noura`, `.git`, `node_modules`, or `target`.

Durable plugin objects live as Markdown files in your workspace. Plugin settings use Noura’s scoped config API: workspace settings save to `.noura/settings/<plugin-id>.yaml` (and sync), while device settings save to `plugin-settings/<plugin-id>.yaml` in your local app data folder (and never sync).

## Uninstall a plugin

Uninstalling removes a plugin’s compiled component and device approvals while leaving your workspace’s `enabled_plugins` entry and Markdown files intact.

1. Open **Settings > Plugins** and select the plugin.
2. Click **Uninstall**, then confirm in the dialog.

## Next steps

Use these guides to build custom components, inspect permissions, or configure built-in plugins.

- Build your first plugin in [Plugin Quickstart](/docs/developers/plugins-quickstart/) or [Build Plugins in Rust](/docs/developers/plugins-rust/).
- Review all 15 capabilities in [Capabilities and Interfaces](/docs/developers/capabilities-and-interfaces/).
- Configure built-in workflows in [AI Chat and Orbs](/docs/guide/ai-and-orbs/) and [Dictation and Meeting Transcription](/docs/guide/dictation-and-transcription/).
