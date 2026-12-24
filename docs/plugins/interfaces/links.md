# List the links between files

The `links` interface lists the files in the open workspace and the links between them, in one call. Import it from `noura:plugin/links@0.1.1`. It needs the `workspace-read` capability; without it, the call throws `capability-not-declared` with `workspace-read`.

## Functions

- `every()`: every Markdown file, every other file that one links to, and the links between them. Files your workspace ignores stay out, and so do the files of chats and Orbs.

## Files and links

`every` returns an object with these fields:

- `files`: each file's `path`, the `id` and `objectType` of the object it holds, and `missing`. A missing file is one that a link names and the workspace doesn't have, and its `path` is the one the link writes.
- `links`: pairs of places in `files`. Two files make one pair, however many links join them and whichever way those go.
- `cut`: whether the workspace holds more than one answer does, which is 50,000 files and 200,000 links. A cut answer keeps the files with the most links.

A `[[link]]` in a file's text or properties counts, and so does a property that holds another object's stable ID. A link in code doesn't, and neither does a Markdown link such as `[Plan](Plan.md)`.

## Example

This plugin adds a page with the ten files that have the most links. Its manifest declares `workspace-read` for the call and `views` for the page:

```toml
id = "example-links"
name = "Most linked"
version = "0.1.0"
interface-version = "0.1.1"
entry = "dist/plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "workspace-read"

[[capabilities]]
name = "views"
```

`render` counts the pairs each file is in, sorts the files and draws a line of text for each:

```ts
import type { ViewExports } from '@nouraapp/plugin-types/0.1.1';
import { every } from 'noura:plugin/links@0.1.1';
import type { Node } from 'noura:plugin/ui@0.1.1';

function mostLinked(): string[] {
	const { files, links } = every();
	const counts = files.map(() => 0);
	for (const place of links.flat()) {
		counts[place] = (counts[place] ?? 0) + 1;
	}
	return files
		.map((file, place) => ({ path: file.path, count: counts[place] ?? 0 }))
		.sort((left, right) => right.count - left.count)
		.slice(0, 10)
		.map(({ path, count }) => `${path}: ${count}`);
}

export const view: ViewExports = {
	pages: () => [{ id: 'most-linked', title: 'Most linked' }],
	render(): Node[] {
		const lines = mostLinked();
		return [
			{
				id: 'root',
				kind: { tag: 'panel', val: 'Most linked' },
				children: Uint32Array.from(lines, (_, line) => line + 1),
			},
			...lines.map(
				(line, place): Node => ({
					id: `file-${place}`,
					kind: { tag: 'text', val: line },
					children: new Uint32Array(),
				}),
			),
		];
	},
};
```

## Notes

- A plugin that imports `links` needs a version of Noura that has it. Noura 0.7.1 and earlier don't.
- Noura calls `render` again when the workspace's files change, so call `every` there and keep no copy.
- To follow one link from one file, use [`resolveLink`](workspace.md).
