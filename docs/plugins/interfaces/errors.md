# Say why a call failed

The `errors` interface tells Noura why the plugin's current call is about to fail. Import it from `noura:plugin/errors@0.1.1`. It needs no capability.

A plugin that throws or panics leaves only a WebAssembly backtrace behind. With `report`, the page shows the plugin's own words where its view would be.

## Functions

- `report(message)`: keeps `message` until the call ends. If the call then fails, Noura shows the message. If the call returns, Noura drops it. Noura keeps the last message of a call, on one line and up to 500 characters.

## Example

This plugin adds a page that fails and says why. Its manifest declares `views`:

```toml
id = "example-errors"
name = "Errors"
version = "0.1.0"
interface-version = "0.1.1"
entry = "dist/plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "views"
```

`render` reports the error, then throws it again:

```ts
import type { ViewExports } from '@nouraapp/plugin-types/0.1.1';
import { report } from 'noura:plugin/errors@0.1.1';
import type { Node } from 'noura:plugin/ui@0.1.1';

function draw(): Node[] {
	throw new Error('The list has no items.');
}

export const view: ViewExports = {
	pages: () => [{ id: 'errors', title: 'Errors' }],
	render(): Node[] {
		try {
			return draw();
		} catch (error) {
			report(String(error));
			throw error;
		}
	},
};
```

## Notes

- Use it for failures you didn't expect. When you know what can go wrong, such as a site that doesn't answer, show a line on the page instead and let the call return.
- After a failed call, Noura starts the plugin again with its variables empty.
