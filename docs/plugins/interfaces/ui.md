# Describe a view with UI nodes

The `ui` interface defines the nodes a plugin returns to show something and the events Noura sends back. Import its types from `noura:plugin/ui@0.1.0`. It has no functions and needs no capability; the interfaces that draw, such as [`view`](view.md), need theirs.

## Nodes

A view is a flat list of nodes, because WIT has no recursive types. The first node is the root, and each node's `children` holds the indices of its children in the list, as a `Uint32Array`. Each node has an `id`, unique within the view, which events name it by.

A node's `kind` sets what Noura draws:

- Layout and text: `panel`, `text`, `markdown`, and `split`, two panels side by side: the first as wide as the `split` says, from 160 to 640 points, with a line on its right, and the second taking the rest. Each pane scrolls on its own. A `column` lays out its children in the middle of the page, at most as wide as it says, from 320 to 960 points, as the Inbox does.
- Sections and rows: `section`, a part of a page under its `title`, with an optional `count` after it. With `open` set, the title is a button that sends `pressed` with the section's ID, and the section shows its children only while `open` is true. A `link-row` opens something, such as a run: its `title`, a quieter `subtitle` under it, a mark for its `state` before it, and a `chip` and a `detail` at its end. A click sends `pressed` with its ID. Screen readers read it as a link, with the subtitle and the chip as its description. A row narrower than 420 points leaves out its chip.
- Headings and empty states: `heading`, a page's or a section's title with an optional `icon` and its buttons and choice inputs at its end, and `empty`, what an empty page or section shows, with its buttons under its text. A page heading's first child stands out when it is a button, and sits at the heading's far end, after the others. A page that shows a period, such as a calendar's month, makes the period its title, and a calendar grid under a page heading adds no title of its own. A `period` heading takes the page title's place for such a page: large, its text in bold and its detail after it in regular weight, such as `November` then `2026`.
- Conversations: `conversation`, a centered column up to 720 points wide that fills the rest of the page and scrolls on its own. It holds `message` and `activity` nodes, then a `composer`, which stays at the bottom of the page. Your messages show in a bubble at the end of the line, and another author's show as Markdown. Another author's message can hold `markdown` nodes, which show under its text, such as its sources, and then one `text` node with its details. With that `text`, Noura shows a Copy button that copies the message's own text, and shows the details beside it while you point at the message. An `activity` is a quiet line for a step such as a tool call; a click opens it to show its children. Put an en space (U+2002) between what the step did and what it did it to, as in `Read` and `3 files`, and Noura shows the second part in a stronger color. A `composer` is the box for the next message, with its choice inputs, grouped pickers, buttons and its `composer-location` and `orb-capabilities` host parts under the text. A grouped picker there may hold one choice input, such as a model's effort, which shows as segments along the bottom of its popup and, dimmed, on its button after the chosen model. A composer narrower than 400 points, as in the side panel, folds everything but its grouped pickers and its `orb-capabilities` part into one menu named More. A large `avatar` at the top of a page, or of a column there, stands in for the page's title.
- Controls: `button`, `input` (a single or multi-line text, a checkbox, a choice, a date or a date and time), `form` and `name-field`.
- Compact controls for a details pane: `editable`, text you edit in place as a title, a line, a body, or an add field that empties after Return so you can add the next item; `date-picker`, a button that shows a date and opens a month with Today, Tomorrow and Next week; `picker`, a button that shows the chosen option and opens a menu of the options, each with an optional color, shown as a flag or as [the dot you ask for](buttons.md); and `grouped-picker`, for a long list such as every model of every provider: its button opens a popup with a search field over sections of options, each under a dimmed heading. Typing keeps the options whose label, detail or heading holds each word you type, the arrow keys move the highlight, and Return picks it. An option can show in two sections, such as under Recent and under its provider, with one ID.
- Collections: `list` with `item` children, `virtual-list`, `table` with `row` children, `board` with `board-column` and `card` children, and `calendar` with `entry` children. A calendar takes the rest of the page: a month's six weeks share its height, with a `+N more` line on a day that holds more entries than fit, and a week's or a day's hours scroll on their own under its days.
- Menus: `menu`, `menu-item` and `separator`, the only child of an item, a row, a card or a button.
- Parts Noura draws: `host`, which holds no children. Its `waiting` kind draws Waiting for you, its `orb-capabilities` kind draws the settings that widen what the Orb it names may do, its `browser-pane` kind draws a run's browser, its `run-location` kind draws a run's location chip, and its `composer-location` kind draws the composer's location chip. See [Parts Noura draws](#parts-noura-draws).
- Popovers: `popover`, a box that floats over the page with an arrow pointing at its `anchor`. The anchor is an item, card, entry or button. Noura puts the popover on whichever side has room and lays out its children like a panel. Escape or a click outside it sends `cancelled` with the popover's ID. It stays open until the plugin draws the view without it.

