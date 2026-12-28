// The mock host: a built plugin running in Node against a mock of Noura,
// for tests. It implements every interface of noura:plugin from the same
// WIT the plugin was built against, and it refuses what the plugin's
// manifest doesn't declare as Noura does: the call fails with
// `capability-not-declared` and names the capability.
//
// What it doesn't do: check views against Noura's drawing rules, check
// object properties against their schemas, reach the network, run other
// plugins, or ask AI providers. Pass `fetch` and `commands` to answer for
// the network and other plugins. An AI run waits for consent until the
// plugin stops it, as in Noura before you answer its prompt.
import { randomUUID } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import {
	type Capability,
	type Manifest,
	readManifest,
} from '@nouraapp/plugin-cli';

import { type Exports, type Loaded, load } from './component.js';
import {
	type MockObject,
	MockWorkspace,
	instant,
	ulid,
} from './workspace.js';

export type { MockObject, ReadObject } from './workspace.js';

/** A node of a view as a tree: each node holds its children. */
export interface ViewNode {
	id: string;
	kind: { tag: string; val?: unknown };
	children: ViewNode[];
}

/** A rail page, by the plugin's own page ID. */
export interface Page {
	id: string;
	title: string;
}

export interface Command {
	id: string;
	title: string;
	palette: boolean;
	plugins: boolean;
}

export interface Tool {
	name: string;
	description: string;
	inputSchema: string;
}

export interface Request {
	method: 'get' | 'head' | 'post' | 'put' | 'patch' | 'delete';
	url: string;
	headers: { name: string; value: string }[];
	body: Uint8Array;
}

export interface Response {
	status: number;
	url: string;
	headers: { name: string; value: string }[];
	body: Uint8Array;
}

/** An AI provider set up and turned on in Noura's Settings. */
export interface Provider {
	id: string;
	name: string;
	kind: string;
	model: string;
}

/** What a button is for, which picks its icon. */
export type ButtonIcon = import('noura:plugin/buttons@0.1.2').Icon;

/** What a picker shows before its options that have a color. */
export type PickerMark = import('noura:plugin/buttons@0.1.2').PickerMark;

/** What a graph shows. */
export type Picture = import('noura:plugin/graph@0.1.2').Picture;

/** The most of each part a graph holds. */
const GRAPH_LIMITS = { kinds: 32, dots: 50_000, lines: 200_000 } as const;

/** Refuse a picture that Noura doesn't draw, saying why. */
function checkPicture(picture: Picture): void {
	const fail = (val: string): never => {
		throw { tag: 'failed', val };
	};
	for (const what of ['kinds', 'dots', 'lines'] as const) {
		const count = picture[what].length;
		if (count > GRAPH_LIMITS[what]) {
			fail(
				`The graph has ${count} ${what}, and Noura draws at most ${GRAPH_LIMITS[what]}.`,
			);
		}
	}
	const kinds = new Set<string>();
	for (const kind of picture.kinds) {
		if (kind.id === '' || kind.label.trim() === '') {
			fail('A kind of dot in the graph has no ID or no label.');
		}
		if (kinds.has(kind.id)) {
			fail(`The graph has two kinds with the ID ${kind.id}.`);
		}
		kinds.add(kind.id);
	}
	const dots = new Set<string>();
	for (const dot of picture.dots) {
		if (dot.id === '') {
			fail('A dot in the graph has no ID.');
		}
		if (dot.kind >= picture.kinds.length) {
			fail(`The dot ${dot.id} is of a kind the graph doesn't have.`);
		}
		if (dots.has(dot.id)) {
			fail(`The graph has two dots with the ID ${dot.id}.`);
		}
		dots.add(dot.id);
	}
	if (picture.lines.some((ends) => ends.some((end) => end >= dots.size))) {
		fail("A line in the graph leads to a dot it doesn't have.");
	}
}

/** Something the plugin asked Noura to show. */
export type Opening =
	| { kind: 'object'; id: string; placement: 'preview' | 'new-tab' }
	| { kind: 'path'; path: string; placement: 'preview' | 'new-tab' }
	| { kind: 'url'; url: string }
	| { kind: 'page'; page: string }
	| { kind: 'settings'; section: 'plugins' | 'ai' | 'sync' | 'speech' }
	| { kind: 'trash'; id: string };

export interface MockHostOptions {
	/** The plugin's folder, holding `plugin.toml` and the built component. Defaults to the current folder. */
	folder?: string;
	/** The workspace's files, by workspace-relative path. */
	files?: Record<string, string | Uint8Array>;
	/** What the clock reads. Defaults to this computer's clock and time zone. */
	clock?: () => { instant: string; timeZone: string };
	/** The active BCP 47 locale tag. Defaults to `en`. */
	locale?: () => string;
	/** Answers the requests that pass the manifest's `network` hosts. Without it they fail. */
	fetch?: (request: Request) => Response;
	/** Other plugins' commands the plugin may call, by `plugin/command`. A thrown string fails the call. */
	commands?: Record<string, (input: string) => string>;
	/** The AI providers that `ai` lists. Defaults to none. */
	providers?: Provider[];
	/** The plugin's settings that `config` loads at the start, by scope. Defaults to none. */
	settings?: { workspace?: Record<string, unknown>; device?: Record<string, unknown> };
}

/** Where a plugin's settings live: the workspace's, which sync, or this device's. */
export type SettingsScope = 'workspace' | 'device';

/** The largest settings Noura keeps, in bytes. */
const MAX_SETTINGS_BYTES = 1 << 20;

/** A call the manifest doesn't allow: Noura never makes it. */
export class CapabilityError extends Error {
	override name = 'CapabilityError';
	constructor(readonly capability: string) {
		super(
			`plugin.toml doesn't declare the ${capability} capability, so Noura never makes this call.`,
		);
	}
}

/** A command or a tool that failed, with the plugin's message. */
export class PluginFailure extends Error {
	override name = 'PluginFailure';
}

