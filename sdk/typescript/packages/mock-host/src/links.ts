// Links in the mock host's workspace: `[[…]]` links in Markdown bodies and
// properties, mentions of a file's title or aliases, and the snippets
// around them, which follow the rules of Noura's link report. The mock
// host finds links and mentions in plain Markdown as Noura does, and
// skips fenced and inline code, links, URLs, tags and HTML tags as Noura
// does, though more simply. Ranges are byte offsets into a file's text
// with LF line endings and without a byte-order mark.
import { parse as parseYaml } from 'yaml';

/** A link's place: the body, or the property that holds it. */
export type LinkPlace = { tag: 'body' } | { tag: 'property'; val: string };

export interface Snippet {
	before: string;
	highlight: string;
	after: string;
}

/** A link a file holds, with its range as string indices of its text. */
export interface FoundLink {
	target: string;
	fragment?: string;
	embed: boolean;
	place: LinkPlace;
	/** String indices of the whole link in the file's text. None in a property. */
	at?: [number, number];
}

/** A file's whole text as ranges count in it: LF line endings, no byte-order mark. */
export function editorText(bytes: Uint8Array): string | undefined {
	try {
		return new TextDecoder('utf-8', { fatal: true, ignoreBOM: true })
			.decode(bytes)
			.replace(/^﻿/, '')
			.replaceAll('\r\n', '\n');
	} catch {
		return undefined;
	}
}

/** The UTF-8 length of `text`. */
function bytesOf(text: string): number {
	return new TextEncoder().encode(text).length;
}

/** The byte offset of the string index `index` in `text`. */
export function byteOffset(text: string, index: number): number {
	return bytesOf(text.slice(0, index));
}

/** The string index of the byte offset `offset` in `text`, or none when it falls inside a character or past the end. */
export function stringIndex(text: string, offset: number): number | undefined {
	let bytes = 0;
	let index = 0;
	for (const character of text) {
		if (bytes === offset) {
			return index;
		}
		if (bytes > offset) {
			return undefined;
		}
		bytes += bytesOf(character);
		index += character.length;
	}
	return bytes === offset ? index : undefined;
}

/** Where the body starts: after a frontmatter block, when the text opens with one. */
export function bodyStart(text: string): number {
	if (!text.startsWith('---\n')) {
		return 0;
	}
	const close = text.indexOf('\n---', 3);
	if (close === -1) {
		return 0;
	}
	const after = close + '\n---'.length;
	if (after === text.length) {
		return after;
	}
	return text[after] === '\n' ? after + 1 : 0;
}

/** The frontmatter's properties, or none. */
export function frontmatter(text: string): Record<string, unknown> {
	const start = bodyStart(text);
	if (start === 0) {
		return {};
	}
	try {
		const value: unknown = parseYaml(
			text.slice(4, text.lastIndexOf('\n---', start)),
		);
		return value && typeof value === 'object' && !Array.isArray(value)
			? (value as Record<string, unknown>)
			: {};
	} catch {
		return {};
	}
}

