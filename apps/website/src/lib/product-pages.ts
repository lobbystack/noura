/**
 * Dedicated Product detail pages (EN, FR, and ES), one entry per product slug.
 * Grounded strictly in shipped Noura features.
 */
import type { PartName } from '$lib/components/AppPart.svelte';
import type { Locale } from '$lib/i18n';

export const productSlugs = [
	'notes',
	'files',
	'search',
	'tasks',
	'projects',
	'calendar',
	'ai',
	'orbs',
	'dictation',
	'transcription',
	'plugins',
	'mcp',
	'sync',
] as const;

export type ProductSlug = (typeof productSlugs)[number];

export interface ProductDetailData {
	slug: ProductSlug;
	name: string;
	shortSummary: string;
	title: string;
	description: string;
	category: string;
	heading: [string, string];
	intro: string;
	visual:
		| {
				kind: 'screen';
				file: 'files' | 'tasks' | 'calendar' | 'ai';
				alt: string;
		  }
		| { kind: 'part'; name: PartName };
	pillars: ReadonlyArray<{ title: string; body: string }>;
	howHeading: [string, string];
	howIntro: string;
	steps: ReadonlyArray<{ title: string; body: string }>;
	codeTitle?: string;
	code?: string;
	darkHeading: [string, string];
	darkBody: string;
	darkFacts: ReadonlyArray<string>;
	darkPart?: PartName;
	faqs: ReadonlyArray<{ question: string; answer: string }>;
	related: ReadonlyArray<ProductSlug>;
}

