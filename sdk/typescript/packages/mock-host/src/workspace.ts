// The mock host's workspace: files and folders by path, and the objects of
// the plugin's own types, all in memory. It answers the `workspace` and
// `objects` interfaces with the errors Noura gives, though it doesn't check
// properties against the types' schemas or fill in their defaults. A
// Markdown file you seed whose frontmatter holds an `id` and a `type` is an
// object that `workspace` reads, as in Noura; the `objects` interface works
// on the objects the plugin writes, whose files read as Noura writes them.
import { createHash, randomBytes } from 'node:crypto';
import { parse as parseYaml, stringify as stringifyYaml } from 'yaml';

import {
	type LinkPlace,
	type Snippet,
	byteOffset,
	editorText,
	fileLinks,
	frontmatter,
	mentionRanges,
	snippet,
	stringIndex,
} from './links.js';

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

/** A file's title as links and the file tree name it: a Markdown file's name without `.md`, any other file's whole name. */
function shownName(path: string): string {
	const name = path.split('/').pop() ?? path;
	return name.endsWith('.md') ? name.slice(0, -3) : name;
}

/** A byte range of a file's text, as the WIT's `text-range` holds it. */
export interface TextRange {
	start: number;
	end: number;
}

/** The most files `unlinkedMentions` lists, as in Noura. */
const MAX_MENTIONING_FILES = 200;

function folderOf(path: string): string {
	const cut = path.lastIndexOf('/');
	return cut < 0 ? '' : path.slice(0, cut);
}

export class MockWorkspace {
	/** The workspace's files, by path. Objects live in `objects`. */
	readonly files = new Map<string, Uint8Array>();
	/** The objects of the plugin's types, by ID. */
	readonly objects = new Map<string, MockObject>();
	/** The properties each of the plugin's types declares, in order, by type. */
	private readonly declared = new Map<string, string[]>();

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

	/** The object `link` leads to from `from`, or none, as Noura resolves it. */
	resolveLink(link: string, from?: string): ReadObject | undefined {
		const found = this.resolvePath(linkTarget(link), from);
		if (found === undefined || !isMarkdown(found)) {
			return undefined;
		}
		try {
			return this.readObjectAt(found);
		} catch {
			return undefined;
		}
	}

