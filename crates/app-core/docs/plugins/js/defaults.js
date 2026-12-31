// Default exports for Noura plugins built with componentize-qjs.
// Adapted from Noura's MIT-licensed sdk/typescript/packages/plugin-cli/src/build.ts.

import { now } from 'noura:plugin/clock@0.1.3';
import { report } from 'noura:plugin/errors@0.1.3';
import { written } from './dates.js';
import { URL, URLSearchParams } from './url.js';

const nothing = () => [];
const ignore = () => {};
const none = () => undefined;

// Noura gives plugins no console, so install a quiet stub if absent.
if (typeof globalThis.console === 'undefined') {
	globalThis.console = new Proxy({}, { get: () => ignore });
}

// The engine has no TextDecoder or TextEncoder, which reading an answer from
// the network needs. These do UTF-8, with U+FFFD for each byte that isn't.
if (typeof globalThis.TextDecoder === 'undefined') {
	globalThis.TextDecoder = class {
		decode(input = new Uint8Array()) {
			const bytes = ArrayBuffer.isView(input)
				? new Uint8Array(input.buffer, input.byteOffset, input.byteLength)
				: new Uint8Array(input);
			let text = '';
			let codes = [];
			let at = bytes[0] === 0xef && bytes[1] === 0xbb && bytes[2] === 0xbf ? 3 : 0;
			while (at < bytes.length) {
				const first = bytes[at++];
				let code = first;
				if (first >= 0x80) {
					const more = first >= 0xf0 ? 3 : first >= 0xe0 ? 2 : 1;
					const least = [0, 0x80, 0x800, 0x10000][more];
					code = first & (0x3f >> more);
					let read = 0;
					while (read < more && (bytes[at + read] & 0xc0) === 0x80) {
						code = (code << 6) | (bytes[at + read++] & 0x3f);
					}
					const valid =
						first >= 0xc2 &&
						first <= 0xf4 &&
						read === more &&
						code >= least &&
						code <= 0x10ffff &&
						(code < 0xd800 || code > 0xdfff);
					if (valid) at += more;
					else code = 0xfffd;
				}
				codes.push(code);
				if (codes.length === 4096) {
					text += String.fromCodePoint(...codes);
					codes = [];
				}
			}
			return text + String.fromCodePoint(...codes);
		}
	};
}
if (typeof globalThis.TextEncoder === 'undefined') {
	globalThis.TextEncoder = class {
		encode(text = '') {
			const bytes = [];
			for (const character of String(text)) {
				let code = character.codePointAt(0);
				if (code >= 0xd800 && code <= 0xdfff) code = 0xfffd;
				if (code < 0x80) bytes.push(code);
				else if (code < 0x800) bytes.push(0xc0 | (code >> 6), 0x80 | (code & 0x3f));
				else if (code < 0x10000)
					bytes.push(0xe0 | (code >> 12), 0x80 | ((code >> 6) & 0x3f), 0x80 | (code & 0x3f));
				else
					bytes.push(
						0xf0 | (code >> 18),
						0x80 | ((code >> 12) & 0x3f),
						0x80 | ((code >> 6) & 0x3f),
						0x80 | (code & 0x3f),
					);
			}
			return new Uint8Array(bytes);
		}
	};
}

globalThis.URL ??= URL;
globalThis.URLSearchParams ??= URLSearchParams;

// The engine's own clock stops the plugin, so the time comes from Noura.
const RealDate = Date;
const time = () => RealDate.parse(now().instant);
globalThis.Date = new Proxy(RealDate, {
	construct: (date, given, made) =>
		Reflect.construct(date, given.length > 0 ? given : [time()], made),
	apply: () => new RealDate(time()).toString(),
	get: (date, name) => (name === 'now' ? time : date[name]),
});
RealDate.prototype.constructor = globalThis.Date;
RealDate.prototype.toLocaleDateString = function (tag, options) {
	return written(this, options, tag);
};
globalThis.performance = { now: time };

