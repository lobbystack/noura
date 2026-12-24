# MCP servers and plugin tools (Code Mode)

Noura connects to Model Context Protocol (MCP) servers on demand without dumping tool schemas into the prompt. The tools of the user's plugins work the same way, as the built-in server `plugins`.

## Where configuration lives

- You add, change and remove servers in Settings > Plugins > Chat or Orbs, under Connected tools (MCP). No model tool, plugin or MCP client can.
- Server definitions live in the device-local file `<app_data>/ai/mcp-servers.json`.
- API keys, bearer headers, and sign-in tokens live only in the operating system keychain under `mcp-secret/<server>/<key>`. Never put tokens in workspace files, SQLite, logs, or prompts.
- Custom Orbs declare which servers they may call in their `connectors` list (for example `connectors: [github]`). An empty list allows no MCP servers. Plain Chat can see every enabled server.

Example server entries:

```json
[
  {
    "id": "github",
    "transport": "streamable_http",
    "url": "https://api.githubcopilot.com/mcp/",
    "header_keys": ["Authorization"],
    "deny_tools": ["delete_*"]
  },
  {
    "id": "local-db",
    "transport": "stdio",
    "command": "uvx",
    "args": ["mcp-server-sqlite", "--db-path", "data.db"],
    "env_keys": ["DB_READ_TOKEN"],
    "timeout_ms": 30000
  }
]
```

Fields:

- `id`: lowercase letters, digits, and hyphens (matches `orb.connectors`).
- `transport`: `stdio` (desktop only) or `streamable_http` (desktop and mobile).
- `env_keys` / `header_keys`: keychain key names, never secret values. A `${NAME}` in `url` or `args` stands in for a key the same way.
- `oauth`: the keychain name of the tokens from a sign-in in the browser. Settings writes it.
- `disabled`: set `true` to hide a server without removing it.
- `timeout_ms`: per-connect and per-call timeout in milliseconds (default `30000`).
- `allow_tools` / `deny_tools`: optional `*` / `?` globs. Empty `allow_tools` allows all tools except those matching `deny_tools`. Deny always wins.

## Plugin tools

The server `plugins` holds the tools of every plugin that is on, named `<plugin>__<tool>`, such as `tasks__create`. It needs no setup, and no other server can take its ID.

- Plain Chat can use all of them, including those of a plugin it installed earlier in the same chat.
- An Orb can use the ones its `tools` list names, such as `tasks__create` or `tasks__*`. `'*'` covers only Noura's own tools, and `connectors` doesn't apply.
- Each call follows the plugin's own approval rules, and Undo takes back the workspace files it changed.

## Calling tools from `bash` (desktop)

<!-- sh -->
When the run may use an MCP server or a plugin tool, `bash` provides `noura-mcp` on `PATH` and sets `NOURA_MCP_URL` to a per-command loopback bridge. Keychain tokens never enter the sandbox or child environment.

```sh
noura-mcp servers
noura-mcp search "issue"
noura-mcp describe github create_issue
noura-mcp call github create_issue '{"repo":"acme/app","title":"Fix bug"}'
noura-mcp call plugins tasks__create '{"title":"Call the bank"}'
```

Pipe large JSON results through `python3` or `jq` in `bash` to keep only the lines you need.

Call a plugin tool as the whole command, as above. When the run asks before changes, the user then answers one question, about the tool. A command that does more asks about the command too.
<!-- powershell -->
When the run may use an MCP server or a plugin tool, `bash` gets `noura-mcp`, a Python script, and sets `NOURA_MCP_URL` to a per-command loopback bridge. Keychain tokens never enter the sandbox or child environment.

```powershell
$mcp = "$env:NOURA_SCRATCH/.noura-bin/noura-mcp"
python3 $mcp servers
python3 $mcp search "issue"
python3 $mcp describe github create_issue
python3 $mcp call github create_issue '{\"repo\":\"acme/app\",\"title\":\"Fix bug\"}'
python3 $mcp call plugins tasks__create '{\"title\":\"Call the bank\"}'
```

Write each `"` in the JSON as `\"`: Windows PowerShell drops plain ones. Pipe large JSON results through `ConvertFrom-Json` to keep only the lines you need.
<!-- end -->

A command works on its own copy of the workspace, so it sees the files a plugin tool changed only from the next command on.

## Calling tools without `bash` (mobile or `code: false` Orbs)

When `bash` is unavailable and the run may use an MCP server or a plugin tool, Noura offers two compact tools:

- `mcp_search`: search tool signatures by `query` (or pass `server` and `describe` to inspect one tool's full schema).
- `mcp_call`: call one tool with `server`, `tool`, and `arguments`.

Calls enforce the server allowlist, tool globs, and Noura's approval gate, and mark the run as tainted with `mcp`, or `plugin` for a plugin tool, after returning data.
