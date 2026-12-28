---
title: Capabilities and Interfaces
navLabel: Capabilities & Interfaces
description: Reference for plugin capabilities, runtime limits, WIT interfaces, tool effects, and approval rules.
tab: plugins
group: Plugins
order: 3
contentType: Reference
---

Every Noura plugin declares its permissions as `[[capabilities]]` tables inside `plugin.toml`. Users approve each capability, network host, command target, and read-only tool on every device before any plugin code runs, and `crates/plugin-host` checks those grants on every import and export call. The `buttons`, `clock`, `config`, `config-events`, `errors`, `locale`, `types`, and `ui` interfaces need no capability.

## Capability reference

Add one `[[capabilities]]` entry per capability your plugin calls or exports. Calls missing a declared or approved grant fail with `capability-not-declared`.

| Capability | Extra manifest fields | Grants | Interfaces |
| --- | --- | --- | --- |
| `workspace-read` | none | Read files, folders, and managed objects. | `workspace`, `links` |
| `object-types` | none | Register custom object types with properties panels and manage their files. | `object-types`, `objects` |
| `views` | none | Add rail pages and open pages or objects after user actions. | `view`, `navigation`, `graph` |
| `network` | `hosts` | Send HTTPS requests to approved hosts. | `network` |
| `commands` | optional `targets` | Offer palette commands and call other plugins’ listed commands. | `commands`, `command-calls` |
| `inbox-sections` | none | Add sections through the `inbox` interface. | `inbox` |
| `settings` | none | Add a page under **Settings > Plugins**. | `settings` |
| `tools` | optional `read-only`, `words` | Expose tools to Noura’s AI chats and connected MCP clients. | `tools` |
| `ai` | none | Chat through configured providers, complete one-off prompts, and manage Orbs. | `ai` |
| `speech` | none | Capture microphone or system audio and transcribe speech locally. | `speech`, `recording-signals`, `kernel-events` |
| `global-shortcuts` | `shortcuts` | Respond to listed global shortcuts in any app. | `global-shortcuts`, `kernel-events` |
| `paste` | none | Paste text into the active app and copy text to the clipboard. | `paste` |
| `menu-bar-items` | none | Add items to the menu bar or system tray menu. | `menu-bar`, `kernel-events` |
| `notifications` | none | Show OS notifications with interactive actions. | `notifications`, `kernel-events` |
| `events` | `events` | Emit named events that trigger matching Orbs. | `events` |

## Imports, exports, and type interfaces

Each interface in `noura:plugin@0.1.1` has a reference page and a CI-checked example in the repository.

### Host imports

Plugins call these modules to read state or invoke kernel services:

- [ai](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/ai.md): configured AI providers, workspace chats, one-off prompts, and Orbs.
- [buttons](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/buttons.md): give your plugin’s buttons their icons and its pickers a flag or a dot (no capability required).
- [clock](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/clock.md): current instant and device time zone (no capability required).
- [command-calls](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/command-calls.md): invoke commands exported by other plugins.
- [config](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/config.md): load and save plugin-scoped YAML settings (no capability required).
- [errors](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/errors.md): tell Noura why a call failed (no capability required).
- [events](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/events.md): emit declared events for Orb triggers.
- [global-shortcuts](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/global-shortcuts.md): register system-wide keyboard shortcuts.
- [graph](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/graph.md): fill a page with dots and the lines between them.
- [links](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/links.md): list the workspace’s files and the links between them.
- [locale](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/locale.md): the language Noura is showing (no capability required).
- [menu-bar](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/menu-bar.md): add menu bar or tray items.
- [navigation](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/navigation.md): open pages, objects, and Settings after user actions (`trashObject` also needs `object-types`).
- [network](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/network.md): HTTPS requests to approved hosts (no local or private addresses, up to 3 redirects to approved hosts).
- [notifications](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/notifications.md): show OS notifications with actions.
- [objects](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/objects.md): create, read, update, move, and delete objects belonging to your registered types.
- [paste](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/paste.md): paste text into the focused app or copy to the clipboard.
- [recording-signals](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/recording-signals.md): show the recording indicator and play its sounds.
- [speech](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/speech.md): record audio and run local speech-to-text models.
- [workspace](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/workspace.md): read workspace files, folders, and objects.