Noura lays out a run of buttons, pickers and date pickers, or of choice inputs with up to five short options, on one row, and draws those choices as a segmented control. It draws a form that holds one text input on one line, with the input's label as its placeholder. A view's root panel has no border; the panels inside it draw as cards.

Every label must hold more than spaces, since screen readers read it. Noura checks a view against its rules before it draws it, and shows why in its place when the view breaks one.

## Parts Noura draws

A `host` node marks where Noura draws a part of its own. You choose the place; Noura draws the part and answers what you do in it, and your plugin gets no event from it. That keeps approvals and the settings that widen an Orb out of every plugin's hands. A part that has nothing to show draws nothing.

- `waiting`: Waiting for you, the list of approvals, questions, paused Orbs and runs that reached a limit, newest first. Each item shows its buttons, such as Deny, Allow, Always allow and Details for an approval. Any plugin with `views` can place it.
- `orb-capabilities`, with an Orb's ID: Runs on and Access for that Orb. Access is one menu of three levels: Ask first, Auto and Full access. The default Orb has no Runs on. In a `composer`, Access is the only part that shows. A change here signs the Orb's new grant in the same step.
- `browser-pane`, with a run's ID: the run's own browser, live. It shows the page's address, the newest screencast frame, the Orb's cursor with its name, Take over and Done, Open larger, and the sign-in or payment wait with its Sign in or Pay button. Frames and your input go between Noura and its kernel and never reach the plugin. It draws nothing for a run that hasn't used its browser.
- `run-location`, with a run's ID: the run's location chip and its menu of places, `Moving…` while a move is under way, the one-line confirmation when something stays behind, and the line that says why a run stays on this computer. Noura moves the run and never sends the plugin an event from it. It draws nothing while the run isn't known.
- `composer-location`: the location chip and menu for where the next run starts, a `composer` child. It defaults to this computer and never sends the plugin an event from it.

## Events

Noura sends an `event` when you act in a view: `pressed` names a button, or a composer when you press its stop button, `selected` and `activated` name an item, a row, a card or an entry, `changed` carries an input's new value, the text you leave in an `editable`, or a pick from a `picker`, a `grouped-picker` or a `date-picker`, `submitted` carries every input in a form, or a composer's text and the choices inside it, `chosen` names a menu item, `moved`, `checked` and `named` come from drags, checkboxes and name fields, `cancelled` names a name field you left unchanged or a popover you closed, and `sorted` names a table column. After the plugin handles an event, Noura draws its views again.

When a click leaves an `editable` and also does something else, such as selecting another item, the text comes first, also when the click is in another view, such as your sidebar. Still, put the object's stable ID in the node ID, such as `title:task_01jbcdefghjkmnpqrstvwxyz0a`, and save the text to the object that ID names. The text then lands in the right place whichever object your plugin shows by the time it arrives, and it also comes when the field goes away while someone types in it: you stop drawing it, they open another page, or they close the window. If you can't save it, draw the old text again and say why: a field named this way keeps what the person typed, so they can try again. Without a stable ID in its node ID, a field may stand for another object, so it goes back to the text you draw once your plugin has the new one, and sends nothing when it goes away.

A `name-field` stays open in every window until you stop drawing it. If someone is still typing a name in it then, you never get that name, and Noura offers it to them to copy. While you draw the field, you also get its `named` when they open another page. For that, Noura must know what the field names: something new when it starts empty, or an object when its node ID holds a stable ID, as in `rename:task_01jbcdefghjkmnpqrstvwxyz0a`. For something without a stable ID, such as a folder, end the node ID with a colon and the name the field starts from, as in `rename-list:Groceries`.

