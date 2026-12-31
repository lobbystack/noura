# Write a Noura plugin in TypeScript

A Noura plugin adds pages, object types, commands, Inbox sections, a Settings page or AI tools to a workspace. It runs as a WebAssembly component in a sandbox, and it reaches files and the network only through the capabilities its manifest declares and you approve. Noura's AI can also [build one for you](../architecture/plugin-runtime.md#plugins-the-ai-builds). This guide takes you from a new project to a release archive with the TypeScript author kit.

To write a plugin in Rust instead, see [Write a Noura plugin in Rust](rust.md).

The kit is four npm packages:

- `@nouraapp/create-plugin`: the `create-noura-plugin` command, which writes a new project.
- `@nouraapp/plugin-cli`: the `noura-plugin` command, which builds, rebuilds on save and packages a plugin.
- `@nouraapp/plugin-types`: the TypeScript types of Noura's plugin interface, generated from its WIT.
- `@nouraapp/mock-host`: a mock of Noura that runs a built plugin in your tests.

The kit needs Node 22.20 or a later 22 release, 24.12 or a later 24 release, or 26 or later. CI tests it on Node 24.

## Start a plugin

1. Write a new project. The folder's name is the plugin's ID: lowercase letters, digits and hyphens, starting with a letter.

   ```sh
   npx @nouraapp/create-plugin word-count
   ```

2. Install the kit and start dev mode:

   ```sh
   cd word-count
   npm install
   npm run dev
   ```

3. In Noura, open Settings > Plugins, choose Install from folder and pick the `word-count` folder. Noura lists the capabilities the plugin asks for before it runs any of its code. Approve them, and the plugin's page appears in the rail.

The project holds:

- `plugin.toml`: the manifest.
- `src/plugin.ts`: the plugin, a page that counts the files in your workspace and the times you press its button.
- `test/plugin.test.ts`: its test, which runs the built plugin against the mock host.
- `package.json`, `tsconfig.json` and `vitest.config.ts`, which set up the kit, TypeScript and Vitest.

## Declare what the plugin needs

`plugin.toml` names the plugin and lists its capabilities:

```toml
id = "word-count"
name = "Word count"
version = "0.1.0"
interface-version = "0.1.0"
entry = "dist/plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "workspace-read"

[[capabilities]]
name = "views"
```

- `id`: lowercase letters, digits and hyphens, starting with a letter, up to 64 characters.
- `icon`: optional, the icon the plugin's pages show in the rail and in menus: `book`, `calculator`, `chart`, `clock`, `done`, `folder`, `heart`, `image`, `link`, `moon`, `note`, `person`, `star` or `sun`. Without one, the rail shows the first letter of the page's title. Noura 0.7.2 and earlier refuse a manifest that names an icon.
- `version`: the plugin's semantic version.
- `interface-version`: the version of Noura's plugin interface, `noura:plugin`, that the plugin is built against. The build reads the interface of this version.
- `entry`: the path the build writes the component to. It ends in `.wasm` and sits inside the plugin's folder but outside `src`, such as `dist/plugin.wasm`. The build won't replace a file there that isn't a component.
- `platforms`: `desktop`, and `mobile` once a mobile Noura exists.

Each `[[capabilities]]` table asks for one capability:

