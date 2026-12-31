# Shape pickers, popovers and list icons

The `controls` interface lets a plugin add icons, extra detail text, attached popovers and pill strips to controls it returns from a view. Import it from `noura:plugin/controls@0.1.3`. It needs no capability.

## Functions

- `setItemIcon(node, icon)`: draws a subtle icon beside the detail or due date of the list item `node`.
- `setChip(node, icon, detail, marks)`: gives the date-picker or picker chip `node` a leading `icon`, optional `detail` text (such as a time beside a date) and trailing `marks`.
- `attachPopover(trigger, panel)`: embeds `panel` inside the popover of the date-picker or picker `trigger` instead of drawing `panel` inline.
- `setPillStrip(panel)`: draws the checkbox inputs inside `panel` as a horizontal row of circular toggle pills, keeping each checkbox's label as its accessible name.

Call these from the function that returns the view, each time you draw it.

## Icons

`ChipIcon` holds:

- `repeat`: a loop of arrows, for a repeating item or control.
- `reminder`: a bell, for a reminder control or mark.
- `clock`: a clock, for a time control or mark.

`ItemIcon` holds:

- `repeat`: a loop of arrows beside a list item's detail or due date.

## Example

This plugin shows a repeating item with a schedule chip and a weekday pill strip embedded in its popover. Its manifest declares `views`:

```toml
id = "example-controls"
name = "Controls"
version = "0.1.0"
interface-version = "0.1.3"
entry = "dist/plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "views"
```

```ts
import type { ViewExports } from '@nouraapp/plugin-types/0.1.3';
import {
	attachPopover,
	setChip,
	setItemIcon,
	setPillStrip,
} from 'noura:plugin/controls@0.1.3';
import type { Node } from 'noura:plugin/ui@0.1.3';

export const view: ViewExports = {
	pages: () => [{ id: 'schedule', title: 'Schedule' }],
	render(): Node[] {
		setItemIcon('row', 'repeat');
		setChip('due', undefined, '09:00', ['repeat', 'reminder']);
		attachPopover('due', 'extra');
		setPillStrip('days');
		return [
			{
				id: 'root',
				kind: { tag: 'panel', val: 'Schedule' },
				children: new Uint32Array([1, 3, 4]),
			},
			{
				id: 'list',
				kind: {
					tag: 'list',
					val: { label: 'Items', reorder: false, opensOnClick: false },
				},
				children: new Uint32Array([2]),
			},
			{
				id: 'row',
				kind: { tag: 'item', val: { label: 'Water plants', detail: 'Mon' } },
				children: new Uint32Array(),
			},
			{
				id: 'due',
				kind: { tag: 'date-picker', val: { label: 'Due', value: '2026-05-11' } },
				children: new Uint32Array(),
			},
			{
				id: 'extra',
				kind: { tag: 'panel', val: 'Repeat' },
				children: new Uint32Array([5]),
			},
			{
				id: 'days',
				kind: { tag: 'panel', val: 'Days' },
				children: new Uint32Array([6, 7]),
			},
			{
				id: 'mon',
				kind: {
					tag: 'input',
					val: {
						label: 'Monday',
						value: { tag: 'checkbox', val: true },
						choices: [],
					},
				},
				children: new Uint32Array(),
			},
			{
				id: 'wed',
				kind: {
					tag: 'input',
					val: {
						label: 'Wednesday',
						value: { tag: 'checkbox', val: false },
						choices: [],
					},
				},
				children: new Uint32Array(),
			},
		];
	},
};
```

## Notes

- A plugin that imports `controls` needs Noura 0.9.0 or later.
- Hints apply only to the render pass in which you set them. Leave a hint out on the next render to clear it.
