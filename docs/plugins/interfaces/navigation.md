# Open pages, objects and Settings

The `navigation` interface shows things in the window you acted in. Import it from `noura:plugin/navigation@0.1.0`, or from `noura:plugin/navigation@0.1.1` for `linksFrom`. It needs the `views` capability, and `trashObject` needs `object-types` too.

Noura acts only for a call that answers something you did: an event in one of the plugin's views or panels, a command you ran from the palette, or a [kernel event](kernel-events.md) such as a shortcut press. Any other call, `linksFrom` aside, fails with `failed`, so a plugin can't open things on its own. Noura acts once the plugin's call returns, in the window you acted in, or for a kernel event in the window you used last.

## Functions

- `openObject(id, placement)`: open the object with this stable ID in the note editor, with its properties panel beside its body. `preview` opens it in the preview tab, as a click in the file tree does; `new-tab` opens a tab that stays.
- `openPath(path, placement)`: open the file at this workspace-relative path in the editor, with the same placements, as a chat's `Plan.md` or a run's changed file.
- `linksFrom(node, path)`: say which file the text of an editable node comes from, so its `[[links]]` lead where they do in that file's editor. Call it as you draw the view. It opens nothing, so it works in any call. Until you call it, links are found from the top of the workspace. The node ID counts in every view the plugin draws.
- `openUrl(url)`: open an `http` or `https` address in the computer's default browser, never the Orb's. A plugin that Noura's AI built opens only `https` addresses on a host its [`network`](network.md) capability lists and you approved, without a port, user name or password. Any other fails with `network-refused`.
- `openPage(page)`: show the plugin's own page with this ID.
- `openSettings(section)`: open Settings on `plugins`, `ai`, `sync` or `speech`, as an "Open AI settings" button does. A plugin that declares `settings` may call it without `views`.
- `trashObject(id)`: move an object of the plugin's own types to the trash, as Move to Trash in the file tree does. Noura first saves what you typed in it and closes its tabs.

## Example

This plugin adds two pages, each with a button that opens the other. Its manifest declares `views`:

```toml
id = "example-navigation"
name = "Two pages"
version = "0.1.0"
interface-version = "0.1.0"
entry = "dist/plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "views"
```

`handleEvent` answers the press, so Noura opens the page once the call returns:

```ts
import type { ViewExports } from '@nouraapp/plugin-types/0.1.0';
import { openPage } from 'noura:plugin/navigation@0.1.0';
import type { Event, Node } from 'noura:plugin/ui@0.1.0';

const OTHER: Record<string, string> = { first: 'second', second: 'first' };

export const view: ViewExports = {
	pages: () => [
		{ id: 'first', title: 'First page' },
		{ id: 'second', title: 'Second page' },
	],

	render: (page: string): Node[] => [
		{
			id: 'root',
			kind: { tag: 'panel', val: `The ${page} page` },
			children: new Uint32Array([1]),
		},
		{
			id: 'open',
			kind: { tag: 'button', val: `Open the ${OTHER[page]} page` },
			children: new Uint32Array(),
		},
	],

	handleEvent(page: string, event: Event) {
		const other = OTHER[page];
		if (event.tag === 'pressed' && event.val === 'open' && other) {
			openPage(other);
		}
	},
};
```

## Notes

- To open an object you create, pass the `id` that the [`objects`](objects.md) interface returns.
- In the mock host, `host.openings` lists what the plugin asked to open or trash, in order.