/** What the host offers a plugin, by interface name without its version. */
interface Interfaces {
	'noura:plugin/types': Record<string, never>;
	'noura:plugin/ui': Record<string, never>;
	'noura:plugin/workspace': typeof import('noura:plugin/workspace@0.1.2');
	'noura:plugin/objects': typeof import('noura:plugin/objects@0.1.2');
	'noura:plugin/network': typeof import('noura:plugin/network@0.1.2');
	'noura:plugin/command-calls': typeof import('noura:plugin/command-calls@0.1.2');
	'noura:plugin/clock': typeof import('noura:plugin/clock@0.1.2');
	'noura:plugin/errors': typeof import('noura:plugin/errors@0.1.2');
	'noura:plugin/locale': typeof import('noura:plugin/locale@0.1.2');
	'noura:plugin/buttons': typeof import('noura:plugin/buttons@0.1.2');
	'noura:plugin/links': typeof import('noura:plugin/links@0.1.2');
	'noura:plugin/graph': typeof import('noura:plugin/graph@0.1.2');
	'noura:plugin/navigation': typeof import('noura:plugin/navigation@0.1.2');
	'noura:plugin/ai': typeof import('noura:plugin/ai@0.1.2');
	'noura:plugin/speech': typeof import('noura:plugin/speech@0.1.2');
	'noura:plugin/recording-signals': typeof import('noura:plugin/recording-signals@0.1.2');
	'noura:plugin/global-shortcuts': typeof import('noura:plugin/global-shortcuts@0.1.2');
	'noura:plugin/paste': typeof import('noura:plugin/paste@0.1.2');
	'noura:plugin/menu-bar': typeof import('noura:plugin/menu-bar@0.1.2');
	'noura:plugin/notifications': typeof import('noura:plugin/notifications@0.1.2');
	'noura:plugin/events': typeof import('noura:plugin/events@0.1.2');
	'noura:plugin/config': typeof import('noura:plugin/config@0.1.2');
}

type MenuEntry = import('noura:plugin/menu-bar@0.1.2').Entry;
type RecordingSignals = import('noura:plugin/recording-signals@0.1.2').Signals;
type EntryChange =
	import('noura:plugin/calendar-changes@0.1.2').EntryChange;
type Notification = import('noura:plugin/notifications@0.1.2').Notification;
type KernelEvent = import('noura:plugin/kernel-events@0.1.2').KernelEvent;

type Chat = import('noura:plugin/ai@0.1.2').Chat;
type Orb = import('noura:plugin/ai@0.1.2').Orb;
type Run = import('noura:plugin/ai@0.1.2').Run;
type ChatRequest = import('noura:plugin/ai@0.1.2').Request;
type ToolDefinition = import('noura:plugin/ai@0.1.2').ToolDefinition;

/**
 * The object types Noura keeps for itself, which no plugin registers. The
 * kit's tests check that this list matches plugin-host's.
 */
export const KERNEL_TYPES: readonly string[] = ['note', 'workspace'];

/**
 * Object types Noura holds for one plugin, by that plugin's ID, which no
 * other plugin registers. The kit's tests check that this list matches
 * plugin-host's.
 */
export const PLUGIN_TYPES: Readonly<Record<string, string>> = {
	task: 'tasks',
	project: 'projects',
	chat: 'chat',
	'chat-message': 'chat',
	orb: 'orbs',
	'orb-run': 'orbs',
	transcription: 'transcription',
	transcript: 'transcription',
	'transcription-settings': 'transcription',
	'dictation-settings': 'dictation',
	calendar: 'calendar',
	event: 'calendar',
	'calendar-settings': 'calendar',
};

/**
 * Object types whose files only Noura writes: the plugin that holds one
 * reads its objects, but `objects` refuses a write to them. Chats, Orbs
 * and their runs change through the `ai` interface.
 */
const SERVICE_WRITTEN_TYPES: readonly string[] = ['chat', 'chat-message', 'orb', 'orb-run'];

/** The default Orb's ID: plain chats belong to it. */
const DEFAULT_ORB = 'orb_00000000000000000000000000';

/** The place that is this device, where every run here starts. */
const THIS_DEVICE = 'this-device';

function defaultOrb(): Orb {
	return {
		id: DEFAULT_ORB,
		title: 'Noura',
		revision: '',
		state: 'idle',
		tools: [],
		triggers: [],
	};
}

function refused(capability: string): never {
	throw { tag: 'capability-not-declared', val: capability };
}

function notFound(id: string): never {
	throw { tag: 'not-found', val: id };
}

/**
 * Refuse tool definitions as Noura does: a name that isn't lowercase
 * letters, digits, hyphens and underscores, a name that repeats, or an
 * input schema that isn't a JSON Schema.
 */
/**
 * Noura's own tools, which `workspaceTools` offers after the plugins'
 * tools, as `crates/app-core/src/ai/notes.rs` and `ai/files.rs` define
 * them.
 */
const NOTE_TOOLS: ToolDefinition[] = [
	{
		name: 'read',
		description:
			'Read a note or object in the workspace by its title or link, such as [[Weekly ' +
			'sync]], or by its path. Returns its title, path, revision, properties and Markdown ' +
			"body, a text file's text, a PDF's text by page, or the image a PNG, JPEG, GIF " +
			"or WebP file holds. A PDF's result says which `page` to read next when more follows.",
		inputSchema: JSON.stringify({
			type: 'object',
			properties: {
				link: { type: 'string', minLength: 1 },
				path: { type: 'string', minLength: 1 },
				page: {
					type: 'integer',
					minimum: 1,
					description: 'The page of a PDF to start at, 1 without it.',
				},
			},
			additionalProperties: false,
		}),
	},
	{
		name: 'write',
		description:
			'Create or replace a Markdown or text file in the workspace. Read a file before ' +
			'you replace it. For a note, content without frontmatter replaces its body and keeps ' +
			"its properties. Returns the file's path and new revision.",
		inputSchema: JSON.stringify({
			type: 'object',
			properties: {
				path: {
					type: 'string',
					minLength: 1,
					description: "The file's path in the workspace, such as Notes/Ideas.md.",
				},
				content: { type: 'string' },
			},
			required: ['path', 'content'],
			additionalProperties: false,
		}),
	},
	{
		name: 'edit',
		description:
			'Replace exact text in a file you read. Each oldText must appear exactly once in ' +
			"the file, and every other byte stays as it was. Returns the file's new revision.",
		inputSchema: JSON.stringify({
			type: 'object',
			properties: {
				path: { type: 'string', minLength: 1 },
				edits: {
					type: 'array',
					minItems: 1,
					maxItems: 50,
					items: {
						type: 'object',
						properties: {
							oldText: { type: 'string', minLength: 1 },
							newText: { type: 'string' },
						},
						required: ['oldText', 'newText'],
						additionalProperties: false,
					},
				},
			},
			required: ['path', 'edits'],
			additionalProperties: false,
		}),
	},
	{
		name: 'ask',
		description:
			"Ask the person a question when you can't go on without their answer, then stop. " +
			'Their answer comes as their next message.',
		inputSchema: JSON.stringify({
			type: 'object',
			properties: {
				question: { type: 'string', minLength: 1, maxLength: 1000 },
				choices: {
					type: 'array',
					maxItems: 4,
					items: { type: 'string', minLength: 1, maxLength: 60 },
				},
			},
			required: ['question'],
			additionalProperties: false,
		}),
	},
];

