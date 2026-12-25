// The mock host's workspace: files and folders by path, and the objects of
// the plugin's own types, all in memory. It answers the `workspace` and
// `objects` interfaces with the errors Noura gives, though it doesn't check
// properties against the types' schemas or fill in their defaults. A
// Markdown file you seed whose frontmatter holds an `id` and a `type` is an
// object that `workspace` reads, as in Noura; the `objects` interface works
// on the objects the plugin writes, whose files read as Noura writes them.
import { createHash, randomBytes } from 'node:crypto';
import { parse as parseYaml, stringify as stringifyYaml } from 'yaml';

/** A WIT `error` variant from noura:plugin/types, which a call throws. */
export type HostError = { tag: string; val?: unknown };

function refuse(tag: string, val?: unknown): never {
	throw val === undefined ? { tag } : { tag, val };
}

/** An object as the `objects` interface returns it. */
export interface MockObject {
	id: string;
	objectType: string;
	title: string;
	path: string;
	body: string;
	/** The frontmatter's other properties, as a JSON object. */
	properties: string;
	revision: string;
	created?: string;
	updated?: string;
}

/** An object as the `workspace` interface reads it. */
export interface ReadObject {
	id: string;
	objectType: string;
	title: string;
	path: string;
	body: string;
	properties: string;
	revision: string;
}

export interface NewObject {
	objectType: string;
	title: string;
	path?: string;
	body: string;
	properties: string;
}

export interface Changes {
	body?: string;
	properties: string;
	remove: string[];
}

/** Whether `path` is a workspace-relative path a plugin may name. */
export function validPath(path: string): boolean {
	return (
		path !== '' &&
		path.length <= 4096 &&
		!path.startsWith('/') &&
		!path.includes('\\') &&
		path
			.split('/')
			.every(
				(part) =>
					part !== '' && part !== '.' && part !== '..' && !/\p{Cc}/u.test(part),
			) &&
		path.split('/')[0] !== '.noura'
	);
}

function checkPath(path: string): void {
	if (!validPath(path)) {
		refuse('invalid-path', path);
	}
}

function revisionOf(bytes: Uint8Array): string {
	return createHash('sha256').update(bytes).digest('hex').slice(0, 32);
}

function properties(text: string): Record<string, unknown> {
	if (text.trim() === '') {
		return {};
	}
	try {
		const value: unknown = JSON.parse(text);
		if (value && typeof value === 'object' && !Array.isArray(value)) {
			return value as Record<string, unknown>;
		}
	} catch {
		// Refused below.
	}
	return refuse('failed', 'Properties must be a JSON object.');
}

/** A ULID in lowercase, as Noura writes stable IDs: the time in milliseconds, then randomness, in Crockford's base 32. */
export function ulid(): string {
	const alphabet = '0123456789abcdefghjkmnpqrstvwxyz';
	let time = Date.now();
	let head = '';
	for (let i = 0; i < 10; i += 1) {
		head = alphabet[time % 32] + head;
		time = Math.floor(time / 32);
	}
	const random = [...randomBytes(16)]
		.map((byte) => alphabet[byte % 32])
		.join('');
	return head + random;
}

/** The time now as Noura writes it: in UTC, without the fraction of a second's trailing zeros. */
export function instant(): string {
	return new Date().toISOString().replace(/\.?0+Z$/, 'Z');
}

/** A file's title: its name without the extension. */
function titleOf(path: string): string {
	const name = path.split('/').pop() ?? path;
	const dot = name.lastIndexOf('.');
	return dot > 0 ? name.slice(0, dot) : name;
}

/** Whether Noura indexes the file at `path` for the objects it holds. */
function isMarkdown(path: string): boolean {
	return path.endsWith('.md');
}

/** Whether `id` is a stable ID of the type `objectType`: the type, `_` and a lowercase ULID. */
function validId(id: string, objectType: string): boolean {
	return (
		/^[a-z][a-z-]*$/.test(objectType) &&
		id.startsWith(`${objectType}_`) &&
		/^[0-7][0-9a-hjkmnp-tv-z]{25}$/.test(id.slice(objectType.length + 1))
	);
}

