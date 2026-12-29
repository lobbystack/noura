# Offer tools to AI assistants

The `tools` interface is what a plugin offers the AI assistants that reach Noura through MCP and the model in Noura's chats. Export it from `src/plugin.ts` as `tools`, typed `ToolsExports`. Noura calls it only when the manifest declares the `tools` capability. The tools of a plugin that Noura's AI built work only in Noura's chats and Orbs, not over MCP.

## Functions

- `tools()`: the tools the plugin offers. Each has a name of lowercase letters, digits, hyphens and underscores, unique within the plugin, a description for the assistant, a JSON Schema, as JSON text, that the arguments must match, and an optional `effect` that says what the tool does beyond answering.
- `callTool(name, args, key)`: run a tool with arguments, as JSON text, and the call's idempotency `key` when the tool declares `idempotency: 'key'`. Noura checks the arguments against the tool's schema before the plugin sees them. Return the answer, or throw a string that says why the tool failed. Both go back to the assistant.

## Say what each tool does

Each tool's `effect` decides when a run asks you before it calls the tool. Noura puts every call in one of three classes, and an Orb's approval mode picks which of them ask:

| `effect` | Class | Auto | Ask |
|---|---|---|---|
| `read`, for a tool you approved as read-only | Read | Runs | Runs |
| `change`, or `read` for a tool you didn't approve as read-only | Reversible change | Runs | Asks |
| `external` | Consequential | Asks | Asks |
| `spend` | Consequential | Asks | Asks |
| none | Consequential | Asks | Asks |

Use `change` for a tool that only changes the workspace through [`objects`](objects.md), since a run's undo can take those changes back. Use `external` for a tool that sends something past the workspace, such as a message, or does something a run's undo can't take back. Use `spend` for a tool that may charge a card or an account. An Orb with Full access runs every call without asking, except a `spend` call, which still asks.

The words on an approval come from Noura, never from the model: the manifest's `ask` words when the tool has them, or "Use File count: count_files" without them.

## Words Noura shows

A `tools` capability may give each of its tools `ask`, `doing` and `done` words in the manifest, as `words = { send_email = { ask = "Send an email to {to}", doing = "Sending an email", done = "Sent an email" } }` under that capability.

Each word is 1 to 60 characters on one line. Placeholders such as `{to}` fill from the call's top-level string arguments; a word whose placeholder is missing, or a tool without words, falls back to Noura's own words. A manifest with a word longer than 60 characters, a newline in a word, a tool name the tools don't have, or words on a capability other than `tools` is refused when the plugin installs.

Noura uses the same words on every surface: the approval sheet's action ("Send an email to anna@acme.co"), an Orb's chat rows and run steps ("Sending an email" while it runs, "Sent an email" once it ends), and Orbs Home's running rows. Without `doing` and `done`, Noura says "Using Mail: send email" and "Used Mail: send email". `ask` names the approval's action ("Send an email to anna@acme.co"), or "Use Mail: send email" without it.

## Idempotency

A tool that reaches outside the workspace declares `idempotency: 'key'` when its service or the tool itself can perform the effect once per key. Noura gives the tool each call's idempotency key, `BLAKE3(run ID, step, call ID)` as 64 hex digits, and the tool promises to perform the effect once for that key. A run that moves to another device after a keyed call started may run the call again with the same key; the effect still happens once.

A tool declares its promise with `idempotency: 'key'` in its definition, beside `effect`, and keeps the effect once for each key it receives. `idempotency: 'none'`, or leaving it out, marks the tool unkeyed.

The call passes the key to the service where it accepts one, such as an `Idempotency-Key` header, a message ID or a client request ID, and answers a repeated key with the first answer. Without `idempotency: 'key'`, or with `idempotency: 'none'`, Noura treats the tool as unkeyed: after a takeover, a call that started without a result tells the model "may have run", with the key, and asks again before running it.

## Read-only tools

List the tools that only read the workspace under `read-only` in the `tools` capability, and give them the `read` effect. The install dialog names them, and once you approve the plugin, a run calls them without asking in either mode. A tool that declares `read` without your approval counts as a change.

You approve each read-only tool like a network host, and you can turn one off under Permissions on the plugin's page in Settings > Plugins, after which it counts as a change. An update that adds a tool to the list waits for your approval, while one that removes a tool doesn't. Noura still checks each call a read-only tool makes against the capabilities you approved.

## Example

This plugin offers a tool that counts the files in a folder of the workspace. Its manifest declares `tools`, with `count_files` under `read-only`, and `workspace-read` to list the files:

```toml
id = "example-tools"
name = "File count"
version = "0.1.0"
interface-version = "0.1.0"
entry = "dist/plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "tools"
read-only = ["count_files"]

[[capabilities]]
name = "workspace-read"
```

The schema makes `folder` optional, so the tool counts the whole workspace when the assistant leaves it out. The tool declares the `read` effect:

```ts
import type { ToolsExports } from '@nouraapp/plugin-types/0.1.0';
import { listEntries } from 'noura:plugin/workspace@0.1.0';

export const tools: ToolsExports = {
	tools: () => [
		{
			name: 'count_files',
			description:
				'Counts the files in a folder of the workspace, or in the whole workspace.',
			inputSchema: JSON.stringify({
				type: 'object',
				properties: {
					folder: {
						type: 'string',
						description: 'A workspace-relative folder, such as Notes.',
					},
				},
			}),
			effect: 'read',
		},
	],

	callTool(name: string, args: string): string {
		if (name !== 'count_files') {
			throw `There's no tool ${name}.`;
		}
		const { folder } = JSON.parse(args) as { folder?: string };
		const files = listEntries().filter(
			(entry) =>
				entry.tag === 'ok' &&
				entry.val.kind === 'file' &&
				(!folder || entry.val.path.startsWith(`${folder}/`)),
		);
		return JSON.stringify({ files: files.length });
	},
};
```

## Notes

- A plugin's tools appear to assistants while the plugin is on in the open workspace.
- The model in Noura's chats doesn't get your tools' schemas with each request. It searches for a tool by the words in its name and description, then reads its schema, so say in the description what the tool does and to what.
- An Orb calls a tool only when its file lists the tool, as `<plugin>__<tool>`, or all of your plugin's, as `<plugin>__*`.
- A tool that changes files writes objects of the plugin's own types through [`objects`](objects.md), as any other call does.