const en: Record<ProductSlug, ProductDetailData> = {
	notes: {
		slug: 'notes',
		name: 'Notes & docs',
		shortSummary:
			'Plain Markdown files both your team and your AI agents edit directly.',
		title: 'Shared Local-First Markdown Notes & Docs · Noura',
		description:
			'Write team handbooks, specs, and meeting notes as plain Markdown files in a folder you own. Both teammates and AI agents read and update them with zero lock-in.',
		category: 'Workspace',
		heading: ['Markdown notes and docs', 'your team and agents share.'],
		intro:
			'Write company handbooks, specs, and meeting notes in a fast desktop editor. Every note saves as an ordinary Markdown file on disk so teammates, external tools, and Orbs can work from the exact same source.',
		visual: {
			kind: 'screen',
			file: 'files',
			alt: 'Noura showing a Markdown note open beside the workspace folder tree',
		},
		pillars: [
			{
				title: 'Plain Markdown you own forever',
				body: 'Every note saves as a readable .md file inside your chosen folder. Open, search, or back up your docs with any text editor, Git, or Time Machine.',
			},
			{
				title: 'Readable by teammates and agents',
				body: 'Because every doc is plain Markdown in one shared folder, Chat and scheduled Orbs read your real context directly and keep documentation up to date.',
			},
			{
				title: 'Stable links and safe disk writes',
				body: 'Move or rename a note in Noura or Finder without breaking links from tasks and projects. Every save writes durably to disk before Noura confirms it.',
			},
		],
		howHeading: ['Built for teams,', 'agents, and long life.'],
		howIntro:
			'Keep formatting quiet while you draft, and inspect the exact file on disk whenever you want.',
		steps: [
			{
				title: 'Open any folder on disk',
				body: 'Start a fresh team workspace or open an existing Markdown folder. Each note opens in its own tab beside your reference PDFs.',
			},
			{
				title: 'Connect docs to live work',
				body: 'Turn open questions in a meeting note into assigned tasks, link notes to project boards, or ask Chat to update a spec in place.',
			},
			{
				title: 'Edit outside Noura safely',
				body: 'Change files with Git, scripts, or another editor. Noura reloads disk updates automatically and asks you to review overlapping edits.',
			},
		],
		darkHeading: ['Your shared brain stays readable', 'without Noura.'],
		darkBody:
			'Your workspace is an ordinary folder of Markdown files. Back it up with Git, rsync, or Time Machine, and open any note decades from now.',
		darkFacts: [
			'Works offline on macOS, Windows, and Linux with no account required.',
			'Untouched notes stay byte-for-byte identical through open and close.',
			'Syncs with up to 20 teammates over end-to-end encrypted sync or stays local only.',
		],
		darkPart: 'file-tree',
		faqs: [
			{
				question: 'Does Noura store notes inside a proprietary database?',
				answer:
					'No. Every note lives as a standard Markdown file inside the folder you choose on disk.',
			},
			{
				question: 'Can Chat and Orbs read and update my notes directly?',
				answer:
					'Yes. Because notes are plain Markdown files inside your folder, Chat and Orbs can summarize meetings, draft docs, and link tasks while respecting your approval settings.',
			},
			{
				question: 'What happens when someone renames a note outside Noura?',
				answer:
					'Noura picks up the rename on disk and keeps links across your tasks and project boards intact.',
			},
		],
		related: ['files', 'tasks', 'orbs'],
	},
	files: {
		slug: 'files',
		name: 'Files & PDFs',
		shortSummary:
			'One ordinary folder holding Markdown notes, PDFs, and images side by side.',
		title: 'Open Local Folder, PDFs & Reference Files · Noura',
		description:
			'Keep company docs, PDFs, invoices, and images together in one ordinary folder on disk with tabbed viewing, safe external editing, and direct agent access.',
		category: 'Workspace',
		heading: ['One folder on disk.', 'Notes, PDFs, and images together.'],
		intro:
			'A Noura workspace is a regular folder on your computer. Read contracts, research papers, invoices, and screenshots in tabs beside your Markdown notes while Git, Finder, and your Orbs work in the same directory.',
		visual: { kind: 'part', name: 'file-tree' },
		pillars: [
			{
				title: 'Reference PDFs and images in tabs',
				body: 'Open briefs, syllabi, receipts, and screenshots in the same window as your Markdown files instead of juggling scattered downloads.',
			},
			{
				title: 'Works with Git and external apps',
				body: 'Add, move, or edit files in Finder, Explorer, or Git. Noura watches your folder, refreshes unchanged tabs, and flags overlapping edits.',
			},
			{
				title: 'Strictly scoped to your folder',
				body: 'Every workspace tool, plugin, and agent stays safely bounded inside the folder you chose.',
			},
		],
		howHeading: ['Transparent folders', 'from day one.'],
		howIntro:
			'Inspect your workspace in any file manager. Everything sits in plain subfolders with zero hidden containers.',
		steps: [
			{
				title: 'Choose any folder on your machine',
				body: 'Point Noura to a new or existing folder on disk and organize notes, docs, and tasks right away.',
			},
			{
				title: 'Read references beside drafts',
				body: 'Keep a client PDF open in one tab while you write notes or assign tasks in the next tab.',
			},
			{
				title: 'Keep external edits safe',
				body: 'When another program or teammate updates an open file on disk, Noura compares revisions so edits never overwrite silently.',
			},
		],
		codeTitle: 'Example folder layout on disk',
		code: `company-workspace/
├── notes/
│   └── website-relaunch.md
├── docs/
│   └── vendor-contract.pdf
├── tasks/
└── orbs/`,
		darkHeading: ['Ordinary files.', 'Permanent ownership.'],
		darkBody:
			'Your folder holds the real source of truth: plain Markdown notes alongside standard PDFs and images that both your team and your agents can work on directly.',
		darkFacts: [
			'Readable in any file manager or editor on macOS, Windows, and Linux.',
			'File moves and renames preserve links across notes, tasks, and projects.',
			'Easy to back up with Time Machine, rsync, or Git repositories.',
		],
		faqs: [
			{
				question: 'Does Noura convert my PDFs or move files out of my folder?',
				answer:
					'No. PDFs, images, and Markdown notes stay right where you put them inside your workspace folder.',
			},
			{
				question: 'How large can individual files be with hosted sync?',
				answer:
					'Free and Standard plans support files up to 5 MB, and Plus supports individual files up to 200 MB.',
			},
			{
				question: 'What if another app changes a file while Noura is open?',
				answer:
					'Noura watches disk changes and reloads unmodified tabs right away, or asks you to review when both editors changed the file.',
			},
		],
		related: ['notes', 'sync', 'orbs'],
	},
	search: {
		slug: 'search',
		name: 'Full-text search',
		shortSummary:
			'Instant offline lookup across filenames, notes, tasks, and transcripts.',
		title: 'Offline Full-Text Workspace Search · Noura',
		description:
			'Find any filename, Markdown note, task, project brief, transcript, or Orb log in milliseconds offline directly from your keyboard.',
		category: 'Workspace',
		heading: ['Find any file or line', 'in milliseconds.'],
		intro:
			'Type a word in the command palette to see matching file names alongside every note, task, transcript, and project that mentions it, offline and right on your computer.',
		visual: { kind: 'part', name: 'palette' },
		pillars: [
			{
				title: 'Filenames and full content',
				body: 'Search file titles, folder paths, note paragraphs, task descriptions, transcripts, and project briefs from one prompt.',
			},
			{
				title: 'Runs locally on your device',
				body: 'Queries run directly on your hardware with zero network requests or remote cloud indexing.',
			},
			{
				title: 'Tracks external disk edits',
				body: 'Add or edit files outside Noura, and your local search cache updates automatically from disk.',
			},
		],
		howHeading: ['Instant local lookup,', 'zero cloud database.'],
		howIntro:
			'Your computer builds a disposable search cache from your open Markdown folder so search stays fast and private.',
		steps: [
			{
				title: 'Open the command palette',
				body: 'Trigger search from anywhere in the desktop app to jump across notes, tasks, and projects.',
			},
			{
				title: 'Filter by filename or text',
				body: 'Matching files appear at the top, followed by individual notes, tasks, and transcripts containing your terms.',
			},
			{
				title: 'Stay current after external edits',
				body: 'Files added by teammates, Git checkouts, or Orbs become searchable right away.',
			},
		],
		darkHeading: ['Search stays private', 'on your hardware.'],
		darkBody:
			'Hosted sync never indexes your plaintext files on our servers. Each device maintains its own local search cache directly from your Markdown folder.',
		darkFacts: [
			'Zero server calls required for full-text search.',
			'Handles punctuation and partial words cleanly.',
			'Rebuilds automatically from your files whenever needed.',
		],
		faqs: [
			{
				question: 'Does Noura send my files to a remote search server?',
				answer:
					'No. Indexing and querying happen locally on your own computer.',
			},
			{
				question: 'Does search work offline?',
				answer:
					'Yes. Full-text search works completely offline on macOS, Windows, and Linux.',
			},
			{
				question: 'Can I search inside tasks, transcripts, and projects too?',
				answer:
					'Yes. One search scans note text, file names, tasks, transcripts, and projects across the workspace.',
			},
		],
		related: ['notes', 'files', 'tasks'],
	},
	tasks: {
		slug: 'tasks',
		name: 'Tasks',
		shortSummary:
			'Markdown tasks with owners, due dates, and source links for teams and Orbs.',
		title: 'Shared Markdown Tasks Plugin · Noura',
		description:
			'Capture tasks in an inbox, set owners, priorities, and due dates, and link work back to notes. Each task stays a readable Markdown file both teammates and Orbs can update.',
		category: 'Planning',
		heading: ['Tasks tied to context.', 'Shared by people and Orbs.'],
		intro:
			'Capture follow-ups in an inbox, set owners, priorities, and due dates, and link each task to the meeting note or project brief where it started. Every task is its own plain Markdown file on disk.',
		visual: {
			kind: 'screen',
			file: 'tasks',
			alt: 'Tasks view in Noura grouping tasks by due date beside a task detail pane',
		},
		pillars: [
			{
				title: 'Inbox to assigned work',
				body: 'Drop quick follow-ups into the inbox, then set owners, priorities, due dates, and project links when planning the week.',
			},
			{
				title: 'Direct links to source notes',
				body: 'Jump straight from any task back to the meeting transcript, spec, or note where the decision happened.',
			},
			{
				title: 'Open for Chat and Orbs',
				body: 'Ask Chat to extract action items from a note, or let a scheduled Orb open tasks automatically when logs or calls need attention.',
			},
		],
		howHeading: ['Turn notes and calls', 'into tracked next steps.'],
		howIntro:
			'Tasks ships as a built-in plugin you can turn on per folder. Keep it active in team workspaces and off in pure reading archives.',
		steps: [
			{
				title: 'Enable Tasks in Settings > Plugins',
				body: 'Turn Tasks on for any workspace. Switching it off later hides the screen and leaves every task Markdown file untouched.',
			},
			{
				title: 'Create by hand, in Chat, or with Orbs',
				body: 'Add tasks yourself, ask Chat to extract open items from a meeting note, or trigger an Orb after a transcription finishes.',
			},
			{
				title: 'Track by date or project stage',
				body: 'Group tasks by due date in Tasks, drag them across project boards, or inspect them beside events on the Calendar.',
			},
		],
		darkHeading: ['Each task is a file', 'you own forever.'],
		darkBody:
			'Every task saves its status, owner, priority, and due date directly inside a readable Markdown file in your folder, with zero private database tables.',
		darkFacts: [
			'Toggle Tasks on or off per workspace without losing a single file.',
			'Dated tasks appear automatically in the Calendar plugin.',
			'Accessible to teammates over E2EE sync and to Chat, Orbs, or trusted MCP clients.',
		],
		darkPart: 'task-rows',
		faqs: [
			{
				question: 'Do tasks work if I turn off the Projects plugin?',
				answer:
					'Yes. Tasks, Projects, and Calendar are independent plugins that connect automatically when enabled together.',
			},
			{
				question: 'Can an Orb create or update tasks for my team?',
				answer:
					'Yes. Give an Orb task permissions in its Markdown file, and it can open follow-ups from morning checks or finished call transcripts while respecting your approval mode.',
			},
			{
				question: 'Where are tasks stored on disk?',
				answer:
					'Each task lives as its own readable Markdown file inside your workspace folder.',
			},
		],
		related: ['projects', 'calendar', 'orbs'],
	},
	projects: {
		slug: 'projects',
		name: 'Project boards',
		shortSummary:
			'Track deliverables and stages directly on your shared Markdown files.',
		title: 'Local-First Project Boards Plugin · Noura',
		description:
			'Organize tasks, briefs, and milestones on project boards inside your open Markdown workspace. Share with up to 20 teammates and let agents keep status current.',
		category: 'Planning',
		heading: ['Project boards', 'built on shared files.'],
		intro:
			'Group related tasks, track stages from kickoff to release, and keep specs right next to deliverables. Turn on the Projects plugin for client folders, product launches, or team quarters.',
		visual: {
			kind: 'screen',
			file: 'tasks',
			alt: 'A project board and grouped task list in Noura',
		},
		pillars: [
			{
				title: 'Boards with zero duplication',
				body: 'Projects organize your existing task Markdown files directly instead of copying work into a separate board database.',
			},
			{
				title: 'Briefs beside active deliverables',
				body: 'Keep specs, client notes, meeting transcripts, and active project tasks together inside one shared folder.',
			},
			{
				title: 'Ready for teammates and Orbs',
				body: 'Share live boards with up to 20 people over end-to-end encrypted sync, and let Chat or Orbs update deliverables right on disk.',
			},
		],
		howHeading: ['From project brief', 'to shipped work.'],
		howIntro:
			'Projects links your Markdown documentation and individual tasks into one shared view your team and agents read together.',
		steps: [
			{
				title: 'Enable Projects per folder',
				body: 'Turn Projects on alongside Tasks in Settings > Plugins for team, client, or semester workspaces.',
			},
			{
				title: 'Define scope in a project file',
				body: 'Record goals, target dates, and current status inside the project Markdown file.',
			},
			{
				title: 'Move deliverables forward',
				body: 'Advance tasks across stages in the board view, open details in the side pane, or let a daily Orb flag stalled work.',
			},
		],
		darkHeading: ['Shared team progress,', 'local-first speed.'],
		darkBody:
			'Every board update writes durably to disk first. Share one workspace with up to 20 teammates over end-to-end encrypted sync, or self-host the MIT sync server.',
		darkFacts: [
			'Standard ($4/mo yearly) and Plus ($8/mo yearly) cover up to 20 members per workspace.',
			'Free sync supports 1 workspace and up to 4 members.',
			'Plus supports up to 10 separate synced client or department folders.',
		],
		faqs: [
			{
				question: 'Does turning off Projects delete my tasks?',
				answer:
					'No. Hiding the Projects plugin leaves all project and task Markdown files untouched on disk.',
			},
			{
				question: 'Can Chat, Orbs, or MCP tools update project tasks?',
				answer:
					'Yes. Built-in Chat and Orbs respect your approval controls, and trusted external MCP clients can update the same task files directly.',
			},
			{
				question: 'Can a small company separate clients into different workspaces?',
				answer:
					'Yes. Local workspaces have no limit, and Plus sync includes up to 10 encrypted synced workspaces.',
			},
		],
		related: ['tasks', 'calendar', 'sync'],
	},
	calendar: {
		slug: 'calendar',
		name: 'Calendar',
		shortSummary:
			'Offline month, week, and day views uniting events, due tasks, and Orbs.',
		title: 'Offline Calendar & Due Dates Plugin · Noura',
		description:
			'View scheduled events and task deadlines together in month, week, and day views inside your shared Markdown workspace, offline across desktop.',
		category: 'Planning',
		heading: ['Events and due tasks', 'on one open calendar.'],
		intro:
			'Switch between month, week, and day views to plan around team meetings and upcoming task deadlines. Everything saves in your open folder and works offline on macOS, Windows, and Linux.',
		visual: {
			kind: 'screen',
			file: 'calendar',
			alt: 'Month view in Noura calendar showing events and tasks on their due dates',
		},
		pillars: [
			{
				title: 'Month, week, and day views',
				body: 'Zoom out to spot busy launch weeks or exam periods across the month, or zoom into today’s schedule.',
			},
			{
				title: 'Due tasks appear automatically',
				body: 'When Tasks and Calendar are both on, every dated task shows up on its due date alongside meetings.',
			},
			{
				title: 'Visible to your agents',
				body: 'Because schedule items and task deadlines live in your Markdown folder, a morning Orb can brief you on today’s commitments automatically.',
			},
		],
		howHeading: ['Plan your week', 'beside your actual files.'],
		howIntro:
			'Keep deadlines and meetings right next to the docs and tasks they belong to.',
		steps: [
			{
				title: 'Enable Calendar per workspace',
				body: 'Turn Calendar on inside Settings > Plugins for the folders where you schedule work.',
			},
			{
				title: 'Set dates manually or through Chat',
				body: 'Assign due dates in Tasks, add events on the grid, or ask Chat to schedule follow-ups from a call note.',
			},
			{
				title: 'Start each morning prepared',
				body: 'Open Day view offline each morning, or let a scheduled Orb summarize your upcoming deadlines.',
			},
		],
		darkHeading: ['Offline schedules,', 'instant navigation.'],
		darkBody:
			'Calendar reads straight from your local workspace files so switching months and checking daily agendas stays immediate without an internet connection.',
		darkFacts: [
			'Works offline on laptops, planes, and remote sites.',
			'Syncs across devices and up to 20 teammates with encrypted sync.',
			'Runs as an optional sandboxed plugin you can toggle per folder.',
		],
		darkPart: 'calendar-day',
		faqs: [
			{
				question: 'Do I have to copy tasks manually onto the calendar?',
				answer:
					'No. Any task with a due date in the workspace renders on the matching day in Calendar automatically.',
			},
			{
				question: 'Does Calendar work offline?',
				answer:
					'Yes. All calendar views read and save data directly inside your local workspace files.',
			},
			{
				question: 'Can I turn Calendar off in one folder and keep it on in another?',
				answer: 'Yes. Plugin choices are saved independently for each workspace.',
			},
		],
		related: ['tasks', 'projects', 'orbs'],
	},
	ai: {
		slug: 'ai',
		name: 'AI chat',
		shortSummary:
			'Interactive workspace Chat with sandboxed commands, self-docs, plugin building, and BYOK or Ollama.',
		title: 'Interactive Local-First AI Chat Plugin · Noura',
		description:
			'Work directly on your open Markdown folder in Chat. Run sandboxed commands, build custom plugins offline, connect external tools over MCP, and use 300+ providers, ChatGPT, or local Ollama with zero credit tax.',
		category: 'AI & agents',
		heading: ['Interactive Chat built', 'for your open folder.'],
		intro:
			'Chat works directly inside your Markdown workspace. Read and edit notes, assign tasks, run commands inside an OS sandbox, pull external tool data over Code Mode MCP, or ask Chat to build and compile a new sandboxed plugin offline. Connect your own API keys, ChatGPT Plus or Pro, or local Ollama.',
		visual: {
			kind: 'screen',
			file: 'ai',
			alt: 'AI chat in Noura listing open tasks and creating a new task from notes',
		},
		pillars: [
			{
				title: 'Direct folder edits and sandboxed commands',
				body: 'Chat reads your Markdown notes, tasks, and bundled Noura self-docs, updates files in place, and runs shell commands inside an OS sandbox with reviewable approvals.',
			},
			{
				title: 'Ask for the plugin you need',
				body: 'Need a Pomodoro timer, a tracker, or an internal team app? Describe it in Chat. Noura writes, compiles offline with zero developer setup, and installs a sandboxed plugin you can use right away.',
			},
			{
				title: 'Your models, zero credit markup',
				body: 'Connect keys for 300+ providers (Anthropic, OpenAI, Google Gemini, DeepSeek, Groq, xAI, Mistral), sign in with ChatGPT Plus or Pro, or run offline Ollama models. Keys stay in your OS keychain.',
			},
		],
		howHeading: ['Work live on real files,', 'keep full approval control.'],
		howIntro:
			'Every note, task, project, and chat transcript stays plain Markdown in your folder, so you inspect every edit and own every word.',
		steps: [
			{
				title: 'Pick any model provider or Ollama',
				body: 'Open Settings > Plugins > Chat, choose from 300+ cloud providers, ChatGPT Plus or Pro, or local Ollama, and store API keys in your OS keychain.',
			},
			{
				title: 'Edit docs, run checks, or build plugins',
				body: 'Ask Chat to turn meeting notes into tasks, inspect workspace logs in the sandbox, reach external apps over Code Mode MCP, or build and install a new plugin.',
			},
			{
				title: 'Approve sensitive actions on your terms',
				body: 'New chats start in Auto: reversible in-scope edits run while Noura asks before deleting files, widening scope, or contacting a new host. Switch to Ask to confirm every change.',
			},
		],
		darkHeading: ['Plain Markdown history.', 'Keys stay in your keychain.'],
		darkBody:
			'Chat logs save as readable Markdown files inside your folder. API keys remain inside your operating system keychain and never touch workspace files, local caches, or sync backups.',
		darkFacts: [
			'Zero AI credit markup from Noura on any provider or local model.',
			'Cloud providers receive only what Chat reads; Ollama keeps everything offline.',
			'Keyless web search cites its sources and can be switched off per workspace.',
			'Turn the Chat plugin off completely in any folder anytime.',
		],
		darkPart: 'ai-chat',
		faqs: [
			{
				question: 'How is Chat different from Orbs?',
				answer:
					'Chat is for interactive back-and-forth work on your folder, running commands, and building custom plugins. Orbs are long-running autonomous agents defined as Markdown files that run on schedules, watch files, keep persistent memory, and wait behind device-signed approvals.',
			},
			{
				question: 'Which AI providers and local models work in Chat?',
				answer:
					'Bring API keys for 300+ providers (including Anthropic, OpenAI, Google Gemini, DeepSeek, Groq, xAI, Mistral, Cohere, and OpenRouter), use a custom server endpoint, sign in with ChatGPT Plus or Pro, or run local models offline via Ollama.',
			},
			{
				question: 'Can Chat really build new Noura plugins without coding tools?',
				answer:
					'Yes. Describe any tool or app you want in Chat. Noura generates, compiles offline with zero developer setup, and installs the sandboxed plugin so you can use it right away. The chat then says what the plugin can do, such as read your notes or connect to a website.',
			},
			{
				question: 'Where are my API keys stored?',
				answer:
					'Inside your operating system keychain. Noura never writes keys into Markdown files, local caches, or sync snapshots.',
			},
			{
				question: 'Can Chat delete files or contact external sites without asking?',
				answer:
					'No. In Auto mode, Noura pauses for approval before deleting a file, stepping outside scope, or contacting a new host. Turn on Ask mode in Settings > Plugins > Chat to confirm every change.',
			},
		],
		related: ['orbs', 'plugins', 'mcp'],
	},
	orbs: {
		slug: 'orbs',
		name: 'Orbs',
		shortSummary:
			'Long-running autonomous Markdown agents with schedules, file watchers, OS sandboxing, and device-signed approvals.',
		title: 'Orbs: Long-Running Autonomous AI Agents in Markdown · Noura',
		description:
			'Delegate recurring routines, daily briefings, file-watched triage, and call follow-ups to autonomous Orbs stored as plain Markdown files. OS-sandboxed, device-signed approvals, mobile control, and zero metered AI credit tax.',
		category: 'AI & agents',
		heading: ['Long-running AI agents', 'inside your Markdown folder.'],
		intro:
			'An Orb is a proactive, long-running agent defined as a plain Markdown file in your workspace. Run Orbs on schedules, react to file changes or finished call transcripts, keep persistent Markdown memory, run commands inside an OS sandbox, and review device-signed approvals from desktop or mobile with zero metered credit tax.',
		visual: { kind: 'part', name: 'ai-chat' },
		pillars: [
			{
				title: 'Schedules, file watchers, and events',
				body: 'Trigger an Orb every weekday at 8:00 for a morning briefing, watch folders for new logs or drafts, or run automatically the moment a meeting transcription ends.',
			},
			{
				title: 'OS sandbox and device-signed approvals',
				body: 'Commands run inside an OS sandbox with taint tracking for untrusted inputs. Orbs pause behind device-signed approval gates before deleting files, widening access, or contacting unseen hosts.',
			},
			{
				title: 'Markdown memory and mobile control',
				body: 'Every Orb saves persistent memory and run logs as plain Markdown you can read or version in Git. Review status and approve or hold paused runs remotely from your phone.',
			},
		],
		howHeading: ['Autonomous work', 'you can inspect and undo.'],
		howIntro:
			'Instead of locking agents inside a vendor cloud VM with metered credit fees, Noura runs Orbs locally against your own open folder and your own models.',
		steps: [
			{
				title: 'Define the Orb in plain Markdown',
				body: 'Set its goal, allowed workspace and MCP tools, approval mode, and triggers (cron schedules, file watchers, or workspace events) right inside a Markdown file.',
			},
			{
				title: 'Let Orbs work in the background',
				body: 'Orbs read your notes, tasks, and calendar, run sandboxed shell checks, call external tools over Code Mode MCP, and update their persistent Markdown memory file.',
			},
			{
				title: 'Approve from desktop or mobile, or undo',
				body: 'Approve or hold any paused gate with a signature from your device, inspect every changed file in your folder, and use Undo run to reverse a completed run cleanly.',
			},
		],
		codeTitle: 'Example Orb Markdown file',
		code: `---
id: orb_01jd8x3k9q2m7v4c6b1n0p5r8t
type: orb
tools:
- tasks__list
- tasks__create
approval: auto
triggers:
- schedule 0 8 * * 1-5
- event transcription.finished
---
Prepare the morning briefing from open tasks and overnight ops logs.
When a meeting transcription finishes, create a task for each commitment.`,
		darkHeading: ['Your models, your folder,', 'zero credit tax.'],
		darkBody:
			'Orbs use your own API keys (300+ providers), ChatGPT Plus or Pro, or offline Ollama models, with zero per-action markup from Noura. Every instruction, memory entry, and output stays plain Markdown on disk.',
		darkFacts: [
			'Runs on your hardware in an OS sandbox rather than a third-party cloud VM.',
			'Device-signed capability grants and taint tracking guard against risky or injected actions.',
			'Approve, hold, or inspect active runs remotely from mobile when away from your desk.',
			'Undo run reverses the files an Orb changed in one click.',
		],
		faqs: [
			{
				question: 'Do Orbs charge metered AI credits per run?',
				answer:
					'No. Noura charges zero AI credit fees. Orbs run directly on your own provider API keys, a ChatGPT Plus or Pro sign-in, or free local models through Ollama.',
			},
			{
				question: 'How does Noura prevent an Orb from doing something destructive?',
				answer:
					'Each Orb declares an explicit tool list, executes shell commands inside an OS sandbox, tracks tainted external content, and pauses for a device-signed approval before deleting files, widening scope, or hitting an unseen host. You can also set any Orb to Ask mode to confirm every edit, or click Undo run afterward.',
			},
			{
				question: 'Can I review and approve an Orb when I am away from my computer?',
				answer:
					'Yes. Orbs support remote review and control from mobile so you can check progress and approve or hold waiting gates from your phone.',
			},
			{
				question: 'Where do Orb definitions and memory live?',
				answer:
					'Both the Orb definition and its persistent memory live as plain Markdown files inside your workspace folder, ready to read, edit, or track in Git.',
			},
		],
		related: ['ai', 'mcp', 'tasks'],
	},
	dictation: {
		slug: 'dictation',
		name: 'Local dictation',
		shortSummary:
			'On-device speech-to-text into your Markdown folder or other desktop apps.',
		title: 'On-Device Voice Dictation Plugin · Noura',
		description:
			'Dictate notes, quick tasks, and messages on macOS, Windows, and Linux using speech-to-text models running locally on your computer.',
		category: 'AI & voice',
		heading: ['Dictate fast.', 'Keep voice on your hardware.'],
		intro:
			'Turn on the Dictation plugin to download local speech-to-text models onto your computer. Capture ideas straight into your Markdown workspace for your team or Orbs to pick up, or paste dictated text into other desktop apps.',
		visual: { kind: 'part', name: 'plugins' },
		pillars: [
			{
				title: 'Runs locally on your device',
				body: 'Speech recognition runs inside Noura’s native speech engine using downloaded models stored right on your computer.',
			},
			{
				title: 'Dictate into Noura or any app',
				body: 'Speak directly into a note or task in your shared workspace, or paste recognized text straight into email, chat, or code editors.',
			},
			{
				title: 'Ready for Chat and Orbs',
				body: 'Spoken thoughts land as plain Markdown inside your folder, ready for Chat to organize or an Orb to turn into scheduled tasks.',
			},
		],
		howHeading: ['Speak naturally,', 'land clean Markdown.'],
		howIntro:
			'Audio capture runs natively on your desktop so dictation stays fast and private without uploading voice clips.',
		steps: [
			{
				title: 'Enable Dictation in Settings > Plugins',
				body: 'Switch Dictation on for the workspaces where you want voice capture.',
			},
			{
				title: 'Download a local speech model',
				body: 'Pick a model sized for your hardware from the built-in catalog. Noura keeps it in device app data outside your synced folder.',
			},
			{
				title: 'Dictate anywhere on your desktop',
				body: 'Press your shortcut, speak, and watch clean text land in your Markdown note or whichever desktop app is focused.',
			},
		],
		darkHeading: ['Your audio never touches', 'Noura servers.'],
		darkBody:
			'Microphone audio stays strictly on your computer. Dictation uploads zero recordings to any cloud service and works completely offline once a model is downloaded.',
		darkFacts: [
			'Works offline across macOS, Windows, and Linux after downloading a model.',
			'Microphone and model settings stay per device and never clutter synced folders.',
			'Runs as an optional sandboxed plugin served by the native speech runtime.',
		],
		faqs: [
			{
				question: 'Does Dictation need an internet connection?',
				answer:
					'Only for the initial model download. After that, dictation runs completely offline on your computer.',
			},
			{
				question: 'Can I paste dictated text into apps outside Noura?',
				answer:
					'Yes. Dictation supports pasting recognized text directly into other desktop apps on your machine.',
			},
			{
				question: 'Do downloaded speech models count against sync storage?',
				answer:
					'No. Models and microphone choices live in your device app data folder, separate from synced workspace folders.',
			},
		],
		related: ['transcription', 'notes', 'ai'],
	},
	transcription: {
		slug: 'transcription',
		name: 'Meeting transcription',
		shortSummary:
			'Local mic and system audio transcripts that trigger Orbs and team tasks.',
		title: 'Local Meeting Transcription Plugin · Noura',
		description:
			'Capture microphone and system audio on your computer, save plain Markdown transcripts to your shared folder, and trigger Orbs to log follow-up tasks automatically.',
		category: 'AI & voice',
		heading: ['Transcribe every call', 'on your own hardware.'],
		intro:
			'Turn on Meeting Transcription to capture both your microphone and system audio during client calls, team standups, interviews, or classes. Local speech models write plain Markdown transcripts straight into your shared folder, with zero cloud bots joining your calls.',
		visual: { kind: 'part', name: 'plugins' },
		pillars: [
			{
				title: 'Microphone plus system audio',
				body: 'Capture both sides of a call or lecture directly from your computer’s audio system without inviting an external meeting bot.',
			},
			{
				title: 'On-device Markdown transcripts',
				body: 'Audio runs through downloaded local speech models on your machine and lands as readable Markdown inside your workspace folder.',
			},
			{
				title: 'Automatic Orb follow-ups',
				body: 'Trigger an Orb the moment transcription ends to summarize decisions, update project notes, and assign follow-up tasks to your team.',
			},
		],
		howHeading: ['Capture every call', 'without cloud bots.'],
		howIntro:
			'Record team calls or lectures privately on your machine and turn raw conversation into shared Markdown memory.',
		steps: [
			{
				title: 'Enable Transcription in Settings > Plugins',
				body: 'Turn Transcription on for your workspace and download a local speech model.',
			},
			{
				title: 'Record microphone and system audio',
				body: 'Start capturing from the Transcription panel during any call, interview, or class.',
			},
			{
				title: 'Hand finished transcripts to an Orb',
				body: 'Read the Markdown transcript yourself, share it over encrypted sync, or let a triggered Orb extract every commitment into Tasks.',
			},
		],
		darkHeading: ['Raw recordings stay', 'on your computer.'],
		darkBody:
			'Transcription processes audio locally and writes plain Markdown into your workspace folder without uploading recordings to third-party bots or cloud archives.',
		darkFacts: [
			'Works for online calls, in-person lectures, and recorded interviews.',
			'Zero bots join your client or team video calls.',
			'Pairs with your chosen AI provider or offline Ollama model for Orb summaries.',
		],
		faqs: [
			{
				question: 'Does a bot join my video calls?',
				answer:
					'No. Noura captures microphone and system audio locally on your computer.',
			},
			{
				question: 'Does meeting transcription work offline?',
				answer:
					'Yes. Once you download a local speech model, transcription runs on your machine with no internet connection.',
			},
			{
				question: 'Can an Orb create tasks automatically after a meeting ends?',
				answer:
					'Yes. Configure an Orb to trigger when a transcription finishes, and it will summarize decisions and open follow-up tasks in your workspace.',
			},
		],
		related: ['orbs', 'dictation', 'tasks'],
	},
	plugins: {
		slug: 'plugins',
		name: 'Plugins',
		shortSummary:
			'Eight built-in sandboxed plugins, plus new ones built offline by Chat, TypeScript, or Rust.',
		title: 'Sandboxed Modular Plugins & AI Plugin Builder · Noura',
		description:
			'Everything beyond files and the Markdown editor is a sandboxed plugin. Start with eight built-in plugins, ask Chat to build and compile new ones offline in seconds, or write plugins in Rust or TypeScript.',
		category: 'Platform',
		heading: ['Everything is a plugin.', 'Start with eight, build anything.'],
		intro:
			'Your open folder and Markdown editor form a tiny core. Everything else runs as an optional, replaceable sandboxed plugin storing plain Markdown in the same folder. Tasks, Projects, Calendar, Graph, Dictation, Meeting Transcription, Chat, and Orbs ship built in today, and Chat can write, compile offline, and install a new working plugin in seconds with zero developer setup.',
		visual: { kind: 'part', name: 'plugins' },
		pillars: [
			{
				title: 'Eight built-in plugins to start',
				body: 'Tasks, Projects, Calendar, Graph, Dictation, Meeting Transcription, Chat, and Orbs toggle independently per folder. Turning any plugin off hides its screen and leaves all Markdown files intact.',
			},
			{
				title: 'Ask Chat to build plugins in seconds',
				body: 'Describe anything you want in Chat, from a Pomodoro timer or meditation log to an internal CRM. Noura writes, compiles offline with zero developer tools required, and installs a sandboxed plugin you can use right away.',
			},
			{
				title: 'Native views for humans, tools for agents',
				body: 'Enabling a plugin equips both your sidebar with native desktop views and your Chat and Orbs with approval-checked tools, all writing plain Markdown in your folder.',
			},
		],
		howHeading: ['One open boundary', 'that grows with your team.'],
		howIntro:
			'Built-in plugins, Chat-generated tools, community apps, and future team communication plugins all share the exact same sandboxed plugin boundary and Markdown folder.',
		steps: [
			{
				title: 'Toggle built-in plugins per folder',
				body: 'Turn Tasks, Projects, Calendar, Graph, Dictation, Transcription, Chat, and Orbs on for a team workspace and off for a clean personal notebook.',
			},
			{
				title: 'Generate custom plugins in Chat',
				body: 'Describe what your team needs in plain English. Chat writes, compiles offline, and installs a sandboxed plugin you can use right away.',
			},
			{
				title: 'Build in Rust or TypeScript, or install from GitHub',
				body: 'Developers can write sandboxed plugins in Rust or TypeScript using the open-source SDK, or install community plugins from a folder or GitHub after inspecting every requested permission.',
			},
		],
		codeTitle: 'Scaffold a TypeScript plugin',
		code: `npx @noura/create-plugin my-plugin
cd my-plugin
npm run build`,
		darkHeading: ['Every plugin saves', 'plain Markdown files.'],
		darkBody:
			'Plugins keep zero private database tables and never see API secrets from your OS keychain. On this same boundary, Noura is built to expand over time toward future native team communication plugins, such as team chat and calls, so company conversations and work stay in the same open folder.',
		darkFacts: [
			'API keys stay in your OS keychain and never cross into plugin sandboxes.',
			'Every file path crossing the plugin boundary is validated inside your chosen folder.',
			'Team communication plugins like team chat and calls are part of the extensible plugin roadmap, not shipped today.',
		],
		faqs: [
			{
				question: 'Which plugins ship built in with Noura today?',
				answer:
					'Eight built-in plugins ship today: Tasks, Projects, Calendar, Graph, Dictation, Meeting Transcription, Chat, and Orbs. Every one can be toggled or replaced per folder.',
			},
			{
				question: 'Can non-developers create custom Noura plugins?',
				answer:
					'Yes. Describe any tool or app you want in Chat. Noura writes, compiles offline in seconds with zero developer setup, and installs the sandboxed plugin, ready to use.',
			},
			{
				question: 'Are team chat and calls shipped as plugins today?',
				answer:
					'No. Native team communication plugins such as team chat and calls are part of Noura’s extensible roadmap on this same plugin boundary, alongside community tools and custom company plugins.',
			},
			{
				question: 'Which languages can developers use to write plugins?',
				answer:
					'Developers can write sandboxed plugins in Rust or TypeScript using Noura’s MIT-licensed plugin SDK.',
			},
		],
		related: ['ai', 'orbs', 'mcp'],
	},
	mcp: {
		slug: 'mcp',
		name: 'MCP & external tools',
		shortSummary:
			'Outbound Code Mode MCP for Chat and Orbs, plus a built-in MCP server for external coding agents.',
		title: 'Two-Way MCP: Code Mode Client & Built-In Server · Noura',
		description:
			'Connect Chat and Orbs to external work tools on demand over outbound Code Mode MCP with zero context bloat, and expose your local Markdown folder to external coding agents through Noura’s built-in MCP server.',
		category: 'AI & agents',
		heading: ['Two-way MCP for', 'all your work tools.'],
		intro:
			'Noura connects over Model Context Protocol in both directions. Outbound Code Mode MCP lets Chat and Orbs search and call external work tools on demand with OS-keychain credentials, while the built-in inbound MCP server lets external coding agents read and update your Markdown workspace locally.',
		visual: { kind: 'part', name: 'mcp' },
		pillars: [
			{
				title: 'Outbound Code Mode MCP client',
				body: 'Chat and Orbs discover and run external tools only when a task calls for them. You avoid giant tool schema dumps that bloat context windows and waste tokens.',
			},
			{
				title: 'Built-in inbound MCP server',
				body: 'Copy one local config from Settings so Claude Desktop, Cursor, or custom coding agents can read notes and update tasks directly through Noura’s shared core services.',
			},
			{
				title: 'OS keychain secrets and clear trust boundaries',
				body: 'Outbound tool credentials stay inside your OS keychain and follow Noura approval gates. Inbound MCP clients run without per-call prompts, so connect only tools you trust.',
			},
		],
		howHeading: ['Connect out to work tools.', 'Connect in from coding agents.'],
		howIntro:
			'Keep your open Markdown folder at the center of both your autonomous Orbs and your external developer tools.',
		steps: [
			{
				title: 'Connect outbound MCP servers for Chat and Orbs',
				body: 'Add external MCP tool servers in Noura and save credentials in your OS keychain. Code Mode searches and executes only the tools a run actually needs.',
			},
			{
				title: 'Copy the inbound MCP server config',
				body: 'Open MCP settings in Noura and paste the local server command into Claude Desktop, Cursor, or another MCP-compatible coding agent.',
			},
			{
				title: 'Work live on the same Markdown files',
				body: 'Whether an edit comes from your keyboard, an Orb, or an external coding agent, shared core services validate every path and reload the desktop view live.',
			},
		],
		codeTitle: 'Inbound MCP config copied from Settings',
		code: `{
  "mcpServers": {
    "noura": {
      "command": "/path/to/noura-mcp",
      "args": ["--workspace", "/path/to/your-folder"]
    }
  }
}`,
		darkHeading: ['One core validates', 'every local path and write.'],
		darkBody:
			'External coding agents connect straight to your local workspace folder without routing your company docs through a cloud API. Every write passes through shared path validation and hits disk durably.',
		darkFacts: [
			'Code Mode MCP avoids dumping hundreds of unused tool schemas into model context.',
			'Outbound credentials live in your OS keychain, never inside workspace files.',
			'Inbound MCP runs locally with live reloads and requires no hosted sync account.',
		],
		faqs: [
			{
				question: 'What is outbound Code Mode MCP?',
				answer:
					'Code Mode lets Chat and Orbs search for the right external tool on demand and execute it cleanly instead of stuffing every tool definition into every prompt. Context stays lean and token usage stays low.',
			},
			{
				question: 'Does Noura prompt for approval on inbound MCP calls?',
				answer:
					'No. External assistants connected to the built-in inbound MCP server run without per-call prompts, so connect only tools you trust. Outbound calls from Chat and Orbs follow Noura’s approval gates.',
			},
			{
				question: 'Does MCP require hosted sync or a cloud account?',
				answer:
					'No. Both outbound MCP tool calls and the built-in inbound MCP server operate directly against your local workspace folder.',
			},
		],
		related: ['orbs', 'ai', 'plugins'],
	},
	sync: {
		slug: 'sync',
		name: 'Encrypted sync',
		shortSummary:
			'Zero-knowledge E2EE sync for up to 20 members under one owner plan, or free MIT self-hosting.',
		title: 'End-to-End Encrypted Team Sync & MIT Self-Hosting · Noura',
		description:
			'Sync your team’s shared Markdown brain across macOS, Windows, and Linux with zero-knowledge end-to-end encryption for up to 20 members under one owner plan, or self-host the MIT sync server free.',
		category: 'Platform',
		heading: ['End-to-end encrypted.', 'Hosted or self-hosted.'],
		intro:
			'Local workspaces need no account. When you want your shared Markdown folder synced across all your devices or shared with up to 20 teammates, turn on zero-knowledge encrypted sync under one owner plan or self-host the MIT sync server yourself.',
		visual: {
			kind: 'screen',
			file: 'files',
			alt: 'Noura workspace synced across devices with end-to-end encryption',
		},
		pillars: [
			{
				title: 'Zero-knowledge encryption',
				body: 'Your devices encrypt every file before upload. Encryption keys stay on member devices so our servers hold only ciphertext.',
			},
			{
				title: 'One owner plan, zero per-seat inflation',
				body: 'Start free with 1 workspace, 100 MB, unlimited devices, and 4 members. Standard ($4/mo yearly) covers 1 GB and 20 members; Plus ($8/mo yearly) covers 10 workspaces and 10 GB.',
			},
			{
				title: 'Free MIT self-hosting',
				body: 'Deploy the open-source sync server on your own machine or company infrastructure under the MIT license with zero subscription fees.',
			},
		],
		howHeading: ['Share one folder', 'across every device and teammate.'],
		howIntro:
			'Local work never depends on our servers. Add hosted encrypted sync or self-hosting only when you want shared access.',
		steps: [
			{
				title: 'Start offline with a local folder',
				body: 'Use notes, tasks, projects, calendar, voice, Chat, and Orbs locally on disk with no account required.',
			},
			{
				title: 'Turn on encrypted sync for a workspace',
				body: 'Sign in with passkeys or email to sync 1 workspace free (100 MB, 4 members, 5 MB max file), or upgrade for 1 GB to 100 GB and up to 20 members.',
			},
			{
				title: 'Or run the MIT sync server yourself',
				body: 'Clone the repository and self-host the sync server on your own hardware with no plan limits.',
			},
		],
		codeTitle: 'Self-host the MIT sync server',
		code: `git clone https://github.com/lobbystack/noura.git
cd noura
cargo run -p sync-server -- --help`,
		darkHeading: ['Plaintext never leaves', 'your team’s devices.'],
		darkBody:
			'The sync server stores only encrypted blobs and minimal routing metadata needed to coordinate devices, such as file sizes and workspace membership. Teammate edits and Orb outputs stay synchronized without exposing plaintext.',
		darkFacts: [
			'Free: $0, 1 workspace, 100 MB, 5 MB max file, 4 members, unlimited devices.',
			'Standard: $4/mo yearly ($5 monthly), 1 workspace, 1 GB, 5 MB max file, 20 members.',
			'Plus: $8/mo yearly ($10 monthly), 10 workspaces, 10 GB (or 100 GB at $16/mo yearly), 200 MB max file, 20 members.',
		],
		faqs: [
			{
				question: 'Can your team read my synced company workspace?',
				answer:
					'No. Every file is encrypted on your devices before upload, and decryption keys never leave member devices.',
			},
			{
				question: 'Are local search caches synced across devices?',
				answer:
					'No. Each computer builds its own local search cache directly from the synced Markdown files on disk.',
			},
			{
				question: 'Can I move from hosted sync to self-hosting later?',
				answer:
					'Yes. Your workspace always remains a regular folder of Markdown files on your devices, so switching or leaving takes zero exports.',
			},
		],
		related: ['files', 'projects', 'orbs'],
	},
};

