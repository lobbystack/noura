# Draw a graph

The `graph` interface fills a page with dots and the lines between them. You say what the dots are, and Noura places them, draws them, and handles panning, zooming, search, the keyboard and screen readers. Import it from `noura:plugin/graph@0.1.1`. It needs the `views` capability.

## Functions

- `draw(node, picture)`: draws `picture` in the panel with the ID `node`, in the page you're drawing. Call it each time you draw the page, from the function that returns the view.

The panel holds nothing else, and it's the last child of the page's own panel. The graph fills the page, and what you draw before it, such as a line of text, shows over its top left corner. A graph anywhere else, such as in a sidebar, makes the view fail.

## Pictures

A picture has three lists:

- `kinds`: what the legend names. Each kind has an `id`, a `label`, a `color` from the palette or `undefined` for Noura's own, and `shown`, which says whether its dots show. The legend appears once there are two kinds.
- `dots`: each dot's `id`, `label`, its `kind` as a place in `kinds`, the `path` a click opens, and `faint`, which draws a ring instead of a full dot. A path that the workspace doesn't hold gets the notice that offers to create the file.
- `lines`: pairs of places in `dots`.

Keep a dot's `id` the same from one drawing to the next, as an object's stable ID is. The dot then keeps its place, and a change moves only the dots around it.

## Legend switches

A click on a kind in the legend sends your view a `checked` event, with the graph's node ID as `node`, the kind's ID as `item` and the new state as `checked`. Keep the choice, and return it as the kind's `shown` in the next drawing.

## Example

This plugin draws the workspace's files and their links. Its manifest declares `workspace-read` to list the links and `views` for the page:

```toml
id = "example-graph"
name = "Map"
version = "0.1.0"
interface-version = "0.1.1"
entry = "dist/plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "workspace-read"

[[capabilities]]
name = "views"
```

It draws one kind of dot for files and a faint one for files that a link names and nobody created:

```ts
import type { ViewExports } from '@nouraapp/plugin-types/0.1.1';
import { draw } from 'noura:plugin/graph@0.1.1';
import { every } from 'noura:plugin/links@0.1.1';
import type { Event, Node } from 'noura:plugin/ui@0.1.1';

const hidden = new Set<string>();

export const view: ViewExports = {
	pages: () => [{ id: 'map', title: 'Map' }],
	render(): Node[] {
		const { files, links } = every();
		draw('map', {
			kinds: [
				{
					id: 'file',
					label: 'Files',
					color: undefined,
					shown: !hidden.has('file'),
				},
				{
					id: 'missing',
					label: 'Not created yet',
					color: 'gray',
					shown: !hidden.has('missing'),
				},
			],
			dots: files.map((file) => ({
				id: file.path,
				label: file.path.split('/').pop() ?? file.path,
				kind: file.missing ? 1 : 0,
				path: file.path,
				faint: file.missing,
			})),
			lines: links,
		});
		return [
			{
				id: 'root',
				kind: { tag: 'panel', val: 'Map' },
				children: new Uint32Array([1]),
			},
			{
				id: 'map',
				kind: { tag: 'panel', val: 'Map' },
				children: new Uint32Array(),
			},
		];
	},
	handleEvent(_page: string, event: Event) {
		if (event.tag === 'checked' && event.val.node === 'map') {
			if (event.val.checked) {
				hidden.delete(event.val.item);
			} else {
				hidden.add(event.val.item);
			}
		}
	},
};
```

## Limits

A picture that breaks one of these rules throws `failed` with the reason, and Noura draws nothing for it:

- At most 32 kinds, 50,000 dots and 200,000 lines
- At most 4,096 bytes in each ID, label and path
- A different ID for each kind and for each dot
- Lines that lead to dots in the picture, and dots of a kind in the picture

## Notes

- A plugin that imports `graph` needs a version of Noura that has it. Noura 0.7.1 and earlier don't.
- Noura draws each palette color calmer in a graph than on a button, because a page can hold thousands of dots.
- Noura keeps the dots' places in this device's app data, so they never sync and never reach your plugin.
