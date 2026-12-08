# Turn mentions into links

The `links` interface turns text in your notes that names a file into a link to that file, as Link on an unlinked mention does in a backlinks pane. Import it from `noura:plugin/links@0.1.0`. It needs the `link-mentions` capability, because it writes to Markdown files the plugin doesn't own, and `workspace-read`, because its errors tell you which files exist. Without one of them, the call throws `capability-not-declared` with the capability's name.

The mentions come from [`workspace`](workspace.md): `unlinkedMentions(path)` returns the files whose bodies name the file at `path` by its title or an alias, each with its revision and each mention with its range.

## Functions

- `linkMention(source, range, expectedRevision, target)`: turn the mention at `range` in the file at `source` into a link to the file at `target`, and return the file's new revision. Noura writes the link it writes for `target`, such as `[[Garden]]`, with the mention as its label when the two differ, such as `[[Garden|garden]]`. The rest of the file keeps its bytes, line endings included, and the file is on disk before the call returns.

The call writes nothing when it fails:

- `revision-conflict`, holding `source`: the file changed since you read its mentions
- `not-found`: no file is at `source` or `target`
- `failed`: the text at `range` no longer names `target`, `source` is `target` or isn't Markdown, or no link to `target` can take the text's place
- `invalid-path`: a path leaves the workspace or names `.noura`

## Example

This plugin adds a Links page for the note you're looking at. It lists the notes that link to it, opens one at its link when you choose it, and offers a button for each unlinked mention. Its manifest declares `workspace-read` for the reads, `views` for the page and for knowing which note you're looking at, and `link-mentions` for the buttons:

```toml
id = "example-links"
name = "Links"
version = "0.1.0"
interface-version = "0.1.0"
entry = "dist/plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "workspace-read"

[[capabilities]]
name = "views"

[[capabilities]]
name = "link-mentions"
```

`render` reads the active file, which makes Noura draw the page again when you switch notes. It keeps what each list item and button stands for, so `handleEvent` can open a backlink at its link or link a mention:

```ts
import type { ViewExports } from '@noura/plugin-types/0.1.0';
import { linkMention } from 'noura:plugin/links@0.1.0';
import { openFile } from 'noura:plugin/navigation@0.1.0';
import type { TextRange } from 'noura:plugin/types@0.1.0';
import type { Event, Node, NodeKind } from 'noura:plugin/ui@0.1.0';
import {
	activeFile,
	backlinks,
	unlinkedMentions,
} from 'noura:plugin/workspace@0.1.0';

type Place = { path: string; range: TextRange; revision: string };

let target = '';
const places = new Map<string, Place>();

function node(id: string, kind: NodeKind, children: number[] = []): Node {
	return { id, kind, children: new Uint32Array(children) };
}

export const view: ViewExports = {
	pages: () => [{ id: 'links', title: 'Links' }],

	render(): Node[] {
		target = activeFile() ?? '';
		places.clear();
		if (!target) {
			const empty: NodeKind = { tag: 'empty', val: { title: 'Open a note' } };
			return [
				node('root', { tag: 'panel', val: 'Links' }, [1]),
				node('none', empty),
			];
		}
		const items: Node[] = [];
		for (const file of backlinks(target)) {
			for (const link of file.links) {
				const id = `open-${places.size}`;
				if (link.range) {
					places.set(id, { ...file, range: link.range });
				}
				const snippet = link.snippet;
				const detail =
					snippet && snippet.before + snippet.highlight + snippet.after;
				items.push(
					node(id, { tag: 'item', val: { label: file.title, detail } }),
				);
			}
		}
		const buttons: Node[] = [];
		for (const file of unlinkedMentions(target).files) {
			for (const mention of file.mentions) {
				const id = `link-${places.size}`;
				places.set(id, { ...file, range: mention.range });
				buttons.push(node(id, { tag: 'button', val: `Link in ${file.title}` }));
			}
		}
		const list: NodeKind = {
			tag: 'list',
			val: { label: 'Backlinks', reorder: false, opensOnClick: true },
		};
		return [
			node('root', { tag: 'panel', val: 'Links' }, [
				1,
				...buttons.map((_, index) => items.length + 2 + index),
			]),
			node(
				'backlinks',
				list,
				items.map((_, index) => index + 2),
			),
			...items,
			...buttons,
		];
	},

	handleEvent(_page: string, event: Event) {
		if (event.tag === 'activated') {
			const place = places.get(event.val.item);
			if (place) {
				openFile(place.path, place.range, 'preview');
			}
		} else if (event.tag === 'pressed') {
			const place = places.get(event.val);
			if (place) {
				linkMention(place.path, place.range, place.revision, target);
			}
		}
	},
};
```

## Notes

- A range is a pair of byte offsets into the whole file, frontmatter included, without a byte-order mark and with LF for each CRLF. Pass the ranges and revisions you read back unchanged.
- `unlinkedMentions` lists at most 200 files, and `complete` is false when its search stopped early, so other files may name the file too. Text in code, in links and in the file itself doesn't count as a mention.
- After a link, the file's revision changes, so read its mentions again before you link another one in it. Noura draws the plugin's views again after the event, and `render` reads them then.
- The mock host finds links and mentions in plain Markdown as Noura does, with simpler rules for code, URLs and tags. Its `linkMention` writes only to the files you seed. It reads every file, so its `complete` is false only when more than 200 files name the file. Set `host.activeFile`, or pass `activeFile` to `createMockHost`, to choose the note you're looking at.