An `editable` or a `name-field` that someone is typing in keeps their text, even if you draw another value there. Noura remembers the value the field showed when they began. Before it sends you the text, as `changed` or `named`, it draws the view one more time and looks at that field:

- The value is still the one they typed over: you get the event.
- The value is different: another app, device or window changed it meanwhile, so you never get the event. Noura shows that the text wasn't saved and offers to copy it.
- The field is gone: you get a `changed` if the file of the object its node ID names is unchanged, and no event if the node ID names no object. You never get a `named`.

So draw a view from what the files hold now, and expect an extra `render` before a text event. If your plugin takes more than three seconds to handle the text while its window closes or someone turns the plugin off, Noura stops waiting.

Save the text as the person typed it, or trim the spaces at its ends. If your plugin rewrites more than that, and they type in the field again before it draws, Noura takes your version for a change made elsewhere: it says that the new text wasn't saved and offers to copy it.

## Example

This plugin adds a reading list: a form to add a book and a list of books, each with a menu to remove it. Its manifest declares `views`:

```toml
id = "example-ui"
name = "Reading list"
version = "0.1.0"
interface-version = "0.1.0"
entry = "dist/plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "views"
```

`add` appends a node and records it as a child of its parent, so the indices stay right as the view grows:

```ts
import type { ViewExports } from '@nouraapp/plugin-types/0.1.0';
import type { Event, Node, NodeKind } from 'noura:plugin/ui@0.1.0';

const books = ['The Left Hand of Darkness'];

function add(
	nodes: Node[],
	parent: number | undefined,
	id: string,
	kind: NodeKind,
): number {
	nodes.push({ id, kind, children: new Uint32Array() });
	const index = nodes.length - 1;
	const holder = parent === undefined ? undefined : nodes[parent];
	if (holder) {
		holder.children = Uint32Array.from([...holder.children, index]);
	}
	return index;
}

export const view: ViewExports = {
	pages: () => [{ id: 'reading', title: 'Reading list' }],

	render(): Node[] {
		const nodes: Node[] = [];
		const root = add(nodes, undefined, 'root', {
			tag: 'panel',
			val: 'Reading list',
		});
		const form = add(nodes, root, 'add-book', {
			tag: 'form',
			val: { label: 'Add a book', submit: 'Add', required: ['title'] },
		});
		add(nodes, form, 'title', {
			tag: 'input',
			val: { label: 'Title', value: { tag: 'text', val: '' }, choices: [] },
		});
		const list = add(nodes, root, 'books', {
			tag: 'list',
			val: { label: 'Books', reorder: false, opensOnClick: false },
		});
		books.forEach((title, index) => {
			const item = add(nodes, list, `book-${index}`, {
				tag: 'item',
				val: { label: title },
			});
			const menu = add(nodes, item, `menu-${index}`, {
				tag: 'menu',
				val: `Actions for ${title}`,
			});
			add(nodes, menu, `remove-${index}`, {
				tag: 'menu-item',
				val: { label: 'Remove', enabled: true },
			});
		});
		return nodes;
	},

	handleEvent(_page: string, event: Event) {
		if (event.tag === 'submitted') {
			const title = event.val.fields.find(
				(field) => field.node === 'title',
			)?.value;
			if (title?.tag === 'text' && title.val.trim() !== '') {
				books.push(title.val.trim());
			}
		} else if (event.tag === 'chosen' && event.val.startsWith('remove-')) {
			books.splice(Number(event.val.slice('remove-'.length)), 1);
		}
	},
};
```

## Notes

- A view holds at most 10,000 nodes and nests at most 64 panels deep. A `virtual-list` holds up to 1,000,000 rows, which Noura fetches as they scroll into view; the [`view`](view.md) page shows one.
- Noura moves nothing on its own: after a drag, the list, board or calendar shows the items where the plugin draws them next. A calendar's entries move only in a plugin that exports [`calendar-changes`](calendar-changes.md).
- The [reference](../reference/noura-plugin-0.1.2.md#noura_plugin_ui_0_1_2) lists every node kind's fields.