/** The body's lines outside fenced code, each with its start index. */
function proseLines(text: string): [number, string][] {
	const lines: [number, string][] = [];
	let fence: string | undefined;
	let at = bodyStart(text);
	for (const line of text.slice(at).split('\n')) {
		const marker = /^\s*(```|~~~)/.exec(line)?.[1];
		if (marker && (fence === undefined || fence === marker)) {
			fence = fence === undefined ? marker : undefined;
		} else if (fence === undefined) {
			lines.push([at, line]);
		}
		at += line.length + 1;
	}
	return lines;
}

/** `line` with its inline code blanked out, so indices still match. */
function withoutCode(line: string): string {
	return line.replace(/`[^`]*`/g, (code) => ' '.repeat(code.length));
}

const LINK = /(!?)\[\[([^[\]\n]+?)\]\]/g;

/** The target, fragment and label of a link's inside. */
function parts(inside: string): { target: string; fragment?: string } {
	const [destination = ''] = inside.split('|');
	const cut = destination.search(/[#^]/);
	if (cut === -1) {
		return { target: destination.trim() };
	}
	const fragment = destination
		.slice(cut + (destination[cut] === '#' ? 1 : 0))
		.trim();
	return {
		target: destination.slice(0, cut).trim(),
		...(fragment ? { fragment } : {}),
	};
}

/** The links a Markdown file's text holds: in its body in order, then in its properties by name. */
export function fileLinks(text: string): FoundLink[] {
	const links: FoundLink[] = [];
	for (const [start, line] of proseLines(text)) {
		for (const match of withoutCode(line).matchAll(LINK)) {
			const index = start + (match.index ?? 0);
			links.push({
				...parts(match[2] ?? ''),
				embed: match[1] === '!',
				place: { tag: 'body' },
				at: [index, index + match[0].length],
			});
		}
	}
	const properties = frontmatter(text);
	for (const name of Object.keys(properties).sort()) {
		const value = properties[name];
		for (const item of Array.isArray(value) ? value : [value]) {
			const inside =
				typeof item === 'string'
					? /^\s*\[\[(.+)\]\]\s*$/.exec(item)?.[1]
					: undefined;
			if (inside !== undefined) {
				links.push({
					...parts(inside),
					embed: false,
					place: { tag: 'property', val: name },
				});
			}
		}
	}
	return links;
}

/** The plain parts of a line, as [start, end] indices: not a link, a URL, a tag or an HTML tag. */
function plainParts(line: string): [number, number][] {
	const masked = line
		.replace(/`[^`]*`/g, (skip) => '\0'.repeat(skip.length))
		.replace(/!?\[\[[^\]\n]*\]\]/g, (skip) => '\0'.repeat(skip.length))
		.replace(/!?\[[^\]\n]*\]\([^)\n]*\)/g, (skip) => '\0'.repeat(skip.length))
		.replace(/\b[a-z][a-z0-9+.-]*:\/\/\S+/gi, (skip) =>
			'\0'.repeat(skip.length),
		)
		.replace(/(^|\s)#[^\s#]+/g, (skip) => '\0'.repeat(skip.length))
		.replace(/<[^>\n]*>/g, (skip) => '\0'.repeat(skip.length));
	const found: [number, number][] = [];
	for (const match of masked.matchAll(/[^\0`]+/g)) {
		found.push([match.index ?? 0, (match.index ?? 0) + match[0].length]);
	}
	return found;
}

const WORD = /[\p{L}\p{N}]/u;

/** Where `text` names one of `names`, ignoring case and as a whole word, outside links and code, as [start, end] indices. */
export function mentionRanges(
	text: string,
	names: string[],
): [number, number][] {
	const wanted = [...new Set(names.map((name) => name.trim()).filter(Boolean))];
	const found: [number, number][] = [];
	for (const [start, line] of proseLines(text)) {
		const lower = line.toLowerCase();
		for (const [from, to] of plainParts(line)) {
			for (const name of wanted) {
				const needle = name.toLowerCase();
				let at = lower.indexOf(needle, from);
				while (at !== -1 && at + needle.length <= to) {
					const end = at + needle.length;
					if (!WORD.test(line[at - 1] ?? '') && !WORD.test(line[end] ?? '')) {
						found.push([start + at, start + end]);
					}
					at = lower.indexOf(needle, at + 1);
				}
			}
		}
	}
	found.sort((a, b) => b[1] - b[0] - (a[1] - a[0]) || a[0] - b[0]);
	const kept: [number, number][] = [];
	for (const range of found) {
		if (kept.every((other) => range[1] <= other[0] || other[1] <= range[0])) {
			kept.push(range);
		}
	}
	return kept.sort((a, b) => a[0] - b[0]);
}

/** The most characters a snippet holds besides its highlight. */
export const SNIPPET_CHARS = 160;
const SHORT_LINE_CHARS = 60;
const WORD_SLACK = 16;

const chars = (text: string) => Array.from(text).length;
const isSpace = (character: string | undefined) =>
	character !== undefined && /\s/u.test(character);

type Marker = 'none' | 'heading' | 'item';

/** How many characters a line's block markers take, with the spaces after them, and the kind of the last one. */
function blockMarker(line: string): [number, Marker] {
	const spaces = (from: number) => {
		let at = from;
		while (line[at] === ' ' || line[at] === '\t') at += 1;
		return at;
	};
	let at = spaces(0);
	let kind: Marker = 'none';
	while (line[at] === '>') {
		at = spaces(at + 1);
		kind = 'item';
	}
	const hashes = /^#*/.exec(line.slice(at))?.[0].length ?? 0;
	const afterHashes = line[at + hashes];
	if (
		hashes >= 1 &&
		hashes <= 6 &&
		(afterHashes === undefined || afterHashes === ' ' || afterHashes === '\t')
	) {
		return [spaces(at + hashes), 'heading'];
	}
	const digits = /^[0-9]*/.exec(line.slice(at))?.[0].length ?? 0;
	let bullet: number | undefined;
	if ('-*+'.includes(line[at] ?? 'x') && line[at] !== undefined) {
		bullet = at + 1;
	} else if (
		digits >= 1 &&
		digits <= 9 &&
		(line[at + digits] === '.' || line[at + digits] === ')')
	) {
		bullet = at + digits + 1;
	}
	if (bullet !== undefined && (line[bullet] === ' ' || line[bullet] === '\t')) {
		at = spaces(bullet);
		kind = 'item';
		if (
			line[at] === '[' &&
			' xX-/'.includes(line[at + 1] ?? 'q') &&
			line[at + 2] === ']' &&
			(line[at + 3] === undefined ||
				line[at + 3] === ' ' ||
				line[at + 3] === '\t')
		) {
			at = spaces(at + 3);
		}
	}
	return [at, kind];
}

function startsBlock(line: string): boolean {
	const trimmed = line.trim();
	if (
		blockMarker(line)[1] !== 'none' ||
		['```', '~~~', '|', '$$'].some((start) => trimmed.startsWith(start))
	) {
		return true;
	}
	const marks = Array.from(trimmed).filter((character) => !isSpace(character));
	return (
		marks.length >= 3 &&
		['-', '*', '_'].some((mark) =>
			marks.every((character) => character === mark),
		)
	);
}

/** The snippet of `text` around the string indices `start` to `end`, as Noura's link report cuts it. */
export function snippet(text: string, start: number, end: number): Snippet {
	const lineStart = text.lastIndexOf('\n', start - 1) + 1;
	const newline = text.indexOf('\n', end);
	const lineEnd = newline === -1 ? text.length : newline;
	const line = text.slice(lineStart, lineEnd);
	const [marker, kind] = blockMarker(line);
	let before = text
		.slice(lineStart + Math.min(marker, start - lineStart), start)
		.trimStart();
	const highlight = text.slice(start, end);
	let after = text.slice(end, lineEnd).trimEnd();
	let length = chars(before) + chars(highlight) + chars(after);
	if (length < SHORT_LINE_CHARS) {
		for (const next of text.slice(lineEnd).split('\n').slice(1)) {
			const piece = next.trim();
			if (
				piece === '' ||
				startsBlock(next) ||
				length + 1 + chars(piece) > SNIPPET_CHARS
			) {
				break;
			}
			after += ` ${piece}`;
			length += 1 + chars(piece);
		}
		if (kind === 'none' && !startsBlock(line)) {
			const previous = text.slice(0, lineStart).split('\n').reverse().slice(1);
			for (const earlier of previous) {
				const [earlierMarker, earlierKind] = blockMarker(earlier);
				const piece = earlier.slice(earlierMarker).trim();
				if (
					earlier.trim() === '' ||
					earlierKind === 'heading' ||
					(earlierKind === 'none' && startsBlock(earlier)) ||
					length + 1 + chars(piece) > SNIPPET_CHARS
				) {
					break;
				}
				before = `${piece} ${before}`;
				length += 1 + chars(piece);
				if (earlierKind === 'item') {
					break;
				}
			}
		}
	}
	return cut(before, highlight, after);
}

function cut(before: string, highlight: string, after: string): Snippet {
	const [beforeChars, afterChars] = [chars(before), chars(after)];
	if (beforeChars + chars(highlight) + afterChars <= SNIPPET_CHARS) {
		return { before, highlight, after };
	}
	const room = Math.max(0, SNIPPET_CHARS - chars(highlight));
	let keepBefore = Math.floor(room / 2);
	let keepAfter = room - keepBefore;
	if (beforeChars < keepBefore) {
		keepAfter += keepBefore - beforeChars;
		keepBefore = beforeChars;
	} else if (afterChars < keepAfter) {
		keepBefore += keepAfter - afterChars;
		keepAfter = afterChars;
	}
	return {
		before: keepEnd(before, keepBefore),
		highlight,
		after: keepStart(after, keepAfter),
	};
}

function keepEnd(text: string, keep: number): string {
	const characters = Array.from(text);
	if (characters.length <= keep) {
		return text;
	}
	const cutAt = characters.length - keep;
	let kept = characters.slice(cutAt);
	if (!isSpace(characters[cutAt - 1]) && !isSpace(kept[0])) {
		const space = kept.slice(0, WORD_SLACK).findIndex(isSpace);
		if (space !== -1) {
			kept = kept.slice(space + 1);
		}
	}
	return `…${kept.join('').trimStart()}`;
}

function keepStart(text: string, keep: number): string {
	const characters = Array.from(text);
	if (characters.length <= keep) {
		return text;
	}
	let kept = characters.slice(0, keep);
	if (!isSpace(kept[kept.length - 1]) && !isSpace(characters[keep])) {
		const slackStart = Math.max(0, kept.length - WORD_SLACK);
		const space = kept.slice(slackStart).findLastIndex(isSpace);
		if (space !== -1) {
			kept = kept.slice(0, slackStart + space);
		}
	}
	return `${kept.join('').trimEnd()}…`;
}