	/** The path of the file the link target `target` leads to from `from`, or none. */
	private resolvePath(target: string, from?: string): string | undefined {
		if (target === '') {
			return undefined;
		}
		const paths = this.paths();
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

	/** The file at `path` with its text, or `not-found`. */
	private text(path: string): { text: string; revision: string } {
		checkPath(path);
		const file = this.readFile(path);
		return { text: editorText(file.bytes) ?? '', revision: file.revision };
	}

	private markdownPaths(): string[] {
		return this.paths().filter(isMarkdown).sort();
	}

	/** The Markdown files that link to the file at `path`, as `workspace.backlinks` returns them. */
	backlinks(path: string) {
		this.text(path);
		return this.markdownPaths()
			.filter((source) => source !== path)
			.flatMap((source) => {
				const { text, revision } = this.text(source);
				const links = fileLinks(text)
					.filter((link) => this.resolvePath(link.target, source) === path)
					.map((link) => ({
						place: link.place,
						range: link.at && range(text, link.at),
						snippet: link.at && snippet(text, ...link.at),
					}));
				return links.length === 0
					? []
					: [{ path: source, title: shownName(source), revision, links }];
			});
	}

	/** The links the file at `path` holds, as `workspace.outgoing-links` returns them. */
	outgoingLinks(path: string) {
		const { text } = this.text(path);
		if (!isMarkdown(path)) {
			return [];
		}
		return fileLinks(text).map((link) => {
			const resolved = this.resolvePath(link.target, path);
			return {
				target: link.target,
				fragment: link.fragment,
				path: resolved,
				title: resolved === undefined ? link.target : shownName(resolved),
				embed: link.embed,
				place: link.place,
				range: link.at && range(text, link.at),
			};
		});
	}

	/** The names that mention the file at `path`: its title and its aliases. */
	private names(path: string): string[] {
		const names = [shownName(path)];
		if (isMarkdown(path)) {
			const aliases = frontmatter(this.text(path).text).aliases;
			for (const alias of Array.isArray(aliases) ? aliases : [aliases]) {
				if (typeof alias === 'string') {
					names.push(alias);
				}
			}
		}
		return names;
	}

	/**
	 * The Markdown files that name the file at `path` without a link, as
	 * `workspace.unlinked-mentions` returns them. The mock reads every
	 * file, so `complete` is false only when more files than Noura lists
	 * name it.
	 */
	unlinkedMentions(path: string) {
		const names = this.names(path);
		const files = this.markdownPaths()
			.filter((source) => source !== path)
			.flatMap((source) => {
				const { text, revision } = this.text(source);
				const mentions = mentionRanges(text, names).map((at) => ({
					range: range(text, at),
					text: text.slice(...at),
					snippet: snippet(text, ...at),
				}));
				return mentions.length === 0
					? []
					: [{ path: source, title: shownName(source), revision, mentions }];
			});
		return {
			files: files.slice(0, MAX_MENTIONING_FILES),
			complete: files.length <= MAX_MENTIONING_FILES,
		};
	}

	/** Turn the mention at `at` in the file at `source` into a link to the file at `target`, as `links.link-mention` does, and return the file's new revision. */
	linkMention(source: string, at: TextRange, expectedRevision: string, target: string): string {
		checkPath(source);
		checkPath(target);
		if (!this.paths().includes(target)) {
			refuse('not-found', target);
		}
		const bytes = this.files.get(source);
		if (bytes === undefined) {
			if (this.paths().includes(source)) {
				refuse('failed', 'The mock host links mentions only in the files you seed.');
			}
			refuse('not-found', source);
		}
		if (!isMarkdown(source)) {
			refuse('failed', 'Only Markdown files hold mentions.');
		}
		if (source === target) {
			refuse('failed', "A file's own text can't link to it.");
		}
		if (revisionOf(bytes) !== expectedRevision) {
			refuse('revision-conflict', source);
		}
		const text = editorText(bytes) ?? '';
		const start = stringIndex(text, at.start);
		const end = stringIndex(text, at.end);
		if (
			start === undefined ||
			end === undefined ||
			!mentionRanges(text, this.names(target)).some(
				([from, to]) => from === start && to === end,
			)
		) {
			refuse('failed', 'The text no longer names the file.');
		}
		const mention = text.slice(start, end);
		const link = this.linkToPath(target);
		if (/[[\]|]/.test(mention)) {
			refuse('failed', "No link to the file can take the text's place.");
		}
		const written = mention === link ? `[[${link}]]` : `[[${link}|${mention}]]`;
		let edited = text.slice(0, start) + written + text.slice(end);
		const original = new TextDecoder().decode(bytes);
		if (original.includes('\r\n')) {
			edited = edited.replaceAll('\n', '\r\n');
		}
		if (original.startsWith('\uFEFF')) {
			edited = `\uFEFF${edited}`;
		}
		const next = new TextEncoder().encode(edited);
		this.files.set(source, next);
		return revisionOf(next);
	}

	/** The link text Noura writes for the file at `path`: its title, or its path when another file shares the title. */
	private linkToPath(path: string): string {
		const title = shownName(path).toLowerCase();
		const shared =
			this.paths().filter((other) => shownName(other).toLowerCase() === title).length > 1;
		return shared ? path.replace(/\.md$/, '') : shownName(path);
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

/** String indices of `text` as a byte range. */
function range(text: string, [start, end]: [number, number]): TextRange {
	return {
		start: byteOffset(text, start),
		end: byteOffset(text, end),
	};
}

export type { LinkPlace, Snippet };