| Capability | Lets the plugin | Interfaces |
| --- | --- | --- |
| `workspace-read` | Read the workspace's files, folders and objects | [`workspace`](interfaces/workspace.md), [`links`](interfaces/links.md) |
| `object-types` | Add its own object types with a properties panel, and create, change, move and delete their objects | [`object-types`](interfaces/object-types.md), [`objects`](interfaces/objects.md) |
| `views` | Add pages to the rail, and open pages and objects in answer to something you did | [`view`](interfaces/view.md), [`navigation`](interfaces/navigation.md), [`graph`](interfaces/graph.md), [`calendar-changes`](interfaces/calendar-changes.md) |
| `network` with `hosts` | Send HTTPS requests to the hosts it lists | [`network`](interfaces/network.md) |
| `commands`, optionally with `targets` | Offer commands to the palette and other plugins, and run the commands its targets name | [`commands`](interfaces/commands.md), [`command-calls`](interfaces/command-calls.md) |
| `inbox-sections` | Add sections to the Inbox | [`inbox`](interfaces/inbox.md) |
| `settings` | Add a page to Settings | [`settings`](interfaces/settings.md) |
| `tools`, optionally with `read-only` and `words` | Offer tools to AI assistants, name the ones that only read the workspace, declare which perform their effect once per idempotency key, and give the words Noura shows for each call | [`tools`](interfaces/tools.md) |
| `ai` | Chat with the AI providers you set up, keep the chats in the workspace, complete one-off prompts, and reach the workspace's Orbs | [`ai`](interfaces/ai.md) |
| `speech` | Record the microphone and the system audio, and turn speech into text on this device, with an indicator and sounds | [`speech`](interfaces/speech.md), [`recording-signals`](interfaces/recording-signals.md), [`kernel-events`](interfaces/kernel-events.md) |
| `global-shortcuts` with `shortcuts` | Answer the keyboard shortcuts it lists in any app | [`global-shortcuts`](interfaces/global-shortcuts.md), [`kernel-events`](interfaces/kernel-events.md) |
| `paste` | Paste text into the app you're typing in, and copy text | [`paste`](interfaces/paste.md) |
| `menu-bar-items` | Add items to Noura's menu bar or tray menu | [`menu-bar`](interfaces/menu-bar.md), [`kernel-events`](interfaces/kernel-events.md) |
| `notifications` | Show notifications with actions in the system's notification center, at once or up to a day ahead | [`notifications`](interfaces/notifications.md), [`kernel-events`](interfaces/kernel-events.md) |
| `reminders` | Schedule reminders for dated objects and handle their notification actions | [`reminders`](interfaces/reminders.md) |
| `events` with `events` | Tell Noura when the events it lists happen, so Orbs can act on them | [`events`](interfaces/events.md) |

A `tools` capability can give each tool its `ask`, `doing` and `done` words under `words`, for example `words = { send = { ask = "Send an email to {to}", doing = "Sending an email", done = "Sent an email" } }`. Each word is 1 to 60 characters on one line; `{field}` fills from the call's arguments. Noura shows `ask` on the approval, `doing` while the step runs and `done` once it ends, and falls back to `Use Plugin: tool` and `Using Plugin: tool` / `Used Plugin: tool` without them. See [Offer tools to AI assistants](interfaces/tools.md#words-noura-shows).

A call the manifest doesn't cover fails with `capability-not-declared`, naming the capability, and Noura runs nothing for it. The [`clock`](interfaces/clock.md), [`errors`](interfaces/errors.md), which says why a call failed, [`buttons`](interfaces/buttons.md), which gives your buttons their icons, [`controls`](interfaces/controls.md), which shapes chips, popovers and list icons, and [`config`](interfaces/config.md), which keeps your plugin's own settings, need no capability. You approve each capability, network host, command target and read-only tool on each device, and you can revoke any of them in Settings > Plugins. An update that asks for more waits for your approval.

## Write the plugin

`src/plugin.ts` imports what it calls from the modules `noura:plugin/<interface>@0.1.0`, and exports an object for each interface it offers Noura: `view`, `objectTypes`, `commands`, `inbox`, `settings`, `tools`, `kernelEvents`, `configEvents` and `calendarChanges`, typed with `@nouraapp/plugin-types/0.1.0`. Each function is optional, since the build fills in one that returns nothing:

```ts
import type { ViewExports } from '@nouraapp/plugin-types/0.1.0';
import type { Node } from 'noura:plugin/ui@0.1.0';

export const view: ViewExports = {
	pages: () => [{ id: 'hello', title: 'Hello' }],
	render: (): Node[] => [
		{
			id: 'root',
			kind: { tag: 'text', val: 'Hello from a plugin.' },
			children: new Uint32Array(),
		},
	],
};
```

