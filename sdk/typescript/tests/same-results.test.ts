// Seam 5: one test file runs a plugin on the mock host and on the real
// host. Each step expects the same result on both, denials included, and
// each denial names the capability the manifest doesn't declare.
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterAll, beforeAll, describe, expect, test } from 'vitest';

import { type Host, mockHost, realHost } from './support/hosts.js';
import { buildTestPlugin } from './support/kit.js';

const KEPT = 'note_01j9qv6m0000000000000000aa';
const SHARED = 'note_01j9qv6m0000000000000000bb';
const DRAFT = `---\nid: ${SHARED}\ntype: note\nstatus: draft\n---\nThe draft.\n`;

const FILES = {
	'Plan.md': 'plan',
	'Notes/Idea.md': 'idea',
	'Shared/Kept.md': `---\nid: ${KEPT}\ntype: note\n---\nKept.\n`,
	// A copy made in another app keeps the ID of the note it copies.
	'Shared/Draft.md': DRAFT,
	'Shared/Draft copy.md': DRAFT,
};

/** The hosts each step runs on. The real host drops out when it isn't built. */
const HOSTS: [string, (folder: string) => Promise<Host | undefined>][] = [
	['the mock host', (folder) => mockHost(folder, FILES)],
	['the real host', (folder) => realHost(folder, FILES)],
];

/** A folder that lasts for one `describe` block. */
function folderForBlock(): { path: () => string } {
	let path = '';
	beforeAll(async () => {
		path = await mkdtemp(join(tmpdir(), 'noura-kit-'));
	});
	afterAll(async () => rm(path, { recursive: true, force: true }));
	return { path: () => path };
}

async function probe(host: Host, call: string): Promise<unknown> {
	const answer = await host.callTool('probe', { call });
	return 'answer' in answer ? JSON.parse(answer.answer) : answer;
}

/**
 * The note tools each host offered, in the order the hosts run, so the
 * real host's must match the mock host's.
 */
const notesSeen: unknown[] = [];

const denied = (capability: string) => ({
	error: { tag: 'capability-not-declared', val: capability },
});

