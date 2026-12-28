# Let people move calendar entries

The `calendar-changes` interface is one your plugin exports: it lets you drag the entries of a `calendar` grid on your plugin's pages to another time or day, and change when they end. Noura draws the drag and calls your plugin once, on the drop. Export it as `calendarChanges`, typed with `CalendarChangesExports` from `@nouraapp/plugin-types/0.1.2`. It works on your plugin's own pages, so it needs the `views` capability.

## Functions

- `changeable(page, node)`: returns the node IDs of the entries you can move in the grid `node` of the page `page`. The others stay where they are. Noura asks after each time it draws the page, so answer from what `render` read.
- `changed(page, change)`: you dropped an entry. Write its new time where your plugin keeps it. Update an object with the revision `render` read, as the example does, so a change that another app makes in the meantime stays.

An `EntryChange` holds:

- `node`: the grid's node ID.
- `entry`: the entry's node ID.
- `start` and `end`: the new times, in the forms a `calendar-entry` takes. An all-day entry gets its first day and the day after its last. A timed entry gets two instants with this device's offset.

`changed` returns nothing, or throws an error of [`types`](types.md) when it can't write the change.

## What moves an entry

- **Drag**: in a week's or a day's hours, an entry moves by 15 minutes and from day to day. In a month, and in the row of all-day entries, it moves by days and keeps its time.
- **Bottom edge**: in the hours, dragging an entry's bottom edge moves its end. An entry lasts at least 15 minutes.
- **Keyboard**: with an entry focused, hold Option on macOS, or Ctrl on Windows and Linux, and press an arrow key. Up and Down move it by 15 minutes in the hours and by a week in a month. Left and Right move it by a day. Hold Shift too, and only its end moves.

An entry that moves to another day keeps its time on the clock and its length, also when the clocks change in between. A click still sends the entry's event to `view`, and Escape cancels a drag.

## Example

This plugin shows a month of `visit` objects. You can move each visit, and a visit keeps its time in its file. Its manifest declares `object-types` and `views`:

```toml
id = "example-calendar-changes"
name = "Visits"
version = "0.1.0"
interface-version = "0.1.2"
entry = "dist/plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "object-types"

[[capabilities]]
name = "views"
```

```ts
import type {
	CalendarChangesExports,
	ObjectTypesExports,
	ViewExports,
} from '@nouraapp/plugin-types/0.1.2';
import type { EntryChange } from 'noura:plugin/calendar-changes@0.1.2';
import { today } from 'noura:plugin/clock@0.1.2';
import { create, list, update } from 'noura:plugin/objects@0.1.2';
import type { Event, Node } from 'noura:plugin/ui@0.1.2';

const SCHEMA = {
	properties: [
		{ name: 'start', kind: 'string' },
		{ name: 'end', kind: 'string' },
	],
};

export const objectTypes: ObjectTypesExports = {
	types: () => [{ name: 'visit', schema: JSON.stringify(SCHEMA) }],
};

interface Times {
	start?: string;
	end?: string;
}

/** The visits that have a time, as their files hold them now. */
function visits() {
	return list('visit').flatMap(({ id, title, revision, properties }) => {
		const { start, end } = JSON.parse(properties) as Times;
		return start ? [{ id, title, revision, start, end }] : [];
	});
}

/** The revision of each visit the page shows, by its ID. */
let drawn = new Map<string, string>();

export const view: ViewExports = {
	pages: () => [{ id: 'visits', title: 'Visits' }],
	render(): Node[] {
		const entries = visits();
		drawn = new Map(entries.map(({ id, revision }) => [id, revision]));
		return [
			{
				id: 'root',
				kind: { tag: 'panel', val: 'Visits' },
				children: new Uint32Array([1, 2]),
			},
			{
				id: 'add',
				kind: { tag: 'button', val: 'Visit today' },
				children: new Uint32Array(),
			},
			{
				id: 'month',
				kind: {
					tag: 'calendar',
					val: { label: 'Visits', mode: 'month', date: today() },
				},
				children: new Uint32Array(entries.map((_, index) => index + 3)),
			},
			...entries.map(({ id, title, start, end }): Node => ({
				id,
				kind: { tag: 'entry', val: { title, start, end, color: undefined } },
				children: new Uint32Array(),
			})),
		];
	},
	handleEvent(_page: string, event: Event) {
		if (event.tag === 'pressed' && event.val === 'add') {
			create({
				objectType: 'visit',
				title: 'Visit',
				body: '',
				properties: JSON.stringify({ start: today() }),
			});
		}
	},
};

export const calendarChanges: CalendarChangesExports = {
	changeable: () => [...drawn.keys()],
	changed(_page: string, { entry, start, end }: EntryChange) {
		update(entry, drawn.get(entry) ?? '', {
			properties: JSON.stringify({ start, end }),
			remove: [],
		});
	},
};
```

## Notes

- Noura draws your page again after `changed`, and the entry moves once `render` returns it at its new time.
- When `changed` throws, the entry stays where it was and a notice says it couldn't move. Throw `revision-conflict` or `not-found` when the entry changed or went away, and the notice says that it changed elsewhere.
- After a change, a notice offers Undo for the objects your plugin wrote with [`objects`](objects.md). It offers none for what you keep elsewhere, such as in [`config`](config.md).
- Noura never calls `changed` for a drop on the time the entry already has, or for an entry whose time changed on the page since the drag began.
- A plugin that doesn't export this interface shows entries that stay in place.
- In the mock host, `host.changeable(page, node)` lists the entries you can move, and `host.changeEntry(page, change)` drops one.