function checkTools(tools: ToolDefinition[]): void {
	const names = new Set<string>();
	for (const tool of tools) {
		if (!/^[a-z0-9_-]{1,64}$/.test(tool.name) || names.has(tool.name)) {
			throw {
				tag: 'failed',
				val: `The tool name “${tool.name}” isn't valid or repeats.`,
			};
		}
		names.add(tool.name);
		let schema: unknown;
		try {
			schema = JSON.parse(tool.inputSchema);
		} catch {
			schema = undefined;
		}
		const isSchema =
			typeof schema === 'boolean' ||
			(typeof schema === 'object' && schema !== null && !Array.isArray(schema));
		if (!isSchema) {
			throw {
				tag: 'failed',
				val: `The input schema of the tool ${tool.name} isn't a JSON Schema.`,
			};
		}
	}
}

/** The flat node list a plugin returns, as a tree from its first node. */
export function tree(
	nodes: {
		id: string;
		kind: { tag: string; val?: unknown };
		children: ArrayLike<number>;
	}[],
): ViewNode {
	const build = (index: number, seen: Set<number>): ViewNode => {
		const node = nodes[index];
		if (!node || seen.has(index)) {
			throw new Error(
				`The view's node list reaches node ${index} twice or doesn't hold it.`,
			);
		}
		seen.add(index);
		return {
			id: node.id,
			kind: clean(node.kind) as ViewNode['kind'],
			children: Array.from(node.children).map((child) => build(child, seen)),
		};
	};
	if (nodes.length === 0) {
		throw new Error('The plugin returned no nodes.');
	}
	return build(0, new Set());
}

/** `value` without its empty options, so `undefined` and `null` compare alike. */
function clean(value: unknown): unknown {
	if (Array.isArray(value)) {
		return value.map(clean);
	}
	if (value && typeof value === 'object' && !(value instanceof Uint8Array)) {
		return Object.fromEntries(
			Object.entries(value)
				.filter(([, field]) => field !== undefined && field !== null)
				.map(([name, field]) => [name, clean(field)]),
		);
	}
	return value;
}

/** The text of every text node in `view`, top to bottom. */
export function texts(view: ViewNode): string[] {
	const found: string[] = [];
	const walk = (node: ViewNode) => {
		if (node.kind.tag === 'text') {
			found.push(node.kind.val as string);
		}
		node.children.forEach(walk);
	};
	walk(view);
	return found;
}

export class MockHost {
	/** The workspace the plugin reads and writes. */
	readonly workspace: MockWorkspace;
	/** What the plugin asked Noura to open or trash, in order. */
	readonly openings: Opening[] = [];
	/** The icon the plugin last gave each button, by node ID. */
	readonly buttonIcons = new Map<string, ButtonIcon>();
	/** The mark the plugin last gave each picker, by node ID. */
	readonly pickerMarks = new Map<string, PickerMark>();
	/** The graph the plugin last drew in each panel, by node ID. */
	readonly graphs = new Map<string, Picture>();
	private exports: Exports | undefined;
	/** The object types the plugin registered. */
	private types = new Set<string>();
	/** Whether the call running answers something you did, so navigation acts. */
	private acting = false;
	/** Whether that was on the plugin's page in Settings. */
	private actingInSettings = false;
	/**
	 * The chats the plugin started, by ID. A chat gets its files once its
	 * first message goes out, which no run here reaches.
	 */
	private readonly startedChats = new Map<string, Chat>();
	/** The plugin's AI runs, by ID. */
	private readonly runs = new Map<string, Run>();
	/** The plugin's tools as the model sees them, read when it starts. */
	private modelTools: ToolDefinition[] = [];
	/** What the plugin pasted, oldest first. */
	readonly pastes: string[] = [];
	/** What the plugin copied, oldest first. */
	readonly copies: string[] = [];
	/** The recording signals the plugin previewed, oldest first. */
	readonly signalPreviews: RecordingSignals[] = [];
	/** The plugin's menu bar entries now. */
	menuEntries: MenuEntry[] = [];
	/** The plugin's notifications that show now, by ID. */
	readonly notifications = new Map<string, Notification>();
	/** The notification that waits for its time, and after how many seconds it shows. */
	waitingNotification: { notification: Notification; seconds: number } | undefined;
	/** How many seconds after the last `view` its page asked to be drawn again. */
	redrawAfter: number | undefined;

	/** The events the plugin emitted, oldest first. The mock host has no
	 * Orbs, so none starts. */
	readonly emitted: { event: string; object?: string }[] = [];
	/** The dictation the plugin kept last. */
	private lastDictation: string | undefined;
	/** The plugin's settings as JSON, by scope. */
	private readonly saved: Partial<Record<SettingsScope, string>> = {};
	/** The settings the plugin last loaded or saved, by scope, so a save over a change fails. */
	private readonly seen: Partial<Record<SettingsScope, string | null>> = {};

	private constructor(
		readonly manifest: Manifest,
		private readonly loaded: Loaded,
		private readonly options: MockHostOptions,
	) {
		this.workspace = new MockWorkspace(options.files);
		for (const scope of ['workspace', 'device'] as const) {
			const settings = options.settings?.[scope];
			if (settings !== undefined) {
				this.saved[scope] = JSON.stringify(settings);
			}
		}
	}

	/** Load the plugin built in `options.folder` and start it. */
	static async create(options: MockHostOptions = {}): Promise<MockHost> {
		const folder = resolve(options.folder ?? '.');
		const manifest = await readManifest(folder);
		let bytes: Uint8Array;
		try {
			bytes = await readFile(join(folder, manifest.entry));
		} catch {
			throw new Error(`${manifest.entry} isn't there. Build the plugin first.`);
		}
		const host = new MockHost(manifest, await load(bytes), options);
		await host.start();
		return host;
	}

	private declares(name: string): boolean {
		return this.manifest.capabilities.some(
			(capability) => capability.name === name,
		);
	}

	private capability(name: string): Capability | undefined {
		return this.manifest.capabilities.find(
			(capability) => capability.name === name,
		);
	}

	private async start(): Promise<void> {
		this.exports = await this.loaded.instantiate(this.imports());
		this.types.clear();
		if (this.declares('object-types')) {
			for (const declared of this.call('objectTypes', 'types') as {
				name: string;
				schema: string;
			}[]) {
				const held = PLUGIN_TYPES[declared.name];
				if (
					!KERNEL_TYPES.includes(declared.name) &&
					(held === undefined || held === this.manifest.id)
				) {
					this.types.add(declared.name);
					this.workspace.registerType(declared.name, declared.schema);
				}
			}
		}
		// The plugin is the only one on in the mock workspace, so its own
		// tools are the workspace's, named as Noura names them for a model.
		this.modelTools = this.declares('tools')
			? (this.call('tools', 'tools') as Tool[])
					.map((tool) => ({
						...tool,
						name: `${this.manifest.id}__${tool.name}`,
					}))
					.filter((tool) => tool.name.length <= 64)
			: [];
	}