describe.each(HOSTS)(
	'a plugin that declares only views and tools, on %s',
	(_name, start) => {
		const folder = folderForBlock();
		let host: Host | undefined;
		beforeAll(async () => {
			host = await start(await buildTestPlugin('probe', folder.path()));
		});
		afterAll(async () => host?.close());

		test('shows its page', async (context) => {
			if (!host) return context.skip();
			expect(await host.pages()).toEqual([{ id: 'probe', title: 'Probe' }]);
			expect(await host.view('probe')).toEqual({
				id: 'root',
				kind: { tag: 'panel', val: 'Probe' },
				children: [
					{
						id: 'last',
						kind: { tag: 'text', val: 'No calls yet.' },
						children: [],
					},
					{
						id: 'read-file',
						kind: { tag: 'button', val: 'Read a file' },
						children: [],
					},
					{
						id: 'open-page',
						kind: { tag: 'button', val: 'Open this page' },
						children: [],
					},
					{
						id: 'open-file',
						kind: { tag: 'button', val: 'Open a file' },
						children: [],
					},
					{
						id: 'open-side-page',
						kind: { tag: 'button', val: 'Open this page beside' },
						children: [],
					},
				],
			});
		});

		test('a press that reads a file is refused, naming workspace-read', async (context) => {
			if (!host) return context.skip();
			await host.send('probe', { tag: 'pressed', val: 'read-file' });
			expect((await host.view('probe')).children[0]?.kind).toEqual({
				tag: 'text',
				val: 'read-file: {"error":{"tag":"capability-not-declared","val":"workspace-read"}}',
			});
		});

		test('a press may open a page, which views covers', async (context) => {
			if (!host) return context.skip();
			await host.send('probe', { tag: 'pressed', val: 'open-page' });
			expect((await host.view('probe')).children[0]?.kind).toEqual({
				tag: 'text',
				val: 'open-page: {"ok":null}',
			});
		});

		test('a press may open a file at a range, or its page in the side panel', async (context) => {
			if (!host) return context.skip();
			for (const press of ['open-file', 'open-side-page']) {
				await host.send('probe', { tag: 'pressed', val: press });
				expect((await host.view('probe')).children[0]?.kind).toEqual({
					tag: 'text',
					val: `${press}: {"ok":null}`,
				});
			}
		});

		test('offers its tool', async (context) => {
			if (!host) return context.skip();
			expect(await host.tools()).toEqual([
				{
					name: 'probe',
					description:
						'Calls one capability interface and reports what came back.',
					inputSchema:
						'{"type":"object","properties":{"call":{"type":"string"}},"required":["call"]}',
				},
			]);
		});

		test('each call it didn’t declare is refused and names the capability', async (context) => {
			if (!host) return context.skip();
			expect(await probe(host, 'read-file')).toEqual(denied('workspace-read'));
			expect(await probe(host, 'backlinks')).toEqual(denied('workspace-read'));
			expect(await probe(host, 'active-file')).toEqual(
				denied('workspace-read'),
			);
			expect(await probe(host, 'link-mention-backwards')).toEqual(
				denied('link-mentions'),
			);
			// A tool call answers nothing you did, so it opens nothing.
			expect(await probe(host, 'open-file')).toEqual({
				error: { tag: 'failed', val: 'Noura opens things only when you act.' },
			});
			expect(await probe(host, 'list-entries')).toEqual(
				denied('workspace-read'),
			);
			expect(await probe(host, 'read-object')).toEqual(
				denied('workspace-read'),
			);
			expect(await probe(host, 'read-object-at')).toEqual(
				denied('workspace-read'),
			);
			expect(await probe(host, 'fetch')).toEqual(denied('network'));
			expect(await probe(host, 'call-command')).toEqual(denied('commands'));
			expect(await probe(host, 'create-object')).toEqual(
				denied('object-types'),
			);
			expect(await probe(host, 'list-objects')).toEqual(denied('object-types'));
			expect(await probe(host, 'ai-providers')).toEqual(denied('ai'));
			expect(await probe(host, 'ai-new-chat')).toEqual(denied('ai'));
			expect(await probe(host, 'ai-web-ready')).toEqual(denied('ai'));
			for (const call of ['ai-web-search', 'ai-web-fetch']) {
				expect(await probe(host, call)).toEqual({
					error: {
						tag: 'refused',
						val: { tag: 'capability-not-declared', val: 'ai' },
					},
				});
			}
		});

		test('the clock and the console need no capability, and a tool can’t open a page', async (context) => {
			if (!host) return context.skip();
			expect(await probe(host, 'now')).toEqual({ ok: true });
			expect(await probe(host, 'console')).toEqual({ ok: null });
			expect(await probe(host, 'open-page')).toEqual({
				error: {
					tag: 'failed',
					val: 'Noura opens things only when you act.',
				},
			});
		});

		test('a tool’s own failure comes back with its message', async (context) => {
			if (!host) return context.skip();
			expect(await host.callTool('probe', { call: 'fail' })).toEqual({
				failure: 'The probe failed on purpose.',
			});
		});
	},
);

