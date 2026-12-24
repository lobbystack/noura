// A reading list: a page where you add books and check off the ones you
// finished. Each book is a Markdown file in the workspace.
import { today } from 'noura:plugin/clock@0.1.1';
import { trashObject } from 'noura:plugin/navigation@0.1.1';
import { create, get, list, update } from 'noura:plugin/objects@0.1.1';
import { sayNear } from './dates.js';
import { draw, el, explain } from './tree.js';

const TYPE = 'reading';
const SCHEMA = {
	properties: [{ name: 'finished', kind: 'date', nullable: true }],
};

// What went wrong last, until the next thing you do.
let problem;

export const objectTypes = {
	types: () => [{ name: TYPE, schema: JSON.stringify(SCHEMA) }],
};

function books() {
	return list(TYPE)
		.map((object) => ({
			id: object.id,
			title: object.title,
			finished: JSON.parse(object.properties).finished ?? undefined,
		}))
		.sort((a, b) => a.title.localeCompare(b.title));
}

function row(book) {
	return el(
		book.id,
		'item',
		{
			label: book.title,
			detail: book.finished && `Finished: ${sayNear(book.finished)}`,
			checked: book.finished !== undefined,
		},
		[
			el(`menu-${book.id}`, 'menu', book.title, [
				el(`trash-${book.id}`, 'menu-item', { label: 'Move to trash', enabled: true }),
			]),
		],
	);
}

function body() {
	const all = books();
	if (all.length === 0) {
		return el('empty', 'empty', { title: 'No books yet', icon: 'note' });
	}
	return el(
		'books',
		'list',
		{ label: 'Books', reorder: false, opensOnClick: false },
		all.map(row),
	);
}

export const view = {
	pages: () => [{ id: 'main', title: 'Reading' }],

	render: () =>
		draw(
			el('root', 'panel', 'Reading', [
				el('column', 'column', 640, [
					el('title', 'heading', { text: 'Reading', level: 'page' }),
					el('add', 'editable', { label: 'Add a book', value: '', style: 'add', focus: false }),
					problem && el('problem', 'text', problem),
					body(),
				]),
			]),
		),

	handleEvent: (page, event) => {
		problem = undefined;
		try {
			if (event.tag === 'changed' && event.val.node === 'add') {
				const title = event.val.value.val.trim();
				create({ objectType: TYPE, title, body: '', properties: '{}' });
			} else if (event.tag === 'checked') {
				const book = get(event.val.item);
				const finished = event.val.checked ? today() : null;
				update(book.id, book.revision, {
					properties: JSON.stringify({ finished }),
					remove: [],
				});
			} else if (event.tag === 'chosen' && event.val.startsWith('trash-')) {
				trashObject(event.val.slice('trash-'.length));
			}
		} catch (error) {
			problem = explain(error);
		}
	},
};
