# Schedule reminders

The `reminders` interface is one your plugin exports: it tells Noura which dated objects have reminders coming up, and handles clicks on those reminder notifications. Export it as `reminders`, typed with `RemindersExports` from `@nouraapp/plugin-types/0.1.3`. It needs the `reminders` capability.

## Functions

- `upcoming(from, to)`: returns every reminder whose `at` instant falls in `[from, to)`, where `from` and `to` are RFC 3339 instants. Noura calls this when workspace files or plugin settings change, and as the scheduling window advances.
- `acted(id, object, action)`: called when you click a reminder notification (`action` is `undefined`) or one of its action buttons (`action` holds the action's `id`).

A `Reminder` holds:

- `id`: unique within the plugin for this occurrence's reminder.
- `at`: when the reminder fires, as an RFC 3339 instant with an offset or `Z`.
- `title`: notification title, such as the task's or event's title.
- `body`: one short line, or an empty string.
- `object`: stable ID of the workspace object clicking the notification opens.
- `actions`: optional action buttons, each with an `id` and a short `label`.

## Example

This plugin schedules a reminder for each upcoming `check-in` object and marks one done when you click its notification action. Its manifest declares `object-types`, `views` and `reminders`:

```toml
id = "example-reminders"
name = "Reminders"
version = "0.1.0"
interface-version = "0.1.3"
entry = "dist/plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "object-types"

[[capabilities]]
name = "views"

[[capabilities]]
name = "reminders"
```

```ts
import type {
	ObjectTypesExports,
	RemindersExports,
	ViewExports,
} from '@nouraapp/plugin-types/0.1.3';
import { get, list, update } from 'noura:plugin/objects@0.1.3';
import type { Reminder } from 'noura:plugin/reminders@0.1.3';
import type { Node } from 'noura:plugin/ui@0.1.3';

const SCHEMA = {
	properties: [
		{ name: 'remind_at', kind: 'string' },
		{ name: 'done', kind: 'boolean' },
	],
};

export const objectTypes: ObjectTypesExports = {
	types: () => [{ name: 'check-in', schema: JSON.stringify(SCHEMA) }],
};

interface CheckIn {
	remind_at?: string;
	done?: boolean;
}

export const view: ViewExports = {
	pages: () => [{ id: 'check-ins', title: 'Check-ins' }],
	render(): Node[] {
		const count = list('check-in').length;
		return [
			{
				id: 'root',
				kind: { tag: 'text', val: `${count} check-ins` },
				children: new Uint32Array(),
			},
		];
	},
};

export const reminders: RemindersExports = {
	upcoming(from: string, to: string): Reminder[] {
		const out: Reminder[] = [];
		for (const item of list('check-in')) {
			const { remind_at, done } = JSON.parse(item.properties) as CheckIn;
			if (!done && remind_at && remind_at >= from && remind_at < to) {
				out.push({
					id: `${item.id}@${remind_at}`,
					at: remind_at,
					title: item.title,
					body: '',
					object: item.id,
					actions: [{ id: 'done', label: 'Done' }],
				});
			}
		}
		return out;
	},
	acted(_id: string, object: string, action: string | undefined) {
		if (action !== 'done') {
			return;
		}
		const current = get(object);
		update(object, current.revision, {
			properties: JSON.stringify({ done: true }),
			remove: [],
		});
	},
};
```

## Notes

- A plugin that exports `reminders` needs Noura 0.9.0 or later.
- Noura asks the operating system for notification permission only when the first reminder arrives, and withdraws a reminder as soon as `upcoming` stops returning it.
- Keep `upcoming` deterministic and fast: Noura calls it whenever relevant workspace files change.
