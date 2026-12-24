# Read the display locale

The `locale` interface returns the language tag Noura is currently showing. Import it from `noura:plugin/locale@0.1.1`. It needs no capability.

## Functions

- `current()`: returns a BCP 47 language tag such as `en-US`, `fr-CA`, or `es-MX`, reflecting the person's choice in **Settings** > **General** or the device locale when set to system default.

## Example

This plugin adds a page that shows the active language tag. Its manifest declares `views`:

```toml
id = "example-locale"
name = "Locale"
version = "0.1.0"
interface-version = "0.1.1"
entry = "dist/plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "views"
```

`render` reads the locale each time Noura draws the page:

```ts
import type { ViewExports } from '@nouraapp/plugin-types/0.1.1';
import { current } from 'noura:plugin/locale@0.1.1';
import type { Node } from 'noura:plugin/ui@0.1.1';

export const view: ViewExports = {
	pages: () => [{ id: 'locale', title: 'Locale' }],
	render(): Node[] {
		const tag = current();
		return [
			{
				id: 'root',
				kind: { tag: 'panel', val: 'Locale' },
				children: new Uint32Array([1]),
			},
			{
				id: 'tag',
				kind: { tag: 'text', val: `Active locale: ${tag}` },
				children: new Uint32Array(),
			},
		];
	},
};
```

## Notes

- Read `current()` when rendering rather than caching it once at startup, so switching languages in Settings updates your interface right away.
- Fall back to English when a language tag isn't one you translate.