/**
 * The object the file `bytes` at `path` holds, read as Noura reads
 * Markdown: frontmatter between `---` lines whose `id` and `type` name a
 * stable ID. A file without one holds no object.
 */
function parseObject(path: string, bytes: Uint8Array): ReadObject | undefined {
	let text: string;
	try {
		text = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(
			bytes,
		);
	} catch {
		return undefined;
	}
	text = text.replace(/^\uFEFF/, '').replaceAll('\r\n', '\n');
	if (!text.startsWith('---\n')) {
		return undefined;
	}
	const close = text.indexOf('\n---\n', 4);
	if (close === -1) {
		return undefined;
	}
	let frontmatter: unknown;
	try {
		frontmatter = parseYaml(text.slice(4, close + 1));
	} catch {
		return undefined;
	}
	if (
		!frontmatter ||
		typeof frontmatter !== 'object' ||
		Array.isArray(frontmatter)
	) {
		return undefined;
	}
	const {
		id,
		type: objectType,
		created: _created,
		updated: _updated,
		...rest
	} = frontmatter as Record<string, unknown>;
	if (
		typeof id !== 'string' ||
		typeof objectType !== 'string' ||
		!validId(id, objectType)
	) {
		return undefined;
	}
	const properties = Object.fromEntries(
		Object.keys(rest)
			.sort()
			.map((name) => [name, rest[name]]),
	);
	return {
		id,
		objectType,
		title: titleOf(path),
		path,
		body: text.slice(close + '\n---\n'.length).replace(/\r+\n/g, '\n'),
		properties: JSON.stringify(properties),
		revision: revisionOf(bytes),
	};
}

/** The frontmatter fields Noura writes for every object, which no property can name. */
const MANAGED = new Set(['id', 'type', 'created', 'updated']);

/** Options that make the YAML library write frontmatter as Noura's writer does. */
const NOURA_YAML = {
	indentSeq: false,
	lineWidth: 0,
	minContentWidth: 0,
	singleQuote: true,
} as const;

/**
 * The file Noura writes for `object`: frontmatter with `id` and `type`, the
 * properties its type declares in `declared` order, the others sorted by
 * name, then `created` and `updated`, and the body after it.
 */
function serialize(object: MockObject, declared: readonly string[]): string {
	const values = JSON.parse(object.properties) as Record<string, unknown>;
	// Noura keeps a property's own fields sorted by name, as it keeps JSON.
	const sorted = (value: unknown): unknown =>
		Array.isArray(value)
			? value.map(sorted)
			: value && typeof value === 'object'
				? new Map(
						Object.keys(value)
							.sort()
							.map((name) => [
								name,
								sorted((value as Record<string, unknown>)[name]),
							]),
					)
				: value;
	const names = Object.keys(values).filter((name) => !MANAGED.has(name));
	const entries: [string, unknown][] = [
		['id', object.id],
		['type', object.objectType],
		...declared
			.filter((name) => names.includes(name))
			.map((name): [string, unknown] => [name, sorted(values[name])]),
		...names
			.filter((name) => !declared.includes(name))
			.sort()
			.map((name): [string, unknown] => [name, sorted(values[name])]),
	];
	if (object.created) {
		entries.push(['created', object.created]);
	}
	if (object.updated) {
		entries.push(['updated', object.updated]);
	}
	return `---\n${stringifyYaml(new Map(entries), NOURA_YAML)}---\n${object.body}`;
}

/** The properties a type's schema declares, in order, or none when it isn't one. */
function declaredBy(schema: string): string[] {
	try {
		const { properties } = JSON.parse(schema) as {
			properties?: { name?: unknown }[];
		};
		return (properties ?? []).flatMap((property) =>
			typeof property?.name === 'string' ? [property.name] : [],
		);
	} catch {
		return [];
	}
}