	/** Call the export `name` of the interface `face`. */
	private call(face: string, name: string, ...args: unknown[]): unknown {
		const exported = this.exports?.[face]?.[name];
		if (!exported) {
			throw new Error(`The plugin doesn't export ${face}.${name}.`);
		}
		return exported(...args);
	}

	/** Run `call` as Noura runs an answer to something you did. */
	private act<T>(call: () => T): T {
		this.acting = true;
		try {
			return call();
		} finally {
			this.acting = false;
		}
	}

	private needs(capability: string): void {
		if (!this.declares(capability)) {
			throw new CapabilityError(capability);
		}
	}

	/** What the clock reads now. */
	private reading(): { instant: string; timeZone: string } {
		return (
			this.options.clock?.() ?? {
				instant: new Date().toISOString().replace(/\.\d{3}Z$/, 'Z'),
				timeZone: Intl.DateTimeFormat().resolvedOptions().timeZone,
			}
		);
	}

	/**
	 * The host's side of each interface the plugin imports. Its type comes
	 * from the declarations jco generates from the WIT, so the build fails
	 * when the mock leaves out a function of the interface or answers in
	 * another shape.
	 */
	private imports(): Interfaces {
		const workspace = () => {
			if (!this.declares('workspace-read')) {
				refused('workspace-read');
			}
			return this.workspace;
		};
		const objects = (objectType: string) => {
			if (!this.declares('object-types') || !this.types.has(objectType)) {
				refused('object-types');
			}
			return this.workspace;
		};
		const objectsFor = (id: string) => objects(id.split('_')[0] ?? '');
		// Files of a type only Noura writes, such as a chat, change only
		// through its service.
		const objectsToWrite = (objectType: string) => {
			const store = objects(objectType);
			if (SERVICE_WRITTEN_TYPES.includes(objectType)) {
				throw {
					tag: 'failed',
					val: 'Noura writes chats, their messages, Orbs and their runs only through the ai interface.',
				};
			}
			return store;
		};
		const objectsToWriteFor = (id: string) =>
			objectsToWrite(id.split('_')[0] ?? '');
		const ai = () => {
			if (!this.declares('ai')) {
				refused('ai');
			}
		};
		const speech = () => {
			if (!this.declares('speech')) {
				refused('speech');
			}
		};
		// The mock host has web search on, as Noura does, but no model there
		// asks for a search, so web calls fail as Noura's do for a query or
		// address no model asked for. A refusal comes wrapped as `refused`.
		const web = (): never => {
			if (!this.declares('ai')) {
				throw {
					tag: 'refused',
					val: { tag: 'capability-not-declared', val: 'ai' },
				};
			}
			throw {
				tag: 'failed',
				val: {
					code: 'web_call_not_requested',
					message:
						'Noura searches the web or reads a page only when the model asks for that query or address.',
				},
			};
		};
		const providers = () => this.options.providers ?? [];
		const unwritten = (id: string): never => {
			if (!this.startedChats.has(id)) {
				notFound(id);
			}
			throw {
				tag: 'failed',
				val: "Send a first message to save this chat.",
			};
		};
		const run = (id: string) => this.runs.get(id) ?? notFound(id);
		// What `send` and `sendAlong` share: the checks, and the run that works
		// in the chat, if one does.
		const working = (request: ChatRequest) => {
			ai();
			if (!providers().some((provider) => provider.id === request.provider)) {
				notFound(request.provider);
			}
			if (request.message.trim() === '') {
				throw { tag: 'failed', val: 'The message is empty.' };
			}
			checkTools(request.tools);
			if (!this.startedChats.has(request.chat)) {
				notFound(request.chat);
			}
			return [...this.runs.values()].find(
				(known) =>
					known.chat === request.chat && known.status === 'streaming',
			);
		};
		const startRun = (request: ChatRequest): Run => {
			const waiting: Run = {
				id: `run_${randomUUID()}`,
				chat: request.chat,
				provider: request.provider,
				status: 'streaming',
				text: '',
				messageWritten: false,
				toolCalls: [],
			};
			this.runs.set(waiting.id, waiting);
			return { ...waiting };
		};
		// Noura opens and trashes things only in answer to an event in one
		// of the plugin's views or a command you ran from the palette.
		const navigation = (
			refusal = 'Noura opens things only when you act.',
		) => {
			if (!this.declares('views')) {
				refused('views');
			}
			if (!this.acting) {
				throw { tag: 'failed', val: refusal };
			}
		};
		return {
			'noura:plugin/types': {},
			'noura:plugin/ui': {},
			'noura:plugin/workspace': {
				listEntries: () => workspace().listEntries(),
				revision: () =>
					this.declares('workspace-read') ? workspace().revision() : undefined,
				readFile: (path: string) => workspace().readFile(path),
				readObject: (id: string) => workspace().readObject(id),
				readObjectAt: (path: string) => workspace().readObjectAt(path),
				linkTo: (id: string) => workspace().linkTo(id),
				resolveLink: (link: string, from?: string) =>
					workspace().resolveLink(link, from),
				resolveTypedLink: (
					link: string,
					from: string | undefined,
					objectType: string,
				) => workspace().resolveTypedLink(link, from, objectType),
				restrictedFolder: (path: string) => workspace().restrictedFolder(path),
			},
			'noura:plugin/objects': {
				create: (object: Parameters<MockWorkspace['create']>[0]) =>
					objectsToWrite(object.objectType).create(object),
				get: (id: string) => objectsFor(id).get(id),
				list: (objectType: string) => objects(objectType).list(objectType),
				update: (
					id: string,
					revision: string,
					changes: Parameters<MockWorkspace['update']>[2],
				) => objectsToWriteFor(id).update(id, revision, changes),
				moveTo: (id: string, revision: string, path: string) =>
					objectsToWriteFor(id).moveTo(id, revision, path),
				moveFolder: (id: string, revision: string, folder: string) =>
					objectsToWriteFor(id).moveFolder(id, revision, folder, (objectType) => {
						try {
							objectsToWrite(objectType);
							return true;
						} catch {
							return false;
						}
					}),
				createFolder: (folder: string) => {
					if (!this.declares('object-types')) {
						refused('object-types');
					}
					workspace().createFolder(folder);
				},
				renameFolder: (source: string, destination: string) => {
					if (!this.declares('object-types')) {
						refused('object-types');
					}
					workspace().renameFolder(source, destination, (objectType) => {
						try {
							objectsToWrite(objectType);
							return true;
						} catch {
							return false;
						}
					});
				},
				deleteFolder: (folder: string) => {
					if (!this.declares('object-types')) {
						refused('object-types');
					}
					workspace().deleteFolder(folder, (objectType) => {
						try {
							objectsToWrite(objectType);
							return true;
						} catch {
							return false;
						}
					});
				},
				delete: (id: string, revision: string) =>
					objectsToWriteFor(id).delete(id, revision),
			},
			'noura:plugin/network': {
				fetch: (request: Request) => {
					const network = this.capability('network') ?? refused('network');
					let url: URL;
					try {
						url = new URL(request.url);
					} catch {
						throw {
							tag: 'network-refused',
							val: `${request.url} isn't a URL.`,
						};
					}
					if (url.protocol !== 'https:') {
						throw {
							tag: 'network-refused',
							val: 'Noura sends requests only over HTTPS.',
						};
					}
					if (!network.hosts.includes(url.hostname)) {
						throw {
							tag: 'network-refused',
							val: `plugin.toml doesn't list ${url.hostname}.`,
						};
					}
					if (!this.options.fetch) {
						throw {
							tag: 'failed',
							val: 'The mock host has no network. Pass fetch to createMockHost.',
						};
					}
					return this.options.fetch(request);
				},
			},
			'noura:plugin/command-calls': {
				call: (plugin: string, command: string, input: string) => {
					const commands = this.capability('commands') ?? refused('commands');
					const target = `${plugin}/${command}`;
					if (
						!commands.targets.some(
							(allowed) => allowed === plugin || allowed === target,
						)
					) {
						throw { tag: 'target-not-declared', val: target };
					}
					const run = this.options.commands?.[target];
					if (!run) {
						throw { tag: 'target-unavailable', val: target };
					}
					try {
						return run(input);
					} catch (error) {
						throw { tag: 'failed', val: String(error) };
					}
				},
			},
			'noura:plugin/clock': {
				now: () => this.reading(),
				today: () => {
					const { instant, timeZone } = this.reading();
					// Canada writes dates as `YYYY-MM-DD`.
					return new Intl.DateTimeFormat('en-CA', {
						timeZone,
						year: 'numeric',
						month: '2-digit',
						day: '2-digit',
					}).format(new Date(instant));
				},
				redrawAfter: (seconds: number) => {
					this.redrawAfter = Math.max(1, seconds);
				},
			},
			// The mock host throws the error itself, so a test sees it whole.
			'noura:plugin/errors': {
				report: () => {},
			},
			'noura:plugin/locale': {
				current: () => this.options.locale?.() ?? 'en',
			},
			'noura:plugin/buttons': {
				setIcon: (node: string, icon: ButtonIcon) => {
					this.buttonIcons.set(node, icon);
				},
				setPickerMark: (node: string, mark: PickerMark) => {
					this.pickerMarks.set(node, mark);
				},
			},
			'noura:plugin/links': {
				every: () => workspace().links(),
			},
			'noura:plugin/graph': {
				draw: (node: string, picture: Picture) => {
					if (!this.declares('views')) {
						refused('views');
					}
					checkPicture(picture);
					this.graphs.set(node, picture);
				},
			},
			'noura:plugin/navigation': {
				openObject: (id: string, placement: 'preview' | 'new-tab') => {
					navigation();
					this.openings.push({ kind: 'object', id, placement });
				},
				openPath: (path: string, placement: 'preview' | 'new-tab') => {
					navigation();
					this.openings.push({ kind: 'path', path, placement });
				},
				// The mock host draws no links, so there's nothing to keep.
				linksFrom: () => {
					if (!this.declares('views')) {
						refused('views');
					}
				},
				openUrl: (url: string) => {
					navigation();
					this.openings.push({ kind: 'url', url });
				},
				openPage: (page: string) => {
					navigation();
					this.openings.push({ kind: 'page', page });
				},
				openSettings: (section: 'plugins' | 'ai' | 'sync' | 'speech') => {
					// A plugin with a page in Settings may open Settings too.
					if (!this.declares('settings')) {
						navigation();
					} else if (!this.acting) {
						throw { tag: 'failed', val: 'Noura opens things only when you act.' };
					}
					this.openings.push({ kind: 'settings', section });
				},
				trashObject: (id: string) => {
					const store = objectsFor(id);
					navigation(
						'Noura trashes things only when you act.',
					);
					const object = store.get(id);
					store.delete(id, object.revision);
					this.openings.push({ kind: 'trash', id });
				},
			},
			// The mock host asks no provider: a run streams until the plugin
			// stops it, and writes nothing.
			'noura:plugin/ai': {
				providers: () => {
					ai();
					return providers().map((provider) => ({ ...provider }));
				},
				// Each provider's own model, whose reasoning the mock host
				// can't set.
				models: () => {
					ai();
					return providers().map((provider) => ({
						provider: provider.id,
						id: provider.model,
						name: provider.model,
						efforts: [],
					}));
				},
				levels: () => (ai(), []),
				chats: () => {
					ai();
					return [];
				},
				readChat: (id: string) => {
					ai();
					const chat = this.startedChats.get(id) ?? notFound(id);
					return [{ ...chat }, []];
				},
				createChat: () => {
					ai();
					const chat: Chat = {
						id: `chat_${ulid()}`,
						title: 'New chat',
						updated: instant(),
						revision: '',
						retention: 'permanent',
					};
					this.startedChats.set(chat.id, chat);
					return { ...chat };
				},
				send: (request) => {
					if (working(request)) {
						throw {
							tag: 'failed',
							val: 'This chat is still answering your last message.',
						};
					}
					return startRun(request);
				},
				// The run that works in the chat takes the message. Nothing is
				// written here, so `pendingMessages` lists none.
				sendAlong: (request) => {
					const known = working(request);
					return known ? { ...known } : startRun(request);
				},
				answerTools: (id, _results, tools) => {
					ai();
					checkTools(tools);
					run(id);
					// No run here completes, so none waits for tool results.
					throw {
						tag: 'failed',
						val: "This run isn't waiting for tool results.",
					};
				},
				// A chat started here waits for its first message, which never
				// goes out, so it can't change.
				renameChat: (id: string) => {
					ai();
					return unwritten(id);
				},
				setRetention: (id: string) => {
					ai();
					return unwritten(id);
				},
				workspaceTools: () => {
					ai();
					return NOTE_TOOLS.map((tool) => ({
						...tool,
					}));
				},
				runTools: (id: string) => {
					ai();
					run(id);
					// No run here completes, so none has tool calls to run.
					throw {
						tag: 'failed',
						val: 'This run has no tool calls waiting to run.',
					};
				},
				// A chat started here has no message of yours yet, and one that
				// wasn't started isn't here.
				resume: (chat: string) => {
					ai();
					if (!this.startedChats.has(chat)) {
						notFound(chat);
					}
					throw {
						tag: 'failed',
						val: 'This chat has no message of yours to answer again.',
					};
				},
				readRun: (id: string) => {
					ai();
					return { ...run(id) };
				},
				stop: (id: string) => {
					ai();
					const found = run(id);
					if (found.status === 'streaming') {
						found.status = 'cancelled';
					}
				},
				webReady: () => {
					ai();
					return true;
				},
				// The mock host keeps no Orbs: only the default Orb, which
				// plain chats belong to.
				orbs: () => {
					ai();
					return [defaultOrb()];
				},
				createOrb: () => {
					ai();
					throw { tag: 'failed', val: 'The mock host keeps no Orbs.' };
				},
				readOrb: (id: string) => {
					ai();
					if (id !== DEFAULT_ORB) {
						notFound(id);
					}
					return [defaultOrb(), undefined, []];
				},
				orbRuns: (id: string) => {
					ai();
					if (id !== DEFAULT_ORB) {
						notFound(id);
					}
					return [];
				},
				// A chat here never sends a message, so no run changed a file.
				chatRuns: (chat: string) => {
					ai();
					if (!this.startedChats.has(chat)) {
						notFound(chat);
					}
					return [];
				},
				// It holds no message either, so it has nothing to show.
				chatFlow: (chat: string) => {
					ai();
					if (!this.startedChats.has(chat)) {
						notFound(chat);
					}
					return [];
				},
				// Nothing can be attached here, so a composer takes no files.
				attachTo: () => {
					ai();
				},
				attachments: () => (ai(), []),
				pendingMessages: () => (ai(), []),
				undoRun: (id: string) => (ai(), notFound(id)),
				sendToOrb: (id: string) => (ai(), notFound(id)),
				runOrb: (id: string) => (ai(), notFound(id)),
				updateOrb: (id: string) => (ai(), notFound(id)),
				orbLevel: (id: string) => (ai(), notFound(id)),
				setOrbLevel: (id: string) => (ai(), notFound(id)),
				setOrbPaused: (id: string) => (ai(), notFound(id)),
				deleteOrb: (id: string) => (ai(), notFound(id)),
				orbsHeld: () => (ai(), false),
				keepOrbsRunning: () => {
					ai();
				},
				reviewOrb: (id: string) => (ai(), notFound(id)),
				readRunView: (id: string) => (ai(), notFound(id)),
				suggestions: () => {
					ai();
					return [];
				},
				startSuggestion: (id: string) => (ai(), notFound(id)),
				hideSuggestion: (id: string) => (ai(), notFound(id)),
				createOrbFromRequest: () => {
					ai();
					throw { tag: 'failed', val: 'The mock host keeps no Orbs.' };
				},
				suggestionsDue: () => {
					ai();
				},
				toolAsk: (name: string, _args: string) => {
					ai();
					const [plugin = '', tool] = name.split('__');
					if (!tool) {
						return name;
					}
					const label = tool.replace(/[_-]/g, ' ');
					if (plugin === 'noura') {
						return `Searched ${label}`;
					}
					const titled = plugin.charAt(0).toUpperCase() + plugin.slice(1);
					return `Use ${titled}: ${label}`;
				},
				toolStep: (name: string, _args: string, _output: string | undefined, done: boolean) => {
					ai();
					const [plugin = '', tool] = name.split('__');
					if (!tool) {
						return name;
					}
					const label = tool.replace(/[_-]/g, ' ');
					if (plugin === 'noura') {
						return done ? `Used ${label}` : `Using ${label}`;
					}
					const titled = plugin.charAt(0).toUpperCase() + plugin.slice(1);
					return done ? `Used ${titled}: ${label}` : `Using ${titled}: ${label}`;
				},
				// Home lists no rows: a run here never moves past its start.
				home: () => {
					ai();
					const place = { id: THIS_DEVICE, name: 'This computer' };
					return {
						firstRun: this.runs.size === 0,
						needsProvider: providers().length === 0,
						waiting: 0,
						places: [place],
						composerPlace: place,
						running: [],
						done: [],
						scheduled: [],
						suggested: [],
						suggestedMore: false,
					};
				},
				// A run of the default Orb starts a plain chat, as `send` to a
				// new chat does. The mock host keeps no other Orb.
				startRun: (orb: string, message: string, place: string) => {
					ai();
					if (orb !== DEFAULT_ORB) {
						notFound(orb);
					}
					if (place !== THIS_DEVICE) {
						notFound(place);
					}
					if (message.trim() === '') {
						throw { tag: 'failed', val: 'The message is empty.' };
					}
					const provider = providers()[0];
					if (!provider) {
						throw { tag: 'failed', val: 'Set up a model first.' };
					}
					const chat: Chat = {
						id: `chat_${ulid()}`,
						title: 'New chat',
						updated: instant(),
						revision: '',
						retention: 'permanent',
					};
					this.startedChats.set(chat.id, chat);
					const started: Run = {
						id: `run_${randomUUID()}`,
						chat: chat.id,
						provider: provider.id,
						status: 'streaming',
						text: '',
						messageWritten: false,
						toolCalls: [],
					};
					this.runs.set(started.id, started);
					return { ...started };
				},
				signInWithChatgpt: () => {
					ai();
					throw { tag: 'failed', val: "The mock host can't sign in to ChatGPT." };
				},
				webSearch: () => web(),
				webFetch: () => web(),
				// The mock host has no provider to complete with.
				complete: () => {
					if (!this.declares('ai')) {
						throw {
							tag: 'refused',
							val: { tag: 'capability-not-declared', val: 'ai' },
						};
					}
					throw {
						tag: 'failed',
						val: {
							code: 'no_provider',
							message: 'Add an AI provider in Settings first.',
						},
					};
				},
			},
			// The mock host has no microphone and no model, so a recording
			// can't start, and it keeps the last dictation in memory.
			'noura:plugin/speech': {
				models: () => (speech(), []),
				microphones: () => (speech(), []),
				readPreferences: () => (
					speech(),
					{ systemAudio: false }
				),
				setPreferences: () => {
					speech();
					throw { tag: 'failed', val: "The model isn't downloaded." };
				},
				start: () => {
					speech();
					throw { tag: 'failed', val: "The model isn't downloaded." };
				},
				readRecording: (id: string) => (speech(), notFound(id)),
				stop: (id: string) => (speech(), notFound(id)),
				cancel: (id: string) => (speech(), notFound(id)),
				saveAudio: (id: string) => (speech(), notFound(id)),
				keepAudio: (id: string) => (speech(), notFound(id)),
				forget: (id: string) => (speech(), notFound(id)),
				rememberDictation: (text: string) => {
					speech();
					this.lastDictation = text;
				},
				lastDictation: () => (speech(), this.lastDictation),
			},
			'noura:plugin/recording-signals': {
				indicatorAvailable: () => (speech(), true),
				start: () => {
					speech();
					throw { tag: 'failed', val: "The model isn't downloaded." };
				},
				handsFree: (id: string) => (speech(), notFound(id)),
				setNextWaiting: (id: string) => (speech(), notFound(id)),
				finish: (id: string) => (speech(), notFound(id)),
				preview: (signals: RecordingSignals) => {
					speech();
					if (!this.actingInSettings) {
						throw {
							tag: 'failed',
							val: 'Noura previews only when you act in Settings.',
						};
					}
					this.signalPreviews.push({ ...signals });
				},
			},
			'noura:plugin/global-shortcuts': {
				shortcuts: () => {
					if (!this.declares('global-shortcuts')) {
						refused('global-shortcuts');
					}
					return (this.capability('global-shortcuts')?.shortcuts ?? []).map(
						(shortcut) => ({ ...shortcut, registered: true }),
					);
				},
			},
			'noura:plugin/paste': {
				paste: (text: string) => {
					if (!this.declares('paste')) {
						refused('paste');
					}
					if (!this.acting) {
						throw { tag: 'failed', val: 'Noura pastes only when you act.' };
					}
					this.pastes.push(text);
				},
				copy: (text: string) => {
					if (!this.declares('paste')) {
						refused('paste');
					}
					this.copies.push(text);
				},
			},
			'noura:plugin/menu-bar': {
				setEntries: (entries: MenuEntry[]) => {
					if (!this.declares('menu-bar-items')) {
						refused('menu-bar-items');
					}
					this.menuEntries = entries.map((entry) => ({ ...entry }));
				},
			},
			'noura:plugin/config': {
				load: (scope: SettingsScope) => {
					this.seen[scope] = this.saved[scope] ?? null;
					return this.saved[scope];
				},
				save: (scope: SettingsScope, json: string) => {
					let settings: unknown;
					try {
						settings = JSON.parse(json);
					} catch (error) {
						throw { tag: 'settings-invalid', val: `Invalid JSON: ${String(error)}` };
					}
					if (typeof settings !== 'object' || settings === null || Array.isArray(settings)) {
						throw { tag: 'settings-invalid', val: 'Settings must be a JSON object.' };
					}
					if (new TextEncoder().encode(json).length > MAX_SETTINGS_BYTES) {
						throw { tag: 'too-large' };
					}
					const seen = this.seen[scope];
					if (seen !== undefined && seen !== (this.saved[scope] ?? null)) {
						throw { tag: 'settings-changed' };
					}
					this.saved[scope] = JSON.stringify(settings);
					this.seen[scope] = this.saved[scope];
				},
			},
			'noura:plugin/events': {
				emit: (event: string, object?: string) => {
					if (!this.declares('events')) {
						refused('events');
					}
					const declared = this.capability('events')?.events ?? [];
					if (!declared.some((known) => known.id === event)) {
						throw {
							tag: 'failed',
							val: `The manifest declares no event \u201c${event}\u201d.`,
						};
					}
					this.emitted.push(object === undefined ? { event } : { event, object });
				},
			},
			'noura:plugin/notifications': {
				notify: (notification: Notification) => {
					if (!this.declares('notifications')) {
						refused('notifications');
					}
					if (!this.acting) {
						throw {
							tag: 'failed',
							val: 'Noura shows notifications only when you act.',
						};
					}
					this.notifications.set(notification.id, {
						...notification,
						actions: notification.actions.map((action) => ({ ...action })),
					});
				},
				notifyAfter: (notification: Notification, seconds: number) => {
					if (!this.declares('notifications')) {
						refused('notifications');
					}
					if (seconds < 1 || seconds > 86400) {
						throw {
							tag: 'failed',
							val: 'A notification waits from 1 to 86400 seconds.',
						};
					}
					if (!this.acting) {
						throw {
							tag: 'failed',
							val: 'Noura shows notifications only when you act.',
						};
					}
					this.waitingNotification = {
						notification: {
							...notification,
							actions: notification.actions.map((action) => ({ ...action })),
						},
						seconds,
					};
				},
				withdraw: (id: string) => {
					if (!this.declares('notifications')) {
						refused('notifications');
					}
					if (this.waitingNotification?.notification.id === id) {
						this.waitingNotification = undefined;
					}
					this.notifications.delete(id);
				},
			},
		};
	}