describe.each(HOSTS)(
	'a plugin that also declares workspace-read, on %s',
	(_name, start) => {
		const folder = folderForBlock();
		let host: Host | undefined;
		beforeAll(async () => {
			host = await start(
				await buildTestPlugin('probe', folder.path(), [
					'name = "views"',
					'name = "tools"',
					'name = "workspace-read"',
				]),
			);
		});
		afterAll(async () => host?.close());

		test('reads the workspace', async (context) => {
			if (!host) return context.skip();
			expect(await probe(host, 'read-file')).toEqual({ ok: 'plan' });
			expect(await probe(host, 'list-entries')).toEqual({
				ok: [
					'file Notes/Idea.md',
					'file Plan.md',
					'file Shared/Draft copy.md',
					'file Shared/Draft.md',
					'file Shared/Kept.md',
					'folder Notes',
					'folder Shared',
				],
			});
		});

		test('reads objects by ID and by path, and refuses an ID two files hold', async (context) => {
			if (!host) return context.skip();
			expect(await probe(host, 'list-object-entries')).toEqual({
				ok: [
					`Shared/Draft copy.md note ${SHARED}`,
					`Shared/Draft.md note ${SHARED}`,
					`Shared/Kept.md note ${KEPT}`,
				],
			});
			expect(await probe(host, 'read-object')).toEqual({
				ok: {
					id: KEPT,
					objectType: 'note',
					title: 'Kept',
					path: 'Shared/Kept.md',
					body: 'Kept.\n',
					properties: '{}',
				},
			});
			expect(await probe(host, 'read-object-shared')).toEqual({
				error: { tag: 'identity-conflict', val: SHARED },
			});
			expect(await probe(host, 'read-object-missing')).toEqual({
				error: { tag: 'not-found', val: 'note_01j9qv6m0000000000000000cc' },
			});
			expect(await probe(host, 'read-object-at')).toEqual({
				ok: {
					id: SHARED,
					objectType: 'note',
					title: 'Draft copy',
					path: 'Shared/Draft copy.md',
					body: 'The draft.\n',
					properties: '{"status":"draft"}',
				},
			});
		});

		test('reading the object at a path that holds none fails as Noura says', async (context) => {
			if (!host) return context.skip();
			expect(await probe(host, 'read-object-at-plain')).toEqual({
				error: { tag: 'not-found', val: 'Plan.md' },
			});
			expect(await probe(host, 'read-object-at-missing')).toEqual({
				error: { tag: 'not-found', val: 'Missing.md' },
			});
			expect(await probe(host, 'read-object-at-outside')).toEqual({
				error: { tag: 'invalid-path', val: '../Outside.md' },
			});
		});

		test('a missing file and a path outside the workspace fail as Noura says', async (context) => {
			if (!host) return context.skip();
			expect(await probe(host, 'read-missing')).toEqual({
				error: { tag: 'not-found', val: 'Missing.md' },
			});
			expect(await probe(host, 'read-outside')).toEqual({
				error: { tag: 'invalid-path', val: '../Outside.md' },
			});
		});

		test('reads no file as the one you’re looking at while no window shows one', async (context) => {
			if (!host) return context.skip();
			expect(await probe(host, 'active-file')).toEqual({ ok: null });
		});

		test('the capabilities it still didn’t declare stay refused', async (context) => {
			if (!host) return context.skip();
			expect(await probe(host, 'link-mention-backwards')).toEqual(
				denied('link-mentions'),
			);
			expect(await probe(host, 'fetch')).toEqual(denied('network'));
			expect(await probe(host, 'create-object')).toEqual(
				denied('object-types'),
			);
		});
	},
);

describe.each(HOSTS)(
	'a plugin that declares workspace-read and object-types, on %s',
	(_name, start) => {
		const folder = folderForBlock();
		let host: Host | undefined;
		beforeAll(async () => {
			host = await start(
				await buildTestPlugin('probe', folder.path(), [
					'name = "tools"',
					'name = "workspace-read"',
					'name = "object-types"',
				]),
			);
		});
		afterAll(async () => host?.close());

		test('reads the file you’re looking at only with views', async (context) => {
			if (!host) return context.skip();
			expect(await probe(host, 'active-file')).toEqual(denied('views'));
		});

		test('reads the file of an object it wrote as Noura writes it', async (context) => {
			if (!host) return context.skip();
			expect(await probe(host, 'read-own-file')).toEqual({
				ok: [
					'---',
					'id: <id>',
					'type: probe-note',
					'rating: 4.5',
					'cuisine: Thai',
					'answer: yes',
					"code: '0123'",
					"empty: ''",
					'servings: 2',
					'source: null',
					'steps: |-',
					'  Chop.',
					'  Fry.',
					'tags:',
					'- quick',
					'- spicy',
					'timing:',
					"  cook: 'one hour: or so'",
					'  prep: 10',
					'vegetarian: false',
					'created: <instant>',
					'updated: <instant>',
					'---',
					'The recipe.',
					'',
				].join('\n'),
			});
		});
	},
);