Each interface has a page with an example that CI builds and runs in Noura:

- Imports: [`workspace`](interfaces/workspace.md), [`objects`](interfaces/objects.md), [`network`](interfaces/network.md), [`command-calls`](interfaces/command-calls.md), [`clock`](interfaces/clock.md), [`errors`](interfaces/errors.md), [`buttons`](interfaces/buttons.md), [`controls`](interfaces/controls.md), [`links`](interfaces/links.md), [`graph`](interfaces/graph.md), [`config`](interfaces/config.md), [`navigation`](interfaces/navigation.md) and [`ai`](interfaces/ai.md).
- Exports: [`view`](interfaces/view.md), [`object-types`](interfaces/object-types.md), [`commands`](interfaces/commands.md), [`inbox`](interfaces/inbox.md), [`settings`](interfaces/settings.md), [`tools`](interfaces/tools.md), [`config-events`](interfaces/config-events.md), [`calendar-changes`](interfaces/calendar-changes.md) and [`reminders`](interfaces/reminders.md).
- Types: [`ui`](interfaces/ui.md), the nodes and events of views, and [`types`](interfaces/types.md), the errors calls throw.

The [interface reference](reference/noura-plugin-0.1.3.md) lists every type and function, from the WIT's own comments.

A plugin runs with limits:

- Each call may run for 1 second of the plugin's own work. Time spent waiting for the network or another plugin doesn't count, up to 2 minutes in all.
- A plugin may hold 256 MB of memory.
- A plugin has no file system, sockets or console. What it writes to `console` goes nowhere, and reading the time other than through `clock` fails the call.

A call that runs past a limit or throws fails on its own, and Noura starts the plugin again for its next call. A plugin that fails three times within a minute stops until you choose Try again in Settings > Plugins.

## Rebuild on save

`npm run dev` runs `noura-plugin dev`. It builds `src/plugin.ts` into the component that `entry` names, then builds again each time you save a file in `src` or `plugin.toml`. Noura watches the folder you installed from and reloads the plugin after each build, keeping its open pages. A build that fails prints why and leaves the last good component in place.

A new build that asks for a capability or names a read-only tool you haven't approved waits in Settings > Plugins until you approve it.

If a change doesn't show up with kit 0.1.0:

- **No new `Built` line in the terminal**: save the file again.
- **A new `Built` line, but the page still shows the old build**: quit Noura and open it again.

## Test it against the mock host

`npm test` builds the plugin and runs its tests with Vitest. A test starts the mock host on the built plugin, gives it a workspace and drives it as Noura does:

```ts
import { createMockHost } from '@nouraapp/mock-host';
import { expect, test } from 'vitest';

test('the page counts the files', async () => {
	const host = await createMockHost({ files: { 'Plan.md': 'plan' } });
	expect(await host.texts('main')).toContain('Your workspace holds 1 file.');
	await host.press('main', 'press');
	await host.close();
});
```

The mock host implements every interface of `noura:plugin` from the same WIT the plugin builds against, and refuses each call the manifest doesn't declare with the error Noura gives. Its options fill in what it can't reach:

- `files`: the workspace's files, by path. A Markdown file with an `id` and a `type` in its frontmatter is an object, and `workspace` reads it as Noura does. The `objects` interface sees only the objects the plugin writes, and `readFile` gives their files with the frontmatter Noura writes.
- `clock`: what `now()` reads.
- `fetch`: answers to the requests that pass the manifest's hosts.
- `commands`: other plugins' commands, by `plugin/command`.
- `providers`: the AI providers that `ai` lists.
- `settings`: the plugin's saved settings, by scope, that `config` loads.

`buttonIcons` holds the icon the plugin last gave each button, by node ID. `graphs` holds the picture it last drew in each panel, the same way.

