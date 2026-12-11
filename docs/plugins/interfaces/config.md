# Keep your plugin's settings

The `config` interface loads and saves your plugin's own settings, one JSON object per scope. Import it from `noura:plugin/config@0.1.0`. It needs no capability, and it reaches your plugin's settings only. Your plugin never names a path: Noura picks the file.

- `workspace`: the workspace's settings, which Noura keeps in `.noura/settings/<plugin-id>.yaml`. They sync with the workspace, so your other devices and the workspace's other members see them.
- `device`: this device's settings, which Noura keeps in its app data folder. They never leave the device, and they stay the same in every workspace you open on it. Use them for a choice that belongs to the computer, such as how a global shortcut behaves.

Anyone who can change the workspace's files can change its settings, a member through sync included. Keep nothing there that grants access.

## Functions

- `load(scope)`: the settings in `scope` as JSON text, or `undefined` when nothing is saved there.
- `save(scope, json)`: replaces the settings in `scope` with `json`, a JSON object, and returns once they're on disk.

Both throw a `ConfigError`:

- `settings-changed`: the settings changed since your plugin last loaded or saved them, as after your edit in another app or a change from another device. Noura wrote nothing. Load them again, make your change and save. A plugin that saves without loading first replaces whatever is there.
- `settings-invalid`, with what's wrong: the file holds no YAML mapping Noura can read, as after an edit gone wrong, or the JSON you saved isn't an object. Noura never replaces such a file by itself.
- `too-large`: the settings would pass 1 MB.
- `failed`, with a message for you: Noura couldn't read or write them.

## Example

This plugin adds a page that counts your visits in each scope and saves the counts. Its manifest declares `views`:

```toml
id = "example-config"
name = "Visits"
version = "0.1.0"
interface-version = "0.1.0"
entry = "dist/plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "views"
```

`visit` loads the settings, keeps the keys it doesn't know, and saves the new count:

```ts
import type { ViewExports } from '@noura/plugin-types/0.1.0';
import { load, save, type Scope } from 'noura:plugin/config@0.1.0';
import type { Event, Node } from 'noura:plugin/ui@0.1.0';

/** The settings in `scope`, or none when they're missing or unreadable. */
function settings(scope: Scope): Record<string, unknown> {
	try {
		const json = load(scope);
		return json === undefined ? {} : (JSON.parse(json) as Record<string, unknown>);
	} catch {
		return {};
	}
}

/** Add one to the count in `scope`, on the settings as they are now. */
function visit(scope: Scope): void {
	const current = settings(scope);
	const visits = typeof current.visits === 'number' ? current.visits : 0;
	save(scope, JSON.stringify({ ...current, visits: visits + 1 }));
}

export const view: ViewExports = {
	pages: () => [{ id: 'visits', title: 'Visits' }],
	render(): Node[] {
		const count = (scope: Scope) => Number(settings(scope).visits ?? 0);
		return [
			{
				id: 'root',
				kind: { tag: 'panel', val: 'Visits' },
				children: new Uint32Array([1, 2, 3, 4]),
			},
			{
				id: 'workspace',
				kind: { tag: 'text', val: `This workspace: ${count('workspace')}` },
				children: new Uint32Array(),
			},
			{
				id: 'device',
				kind: { tag: 'text', val: `This device: ${count('device')}` },
				children: new Uint32Array(),
			},
			{
				id: 'visit-workspace',
				kind: { tag: 'button', val: 'Visit workspace' },
				children: new Uint32Array(),
			},
			{
				id: 'visit-device',
				kind: { tag: 'button', val: 'Visit device' },
				children: new Uint32Array(),
			},
		];
	},
	handleEvent(_page: string, event: Event) {
		if (event.tag === 'pressed' && event.val === 'visit-workspace') {
			visit('workspace');
		} else if (event.tag === 'pressed' && event.val === 'visit-device') {
			visit('device');
		}
	},
};
```

## Notes

- Noura writes the settings as YAML, with the keys sorted, so you can read and edit the file. A value your plugin can't read should count as its default.
- When the workspace's settings change from outside your plugin, Noura tells it through [`config-events`](config-events.md).
- Pass `settings` to `createMockHost` to start a test with saved settings. `host.savedSettings(scope)` reads them, and `host.changeSettings(scope, value)` changes them as another app would.