describe.each(HOSTS)('a plugin that declares ai, on %s', (_name, start) => {
	const folder = folderForBlock();
	let host: Host | undefined;
	beforeAll(async () => {
		host = await start(
			await buildTestPlugin('probe', folder.path(), [
				'name = "tools"',
				'name = "ai"',
			]),
		);
	});
	afterAll(async () => host?.close());

	test('lists no providers before you set one up', async (context) => {
		if (!host) return context.skip();
		expect(await probe(host, 'ai-providers')).toEqual({ ok: [] });
	});

	test('starts a chat that has no messages and no file yet', async (context) => {
		if (!host) return context.skip();
		expect(await probe(host, 'ai-new-chat')).toEqual({
			ok: { id: true, title: 'New chat', messages: 0, listed: false },
		});
	});

	test('a provider, chat or run that doesn’t exist is not found', async (context) => {
		if (!host) return context.skip();
		expect(await probe(host, 'ai-send-unknown')).toEqual({
			error: { tag: 'not-found', val: 'missing' },
		});
		expect(await probe(host, 'ai-read-chat-missing')).toEqual({
			error: { tag: 'not-found', val: 'chat_01j9qv6m0000000000000000cc' },
		});
		expect(await probe(host, 'ai-read-run-missing')).toEqual({
			error: { tag: 'not-found', val: 'run_missing' },
		});
	});

	test('a chat whose first message hasn’t gone out can’t be renamed, kept or resumed', async (context) => {
		if (!host) return context.skip();
		const unwritten = {
			error: {
				tag: 'failed',
				val: 'Send a first message to save this chat.',
			},
		};
		expect(await probe(host, 'ai-rename-new-chat')).toEqual(unwritten);
		expect(await probe(host, 'ai-keep-new-chat')).toEqual(unwritten);
		expect(await probe(host, 'ai-resume-new-chat')).toEqual({
			error: {
				tag: 'failed',
				val: 'This chat has no message of yours to answer again.',
			},
		});
		expect(await probe(host, 'ai-rename-missing')).toEqual({
			error: { tag: 'not-found', val: 'chat_01j9qv6m0000000000000000cc' },
		});
		expect(await probe(host, 'ai-run-tools-missing')).toEqual({
			error: { tag: 'not-found', val: 'run_missing' },
		});
	});

	test("offers the model the tools of the plugins on in the workspace, then Noura's note tools", async (context) => {
		if (!host) return context.skip();
		expect(await probe(host, 'ai-workspace-tools')).toEqual({
			ok: [
				'probe__probe',
				'noura__search_notes',
				'noura__list_notes',
				'noura__read',
			],
		});
		// The mock host's copy of the note tools matches Noura's.
		const notes = (await probe(host, 'ai-note-tools')) as {
			ok: { name: string; description: string; inputSchema: unknown }[];
		};
		expect(notes.ok.map((tool) => tool.name)).toEqual([
			'noura__search_notes',
			'noura__list_notes',
			'noura__read',
		]);
		notesSeen.push(notes.ok);
		expect(notes.ok).toEqual(notesSeen[0]);
	});

	test('searches and reads nothing on the web before you add a Brave Search key', async (context) => {
		if (!host) return context.skip();
		expect(await probe(host, 'ai-web-ready')).toEqual({ ok: false });
		for (const call of ['ai-web-search', 'ai-web-fetch']) {
			expect(await probe(host, call)).toEqual({
				error: {
					tag: 'failed',
					val: {
						code: 'web_search_key_missing',
						message:
							'Add a Brave Search key in Settings > AI to search the web.',
					},
				},
			});
		}
	});

	test('still reads nothing without workspace-read', async (context) => {
		if (!host) return context.skip();
		expect(await probe(host, 'read-file')).toEqual(denied('workspace-read'));
	});
});