	/** The pages the plugin adds to the rail: none without the `views` capability. */
	async pages(): Promise<Page[]> {
		return this.declares('views') ? (this.call('view', 'pages') as Page[]) : [];
	}

	private async page(page: string): Promise<void> {
		this.needs('views');
		if (!(await this.pages()).some((known) => known.id === page)) {
			throw new Error(`The plugin has no page ${page}.`);
		}
	}

	/** The view of the page `page`. */
	async view(page: string): Promise<ViewNode> {
		await this.page(page);
		this.redrawAfter = undefined;
		return tree(this.call('view', 'render', page) as never);
	}

	/** The text of every text node in the page's view, top to bottom. */
	async texts(page: string): Promise<string[]> {
		return texts(await this.view(page));
	}

	/** The section the page adds to the sidebar, or `null` for none. */
	async sidebar(page: string): Promise<ViewNode | null> {
		await this.page(page);
		const nodes = this.call('view', 'sidebar', page) as never[];
		return nodes.length === 0 ? null : tree(nodes);
	}

	/** Rows `start` up to `start + count` of the page's virtual list `node`. */
	async rows(
		page: string,
		node: string,
		start: number,
		count: number,
	): Promise<unknown[]> {
		await this.page(page);
		return clean(
			this.call('view', 'rows', page, node, start, count),
		) as unknown[];
	}

