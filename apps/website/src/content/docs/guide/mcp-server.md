---
title: MCP Server
navLabel: MCP Server
description: Connect external desktop AI clients to a Noura workspace over stdio using the built-in Model Context Protocol server.
tab: guide
group: AI & Orbs
order: 11
contentType: How-to
---

Noura ships a built-in Model Context Protocol (MCP) server over stdio for one workspace at a time. The desktop binary (`noura mcp`) and the standalone `noura-mcp` binary share the same implementation in `crates/mcp-server`, exposing 7 kernel tools plus every enabled plugin’s approved tools. Every write uses `app-core` and writes durably to disk before the tool responds.

## Command and flags

Pass the target workspace directory with `--workspace`, and optionally override the device profile directory with `--app-data`.

```sh
noura mcp --workspace /path/to/your_workspace
noura-mcp --workspace /path/to/your_workspace --app-data /path/to/your_app_data
```

Stdout carries MCP protocol frames exclusively; warnings, errors, and `RUST_LOG` diagnostics (defaulting to `warn`) go to stderr so clients capture them in their logs.

Check the binary path you point clients at:

- macOS: move Noura into `/Applications` before configuring an MCP client. Launching from a downloaded disk image triggers `AppTranslocation`, whose temporary path changes on every launch.
- Linux: if you run an AppImage, point the client at the `.AppImage` file itself rather than the temporary `/tmp/.mount_...` path. Package installs use `/usr/bin/noura`.
- Windows: point the client at your installed `noura.exe` path.

## Configure an MCP client

Open **Settings > External tools** in Noura to copy a prefilled configuration for your installed executable and run **Test connection**. The probe launches the command exactly as an MCP client does and reports the server name and version.

For clients such as Claude Desktop or Cursor that read a `mcpServers` JSON map, add an entry like this:

```json
{
	"mcpServers": {
		"noura": {
			"command": "/Applications/Noura.app/Contents/MacOS/noura",
			"args": ["mcp", "--workspace", "/path/to/your_workspace"]
		}
	}
}
```

## Kernel tools

The server registers these 7 kernel tools immediately, even before enabled plugins finish starting.

| Tool | Parameters | Read-only hint | Behavior |
| --- | --- | --- | --- |
| `workspace.search` | `query`, optional `type`, `folder`, `tag` | No | Searches notes and files; every term matches as plain text, with partial prefix matching. |
| `workspace.read` | `id` or `path` | No | Reads a note, task, project, or Markdown file with properties, body, and `revision`. |
| `notes.create` | `title`, optional `body`, `folder` | No | Creates a new Markdown note whose filename derives from `title` (must be unused there). |
| `notes.update` | `id`, `expected_revision`, optional `title`, `body`, `properties` | No | Updates title, body, or properties (`null` removes a key) if the file still matches `expected_revision`. |
| `links.backlinks` | `id` or `path` | Yes | Lists notes linking to a file, with surrounding context (`before`, `highlight`, `after`) or property name. |
| `links.outgoing` | `id` or `path` | Yes | Lists links inside a note in order, including unresolved targets. |
| `links.unlinked` | `id` or `path` | Yes | Lists up to 200 notes mentioning a file’s title or aliases without linking, plus a `complete` flag. |

Always pass either `id` or `path` to `workspace.read` and the three `links.*` tools. Passing neither or both returns `id_or_path_required`.

## Plugin tools

Tools exported by enabled plugins appear under `<plugin_id>.<tool_name>`, such as `tasks.list`, using each plugin’s JSON Schema and this device’s approved capabilities. Tools of a plugin built by AI work only in Noura, so the server leaves them out. The server replies to MCP `initialize` before plugin workers finish loading, so kernel tools respond immediately while the first `list_tools` call or plugin tool invocation waits for plugins to start.

If a plugin declares a tool whose full name matches a kernel tool, the kernel tool wins and the plugin tool is skipped. When a plugin is disabled or uninstalled after startup, calling its tool returns `plugin_disabled` or `plugin_not_installed`, removes its tools from the router, and sends `notifications/tools/list_changed` to the client.

## Revisions, errors, and safety

`notes.update` checks `expected_revision` (the BLAKE3 hash returned by `workspace.read`). If another app edited the note first, the update fails instead of overwriting those changes.

> [!WARNING] Connecting an external MCP client grants that app permission to read and modify the workspace immediately without per-call confirmation prompts. Connect only apps you trust.

MCP writes follow the same path rules as the desktop app and refuse `.noura`, traversal paths, symlinks in mutation targets, and reserved filenames such as `AGENTS.md`. Errors return JSON with stable `code` and `message` fields, including `tool_stopped` if a worker exits before answering.

Learn how plugin tools declare schemas and effects in [Capabilities and Interfaces](/docs/plugins/capabilities-and-interfaces/), and review the security boundary in [Architecture and Security](/docs/reference/architecture-and-security/).
