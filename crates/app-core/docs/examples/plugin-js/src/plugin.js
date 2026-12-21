import { listEntries } from 'noura:plugin/workspace@0.1.0';

function node(id, kind, children = []) {
	return { id, kind, children: new Uint32Array(children) };
}

function noteItems() {
	return listEntries()
		.filter((entry) => entry.tag === 'ok' && entry.val.kind === 'file' && entry.val.path.endsWith('.md'))
		.map((entry, index) => {
			const path = entry.val.path;
			const label = path.split('/').pop().replace(/\.md$/, '');
			return node(`sb-note-${index}`, {
				tag: 'item',
				val: {
					label,
					detail: path,
					checked: undefined,
					warning: undefined,
					color: undefined,
					avatar: undefined,
					status: undefined,
				},
			});
		});
}

export const view = {
	pages: () => [{ id: 'main', title: 'Sample' }],

	sidebar: () => {
		const items = noteItems();
		if (items.length === 0) {
			return [
				node('sb-root', { tag: 'panel', val: 'Notes' }, [1]),
				node('sb-empty', { tag: 'text', val: 'No Markdown notes yet.' }),
			];
		}
		const children = items.map((_, index) => index + 2);
		return [
			node('sb-root', { tag: 'panel', val: 'Notes' }, [1]),
			node('sb-list', {
				tag: 'list',
				val: {
					label: 'Notes',
					reorder: false,
					selected: undefined,
					opensOnClick: false,
				},
			}, children),
			...items,
		];
	},

	render: () => {
		const count = noteItems().length;
		const summary = count === 1 ? '1 Markdown note found.' : `${count} Markdown notes found.`;
		return [
			node('root', { tag: 'panel', val: 'Sample' }, [1]),
			node('info', { tag: 'text', val: summary }),
		];
	},
};