	/** Tell the plugin about `event` in the page's view or its sidebar section. */
	async send(
		page: string,
		event: { tag: string; val?: unknown },
	): Promise<void> {
		await this.page(page);
		this.act(() => this.call('view', 'handleEvent', page, event));
	}

	/**
	 * The entries of the calendar grid `node` on the page that you can move,
	 * by node ID: none when the plugin was built before `calendar-changes`.
	 */
	async changeable(page: string, node: string): Promise<string[]> {
		await this.view(page);
		return this.exports?.['calendarChanges']
			? (this.call('calendarChanges', 'changeable', page, node) as string[])
			: [];
	}

	/**
	 * Move an entry of a calendar grid on the page, as a drag does. An error
	 * the plugin answers with is thrown.
	 */
	async changeEntry(page: string, change: EntryChange): Promise<void> {
		if (!(await this.changeable(page, change.node)).includes(change.entry)) {
			throw new Error(`You can't move the entry ${change.entry}.`);
		}
		this.act(() => this.call('calendarChanges', 'changed', page, change));
	}

	/**
	 * Hand the plugin a kernel event, as Noura does for a shortcut, a menu
	 * bar entry, the microphone, a recording or a run it opened. It counts
	 * as something you did. An event whose capability the manifest doesn't
	 * declare throws a `CapabilityError`.
	 */
	async kernelEvent(event: KernelEvent): Promise<void> {
		const needed =
			event.tag === 'shortcut-pressed' || event.tag === 'shortcut-released'
				? 'global-shortcuts'
				: event.tag === 'menu-item-chosen'
					? 'menu-bar-items'
					: event.tag === 'notification-chosen'
						? 'notifications'
						: event.tag === 'run-opened'
							? 'ai'
							: 'speech';
		this.needs(needed);
		this.act(() => this.call('kernelEvents', 'handleKernelEvent', event));
	}

