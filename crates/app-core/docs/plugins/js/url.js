// `URL` and `URLSearchParams`, which the engine lacks: enough to build and
// read the web addresses a plugin sends requests to.
const decode = (text) => {
	try {
		return decodeURIComponent(text.replace(/\+/g, ' '));
	} catch {
		return text;
	}
};
const encode = (text) =>
	encodeURIComponent(text)
		.replace(/%20/g, '+')
		.replace(/[!'()~]/g, (c) => `%${c.charCodeAt(0).toString(16).toUpperCase()}`);

export class URLSearchParams {
	#pairs = [];
	#changed = () => {};

	constructor(from = '', changed) {
		if (changed) this.#changed = changed;
		if (typeof from === 'string') {
			for (const pair of from.replace(/^\?/, '').split('&').filter(Boolean)) {
				const at = pair.indexOf('=');
				this.#pairs.push(
					at < 0 ? [decode(pair), ''] : [decode(pair.slice(0, at)), decode(pair.slice(at + 1))],
				);
			}
		} else {
			const pairs = typeof from[Symbol.iterator] === 'function' ? from : Object.entries(from);
			for (const [name, value] of pairs) this.#pairs.push([String(name), String(value)]);
		}
	}
	append(name, value) {
		this.#pairs.push([String(name), String(value)]);
		this.#changed();
	}
	set(name, value) {
		const at = this.#pairs.findIndex(([known]) => known === name);
		if (at < 0) return this.append(name, value);
		this.#pairs = this.#pairs.filter(([known], index) => known !== name || index === at);
		this.#pairs[at] = [String(name), String(value)];
		this.#changed();
	}
	delete(name) {
		this.#pairs = this.#pairs.filter(([known]) => known !== name);
		this.#changed();
	}
	get(name) {
		return this.#pairs.find(([known]) => known === name)?.[1] ?? null;
	}
	getAll(name) {
		return this.#pairs.filter(([known]) => known === name).map(([, value]) => value);
	}
	has(name) {
		return this.#pairs.some(([known]) => known === name);
	}
	forEach(each) {
		for (const [name, value] of this.#pairs) each(value, name, this);
	}
	entries() {
		return this.#pairs.map((pair) => [...pair])[Symbol.iterator]();
	}
	keys() {
		return this.#pairs.map(([name]) => name)[Symbol.iterator]();
	}
	values() {
		return this.#pairs.map(([, value]) => value)[Symbol.iterator]();
	}
	[Symbol.iterator]() {
		return this.entries();
	}
	toString() {
		return this.#pairs.map(([name, value]) => `${encode(name)}=${encode(value)}`).join('&');
	}
}

const WHOLE = /^([a-z][a-z0-9+.-]*:)\/\/([^/?#]*)([^?#]*)(\?[^#]*)?(#.*)?$/i;
// Spaces and letters outside ASCII are written as they are sent.
const sent = (text) => text.replace(/[^\x21-\x7e]+|["<>`{}]/g, (part) => encodeURIComponent(part));

function straight(path) {
	const kept = [];
	const steps = path.split('/').slice(1);
	steps.forEach((step, index) => {
		const last = index === steps.length - 1;
		if (step === '..') kept.pop();
		if (step !== '..' && step !== '.') kept.push(step);
		else if (last) kept.push('');
	});
	return `/${kept.join('/')}`;
}

export class URL {
	constructor(address, base) {
		let text = String(address).trim();
		if (!WHOLE.test(text) && base !== undefined) {
			const from = new URL(base);
			if (text.startsWith('//')) text = from.protocol + text;
			else if (text.startsWith('/')) text = from.origin + text;
			else if (text.startsWith('?')) text = from.origin + from.pathname + text;
			else if (text.startsWith('#')) text = from.origin + from.pathname + from.search + text;
			else text = from.origin + from.pathname.replace(/[^/]*$/, '') + text;
		}
		const found = WHOLE.exec(text);
		if (!found || !found[2]) throw new TypeError(`Invalid URL: ${address}`);
		const [, protocol, authority, path, search = '', hash = ''] = found;
		this.protocol = protocol.toLowerCase();
		const host = authority.slice(authority.lastIndexOf('@') + 1).toLowerCase();
		const [, hostname, port = ''] = /^(.*?)(?::(\d*))?$/.exec(host);
		const usual = { 'https:': '443', 'http:': '80' }[this.protocol];
		this.hostname = hostname;
		this.port = port === usual ? '' : port;
		this.pathname = straight(sent(path || '/'));
		this.search = search === '?' ? '' : sent(search);
		this.hash = hash === '#' ? '' : sent(hash);
		this.searchParams = new URLSearchParams(this.search, () => {
			const query = this.searchParams.toString();
			this.search = query && `?${query}`;
		});
	}
	get host() {
		return this.port ? `${this.hostname}:${this.port}` : this.hostname;
	}
	get origin() {
		return `${this.protocol}//${this.host}`;
	}
	get href() {
		return this.origin + this.pathname + this.search + this.hash;
	}
	toString() {
		return this.href;
	}
	toJSON() {
		return this.href;
	}
	static canParse(address, base) {
		try {
			return Boolean(new URL(address, base));
		} catch {
			return false;
		}
	}
}