describe.each(HOSTS)(
	'a plugin that declares every capability it calls, on %s',
	(_name, start) => {
		const folder = folderForBlock();
		let host: Host | undefined;
		beforeAll(async () => {
			host = await start(
				await buildTestPlugin('probe', folder.path(), [
					'name = "views"',
					'name = "tools"',
					'name = "object-types"',
					'name = "network"\nhosts = ["api.example.com"]',
					'name = "commands"\ntargets = ["tasks/create-task"]',
					'name = "link-mentions"',
				]),
			);
		});
		afterAll(async () => host?.close());

		test('writes objects of its own type, and only those', async (context) => {
			if (!host) return context.skip();
			expect(await probe(host, 'create-object')).toEqual({ ok: true });
			expect(await probe(host, 'list-own')).toEqual({
				ok: ['Probe-notes/Probe.md'],
			});
			expect(await probe(host, 'update-stale')).toMatchObject({
				error: { tag: 'revision-conflict' },
			});
			expect(await probe(host, 'list-objects')).toEqual(denied('object-types'));
		});

		test('reaches only the HTTPS hosts it lists', async (context) => {
			if (!host) return context.skip();
			expect(await probe(host, 'fetch')).toMatchObject({
				error: { tag: 'network-refused' },
			});
			expect(await probe(host, 'fetch-http')).toMatchObject({
				error: { tag: 'network-refused' },
			});
		});

		test('calls only the commands it lists, of plugins that run', async (context) => {
			if (!host) return context.skip();
			expect(await probe(host, 'call-command')).toEqual({
				error: { tag: 'target-unavailable', val: 'tasks/create-task' },
			});
			expect(await probe(host, 'call-other')).toEqual({
				error: { tag: 'target-not-declared', val: 'calendar/show-day' },
			});
		});

		test('still reads nothing without workspace-read', async (context) => {
			if (!host) return context.skip();
			expect(await probe(host, 'read-file')).toEqual(denied('workspace-read'));
			// Linking a mention says which files exist, so it needs
			// workspace-read too.
			expect(await probe(host, 'link-mention-backwards')).toEqual(
				denied('workspace-read'),
			);
		});
	},
);

/** A workspace of linked notes: a CRLF file with an accent, an alias, an attachment and a link to nothing. */
const LINK_FILES = {
	'Garden.md': '---\naliases: [Yard]\n---\nBeds.\n',
	'Notes/Plan.md':
		'- Plant [[Garden#Beds|the beds]] soon.\n- Then ![[Report.pdf]] and [[Missing|a note]].\n',
	'Diary.md':
		'Café: worked in the garden today.\r\n\r\nThe yard needs `garden` water.\r\n',
	'Report.pdf': '%PDF-1.4\n',
};