/** `object` as the `workspace` interface reads it. */
function readable(object: MockObject): ReadObject {
	const { id, objectType, title, path, body, properties, revision } = object;
	return { id, objectType, title, path, body, properties, revision };
}

/** Where a new object titled `name` goes without a path, as Noura names it. */
/** Where a new object goes without a path: a folder named after its type in the plural, with a capital letter, as Noura does. */
function defaultPath(objectType: string, name: string): string {
	return `${objectType.charAt(0).toUpperCase()}${objectType.slice(1)}s/${name}.md`;
}

/** A link's target without its brackets, heading or label. */
function linkTarget(link: string): string {
	const trimmed = link.trim();
	const inner =
		trimmed.startsWith('[[') && trimmed.endsWith(']]')
			? trimmed.slice(2, -2)
			: trimmed;
	return inner.split(/[#|^]/)[0]!.trim();
}

/** The `[[links]]` in `text`, outside code. */
function linksIn(text: string): string[] {
	const prose = text
		.replace(/^ {0,3}(```+|~~~+)[\s\S]*?^ {0,3}\1[ \t]*$/gm, '')
		.replace(/(`+)[^\n]*?\1/g, '');
	return [...prose.matchAll(/\[\[([^\[\]\n]+)\]\]/g)]
		.map((match) => match[1] ?? '')
		.filter((link) => linkTarget(link) !== '');
}

function folderOf(path: string): string {
	const cut = path.lastIndexOf('/');
	return cut < 0 ? '' : path.slice(0, cut);
}

type LinkGraph = import('noura:plugin/links@0.1.1').LinkGraph;
type LinkedFile = import('noura:plugin/links@0.1.1').LinkedFile;

export class MockWorkspace {
	/** The workspace's files, by path. Objects live in `objects`. */
	readonly files = new Map<string, Uint8Array>();
	/** The objects of the plugin's types, by ID. */
	readonly objects = new Map<string, MockObject>();
	/** Empty folders created explicitly. */
	readonly folders = new Set<string>();
	/** The restricted folders, which only some people in the workspace can read. */
	readonly restricted = new Set<string>();
	/** The properties each of the plugin's types declares, in order, by type. */
	private readonly declared = new Map<string, string[]>();
	/** The files and folders as `revision` saw them last, and its answer then. */
	private seen = { entries: '', revision: 0n };

	constructor(files: Record<string, string | Uint8Array> = {}) {
		for (const [path, content] of Object.entries(files)) {
			checkPath(path);
			this.files.set(
				path,
				typeof content === 'string'
					? new TextEncoder().encode(content)
					: content,
			);
		}
	}

	/** Take the property order of `objectType` from its schema, as Noura writes its objects. */
	registerType(objectType: string, schema: string): void {
		this.declared.set(objectType, declaredBy(schema));
	}

	private taken(path: string): boolean {
		return (
			this.files.has(path) ||
			[...this.objects.values()].some((object) => object.path === path)
		);
	}

	/** Every file and folder, with the folders their paths imply, sorted. */
	listEntries() {
		const entries = new Map<
			string,
			{
				path: string;
				kind: 'file' | 'folder';
				objectId?: string;
				objectType?: string;
				revision?: string;
			}
		>();
		const addFolders = (path: string) => {
			const parts = path.split('/');
			for (let end = 1; end < parts.length; end += 1) {
				const folder = parts.slice(0, end).join('/');
				entries.set(folder, { path: folder, kind: 'folder' });
			}
		};
		for (const folder of this.folders) {
			addFolders(`${folder}/_`);
			entries.set(folder, { path: folder, kind: 'folder' });
		}
		for (const [path, bytes] of this.files) {
			addFolders(path);
			const object = isMarkdown(path) ? parseObject(path, bytes) : undefined;
			entries.set(path, {
				path,
				kind: 'file',
				objectId: object?.id,
				objectType: object?.objectType,
				revision: revisionOf(bytes),
			});
		}
		for (const object of this.objects.values()) {
			addFolders(object.path);
			entries.set(object.path, {
				path: object.path,
				kind: 'file',
				objectId: object.id,
				objectType: object.objectType,
				revision: object.revision,
			});
		}
		return [...entries.values()]
			.sort((a, b) => a.path.localeCompare(b.path))
			.map((entry) => ({ tag: 'ok' as const, val: entry }));
	}

	/** A number that changes when a file or folder did since the last call. */
	revision(): bigint {
		const entries = JSON.stringify(this.listEntries());
		if (entries !== this.seen.entries) {
			this.seen = { entries, revision: this.seen.revision + 1n };
		}
		return this.seen.revision;
	}

	readFile(path: string) {
		checkPath(path);
		const bytes = this.files.get(path);
		if (bytes) {
			return { path, bytes, revision: revisionOf(bytes) };
		}
		const object = [...this.objects.values()].find(
			(candidate) => candidate.path === path,
		);
		if (object) {
			const text = serialize(
				object,
				this.declared.get(object.objectType) ?? [],
			);
			return {
				path,
				bytes: new TextEncoder().encode(text),
				revision: object.revision,
			};
		}
		return refuse('not-found', path);
	}

	/** The plugin's own objects and the seeded Markdown files that hold the ID `id`. */
	private holding(id: string): ReadObject[] {
		const found = [...this.objects.values()]
			.filter((object) => object.id === id)
			.map(readable);
		for (const [path, bytes] of this.files) {
			const object = isMarkdown(path) ? parseObject(path, bytes) : undefined;
			if (object?.id === id) {
				found.push(object);
			}
		}
		return found;
	}

	/** Every path that holds a file or an object. */
	private paths(): string[] {
		return [
			...new Set([
				...this.files.keys(),
				...[...this.objects.values()].map((object) => object.path),
			]),
		];
	}

	/** The link Noura writes for the object `id`: its title, or its path when another file shares the title. */
	linkTo(id: string): string {
		const path = this.readObject(id).path;
		const title = titleOf(path).toLowerCase();
		const shared =
			this.paths().filter((other) => titleOf(other).toLowerCase() === title)
				.length > 1;
		return `[[${shared ? path.replace(/\.md$/, '') : titleOf(path)}]]`;
	}

	/** The restricted folder `path` is in, or is, if any. */
	restrictedFolder(path: string): string | undefined {
		checkPath(path);
		for (let folder = path; folder !== ''; folder = folderOf(folder)) {
			if (this.restricted.has(folder)) {
				return folder;
			}
		}
		return undefined;
	}

	/** The object `link` leads to from `from`, or none, as Noura resolves it. */
	resolveLink(link: string, from?: string): ReadObject | undefined {
		return this.resolveAmong(link, from, this.paths());
	}

	/** The object of the type `objectType` that `link` leads to from `from`, or none, as Noura resolves it. */
	resolveTypedLink(
		link: string,
		from: string | undefined,
		objectType: string,
	): ReadObject | undefined {
		const typed = this.paths().filter((path) => {
			if (!isMarkdown(path)) {
				return false;
			}
			try {
				return this.readObjectAt(path).objectType === objectType;
			} catch {
				return false;
			}
		});
		return this.resolveAmong(link, from, typed);
	}

	/** The object `link` leads to from `from` among the files at `paths`. */
	private resolveAmong(
		link: string,
		from: string | undefined,
		paths: string[],
	): ReadObject | undefined {
		const found = this.pathAmong(link, from, paths);
		if (found === undefined || !isMarkdown(found)) {
			return undefined;
		}
		try {
			return this.readObjectAt(found);
		} catch {
			return undefined;
		}
	}

	/** The path `link` leads to from `from` among `paths`. */
	private pathAmong(
		link: string,
		from: string | undefined,
		paths: string[],
	): string | undefined {
		const target = linkTarget(link);
		if (target === '') {
			return undefined;
		}
		const wanted = target.toLowerCase().replace(/\.md$/, '');
		const folder = from === undefined ? '' : folderOf(from);
		const direct = [folder ? `${folder}/${target}` : target, target].flatMap(
			(candidate) => [`${candidate}.md`, candidate],
		);
		let found = direct.find((candidate) => paths.includes(candidate));
		if (found === undefined) {
			found = paths
				.filter((path) => {
					const lower = path.toLowerCase().replace(/\.md$/, '');
					return lower === wanted || lower.endsWith(`/${wanted}`);
				})
				.sort(
					(left, right) =>
						Number(folderOf(left) !== folder) -
							Number(folderOf(right) !== folder) ||
						left.split('/').length - right.split('/').length ||
						left.toLowerCase().localeCompare(right.toLowerCase()),
				)[0];
		}
		return found;
	}

	/**
	 * Every Markdown file, every other file one links to, and the links
	 * between them, as Noura's `links` interface gives them.
	 */
	links(): LinkGraph {
		const paths = this.paths().sort();
		const files: LinkedFile[] = [];
		const places = new Map<string, number>();
		const add = (file: LinkedFile): number => {
			const place = places.get(file.path) ?? files.push(file) - 1;
			places.set(file.path, place);
			return place;
		};
		const byId = new Map<string, number>();
		for (const path of paths.filter(isMarkdown)) {
			let object: ReadObject | undefined;
			try {
				object = this.readObjectAt(path);
			} catch {
				// A plain note.
			}
			const type = object?.objectType;
			if (
				path.startsWith('Chats/') ||
				type?.startsWith('chat') ||
				type === 'orb' ||
				type === 'orb-run'
			) {
				continue;
			}
			const place = add({
				path,
				id: object?.id,
				objectType: type,
				missing: false,
			});
			if (object) {
				byId.set(object.id, place);
			}
		}
		const pairs = new Map<string, [number, number]>();
		const link = (from: number, to: number) => {
			if (from !== to) {
				const pair: [number, number] = [Math.min(from, to), Math.max(from, to)];
				pairs.set(pair.join(), pair);
			}
		};
		for (const [path, place] of [...places]) {
			const text = new TextDecoder().decode(this.readFile(path).bytes);
			for (const written of linksIn(text)) {
				const found = this.pathAmong(written, path, paths);
				if (found !== undefined && isMarkdown(found) && !places.has(found)) {
					continue;
				}
				link(
					place,
					add({
						path: found ?? linkTarget(written),
						id: undefined,
						objectType: undefined,
						missing: found === undefined,
					}),
				);
			}
			for (const [id, to] of byId) {
				const own = files[place]?.id === id;
				if (!own && new RegExp(`^(\\s*- |\\S+: )['"]?${id}['"]?$`, 'm').test(text)) {
					link(place, to);
				}
			}
		}
		return {
			files,
			links: [...pairs.values()].sort(
				(left, right) => left[0] - right[0] || left[1] - right[1],
			),
			cut: false,
		};
	}

	/** The object with the stable ID `id`, refused when more than one file holds it. */
	readObject(id: string): ReadObject {
		const found = this.holding(id);
		if (found.length > 1) {
			refuse('identity-conflict', id);
		}
		return found[0] ?? refuse('not-found', id);
	}

	/** The object the file at `path` holds, whichever other file shares its ID. */
	readObjectAt(path: string): ReadObject {
		checkPath(path);
		const own = [...this.objects.values()].find(
			(object) => object.path === path,
		);
		if (own) {
			return readable(own);
		}
		const bytes = this.files.get(path) ?? refuse('not-found', path);
		return parseObject(path, bytes) ?? refuse('not-found', path);
	}

	create(object: NewObject): MockObject {
		let path = object.path;
		if (path !== undefined) {
			checkPath(path);
			if (!path.endsWith('.md')) {
				refuse('invalid-path', path);
			}
			if (this.taken(path)) {
				refuse('already-exists', path);
			}
		} else {
			const title = object.title.trim() || 'Untitled';
			path = defaultPath(object.objectType, title);
			for (let number = 1; this.taken(path); number += 1) {
				path = defaultPath(object.objectType, `${title} ${number}`);
			}
			checkPath(path);
		}
		const now = instant();
		const created: MockObject = {
			id: `${object.objectType}_${ulid()}`,
			objectType: object.objectType,
			title: titleOf(path),
			path,
			body: object.body,
			properties: JSON.stringify(properties(object.properties)),
			revision: '',
			created: now,
			updated: now,
		};
		created.revision = this.revise(created);
		this.objects.set(created.id, created);
		return created;
	}

	get(id: string): MockObject {
		return this.objects.get(id) ?? refuse('not-found', id);
	}

	list(objectType: string): MockObject[] {
		return [...this.objects.values()].filter(
			(object) => object.objectType === objectType,
		);
	}

	update(id: string, expectedRevision: string, changes: Changes): MockObject {
		const object = this.current(id, expectedRevision);
		const merged = {
			...JSON.parse(object.properties),
			...properties(changes.properties),
		};
		for (const name of changes.remove) {
			delete merged[name];
		}
		const updated = {
			...object,
			body: changes.body ?? object.body,
			properties: JSON.stringify(merged),
			updated: instant(),
		};
		updated.revision = this.revise(updated);
		this.objects.set(id, updated);
		return updated;
	}

	moveTo(id: string, expectedRevision: string, path: string): MockObject {
		const object = this.current(id, expectedRevision);
		checkPath(path);
		if (path !== object.path && this.taken(path)) {
			refuse('already-exists', path);
		}
		const moved = { ...object, path, title: titleOf(path) };
		moved.revision = this.revise(moved);
		this.objects.set(id, moved);
		return moved;
	}

	/** Move the folder holding the object's file to `folder`, with every
	 * file in it, as `objects.move-folder` does. */
	moveFolder(
		id: string,
		expectedRevision: string,
		folder: string,
		mayWrite: (objectType: string) => boolean,
	): MockObject {
		const object = this.current(id, expectedRevision);
		checkPath(folder);
		const slash = object.path.lastIndexOf('/');
		if (slash < 0) {
			refuse('failed', "The object isn't in a folder of its own.");
		}
		const from = object.path.slice(0, slash + 1);
		const to = `${folder}/`;
		const inside = (path: string) => path.startsWith(from);
		const objects = [...this.objects.values()].filter((known) => inside(known.path));
		const files = [...this.files.keys()].filter(inside);
		for (const path of [...objects.map((known) => known.path), ...files]) {
			if (path.slice(from.length).includes('/')) {
				refuse('failed', 'The folder holds another folder.');
			}
		}
		if (files.some((path) => path.toLowerCase().endsWith('.md'))) {
			refuse('failed', "The folder holds a note the plugin can't move.");
		}
		if (objects.some((known) => !mayWrite(known.objectType))) {
			refuse('failed', "The folder holds a note the plugin can't move.");
		}
		const everything = [
			...this.files.keys(),
			...[...this.objects.values()].map((known) => known.path),
		];
		if (everything.some((path) => path === folder || path.startsWith(to))) {
			refuse('already-exists', folder);
		}
		for (const known of objects) {
			const path = to + known.path.slice(from.length);
			const moved = { ...known, path, title: titleOf(path) };
			moved.revision = this.revise(moved);
			this.objects.set(known.id, moved);
		}
		for (const path of files) {
			const bytes = this.files.get(path);
			this.files.delete(path);
			if (bytes) {
				this.files.set(to + path.slice(from.length), bytes);
			}
		}
		return this.get(id);
	}

	createFolder(folder: string): void {
		checkPath(folder);
		const prefix = `${folder}/`;
		const exists =
			this.folders.has(folder) ||
			this.paths().some((path) => path === folder || path.startsWith(prefix));
		if (exists) {
			refuse('already-exists', folder);
		}
		const parts = folder.split('/');
		for (let end = 1; end <= parts.length; end += 1) {
			this.folders.add(parts.slice(0, end).join('/'));
		}
	}

	renameFolder(
		source: string,
		destination: string,
		mayWrite: (objectType: string) => boolean,
	): void {
		checkPath(source);
		checkPath(destination);
		if (source === destination) {
			refuse('already-exists', destination);
		}
		const from = `${source}/`;
		const to = `${destination}/`;
		const objects = [...this.objects.values()].filter((known) =>
			known.path.startsWith(from),
		);
		const files = [...this.files.keys()].filter((path) => path.startsWith(from));
		const nestedFolders = [...this.folders].filter((path) =>
			path.startsWith(from),
		);
		const exists =
			this.folders.has(source) ||
			objects.length > 0 ||
			files.length > 0 ||
			nestedFolders.length > 0;
		if (!exists) {
			refuse('not-found', source);
		}
		if (nestedFolders.length > 0) {
			refuse('failed', 'The folder holds another folder.');
		}
		for (const path of [...objects.map((known) => known.path), ...files]) {
			if (path.slice(from.length).includes('/')) {
				refuse('failed', 'The folder holds another folder.');
			}
		}
		if (files.length > 0) {
			refuse('failed', "The folder holds a file this plugin can't change.");
		}
		if (objects.some((known) => !mayWrite(known.objectType))) {
			refuse('failed', "The folder holds a file this plugin can't change.");
		}
		const taken =
			this.folders.has(destination) ||
			this.paths().some(
				(path) => path === destination || path.startsWith(to),
			);
		if (taken) {
			refuse('already-exists', destination);
		}
		this.folders.delete(source);
		const parts = destination.split('/');
		for (let end = 1; end <= parts.length; end += 1) {
			this.folders.add(parts.slice(0, end).join('/'));
		}
		for (const known of objects) {
			const path = to + known.path.slice(from.length);
			const moved = { ...known, path, title: titleOf(path) };
			moved.revision = this.revise(moved);
			this.objects.set(known.id, moved);
		}
	}

	deleteFolder(
		folder: string,
		mayWrite: (objectType: string) => boolean,
	): void {
		checkPath(folder);
		const prefix = `${folder}/`;
		const objects = [...this.objects.values()].filter((known) =>
			known.path.startsWith(prefix),
		);
		const files = [...this.files.keys()].filter((path) =>
			path.startsWith(prefix),
		);
		const nestedFolders = [...this.folders].filter((path) =>
			path.startsWith(prefix),
		);
		const exists =
			this.folders.has(folder) ||
			objects.length > 0 ||
			files.length > 0 ||
			nestedFolders.length > 0;
		if (!exists) {
			refuse('not-found', folder);
		}
		if (nestedFolders.length > 0) {
			refuse('failed', 'The folder holds another folder.');
		}
		for (const path of [...objects.map((known) => known.path), ...files]) {
			if (path.slice(prefix.length).includes('/')) {
				refuse('failed', 'The folder holds another folder.');
			}
		}
		if (files.length > 0) {
			refuse('failed', "The folder holds a file this plugin can't change.");
		}
		if (objects.some((known) => !mayWrite(known.objectType))) {
			refuse('failed', "The folder holds a file this plugin can't change.");
		}
		this.folders.delete(folder);
		for (const known of objects) {
			this.objects.delete(known.id);
		}
	}

	delete(id: string, expectedRevision: string): void {
		this.current(id, expectedRevision);
		this.objects.delete(id);
	}

	private current(id: string, expectedRevision: string): MockObject {
		const object = this.get(id);
		if (object.revision !== expectedRevision) {
			refuse('revision-conflict', id);
		}
		return object;
	}

	private revise(object: MockObject): string {
		const { revision: _, ...content } = object;
		return revisionOf(new TextEncoder().encode(JSON.stringify(content)));
	}
}