The host's methods drive each export:

- Pages: `pages`, `view`, `texts`, `sidebar`, `rows`, `send`, `press`, `changeable` and `changeEntry`.
- Commands: `commands`, `runCommand`, as the palette runs one, and `callCommand`, as another plugin calls one.
- The Inbox and Settings: `inboxSections`, `inboxSection`, `sendInbox`, `settingsPage`, `settings` and `sendSettings`.
- Tools: `tools` and `callTool`.
- Object types: `objectTypes`, `panel` and `sendPanel`.
- Kernel events: `kernelEvent`, as a shortcut, a menu bar item or the microphone sends one. `host.pastes`, `host.copies` and `host.menuEntries` show what the plugin pasted, copied and put in the menu bar.
- Settings: `savedSettings` reads what the plugin saved through `config`, and `changeSettings` changes it as another app would.

`host.objects()` lists the objects the plugin wrote, and `host.openings` what it asked Noura to open. Without its capability, a listing method such as `pages` returns nothing, since Noura never asks, and the other methods throw a `CapabilityError` that names the capability.

The mock host doesn't check views against Noura's drawing rules or properties against their schemas, and it doesn't fill in a schema's defaults. It asks no AI provider, so an `ai` run streams until the plugin stops it, and it has no microphone or speech model. Run the plugin in Noura for those.

## Package it for release

`npm run package` runs `noura-plugin package`. It builds the plugin, then writes its release archive next to the component, `dist/<id>-<version>.noura-plugin.zip` for the template.

The release archive is a zip file that holds:

- `plugin.toml` at its root.
- The component, at the path the manifest's `entry` names.

To publish the plugin, attach the archive to a release on GitHub. In Noura, you paste the release's address under Install from GitHub in Settings > Plugins. Noura downloads the one file of the release whose name ends in `.noura-plugin.zip`, up to 10 MB, and lists what the plugin asks for before it installs anything.

Noura reads only those two files and installs nothing from an archive that holds a link, a path that leaves the plugin's folder or two entries with one path. It compiles the component itself on each device, and refuses a component compiled elsewhere, so the archive holds no compiled code.

## Interface versions

The interface's version is part of every module name, such as `noura:plugin/workspace@0.1.2`, and the manifest's `interface-version` names it. A plugin built against an older version keeps running when you update Noura, with no rebuild, and the kit keeps building it. `@nouraapp/plugin-types` keeps the types of each version too. Import your plugin's export types from `@nouraapp/plugin-types/<version>`, the version its manifest names, and a kit update leaves them as they were.

| Version | First in | Adds |
|---|---|---|
| `0.1.3` | Noura 0.9.0 | `controls`, `reminders` |
| `0.1.2` | Noura 0.8.2 | `calendar-changes` |
| `0.1.1` | Noura 0.8.0 | `today` and `redraw-after` in `clock`, `notify-after` in `notifications`, `errors`, `buttons`, `links`, `graph`, `recording-signals`, `revision`, `resolve-typed-link` and `restricted-folder` in `workspace`, `links-from` in `navigation`, more of `ai` |
| `0.1.0` | Noura 0.7.2 and earlier | |

A plugin needs a Noura that runs its interface version. An earlier Noura refuses to install it, so name the oldest version that has what you call. Noura also refuses a plugin that was built against a newer version than its `interface-version` says.

### What a 0.1.x version may change

A new 0.1.x version may add:

- An interface that plugins import.
- A function or a type in an interface that plugins import.
- A new interface that plugins may export.

It never changes or removes a function or a type that an earlier version has. That rules out adding a field to a record, a case to a variant or enum, or a function to an interface that plugins export, since a plugin already built lacks it. Declare a new type or interface instead. A change that can't follow this rule needs version 0.2.0.

Two tests in CI hold Noura to this. One compares the interface with the frozen copy of each earlier version. The other installs plugins built against each earlier version, draws their pages, calls their tools and updates them.
