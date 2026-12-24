# MCP servers (Code Mode)

Noura connects to Model Context Protocol (MCP) servers on demand without dumping tool schemas into the prompt.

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

## Calling MCP from `bash` (desktop)

<!-- sh -->
When at least one allowed MCP server is enabled, `bash` provides `noura-mcp` on `PATH` and sets `NOURA_MCP_URL` to a per-command loopback bridge. Keychain tokens never enter the sandbox or child environment.

```sh
noura-mcp servers
noura-mcp search "issue"
noura-mcp describe github create_issue
noura-mcp call github create_issue '{"repo":"acme/app","title":"Fix bug"}'
```

Pipe large JSON results through `python3` or `jq` in `bash` to keep only the lines you need.
<!-- powershell -->
When at least one allowed MCP server is enabled, `bash` gets `noura-mcp`, a Python script, and sets `NOURA_MCP_URL` to a per-command loopback bridge. Keychain tokens never enter the sandbox or child environment.

```powershell
$mcp = "$env:NOURA_SCRATCH/.noura-bin/noura-mcp"
python3 $mcp servers
python3 $mcp search "issue"
python3 $mcp describe github create_issue
python3 $mcp call github create_issue '{\"repo\":\"acme/app\",\"title\":\"Fix bug\"}'
```

Write each `"` in the JSON as `\"`: Windows PowerShell drops plain ones. Pipe large JSON results through `ConvertFrom-Json` to keep only the lines you need.
<!-- end -->

## Calling MCP without `bash` (mobile or `code: false` Orbs)

When `bash` is unavailable and at least one allowed MCP server is enabled, Noura offers two compact tools:

- `mcp_search`: search tool signatures by `query` (or pass `server` and `describe` to inspect one tool's full schema).
- `mcp_call`: call one tool with `server`, `tool`, and `arguments`.

Calls enforce the server allowlist, tool globs, and Noura's approval gate, and mark the run as tainted with `mcp` after returning data.
