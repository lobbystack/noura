# Hear when your settings change

The `config-events` interface is one your plugin exports: Noura calls `configChanged(scope)` when the settings your plugin keeps through [`config`](config.md) change from outside it, as after your edit in another app or a change that sync brought from another device. Export it as `configEvents`, typed with `ConfigEventsExports` from `@nouraapp/plugin-types/0.1.0`. It needs no capability.

Noura doesn't call it for your plugin's own saves, and draws your views again afterwards. A plugin that reads its settings each time it draws needs no `configEvents`. Export it when your plugin keeps a copy of its settings, to read them again.

## Example

This plugin keeps a greeting from the workspace's settings in memory, and reads it again when the settings change. Its manifest declares `views`:

```toml
id = "example-config-events"
name = "Greeting"
version = "0.1.0"
interface-version = "0.1.0"
entry = "dist/plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "views"
```

```ts
import type {
	ConfigEventsExports,
	ViewExports,
} from '@nouraapp/plugin-types/0.1.0';
import { load, type Scope } from 'noura:plugin/config@0.1.0';
import type { Node } from 'noura:plugin/ui@0.1.0';

/** The greeting the workspace's settings hold, or the default. */
function read(): string {
	try {
		const settings = JSON.parse(load('workspace') ?? '{}') as { greeting?: unknown };
		return typeof settings.greeting === 'string' ? settings.greeting : 'Hello';
	} catch {
		return 'Hello';
	}
}

/** The greeting, read the first time the page draws. */
let greeting: string | undefined;

export const configEvents: ConfigEventsExports = {
	configChanged(scope: Scope) {
		if (scope === 'workspace') {
			greeting = read();
		}
	},
};

export const view: ViewExports = {
	pages: () => [{ id: 'greeting', title: 'Greeting' }],
	render: (): Node[] => [
		{
			id: 'root',
			kind: { tag: 'panel', val: 'Greeting' },
			children: new Uint32Array([1]),
		},
		{
			id: 'text',
			kind: { tag: 'text', val: `${(greeting ??= read())}!` },
			children: new Uint32Array(),
		},
	],
};
```

## Notes

- A plugin built before this interface existed exports none, and Noura tells it nothing.
- In the mock host, `host.changeSettings(scope, value)` changes the settings and calls `configChanged`.