	/** The plugin's settings in `scope` as they are saved now, or `undefined` when none are. */
	savedSettings(scope: SettingsScope = 'workspace'): Record<string, unknown> | undefined {
		const json = this.saved[scope];
		return json === undefined ? undefined : (JSON.parse(json) as Record<string, unknown>);
	}

	/**
	 * Change the plugin's settings in `scope` from outside it, as your edit
	 * in another app or sync does, or remove them with `undefined`. The
	 * plugin hears it through `config-events`, and its next save over what
	 * it loaded before fails with `settings-changed`.
	 */
	async changeSettings(
		scope: SettingsScope,
		settings: Record<string, unknown> | undefined,
	): Promise<void> {
		if (settings === undefined) {
			delete this.saved[scope];
		} else {
			this.saved[scope] = JSON.stringify(settings);
		}
		this.call('configEvents', 'configChanged', scope);
	}

	/** Show the notification that waits, as when its time comes. */
	showWaitingNotification(): void {
		const waiting = this.waitingNotification;
		if (!waiting) {
			throw new Error('No notification waits.');
		}
		this.waitingNotification = undefined;
		this.notifications.set(waiting.notification.id, waiting.notification);
	}

	/**
	 * Choose the notification `id` that shows, or its action `action`, as
	 * you would in the notification center. The notification goes, and
	 * the plugin hears a `notification-chosen` kernel event.
	 */
	async chooseNotification(id: string, action?: string): Promise<void> {
		if (!this.notifications.delete(id)) {
			throw new Error(`The notification ${id} doesn't show.`);
		}
		await this.kernelEvent({
			tag: 'notification-chosen',
			val: { id, action },
		});
	}

