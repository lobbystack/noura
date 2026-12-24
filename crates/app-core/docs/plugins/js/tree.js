// Write a view as nested nodes. Noura takes a flat list whose nodes name
// their children by index, which is easy to get wrong by hand.

// Noura refuses a whole page over one value of the wrong type, so a number
// where text goes becomes text, and an icon or a color that isn't there is
// left out.
const text = (value) => (value === undefined || value === null ? '' : String(value));
const line = (value) => (value === false ? undefined : text(value) || undefined);
const flag = (value) => (typeof value === 'boolean' ? value : undefined);
const one = (names) => (value) => (names.includes(value) ? value : undefined);
const color = one(['red', 'orange', 'yellow', 'green', 'blue', 'purple', 'brown', 'gray']);
const icon = one(['calendar', 'done', 'folder', 'note', 'tasks', 'person']);
const whole = (value) => Number.isInteger(value) && value >= 0;

const typed = ({ tag, val } = { tag: 'text' }) => ({
	tag,
	val: tag === 'text' || tag === 'multiline' ? text(val) : val,
});

const TAGS = [
	'panel text markdown button list item virtual-list table row form input name-field menu',
	'menu-item separator board board-column card calendar entry heading empty split side-panel',
	'avatar pill editable date-picker picker grouped-picker conversation message activity composer',
	'popover column section link-row host',
]
	.join(' ')
	.split(' ');
const LINES = ['panel', 'text', 'markdown', 'button', 'menu'];
const FIELDS = {
	heading: { text, detail: line, icon },
	empty: { title: text, detail: line, icon },
	item: { label: text, detail: line, warning: line, checked: flag, color },
	list: { label: text, reorder: Boolean, opensOnClick: Boolean },
	table: { label: text },
	form: { label: text, submit: text },
	input: { label: text, value: typed, choices: (value) => value ?? [] },
	editable: { label: text, value: text, focus: Boolean, icon },
	'menu-item': { label: text, enabled: (value) => value !== false },
};

function fixed(tag, val) {
	if (!TAGS.includes(tag)) throw new Error(`There is no "${tag}" node in a Noura page.`);
	if (LINES.includes(tag)) return text(val);
	if (tag === 'row') return val.map(text);
	if (tag === 'column') return Math.min(960, Math.max(320, Math.round(Number(val)) || 640));
	if (tag === 'section') {
		// A count is a whole number, so any other one goes in the title.
		const { title, count, open } = val;
		const said = whole(count) ? '' : text(count);
		return {
			title: said ? `${text(title)} (${said})` : text(title),
			count: whole(count) ? count : undefined,
			open: flag(open),
		};
	}
	if (!FIELDS[tag]) return val;
	if (typeof val !== 'object' || val === null) {
		throw new Error(`A "${tag}" node takes an object: ${Object.keys(FIELDS[tag]).join(', ')}.`);
	}
	const fields = Object.entries(FIELDS[tag]).map(([name, fix]) => [name, fix(val[name])]);
	return { ...val, ...Object.fromEntries(fields) };
}

// A node: its ID, its kind's tag, what that kind holds and its children.
// A child that is null, undefined or false is left out, and a list among the
// children, or one child alone, counts as the children it holds.
export function el(id, tag, val, children = []) {
	return { id: text(id), tag, val: fixed(tag, val), children: [children].flat(Infinity).filter(Boolean) };
}

// The flat list `render`, `sidebar` and the other views return.
export function draw(root) {
	const nodes = [];
	const add = ({ id, tag, val, children }) => {
		const index = nodes.push(undefined) - 1;
		const kind = val === undefined ? { tag } : { tag, val };
		nodes[index] = { id, kind, children: new Uint32Array(children.map(add)) };
		return index;
	};
	add(root);
	return nodes;
}

// A line for the person about what went wrong in a call to Noura.
export function explain(error) {
	const { tag, val } = error?.payload ?? {};
	if (tag === 'already-exists') return 'Something with that name is already there.';
	if (tag === 'revision-conflict') return 'That changed somewhere else. Try again.';
	if (tag === 'network-refused') return `Noura refused the request: ${val}`;
	return typeof val === 'string' ? val : String(error?.message ?? error);
}