const fr: Record<ProductSlug, ProductDetailData> = {
	notes: {
		slug: 'notes',
		name: 'Notes et docs',
		shortSummary:
			'Fichiers Markdown ordinaires que votre équipe et vos agents IA modifient directement.',
		title: 'Notes et documents Markdown partagés en local · Noura',
		description:
			'Rédigez guides internes, cahiers et comptes rendus en fichiers Markdown ordinaires dans un dossier à vous. Votre équipe et vos agents IA y travaillent sans enfermement.',
		category: 'Espace',
		heading: ['Notes et docs Markdown', 'pour votre équipe et vos agents.'],
		intro:
			'Rédigez manuels d’équipe, spécifications et comptes rendus dans un éditeur de bureau rapide. Chaque note s’enregistre en fichier Markdown ordinaire sur votre disque afin que vos collègues, vos outils externes et vos Orbs travaillent sur la même source.',
		visual: {
			kind: 'screen',
			file: 'files',
			alt: 'Noura affichant une note Markdown ouverte à côté de l’arborescence des dossiers',
		},
		pillars: [
			{
				title: 'Du Markdown à vous pour toujours',
				body: 'Chaque note s’enregistre en fichier .md lisible dans le dossier choisi. Ouvrez, recherchez ou sauvegardez vos documents avec n’importe quel éditeur, Git ou Time Machine.',
			},
			{
				title: 'Lisible par vos collègues et vos agents',
				body: 'Comme toute votre documentation vit en Markdown dans un dossier partagé, le Chat et vos Orbs lisent votre vrai contexte directement et gardent vos notes à jour.',
			},
			{
				title: 'Liens stables et écritures fiables',
				body: 'Déplacez ou renommez une note dans Noura ou le Finder sans briser les liens des tâches et projets. Chaque sauvegarde atteint le disque avant confirmation.',
			},
		],
		howHeading: ['Pensé pour les équipes,', 'les agents et la durée.'],
		howIntro:
			'La mise en page reste discrète pendant la rédaction, et vous pouvez inspecter le fichier exact sur disque à tout moment.',
		steps: [
			{
				title: 'Ouvrir n’importe quel dossier sur disque',
				body: 'Créez un espace d’équipe ou ouvrez un dossier Markdown existant. Chaque note s’ouvre dans son onglet à côté de vos PDF de référence.',
			},
			{
				title: 'Relier la documentation au travail en cours',
				body: 'Transformez les points ouverts d’une réunion en tâches assignées, reliez des notes aux tableaux de projet ou demandez au Chat de mettre une fiche à jour.',
			},
			{
				title: 'Modifier ailleurs en toute sécurité',
				body: 'Changez vos fichiers avec Git, un script ou un autre éditeur. Noura recharge les changements du disque et vous invite à réviser les modifications concurrentes.',
			},
		],
		darkHeading: ['Votre cerveau partagé reste lisible', 'même sans Noura.'],
		darkBody:
			'Votre espace demeure un dossier ordinaire de fichiers Markdown. Sauvegardez-le avec Git, rsync ou Time Machine et ouvrez chaque note dans dix ans.',
		darkFacts: [
			'Fonctionne hors ligne sur macOS, Windows et Linux sans compte.',
			'Une note non modifiée reste identique octet par octet entre ouverture et fermeture.',
			'Se synchronise jusqu’à 20 membres en chiffrement de bout en bout ou reste purement local.',
		],
		darkPart: 'file-tree',
		faqs: [
			{
				question: 'Noura enferme-t-il mes notes dans une base propriétaire\u00a0?',
				answer:
					'Non. Chaque note reste un fichier Markdown standard dans le dossier choisi sur votre disque.',
			},
			{
				question: 'Le Chat et les Orbs peuvent-ils lire et modifier mes notes\u00a0?',
				answer:
					'Oui. Comme vos notes sont des fichiers Markdown ordinaires dans votre dossier, le Chat et les Orbs peuvent résumer des réunions, rédiger des guides et créer des tâches selon vos réglages d’approbation.',
			},
			{
				question: 'Que se passe-t-il si quelqu’un renomme une note hors de Noura\u00a0?',
				answer:
					'Noura détecte le renommage sur disque et garde intacts les liens vers vos tâches et tableaux de projet.',
			},
		],
		related: ['files', 'tasks', 'orbs'],
	},
	files: {
		slug: 'files',
		name: 'Fichiers et PDF',
		shortSummary:
			'Un dossier ordinaire réunissant notes Markdown, PDF et images côte à côte.',
		title: 'Dossier local ouvert, PDF et fichiers de référence · Noura',
		description:
			'Gardez documents d’entreprise, PDF, factures et images dans un seul dossier sur votre disque avec lecture par onglets, édition externe sûre et accès direct pour vos agents.',
		category: 'Espace',
		heading: ['Un dossier sur disque.', 'Notes, PDF et images ensemble.'],
		intro:
			'Un espace Noura est un dossier ordinaire sur votre ordinateur. Consultez contrats, articles, factures et captures dans des onglets voisins de vos notes Markdown pendant que Git, le Finder et vos Orbs travaillent dans le même répertoire.',
		visual: { kind: 'part', name: 'file-tree' },
		pillars: [
			{
				title: 'PDF et images dans des onglets voisins',
				body: 'Ouvrez cahiers des charges, plans de cours, reçus et captures dans la même fenêtre que vos fichiers Markdown au lieu de fouiller plusieurs dossiers.',
			},
			{
				title: 'Compatible avec Git et vos autres logiciels',
				body: 'Ajoutez, déplacez ou modifiez des fichiers depuis le Finder, l’Explorateur ou Git. Noura surveille le dossier, rafraîchit les onglets et signale les conflits.',
			},
			{
				title: 'Strictement borné à votre dossier',
				body: 'Chaque outil, extension et agent reste cantonné de façon sûre au dossier que vous avez choisi.',
			},
		],
		howHeading: ['Des dossiers transparents', 'dès le premier jour.'],
		howIntro:
			'Inspectez votre espace dans n’importe quel gestionnaire de fichiers. Tout vit dans des sous-dossiers ordinaires sans archive cachée.',
		steps: [
			{
				title: 'Choisir un dossier sur votre machine',
				body: 'Pointez Noura vers un dossier neuf ou existant sur votre disque et organisez notes, documents et tâches aussitôt.',
			},
			{
				title: 'Lire vos références près de vos brouillons',
				body: 'Gardez un PDF client ouvert dans un onglet pendant que vous rédigez des notes ou assignez des tâches dans le suivant.',
			},
			{
				title: 'Protéger les éditions externes',
				body: 'Quand un autre logiciel ou un collègue modifie un fichier ouvert sur disque, Noura compare les versions pour éviter tout écrasement silencieux.',
			},
		],
		codeTitle: 'Exemple de dossier sur disque',
		code: `espace-equipe/
├── notes/
│   └── lancement-site.md
├── docs/
│   └── contrat-fournisseur.pdf
├── taches/
└── orbs/`,
		darkHeading: ['Fichiers ordinaires.', 'Propriété permanente.'],
		darkBody:
			'Votre dossier renferme la vraie source de vérité\u00a0: des notes Markdown ordinaires à côté de PDF et d’images standards sur lesquels votre équipe et vos agents travaillent directement.',
		darkFacts: [
			'Lisibles dans tout éditeur ou gestionnaire de fichiers sur macOS, Windows et Linux.',
			'Les déplacements et renommages préservent les liens entre notes, tâches et projets.',
			'Sauvegarde directe avec Time Machine, rsync ou Git.',
		],
		faqs: [
			{
				question: 'Noura convertit-il mes PDF ou déplace-t-il mes fichiers\u00a0?',
				answer:
					'Non. Vos PDF, images et notes Markdown restent exactement là où vous les placez dans votre dossier.',
			},
			{
				question: 'Quelle taille de fichier accepte la synchronisation hébergée\u00a0?',
				answer:
					'Les forfaits Gratuit et Standard prennent en charge les fichiers jusqu’à 5\u00a0Mo, et Plus jusqu’à 200\u00a0Mo par fichier.',
			},
			{
				question: 'Que se passe-t-il si une autre app modifie un fichier ouvert\u00a0?',
				answer:
					'Noura surveille le disque et recharge immédiatement les onglets intacts, ou vous invite à comparer lorsque les deux éditeurs ont modifié le fichier.',
			},
		],
		related: ['notes', 'sync', 'orbs'],
	},
	search: {
		slug: 'search',
		name: 'Recherche plein texte',
		shortSummary:
			'Repérage hors ligne instantané sur noms de fichiers, notes, tâches et transcriptions.',
		title: 'Recherche plein texte hors ligne · Noura',
		description:
			'Retrouvez noms de fichiers, notes Markdown, tâches, projets, transcriptions et journaux d’Orbs en millisecondes hors ligne depuis votre clavier.',
		category: 'Espace',
		heading: ['Retrouvez fichier ou passage', 'en quelques millisecondes.'],
		intro:
			'Tapez un mot dans la palette de commandes pour voir les fichiers correspondants avec chaque note, tâche, transcription ou projet qui le cite, hors ligne et directement sur votre ordinateur.',
		visual: { kind: 'part', name: 'palette' },
		pillars: [
			{
				title: 'Noms et texte complet',
				body: 'Cherchez titres de fichiers, chemins, paragraphes de notes, descriptions de tâches, transcriptions et fiches de projet en une seule requête.',
			},
			{
				title: 'Exécution locale sur votre appareil',
				body: 'Chaque recherche tourne sur votre machine sans appel réseau ni indexation dans un nuage distant.',
			},
			{
				title: 'À jour avec les changements sur disque',
				body: 'Ajoutez ou éditez des fichiers hors de Noura et votre cache de recherche local se met à jour tout seul.',
			},
		],
		howHeading: ['Repérage local instantané,', 'zéro base infonuagique.'],
		howIntro:
			'Votre ordinateur entretient un cache de recherche jetable à partir de votre dossier Markdown afin que la recherche reste rapide et privée.',
		steps: [
			{
				title: 'Ouvrir la palette de commandes',
				body: 'Lancez la recherche depuis n’importe quel écran pour sauter vers vos notes, tâches et projets.',
			},
			{
				title: 'Filtrer par nom ou par contenu',
				body: 'Les fichiers correspondants s’affichent en tête, suivis des notes, tâches et transcriptions contenant vos termes.',
			},
			{
				title: 'Rester synchronisé avec le disque',
				body: 'Les fichiers ajoutés par vos collègues, Git ou vos Orbs deviennent cherchables aussitôt.',
			},
		],
		darkHeading: ['La recherche reste privée', 'sur votre ordinateur.'],
		darkBody:
			'La synchronisation hébergée n’indexe jamais vos fichiers en clair sur nos serveurs. Chaque appareil tient son propre cache local depuis votre dossier Markdown.',
		darkFacts: [
			'Aucune requête serveur pour la recherche plein texte.',
			'Gère proprement la ponctuation et les mots partiels.',
			'Se reconstruit automatiquement depuis vos fichiers au besoin.',
		],
		faqs: [
			{
				question: 'Noura envoie-t-il mes fichiers vers un serveur de recherche\u00a0?',
				answer:
					'Non. L’indexation et les requêtes restent entièrement locales sur votre ordinateur.',
			},
			{
				question: 'La recherche fonctionne-t-elle hors ligne\u00a0?',
				answer:
					'Oui. La recherche plein texte fonctionne sans connexion sur macOS, Windows et Linux.',
			},
			{
				question: 'Puis-je chercher dans les tâches, transcriptions et projets\u00a0?',
				answer:
					'Oui. Une seule recherche parcourt notes, noms de fichiers, tâches, transcriptions et projets de l’espace.',
			},
		],
		related: ['notes', 'files', 'tasks'],
	},
	tasks: {
		slug: 'tasks',
		name: 'Tâches',
		shortSummary:
			'Tâches Markdown avec responsables, échéances et liens source pour votre équipe et vos Orbs.',
		title: 'Extension Tâches partagées en Markdown · Noura',
		description:
			'Capturez vos tâches dans une boîte de réception, assignez responsables, priorités et échéances, et reliez chaque livrable à sa note. Chaque tâche reste un fichier Markdown modifiable par votre équipe et vos Orbs.',
		category: 'Planification',
		heading: ['Tâches reliées au contexte.', 'Partagées avec vos Orbs.'],
		intro:
			'Capturez les suivis dans une boîte de réception, fixez responsables, priorités et échéances, puis reliez chaque tâche au compte rendu ou à la fiche de projet d’origine. Chaque tâche vit dans son propre fichier Markdown sur disque.',
		visual: {
			kind: 'screen',
			file: 'tasks',
			alt: 'Vue Tâches dans Noura affichant les tâches groupées par date à côté du panneau de détail',
		},
		pillars: [
			{
				title: 'De la boîte de réception au travail assigné',
				body: 'Notez vite vos rappels dans la boîte de réception, puis attribuez responsables, priorités, échéances et projets en planifiant la semaine.',
			},
			{
				title: 'Liens directs vers les notes sources',
				body: 'Revenez en un clic d’une tâche à la transcription, au cahier ou à la note où la décision s’est prise.',
			},
			{
				title: 'Ouvertes au Chat et aux Orbs',
				body: 'Demandez au Chat d’extraire les suivis d’une réunion ou laissez un Orb planifié créer des tâches dès que des journaux ou appels demandent action.',
			},
		],
		howHeading: ['Transformez notes et appels', 'en actions suivies.'],
		howIntro:
			'Tâches est livrée comme extension intégrée activable par dossier. Gardez-la active dans vos espaces d’équipe et éteinte dans vos archives de lecture.',
		steps: [
			{
				title: 'Activer Tâches dans Paramètres > Extensions',
				body: 'Allumez Tâches pour un espace. La désactiver plus tard masque l’écran et laisse tous les fichiers Markdown de tâches intacts.',
			},
			{
				title: 'Créer à la main, par Chat ou par Orb',
				body: 'Ajoutez vos tâches vous-même, demandez au Chat d’extraire les suivis d’une note ou déclenchez un Orb à la fin d’une transcription.',
			},
			{
				title: 'Suivre par échéance ou par projet',
				body: 'Regroupez vos tâches par date dans Tâches, faites-les avancer sur un tableau de projet ou voyez-les à côté de vos réunions dans Calendrier.',
			},
		],
		darkHeading: ['Chaque tâche est un fichier', 'à vous pour toujours.'],
		darkBody:
			'Chaque tâche enregistre son statut, son responsable, sa priorité et son échéance directement dans un fichier Markdown lisible de votre dossier, sans table privée.',
		darkFacts: [
			'S’active ou se désactive par dossier sans perdre un seul fichier.',
			'Les tâches datées apparaissent automatiquement dans Calendrier.',
			'Accessibles à votre équipe par synchro chiffrée ainsi qu’au Chat, aux Orbs et aux clients MCP de confiance.',
		],
		darkPart: 'task-rows',
		faqs: [
			{
				question: 'Tâches fonctionne-t-il si je désactive l’extension Projets\u00a0?',
				answer:
					'Oui. Tâches, Projets et Calendrier sont des extensions indépendantes qui se relient automatiquement lorsqu’elles sont actives ensemble.',
			},
			{
				question: 'Un Orb peut-il créer ou mettre à jour les tâches de l’équipe\u00a0?',
				answer:
					'Oui. Donnez à un Orb l’accès aux tâches dans son fichier Markdown et il pourra ouvrir des suivis depuis un bilan matinal ou une transcription terminée selon vos règles d’approbation.',
			},
			{
				question: 'Où sont rangées mes tâches sur disque\u00a0?',
				answer:
					'Chaque tâche vit dans son propre fichier Markdown lisible à l’intérieur de votre dossier de travail.',
			},
		],
		related: ['projects', 'calendar', 'orbs'],
	},
	projects: {
		slug: 'projects',
		name: 'Tableaux de projet',
		shortSummary:
			'Suivez livrables et étapes directement sur vos fichiers Markdown partagés.',
		title: 'Tableaux de projet en Markdown local · Noura',
		description:
			'Organisez tâches, cahiers et jalons sur des tableaux de projet dans votre espace Markdown ouvert. Partagez jusqu’à 20 membres et laissez vos agents tenir le statut à jour.',
		category: 'Planification',
		heading: ['Tableaux de projet', 'sur fichiers partagés.'],
		intro:
			'Regroupez les tâches liées, suivez chaque étape jusqu’à la livraison et gardez vos spécifications près des livrables. Activez l’extension Projets dans vos dossiers clients, lancements ou trimestres d’équipe.',
		visual: {
			kind: 'screen',
			file: 'tasks',
			alt: 'Tableau et liste de projet dans Noura',
		},
		pillars: [
			{
				title: 'Tableaux sans duplication',
				body: 'Projets organise vos fichiers Markdown de tâches existants au lieu de recopier le travail dans une autre base.',
			},
			{
				title: 'Cahiers près des livrables actifs',
				body: 'Réunissez spécifications, notes clients, transcriptions d’appels et tâches actives dans un seul dossier partagé.',
			},
			{
				title: 'Prêts pour l’équipe et les Orbs',
				body: 'Partagez vos tableaux en direct jusqu’à 20 personnes en synchro chiffrée de bout en bout, et laissez le Chat ou vos Orbs actualiser les livrables sur disque.',
			},
		],
		howHeading: ['Du cahier des charges', 'au travail livré.'],
		howIntro:
			'Projets relie votre documentation Markdown et vos tâches individuelles dans une vue commune pour votre équipe et vos agents.',
		steps: [
			{
				title: 'Activer Projets par dossier',
				body: 'Allumez Projets avec Tâches dans Paramètres > Extensions pour vos espaces d’équipe, de clients ou d’études.',
			},
			{
				title: 'Définir le cadre dans un fichier projet',
				body: 'Notez objectifs, dates cibles et statut courant directement dans le fichier Markdown du projet.',
			},
			{
				title: 'Faire avancer chaque livrable',
				body: 'Déplacez les tâches par étape sur le tableau, éditez les détails dans le panneau latéral ou laissez un Orb quotidien signaler les blocages.',
			},
		],
		darkHeading: ['Avancement partagé,', 'vitesse locale.'],
		darkBody:
			'Chaque mise à jour sur un tableau s’écrit d’abord sur votre disque. Partagez un espace jusqu’à 20 collègues en synchro chiffrée, ou auto-hébergez le serveur MIT.',
		darkFacts: [
			'Standard (4\u00a0$ US/mois annuel) et Plus (8\u00a0$ US/mois annuel) couvrent jusqu’à 20 membres par espace.',
			'La synchro gratuite couvre 1 espace et jusqu’à 4 membres.',
			'Plus couvre jusqu’à 10 dossiers clients ou services synchronisés distincts.',
		],
		faqs: [
			{
				question: 'Désactiver Projets supprime-t-il mes tâches\u00a0?',
				answer:
					'Non. Masquer l’extension Projets laisse intacts tous les fichiers Markdown de projets et de tâches sur votre disque.',
			},
			{
				question: 'Le Chat, les Orbs ou MCP peuvent-ils mettre à jour un projet\u00a0?',
				answer:
					'Oui. Le Chat et les Orbs respectent vos contrôles d’approbation, et les clients MCP externes de confiance peuvent mettre à jour les mêmes fichiers de tâches.',
			},
			{
				question: 'Une PME peut-elle séparer chaque client dans son espace\u00a0?',
				answer:
					'Oui. En local le nombre d’espaces est illimité, et le forfait Plus synchronise jusqu’à 10 espaces chiffrés.',
			},
		],
		related: ['tasks', 'calendar', 'sync'],
	},
	calendar: {
		slug: 'calendar',
		name: 'Calendrier',
		shortSummary:
			'Vues mois, semaine et jour hors ligne réunissant événements, échéances et Orbs.',
		title: 'Calendrier hors ligne et échéances · Noura',
		description:
			'Consultez événements et échéances de tâches ensemble en vue mois, semaine ou jour dans votre espace Markdown partagé, hors ligne sur ordinateur.',
		category: 'Planification',
		heading: ['Événements et échéances', 'dans un calendrier ouvert.'],
		intro:
			'Passez des vues mois à semaine ou jour pour planifier réunions d’équipe et remises à venir. Tout s’enregistre dans votre dossier ouvert et fonctionne hors ligne sur macOS, Windows et Linux.',
		visual: {
			kind: 'screen',
			file: 'calendar',
			alt: 'Vue mensuelle du calendrier Noura affichant événements et tâches dues',
		},
		pillars: [
			{
				title: 'Vues mois, semaine et jour',
				body: 'Prenez du recul sur vos semaines de lancement ou d’examens, ou concentrez-vous sur l’horaire d’aujourd’hui.',
			},
			{
				title: 'Échéances affichées automatiquement',
				body: 'Quand Tâches et Calendrier sont actifs, chaque tâche datée paraît d’elle-même le jour voulu à côté de vos rencontres.',
			},
			{
				title: 'Visible par vos agents',
				body: 'Comme vos rendez-vous et échéances vivent dans votre dossier Markdown, un Orb matinal peut préparer votre résumé du jour automatiquement.',
			},
		],
		howHeading: ['Planifiez votre semaine', 'près de vos vrais fichiers.'],
		howIntro:
			'Gardez dates limites et rencontres à côté des documents et tâches qui s’y rapportent.',
		steps: [
			{
				title: 'Activer Calendrier par espace',
				body: 'Allumez Calendrier dans Paramètres > Extensions pour les dossiers que vous planifiez.',
			},
			{
				title: 'Dater à la main ou via le Chat',
				body: 'Fixez vos échéances dans Tâches, ajoutez des événements sur la grille ou demandez au Chat de planifier les suivis d’une note.',
			},
			{
				title: 'Commencer chaque matin prêt',
				body: 'Ouvrez la vue Jour hors ligne chaque matin ou laissez un Orb planifié résumer vos prochaines remises.',
			},
		],
		darkHeading: ['Horaires hors ligne,', 'navigation immédiate.'],
		darkBody:
			'Calendrier lit directement vos fichiers locaux pour que le passage d’un mois ou d’une journée à l’autre reste instantané sans connexion Internet.',
		darkFacts: [
			'Fonctionne hors ligne sur portable, en déplacement ou en salle de cours.',
			'Se synchronise entre vos appareils et jusqu’à 20 collègues en synchro chiffrée.',
			'Tourne comme extension isolée optionnelle activable dossier par dossier.',
		],
		darkPart: 'calendar-day',
		faqs: [
			{
				question: 'Faut-il recopier les tâches pour les voir au calendrier\u00a0?',
				answer:
					'Non. Toute tâche dotée d’une échéance apparaît automatiquement à la date correspondante dans Calendrier.',
			},
			{
				question: 'Le calendrier fonctionne-t-il sans Internet\u00a0?',
				answer:
					'Oui. Toutes les vues lisent et enregistrent directement dans les fichiers locaux de votre espace.',
			},
			{
				question: 'Puis-je désactiver Calendrier dans un dossier et le garder ailleurs\u00a0?',
				answer:
					'Oui. Le choix des extensions est enregistré séparément pour chaque espace.',
			},
		],
		related: ['tasks', 'projects', 'orbs'],
	},
	ai: {
		slug: 'ai',
		name: 'Chat IA',
		shortSummary:
			'Chat interactif sur votre dossier avec commandes en bac à sable, autodocumentation, création d’extensions et vos propres clés ou Ollama.',
		title: 'Chat IA interactif local pour votre espace · Noura',
		description:
			'Travaillez directement sur votre dossier Markdown dans le Chat. Commandes en bac à sable, création d’extensions hors ligne, outils externes via MCP et 300+ fournisseurs, ChatGPT ou Ollama sans crédits IA.',
		category: 'IA et agents',
		heading: ['Un Chat interactif pensé', 'pour votre dossier ouvert.'],
		intro:
			'Le Chat agit directement dans votre espace Markdown. Lisez et éditez des notes, assignez des tâches, lancez des commandes en bac à sable système, interrogez vos outils externes via MCP en mode code ou demandez au Chat de compiler une nouvelle extension isolée hors ligne. Branchez vos propres clés API, ChatGPT Plus ou Pro, ou Ollama en local.',
		visual: {
			kind: 'screen',
			file: 'ai',
			alt: 'Clavardage IA dans Noura répondant sur les tâches à venir et créant une tâche',
		},
		pillars: [
			{
				title: 'Édition directe et commandes en bac à sable',
				body: 'Le Chat lit vos notes Markdown, vos tâches et la documentation intégrée de Noura, modifie vos fichiers sur place et exécute des commandes en bac à sable système sous votre contrôle.',
			},
			{
				title: 'L’extension qu’il vous faut, sur demande',
				body: 'Besoin d’un suivi ou d’un outil propre à votre équipe\u00a0? Décrivez-le dans le Chat. Noura écrit, compile hors ligne sans outil de développement et installe une extension isolée, prête à l’emploi.',
			},
			{
				title: 'Vos modèles, zéro marge sur les crédits',
				body: 'Connectez vos clés pour plus de 300 fournisseurs (Anthropic, OpenAI, Google Gemini, DeepSeek, Groq, xAI, Mistral), utilisez ChatGPT Plus ou Pro, ou lancez Ollama hors ligne. Vos clés restent dans le trousseau système.',
			},
		],
		howHeading: ['Agissez en direct sur vos fichiers,', 'gardez la main sur chaque geste.'],
		howIntro:
			'Chaque note, tâche, projet et conversation demeure en Markdown ordinaire dans votre dossier afin que vous puissiez tout relire et modifier.',
		steps: [
			{
				title: 'Choisir votre fournisseur ou Ollama',
				body: 'Ouvrez Paramètres > Extensions > Chat, sélectionnez un des 300+ fournisseurs, ChatGPT Plus ou Pro, ou Ollama en local, et enregistrez vos clés dans le trousseau système.',
			},
			{
				title: 'Éditer vos docs, lancer des vérifications ou créer une extension',
				body: 'Demandez au Chat d’extraire des tâches d’une réunion, de vérifier des journaux dans le bac à sable, de joindre vos applications via MCP en mode code ou de créer et d’installer une nouvelle extension.',
			},
			{
				title: 'Approuver les gestes sensibles à votre rythme',
				body: 'Les nouveaux clavardages démarrent en mode Auto\u00a0: les modifications réversibles dans le cadre s’exécutent et Noura demande avant de supprimer, d’élargir la portée ou de joindre un nouvel hôte. Passez en mode Ask pour tout confirmer.',
			},
		],
		darkHeading: ['Historique en Markdown.', 'Clés gardées au trousseau.'],
		darkBody:
			'Vos conversations s’enregistrent en fichiers Markdown lisibles dans votre dossier. Vos clés API demeurent dans le trousseau système et n’entrent jamais dans vos fichiers, caches locaux ou sauvegardes synchronisées.',
		darkFacts: [
			'Zéro marge de Noura sur les jetons, quel que soit le fournisseur ou modèle local.',
			'Les fournisseurs infonuagiques reçoivent uniquement ce que le Chat lit; Ollama garde tout hors ligne.',
			'La recherche web sans clé cite ses sources et se désactive espace par espace.',
			'Vous pouvez éteindre l’extension Chat dans n’importe quel dossier.',
		],
		darkPart: 'ai-chat',
		faqs: [
			{
				question: 'Quelle différence entre le Chat et les Orbs\u00a0?',
				answer:
					'Le Chat sert à travailler en direct sur votre dossier, exécuter des commandes et bâtir des extensions sur mesure. Les Orbs sont des agents autonomes définis en Markdown qui tournent selon un horaire, surveillent vos fichiers, gardent une mémoire persistante et attendent des approbations signées par votre appareil.',
			},
			{
				question: 'Quels fournisseurs et modèles locaux fonctionnent dans le Chat\u00a0?',
				answer:
					'Branchez des clés API pour plus de 300 fournisseurs (dont Anthropic, OpenAI, Google Gemini, DeepSeek, Groq, xAI, Mistral, Cohere et OpenRouter), un serveur personnalisé, ChatGPT Plus ou Pro, ou des modèles locaux hors ligne avec Ollama.',
			},
			{
				question: 'Le Chat peut-il créer des extensions Noura sans outil de programmation\u00a0?',
				answer:
					'Oui. Décrivez l’outil ou l’application que vous voulez dans le Chat. Noura génère, compile hors ligne sans environnement de développement et installe l’extension isolée, prête à l’emploi. Le clavardage dit ensuite ce que l’extension peut faire, comme lire vos notes ou se connecter à un site.',
			},
			{
				question: 'Où sont stockées mes clés API\u00a0?',
				answer:
					'Dans le trousseau de votre système d’exploitation. Noura n’écrit jamais vos clés dans vos fichiers Markdown, caches locaux ou sauvegardes.',
			},
			{
				question: 'Le Chat peut-il supprimer un fichier ou joindre un site sans demander\u00a0?',
				answer:
					'Non. En mode Auto, Noura pause pour approbation avant toute suppression, sortie de portée ou connexion à un nouvel hôte. Activez le mode Ask dans Paramètres > Extensions > Chat pour confirmer chaque modification.',
			},
		],
		related: ['orbs', 'plugins', 'mcp'],
	},
	orbs: {
		slug: 'orbs',
		name: 'Orbs',
		shortSummary:
			'Agents Markdown autonomes avec horaires, surveillance de fichiers, bac à sable système et approbations signées.',
		title: 'Orbs : agents IA autonomes de longue durée en Markdown · Noura',
		description:
			'Confiez routines, points du matin, tri de fichiers et suivis d’appels à des Orbs définis en Markdown. Bac à sable système, approbations signées par l’appareil, contrôle mobile et zéro crédit IA.',
		category: 'IA et agents',
		heading: ['Des agents IA autonomes', 'dans votre dossier Markdown.'],
		intro:
			'Un Orb est un agent proactif défini dans un simple fichier Markdown de votre espace. Faites-le tourner selon un horaire, réagir aux changements de fichiers ou aux transcriptions terminées, garder une mémoire persistante en Markdown, lancer des commandes en bac à sable système et soumettre ses approbations signées sur ordinateur ou mobile sans aucune taxe en crédits.',
		visual: { kind: 'part', name: 'ai-chat' },
		pillars: [
			{
				title: 'Horaires, surveillance de fichiers et événements',
				body: 'Lancez un Orb chaque matin de semaine à 8\u00a0h pour le point du jour, surveillez vos dossiers de journaux ou déclenchez un suivi dès la fin d’une transcription.',
			},
			{
				title: 'Bac à sable système et approbations signées',
				body: 'Les commandes tournent en bac à sable système avec suivi de contamination des données externes. Les Orbs pausent devant une approbation signée sur votre appareil avant de supprimer, d’élargir l’accès ou de joindre un hôte inconnu.',
			},
			{
				title: 'Mémoire en Markdown et contrôle mobile',
				body: 'Chaque Orb enregistre sa mémoire persistante et ses journaux en Markdown ordinaire lisible dans Git. Suivez l’avancement et approuvez ou mettez en pause une étape depuis votre téléphone.',
			},
		],
		howHeading: ['Du travail autonome', 'lisible et réversible.'],
		howIntro:
			'Plutôt que d’enfermer vos agents dans une machine infonuagique facturée aux crédits, Noura exécute les Orbs en local sur votre propre dossier et vos propres modèles.',
		steps: [
			{
				title: 'Décrire l’Orb en Markdown ordinaire',
				body: 'Indiquez son objectif, les outils d’espace et MCP autorisés, le mode d’approbation et ses déclencheurs (horaire, fichiers surveillés ou événements) dans un fichier Markdown.',
			},
			{
				title: 'Laisser l’Orb travailler en arrière-plan',
				body: 'L’Orb lit vos notes, tâches et calendrier, lance des vérifications en bac à sable, appelle des outils externes via MCP en mode code et met à jour sa mémoire Markdown.',
			},
			{
				title: 'Approuver sur ordinateur ou mobile, ou annuler',
				body: 'Approuvez ou bloquez toute étape en attente avec une signature de votre appareil, inspectez chaque fichier modifié et cliquez sur Annuler l’exécution pour revenir en arrière.',
			},
		],
		codeTitle: 'Exemple de fichier Orb en Markdown',
		code: `---
id: orb_01jd8x3k9q2m7v4c6b1n0p5r8t
type: orb
tools:
- tasks__list
- tasks__create
approval: auto
triggers:
- schedule 0 8 * * 1-5
- event transcription.finished
---
Préparer le point du matin à partir des tâches ouvertes et des journaux de nuit.
À la fin d’une transcription, créer une tâche pour chaque engagement.`,
		darkHeading: ['Vos modèles, votre dossier,', 'zéro taxe en crédits.'],
		darkBody:
			'Les Orbs utilisent vos propres clés API (300+ fournisseurs), ChatGPT Plus ou Pro, ou Ollama hors ligne, sans aucune marge par action de la part de Noura. Instructions, mémoire et résultats restent en Markdown sur disque.',
		darkFacts: [
			'Tourne sur votre matériel en bac à sable système plutôt que sur un serveur tiers.',
			'Autorisations signées par l’appareil et suivi de contamination contre les contenus piégés.',
			'Approuvez, mettez en pause ou inspectez les exécutions à distance depuis votre téléphone.',
			'Annuler l’exécution rétablit en un clic les fichiers modifiés par un Orb.',
		],
		faqs: [
			{
				question: 'Les Orbs facturent-ils des crédits IA à chaque exécution\u00a0?',
				answer:
					'Non. Noura ne facture aucuns frais en crédits IA. Les Orbs tournent directement sur vos propres clés API, votre accès ChatGPT Plus ou Pro, ou des modèles locaux gratuits avec Ollama.',
			},
			{
				question: 'Comment Noura empêche-t-il un Orb de faire une action destructrice\u00a0?',
				answer:
					'Chaque Orb déclare sa liste précise d’outils, exécute ses commandes en bac à sable système, suit les données externes non fiables et pause pour une approbation signée avant de supprimer des fichiers, d’élargir sa portée ou de contacter un nouvel hôte. Vous pouvez aussi activer le mode Ask pour tout confirmer ou annuler l’exécution ensuite.',
			},
			{
				question: 'Puis-je approuver un Orb lorsque je ne suis pas à mon bureau\u00a0?',
				answer:
					'Oui. Les Orbs prennent en charge la revue et le contrôle à distance depuis mobile pour vérifier l’état et approuver ou bloquer une étape depuis votre téléphone.',
			},
			{
				question: 'Où vivent la définition et la mémoire d’un Orb\u00a0?',
				answer:
					'Les deux vivent en fichiers Markdown ordinaires dans votre dossier de travail, prêts à être relus, édités ou suivis dans Git.',
			},
		],
		related: ['ai', 'mcp', 'tasks'],
	},
	dictation: {
		slug: 'dictation',
		name: 'Dictée locale',
		shortSummary:
			'Reconnaissance vocale sur appareil dans votre dossier Markdown ou vos autres applications.',
		title: 'Dictée vocale locale sur votre poste · Noura',
		description:
			'Dictez notes, tâches rapides et messages sur macOS, Windows et Linux avec des modèles vocaux exécutés directement sur votre ordinateur.',
		category: 'IA et voix',
		heading: ['Dictez vite.', 'Gardez la voix sur votre appareil.'],
		intro:
			'Activez l’extension Dictée pour télécharger des modèles vocaux sur votre poste. Captez vos idées directement dans votre espace Markdown pour votre équipe ou vos Orbs, ou collez le texte dicté dans n’importe quelle autre application.',
		visual: { kind: 'part', name: 'plugins' },
		pillars: [
			{
				title: 'Exécution locale sur votre machine',
				body: 'La reconnaissance vocale tourne dans le moteur natif de Noura grâce à des modèles enregistrés directement sur votre ordinateur.',
			},
			{
				title: 'Dictez dans Noura ou ailleurs',
				body: 'Parlez directement dans une note ou une tâche de votre espace partagé, ou collez le texte reconnu dans vos courriels, messageries et éditeurs.',
			},
			{
				title: 'Prêt pour le Chat et les Orbs',
				body: 'Vos notes dictées arrivent en Markdown ordinaire dans votre dossier, prêtes à être organisées par le Chat ou transformées en tâches par un Orb.',
			},
		],
		howHeading: ['Parlez naturellement,', 'obtenez du Markdown propre.'],
		howIntro:
			'La capture audio tourne nativement sur votre ordinateur pour rester rapide et privée sans envoyer d’extraits vocaux en ligne.',
		steps: [
			{
				title: 'Activer Dictée dans Paramètres > Extensions',
				body: 'Allumez Dictée dans les espaces où vous souhaitez capturer à la voix.',
			},
			{
				title: 'Télécharger un modèle vocal local',
				body: 'Choisissez un modèle adapté à votre machine dans le catalogue intégré. Noura le conserve dans les données de l’appareil hors du dossier synchronisé.',
			},
			{
				title: 'Dicter partout sur votre bureau',
				body: 'Utilisez votre raccourci, parlez et voyez le texte s’inscrire dans votre note Markdown ou l’application active.',
			},
		],
		darkHeading: ['Votre audio ne touche jamais', 'les serveurs de Noura.'],
		darkBody:
			'Le son du microphone reste strictement sur votre ordinateur. Dictée n’envoie aucun enregistrement dans le nuage et fonctionne hors ligne dès qu’un modèle est téléchargé.',
		darkFacts: [
			'Fonctionne hors ligne sur macOS, Windows et Linux après téléchargement du modèle.',
			'Les choix de micro et de modèle restent propres à chaque appareil hors des dossiers synchronisés.',
			'Tourne comme extension isolée optionnelle servie par le moteur vocal natif.',
		],
		faqs: [
			{
				question: 'La dictée exige-t-elle Internet\u00a0?',
				answer:
					'Uniquement pour télécharger un modèle au départ. Ensuite, elle fonctionne entièrement hors ligne sur votre ordinateur.',
			},
			{
				question: 'Puis-je coller le texte dicté hors de Noura\u00a0?',
				answer:
					'Oui. Dictée permet de coller directement le texte reconnu dans vos autres applications de bureau.',
			},
			{
				question: 'Les modèles vocaux comptent-ils dans mon stockage synchronisé\u00a0?',
				answer:
					'Non. Modèles et préférences de microphone vivent dans le dossier local de l’application, séparément de vos espaces synchronisés.',
			},
		],
		related: ['transcription', 'notes', 'ai'],
	},
	transcription: {
		slug: 'transcription',
		name: 'Transcription',
		shortSummary:
			'Transcriptions locales micro et audio système qui déclenchent vos Orbs et tâches.',
		title: 'Transcription locale de réunions · Noura',
		description:
			'Captez microphone et audio système sur votre ordinateur, enregistrez des transcriptions Markdown dans votre dossier partagé et déclenchez un Orb pour consigner les suivis.',
		category: 'IA et voix',
		heading: ['Transcrivez chaque appel', 'sur votre ordinateur.'],
		intro:
			'Activez Transcription pour capter votre microphone et l’audio système pendant vos appels clients, mêlées d’équipe, entrevues ou cours. Des modèles vocaux locaux écrivent la transcription en Markdown directement dans votre dossier partagé sans aucun robot dans l’appel.',
		visual: { kind: 'part', name: 'plugins' },
		pillars: [
			{
				title: 'Microphone plus audio système',
				body: 'Captez les deux côtés d’une rencontre ou d’un cours directement sur votre poste sans inviter de robot externe.',
			},
			{
				title: 'Transcriptions Markdown sur appareil',
				body: 'L’audio passe par des modèles vocaux locaux sur votre machine et s’enregistre en Markdown lisible dans votre dossier.',
			},
			{
				title: 'Suivis automatiques par Orb',
				body: 'Déclenchez un Orb dès la fin de la transcription pour résumer les décisions, mettre à jour vos notes de projet et assigner les tâches à votre équipe.',
			},
		],
		howHeading: ['Captez chaque appel', 'sans robot infonuagique.'],
		howIntro:
			'Enregistrez réunions d’équipe et cours en privé sur votre machine et transformez vos échanges en mémoire Markdown partagée.',
		steps: [
			{
				title: 'Activer Transcription dans Paramètres > Extensions',
				body: 'Allumez Transcription dans votre espace et téléchargez un modèle vocal local.',
			},
			{
				title: 'Enregistrer micro et audio système',
				body: 'Démarrez une capture depuis le panneau Transcription au début de votre appel, entrevue ou cours.',
			},
			{
				title: 'Passer la transcription à un Orb',
				body: 'Relisez le fichier Markdown, partagez-le par synchro chiffrée ou laissez un Orb déclenché extraire chaque engagement dans Tâches.',
			},
		],
		darkHeading: ['Vos enregistrements bruts restent', 'sur votre ordinateur.'],
		darkBody:
			'Transcription traite l’audio localement et écrit du Markdown ordinaire dans votre dossier sans téléverser d’enregistrements vers des robots tiers ou archives en ligne.',
		darkFacts: [
			'Convient aux appels vidéo, cours en salle et entrevues enregistrées.',
			'Aucun robot ne se joint à vos appels clients ou d’équipe.',
			'Se combine à votre fournisseur IA ou Ollama hors ligne pour les résumés d’Orb.',
		],
		faqs: [
			{
				question: 'Un robot rejoint-il mes appels vidéo\u00a0?',
				answer:
					'Non. Noura capte votre microphone et l’audio système localement sur votre ordinateur.',
			},
			{
				question: 'La transcription fonctionne-t-elle hors ligne\u00a0?',
				answer:
					'Oui. Une fois un modèle vocal local téléchargé, la transcription tourne sur votre poste sans Internet.',
			},
			{
				question: 'Un Orb peut-il créer des tâches automatiquement après un appel\u00a0?',
				answer:
					'Oui. Configurez un Orb déclenché à la fin d’une transcription pour résumer les décisions et ouvrir les tâches de suivi dans votre espace.',
			},
		],
		related: ['orbs', 'dictation', 'tasks'],
	},
	plugins: {
		slug: 'plugins',
		name: 'Extensions',
		shortSummary:
			'Huit extensions isolées intégrées, plus celles créées hors ligne par le Chat, TypeScript ou Rust.',
		title: 'Extensions modulaires isolées et création par Chat · Noura',
		description:
			'Tout ce qui va au-delà des fichiers et de l’éditeur Markdown est une extension isolée. Partez des huit extensions intégrées, demandez au Chat d’en compiler hors ligne en quelques secondes ou écrivez en Rust ou TypeScript.',
		category: 'Plateforme',
		heading: ['Tout est une extension.', 'Huit au départ, bâtissez tout le reste.'],
		intro:
			'Votre dossier ouvert et l’éditeur Markdown forment un noyau compact. Tout le reste fonctionne comme une extension isolée optionnelle enregistrant du Markdown ordinaire dans le même dossier. Tâches, Projets, Calendrier, Graphe, Dictée, Transcription, Chat et Orbs sont livrés aujourd’hui, et le Chat peut écrire, compiler hors ligne et installer une nouvelle extension en quelques secondes sans outil de développement.',
		visual: { kind: 'part', name: 'plugins' },
		pillars: [
			{
				title: 'Huit extensions intégrées au départ',
				body: 'Tâches, Projets, Calendrier, Graphe, Dictée, Transcription, Chat et Orbs s’activent indépendamment par dossier. Désactiver une extension masque sa vue et laisse tous ses fichiers Markdown intacts.',
			},
			{
				title: 'Demandez au Chat de créer une extension en secondes',
				body: 'Décrivez un suivi personnalisé, un minuteur ou un outil d’équipe dans le Chat. Noura écrit, compile hors ligne sans environnement de développement et installe une extension isolée, prête à l’emploi.',
			},
			{
				title: 'Vues natives pour l’équipe, outils pour les agents',
				body: 'Activer une extension ajoute à la fois des vues natives dans votre barre latérale et des outils vérifiés pour le Chat et les Orbs, le tout stocké en Markdown dans votre dossier.',
			},
		],
		howHeading: ['Une seule frontière ouverte', 'qui grandit avec votre équipe.'],
		howIntro:
			'Extensions intégrées, outils créés par le Chat, modules de la communauté et futures extensions de communication d’équipe partagent exactement la même frontière isolée et le même dossier Markdown.',
		steps: [
			{
				title: 'Activer les modules intégrés par dossier',
				body: 'Allumez Tâches, Projets, Calendrier, Graphe, Dictée, Transcription, Chat et Orbs dans un espace d’équipe et gardez un carnet personnel épuré.',
			},
			{
				title: 'Générer une extension dans le Chat',
				body: 'Décrivez ce dont votre équipe a besoin en langage courant. Le Chat écrit, compile hors ligne et installe une extension isolée, prête à l’emploi.',
			},
			{
				title: 'Coder en Rust ou TypeScript, ou installer depuis GitHub',
				body: 'Les développeurs peuvent bâtir des extensions isolées en Rust ou TypeScript avec le SDK libre, ou installer des modules communautaires depuis un dossier ou GitHub après examen de chaque permission.',
			},
		],
		codeTitle: 'Créer une extension en TypeScript',
		code: `npx @noura/create-plugin mon-extension
cd mon-extension
npm run build`,
		darkHeading: ['Chaque extension enregistre', 'en fichiers Markdown.'],
		darkBody:
			'Les extensions n’ont aucune table privée et ne voient jamais les clés API de votre trousseau système. Sur cette même frontière, Noura est conçu pour accueillir à terme de futures extensions de communication d’équipe, comme le clavardage et les appels, afin que discussions et travail vivent dans le même dossier ouvert.',
		darkFacts: [
			'Les clés API restent dans le trousseau système et n’entrent jamais dans un bac à sable d’extension.',
			'Chaque chemin traversant la frontière d’extension est validé à l’intérieur de votre dossier.',
			'Les extensions de communication d’équipe comme le clavardage et les appels font partie de la feuille de route extensible et ne sont pas encore livrées.',
		],
		faqs: [
			{
				question: 'Quelles extensions sont livrées d’emblée dans Noura aujourd’hui\u00a0?',
				answer:
					'Huit extensions intégrées sont livrées aujourd’hui\u00a0: Tâches, Projets, Calendrier, Graphe, Dictée, Transcription de réunions, Chat et Orbs. Chacune peut être activée ou remplacée par dossier.',
			},
			{
				question: 'Une personne non développeuse peut-elle créer une extension\u00a0?',
				answer:
					'Oui. Décrivez l’outil ou l’application que vous voulez dans le Chat. Noura écrit, compile hors ligne en quelques secondes sans configuration développeur et installe l’extension isolée, prête à l’emploi.',
			},
			{
				question: 'Le clavardage d’équipe et les appels sont-ils déjà livrés\u00a0?',
				answer:
					'Non. Les extensions natives de communication d’équipe comme le clavardage et les appels font partie de la feuille de route extensible sur cette même frontière d’extensions, aux côtés des modules communautaires et internes.',
			},
			{
				question: 'Avec quels langages les développeurs peuvent-ils créer des extensions\u00a0?',
				answer:
					'Les développeurs peuvent écrire des extensions isolées en Rust ou en TypeScript à l’aide du SDK d’extensions sous licence MIT.',
			},
		],
		related: ['ai', 'orbs', 'mcp'],
	},
	mcp: {
		slug: 'mcp',
		name: 'MCP et outils externes',
		shortSummary:
			'Client sortant MCP en mode code pour Chat et Orbs, plus serveur MCP intégré pour vos agents externes.',
		title: 'MCP bidirectionnel : client en mode code et serveur intégré · Noura',
		description:
			'Reliez le Chat et les Orbs à vos outils de travail à la demande via MCP en mode code sans saturer le contexte, et ouvrez votre dossier Markdown aux agents de code externes grâce au serveur MCP intégré.',
		category: 'IA et agents',
		heading: ['MCP dans les deux sens', 'pour tous vos outils.'],
		intro:
			'Noura se connecte par Model Context Protocol dans les deux directions. Côté sortant, le client MCP en mode code laisse le Chat et les Orbs chercher et appeler vos outils externes à la demande avec des clés rangées au trousseau; côté entrant, le serveur MCP intégré permet aux agents de code externes de lire et mettre à jour votre dossier Markdown en local.',
		visual: { kind: 'part', name: 'mcp' },
		pillars: [
			{
				title: 'Client sortant MCP en mode code',
				body: 'Le Chat et les Orbs découvrent et exécutent des outils externes uniquement quand la tâche le demande. Vous évitez les schémas géants qui saturent la fenêtre de contexte et gaspillent des jetons.',
			},
			{
				title: 'Serveur MCP intégré',
				body: 'Copiez une configuration locale depuis Paramètres pour que Claude Desktop, Cursor ou vos agents de code lisent vos notes et mettent à jour vos tâches via les services partagés de Noura.',
			},
			{
				title: 'Clés au trousseau et frontières nettes',
				body: 'Les identifiants sortants restent dans le trousseau système et passent par les approbations de Noura. Les clients MCP entrants agissent sans confirmation par appel, donc connectez seulement des outils de confiance.',
			},
		],
		howHeading: ['Branchez vos outils vers l’extérieur.', 'Ouvrez le dossier aux agents externes.'],
		howIntro:
			'Placez votre dossier Markdown ouvert au centre de vos Orbs autonomes comme de vos outils de développement externes.',
		steps: [
			{
				title: 'Connecter des serveurs MCP sortants pour le Chat et les Orbs',
				body: 'Ajoutez vos serveurs MCP externes dans Noura et rangez leurs clés dans le trousseau système. Le mode code cherche et lance uniquement les outils utiles à la tâche.',
			},
			{
				title: 'Copier la configuration du serveur MCP intégré',
				body: 'Ouvrez les réglages MCP dans Noura et collez la commande locale dans Claude Desktop, Cursor ou tout autre agent compatible MCP.',
			},
			{
				title: 'Travailler en direct sur les mêmes fichiers Markdown',
				body: 'Qu’une modification vienne de votre clavier, d’un Orb ou d’un agent externe, les services partagés valident chaque chemin et rafraîchissent l’interface en direct.',
			},
		],
		codeTitle: 'Configuration MCP entrante copiée depuis Paramètres',
		code: `{
  "mcpServers": {
    "noura": {
      "command": "/chemin/vers/noura-mcp",
      "args": ["--workspace", "/chemin/vers/votre-dossier"]
    }
  }
}`,
		darkHeading: ['Un seul noyau valide', 'chaque chemin et écriture.'],
		darkBody:
			'Vos agents de code externes se branchent directement sur votre dossier local sans faire transiter vos documents d’entreprise par une API infonuagique. Chaque écriture passe par la validation partagée et atteint le disque.',
		darkFacts: [
			'MCP en mode code évite d’injecter des centaines de schémas d’outils inutilisés dans le contexte.',
			'Les clés sortantes demeurent dans le trousseau système, jamais dans vos fichiers.',
			'Le serveur MCP intégré tourne en local avec rechargement en direct et ne demande aucun compte synchronisé.',
		],
		faqs: [
			{
				question: 'Qu’est-ce que le client sortant MCP en mode code\u00a0?',
				answer:
					'Le mode code permet au Chat et aux Orbs de chercher le bon outil externe à la demande et de l’exécuter proprement au lieu d’empiler toutes les définitions d’outils dans chaque invite. Le contexte reste léger et la consommation de jetons baisse.',
			},
			{
				question: 'Noura demande-t-il une approbation sur les appels MCP entrants\u00a0?',
				answer:
					'Non. Les assistants externes reliés au serveur MCP intégré agissent sans confirmation par appel, donc branchez uniquement des outils de confiance. Les appels sortants du Chat et des Orbs suivent les approbations de Noura.',
			},
			{
				question: 'MCP exige-t-il la synchronisation hébergée ou un compte infonuagique\u00a0?',
				answer:
					'Non. Les appels MCP sortants comme le serveur MCP intégré fonctionnent directement sur votre dossier local.',
			},
		],
		related: ['orbs', 'ai', 'plugins'],
	},
	sync: {
		slug: 'sync',
		name: 'Synchro chiffrée',
		shortSummary:
			'Synchro chiffrée à connaissance nulle jusqu’à 20 membres sous un seul forfait, ou auto-hébergement MIT gratuit.',
		title: 'Synchronisation chiffrée d’équipe et auto-hébergement MIT · Noura',
		description:
			'Synchronisez le cerveau Markdown de votre équipe sur macOS, Windows et Linux en chiffrement de bout en bout jusqu’à 20 membres sous un seul forfait propriétaire, ou auto-hébergez gratuitement le serveur MIT.',
		category: 'Plateforme',
		heading: ['Chiffrée de bout en bout.', 'Hébergée ou chez vous.'],
		intro:
			'Les espaces locaux fonctionnent sans compte. Quand vous voulez synchroniser votre dossier Markdown sur tous vos appareils ou le partager jusqu’à 20 collègues, activez la synchronisation chiffrée à connaissance nulle sous un seul forfait ou auto-hébergez le serveur MIT.',
		visual: {
			kind: 'screen',
			file: 'files',
			alt: 'Espace de travail Noura synchronisé entre appareils avec chiffrement de bout en bout',
		},
		pillars: [
			{
				title: 'Chiffrement à connaissance nulle',
				body: 'Vos appareils chiffrent chaque fichier avant l’envoi. Les clés restent sur les appareils des membres et nos serveurs ne voient que des données chiffrées.',
			},
			{
				title: 'Un seul forfait, sans tarification par siège',
				body: 'Démarrez gratuitement avec 1 espace, 100\u00a0Mo, appareils illimités et 4 membres. Standard (4\u00a0$ US/mois annuel) couvre 1\u00a0Go et 20 membres; Plus (8\u00a0$ US/mois annuel) couvre 10 espaces et 10\u00a0Go.',
			},
			{
				title: 'Auto-hébergement MIT gratuit',
				body: 'Déployez le serveur de synchronisation libre sur votre propre machine ou infrastructure d’entreprise sous licence MIT sans frais d’abonnement.',
			},
		],
		howHeading: ['Partagez un dossier', 'sur chaque appareil et avec toute l’équipe.'],
		howIntro:
			'Le travail local ne dépend jamais de nos serveurs. Ajoutez la synchronisation hébergée ou votre propre serveur seulement quand vous voulez partager.',
		steps: [
			{
				title: 'Démarrer hors ligne avec un dossier local',
				body: 'Utilisez notes, tâches, projets, calendrier, voix, Chat et Orbs en local sur votre disque sans créer de compte.',
			},
			{
				title: 'Activer la synchro chiffrée pour un dossier',
				body: 'Connectez-vous par clé d’accès ou courriel pour synchroniser 1 espace gratuitement (100\u00a0Mo, 4 membres, fichiers jusqu’à 5\u00a0Mo), ou passez jusqu’à 100\u00a0Go et 20 membres.',
			},
			{
				title: 'Ou héberger le serveur MIT chez vous',
				body: 'Clonez le dépôt et faites tourner le serveur de synchronisation sur votre propre matériel sans limite de forfait.',
			},
		],
		codeTitle: 'Auto-héberger le serveur MIT',
		code: `git clone https://github.com/lobbystack/noura.git
cd noura
cargo run -p sync-server -- --help`,
		darkHeading: ['Le texte clair ne quitte jamais', 'les appareils de votre équipe.'],
		darkBody:
			'Le serveur de synchronisation stocke uniquement des blocs chiffrés et les métadonnées minimales nécessaires au routage, comme la taille des fichiers et la liste des membres. Les changements de vos collègues et de vos Orbs restent alignés sans exposer le contenu.',
		darkFacts: [
			'Gratuit\u00a0: 0\u00a0$, 1 espace, 100\u00a0Mo, fichiers jusqu’à 5\u00a0Mo, 4 membres, appareils illimités.',
			'Standard\u00a0: 4\u00a0$ US/mois annuel (5\u00a0$ mensuel), 1 espace, 1\u00a0Go, fichiers jusqu’à 5\u00a0Mo, 20 membres.',
			'Plus\u00a0: 8\u00a0$ US/mois annuel (10\u00a0$ mensuel), 10 espaces, 10\u00a0Go (ou 100\u00a0Go à 16\u00a0$ US/mois annuel), fichiers jusqu’à 200\u00a0Mo, 20 membres.',
		],
		faqs: [
			{
				question: 'Votre équipe peut-elle lire notre espace d’entreprise synchronisé\u00a0?',
				answer:
					'Non. Chaque fichier est chiffré sur vos appareils avant l’envoi et les clés de déchiffrement ne quittent jamais les appareils des membres.',
			},
			{
				question: 'Les caches de recherche locaux sont-ils synchronisés\u00a0?',
				answer:
					'Non. Chaque ordinateur bâtit son propre cache de recherche local directement depuis les fichiers Markdown synchronisés sur le disque.',
			},
			{
				question: 'Puis-je passer de la synchro hébergée à l’auto-hébergement plus tard\u00a0?',
				answer:
					'Oui. Votre espace reste toujours un simple dossier de fichiers Markdown sur vos appareils, donc la transition ne demande aucune exportation.',
			},
		],
		related: ['files', 'projects', 'orbs'],
	},
};