	/** Press the button `node` in the page's view. */
	async press(page: string, node: string): Promise<void> {
		await this.send(page, { tag: 'pressed', val: node });
	}

	/** The commands the plugin offers: none without the `commands` capability. */
	async commands(): Promise<Command[]> {
		return this.declares('commands')
			? (this.call('commands', 'commands') as Command[])
			: [];
	}

	/** Run the command `id` as the command palette does, with empty input. */
	async runCommand(id: string): Promise<string> {
		this.needs('commands');
		return this.act(() =>
			this.answer(() => this.call('commands', 'run', id, '')),
		);
	}

	/** Run the command `id` with `input`, as another plugin calls it. */
	async callCommand(id: string, input: string): Promise<string> {
		this.needs('commands');
		const offered = (await this.commands()).find(
			(command) => command.id === id,
		);
		if (!offered?.plugins) {
			throw new Error(`The plugin doesn't offer ${id} to other plugins.`);
		}
		return this.answer(() => this.call('commands', 'run', id, input));
	}

	/** The plugin's Inbox sections: none without the `inbox-sections` capability. */
	async inboxSections(): Promise<Page[]> {
		return this.declares('inbox-sections')
			? (this.call('inbox', 'sections') as Page[])
			: [];
	}

	async inboxSection(section: string): Promise<ViewNode> {
		this.needs('inbox-sections');
		return tree(this.call('inbox', 'renderSection', section) as never);
	}

	async sendInbox(
		section: string,
		event: { tag: string; val?: unknown },
	): Promise<void> {
		this.needs('inbox-sections');
		this.act(() => this.call('inbox', 'handleSectionEvent', section, event));
	}

	/** The title of the plugin's Settings page, or `null` for none. */
	async settingsPage(): Promise<string | null> {
		return this.declares('settings')
			? ((this.call('settings', 'page') as string | undefined) ?? null)
			: null;
	}

	async settings(): Promise<ViewNode> {
		this.needs('settings');
		return tree(this.call('settings', 'renderSettings') as never);
	}

	async sendSettings(event: { tag: string; val?: unknown }): Promise<void> {
		this.needs('settings');
		this.actingInSettings = true;
		try {
			this.act(() => this.call('settings', 'handleSettingsEvent', event));
		} finally {
			this.actingInSettings = false;
		}
	}

	/** The tools the plugin offers: none without the `tools` capability. */
	async tools(): Promise<Tool[]> {
		return this.declares('tools')
			? (this.call('tools', 'tools') as Tool[])
			: [];
	}

	/** Call the tool `name` with `args`, a value or its JSON text. */
	async callTool(name: string, args: unknown): Promise<string> {
		this.needs('tools');
		if (!(await this.tools()).some((tool) => tool.name === name)) {
			throw new Error(`The plugin has no tool ${name}.`);
		}
		const text = typeof args === 'string' ? args : JSON.stringify(args);
		return this.answer(() => this.call('tools', 'callTool', name, text));
	}

	/** The object types the plugin registered. */
	async objectTypes(): Promise<string[]> {
		return [...this.types].sort();
	}

	/**
	 * The properties panel of the object `id`. A plugin that returns no nodes
	 * shows no panel, as one that returns a root panel with no children does.
	 */
	async panel(id: string): Promise<ViewNode> {
		this.needs('object-types');
		const nodes = this.call('objectTypes', 'renderPanel', id) as never[];
		return nodes.length === 0
			? { id: 'panel', kind: { tag: 'panel' }, children: [] }
			: tree(nodes);
	}

	async sendPanel(
		id: string,
		event: { tag: string; val?: unknown },
	): Promise<void> {
		this.needs('object-types');
		this.act(() => this.call('objectTypes', 'handlePanelEvent', id, event));
	}

	/** The objects of the plugin's types now. */
	objects(): MockObject[] {
		return [...this.workspace.objects.values()];
	}

	/** Remove the files the host wrote to load the plugin. */
	async close(): Promise<void> {
		await this.loaded.dispose();
	}

	/** A command's or a tool's answer, or its failure as a {@link PluginFailure}. */
	private answer(run: () => unknown): string {
		try {
			return run() as string;
		} catch (error) {
			const payload = (error as { payload?: unknown }).payload;
			if (typeof payload === 'string') {
				throw new PluginFailure(payload);
			}
			throw error;
		}
	}
}

/** Load the plugin built in `options.folder`, the current folder by default, and start it. */
export function createMockHost(
	options: MockHostOptions = {},
): Promise<MockHost> {
	return MockHost.create(options);
}
