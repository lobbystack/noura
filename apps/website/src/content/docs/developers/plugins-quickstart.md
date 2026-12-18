---
title: Build a TypeScript Plugin
navLabel: TypeScript Quickstart
description: Create, test, reload, and package a sandboxed WebAssembly plugin using the TypeScript author kit.
tab: developers
group: Plugins
order: 1
contentType: Tutorial
---

Noura plugins add pages, object types, commands, Inbox sections, Settings pages, and AI tools to a workspace. Each plugin compiles to a WebAssembly component inside a Wasmtime sandbox and accesses workspace data or the network only through capabilities you declare and approve per device. This tutorial takes you from a fresh clone of the repository to a tested, packaged plugin.

## Prerequisites and packages

The TypeScript author kit lives in `sdk/typescript` and requires Node `22.20` or later in the 22 line, `24.12` or later in the 24 line, or Node `26` or later. CI tests the kit on Node 24.

- `@noura/create-plugin` scaffolds a new plugin project with `create-noura-plugin`.
- `@noura/plugin-cli` builds, watches, and packages plugins with `noura-plugin`.
- `@noura/plugin-types` exports TypeScript types generated directly from the WIT contract.
- `@noura/mock-host` runs your built component inside automated tests.

> [!NOTE] The `@noura` packages aren’t published to npm yet. Run the kit from a clone of the repository, or pack the workspace tarballs with `npm pack --workspaces`.

## Create a project from the repository

Build the kit once, then scaffold a plugin directory outside the repository. The folder name becomes the plugin ID (lowercase letters, digits, and hyphens, starting with a letter).

```sh
git clone https://github.com/lobbystack/noura
cd noura/sdk/typescript
npm ci
npm run build
node packages/create-plugin/dist/cli.js ~/word-count
```

To install the kit packages directly into your plugin directory instead, run `npm pack --workspaces` inside `sdk/typescript` and install the four generated `.tgz` files with `npm install`.

The template contains `plugin.toml`, `src/plugin.ts`, `test/plugin.test.ts`, `package.json`, `tsconfig.json`, and `vitest.config.ts`.

## Configure plugin.toml

The manifest names your plugin, pins the `noura:plugin` interface version, points to the output component, and lists requested capabilities.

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

Keep `entry` ending in `.wasm`, inside the plugin folder, and outside `src/`. The build refuses to overwrite a file at `entry` that isn’t already a WebAssembly component.

## Implement a view

Import functions from `noura:plugin/<interface>@0.1.0` and export typed objects from `@noura/plugin-types/0.1.0`. Every function on an exported interface is optional; the build supplies no-op defaults for anything you omit.

```ts
import type { ViewExports } from '@noura/plugin-types/0.1.0';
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

## Test with the mock host

The mock host implements every `noura:plugin` interface from the same WIT file that builds your plugin and rejects undeclared capabilities with the same error Noura raises.

```ts
import { createMockHost } from '@noura/mock-host';
import { expect, test } from 'vitest';

test('counts files in the workspace', async () => {
	const host = await createMockHost({ files: { 'Plan.md': 'plan' } });
	expect(await host.texts('main')).toContain('Your workspace holds 1 file.');
	await host.press('main', 'press');
	await host.close();
});
```

Configure `files`, `clock`, `fetch`, `commands`, `providers`, and `settings` in `createMockHost` options to simulate host inputs. Note that the mock host doesn’t validate UI drawing rules or schema defaults, doesn’t call real AI providers, and has no microphone or speech model. Test those behaviors inside Noura.

## Install and reload in Noura

Start dev mode so every save under `src/` or `plugin.toml` rebuilds `dist/plugin.wasm`:

```sh
node packages/plugin-cli/dist/cli.js dev ~/word-count
```

Open **Settings > Plugins** in Noura, choose **Install from folder**, and select `~/word-count`. Noura displays every requested capability before executing any plugin code. After you approve them, the plugin’s page appears in the rail and reloads automatically after each build while keeping open pages intact. If a new build adds a capability or read-only tool, it waits in **Settings > Plugins** until you approve the change.

## Package for release

Run `noura-plugin package` (or `npm run package` in a packed project) to build and emit `dist/your_plugin_id-0.1.0.noura-plugin.zip`. The archive holds `plugin.toml` at its root and the component at the path named by `entry`.

Attach that archive to a GitHub release so users can paste the release URL under **Install from GitHub** in **Settings > Plugins**. Noura downloads one `.noura-plugin.zip` asset up to `10 MB`, rejects archives containing symlinks, traversal paths, or duplicate entries, and compiles the WebAssembly component locally on each device.

Continue with [Capabilities and Interfaces](/docs/developers/capabilities-and-interfaces/), or switch to Rust in [Build a Rust Plugin](/docs/developers/plugins-rust/). The complete TypeScript guide sits in [docs/plugins/README.md](https://github.com/lobbystack/noura/blob/main/docs/plugins/README.md).