### Plugin exports

Plugins export these objects so Noura can render UI or invoke callbacks:

- [calendar-changes](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/calendar-changes.md): entries of a calendar grid that you move or resize (needs `views`).
- [commands](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/commands.md): palette commands and cross-plugin actions.
- [config-events](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/config-events.md): external setting change notifications (no capability required).
- [inbox](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/inbox.md): sections declared by plugins with the `inbox-sections` capability.
- [kernel-events](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/kernel-events.md): shortcuts, menu bar clicks, notification actions, and microphone events.
- [object-types](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/object-types.md): object schemas and properties panels.
- [settings](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/settings.md): the plugin’s page under **Settings > Plugins**.
- [tools](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/tools.md): AI and MCP tools validated against JSON Schema.
- [view](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/view.md): rail pages and sidebar sections.

### Shared types

Import data structures from these interfaces without declaring a capability:

- [types](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/types.md): structured `error` values returned by refused or failed calls.
- [ui](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/ui.md): view node trees and UI interaction events.

Browse the full generated WIT specification in [docs/plugins/reference/noura-plugin-0.1.1.md](https://github.com/lobbystack/noura/blob/main/docs/plugins/reference/noura-plugin-0.1.1.md).

## Tool effects, words, and idempotency

Each tool declares an `effect` that determines when an AI run asks for confirmation in Auto or Ask first. An Orb with Full access skips prompts for every effect except `spend`.

| Effect                              | Approval class    | Auto | Ask first |
| ----------------------------------- | ----------------- | ---- | --------- |
| `read` (approved under `read-only`) | Read              | Runs | Runs      |
| `change` (or unapproved `read`)     | Reversible change | Runs | Asks      |
| `external`                          | Consequential     | Asks | Asks      |
| `spend`                             | Consequential     | Asks | Asks      |
| omitted                             | Consequential     | Asks | Asks      |

Under `[[capabilities]]` for `tools`, you can also declare display text in `words` with `ask`, `doing`, and `done` lines (1 to 60 characters, single line, optional `{field}` placeholders from top-level string arguments). Noura refuses manifests with longer lines, newlines, unknown tool names, or `words` attached to any other capability.

For external actions that support safe retries, set `idempotency: 'key'` on the tool definition. Noura supplies a 64-hex BLAKE3 key derived from the run ID, step, and call ID so a resumed call runs its effect once. Without `idempotency: 'key'`, a run interrupted after starting tells the model the call may have run and asks before retrying.

## Sandbox limits and errors

Every plugin call runs on its own thread under strict runtime limits.

- Execution time: `1s` of plugin CPU work per call, and `120s` total including host or network waits.
- Memory: `256 MiB` maximum per plugin instance.
- UI trees: at most 10,000 nodes and 64 nesting levels per render pass.
- Isolation: WASI imports trap, so plugins have no direct filesystem, socket, or clock access outside `noura:plugin`.
- Protected paths: `objects` can’t write under `.noura`, `.git`, `node_modules`, or `target`, and can’t write `orb`, `orb-run`, `chat`, or `chat-message` files.
- Failure recovery: a trapping or timed-out call resets the plugin store; three failures within a minute stop the plugin until the user clicks **Try again** in **Settings > Plugins**.

## Plugin settings and interface versioning

Store plugin settings through `config` rather than creating files among user notes. Workspace settings live at `.noura/settings/<plugin-id>.yaml` and sync with the workspace; device settings live at `plugin-settings/<plugin-id>.yaml` in app data and never leave the device. Each file is capped at `1 MiB`, sorts keys deterministically, and uses revision-checked atomic writes so concurrent edits fail with `settings-changed` instead of silently overwriting each other.

The interface version appears in every module name, such as `noura:plugin/workspace@0.1.1`, and matches `interface-version` in `plugin.toml`. Noura 0.8.0 adds `0.1.1`, Noura 0.8.2 adds `0.1.2`, and both still run plugins built against earlier versions. Future interface releases keep older versions running too.

To understand how Noura manages plugins and permissions, read [Plugins Overview](/docs/plugins/overview/). To build your first plugin in TypeScript or Rust, follow [Build a Plugin](/docs/plugins/build/).