// The engine starts every plugin with the same random numbers.
let seed;
Math.random = () => {
	seed ??= time() % 4294967296;
	seed = (seed + 0x6d2b79f5) | 0;
	let mixed = Math.imul(seed ^ (seed >>> 15), 1 | seed);
	mixed = (mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed)) ^ mixed;
	return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
};

// Values a plugin holds: plain objects, lists, dates, maps and sets.
globalThis.structuredClone ??= (value) => {
	if (typeof value !== 'object' || value === null) return value;
	if (Array.isArray(value)) return value.map(structuredClone);
	if (value instanceof RealDate) return new RealDate(value.getTime());
	if (value instanceof Map) return new Map([...value].map(structuredClone));
	if (value instanceof Set) return new Set([...value].map(structuredClone));
	return Object.fromEntries(
		Object.entries(value).map(([name, held]) => [name, structuredClone(held)]),
	);
};

// What an error says and where it happened, on one line.
function said(error) {
	const { payload } = error ?? {};
	const what =
		payload !== undefined
			? `Noura answered ${typeof payload === 'string' ? payload : JSON.stringify(payload)}`
			: error?.message
				? `${error.name}: ${error.message}`
				: String(error);
	const where = /\b([\w-]+\.js:\d+)/.exec(
		String(error?.stack ?? '')
			.split('\n')
			.find((line) => line.includes('plugin.js:')) ?? '',
	);
	return where ? `${what} (${where[1]})` : what;
}

// Lists a call must return. Leaving one out would fail without a reason.
const LISTS = [
	'pages render sidebar rows types renderPanel commands sections renderSection',
	'renderSettings tools upcoming',
]
	.join(' ')
	.split(' ');

// `call`, which tells Noura why it failed when it does.
const told =
	(name, call) =>
	(...given) => {
		try {
			const answer = call(...given);
			if (typeof answer?.then === 'function') {
				throw new Error(`${name} is async. Calls to Noura return their answer at once.`);
			}
			if (LISTS.includes(name) && !Array.isArray(answer)) {
				throw new Error(`${name} must return a list. Return draw(root) from a view.`);
			}
			return answer;
		} catch (error) {
			report(said(error));
			throw error;
		}
	};

export function wrap(plugin) {
	const exported = (name) => plugin[name];
	const part = (offered, defaults) =>
		Object.fromEntries(
			Object.entries(defaults).map(([name, fallback]) => [
				name,
				typeof offered?.[name] === 'function'
					? told(name, offered[name].bind(offered))
					: fallback,
			]),
		);

	return {
		view: part(exported('view'), {
			pages: nothing,
			render: nothing,
			sidebar: nothing,
			rows: nothing,
			handleEvent: ignore,
		}),
		objectTypes: part(exported('objectTypes'), {
			types: nothing,
			renderPanel: nothing,
			handlePanelEvent: ignore,
		}),
		commands: part(exported('commands'), {
			commands: nothing,
			run: (id) => {
				throw `The plugin has no command ${id}.`;
			},
		}),
		inbox: part(exported('inbox'), {
			sections: nothing,
			renderSection: nothing,
			handleSectionEvent: ignore,
		}),
		settings: part(exported('settings'), {
			page: none,
			renderSettings: nothing,
			handleSettingsEvent: ignore,
		}),
		kernelEvents: part(exported('kernelEvents'), {
			handleKernelEvent: ignore,
		}),
		configEvents: part(exported('configEvents'), {
			configChanged: ignore,
		}),
		calendarChanges: part(exported('calendarChanges'), {
			changeable: nothing,
			changed: ignore,
		}),
		reminders: part(exported('reminders'), {
			upcoming: nothing,
			acted: ignore,
		}),
		tools: part(exported('tools'), {
			tools: nothing,
			callTool: (name) => {
				throw `The plugin has no tool ${name}.`;
			},
		}),
	};
}