describe.each([
	['the mock host', (folder: string) => mockHost(folder, LINK_FILES)],
	['the real host', (folder: string) => realHost(folder, LINK_FILES)],
] as const)('a plugin that reads and links mentions, on %s', (_name, start) => {
	const folder = folderForBlock();
	let host: Host | undefined;
	beforeAll(async () => {
		host = await start(
			await buildTestPlugin('probe', folder.path(), [
				'name = "views"',
				'name = "tools"',
				'name = "workspace-read"',
				'name = "link-mentions"',
			]),
		);
	});
	afterAll(async () => host?.close());

	test('reads a note’s backlinks and outgoing links with byte ranges and snippets', async (context) => {
		if (!host) return context.skip();
		expect(await probe(host, 'backlinks')).toEqual({
			ok: [
				{
					path: 'Notes/Plan.md',
					title: 'Plan',
					links: [
						{
							place: { tag: 'body' },
							range: [8, 32],
							snippet: {
								before: 'Plant ',
								highlight: '[[Garden#Beds|the beds]]',
								after: ' soon.',
							},
						},
					],
				},
			],
		});
		expect(await probe(host, 'outgoing')).toEqual({
			ok: [
				{
					target: 'Garden',
					fragment: 'Beds',
					path: 'Garden.md',
					title: 'Garden',
					embed: false,
					place: { tag: 'body' },
					range: [8, 32],
				},
				{
					target: 'Report.pdf',
					fragment: null,
					path: 'Report.pdf',
					title: 'Report.pdf',
					embed: true,
					place: { tag: 'body' },
					range: [46, 61],
				},
				{
					target: 'Missing',
					fragment: null,
					path: null,
					title: 'Missing',
					embed: false,
					place: { tag: 'body' },
					range: [66, 84],
				},
			],
		});
		expect(await probe(host, 'backlinks-missing')).toEqual({
			error: { tag: 'not-found', val: 'Gone.md' },
		});
		expect(await probe(host, 'backlinks-outside')).toEqual({
			error: { tag: 'invalid-path', val: '../Garden.md' },
		});
	});

	test('reads unlinked mentions by title and alias, outside code', async (context) => {
		if (!host) return context.skip();
		expect(await probe(host, 'unlinked')).toEqual({
			ok: {
				complete: true,
				files: [
				{
					path: 'Diary.md',
					title: 'Diary',
					mentions: [
						{
							range: [21, 27],
							text: 'garden',
							snippet: {
								before: 'Café: worked in the ',
								highlight: 'garden',
								after: ' today.',
							},
						},
						{
							range: [40, 44],
							text: 'yard',
							snippet: {
								before: 'The ',
								highlight: 'yard',
								after: ' needs `garden` water.',
							},
						},
					],
				},
				],
			},
		});
	});

	test('turns a mention into a link, keeping the file’s line endings', async (context) => {
		if (!host) return context.skip();
		expect(await probe(host, 'link-mention-stale')).toEqual({
			error: { tag: 'revision-conflict', val: 'Diary.md' },
		});
		expect(await probe(host, 'link-mention')).toEqual({
			ok: {
				revision: true,
				text: 'Café: worked in the [[Garden|garden]] today.\r\n\r\nThe yard needs `garden` water.\r\n',
			},
		});
		const backlinks = (await probe(host, 'backlinks')) as {
			ok: { path: string }[];
		};
		expect(backlinks.ok.map((file) => file.path)).toEqual([
			'Diary.md',
			'Notes/Plan.md',
		]);
		expect(await probe(host, 'link-mention-backwards')).toEqual({
			error: {
				tag: 'failed',
				val: 'A text range must end at or after its start.',
			},
		});
	});
});

/** Garden, and more notes that name it than Noura lists. */
const MANY_MENTIONS: Record<string, string> = {
	'Garden.md': 'Beds.\n',
	...Object.fromEntries(
		Array.from({ length: 201 }, (_, day) => [
			`Days/${String(day).padStart(3, '0')}.md`,
			'Weeded the garden.\n',
		]),
	),
};

describe.each([
	['the mock host', (folder: string) => mockHost(folder, MANY_MENTIONS)],
	['the real host', (folder: string) => realHost(folder, MANY_MENTIONS)],
] as const)(
	'a plugin that reads more mentions than Noura lists, on %s',
	(_name, start) => {
		const folder = folderForBlock();
		let host: Host | undefined;
		beforeAll(async () => {
			host = await start(
				await buildTestPlugin('probe', folder.path(), [
					'name = "tools"',
					'name = "workspace-read"',
				]),
			);
		});
		afterAll(async () => host?.close());

		test('lists 200 files and says the search stopped early', async (context) => {
			if (!host) return context.skip();
			expect(await probe(host, 'unlinked-count')).toEqual({
				ok: { files: 200, complete: false },
			});
		});
	},
);