const es: Record<ProductSlug, ProductDetailData> = {
	notes: {
		slug: 'notes',
		name: 'Notas y docs',
		shortSummary:
			'Archivos Markdown planos que tu equipo y tus agentes de IA editan directamente.',
		title: 'Notas y documentos Markdown compartidos en local · Noura',
		description:
			'Escribe manuales de equipo, especificaciones y minutas como archivos Markdown planos en una carpeta tuya. Tanto tu equipo como tus agentes de IA los leen y actualizan sin ataduras.',
		category: 'Espacio de trabajo',
		heading: ['Notas y docs en Markdown', 'para tu equipo y tus agentes.'],
		intro:
			'Escribe manuales internos, especificaciones y minutas en un editor de escritorio rápido. Cada nota se guarda como un archivo Markdown normal en disco para que colegas, herramientas externas y Orbs trabajen sobre la misma fuente.',
		visual: {
			kind: 'screen',
			file: 'files',
			alt: 'Noura mostrando una nota Markdown abierta junto al árbol de carpetas del espacio',
		},
		pillars: [
			{
				title: 'Markdown plano tuyo para siempre',
				body: 'Cada nota se guarda como un archivo .md legible dentro de la carpeta que elegiste. Abre, busca o respalda tus documentos con cualquier editor de texto, Git o Time Machine.',
			},
			{
				title: 'Legible por tu equipo y tus agentes',
				body: 'Como toda tu documentación vive en Markdown dentro de una carpeta compartida, el Chat y tus Orbs leen tu contexto real directamente y mantienen las notas al día.',
			},
			{
				title: 'Enlaces estables y escrituras seguras',
				body: 'Mueve o renombra una nota en Noura o en Finder sin romper enlaces desde tareas y proyectos. Cada guardado se escribe primero en disco antes de confirmarse.',
			},
		],
		howHeading: ['Hecho para equipos,', 'agentes y largo plazo.'],
		howIntro:
			'El formato se aparta mientras escribes y puedes revisar el archivo exacto en tu disco cuando quieras.',
		steps: [
			{
				title: 'Abre cualquier carpeta en tu disco',
				body: 'Crea un espacio de equipo o abre una carpeta Markdown existente. Cada nota se abre en su pestaña junto a tus PDF de referencia.',
			},
			{
				title: 'Conecta documentos con trabajo activo',
				body: 'Convierte preguntas abiertas de una reunión en tareas asignadas, vincula notas a tableros de proyecto o pide al Chat actualizar una especificación.',
			},
			{
				title: 'Edita fuera de Noura con seguridad',
				body: 'Modifica archivos con Git, scripts u otro editor. Noura recarga los cambios del disco y te pide revisar ediciones que coincidan.',
			},
		],
		darkHeading: ['Tu cerebro compartido sigue legible', 'sin Noura.'],
		darkBody:
			'Tu espacio es una carpeta normal de archivos Markdown. Respáldala con Git, rsync o Time Machine y abre cualquier nota dentro de diez años.',
		darkFacts: [
			'Funciona sin conexión en macOS, Windows y Linux sin crear cuenta.',
			'Una nota sin cambios queda idéntica byte a byte al abrirla y cerrarla.',
			'Se sincroniza con hasta 20 personas mediante cifrado de extremo a extremo o se queda solo en local.',
		],
		darkPart: 'file-tree',
		faqs: [
			{
				question: '¿Noura guarda mis notas en una base de datos propietaria?',
				answer:
					'No. Cada nota vive como un archivo Markdown estándar dentro de la carpeta que elijas en tu disco.',
			},
			{
				question: '¿El Chat y los Orbs pueden leer y actualizar mis notas?',
				answer:
					'Sí. Como las notas son archivos Markdown planos en tu carpeta, el Chat y los Orbs pueden resumir reuniones, redactar manuales y vincular tareas respetando tus reglas de aprobación.',
			},
			{
				question: '¿Qué pasa si alguien renombra una nota fuera de Noura?',
				answer:
					'Noura detecta el cambio de nombre en disco y mantiene intactos los enlaces en tus tareas y tableros de proyecto.',
			},
		],
		related: ['files', 'tasks', 'orbs'],
	},
	files: {
		slug: 'files',
		name: 'Archivos y PDF',
		shortSummary:
			'Una carpeta normal con notas Markdown, PDF e imágenes lado a lado.',
		title: 'Carpeta local abierta, PDF y archivos de referencia · Noura',
		description:
			'Guarda documentos de empresa, PDF, facturas e imágenes juntos en una carpeta normal en tu disco con lectura por pestañas, edición externa segura y acceso directo para tus agentes.',
		category: 'Espacio de trabajo',
		heading: ['Una carpeta en tu disco.', 'Notas, PDF e imágenes juntos.'],
		intro:
			'Un espacio de Noura es una carpeta normal en tu equipo. Lee contratos, artículos, facturas y capturas en pestañas junto a tus notas Markdown mientras Git, Finder y tus Orbs trabajan en el mismo directorio.',
		visual: { kind: 'part', name: 'file-tree' },
		pillars: [
			{
				title: 'PDF e imágenes en pestañas cercanas',
				body: 'Abre documentos, programas de curso, recibos y capturas en la misma ventana que tus archivos Markdown en lugar de buscar entre descargas dispersas.',
			},
			{
				title: 'Compatible con Git y apps externas',
				body: 'Añade, mueve o edita archivos desde Finder, el Explorador o Git. Noura vigila la carpeta, recarga pestañas intactas y señala ediciones simultáneas.',
			},
			{
				title: 'Acotado a tu carpeta elegida',
				body: 'Cada herramienta, plugin y agente del espacio permanece contenido de forma segura dentro de la carpeta que elegiste.',
			},
		],
		howHeading: ['Carpetas transparentes', 'desde el primer día.'],
		howIntro:
			'Explora tu espacio en cualquier gestor de archivos. Todo vive en subcarpetas normales sin contenedores ocultos.',
		steps: [
			{
				title: 'Elige cualquier carpeta en tu equipo',
				body: 'Apunta Noura a una carpeta nueva o existente en tu disco y organiza notas, documentos y tareas de inmediato.',
			},
			{
				title: 'Lee referencias junto a tus borradores',
				body: 'Mantén un PDF de cliente abierto en una pestaña mientras escribes notas o asignas tareas en la siguiente.',
			},
			{
				title: 'Mantén seguras las ediciones externas',
				body: 'Cuando otro programa o un colega actualiza un archivo abierto en disco, Noura compara revisiones para evitar sobrescrituras silenciosas.',
			},
		],
		codeTitle: 'Ejemplo de carpeta en disco',
		code: `espacio-equipo/
├── notas/
│   └── relanzamiento-web.md
├── docs/
│   └── contrato-proveedor.pdf
├── tareas/
└── orbs/`,
		darkHeading: ['Archivos normales.', 'Propiedad permanente.'],
		darkBody:
			'Tu carpeta guarda la fuente real de tus datos: notas Markdown planas junto a archivos PDF e imágenes estándar sobre los que tanto tu equipo como tus agentes actúan directamente.',
		darkFacts: [
			'Legibles en cualquier editor o gestor de archivos en macOS, Windows y Linux.',
			'Mover o renombrar archivos conserva los enlaces entre notas, tareas y proyectos.',
			'Fácil de respaldar con Time Machine, rsync o repositorios Git.',
		],
		faqs: [
			{
				question: '¿Noura convierte mis PDF o saca archivos de mi carpeta?',
				answer:
					'No. Tus PDF, imágenes y notas Markdown permanecen exactamente donde los pusiste dentro de tu carpeta.',
			},
			{
				question: '¿Qué tamaño máximo de archivo admite la sincronización alojada?',
				answer:
					'Los planes Gratis y Estándar admiten archivos de hasta 5 MB, y Plus admite archivos individuales de hasta 200 MB.',
			},
			{
				question: '¿Qué pasa si otra app cambia un archivo mientras Noura está abierto?',
				answer:
					'Noura vigila los cambios en disco y recarga al instante las pestañas sin cambios locales, o te pide revisar cuando ambos editores cambiaron el archivo.',
			},
		],
		related: ['notes', 'sync', 'orbs'],
	},
	search: {
		slug: 'search',
		name: 'Búsqueda de texto completo',
		shortSummary:
			'Consulta local instantánea en nombres de archivo, notas, tareas y transcripciones.',
		title: 'Búsqueda local de texto completo · Noura',
		description:
			'Encuentra cualquier nombre de archivo, nota Markdown, tarea, resumen de proyecto, transcripción o registro de Orb en milisegundos sin conexión desde el teclado.',
		category: 'Espacio de trabajo',
		heading: ['Encuentra cualquier archivo o línea', 'en milisegundos.'],
		intro:
			'Escribe una palabra en la paleta de comandos para ver los archivos coincidentes junto a cada nota, tarea, transcripción y proyecto donde aparece, sin conexión y directo en tu equipo.',
		visual: { kind: 'part', name: 'palette' },
		pillars: [
			{
				title: 'Nombres y contenido completo',
				body: 'Busca títulos de archivo, rutas, párrafos de notas, descripciones de tareas, transcripciones y documentos de proyecto desde una sola caja.',
			},
			{
				title: 'Corre en local sobre tu dispositivo',
				body: 'Las búsquedas se ejecutan en tu propio hardware sin peticiones de red ni indexación remota en la nube.',
			},
			{
				title: 'Sigue las ediciones externas en disco',
				body: 'Añade o edita archivos fuera de Noura y tu caché local de búsqueda se actualiza sola desde el disco.',
			},
		],
		howHeading: ['Consulta local inmediata,', 'cero base de datos en la nube.'],
		howIntro:
			'Tu equipo construye una caché de búsqueda desechable desde tu carpeta Markdown abierta para que buscar sea rápido y privado.',
		steps: [
			{
				title: 'Abre la paleta de comandos',
				body: 'Lanza la búsqueda desde cualquier vista de la app para saltar entre notas, tareas y proyectos.',
			},
			{
				title: 'Filtra por nombre o por texto',
				body: 'Los archivos coincidentes aparecen arriba, seguidos de las notas, tareas y transcripciones que contienen tus términos.',
			},
			{
				title: 'Mantente al día tras cambios externos',
				body: 'Los archivos añadidos por colegas, cambios de rama en Git u Orbs aparecen en la búsqueda enseguida.',
			},
		],
		darkHeading: ['La búsqueda sigue privada', 'en tu hardware.'],
		darkBody:
			'La sincronización alojada nunca indexa tus archivos en claro en nuestros servidores. Cada dispositivo mantiene su propia caché local directa desde tu carpeta Markdown.',
		darkFacts: [
			'Cero llamadas a servidores para buscar texto completo.',
			'Maneja signos de puntuación y palabras parciales con precisión.',
			'Se reconstruye sola desde tus archivos cuando hace falta.',
		],
		faqs: [
			{
				question: '¿Noura envía mis archivos a un servidor de búsqueda?',
				answer:
					'No. Toda la indexación y las consultas ocurren en local dentro de tu propio equipo.',
			},
			{
				question: '¿La búsqueda funciona sin conexión?',
				answer:
					'Sí. La búsqueda de texto completo funciona por completo sin internet en macOS, Windows y Linux.',
			},
			{
				question: '¿Puedo buscar también dentro de tareas, transcripciones y proyectos?',
				answer:
					'Sí. Una sola búsqueda recorre notas, nombres de archivo, tareas, transcripciones y proyectos en todo el espacio.',
			},
		],
		related: ['notes', 'files', 'tasks'],
	},
	tasks: {
		slug: 'tasks',
		name: 'Tareas',
		shortSummary:
			'Tareas en Markdown con responsables, vencimientos y enlaces de origen para tu equipo y tus Orbs.',
		title: 'Plugin de tareas compartidas en Markdown · Noura',
		description:
			'Captura tareas en una bandeja, asigna responsables, prioridades y fechas límite, y vincula pendientes a tus notas. Cada tarea es un archivo Markdown que tu equipo y tus Orbs actualizan.',
		category: 'Planificación',
		heading: ['Tareas ligadas al contexto.', 'Compartidas con tus Orbs.'],
		intro:
			'Captura pendientes en una bandeja de entrada, asigna responsables, prioridades y fechas límite, y enlaza cada tarea con la minuta o documento donde nació. Cada tarea vive en su propio archivo Markdown plano en tu disco.',
		visual: {
			kind: 'screen',
			file: 'tasks',
			alt: 'Vista de Tareas en Noura agrupando tareas por fecha límite junto al panel de detalles',
		},
		pillars: [
			{
				title: 'De la bandeja al trabajo asignado',
				body: 'Anota pendientes rápidos en la bandeja y define responsables, prioridades, fechas límite y enlaces de proyecto al organizar tu semana.',
			},
			{
				title: 'Enlaces directos a la nota de origen',
				body: 'Salta desde cualquier tarea hasta la transcripción, especificación o nota donde se tomó la decisión.',
			},
			{
				title: 'Abiertas al Chat y a los Orbs',
				body: 'Pide al Chat extraer pendientes de una nota o deja que un Orb programado cree tareas cuando registros o llamadas requieran seguimiento.',
			},
		],
		howHeading: ['Convierte notas y llamadas', 'en pasos concretos.'],
		howIntro:
			'Tareas viene como plugin integrado que activas por carpeta. Mantenlo encendido en espacios de equipo y apagado en archivos de lectura.',
		steps: [
			{
				title: 'Activa Tareas en Settings > Plugins',
				body: 'Enciende Tareas en cualquier espacio. Apagarlo después oculta la vista y deja intactos todos los archivos Markdown de tareas.',
			},
			{
				title: 'Crea a mano, desde el Chat o con Orbs',
				body: 'Añade tareas tú mismo, pide al Chat sacar acuerdos de una reunión o dispara un Orb al terminar una transcripción.',
			},
			{
				title: 'Sigue el avance por fecha o etapa',
				body: 'Agrupa tareas por vencimiento en Tareas, muévelas en tableros de proyecto o revísalas junto a reuniones en Calendario.',
			},
		],
		darkHeading: ['Cada tarea es un archivo', 'tuyo para siempre.'],
		darkBody:
			'Cada tarea guarda estado, responsable, prioridad y fecha límite dentro de un archivo Markdown legible en tu carpeta, sin tablas privadas.',
		darkFacts: [
			'Activa o desactiva Tareas por carpeta sin perder un solo archivo.',
			'Las tareas con fecha aparecen automáticamente en el plugin Calendario.',
			'Accesibles para tu equipo mediante sincronización cifrada y para Chat, Orbs o clientes MCP de confianza.',
		],
		darkPart: 'task-rows',
		faqs: [
			{
				question: '¿Las tareas funcionan si desactivo el plugin Proyectos?',
				answer:
					'Sí. Tareas, Proyectos y Calendario son plugins independientes que se conectan solos cuando los activas juntos.',
			},
			{
				question: '¿Un Orb puede crear o actualizar tareas del equipo?',
				answer:
					'Sí. Concede permisos de tareas a un Orb en su archivo Markdown para que abra pendientes tras revisiones matutinas o transcripciones, respetando tu modo de aprobación.',
			},
			{
				question: '¿Dónde se guardan las tareas en el disco?',
				answer:
					'Cada tarea vive como su propio archivo Markdown legible dentro de la carpeta de tu espacio.',
			},
		],
		related: ['projects', 'calendar', 'orbs'],
	},
	projects: {
		slug: 'projects',
		name: 'Tableros de proyecto',
		shortSummary:
			'Sigue entregables y etapas directamente sobre tus archivos Markdown compartidos.',
		title: 'Plugin local de tableros de proyecto · Noura',
		description:
			'Organiza tareas, documentos e hitos en tableros de proyecto dentro de tu espacio Markdown abierto. Comparte con hasta 20 personas y deja que tus agentes mantengan el estado al día.',
		category: 'Planificación',
		heading: ['Tableros de proyecto', 'sobre archivos compartidos.'],
		intro:
			'Agrupa tareas relacionadas, sigue etapas desde el inicio hasta la entrega y mantén las especificaciones junto a los entregables. Activa el plugin Proyectos en carpetas de clientes, lanzamientos o trimestres.',
		visual: {
			kind: 'screen',
			file: 'tasks',
			alt: 'Tablero de proyecto y lista de tareas agrupadas en Noura',
		},
		pillars: [
			{
				title: 'Tableros sin duplicación',
				body: 'Proyectos organiza tus archivos Markdown de tareas existentes en lugar de copiar el trabajo a otra base de datos.',
			},
			{
				title: 'Documentos junto a los entregables',
				body: 'Mantén especificaciones, notas de clientes, transcripciones de llamadas y tareas activas dentro de una misma carpeta compartida.',
			},
			{
				title: 'Listos para tu equipo y tus Orbs',
				body: 'Comparte tableros en vivo con hasta 20 personas mediante sincronización cifrada, y deja que el Chat o los Orbs actualicen entregables en disco.',
			},
		],
		howHeading: ['Del documento inicial', 'al trabajo entregado.'],
		howIntro:
			'Proyectos une tu documentación Markdown y tus tareas individuales en una vista compartida que tu equipo y tus agentes leen juntos.',
		steps: [
			{
				title: 'Activa Proyectos por carpeta',
				body: 'Enciende Proyectos junto a Tareas en Settings > Plugins para espacios de equipo, clientes o estudios.',
			},
			{
				title: 'Define el alcance en un archivo de proyecto',
				body: 'Registra metas, fechas objetivo y estado actual dentro del archivo Markdown del proyecto.',
			},
			{
				title: 'Haz avanzar cada entregable',
				body: 'Mueve tareas entre etapas del tablero, edita detalles en el panel lateral o deja que un Orb diario avise sobre pendientes detenidos.',
			},
		],
		darkHeading: ['Avance compartido,', 'velocidad local.'],
		darkBody:
			'Cada cambio en un tablero se guarda primero en disco. Comparte un espacio con hasta 20 personas por sincronización cifrada o aloja el servidor MIT.',
		darkFacts: [
			'Estándar ($4 USD/mes anual) y Plus ($8 USD/mes anual) cubren hasta 20 miembros por espacio.',
			'La sincronización Gratis admite 1 espacio y hasta 4 miembros.',
			'Plus admite hasta 10 carpetas sincronizadas distintas para clientes o áreas.',
		],
		faqs: [
			{
				question: '¿Desactivar Proyectos borra mis tareas?',
				answer:
					'No. Ocultar el plugin Proyectos deja intactos todos los archivos Markdown de proyectos y tareas en tu disco.',
			},
			{
				question: '¿El Chat, los Orbs o herramientas MCP pueden actualizar un proyecto?',
				answer:
					'Sí. El Chat y los Orbs respetan tus controles de aprobación, y los clientes MCP externos de confianza pueden actualizar los mismos archivos de tareas.',
			},
			{
				question: '¿Una empresa pequeña puede separar clientes en espacios distintos?',
				answer:
					'Sí. Los espacios locales no tienen límite y la sincronización Plus incluye hasta 10 espacios cifrados.',
			},
		],
		related: ['tasks', 'calendar', 'sync'],
	},
	calendar: {
		slug: 'calendar',
		name: 'Calendario',
		shortSummary:
			'Vistas de mes, semana y día sin conexión que reúnen eventos, vencimientos y Orbs.',
		title: 'Plugin de calendario y fechas límite sin conexión · Noura',
		description:
			'Consulta reuniones programadas y fechas límite de tareas en vistas de mes, semana y día dentro de tu espacio Markdown compartido, sin conexión en escritorio.',
		category: 'Planificación',
		heading: ['Eventos y vencimientos', 'en un calendario abierto.'],
		intro:
			'Cambia entre vistas de mes, semana y día para organizar reuniones del equipo y entregas próximas. Todo se guarda en tu carpeta abierta y funciona sin conexión en macOS, Windows y Linux.',
		visual: {
			kind: 'screen',
			file: 'calendar',
			alt: 'Vista mensual del calendario de Noura mostrando eventos y tareas en su fecha límite',
		},
		pillars: [
			{
				title: 'Vistas de mes, semana y día',
				body: 'Aléjate para ver semanas de lanzamiento o exámenes en el mes, o enfócate en la agenda de hoy.',
			},
			{
				title: 'Vencimientos visibles al instante',
				body: 'Cuando Tareas y Calendario están activos, cada tarea con fecha aparece automáticamente el día que vence junto a tus reuniones.',
			},
			{
				title: 'Visible para tus agentes',
				body: 'Como tus eventos y fechas límite viven en tu carpeta Markdown, un Orb matutino puede prepararte el resumen del día de forma automática.',
			},
		],
		howHeading: ['Planifica tu semana', 'junto a tus archivos reales.'],
		howIntro:
			'Mantén fechas límite y reuniones al lado de los documentos y tareas a los que pertenecen.',
		steps: [
			{
				title: 'Activa Calendario por espacio',
				body: 'Enciende Calendario en Settings > Plugins para las carpetas donde organizas horarios.',
			},
			{
				title: 'Asigna fechas a mano o en el Chat',
				body: 'Pon vencimientos en Tareas, añade eventos en la cuadrícula o pide al Chat agendar seguimientos desde una nota.',
			},
			{
				title: 'Empieza cada mañana al día',
				body: 'Abre la vista de Día sin conexión cada mañana o deja que un Orb programado resuma tus próximas entregas.',
			},
		],
		darkHeading: ['Agenda sin conexión,', 'navegación inmediata.'],
		darkBody:
			'Calendario lee directo tus archivos locales para que cambiar de mes o consultar el día responda al instante sin internet.',
		darkFacts: [
			'Funciona sin conexión en portátiles, vuelos y aulas.',
			'Se sincroniza entre dispositivos y hasta 20 personas mediante sincronización cifrada.',
			'Corre como plugin aislado opcional que puedes activar por carpeta.',
		],
		darkPart: 'calendar-day',
		faqs: [
			{
				question: '¿Debo copiar las tareas a mano para verlas en el calendario?',
				answer:
					'No. Cualquier tarea con fecha límite en el espacio aparece sola el día correspondiente en Calendario.',
			},
			{
				question: '¿El calendario funciona sin conexión?',
				answer:
					'Sí. Todas las vistas leen y guardan datos directamente en los archivos locales de tu espacio.',
			},
			{
				question: '¿Puedo apagar Calendario en una carpeta y mantenerlo en otra?',
				answer:
					'Sí. La configuración de plugins se guarda de forma independiente para cada espacio.',
			},
		],
		related: ['tasks', 'projects', 'orbs'],
	},
	ai: {
		slug: 'ai',
		name: 'Chat de IA',
		shortSummary:
			'Chat interactivo sobre tu carpeta con comandos aislados, autodocumentación, creación de plugins y tus claves u Ollama.',
		title: 'Chat de IA interactivo local para tu espacio · Noura',
		description:
			'Trabaja directo en tu carpeta Markdown desde el Chat. Ejecuta comandos aislados, crea plugins sin conexión, conecta herramientas externas por MCP y usa más de 300 proveedores, ChatGPT u Ollama sin créditos de IA.',
		category: 'IA y agentes',
		heading: ['Chat interactivo hecho', 'para tu carpeta abierta.'],
		intro:
			'El Chat trabaja directamente sobre tu espacio Markdown. Lee y edita notas, asigna tareas, ejecuta comandos en un entorno aislado del sistema, consulta herramientas externas mediante MCP en modo código o pide al Chat que compile un nuevo plugin aislado sin conexión. Conecta tus propias claves API, ChatGPT Plus o Pro, u Ollama en local.',
		visual: {
			kind: 'screen',
			file: 'ai',
			alt: 'Chat de IA en Noura listando tareas pendientes y creando una tarea nueva desde notas',
		},
		pillars: [
			{
				title: 'Edición directa y comandos aislados',
				body: 'El Chat lee tus notas Markdown, tus tareas y la documentación integrada de Noura, actualiza archivos en su sitio y corre comandos dentro de un entorno aislado del sistema con aprobaciones revisables.',
			},
			{
				title: 'Pide el plugin que necesitas',
				body: '¿Necesitas un temporizador Pomodoro, un registro o una app propia para tu equipo? Descríbelo en el Chat. Noura escribe, compila sin conexión sin herramientas de desarrollo e instala un plugin aislado, listo para usar.',
			},
			{
				title: 'Tus modelos, cero recargo en créditos',
				body: 'Conecta claves de más de 300 proveedores (Anthropic, OpenAI, Google Gemini, DeepSeek, Groq, xAI, Mistral), inicia sesión con ChatGPT Plus o Pro, o usa Ollama sin conexión. Tus claves quedan en el llavero del sistema.',
			},
		],
		howHeading: ['Trabaja en vivo sobre tus archivos,', 'conserva el control total.'],
		howIntro:
			'Cada nota, tarea, proyecto y conversación queda como Markdown plano en tu carpeta para que revises cada cambio y conserves todo.',
		steps: [
			{
				title: 'Elige cualquier proveedor u Ollama',
				body: 'Abre Settings > Plugins > Chat, elige entre más de 300 proveedores, ChatGPT Plus o Pro u Ollama en local, y guarda tus claves API en el llavero del sistema.',
			},
			{
				title: 'Edita documentos, ejecuta comprobaciones o crea plugins',
				body: 'Pide al Chat sacar tareas de una reunión, revisar registros en el entorno aislado, conectar apps externas mediante MCP en modo código o crear e instalar un plugin nuevo.',
			},
			{
				title: 'Aprueba acciones sensibles a tu manera',
				body: 'Los chats nuevos inician en Auto: los cambios reversibles dentro del alcance corren y Noura pregunta antes de borrar archivos, ampliar el alcance o contactar un sitio nuevo. Cambia a Ask para confirmar todo.',
			},
		],
		darkHeading: ['Historial en Markdown plano.', 'Claves seguras en tu llavero.'],
		darkBody:
			'El historial del Chat se guarda en archivos Markdown legibles dentro de tu carpeta. Las claves API permanecen en el llavero de tu sistema operativo y nunca tocan archivos del espacio, cachés locales ni copias sincronizadas.',
		darkFacts: [
			'Cero margen de Noura sobre tokens con cualquier proveedor o modelo local.',
			'Los proveedores en la nube reciben solo lo que lee el Chat; Ollama mantiene todo sin conexión.',
			'La búsqueda web sin clave cita sus fuentes y puede apagarse por espacio.',
			'Puedes desactivar por completo el plugin Chat en cualquier carpeta.',
		],
		darkPart: 'ai-chat',
		faqs: [
			{
				question: '¿En qué se diferencia el Chat de los Orbs?',
				answer:
					'El Chat es para trabajar en vivo sobre tu carpeta, correr comandos y crear plugins a medida. Los Orbs son agentes autónomos definidos en Markdown que corren por horario, vigilan archivos, mantienen memoria persistente y esperan aprobaciones firmadas por tu dispositivo.',
			},
			{
				question: '¿Qué proveedores de IA y modelos locales funcionan en el Chat?',
				answer:
					'Usa claves API de más de 300 proveedores (incluidos Anthropic, OpenAI, Google Gemini, DeepSeek, Groq, xAI, Mistral, Cohere y OpenRouter), un servidor propio, ChatGPT Plus o Pro, o modelos locales sin conexión con Ollama.',
			},
			{
				question: '¿De verdad puede el Chat crear plugins sin herramientas de código?',
				answer:
					'Sí. Describe la herramienta o app que quieres en el Chat. Noura genera, compila sin conexión sin configuración de desarrollo e instala el plugin aislado, listo para usar. Después el chat dice qué puede hacer el plugin, como leer tus notas o conectarse a un sitio.',
			},
			{
				question: '¿Dónde se guardan mis claves API?',
				answer:
					'Dentro del llavero de tu sistema operativo. Noura nunca escribe claves en archivos Markdown, cachés locales ni copias de sincronización.',
			},
			{
				question: '¿El Chat puede borrar archivos o contactar sitios externos sin preguntar?',
				answer:
					'No. En modo Auto, Noura se detiene a pedir aprobación antes de borrar un archivo, salir del alcance o contactar un sitio nuevo. Activa el modo Ask en Settings > Plugins > Chat para confirmar cada cambio.',
			},
		],
		related: ['orbs', 'plugins', 'mcp'],
	},
	orbs: {
		slug: 'orbs',
		name: 'Orbs',
		shortSummary:
			'Agentes Markdown autónomos de larga duración con horarios, vigilancia de archivos, entorno aislado y aprobaciones firmadas.',
		title: 'Orbs: agentes autónomos de IA en Markdown · Noura',
		description:
			'Delega rutinas, resúmenes diarios, triaje al cambiar archivos y seguimientos de llamadas a Orbs en Markdown plano. Entorno aislado del sistema, aprobaciones firmadas, control móvil y cero créditos de IA.',
		category: 'IA y agentes',
		heading: ['Agentes autónomos de IA', 'dentro de tu carpeta Markdown.'],
		intro:
			'Un Orb es un agente proactivo de larga duración definido en un archivo Markdown plano de tu espacio. Ejecuta Orbs según horarios, reacciona a cambios de archivos o transcripciones terminadas, mantiene memoria persistente en Markdown, corre comandos en un entorno aislado del sistema y permite revisar aprobaciones firmadas desde escritorio o móvil sin recargo de créditos.',
		visual: { kind: 'part', name: 'ai-chat' },
		pillars: [
			{
				title: 'Horarios, vigilancia de archivos y eventos',
				body: 'Dispara un Orb cada mañana laboral a las 8:00 para tu resumen diario, vigila carpetas donde llegan registros o borradores, o ejecútalo en cuanto termina una transcripción.',
			},
			{
				title: 'Entorno aislado y aprobaciones firmadas',
				body: 'Los comandos corren dentro de un entorno aislado del sistema con rastreo de contenido externo no confiable. Los Orbs se detienen ante aprobaciones firmadas en tu dispositivo antes de borrar archivos, ampliar accesos o contactar sitios nuevos.',
			},
			{
				title: 'Memoria en Markdown y control móvil',
				body: 'Cada Orb guarda memoria persistente y registros en Markdown plano que puedes leer o versionar en Git. Revisa el estado y aprueba o pausa pasos pendientes desde tu teléfono.',
			},
		],
		howHeading: ['Trabajo autónomo', 'que puedes auditar y deshacer.'],
		howIntro:
			'En lugar de encerrar agentes en una máquina virtual en la nube con cuotas por crédito, Noura corre los Orbs en local sobre tu carpeta abierta y tus propios modelos.',
		steps: [
			{
				title: 'Define el Orb en Markdown plano',
				body: 'Indica su objetivo, las herramientas del espacio y MCP permitidas, el modo de aprobación y sus disparadores (horarios, archivos vigilados o eventos) dentro de un archivo Markdown.',
			},
			{
				title: 'Deja que el Orb trabaje en segundo plano',
				body: 'El Orb lee tus notas, tareas y calendario, corre comprobaciones en entorno aislado, llama herramientas externas por MCP en modo código y actualiza su memoria en Markdown.',
			},
			{
				title: 'Aprueba desde escritorio o móvil, o deshaz',
				body: 'Aprueba o detén cualquier paso pendiente con firma de tu dispositivo, revisa cada archivo modificado en tu carpeta y usa Deshacer ejecución para revertir cambios al instante.',
			},
		],
		codeTitle: 'Ejemplo de archivo Orb en Markdown',
		code: `---
id: orb_01jd8x3k9q2m7v4c6b1n0p5r8t
type: orb
tools:
- tasks__list
- tasks__create
approval: auto
triggers:
- schedule 0 8 * * 1-5
- event transcription.finished
---
Prepara el resumen diario con las tareas abiertas y los registros nocturnos.
Al terminar una transcripción, crea una tarea para cada compromiso.`,
		darkHeading: ['Tus modelos, tu carpeta,', 'cero recargo en créditos.'],
		darkBody:
			'Los Orbs usan tus propias claves API (más de 300 proveedores), ChatGPT Plus o Pro, u Ollama sin conexión, con cero margen por acción de Noura. Cada instrucción, memoria y resultado queda en Markdown sobre tu disco.',
		darkFacts: [
			'Corre en tu hardware dentro de un entorno aislado del sistema, no en la nube de terceros.',
			'Permisos firmados por tu dispositivo y rastreo de contenido no confiable contra acciones riesgosas.',
			'Aprueba, pausa o revisa ejecuciones activas desde el móvil cuando estás lejos del ordenador.',
			'Deshacer ejecución revierte en un clic los archivos modificados por un Orb.',
		],
		faqs: [
			{
				question: '¿Los Orbs cobran créditos de IA por cada ejecución?',
				answer:
					'No. Noura cobra cero créditos de IA. Los Orbs funcionan directamente con tus claves API, tu cuenta de ChatGPT Plus o Pro, o modelos locales gratuitos con Ollama.',
			},
			{
				question: '¿Cómo evita Noura que un Orb haga una acción destructiva?',
				answer:
					'Cada Orb declara su lista exacta de herramientas, corre comandos en un entorno aislado del sistema, rastrea entradas externas no confiables y se detiene a pedir aprobación firmada antes de borrar archivos, ampliar su alcance o contactar un sitio nuevo. También puedes activar el modo Ask para confirmar cada edición o usar Deshacer ejecución.',
			},
			{
				question: '¿Puedo revisar y aprobar un Orb cuando no estoy en mi ordenador?',
				answer:
					'Sí. Los Orbs admiten revisión y control remoto desde móvil para seguir avances y aprobar o pausar solicitudes desde tu teléfono.',
			},
			{
				question: '¿Dónde se guardan la definición y la memoria de un Orb?',
				answer:
					'Tanto la definición del Orb como su memoria persistente viven como archivos Markdown planos dentro de tu carpeta de trabajo, listos para leer, editar o versionar en Git.',
			},
		],
		related: ['ai', 'mcp', 'tasks'],
	},
	dictation: {
		slug: 'dictation',
		name: 'Dictado local',
		shortSummary:
			'Voz a texto en tu equipo directo hacia tu carpeta Markdown u otras aplicaciones.',
		title: 'Plugin de dictado por voz en tu equipo · Noura',
		description:
			'Dicta notas, tareas rápidas y mensajes en macOS, Windows y Linux con modelos de voz a texto que corren localmente en tu ordenador.',
		category: 'IA y voz',
		heading: ['Dicta rápido.', 'Mantén tu voz en tu equipo.'],
		intro:
			'Activa el plugin Dictado para descargar modelos locales de voz a texto en tu equipo. Captura ideas directo en tu espacio Markdown para tu equipo o tus Orbs, o pega el texto dictado en otras apps de escritorio.',
		visual: { kind: 'part', name: 'plugins' },
		pillars: [
			{
				title: 'Corre en local en tu dispositivo',
				body: 'El reconocimiento de voz se ejecuta en el motor nativo de Noura usando modelos descargados directamente en tu ordenador.',
			},
			{
				title: 'Dicta en Noura o en cualquier app',
				body: 'Habla directo en una nota o tarea de tu espacio compartido, o pega el texto reconocido en correo, mensajería y editores de código.',
			},
			{
				title: 'Listo para Chat y Orbs',
				body: 'Tus ideas dictadas llegan como Markdown plano en tu carpeta, listas para que el Chat las ordene o un Orb las convierta en tareas.',
			},
		],
		howHeading: ['Habla con naturalidad,', 'obtén Markdown limpio.'],
		howIntro:
			'La captura de audio corre de forma nativa en tu ordenador para responder rápido y mantenerse privada sin subir clips de voz.',
		steps: [
			{
				title: 'Activa Dictado en Settings > Plugins',
				body: 'Enciende Dictado en los espacios donde quieras capturar por voz.',
			},
			{
				title: 'Descarga un modelo local de voz',
				body: 'Elige un modelo acorde a tu hardware desde el catálogo integrado. Noura lo guarda en los datos del dispositivo fuera de tu carpeta sincronizada.',
			},
			{
				title: 'Dicta en cualquier parte de tu escritorio',
				body: 'Pulsa tu atajo, habla y ve aparecer texto limpio en tu nota Markdown o en la aplicación activa.',
			},
		],
		darkHeading: ['Tu audio nunca toca', 'servidores de Noura.'],
		darkBody:
			'El audio del micrófono permanece estrictamente en tu equipo. Dictado no sube grabaciones a ningún servicio en la nube y funciona por completo sin conexión tras descargar un modelo.',
		darkFacts: [
			'Funciona sin conexión en macOS, Windows y Linux después de bajar un modelo.',
			'Los ajustes de micrófono y modelos quedan por dispositivo fuera de carpetas sincronizadas.',
			'Corre como plugin aislado opcional servido por el motor nativo de voz.',
		],
		faqs: [
			{
				question: '¿Dictado necesita conexión a internet?',
				answer:
					'Solo para descargar el modelo la primera vez. Después funciona por completo sin conexión en tu equipo.',
			},
			{
				question: '¿Puedo pegar texto dictado en apps fuera de Noura?',
				answer:
					'Sí. Dictado permite pegar el texto reconocido directo en otras aplicaciones de escritorio.',
			},
			{
				question: '¿Los modelos de voz consumen espacio de sincronización?',
				answer:
					'No. Los modelos y preferencias de micrófono se guardan en los datos locales de tu dispositivo, aparte de las carpetas sincronizadas.',
			},
		],
		related: ['transcription', 'notes', 'ai'],
	},
	transcription: {
		slug: 'transcription',
		name: 'Transcripción de reuniones',
		shortSummary:
			'Transcripciones locales de micrófono y audio del sistema que disparan Orbs y tareas.',
		title: 'Plugin local de transcripción de reuniones · Noura',
		description:
			'Captura micrófono y audio del sistema en tu equipo, guarda transcripciones Markdown en tu carpeta compartida y dispara Orbs para registrar tareas de seguimiento.',
		category: 'IA y voz',
		heading: ['Transcribe cada llamada', 'en tu propio hardware.'],
		intro:
			'Activa Transcripción de reuniones para capturar tu micrófono y el audio del sistema en llamadas con clientes, reuniones diarias, entrevistas o clases. Los modelos locales escriben transcripciones Markdown directo en tu carpeta compartida sin bots externos.',
		visual: { kind: 'part', name: 'plugins' },
		pillars: [
			{
				title: 'Micrófono más audio del sistema',
				body: 'Captura ambos lados de una llamada o clase directo desde tu ordenador sin invitar ningún bot externo.',
			},
			{
				title: 'Transcripciones Markdown en tu dispositivo',
				body: 'El audio pasa por modelos locales en tu equipo y se guarda como Markdown legible dentro de tu carpeta.',
			},
			{
				title: 'Seguimientos automáticos con Orbs',
				body: 'Dispara un Orb al terminar la transcripción para resumir acuerdos, actualizar notas de proyecto y asignar tareas a tu equipo.',
			},
		],
		howHeading: ['Captura cada llamada', 'sin bots en la nube.'],
		howIntro:
			'Graba llamadas de equipo o clases en privado en tu máquina y convierte la conversación en memoria Markdown compartida.',
		steps: [
			{
				title: 'Activa Transcripción en Settings > Plugins',
				body: 'Enciende Transcripción en tu espacio y descarga un modelo de voz local.',
			},
			{
				title: 'Graba micrófono y audio del sistema',
				body: 'Inicia la captura desde el panel de Transcripción durante cualquier llamada, entrevista o clase.',
			},
			{
				title: 'Entrega la transcripción a un Orb',
				body: 'Lee el archivo Markdown, compártelo mediante sincronización cifrada o deja que un Orb disparado convierta cada acuerdo en tarea.',
			},
		],
		darkHeading: ['Las grabaciones originales se quedan', 'en tu equipo.'],
		darkBody:
			'Transcripción procesa el audio en local y escribe Markdown plano en tu carpeta sin subir grabaciones a bots de terceros ni archivos en la nube.',
		darkFacts: [
			'Sirve para videollamadas, clases presenciales y entrevistas grabadas.',
			'Cero bots se unen a tus videollamadas de equipo o con clientes.',
			'Se combina con tu proveedor de IA elegido u Ollama sin conexión para resúmenes con Orbs.',
		],
		faqs: [
			{
				question: '¿Se une algún bot a mis videollamadas?',
				answer:
					'No. Noura captura el micrófono y el audio del sistema localmente en tu ordenador.',
			},
			{
				question: '¿La transcripción de reuniones funciona sin conexión?',
				answer:
					'Sí. Una vez descargado un modelo local, la transcripción se ejecuta en tu equipo sin internet.',
			},
			{
				question: '¿Puede un Orb crear tareas automáticamente al terminar una llamada?',
				answer:
					'Sí. Configura un Orb para dispararse al terminar una transcripción y resumirá decisiones y abrirá tareas de seguimiento en tu espacio.',
			},
		],
		related: ['orbs', 'dictation', 'tasks'],
	},
	plugins: {
		slug: 'plugins',
		name: 'Plugins',
		shortSummary:
			'Ocho plugins aislados integrados, más nuevos creados sin conexión por el Chat, TypeScript o Rust.',
		title: 'Plugins modulares aislados y creador en el Chat · Noura',
		description:
			'Todo más allá de tus archivos y el editor Markdown es un plugin aislado. Empieza con ocho plugins integrados, pide al Chat compilar nuevos sin conexión en segundos o escribe plugins en Rust o TypeScript.',
		category: 'Plataforma',
		heading: ['Todo es un plugin.', 'Empieza con ocho, crea lo que quieras.'],
		intro:
			'Tu carpeta abierta y el editor Markdown forman un núcleo compacto. Todo lo demás corre como un plugin aislado opcional que guarda Markdown plano en la misma carpeta. Tareas, Proyectos, Calendario, Grafo, Dictado, Transcripción de reuniones, Chat y Orbs vienen integrados hoy, y el Chat puede escribir, compilar sin conexión e instalar un plugin funcional en segundos sin herramientas de desarrollo.',
		visual: { kind: 'part', name: 'plugins' },
		pillars: [
			{
				title: 'Ocho plugins integrados para empezar',
				body: 'Tareas, Proyectos, Calendario, Grafo, Dictado, Transcripción de reuniones, Chat y Orbs se activan de forma independiente por carpeta. Desactivar un plugin oculta su vista y deja intactos sus archivos Markdown.',
			},
			{
				title: 'Pide al Chat crear plugins en segundos',
				body: 'Describe cualquier cosa que quieras en el Chat, desde un temporizador Pomodoro o diario personal hasta un CRM interno. Noura escribe, compila sin conexión sin herramientas de desarrollo e instala un plugin aislado, listo para usar.',
			},
			{
				title: 'Vistas nativas para personas, herramientas para agentes',
				body: 'Activar un plugin equipa tanto tu barra lateral con vistas nativas como al Chat y los Orbs con herramientas verificadas, guardando siempre Markdown plano en tu carpeta.',
			},
		],
		howHeading: ['Un límite abierto', 'que crece con tu equipo.'],
		howIntro:
			'Los plugins integrados, los creados por el Chat, los de la comunidad y los futuros plugins de comunicación en equipo comparten exactamente el mismo límite aislado y la misma carpeta Markdown.',
		steps: [
			{
				title: 'Activa plugins integrados por carpeta',
				body: 'Enciende Tareas, Proyectos, Calendario, Grafo, Dictado, Transcripción, Chat y Orbs en un espacio de equipo y deja tu cuaderno personal ligero.',
			},
			{
				title: 'Genera plugins a medida en el Chat',
				body: 'Explica en lenguaje natural lo que necesita tu equipo. El Chat escribe, compila sin conexión e instala un plugin aislado, listo para usar.',
			},
			{
				title: 'Programa en Rust o TypeScript, o instala desde GitHub',
				body: 'Quienes desarrollan pueden crear plugins aislados en Rust o TypeScript con el SDK libre, o instalar plugins de la comunidad desde una carpeta o GitHub tras revisar cada permiso.',
			},
		],
		codeTitle: 'Crea un plugin en TypeScript',
		code: `npx @noura/create-plugin mi-plugin
cd mi-plugin
npm run build`,
		darkHeading: ['Cada plugin guarda', 'archivos Markdown planos.'],
		darkBody:
			'Los plugins no mantienen tablas privadas ni ven secretos del llavero del sistema. Sobre este mismo límite, Noura está pensado para crecer con el tiempo hacia futuros plugins nativos de comunicación en equipo, como chat y llamadas, de modo que conversaciones y trabajo convivan en la misma carpeta abierta.',
		darkFacts: [
			'Las claves API permanecen en el llavero del sistema y nunca cruzan hacia un plugin aislado.',
			'Cada ruta que cruza el límite del plugin se valida dentro de tu carpeta elegida.',
			'Los plugins de comunicación en equipo como chat y llamadas forman parte de la hoja de ruta extensible y todavía no están disponibles.',
		],
		faqs: [
			{
				question: '¿Qué plugins vienen integrados en Noura hoy?',
				answer:
					'Ocho plugins vienen integrados hoy: Tareas, Proyectos, Calendario, Grafo, Dictado, Transcripción de reuniones, Chat y Orbs. Todos se pueden activar o reemplazar por carpeta.',
			},
			{
				question: '¿Alguien que no programa puede crear plugins de Noura?',
				answer:
					'Sí. Describe la herramienta o app que quieres en el Chat. Noura escribe, compila sin conexión en segundos sin entorno de desarrollo e instala el plugin aislado, listo para usar.',
			},
			{
				question: '¿El chat de equipo y las llamadas ya están disponibles como plugins?',
				answer:
					'No. Los plugins nativos de comunicación en equipo, como chat y llamadas, forman parte de la hoja de ruta extensible sobre este mismo límite de plugins, junto a módulos comunitarios y propios.',
			},
			{
				question: '¿En qué lenguajes pueden escribir plugins los desarrolladores?',
				answer:
					'Quienes desarrollan pueden escribir plugins aislados en Rust o TypeScript con el SDK de plugins bajo licencia MIT.',
			},
		],
		related: ['ai', 'orbs', 'mcp'],
	},
	mcp: {
		slug: 'mcp',
		name: 'MCP y herramientas',
		shortSummary:
			'Cliente saliente MCP en modo código para Chat y Orbs, más servidor MCP integrado para agentes de código.',
		title: 'MCP bidireccional: cliente en modo código y servidor integrado · Noura',
		description:
			'Conecta el Chat y los Orbs a herramientas externas bajo demanda con MCP en modo código sin inflar el contexto, y expón tu carpeta Markdown local a agentes de programación mediante el servidor MCP integrado.',
		category: 'IA y agentes',
		heading: ['MCP en ambos sentidos', 'para todas tus herramientas.'],
		intro:
			'Noura se conecta por Model Context Protocol en las dos direcciones. El cliente saliente MCP en modo código deja que el Chat y los Orbs busquen y llamen herramientas externas bajo demanda con claves en el llavero del sistema; el servidor MCP integrado permite que agentes de código externos lean y actualicen tu espacio Markdown en local.',
		visual: { kind: 'part', name: 'mcp' },
		pillars: [
			{
				title: 'Cliente saliente MCP en modo código',
				body: 'El Chat y los Orbs descubren y ejecutan herramientas externas solo cuando la tarea las necesita. Evitas volcar esquemas gigantes que saturan la ventana de contexto y gastan tokens.',
			},
			{
				title: 'Servidor MCP integrado',
				body: 'Copia una configuración local desde Settings para que Claude Desktop, Cursor o agentes propios lean notas y actualicen tareas a través de los servicios compartidos de Noura.',
			},
			{
				title: 'Claves en el llavero y límites claros',
				body: 'Las credenciales salientes quedan en el llavero del sistema y respetan las aprobaciones de Noura. Los clientes MCP entrantes actúan sin confirmación por llamada, así que conecta solo herramientas de confianza.',
			},
		],
		howHeading: ['Conecta hacia fuera con tus apps.', 'Conecta hacia dentro tus agentes de código.'],
		howIntro:
			'Coloca tu carpeta Markdown abierta en el centro tanto de tus Orbs autónomos como de tus herramientas externas de programación.',
		steps: [
			{
				title: 'Conecta servidores MCP salientes para Chat y Orbs',
				body: 'Añade servidores MCP externos en Noura y guarda las credenciales en el llavero del sistema. El modo código busca y ejecuta únicamente las herramientas necesarias.',
			},
			{
				title: 'Copia la configuración del servidor MCP integrado',
				body: 'Abre los ajustes MCP en Noura y pega el comando local en Claude Desktop, Cursor u otro agente compatible con MCP.',
			},
			{
				title: 'Trabaja en vivo sobre los mismos archivos Markdown',
				body: 'Ya venga un cambio de tu teclado, un Orb o un agente externo, los servicios compartidos validan cada ruta y recargan la vista de escritorio al instante.',
			},
		],
		codeTitle: 'Configuración MCP entrante copiada desde Settings',
		code: `{
  "mcpServers": {
    "noura": {
      "command": "/ruta/a/noura-mcp",
      "args": ["--workspace", "/ruta/a/tu-carpeta"]
    }
  }
}`,
		darkHeading: ['Un solo núcleo valida', 'cada ruta y escritura local.'],
		darkBody:
			'Los agentes de código externos se conectan directo a tu carpeta local sin pasar tus documentos de empresa por una API en la nube. Cada escritura pasa por la validación compartida y se guarda en disco.',
		darkFacts: [
			'MCP en modo código evita meter cientos de definiciones sin usar en el contexto del modelo.',
			'Las credenciales salientes viven en el llavero del sistema, nunca en archivos del espacio.',
			'El servidor MCP integrado corre en local con recarga en vivo y no pide cuenta de sincronización.',
		],
		faqs: [
			{
				question: '¿Qué es el cliente saliente MCP en modo código?',
				answer:
					'El modo código permite que el Chat y los Orbs busquen la herramienta externa adecuada bajo demanda y la ejecuten con limpieza en vez de cargar todas las definiciones en cada mensaje. El contexto se mantiene compacto y baja el consumo de tokens.',
			},
			{
				question: '¿Noura pide aprobación en las llamadas MCP entrantes?',
				answer:
					'No. Los asistentes externos conectados al servidor MCP integrado actúan sin confirmación por llamada, así que conecta solo herramientas de confianza. Las llamadas salientes del Chat y los Orbs siguen las aprobaciones de Noura.',
			},
			{
				question: '¿MCP requiere sincronización alojada o cuenta en la nube?',
				answer:
					'No. Tanto las llamadas MCP salientes como el servidor MCP integrado operan directamente sobre tu carpeta local.',
			},
		],
		related: ['orbs', 'ai', 'plugins'],
	},
	sync: {
		slug: 'sync',
		name: 'Sincronización cifrada',
		shortSummary:
			'Sincronización de conocimiento cero para hasta 20 miembros bajo un solo plan, o autoalojamiento MIT gratis.',
		title: 'Sincronización cifrada de equipo y autoalojamiento MIT · Noura',
		description:
			'Sincroniza el cerebro Markdown de tu equipo en macOS, Windows y Linux con cifrado de extremo a extremo para hasta 20 miembros bajo un solo plan titular, o aloja el servidor MIT gratis.',
		category: 'Plataforma',
		heading: ['Cifrada de extremo a extremo.', 'Alojada o en tu servidor.'],
		intro:
			'Los espacios locales no requieren cuenta. Cuando quieras sincronizar tu carpeta Markdown en todos tus equipos o compartirla con hasta 20 personas, activa la sincronización cifrada de conocimiento cero bajo un solo plan titular o aloja tú mismo el servidor MIT.',
		visual: {
			kind: 'screen',
			file: 'files',
			alt: 'Espacio de trabajo de Noura sincronizado entre dispositivos con cifrado de extremo a extremo',
		},
		pillars: [
			{
				title: 'Cifrado de conocimiento cero',
				body: 'Tus dispositivos cifran cada archivo antes de subirlo. Las claves permanecen en los dispositivos de los miembros para que nuestros servidores solo guarden texto cifrado.',
			},
			{
				title: 'Un solo plan titular, sin cobro por asiento',
				body: 'Empieza gratis con 1 espacio, 100 MB, dispositivos ilimitados y 4 miembros. Estándar ($4 USD/mes anual) cubre 1 GB y 20 miembros; Plus ($8 USD/mes anual) cubre 10 espacios y 10 GB.',
			},
			{
				title: 'Autoalojamiento MIT gratuito',
				body: 'Despliega el servidor de sincronización libre en tu propia máquina o infraestructura de empresa bajo licencia MIT sin cuotas de suscripción.',
			},
		],
		howHeading: ['Comparte una carpeta', 'en cada equipo y con todo tu grupo.'],
		howIntro:
			'El trabajo local nunca depende de nuestros servidores. Activa la sincronización alojada o tu propio servidor solo cuando quieras compartir.',
		steps: [
			{
				title: 'Empieza sin conexión con una carpeta local',
				body: 'Usa notas, tareas, proyectos, calendario, voz, Chat y Orbs en disco local sin crear ninguna cuenta.',
			},
			{
				title: 'Activa la sincronización cifrada en un espacio',
				body: 'Inicia sesión con llave de acceso o correo para sincronizar 1 espacio gratis (100 MB, 4 miembros, archivos hasta 5 MB), o amplía hasta 100 GB y 20 miembros.',
			},
			{
				title: 'O ejecuta el servidor MIT por tu cuenta',
				body: 'Clona el repositorio y aloja el servidor de sincronización en tu propio hardware sin límites de plan.',
			},
		],
		codeTitle: 'Autoaloja el servidor MIT',
		code: `git clone https://github.com/lobbystack/noura.git
cd noura
cargo run -p sync-server -- --help`,
		darkHeading: ['El texto sin cifrar nunca sale', 'de los dispositivos de tu equipo.'],
		darkBody:
			'El servidor de sincronización almacena solo bloques cifrados y metadatos mínimos de enrutamiento, como tamaños de archivo y miembros del espacio. Los cambios del equipo y de tus Orbs quedan alineados sin exponer contenido.',
		darkFacts: [
			'Gratis: $0, 1 espacio, 100 MB, archivos hasta 5 MB, 4 miembros, dispositivos ilimitados.',
			'Estándar: $4 USD/mes anual ($5 mensual), 1 espacio, 1 GB, archivos hasta 5 MB, 20 miembros.',
			'Plus: $8 USD/mes anual ($10 mensual), 10 espacios, 10 GB (o 100 GB por $16 USD/mes anual), archivos hasta 200 MB, 20 miembros.',
		],
		faqs: [
			{
				question: '¿Su equipo puede leer nuestro espacio de empresa sincronizado?',
				answer:
					'No. Cada archivo se cifra en tus dispositivos antes de subirlo y las claves de descifrado nunca salen de los dispositivos de los miembros.',
			},
			{
				question: '¿Se sincronizan las cachés locales de búsqueda?',
				answer:
					'No. Cada equipo construye su propia caché local de búsqueda directamente desde los archivos Markdown sincronizados en disco.',
			},
			{
				question: '¿Puedo cambiar de sincronización alojada a autoalojamiento más tarde?',
				answer:
					'Sí. Tu espacio sigue siendo siempre una carpeta normal de archivos Markdown en tus dispositivos, así que cambiar no exige ninguna exportación.',
			},
		],
		related: ['files', 'projects', 'orbs'],
	},
};

export const productPages: Record<
	ProductSlug,
	Record<Locale, ProductDetailData>
> = Object.fromEntries(
	productSlugs.map((slug) => [slug, { en: en[slug], fr: fr[slug], es: es[slug] }]),
) as Record<ProductSlug, Record<Locale, ProductDetailData>>;
