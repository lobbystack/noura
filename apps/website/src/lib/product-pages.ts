/**
 * Dedicated Product detail pages (EN and FR), one entry per menu item.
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
		name: 'Markdown notes',
		shortSummary:
			'Plain .md files that keep their links when moved or renamed.',
		title: 'Local-First Markdown Notes Editor · Noura',
		description:
			'Write Markdown notes in a folder you own. Edit in Noura or any text editor with stable links across moves and renames.',
		category: 'Workspace',
		heading: ['Markdown notes', 'you keep forever.'],
		intro:
			'Write drafts, meeting notes, and research in a clean editor built for speed. Every note saves as a standard Markdown file directly on your disk.',
		visual: {
			kind: 'screen',
			file: 'files',
			alt: 'Noura showing a Markdown note open beside the workspace folder tree',
		},
		pillars: [
			{
				title: 'Plain Markdown files',
				body: 'Notes save as readable .md files in your folder. Open or back them up with any text editor, Git, iCloud, or Dropbox.',
			},
			{
				title: 'Links survive moves',
				body: 'Move or rename a note inside Noura or from Finder. Links from your tasks and project boards stay connected.',
			},
			{
				title: 'Saved to disk first',
				body: 'Noura writes every edit straight to your folder before marking a save complete, keeping your files up to date outside the app.',
			},
		],
		howHeading: ['Built for reading,', 'writing, and long life.'],
		howIntro:
			'Keep formatting out of your way while you draft, and inspect the exact file on disk whenever you want.',
		steps: [
			{
				title: 'Create or open any note',
				body: 'Pick a folder on your machine or start a fresh workspace. Every note opens in its own tab.',
			},
			{
				title: 'Link work to notes',
				body: 'Turn open questions in a meeting note into tasks or attach them to a project without leaving the document.',
			},
			{
				title: 'Edit outside Noura too',
				body: 'Modify files with scripts, Git, or another app. Noura reloads disk updates and asks you to review overlapping edits.',
			},
		],
		darkHeading: ['Your notes stay readable', 'without Noura.'],
		darkBody:
			'Your workspace is an ordinary folder of Markdown files. Back it up with Time Machine, rsync, or Git, and open any note decades from now.',
		darkFacts: [
			'Works offline on macOS, Windows, and Linux with no account.',
			'Unchanged notes stay byte-for-byte identical when opened and closed.',
			'Supports end-to-end encrypted sync or local-only storage.',
		],
		darkPart: 'file-tree',
		faqs: [
			{
				question: 'Does Noura lock notes inside a proprietary database?',
				answer:
					'No. Every note lives as an ordinary Markdown file inside the folder you choose.',
			},
			{
				question: 'What happens when I rename a note outside Noura?',
				answer:
					'Noura picks up the rename on disk and keeps links across your tasks and projects intact.',
			},
			{
				question: 'Can I view PDFs or images alongside a note?',
				answer:
					'Yes. Open PDFs and images in tabs beside your Markdown editor within the same workspace window.',
			},
		],
		related: ['files', 'search', 'tasks'],
	},
	files: {
		slug: 'files',
		name: 'Files & PDFs',
		shortSummary: 'Open PDFs and images beside Markdown in one folder.',
		title: 'Local Files, Folders & PDF Viewer · Noura',
		description:
			'Keep notes, PDFs, and images in one ordinary folder on your computer with tabbed reading and safe external editing.',
		category: 'Workspace',
		heading: ['One folder on disk.', 'PDFs and notes side by side.'],
		intro:
			'A Noura workspace is an ordinary folder on your computer. Read PDFs and images in tabs next to your notes while other tools work in the same directory.',
		visual: { kind: 'part', name: 'file-tree' },
		pillars: [
			{
				title: 'Side-by-side PDF and image tabs',
				body: 'Open research papers, syllabi, invoices, and screenshots in the same tab bar as your Markdown files.',
			},
			{
				title: 'Works with any external app',
				body: 'Edit, move, or add files with Finder, Explorer, or Git. Noura watches the folder, updates the view, and flags overlapping edits.',
			},
			{
				title: 'Stays inside your folder',
				body: 'All workspace actions stay safely scoped inside the folder you chose.',
			},
		],
		howHeading: ['Transparent layout', 'from the first file.'],
		howIntro:
			'Inspect your workspace folder in any file manager. Everything sits in ordinary subfolders with zero hidden archives.',
		steps: [
			{
				title: 'Choose any folder',
				body: 'Point Noura to a new or existing folder on your disk and start organizing right away.',
			},
			{
				title: 'Open references beside drafts',
				body: 'Keep a PDF open in one tab and write your summary note in the next without switching windows.',
			},
			{
				title: 'Review overlapping edits safely',
				body: 'When another program changes an open file on disk, Noura compares versions so edits never overwrite silently.',
			},
		],
		codeTitle: 'Example folder layout on disk',
		code: `my-workspace/
├── notes/
│   └── website-relaunch.md
├── docs/
│   └── syllabus.pdf
└── tasks/`,
		darkHeading: ['Ordinary files.', 'No lock-in.'],
		darkBody:
			'Your folder holds the real source of truth—plain Markdown notes alongside standard PDFs and images you can take anywhere.',
		darkFacts: [
			'Readable in any text editor or file manager on any OS.',
			'File moves and renames preserve links across notes and tasks.',
			'Supports backups via Time Machine, rsync, or Git repositories.',
		],
		faqs: [
			{
				question: 'Does Noura convert my PDFs or move files out of my folder?',
				answer:
					'No. PDFs, images, and notes remain right where you put them inside your workspace folder.',
			},
			{
				question: 'Can I keep large PDFs in a synced workspace?',
				answer:
					'Free and Standard plans support files up to 5 MB, and Plus supports individual files up to 200 MB.',
			},
			{
				question: 'What if I edit a file elsewhere while Noura is open?',
				answer:
					'Noura watches disk changes and reloads unmodified tabs immediately, or asks you to review when both editors changed the file.',
			},
		],
		related: ['notes', 'search', 'sync'],
	},
	search: {
		slug: 'search',
		name: 'Full-text search',
		shortSummary: 'Instant palette search across filenames, notes, and tasks.',
		title: 'Offline Full-Text Workspace Search · Noura',
		description:
			'Search file names, Markdown notes, tasks, project boards, and transcripts in milliseconds offline right from your keyboard command palette.',
		category: 'Workspace',
		heading: ['Find any file or line', 'in milliseconds.'],
		intro:
			'Type a word in the command palette to see matching file names alongside every note, task, and project that mentions it—offline and instant.',
		visual: { kind: 'part', name: 'palette' },
		pillars: [
			{
				title: 'Names and full text',
				body: 'Match file titles, folder paths, note paragraphs, task descriptions, and project briefs in one list.',
			},
			{
				title: 'Runs offline on your device',
				body: 'Search executes right on your computer with zero internet requests or cloud indexing delays.',
			},
			{
				title: 'Stays current with disk edits',
				body: 'Add or edit files outside Noura, and search picks up the changes automatically.',
			},
		],
		howHeading: ['Instant results,', 'zero lock-in.'],
		howIntro:
			'Fast search does not require locking your work inside a remote cloud database.',
		steps: [
			{
				title: 'Open the palette',
				body: 'Trigger search from anywhere in the desktop app to jump across notes, tasks, and projects.',
			},
			{
				title: 'Filter by filename or body',
				body: 'Results group matching files at the top followed by individual notes and tasks containing your terms.',
			},
			{
				title: 'Pick up external edits',
				body: 'Files added or edited outside Noura become searchable right away.',
			},
		],
		darkHeading: ['Search stays local', 'on your hardware.'],
		darkBody:
			'Hosted sync never indexes your files on our servers. Every search stays private on your own computer.',
		darkFacts: [
			'Zero server calls required for full-text search.',
			'Handles punctuation and partial words cleanly.',
			'Updates right away after external file moves or Git checkouts.',
		],
		faqs: [
			{
				question: 'Does Noura send my files to a search server?',
				answer:
					'No. All search indexing and querying stay private on your computer.',
			},
			{
				question: 'Does search work when I am offline?',
				answer:
					'Yes. Full-text search works completely offline on macOS, Windows, and Linux.',
			},
			{
				question: 'Can I search inside tasks and project briefs too?',
				answer:
					'Yes. One search scans note text, file names, tasks, and projects across the workspace.',
			},
		],
		related: ['notes', 'files', 'tasks'],
	},
	tasks: {
		slug: 'tasks',
		name: 'Tasks & inbox',
		shortSummary: 'Priorities, due dates, and source note links in Markdown.',
		title: 'Markdown Tasks & Inbox Plugin · Noura',
		description:
			'Capture tasks in an inbox, set priorities and due dates, and link deliverables back to notes. Each task stays a readable Markdown file.',
		category: 'Planning',
		heading: ['Tasks tied to notes.', 'Saved as Markdown.'],
		intro:
			'Capture action items in an inbox, assign priorities and due dates, and link each task to the meeting note or project brief that created it. Every task is its own file on disk.',
		visual: {
			kind: 'screen',
			file: 'tasks',
			alt: 'Tasks view in Noura grouping tasks by due date beside a task detail pane',
		},
		pillars: [
			{
				title: 'Inbox to scheduled work',
				body: 'Drop quick follow-ups into the task inbox, then assign due dates, priorities, and project membership when you plan your week.',
			},
			{
				title: 'Source note links',
				body: 'Jump straight from a task back to the Markdown note where the decision was made.',
			},
			{
				title: 'Side-pane details',
				body: 'Inspect and update descriptions, dates, and assignees in a split detail pane without losing your list view.',
			},
		],
		howHeading: ['Turn notes into', 'clear next steps.'],
		howIntro:
			'Tasks ships as a built-in plugin. Turn it on in workspaces that need tracking and keep it off in pure reference folders.',
		steps: [
			{
				title: 'Enable Tasks in Settings > Plugins',
				body: 'Switch Tasks on for a workspace. Disabling it later hides the UI and leaves every task file untouched.',
			},
			{
				title: 'Capture manually or via AI',
				body: 'Add tasks yourself, ask an AI chat to extract open questions from a note, or let an Orb create follow-ups.',
			},
			{
				title: 'Track by date or project',
				body: 'Group tasks by due date in the Tasks view or see them directly on the Calendar.',
			},
		],
		darkHeading: ['Each task is a file', 'you can inspect.'],
		darkBody:
			'No hidden database tables. Each task saves its status, priority, and due date directly inside a readable Markdown file.',
		darkFacts: [
			'Turn Tasks on or off per workspace without losing data.',
			'Dated tasks appear automatically in the Calendar plugin.',
			'Accessible to trusted AI assistants over MCP or AI chat.',
		],
		darkPart: 'task-rows',
		faqs: [
			{
				question: 'Do tasks work if I turn off the Projects plugin?',
				answer:
					'Yes. Tasks, Projects, and Calendar are independent plugins that integrate when enabled together.',
			},
			{
				question: 'Where are tasks stored?',
				answer:
					'Each task is stored as a readable Markdown file inside your workspace folder.',
			},
			{
				question: 'Can I turn off Tasks in my personal journal workspace?',
				answer:
					'Yes. Open Settings > Plugins in that workspace and turn Tasks off.',
			},
		],
		related: ['projects', 'calendar', 'ai'],
	},
	projects: {
		slug: 'projects',
		name: 'Project boards',
		shortSummary: 'Group deliverables and track progress across files.',
		title: 'Local-First Project Boards Plugin · Noura',
		description:
			'Organize tasks, notes, and milestones on project boards inside your local Markdown workspace with per-workspace plugin control.',
		category: 'Planning',
		heading: ['Project boards', 'built on plain files.'],
		intro:
			'Group related tasks, track stages from kickoff to launch, and keep briefs beside deliverables. Turn on the Projects plugin in workspaces where teams or semesters run multi-step work.',
		visual: {
			kind: 'screen',
			file: 'tasks',
			alt: 'A project board and grouped task list in Noura',
		},
		pillars: [
			{
				title: 'Boards without duplication',
				body: 'Projects organize existing task files instead of copying them into a separate board database.',
			},
			{
				title: 'Notes next to deliverables',
				body: 'Keep specifications, meeting logs, and active project tasks inside one workspace folder.',
			},
			{
				title: 'Responsive split views',
				body: 'Review board columns, grouped lists, and task details inside one desktop window.',
			},
		],
		howHeading: ['From brief', 'to finished deliverable.'],
		howIntro:
			'Projects connects your Markdown notes and individual tasks into one structured view.',
		steps: [
			{
				title: 'Enable Projects per workspace',
				body: 'Activate Projects alongside Tasks in Settings > Plugins for team or semester folders.',
			},
			{
				title: 'Create a project file',
				body: 'Set scope, target dates, and status in a project Markdown file.',
			},
			{
				title: 'Track and update tasks',
				body: 'Move tasks across stages or open a task in the detail pane to update due dates and notes.',
			},
		],
		darkHeading: ['Shared progress,', 'local-first speed.'],
		darkBody:
			'Every board change writes durably to your disk first. Share the folder with up to 20 teammates over end-to-end encrypted sync.',
		darkFacts: [
			'Standard and Plus sync plans support up to 20 members per workspace.',
			'Free sync supports 1 workspace and up to 4 members.',
			'Plus supports up to 10 separate synced client or department workspaces.',
		],
		faqs: [
			{
				question: 'Does turning off Projects delete my tasks?',
				answer:
					'No. Hiding the Projects plugin leaves all project and task Markdown files intact on disk.',
			},
			{
				question: 'Can AI chat or MCP update project tasks?',
				answer:
					'Yes. Both built-in AI chat (with approval controls) and external MCP tools can create and update tasks.',
			},
			{
				question: 'Can a small company separate projects by workspace?',
				answer:
					'Yes. Local workspaces have no limit, and Plus sync includes up to 10 synced workspaces.',
			},
		],
		related: ['tasks', 'calendar', 'sync'],
	},
	calendar: {
		slug: 'calendar',
		name: 'Calendar',
		shortSummary: 'Month, week, and day views combining events and due tasks.',
		title: 'Offline Calendar & Due Dates Plugin · Noura',
		description:
			'See scheduled events and task due dates together in month, week, and day views inside an offline desktop workspace.',
		category: 'Planning',
		heading: ['Events and due tasks', 'on one calendar.'],
		intro:
			'Switch between month, week, and day views to plan your schedule around events and upcoming task deadlines. Everything works offline on macOS, Windows, and Linux.',
		visual: {
			kind: 'screen',
			file: 'calendar',
			alt: 'Month view in Noura calendar showing events and tasks on their due dates',
		},
		pillars: [
			{
				title: 'Month, week, and day views',
				body: 'Zoom out to see exam weeks or launch deadlines across the month, or zoom into a single day.',
			},
			{
				title: 'Tasks on their due dates',
				body: 'When Tasks and Calendar are both enabled, dated tasks appear automatically on the day they are due.',
			},
			{
				title: 'Per-workspace toggle',
				body: 'Turn Calendar on for work or semester planning and keep it off in pure archive folders.',
			},
		],
		howHeading: ['Plan your week', 'beside your work.'],
		howIntro:
			'Keep deadlines visible without switching to a separate browser tab.',
		steps: [
			{
				title: 'Turn on Calendar',
				body: 'Enable the Calendar plugin inside Settings > Plugins for the workspace you are planning.',
			},
			{
				title: 'Set task due dates',
				body: 'Give tasks due dates in Tasks or via AI chat and watch them populate the calendar grid.',
			},
			{
				title: 'Review day by day',
				body: 'Switch to the Day view each morning to see today’s events alongside tasks due that day.',
			},
		],
		darkHeading: ['Offline schedules,', 'always responsive.'],
		darkBody:
			'Calendar reads directly from your local workspace files so navigating months and opening day views stays instant without an internet connection.',
		darkFacts: [
			'Works offline on laptops, planes, and campus classrooms.',
			'Syncs across devices when encrypted sync is enabled.',
			'Runs as a sandboxed Wasmtime plugin.',
		],
		darkPart: 'calendar-day',
		faqs: [
			{
				question: 'Do tasks need manual copying to show on the calendar?',
				answer:
					'No. Any task with a due date in the workspace renders on the matching date in Calendar.',
			},
			{
				question: 'Does Calendar work offline?',
				answer:
					'Yes. All calendar views read and store data in local workspace files.',
			},
			{
				question:
					'Can I turn Calendar off in one workspace and keep it on in another?',
				answer: 'Yes. Plugin choices are saved per workspace.',
			},
		],
		related: ['tasks', 'projects', 'orbs'],
	},
	ai: {
		slug: 'ai',
		name: 'AI chat',
		shortSummary:
			'Manage your Markdown folder with 300+ providers, Ollama, or ChatGPT.',
		title: 'Local-First AI Chat for Your Workspace · Noura',
		description:
			'Because every note, task, and project is plain Markdown, AI manages your second brain or company folder directly using 300+ providers, Ollama, or ChatGPT.',
		category: 'AI & voice',
		heading: ['Everything is Markdown.', 'AI manages your whole folder.'],
		intro:
			'AI models read and write Markdown natively. Because your whole second brain or company workspace lives as plain Markdown in one folder, AI can create and assign tasks, write documentation, update projects, and save anything you want it to remember. Connect keys for 300+ providers, run Ollama locally, or sign in with ChatGPT Plus or Pro.',
		visual: {
			kind: 'screen',
			file: 'ai',
			alt: 'AI chat in Noura listing open tasks and creating a new task from notes',
		},
		pillars: [
			{
				title: '300+ providers plus Ollama and ChatGPT',
				body: 'Pick from 300+ providers, including OpenAI, Anthropic, Google Gemini, Groq, DeepSeek, xAI and Mistral, use Ollama locally, or choose Continue with ChatGPT (Plus or Pro plan). Each provider lists its models with a switch for each.',
			},
			{
				title: 'OS credential store security',
				body: 'Provider API keys stay inside your operating system keychain or credential store, never inside workspace files, SQLite, or sync snapshots.',
			},
			{
				title: 'Auto or Ask approvals',
				body: 'New chats start in Auto: Noura asks before deleting a file, stepping outside the task’s scope, or acting on a new site. Turn on Ask before the AI changes your workspace on the AI plugin’s page to confirm every change.',
			},
		],
		howHeading: ['Plain Markdown in one folder,', 'control in your hands.'],
		howIntro:
			'Every note, task, project, and chat lives as Markdown in the same folder, so AI reads real context and writes back clean files you can edit yourself.',
		steps: [
			{
				title: 'Connect a provider',
				body: 'Open Settings > Plugins > AI, choose your provider, Ollama, or Continue with ChatGPT, and save your key in the OS credential store.',
			},
			{
				title: 'Manage notes, tasks, and documentation',
				body: 'Ask AI to create and assign tasks from a meeting, write or update project docs, summarize open work, or save details you want it to remember for next time.',
			},
			{
				title: 'Choose what needs approval',
				body: 'Stay in Auto and approve only the calls that ask, or turn on Ask to confirm every change. An approval can last for one call, this run, an hour, or the day. Chat transcripts save as Markdown.',
			},
		],
		darkHeading: ['Plain Markdown files.', 'Clear permission boundaries.'],
		darkBody:
			'Notes, tasks, saved context, and chat logs all live as plain Markdown files inside your folder. Hosted sync servers never read plaintext workspace content.',
		darkFacts: [
			'In chat, the AI sends only what it reads to the provider you chose.',
			'You can turn the AI plugin off completely per workspace.',
			'Local models via Ollama keep inference on your computer.',
			'Web search needs no key and lists the sources behind each answer.',
		],
		darkPart: 'ai-chat',
		faqs: [
			{
				question: 'Which AI providers are supported?',
				answer:
					'Keys for 300+ providers through models.dev, including OpenAI, Anthropic, Google Gemini, Groq, DeepSeek, xAI, Mistral, Cohere and OpenRouter, plus local models through Ollama, a server at an address you set, and Continue with ChatGPT (Plus or Pro plan).',
			},
			{
				question: 'What can AI manage inside my workspace folder?',
				answer:
					'Because notes, tasks, projects, and plugin files are plain Markdown, AI can read your folder, create and assign tasks, draft or update documentation, and save details you want it to remember. You can also ask an Orb to build a new plugin for your workspace.',
			},
			{
				question: 'Does web search need an API key?',
				answer:
					'No. Noura searches through your provider when it offers search, or a keyless pool otherwise. Each answer lists the sources it used, and you can turn Web search off on the AI plugin’s page in Settings > Plugins.',
			},
			{
				question: 'Where are API keys stored?',
				answer:
					'In your operating system credential store. Noura never writes keys into Markdown files, SQLite, or logs.',
			},
			{
				question: 'Can the AI edit files without asking?',
				answer:
					'New chats start in Auto: edits inside the task’s scope run, and Noura asks before deleting, reaching outside that scope, or acting on a new site. Turn on Ask before the AI changes your workspace on the AI plugin’s page in Settings > Plugins to confirm every change.',
			},
		],
		related: ['orbs', 'mcp', 'dictation'],
	},
	orbs: {
		slug: 'orbs',
		name: 'Orbs',
		shortSummary:
			'File-defined agents for routines, meeting follow-ups, and building new plugins.',
		title: 'Orbs: File-Defined AI Workspace Agents · Noura',
		description:
			'Define workspace agents in plain files. Run Orbs from Home, on a schedule, or after a meeting, or use them to customize Noura by building new plugins for your folder.',
		category: 'AI & voice',
		heading: ['Agents you define', 'in plain files.'],
		intro:
			'An Orb is an AI agent described in a plain workspace file. Start one from Orbs Home with a question, schedule it for weekdays at 8:30, or trigger it after a meeting ends. Alongside recurring routines, Orbs can help you customize Noura by building new plugins for your workspace. Each Orb can call only the tools listed in its file.',
		visual: { kind: 'part', name: 'ai-chat' },
		pillars: [
			{
				title: 'Stored as readable files',
				body: 'Every Orb lives in your workspace folder, so you can read, edit, or track its instructions in Git.',
			},
			{
				title: 'Routines, triggers, and new plugins',
				body: 'Start any Orb from Home with a question, run a weekday morning check on overdue tasks, or trigger follow-ups after a meeting ends. You can also ask an Orb to help build a new plugin tailored to your workspace.',
			},
			{
				title: 'Scoped tool allowlists',
				body: 'Each Orb file declares the exact tools it may call, such as reading notes, writing files or creating tasks. Auto asks before anything outside the Orb’s scope.',
			},
		],
		howHeading: ['Agents you can', 'audit in seconds.'],
		howIntro:
			'Noura keeps every Orb in your workspace folder rather than a hidden cloud dashboard, whether it runs a morning check or helps build a new plugin.',
		steps: [
			{
				title: 'Write the Orb instructions',
				body: 'Describe the goal, schedule or trigger, and allowed workspace tools inside an Orb file.',
			},
			{
				title: 'Run from Home, on schedule or on event',
				body: 'Start the Orb from Orbs Home to answer a question or build a custom plugin, run it at a set time, or trigger it when a transcription ends.',
			},
			{
				title: 'Inspect outputs in your workspace',
				body: 'Review generated summaries, updated tasks, new plugin files, and run logs in your Markdown folder. Undo run reverses the files a run changed.',
			},
		],
		codeTitle: 'Example Orb file',
		code: `---
id: orb_01jd8x3k9q2m7v4c6b1n0p5r8t
type: orb
tools:
- tasks__list
- tasks__create
approval: auto
triggers:
- schedule 30 8 * * 1-5
- event transcription.finished
---
Turn meetings into follow-ups. When a transcription ends,
create a task for each commitment.`,
		darkHeading: ['Automated work', 'with explicit limits.'],
		darkBody:
			'An Orb uses only the tools listed in its file and sends context only to the AI provider configured on your machine.',
		darkFacts: [
			'Turn Orbs off or edit their allowed tools at any time.',
			'Runs using your chosen provider or local Ollama model.',
			'Works for recurring routines and for customizing Noura with new plugins.',
		],
		faqs: [
			{
				question: 'Do Orbs prompt before calling tools?',
				answer:
					'Only when a call is consequential. In Auto, reads and edits inside the Orb’s scope run, and Noura asks before deleting files, reaching outside the scope, or taking the first action on a site. Set the Orb to Ask to confirm every change.',
			},
			{
				question: 'Can Orbs help me customize Noura?',
				answer:
					'Yes. Because everything beyond files and the Markdown editor is a plugin, you can work with an Orb to build a new plugin for your workspace, such as a Pomodoro timer, tracker, or internal company tool.',
			},
			{
				question: 'Can I run Orbs with a local Ollama model?',
				answer:
					'Yes. Orbs use your configured AI provider, including local models via Ollama.',
			},
			{
				question: 'Where are Orb definitions saved?',
				answer:
					'They live as files inside your workspace folder alongside your notes and tasks.',
			},
		],
		related: ['ai', 'transcription', 'tasks'],
	},
	dictation: {
		slug: 'dictation',
		name: 'Local dictation',
		shortSummary: 'On-device speech-to-text into Noura or other desktop apps.',
		title: 'On-Device Voice Dictation Plugin · Noura',
		description:
			'Dictate notes and messages on macOS, Windows, and Linux with speech-to-text models running directly on your computer.',
		category: 'AI & voice',
		heading: ['Dictate fast.', 'Keep speech on your device.'],
		intro:
			'Turn on the Dictation plugin to download speech-to-text models directly onto your computer. Dictate straight into Noura notes or paste transcribed speech into other apps on your desktop.',
		visual: { kind: 'part', name: 'plugins' },
		pillars: [
			{
				title: 'Local speech models',
				body: 'Speech recognition runs inside Noura’s native speech engine using models stored on your own machine.',
			},
			{
				title: 'Paste into any app',
				body: 'Use dictation inside Noura notes or send recognized text directly into email, chat, or code editors.',
			},
			{
				title: 'Device-scoped choices',
				body: 'Microphone selection and speech model choices live in your device app data folder without cluttering workspace files.',
			},
		],
		howHeading: ['Speak naturally,', 'capture clean text.'],
		howIntro:
			'Speech runs in the native desktop kernel so audio capture stays responsive and private.',
		steps: [
			{
				title: 'Enable Dictation in Plugins',
				body: 'Open Settings > Plugins and switch Dictation on.',
			},
			{
				title: 'Download a model from the catalog',
				body: 'Pick a speech-to-text model sized for your computer; Noura stores it locally.',
			},
			{
				title: 'Dictate into Noura or elsewhere',
				body: 'Start dictation with your shortcut, speak, and watch text land in your note or active app.',
			},
		],
		darkHeading: ['Audio never passes', 'through Noura servers.'],
		darkBody:
			'Raw microphone audio stays on your device. Dictation writes no recordings to our cloud and needs no hosted account.',
		darkFacts: [
			'Works offline once a speech model is downloaded.',
			'Per-device speech preferences stay outside synced workspace folders.',
			'Runs as a WebAssembly plugin served by the native speech runtime.',
		],
		faqs: [
			{
				question: 'Does Dictation require an internet connection?',
				answer:
					'Only to download a model the first time. After that, dictation runs locally offline.',
			},
			{
				question: 'Can I paste dictated text outside Noura?',
				answer:
					'Yes. The speech runtime supports pasting recognized text into other apps on your computer.',
			},
			{
				question: 'Do speech model files sync across my workspaces?',
				answer:
					'No. Models and device audio preferences live in your local app data directory, not in workspace folders.',
			},
		],
		related: ['transcription', 'notes', 'ai'],
	},
	transcription: {
		slug: 'transcription',
		name: 'Meeting transcription',
		shortSummary: 'Capture microphone and system audio with local models.',
		title: 'Local Meeting Transcription Plugin · Noura',
		description:
			'Record microphone and system audio on your computer and transcribe meetings or lectures locally into Markdown notes.',
		category: 'AI & voice',
		heading: ['Transcribe calls and lectures', 'on your own hardware.'],
		intro:
			'Turn on Transcription to capture both your microphone and system audio during calls, interviews, or classes. Local speech-to-text models turn audio into Markdown transcripts inside your workspace.',
		visual: { kind: 'part', name: 'plugins' },
		pillars: [
			{
				title: 'Mic plus system audio',
				body: 'Capture both sides of a call or lecture straight from your computer’s audio system without inviting a cloud meeting bot.',
			},
			{
				title: 'On-device processing',
				body: 'Audio runs through downloaded local speech models in Noura’s native speech kernel.',
			},
			{
				title: 'Ready for Orbs and tasks',
				body: 'Trigger an Orb when transcription finishes to summarize key points and create follow-up tasks in your workspace.',
			},
		],
		howHeading: ['No meeting bots.', 'Just clean Markdown notes.'],
		howIntro:
			'Record lectures or team calls quietly on your laptop and turn transcripts into action items.',
		steps: [
			{
				title: 'Enable Transcription in Plugins',
				body: 'Turn on Transcription in Settings > Plugins and select a local speech model.',
			},
			{
				title: 'Capture microphone and system audio',
				body: 'Start a session from the Transcription panel during your call or class.',
			},
			{
				title: 'Review or summarize with an Orb',
				body: 'Read the Markdown transcript, link tasks to it, or let an automated Orb extract next steps.',
			},
		],
		darkHeading: ['Your recordings stay', 'inside your computer.'],
		darkBody:
			'Transcription captures audio locally and writes Markdown text directly into your workspace folder without uploading raw audio to third-party bots.',
		darkFacts: [
			'Works for in-person lectures, online calls, and recorded videos.',
			'Zero meeting bots joining your team or client calls.',
			'Pairs with your chosen AI provider or local Ollama model for summaries.',
		],
		faqs: [
			{
				question: 'Does a bot join my Zoom or Meet calls?',
				answer:
					'No. Noura captures microphone and system audio locally on your computer.',
			},
			{
				question: 'Does transcription work offline?',
				answer:
					'Yes. Once you download a speech model, transcription runs locally without internet access.',
			},
			{
				question:
					'Can an Orb summarize a meeting automatically after I stop recording?',
				answer:
					'Yes. Configure an Orb to trigger when a meeting ends and list the tools it may use.',
			},
		],
		related: ['dictation', 'orbs', 'notes'],
	},
	plugins: {
		slug: 'plugins',
		name: 'WebAssembly plugins',
		shortSummary:
			'Markdown-backed Wasm plugins built in TypeScript, Rust, or with Orbs.',
		title: 'Sandboxed WebAssembly Plugins (TS & Rust) · Noura',
		description:
			'Everything beyond files and the Markdown editor is a plugin. Start with six built-in plugins, then add Pomodoro timers, team chat, calls, or custom tools in Markdown.',
		category: 'Platform',
		heading: ['Everything is a plugin.', 'Start with six, add anything.'],
		intro:
			'Your files and Markdown editor form a tiny Rust core. Everything else is a WebAssembly plugin stored as plain Markdown in the same folder. Tasks, Projects, Calendar, AI, Dictation, and Transcription ship built in as a starting point. Add Pomodoro timers, team chat, calls, or custom company tools through community plugins, your own TypeScript or Rust code, or an Orb.',
		visual: { kind: 'part', name: 'plugins' },
		pillars: [
			{
				title: 'Six built-in plugins to start',
				body: 'Tasks, Projects, Calendar, AI, Dictation, and Transcription come ready to toggle per folder. Turning any plugin off hides its screen and leaves its Markdown files intact.',
			},
			{
				title: 'One app that grows with your folder',
				body: 'Every plugin reads and writes Markdown in your workspace and exposes its tools to your AI with explicit permissions. Add Pomodoro timers, team chat, calls, or internal company tools without splitting your data across separate apps.',
			},
			{
				title: 'Built by you, the community, or Orbs',
				body: 'Built-in and custom plugins share the exact same WIT interface inside Wasmtime. Write plugins in TypeScript or Rust, install them from a folder or GitHub, or ask an Orb to help build one.',
			},
		],
		howHeading: ['One widget kit,', 'built into the desktop UI.'],
		howIntro:
			'Plugins draw native egui screens through a typed widget kit instead of shipping separate browser bundles, and every plugin stores its durable state in Markdown.',
		steps: [
			{
				title: 'Toggle the six built-in plugins',
				body: 'Switch Tasks, Projects, Calendar, AI, Dictation, and Transcription on or off per workspace in Settings > Plugins.',
			},
			{
				title: 'Install community or company plugins',
				body: 'Install WebAssembly plugins from a folder or GitHub to add tools like Pomodoro timers, team chat, or calls, and review every permission they request.',
			},
			{
				title: 'Build your own, or ask an Orb',
				body: 'Author views and AI tools in TypeScript or Rust (verified against kit-host), or work with an Orb to build a new plugin for your folder.',
			},
		],
		codeTitle: 'Install the TypeScript plugin template',
		code: `npx @noura/create-plugin my-plugin
cd my-plugin
npm run build`,
		darkHeading: ['Plugins store data', 'in Markdown files.'],
		darkBody:
			'By architecture, every plugin saves durable state as Markdown inside your workspace folder through verified host APIs. Plugins keep no private database tables and never see raw secrets, so your data stays readable in any editor and ready for your AI.',
		darkFacts: [
			'Secrets stay in the OS credential store and never pass to plugins.',
			'Every workspace path crossing the plugin boundary is validated.',
			'Source and WIT specs are open under the MIT license.',
		],
		faqs: [
			{
				question: 'What kinds of plugins can be added to Noura?',
				answer:
					'Anything that fits a workspace folder. Noura ships with Tasks, Projects, Calendar, AI, Dictation, and Transcription, and the same plugin boundary supports additions like Pomodoro timers, team chat, calls, or custom company tools stored as Markdown. You can install community plugins, code your own, or ask an Orb to help build one.',
			},
			{
				question: 'Which languages can I use to write a Noura plugin?',
				answer:
					'Rust (via plugin-sdk) and TypeScript (via sdk/typescript using the jco toolchain).',
			},
			{
				question: 'Can a plugin read my AI API keys?',
				answer:
					'No. Credentials stay in the operating system credential store and are never handed to plugins.',
			},
			{
				question: 'What happens if I disable a plugin?',
				answer:
					'Noura hides its interface for that workspace and leaves all Markdown files on disk unchanged.',
			},
		],
		related: ['mcp', 'orbs', 'sync'],
	},
	mcp: {
		slug: 'mcp',
		name: 'MCP server',
		shortSummary: 'Expose notes and tasks to external AI tools safely.',
		title: 'Built-In MCP Server for External AI Tools · Noura',
		description:
			'Connect Claude Desktop, Cursor, or other Model Context Protocol tools directly to your local Noura workspace through shared Rust services.',
		category: 'Platform',
		heading: ['Connect AI tools', 'through MCP.'],
		intro:
			'Copy your MCP configuration from Noura settings to let external desktop assistants and coding agents read and update notes and tasks through the same Rust core services the app uses.',
		visual: { kind: 'part', name: 'mcp' },
		pillars: [
			{
				title: 'Shared Rust core services',
				body: 'mcp-server calls local-core directly with zero duplicated business logic, keeping validation and atomic writes consistent.',
			},
			{
				title: 'Live workspace updates',
				body: 'Changes made by an external MCP client write straight to your workspace Markdown files and reload in the desktop app.',
			},
			{
				title: 'Explicit trust warning',
				body: 'Noura shows no per-call approval dialog for MCP actions, so connect only external AI assistants and agents you trust.',
			},
		],
		howHeading: ['Copy once.', 'Read and edit locally.'],
		howIntro:
			'Give external coding tools structured access to tasks and notes without exporting your workspace to a cloud API.',
		steps: [
			{
				title: 'Open MCP settings in Noura',
				body: 'Copy the ready-to-paste server command and workspace arguments from Settings.',
			},
			{
				title: 'Add to your MCP client',
				body: 'Paste the configuration into Claude Desktop, Cursor, or another MCP-compatible client.',
			},
			{
				title: 'Work across files and tasks',
				body: 'Let your assistant read specs, list tasks, and record updates directly into your local Markdown files.',
			},
		],
		codeTitle: 'Copy from Settings in Noura',
		code: `{
  "mcpServers": {
    "noura": {
      "command": "/path/to/noura-mcp",
      "args": ["--workspace", "/path/to/your-folder"]
    }
  }
}`,
		darkHeading: ['One core validates', 'every path and write.'],
		darkBody:
			'Whether an edit comes from the desktop editor, an Orb, or an external MCP client, local-core validates paths and writes durable bytes to disk.',
		darkFacts: [
			'No cloud database required to expose workspace context to agents.',
			'Path traversal, symlinks, and malformed frontmatter are checked.',
			'Full-text search escapes queries before hitting local SQLite.',
		],
		faqs: [
			{
				question: 'Does Noura ask for approval on each MCP tool call?',
				answer:
					'No. External tools connected through MCP run without per-call prompts, so connect only tools you trust.',
			},
			{
				question: 'Does MCP require hosted sync?',
				answer:
					'No. The MCP server operates directly on your local workspace folder on disk.',
			},
			{
				question: 'How does Noura stay in sync when an MCP tool writes a note?',
				answer:
					'Writes go through shared core services and filesystem watching so the desktop app updates immediately.',
			},
		],
		related: ['plugins', 'ai', 'files'],
	},
	sync: {
		slug: 'sync',
		name: 'Encrypted sync',
		shortSummary: 'Zero-knowledge sync across devices, or MIT self-hosting.',
		title: 'End-to-End Encrypted Sync & Self-Hosting · Noura',
		description:
			'Sync workspaces across macOS, Windows, and Linux with end-to-end encryption for up to 20 members, or self-host the MIT sync server.',
		category: 'Platform',
		heading: ['End-to-end encrypted.', 'Hosted or self-hosted.'],
		intro:
			'Local Noura workspaces need no account. When you want workspaces updated across all your computers or shared with up to 20 people, enable encrypted sync or run the open-source sync server yourself.',
		visual: {
			kind: 'screen',
			file: 'files',
			alt: 'Noura workspace synced across devices with end-to-end encryption',
		},
		pillars: [
			{
				title: 'Encrypted before upload',
				body: 'Your devices encrypt each file before it leaves them. Encryption keys remain on your devices and your members’ devices.',
			},
			{
				title: 'Free, Standard, and Plus',
				body: 'Start free with 1 workspace, 100 MB, unlimited devices, and 4 members. Upgrade to Standard ($4/mo yearly) or Plus ($8/mo yearly) as you grow.',
			},
			{
				title: 'MIT self-hosting',
				body: 'Run sync-server on your own infrastructure with either SQLite or PostgreSQL under the MIT license.',
			},
		],
		howHeading: ['Pick hosted sync', 'or run your own server.'],
		howIntro:
			'Local functionality never depends on our cloud. Sync is completely optional.',
		steps: [
			{
				title: 'Start with a local workspace',
				body: 'Use Noura offline as long as you want without creating an account.',
			},
			{
				title: 'Enable sync for a folder',
				body: 'Sign in with passkeys or email to sync one workspace free (100 MB, 4 members), or upgrade for 1 GB to 100 GB and up to 20 members.',
			},
			{
				title: 'Or deploy sync-server yourself',
				body: 'Self-host the MIT-licensed server on your own machine with no subscription limits.',
			},
		],
		codeTitle: 'Self-host the MIT sync server',
		code: `git clone https://github.com/lobbystack/noura.git
cd noura
cargo run -p sync-server -- --help`,
		darkHeading: ['Plaintext stays', 'off our servers.'],
		darkBody:
			'The sync server stores only ciphertext and the routing metadata needed to synchronize devices, such as file sizes and workspace membership.',
		darkFacts: [
			'Standard: $4/mo yearly ($5 monthly), 1 workspace, 1 GB, 20 members.',
			'Plus: $8/mo yearly ($10 monthly), 10 workspaces, 10 GB (or 100 GB at $16/mo yearly), 200 MB max file, 20 members.',
			'14-day full refund policy and instant cancellation in Québec.',
		],
		faqs: [
			{
				question: 'Can your team read my synced workspace?',
				answer:
					'No. Files are encrypted on your devices before upload, and keys never leave member devices.',
			},
			{
				question: 'Are local SQLite indexes synced?',
				answer:
					'No. Local SQLite search indexes are never synchronized; each computer builds its own index from synced files.',
			},
			{
				question: 'Can I switch from hosted sync to self-hosting?',
				answer:
					'Yes. Your workspace remains a folder of ordinary Markdown files on your computer.',
			},
		],
		related: ['files', 'notes', 'plugins'],
	},
};

const fr: Record<ProductSlug, ProductDetailData> = {
	notes: {
		slug: 'notes',
		name: 'Notes Markdown',
		shortSummary: 'Fichiers .md simples qui gardent leurs liens.',
		title: 'Éditeur de notes Markdown hors ligne · Noura',
		description:
			'Rédigez des notes Markdown dans un dossier à vous. Éditez dans Noura ou dans tout éditeur de texte sans briser vos liens.',
		category: 'Espace',
		heading: ['Des notes Markdown', 'que vous gardez pour toujours.'],
		intro:
			'Rédigez brouillons, comptes rendus et recherches dans un éditeur rapide. Chaque note s’enregistre sur votre disque comme un simple fichier Markdown.',
		visual: {
			kind: 'screen',
			file: 'files',
			alt: 'Noura affichant une note Markdown ouverte à côté de l’arborescence des dossiers',
		},
		pillars: [
			{
				title: 'Fichiers Markdown ordinaires',
				body: 'Les notes s’enregistrent en fichiers .md lisibles. Ouvrez-les dans n’importe quel éditeur de texte ou sauvegardez-les avec Git, iCloud ou Dropbox.',
			},
			{
				title: 'Liens préservés au déplacement',
				body: 'Déplacez ou renommez une note dans Noura ou dans le Finder. Vos liens depuis les tâches et tableaux restent connectés.',
			},
			{
				title: 'Écritures fiables sur disque',
				body: 'Noura écrit chaque modification directement dans votre dossier avant de confirmer la sauvegarde.',
			},
		],
		howHeading: ['Conçu pour écrire,', 'relire et durer.'],
		howIntro:
			'Gardez une mise en page épurée pendant la rédaction tout en conservant le contrôle complet du fichier sur disque.',
		steps: [
			{
				title: 'Ouvrir ou créer une note',
				body: 'Choisissez un dossier sur votre ordinateur ou créez un nouvel espace. Chaque note s’ouvre dans son onglet.',
			},
			{
				title: 'Relier vos notes au travail',
				body: 'Transformez les points ouverts d’une réunion en tâches ou associez une note à un projet sans quitter votre document.',
			},
			{
				title: 'Modifier aussi ailleurs',
				body: 'Éditez vos fichiers avec Git, un script ou un autre logiciel. Noura recharge les changements et signale tout conflit.',
			},
		],
		darkHeading: ['Vos notes restent lisibles', 'même sans Noura.'],
		darkBody:
			'Votre espace est un simple dossier de fichiers Markdown. Sauvegardez-le avec Time Machine, rsync ou Git et ouvrez chaque note dans dix ans.',
		darkFacts: [
			'Fonctionne hors ligne sur macOS, Windows et Linux sans compte.',
			'Une note non modifiée reste intacte entre l’ouverture et la fermeture.',
			'Compatible avec le stockage local seul ou la synchronisation chiffrée.',
		],
		darkPart: 'file-tree',
		faqs: [
			{
				question: 'Noura enferme-t-il mes notes dans une base propriétaire ?',
				answer:
					'Non. Chaque note vit dans un simple fichier Markdown à l’intérieur du dossier choisi.',
			},
			{
				question: 'Que se passe-t-il si je renomme une note hors de Noura ?',
				answer:
					'Noura détecte le renommage sur disque et maintient les liens entre vos notes, tâches et projets.',
			},
			{
				question: 'Puis-je afficher des images ou PDF près d’une note ?',
				answer:
					'Oui. Ouvrez PDF et images dans des onglets voisins de votre éditeur Markdown.',
			},
		],
		related: ['files', 'search', 'tasks'],
	},
	files: {
		slug: 'files',
		name: 'Fichiers et PDF',
		shortSummary: 'Ouvrez PDF et images à côté de vos notes Markdown.',
		title: 'Dossiers locaux, PDF et images · Noura',
		description:
			'Rangez notes, PDF et images dans un seul dossier sur votre poste avec onglets intégrés et gestion sûre des éditions externes.',
		category: 'Espace',
		heading: ['Un dossier sur disque.', 'PDF et notes côte à côte.'],
		intro:
			'Un espace Noura est un dossier ordinaire sur votre ordinateur. Consultez PDF et images dans des onglets voisins de vos notes pendant que vos autres outils accèdent au même dossier.',
		visual: { kind: 'part', name: 'file-tree' },
		pillars: [
			{
				title: 'Onglets PDF et images',
				body: 'Ouvrez articles de recherche, plans de cours, factures et captures dans la même barre d’onglets que vos notes Markdown.',
			},
			{
				title: 'Compatible avec vos outils',
				body: 'Ajoutez, déplacez ou éditez des fichiers depuis le Finder, l’Explorateur ou Git. Noura suit les changements et gère les conflits.',
			},
			{
				title: 'Reste dans votre dossier',
				body: 'Chaque action reste strictement bornée au dossier de travail que vous avez choisi.',
			},
		],
		howHeading: ['Une structure claire', 'dès le premier fichier.'],
		howIntro:
			'Ouvrez votre dossier dans n’importe quel gestionnaire de fichiers : tout reste organisé simplement sans archive cachée.',
		steps: [
			{
				title: 'Choisir un dossier',
				body: 'Ouvrez un dossier neuf ou existant sur votre disque et commencez à organiser vos fichiers.',
			},
			{
				title: 'Lire et rédiger ensemble',
				body: 'Gardez un PDF dans un onglet et votre synthèse Markdown dans le suivant sans jongler entre deux fenêtres.',
			},
			{
				title: 'Réconcilier les conflits',
				body: 'Lorsqu’un programme externe modifie un fichier ouvert, Noura compare les versions pour éviter tout écrasement silencieux.',
			},
		],
		codeTitle: 'Exemple de dossier sur disque',
		code: `mon-espace/
├── notes/
│   └── lancement-site.md
├── docs/
│   └── plan-de-cours.pdf
└── taches/`,
		darkHeading: ['Fichiers simples.', 'Aucun enfermement.'],
		darkBody:
			'Votre dossier contient directement les originaux : notes Markdown, PDF et images faciles à sauvegarder et transporter.',
		darkFacts: [
			'Lisibles dans tout éditeur de texte ou gestionnaire de fichiers.',
			'Les déplacements et renommages préservent vos liens.',
			'Sauvegarde directe par Time Machine, rsync ou dépôt Git.',
		],
		faqs: [
			{
				question: 'Noura déplace-t-il mes PDF hors de mon dossier ?',
				answer:
					'Non. PDF, images et notes demeurent exactement là où vous les placez dans votre dossier.',
			},
			{
				question: 'Puis-je synchroniser de gros fichiers PDF ?',
				answer:
					'Gratuit et Standard acceptent les fichiers jusqu’à 25\u00a0Mo, et Plus jusqu’à 200\u00a0Mo par fichier.',
			},
			{
				question: 'Que se passe-t-il si j’édite un fichier ailleurs ?',
				answer:
					'Noura recharge immédiatement l’onglet s’il n’a pas de modifications locales en conflit, ou vous invite à comparer.',
			},
		],
		related: ['notes', 'search', 'sync'],
	},
	search: {
		slug: 'search',
		name: 'Recherche plein texte',
		shortSummary: 'Palette instantanée sur les noms, notes et tâches.',
		title: 'Recherche plein texte hors ligne · Noura',
		description:
			'Retrouvez noms de fichiers, notes Markdown, tâches, projets et transcriptions en millisecondes hors ligne depuis votre palette de commandes.',
		category: 'Espace',
		heading: ['Retrouvez fichier ou passage', 'en quelques millisecondes.'],
		intro:
			'Tapez un mot dans la palette de commandes pour voir les fichiers correspondants ainsi que chaque note, tâche ou projet qui le cite, instantanément et hors ligne.',
		visual: { kind: 'part', name: 'palette' },
		pillars: [
			{
				title: 'Noms et contenu complet',
				body: 'Cherchez simultanément dans les titres de fichiers, chemins, paragraphes de notes, tâches et projets.',
			},
			{
				title: 'Exécution locale sur votre poste',
				body: 'La recherche tourne sur votre ordinateur sans appel réseau ni délai d’indexation infonuagique.',
			},
			{
				title: 'À jour avec vos éditions externes',
				body: 'Ajoutez ou éditez un fichier hors de Noura : il devient cherchable automatiquement.',
			},
		],
		howHeading: ['Des résultats immédiats,', 'sans enfermement.'],
		howIntro:
			'Chercher vite ne demande pas d’abandonner vos fichiers dans une base distante.',
		steps: [
			{
				title: 'Ouvrir la palette',
				body: 'Lancez la recherche depuis n’importe quelle vue de l’application.',
			},
			{
				title: 'Parcourir fichiers et extraits',
				body: 'Les fichiers correspondants s’affichent en tête, suivis des extraits pertinents dans les notes et tâches.',
			},
			{
				title: 'Suivre les ajouts externes',
				body: 'Chaque fichier ajouté ou modifié hors de Noura est indexé dès détection sur disque.',
			},
		],
		darkHeading: ['La recherche reste', 'sur votre ordinateur.'],
		darkBody:
			'La synchronisation hébergée n’indexe jamais vos fichiers sur nos serveurs. Chaque recherche reste privée sur votre poste.',
		darkFacts: [
			'Aucune requête serveur pour la recherche plein texte.',
			'Gère ponctuation et mots partiels proprement.',
			'Mise à jour immédiate après un changement de fichiers ou de branche Git.',
		],
		faqs: [
			{
				question: 'Noura envoie-t-il mes notes vers un serveur de recherche ?',
				answer:
					'Non. L’indexation et la recherche restent entièrement privées sur votre ordinateur.',
			},
			{
				question: 'La recherche fonctionne-t-elle hors ligne ?',
				answer:
					'Oui. La recherche plein texte fonctionne sans connexion sur macOS, Windows et Linux.',
			},
			{
				question: 'Puis-je chercher aussi dans les tâches et projets ?',
				answer:
					'Oui. Une seule recherche couvre notes, noms de fichiers, tâches et projets.',
			},
		],
		related: ['notes', 'files', 'tasks'],
	},
	tasks: {
		slug: 'tasks',
		name: 'Tâches et boîte',
		shortSummary:
			'Priorités, échéances et liens vers la note source en Markdown.',
		title: 'Extension Tâches et boîte de réception · Noura',
		description:
			'Capturez vos tâches dans une boîte de réception, fixez priorités et échéances et reliez chaque livrable à sa note en Markdown.',
		category: 'Planification',
		heading: ['Tâches reliées aux notes.', 'Enregistrées en Markdown.'],
		intro:
			'Notez vos actions dans une boîte de réception, assignez priorités et échéances et reliez chaque tâche au compte rendu d’origine. Chaque tâche vit dans son propre fichier sur disque.',
		visual: {
			kind: 'screen',
			file: 'tasks',
			alt: 'Vue Tâches dans Noura affichant les tâches groupées par date à côté du panneau de détail',
		},
		pillars: [
			{
				title: 'De la boîte de réception au suivi',
				body: 'Capturez vite vos rappels dans la boîte de réception, puis attribuez échéances, priorités et projets lors de votre planification.',
			},
			{
				title: 'Liens vers la note d’origine',
				body: 'Revenez en un clic d’une tâche à la note Markdown où la décision a été prise.',
			},
			{
				title: 'Panneau de détail latéral',
				body: 'Modifiez descriptions, échéances et responsables dans le panneau latéral sans quitter votre liste.',
			},
		],
		howHeading: ['Transformez vos notes', 'en actions datées.'],
		howIntro:
			'Tâches fonctionne comme une extension intégrée. Activez-la uniquement dans les dossiers qui en ont besoin.',
		steps: [
			{
				title: 'Activer Tâches dans Paramètres > Extensions',
				body: 'Allumez Tâches pour un espace donné. La désactiver plus tard masque l’interface sans effacer vos fichiers.',
			},
			{
				title: 'Créer manuellement ou par IA',
				body: 'Ajoutez vos tâches vous-même, demandez à l’IA d’extraire les questions d’une note ou passez par un Orb.',
			},
			{
				title: 'Suivre par date ou projet',
				body: 'Regroupez les tâches par échéance dans Tâches ou consultez-les sur le Calendrier.',
			},
		],
		darkHeading: ['Chaque tâche est un fichier', 'que vous pouvez lire.'],
		darkBody:
			'Aucune table cachée. Statuts, priorités et échéances s’enregistrent directement dans des fichiers Markdown ordinaires.',
		darkFacts: [
			'Activée ou désactivée espace par espace sans perte de données.',
			'Les tâches datées apparaissent dans le Calendrier.',
			'Compatible avec le clavardage IA et le serveur MCP.',
		],
		darkPart: 'task-rows',
		faqs: [
			{
				question: 'Tâches fonctionne-t-il sans l’extension Projets ?',
				answer:
					'Oui. Tâches, Projets et Calendrier sont des extensions indépendantes qui coopèrent lorsqu’elles sont actives ensemble.',
			},
			{
				question: 'Où sont rangées mes tâches ?',
				answer:
					'Chaque tâche est un simple fichier Markdown dans le dossier de votre espace.',
			},
			{
				question: 'Puis-je désactiver Tâches dans mon journal personnel ?',
				answer:
					'Oui. Ouvrez Paramètres > Extensions dans cet espace et désactivez Tâches.',
			},
		],
		related: ['projects', 'calendar', 'ai'],
	},
	projects: {
		slug: 'projects',
		name: 'Tableaux de projet',
		shortSummary: 'Groupez livrables et étapes sur vos fichiers.',
		title: 'Tableaux de projet en Markdown local · Noura',
		description:
			'Organisez tâches, notes et jalons sur des tableaux de projet dans votre espace Markdown local, avec activation des extensions par dossier.',
		category: 'Planification',
		heading: ['Tableaux de projet', 'fondés sur des fichiers simples.'],
		intro:
			'Regroupez les tâches liées, suivez chaque étape jusqu’à la livraison et gardez vos cahiers des charges à côté des livrables. Activez l’extension Projets dans vos espaces d’équipe ou de session.',
		visual: {
			kind: 'screen',
			file: 'tasks',
			alt: 'Tableau et liste de projet dans Noura',
		},
		pillars: [
			{
				title: 'Tableaux sans duplication',
				body: 'Les projets regroupent vos fichiers de tâches existants au lieu de les copier dans une autre base.',
			},
			{
				title: 'Notes près des livrables',
				body: 'Gardez spécifications, comptes rendus et tâches actives dans un seul dossier.',
			},
			{
				title: 'Vues fractionnées fluides',
				body: 'Parcourez colonnes, listes groupées et détails de tâche dans une seule fenêtre native.',
			},
		],
		howHeading: ['Du cahier des charges', 'au livrable final.'],
		howIntro:
			'Projets relie vos notes Markdown et vos tâches individuelles dans une vue structurée.',
		steps: [
			{
				title: 'Activer Projets par espace',
				body: 'Activez Projets avec Tâches dans Paramètres > Extensions pour vos dossiers d’équipe ou d’études.',
			},
			{
				title: 'Créer un fichier projet',
				body: 'Définissez périmètre, dates cibles et statut dans le fichier Markdown du projet.',
			},
			{
				title: 'Suivre et ajuster les tâches',
				body: 'Faites avancer les tâches par étape ou ouvrez une tâche dans le panneau latéral pour mettre à jour son échéance.',
			},
		],
		darkHeading: ['Suivi partagé,', 'réactivité locale.'],
		darkBody:
			'Chaque changement sur un tableau écrit sur votre disque en premier. Partagez le dossier jusqu’à 20 membres grâce à la synchronisation chiffrée.',
		darkFacts: [
			'Standard et Plus prennent en charge jusqu’à 20 membres par espace.',
			'Gratuit prend en charge 1 espace et jusqu’à 4 membres.',
			'Plus offre jusqu’à 10 espaces synchronisés par client ou service.',
		],
		faqs: [
			{
				question: 'Désactiver Projets supprime-t-il mes tâches ?',
				answer:
					'Non. Masquer l’extension Projets laisse tous vos fichiers Markdown intacts sur disque.',
			},
			{
				question:
					'L’IA ou MCP peuvent-ils mettre à jour des tâches de projet ?',
				answer:
					'Oui. Le clavardage IA (avec approbation) comme les outils MCP externes peuvent créer et modifier des tâches.',
			},
			{
				question: 'Une PME peut-elle séparer ses clients par espace ?',
				answer:
					'Oui. En local le nombre d’espaces est illimité, et le forfait Plus synchronise jusqu’à 10 espaces.',
			},
		],
		related: ['tasks', 'calendar', 'sync'],
	},
	calendar: {
		slug: 'calendar',
		name: 'Calendrier',
		shortSummary: 'Vues mois, semaine et jour réunissant événements et tâches.',
		title: 'Calendrier hors ligne et échéances · Noura',
		description:
			'Consultez vos événements et échéances de tâches ensemble en vue mois, semaine ou jour dans un espace hors ligne.',
		category: 'Planification',
		heading: ['Événements et échéances', 'dans le même calendrier.'],
		intro:
			'Alternez entre les vues mois, semaine et jour pour organiser votre emploi du temps autour de vos rendez-vous et remises. Tout fonctionne hors ligne sur macOS, Windows et Linux.',
		visual: {
			kind: 'screen',
			file: 'calendar',
			alt: 'Vue mensuelle du calendrier Noura affichant événements et tâches dues',
		},
		pillars: [
			{
				title: 'Vues mois, semaine et jour',
				body: 'Prenez de la hauteur sur vos semaines d’examens ou lancements, ou concentrez-vous sur une seule journée.',
			},
			{
				title: 'Tâches affichées à l’échéance',
				body: 'Lorsque Tâches et Calendrier sont actifs, les tâches datées apparaissent automatiquement le jour prévu.',
			},
			{
				title: 'Activation par espace',
				body: 'Allumez le Calendrier pour votre travail ou session universitaire et laissez-le éteint dans vos archives.',
			},
		],
		howHeading: ['Planifiez votre semaine', 'à côté de votre travail.'],
		howIntro:
			'Gardez vos échéances sous les yeux sans ouvrir un onglet de navigateur supplémentaire.',
		steps: [
			{
				title: 'Activer Calendrier',
				body: 'Activez l’extension Calendrier dans Paramètres > Extensions pour l’espace voulu.',
			},
			{
				title: 'Dater vos tâches',
				body: 'Ajoutez une échéance dans Tâches ou via l’IA pour voir chaque tâche apparaître sur la grille.',
			},
			{
				title: 'Consulter au jour le jour',
				body: 'Ouvrez la vue Jour chaque matin pour réunir rendez-vous et remises du jour.',
			},
		],
		darkHeading: ['Horaires hors ligne,', 'toujours rapides.'],
		darkBody:
			'Calendrier lit directement vos fichiers locaux, ce qui rend le passage d’un mois ou d’une journée à l’autre immédiat sans connexion.',
		darkFacts: [
			'Utilisable hors ligne en classe, en train ou en déplacement.',
			'Synchronisé entre appareils lorsque la synchro chiffrée est active.',
			'Exécuté en extension Wasmtime isolée.',
		],
		darkPart: 'calendar-day',
		faqs: [
			{
				question: 'Faut-il recopier les tâches pour les voir au calendrier ?',
				answer:
					'Non. Toute tâche dotée d’une échéance apparaît à la date correspondante dans Calendrier.',
			},
			{
				question: 'Le calendrier fonctionne-t-il sans Internet ?',
				answer:
					'Oui. Toutes les vues lisent et écrivent dans les fichiers locaux de l’espace.',
			},
			{
				question: 'Puis-je l’activer seulement dans certains dossiers ?',
				answer:
					'Oui. Le choix des extensions est propre à chaque espace de travail.',
			},
		],
		related: ['tasks', 'projects', 'orbs'],
	},
	ai: {
		slug: 'ai',
		name: 'Clavardage IA',
		shortSummary:
			'Gérez votre dossier Markdown avec plus de 300 fournisseurs, Ollama ou ChatGPT.',
		title: 'Clavardage IA local pour votre espace · Noura',
		description:
			'Comme chaque note, tâche et projet est en Markdown, l’IA gère votre second cerveau ou votre dossier d’entreprise avec plus de 300 fournisseurs, Ollama ou ChatGPT.',
		category: 'IA et voix',
		heading: ['Tout est en Markdown.', 'L’IA gère tout votre dossier.'],
		intro:
			'Les modèles d’IA lisent et écrivent naturellement le Markdown. Comme tout votre second cerveau ou espace d’entreprise vit en Markdown dans un seul dossier, l’IA peut créer et assigner des tâches, rédiger de la documentation, mettre à jour vos projets et enregistrer ce que vous voulez qu’elle retienne. Branchez vos clés pour plus de 300 fournisseurs, lancez Ollama en local ou connectez ChatGPT Plus ou Pro.',
		visual: {
			kind: 'screen',
			file: 'ai',
			alt: 'Clavardage IA dans Noura répondant sur les tâches à venir et créant une tâche',
		},
		pillars: [
			{
				title: 'Plus de 300 fournisseurs, Ollama ou ChatGPT',
				body: 'Collez une clé pour plus de 300 fournisseurs, dont OpenAI, Anthropic, Google Gemini, Groq, DeepSeek, xAI et Mistral, lancez Ollama en local ou choisissez Continuer avec ChatGPT (forfait Plus ou Pro). Chaque fournisseur liste ses modèles avec un interrupteur par modèle.',
			},
			{
				title: 'Clés dans le trousseau système',
				body: 'Vos clés API restent dans le trousseau du système d’exploitation, jamais dans les fichiers de l’espace, SQLite ou les instantanés.',
			},
			{
				title: 'Approbations Auto ou Ask',
				body: 'Les nouveaux clavardages démarrent en mode Auto : Noura demande avant de supprimer un fichier, de sortir du périmètre prévu ou d’agir sur un nouveau site. Activez Ask before the AI changes your workspace dans la page de l’extension IA pour confirmer chaque modification.',
			},
		],
		howHeading: [
			'Du Markdown dans un seul dossier,',
			'le contrôle entre vos mains.',
		],
		howIntro:
			'Chaque note, tâche, projet et conversation vit en Markdown dans le même dossier, donc l’IA lit votre vrai contexte et écrit des fichiers propres que vous pouvez relire et modifier.',
		steps: [
			{
				title: 'Connecter un fournisseur',
				body: 'Ouvrez Paramètres > Extensions > IA, choisissez votre fournisseur, Ollama ou ChatGPT, et enregistrez votre clé dans le trousseau système.',
			},
			{
				title: 'Gérer notes, tâches et documentation',
				body: 'Demandez à l’IA de créer et d’assigner des tâches après une réunion, de rédiger ou mettre à jour la documentation d’un projet, ou d’enregistrer ce qu’elle doit retenir pour la suite.',
			},
			{
				title: 'Choisir ce qui demande une approbation',
				body: 'Restez en mode Auto et approuvez seulement les appels qui le demandent, ou activez Ask pour confirmer chaque modification. Une approbation peut durer un appel, cette exécution, une heure ou la journée. L’historique des échanges reste en Markdown.',
			},
		],
		darkHeading: ['Fichiers Markdown simples.', 'Permissions claires.'],
		darkBody:
			'Notes, tâches, contexte enregistré et conversations s’enregistrent en Markdown dans votre dossier. Le serveur de synchronisation ne voit jamais le texte clair.',
		darkFacts: [
			'En clavardage, l’IA envoie ce qu’elle lit uniquement au fournisseur choisi.',
			'Vous pouvez éteindre l’extension IA dans n’importe quel espace.',
			'Les modèles Ollama gardent l’inférence sur votre ordinateur.',
			'La recherche web ne demande aucune clé et cite les sources de chaque réponse.',
		],
		darkPart: 'ai-chat',
		faqs: [
			{
				question: 'Quels fournisseurs d’IA sont pris en charge ?',
				answer:
					'Des clés pour plus de 300 fournisseurs, dont OpenAI, Anthropic, Google Gemini, Groq, DeepSeek, xAI, Mistral et Cohere, des modèles locaux avec Ollama, un serveur à l’adresse que vous choisissez, et Continuer avec ChatGPT (forfait Plus ou Pro).',
			},
			{
				question: 'Que peut gérer l’IA dans mon dossier d’espace ?',
				answer:
					'Comme vos notes, tâches, projets et données d’extensions sont en Markdown, l’IA peut lire votre dossier, créer et assigner des tâches, rédiger ou mettre à jour de la documentation et enregistrer ce qu’elle doit retenir. Vous pouvez aussi demander à un Orb de créer une nouvelle extension pour votre espace.',
			},
			{
				question: 'La recherche web demande-t-elle une clé API ?',
				answer:
					'Non. Noura cherche par le fournisseur choisi quand il offre la recherche, ou par un service sans clé sinon. Chaque réponse liste les sources utilisées, et vous pouvez éteindre la recherche web dans la page de l’extension IA.',
			},
			{
				question: 'Où sont stockées mes clés API ?',
				answer:
					'Dans le trousseau de votre système d’exploitation, jamais dans vos notes, SQLite ni les journaux.',
			},
			{
				question: 'L’IA peut-elle modifier des fichiers sans confirmation ?',
				answer:
					'Les nouveaux clavardages démarrent en mode Auto : les modifications dans le périmètre de la tâche s’exécutent, et Noura demande avant de supprimer, de sortir de ce périmètre ou d’agir sur un nouveau site. Activez Ask dans la page de l’extension IA (Paramètres > Extensions) pour confirmer chaque modification.',
			},
		],
		related: ['orbs', 'mcp', 'dictation'],
	},
	orbs: {
		slug: 'orbs',
		name: 'Orbs',
		shortSummary:
			'Agents par fichier pour vos routines, suivis de réunion et nouvelles extensions.',
		title: 'Orbs : agents IA sur fichiers · Noura',
		description:
			'Définissez des agents dans de simples fichiers. Lancez vos Orbs depuis l’accueil, selon un horaire ou après une réunion, ou personnalisez Noura en créant de nouvelles extensions.',
		category: 'IA et voix',
		heading: ['Des agents décrits', 'dans de simples fichiers.'],
		intro:
			'Un Orb est un agent d’IA écrit dans un simple fichier de l’espace. Lancez-le depuis l’accueil des Orbs avec une question, planifiez-le les matins de semaine à 8\u00a0h\u00a030 ou déclenchez-le après une réunion. En plus des routines récurrentes, les Orbs peuvent vous aider à personnaliser Noura en créant de nouvelles extensions pour votre espace. Chaque Orb appelle uniquement les outils listés dans son fichier.',
		visual: { kind: 'part', name: 'ai-chat' },
		pillars: [
			{
				title: 'Rangés comme fichiers',
				body: 'Chaque Orb réside dans votre dossier de travail, prêt à être relu, édité ou suivi dans Git.',
			},
			{
				title: 'Routines, déclencheurs et nouvelles extensions',
				body: 'Lancez un Orb depuis l’accueil avec une question, un bilan matinal des tâches en retard ou un suivi dès la fin d’une transcription. Vous pouvez aussi demander à un Orb de bâtir une nouvelle extension adaptée à votre espace.',
			},
			{
				title: 'Outils explicitement listés',
				body: 'Le fichier précise exactement quels outils cet Orb peut appeler, comme lire des notes, écrire des fichiers ou créer des tâches. Le mode Auto demande avant tout ce qui sort de son périmètre.',
			},
		],
		howHeading: ['Des agents lisibles', 'en quelques secondes.'],
		howIntro:
			'Noura garde chaque Orb dans votre dossier de travail plutôt que dans un tableau infonuagique caché, qu’il lance un bilan matinal ou crée une nouvelle extension.',
		steps: [
			{
				title: 'Rédiger le fichier Orb',
				body: 'Précisez l’objectif, l’horaire ou le déclencheur et les outils de travail autorisés.',
			},
			{
				title: 'Lancer depuis l’accueil, selon l’horaire ou l’événement',
				body: 'Lancez l’Orb depuis l’accueil des Orbs pour poser une question ou bâtir une extension sur mesure, à l’heure prévue ou à la fin d’une transcription.',
			},
			{
				title: 'Consulter le résultat',
				body: 'Relisez résumés générés, tâches ajoutées, fichiers d’extension et traces dans votre dossier Markdown. Undo run rétablit les fichiers qu’une exécution a modifiés.',
			},
		],
		codeTitle: 'Exemple de fichier Orb',
		code: `---
id: orb_01jd8x3k9q2m7v4c6b1n0p5r8t
type: orb
tools:
- tasks__list
- tasks__create
approval: auto
triggers:
- schedule 30 8 * * 1-5
- event transcription.finished
---
Turn meetings into follow-ups. When a transcription ends,
create a task for each commitment.`,
		darkHeading: ['Travail automatisé,', 'limites précises.'],
		darkBody:
			'Un Orb n’utilise que les outils déclarés dans son fichier et communique uniquement avec le fournisseur IA configuré sur votre poste.',
		darkFacts: [
			'Modifiez les outils autorisés ou désactivez un Orb à tout moment.',
			'Compatible avec vos clés API comme avec Ollama en local.',
			'Sert autant aux routines récurrentes qu’à personnaliser Noura avec de nouvelles extensions.',
		],
		faqs: [
			{
				question: 'Les Orbs demandent-ils une confirmation à chaque action ?',
				answer:
					'Seulement pour les appels conséquents. En mode Auto, les lectures et modifications dans le périmètre de l’Orb s’exécutent, et Noura demande avant de supprimer des fichiers, de sortir de ce périmètre ou d’agir d’abord sur un site. Passez l’Orb en mode Ask pour confirmer chaque changement.',
			},
			{
				question: 'Les Orbs peuvent-ils m’aider à personnaliser Noura ?',
				answer:
					'Oui. Comme tout ce qui dépasse les fichiers et l’éditeur Markdown fonctionne par extension, vous pouvez demander à un Orb de bâtir une nouvelle extension pour votre espace, par exemple un minuteur Pomodoro, un suivi personnalisé ou un outil interne d’entreprise.',
			},
			{
				question: 'Puis-je utiliser Ollama avec un Orb ?',
				answer:
					'Oui. Les Orbs utilisent le fournisseur d’IA configuré sur votre appareil, y compris Ollama.',
			},
			{
				question: 'Où sont conservés les Orbs ?',
				answer:
					'Ce sont des fichiers rangés dans votre dossier d’espace avec vos notes et tâches.',
			},
		],
		related: ['ai', 'transcription', 'tasks'],
	},
	dictation: {
		slug: 'dictation',
		name: 'Dictée locale',
		shortSummary: 'Reconnaissance vocale sur appareil dans Noura ou ailleurs.',
		title: 'Dictée vocale locale sur votre poste · Noura',
		description:
			'Dictez notes et messages sur macOS, Windows et Linux avec des modèles vocaux exécutés directement sur votre ordinateur.',
		category: 'IA et voix',
		heading: ['Dictez vite.', 'Gardez la voix sur votre appareil.'],
		intro:
			'Activez l’extension Dictée pour télécharger des modèles vocaux sur votre ordinateur. Dictez directement dans Noura ou collez le texte dicté dans n’importe quelle autre application.',
		visual: { kind: 'part', name: 'plugins' },
		pillars: [
			{
				title: 'Modèles vocaux locaux',
				body: 'La reconnaissance vocale tourne dans le moteur natif de Noura à l’aide de modèles stockés sur votre machine.',
			},
			{
				title: 'Collage dans vos autres logiciels',
				body: 'Dictez dans vos notes Noura ou envoyez le texte reconnu vers vos courriels, messageries et éditeurs.',
			},
			{
				title: 'Réglages propres à l’appareil',
				body: 'Le choix du microphone et des modèles reste dans les données locales de votre appareil sans encombrer l’espace.',
			},
		],
		howHeading: ['Parlez naturellement,', 'obtenez un texte propre.'],
		howIntro:
			'Le traitement vocal vit dans le noyau de l’application pour rester réactif et confidentiel.',
		steps: [
			{
				title: 'Activer Dictée dans Extensions',
				body: 'Ouvrez Paramètres > Extensions et activez Dictée.',
			},
			{
				title: 'Télécharger un modèle vocal',
				body: 'Choisissez un modèle adapté à votre ordinateur ; Noura le conserve en local.',
			},
			{
				title: 'Dicter dans Noura ou ailleurs',
				body: 'Déclenchez la dictée, parlez et voyez le texte s’inscrire dans votre note ou l’application active.',
			},
		],
		darkHeading: ['Votre voix ne passe', 'par aucun de nos serveurs.'],
		darkBody:
			'L’audio du microphone reste sur votre ordinateur. Dictée n’envoie aucun enregistrement vers notre nuage et ne demande aucun compte.',
		darkFacts: [
			'Fonctionne hors ligne une fois le modèle téléchargé.',
			'Les préférences audio restent hors des dossiers synchronisés.',
			'Extension WebAssembly servie par le noyau vocal natif.',
		],
		faqs: [
			{
				question: 'La dictée nécessite-t-elle Internet ?',
				answer:
					'Uniquement pour télécharger un modèle au départ. Ensuite, elle fonctionne hors ligne sur votre appareil.',
			},
			{
				question: 'Puis-je coller le texte dicté hors de Noura ?',
				answer:
					'Oui. Le moteur vocal permet de coller le texte reconnu dans vos autres applications.',
			},
			{
				question: 'Les modèles vocaux occupent-ils mon quota de synchro ?',
				answer:
					'Non. Les modèles et préférences audio restent dans le dossier d’application de votre ordinateur.',
			},
		],
		related: ['transcription', 'notes', 'ai'],
	},
	transcription: {
		slug: 'transcription',
		name: 'Transcription',
		shortSummary: 'Capture du micro et de l’audio système avec modèles locaux.',
		title: 'Transcription locale de réunions · Noura',
		description:
			'Enregistrez microphone et audio système sur votre ordinateur et transcrivez réunions ou cours en Markdown sur appareil.',
		category: 'IA et voix',
		heading: ['Transcrivez appels et cours', 'sur votre ordinateur.'],
		intro:
			'Activez Transcription pour capter à la fois votre microphone et l’audio système pendant vos appels, entrevues ou cours. Des modèles locaux transforment l’audio en transcriptions Markdown dans votre espace.',
		visual: { kind: 'part', name: 'plugins' },
		pillars: [
			{
				title: 'Microphone et audio système',
				body: 'Captez les deux côtés d’une rencontre ou d’un cours depuis votre ordinateur, sans inviter de robot externe.',
			},
			{
				title: 'Traitement sur appareil',
				body: 'L’audio est traité sur votre machine par les modèles vocaux téléchargés dans le noyau natif.',
			},
			{
				title: 'Prêt pour les Orbs et tâches',
				body: 'Déclenchez un Orb en fin de réunion pour extraire le résumé et créer les tâches de suivi dans votre espace.',
			},
		],
		howHeading: ['Aucun robot intrusif.', 'Des notes Markdown nettes.'],
		howIntro:
			'Enregistrez cours ou appels d’équipe en silence et transformez vos transcriptions en actions.',
		steps: [
			{
				title: 'Activer Transcription dans Extensions',
				body: 'Activez Transcription dans Paramètres > Extensions et choisissez un modèle local.',
			},
			{
				title: 'Capter micro et audio système',
				body: 'Démarrez une séance depuis le panneau Transcription au début de votre appel ou cours.',
			},
			{
				title: 'Relire ou résumer avec un Orb',
				body: 'Parcourez la transcription Markdown, reliez des tâches ou laissez un Orb synthétiser les prochaines étapes.',
			},
		],
		darkHeading: ['Vos enregistrements restent', 'sur votre machine.'],
		darkBody:
			'Transcription capte l’audio localement et écrit le texte Markdown dans votre dossier sans envoyer d’audio brut vers des robots tiers.',
		darkFacts: [
			'Utile pour les cours en personne, appels vidéo et entrevues.',
			'Aucun robot ne rejoint vos réunions clients ou d’équipe.',
			'Se combine avec votre fournisseur IA ou Ollama pour les résumés.',
		],
		faqs: [
			{
				question: 'Un robot rejoint-il mes appels Zoom ou Meet ?',
				answer:
					'Non. Noura capte votre microphone et l’audio système localement sur votre ordinateur.',
			},
			{
				question: 'La transcription fonctionne-t-elle hors ligne ?',
				answer:
					'Oui. Une fois le modèle vocal téléchargé, le traitement se fait localement sans Internet.',
			},
			{
				question:
					'Un Orb peut-il résumer une réunion dès l’arrêt de l’enregistrement ?',
				answer:
					'Oui. Configurez un Orb déclenché à la fin des réunions avec les outils voulus.',
			},
		],
		related: ['dictation', 'orbs', 'notes'],
	},
	plugins: {
		slug: 'plugins',
		name: 'Extensions Wasm',
		shortSummary:
			'Extensions Wasm sur Markdown en TypeScript, Rust ou créées avec un Orb.',
		title: 'Extensions WebAssembly (TS et Rust) · Noura',
		description:
			'Tout ce qui dépasse vos fichiers et l’éditeur Markdown est une extension. Partez des six extensions intégrées et ajoutez Pomodoro, clavardage, appels ou outils internes en Markdown.',
		category: 'Plateforme',
		heading: [
			'Tout est une extension.',
			'Six au départ, le reste selon vos besoins.',
		],
		intro:
			'Vos fichiers et l’éditeur Markdown forment un noyau Rust léger. Tout le reste est une extension WebAssembly qui stocke ses données en Markdown dans le même dossier. Tâches, Projets, Calendrier, IA, Dictée et Transcription sont inclus au départ. Ajoutez des minuteurs Pomodoro, un clavardage d’équipe, des appels ou des outils internes grâce aux extensions de la communauté, à votre code TypeScript ou Rust, ou à un Orb.',
		visual: { kind: 'part', name: 'plugins' },
		pillars: [
			{
				title: 'Six extensions intégrées au départ',
				body: 'Tâches, Projets, Calendrier, IA, Dictée et Transcription s’activent dossier par dossier. Désactiver une extension masque son écran et laisse ses fichiers Markdown intacts.',
			},
			{
				title: 'Une application qui grandit avec votre dossier',
				body: 'Chaque extension lit et écrit en Markdown dans votre espace et expose ses outils à votre IA selon vos permissions. Ajoutez des minuteurs Pomodoro, un clavardage d’équipe, des appels ou des outils d’entreprise sans disperser vos données dans plusieurs logiciels.',
			},
			{
				title: 'Créées par vous, la communauté ou un Orb',
				body: 'Les extensions intégrées et personnalisées partagent la même interface WIT dans Wasmtime. Écrivez les vôtres en TypeScript ou Rust, installez-les depuis un dossier ou GitHub, ou demandez à un Orb d’en bâtir une.',
			},
		],
		howHeading: ['Un seul kit d’interface', 'intégré à l’application.'],
		howIntro:
			'Les extensions affichent de vraies vues egui via un kit typé plutôt que des cadres web lourds, et chacune enregistre ses données durables en Markdown.',
		steps: [
			{
				title: 'Activer les six modules intégrés',
				body: 'Allumez ou éteignez Tâches, Projets, Calendrier, IA, Dictée et Transcription espace par espace dans Paramètres > Extensions.',
			},
			{
				title: 'Installer des extensions communautaires ou internes',
				body: 'Installez des extensions WebAssembly depuis un dossier ou GitHub pour ajouter des minuteurs Pomodoro, un clavardage d’équipe ou des appels, en vérifiant chaque permission demandée.',
			},
			{
				title: 'Écrire vos composants ou demander à un Orb',
				body: 'Créez des vues et outils IA en TypeScript ou Rust (testés avec kit-host), ou demandez à un Orb d’aider à bâtir une nouvelle extension pour votre dossier.',
			},
		],
		codeTitle: 'Démarrer avec le modèle TypeScript',
		code: `npx @noura/create-plugin mon-extension
cd mon-extension
npm run build`,
		darkHeading: ['Les extensions écrivent', 'en fichiers Markdown.'],
		darkBody:
			'Par architecture, chaque extension enregistre ses données durables en Markdown dans votre dossier via des API vérifiées. Aucune extension ne tient de table privée ni n’accède à vos secrets, si bien que vos données restent lisibles dans tout éditeur et prêtes pour votre IA.',
		darkFacts: [
			'Les clés secrètes restent dans le trousseau système, hors d’atteinte des extensions.',
			'Chaque chemin traversant la frontière d’extension est validé.',
			'Code source et spécifications WIT ouverts sous licence MIT.',
		],
		faqs: [
			{
				question: 'Quels types d’extensions peut-on ajouter à Noura ?',
				answer:
					'Tout ce qui a sa place dans un dossier de travail. Noura livre Tâches, Projets, Calendrier, IA, Dictée et Transcription, et la même interface d’extension permet d’ajouter des minuteurs Pomodoro, un clavardage d’équipe, des appels ou des outils internes stockés en Markdown. Installez des extensions de la communauté, codez les vôtres ou demandez à un Orb d’en bâtir une.',
			},
			{
				question: 'Avec quels langages écrire une extension Noura ?',
				answer:
					'Rust (via plugin-sdk) et TypeScript (via sdk/typescript avec la chaîne jco).',
			},
			{
				question: 'Une extension peut-elle lire mes clés API ?',
				answer:
					'Non. Les identifiants demeurent dans le trousseau du système et ne sont jamais transmis aux extensions.',
			},
			{
				question: 'Que deviennent les fichiers si je désactive une extension ?',
				answer:
					'Son interface disparaît dans cet espace et ses fichiers Markdown restent intacts sur le disque.',
			},
		],
		related: ['mcp', 'orbs', 'sync'],
	},
	mcp: {
		slug: 'mcp',
		name: 'Serveur MCP',
		shortSummary: 'Ouvrez notes et tâches à vos outils IA externes.',
		title: 'Serveur MCP intégré pour outils IA · Noura',
		description:
			'Connectez Claude Desktop, Cursor ou d’autres outils MCP à votre dossier Noura local via les mêmes services Rust que l’application.',
		category: 'Plateforme',
		heading: ['Connectez vos outils IA', 'via MCP.'],
		intro:
			'Copiez la configuration MCP depuis les paramètres de Noura pour laisser des assistants de bureau et agents de code lire et modifier notes et tâches via le même noyau Rust que l’application.',
		visual: { kind: 'part', name: 'mcp' },
		pillars: [
			{
				title: 'Noyau Rust partagé',
				body: 'mcp-server appelle directement local-core sans dupliquer la logique métier, gardant validation et écritures atomiques identiques.',
			},
			{
				title: 'Mise à jour en direct',
				body: 'Les changements effectués par un client MCP s’écrivent dans vos fichiers Markdown et se rechargent dans l’application.',
			},
			{
				title: 'Avertissement de confiance clair',
				body: 'Noura ne demande pas de confirmation à chaque appel MCP : branchez uniquement des outils en qui vous avez confiance.',
			},
		],
		howHeading: ['Copiez une fois.', 'Lisez et éditez en local.'],
		howIntro:
			'Offrez à vos agents de code un accès structuré à vos notes et tâches sans exporter votre dossier vers un nuage tiers.',
		steps: [
			{
				title: 'Ouvrir les paramètres MCP dans Noura',
				body: 'Copiez la commande serveur et les arguments prêts à l’emploi depuis Paramètres.',
			},
			{
				title: 'Coller dans votre client MCP',
				body: 'Ajoutez la configuration dans Claude Desktop, Cursor ou tout client compatible MCP.',
			},
			{
				title: 'Agir sur notes et tâches',
				body: 'Laissez votre assistant lire des spécifications, lister vos tâches et inscrire des mises à jour dans vos fichiers Markdown.',
			},
		],
		codeTitle: 'À copier depuis les paramètres de Noura',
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
			'Qu’une modification vienne de l’éditeur, d’un Orb ou d’un client MCP externe, local-core valide les chemins et écrit durablement sur disque.',
		darkFacts: [
			'Aucune base infonuagique requise pour exposer le contexte aux agents.',
			'Validation contre la traversée de chemins et liens symboliques.',
			'Échappement des requêtes plein texte dans SQLite.',
		],
		faqs: [
			{
				question: 'Noura demande-t-il une approbation à chaque appel MCP ?',
				answer:
					'Non. Les outils MCP agissent sans confirmation par appel, donc connectez seulement des outils de confiance.',
			},
			{
				question: 'Le serveur MCP exige-t-il la synchronisation hébergée ?',
				answer:
					'Non. Il travaille directement sur votre dossier local sur disque.',
			},
			{
				question: 'Comment l’application suit-elle les écritures MCP ?',
				answer:
					'Les écritures passent par les services partagés et la surveillance disque pour rafraîchir l’interface aussitôt.',
			},
		],
		related: ['plugins', 'ai', 'files'],
	},
	sync: {
		slug: 'sync',
		name: 'Synchro chiffrée',
		shortSummary: 'Synchro à connaissance nulle ou serveur MIT auto-hébergé.',
		title: 'Synchronisation chiffrée et auto-hébergement · Noura',
		description:
			'Synchronisez vos espaces sur macOS, Windows et Linux avec chiffrement de bout en bout jusqu’à 20 membres, ou auto-hébergez le serveur MIT.',
		category: 'Plateforme',
		heading: ['Chiffrée de bout en bout.', 'Hébergée ou chez vous.'],
		intro:
			'Les espaces locaux fonctionnent sans compte. Lorsque vous voulez retrouver vos dossiers sur tous vos ordinateurs ou inviter jusqu’à 20 personnes, activez la synchronisation chiffrée ou hébergez le serveur libre vous-même.',
		visual: {
			kind: 'screen',
			file: 'files',
			alt: 'Espace de travail Noura synchronisé entre appareils avec chiffrement de bout en bout',
		},
		pillars: [
			{
				title: 'Chiffrement avant l’envoi',
				body: 'Vos appareils chiffrent chaque fichier avant qu’il quitte votre poste. Les clés restent sur les appareils des membres.',
			},
			{
				title: 'Gratuit, Standard et Plus',
				body: 'Démarrez gratuitement avec 1 espace, 100\u00a0Mo, appareils illimités et 4 membres. Passez à Standard (4\u00a0$ US/mois annuel) ou Plus (8\u00a0$ US/mois annuel) au besoin.',
			},
			{
				title: 'Auto-hébergement MIT',
				body: 'Déployez sync-server sur votre propre infrastructure avec SQLite ou PostgreSQL sous licence MIT.',
			},
		],
		howHeading: ['Choisissez la synchro hébergée', 'ou votre propre serveur.'],
		howIntro:
			'Les fonctions locales ne dépendent jamais de nos serveurs. La synchronisation reste facultative.',
		steps: [
			{
				title: 'Partir d’un espace local',
				body: 'Travaillez hors ligne aussi longtemps que vous le souhaitez sans créer de compte.',
			},
			{
				title: 'Activer la synchro pour un dossier',
				body: 'Connectez-vous avec clé d’accès ou courriel pour synchroniser 1 espace gratuitement (100\u00a0Mo, 4 membres), ou passez jusqu’à 100\u00a0Go et 20 membres.',
			},
			{
				title: 'Ou déployer sync-server chez vous',
				body: 'Hébergez le serveur libre sous licence MIT sur votre propre matériel sans limite de forfait.',
			},
		],
		codeTitle: 'Auto-héberger le serveur MIT',
		code: `git clone https://github.com/lobbystack/noura.git
cd noura
cargo run -p sync-server -- --help`,
		darkHeading: ['Le texte clair reste', 'hors de nos serveurs.'],
		darkBody:
			'Le serveur de synchronisation conserve uniquement des données chiffrées et les métadonnées de routage nécessaires aux appareils, comme les tailles et la liste des membres.',
		darkFacts: [
			'Standard : 4\u00a0$ US/mois annuel (5\u00a0$ mensuel), 1 espace, 1\u00a0Go, 20 membres.',
			'Plus : 8\u00a0$ US/mois annuel (10\u00a0$ mensuel), 10 espaces, 10\u00a0Go (ou 100\u00a0Go à 16\u00a0$ US/mois annuel), fichiers jusqu’à 200\u00a0Mo, 20 membres.',
			'Remboursement intégral sous 14 jours et résiliation immédiate au Québec.',
		],
		faqs: [
			{
				question: 'Votre équipe peut-elle lire mon espace synchronisé ?',
				answer:
					'Non. Chaque fichier est chiffré sur vos appareils avant l’envoi et les clés ne quittent pas les appareils des membres.',
			},
			{
				question: 'Les index SQLite locaux sont-ils synchronisés ?',
				answer:
					'Non. Les index SQLite ne sont jamais synchronisés ; chaque appareil reconstruit son index depuis les fichiers.',
			},
			{
				question:
					'Puis-je passer de la synchro hébergée à l’auto-hébergement ?',
				answer:
					'Oui. Votre espace demeure un simple dossier de fichiers Markdown sur votre ordinateur.',
			},
		],
		related: ['files', 'notes', 'plugins'],
	},
};

const es: Record<ProductSlug, ProductDetailData> = {
	notes: {
		slug: 'notes',
		name: 'Notas Markdown',
		shortSummary:
			'Archivos .md planos que conservan sus enlaces al moverse o renombrarse.',
		title: 'Editor local de notas Markdown · Noura',
		description:
			'Escribe notas Markdown en una carpeta que te pertenece. Edita en Noura o en cualquier editor de texto con enlaces estables ante movimientos y renombrados.',
		category: 'Espacio de trabajo',
		heading: ['Notas Markdown', 'que conservas para siempre.'],
		intro:
			'Escribe borradores, minutas e investigación en un editor limpio y rápido. Cada nota se guarda como un archivo Markdown estándar directamente en tu disco.',
		visual: {
			kind: 'screen',
			file: 'files',
			alt: 'Noura mostrando una nota Markdown abierta junto al árbol de carpetas del espacio',
		},
		pillars: [
			{
				title: 'Archivos Markdown planos',
				body: 'Las notas se guardan como archivos .md legibles en tu carpeta. Ábrelas o respáldalas con cualquier editor de texto, Git, iCloud o Dropbox.',
			},
			{
				title: 'Enlaces que sobreviven a movimientos',
				body: 'Mueve o renombra una nota desde Noura o desde Finder. Los enlaces desde tus tareas y tableros de proyecto siguen conectados.',
			},
			{
				title: 'Guardado primero en disco',
				body: 'Noura escribe cada edición directamente en tu carpeta antes de marcarla como guardada, manteniendo tus archivos al día fuera de la aplicación.',
			},
		],
		howHeading: ['Hecho para leer,', 'escribir y durar.'],
		howIntro:
			'El formato se aparta mientras escribes y puedes revisar el archivo exacto en tu disco cuando quieras.',
		steps: [
			{
				title: 'Crea o abre cualquier nota',
				body: 'Elige una carpeta en tu equipo o empieza un espacio nuevo. Cada nota se abre en su propia pestaña.',
			},
			{
				title: 'Conecta el trabajo con tus notas',
				body: 'Convierte preguntas abiertas de una reunión en tareas o vincúlalas a un proyecto sin salir del documento.',
			},
			{
				title: 'Edita también fuera de Noura',
				body: 'Modifica archivos con scripts, Git u otra aplicación. Noura recarga los cambios del disco y te pide revisar ediciones que se solapen.',
			},
		],
		darkHeading: ['Tus notas siguen siendo legibles', 'sin Noura.'],
		darkBody:
			'Tu espacio es una carpeta normal de archivos Markdown. Respáldala con Time Machine, rsync o Git y abre cualquier nota dentro de diez años.',
		darkFacts: [
			'Funciona sin conexión en macOS, Windows y Linux sin cuenta.',
			'Una nota sin cambios queda idéntica byte a byte al abrirla y cerrarla.',
			'Compatible con sincronización cifrada de extremo a extremo o almacenamiento solo local.',
		],
		darkPart: 'file-tree',
		faqs: [
			{
				question: '¿Noura encierra las notas en una base de datos propietaria?',
				answer:
					'No. Cada nota vive como un archivo Markdown normal dentro de la carpeta que elijas.',
			},
			{
				question: '¿Qué pasa si renombro una nota fuera de Noura?',
				answer:
					'Noura detecta el cambio de nombre en el disco y mantiene intactos los enlaces en tus tareas y proyectos.',
			},
			{
				question: '¿Puedo ver PDF o imágenes junto a una nota?',
				answer:
					'Sí. Abre PDF e imágenes en pestañas junto a tu editor Markdown dentro de la misma ventana.',
			},
		],
		related: ['files', 'search', 'tasks'],
	},
	files: {
		slug: 'files',
		name: 'Archivos y PDF',
		shortSummary: 'Abre PDF e imágenes junto a tus notas Markdown en una carpeta.',
		title: 'Archivos locales, carpetas y visor PDF · Noura',
		description:
			'Guarda notas, PDF e imágenes en una carpeta normal en tu equipo con lectura por pestañas y edición externa segura.',
		category: 'Espacio de trabajo',
		heading: ['Una carpeta en tu disco.', 'PDF y notas lado a lado.'],
		intro:
			'Un espacio de Noura es una carpeta normal en tu equipo. Lee PDF e imágenes en pestañas junto a tus notas mientras otras herramientas trabajan en el mismo directorio.',
		visual: { kind: 'part', name: 'file-tree' },
		pillars: [
			{
				title: 'Pestañas de PDF e imágenes lado a lado',
				body: 'Abre artículos, programas de estudio, facturas y capturas en la misma barra de pestañas que tus archivos Markdown.',
			},
			{
				title: 'Funciona con cualquier app externa',
				body: 'Edita, mueve o añade archivos desde Finder, el Explorador o Git. Noura vigila la carpeta, actualiza la vista y señala ediciones simultáneas.',
			},
			{
				title: 'Todo queda dentro de tu carpeta',
				body: 'Todas las acciones del espacio permanecen acotadas de forma segura dentro de la carpeta que elegiste.',
			},
		],
		howHeading: ['Estructura transparente', 'desde el primer archivo.'],
		howIntro:
			'Explora tu carpeta en cualquier gestor de archivos. Todo vive en subcarpetas normales, sin archivos ocultos ni contenedores propietarios.',
		steps: [
			{
				title: 'Elige cualquier carpeta',
				body: 'Apunta Noura a una carpeta nueva o existente en tu disco y empieza a organizarte al instante.',
			},
			{
				title: 'Abre referencias junto a borradores',
				body: 'Mantén un PDF abierto en una pestaña y escribe tu resumen en la siguiente sin cambiar de ventana.',
			},
			{
				title: 'Revisa cambios simultáneos con seguridad',
				body: 'Si otro programa modifica un archivo abierto en el disco, Noura compara versiones para evitar sobrescrituras silenciosas.',
			},
		],
		codeTitle: 'Ejemplo de estructura en disco',
		code: `mi-espacio/
├── notas/
│   └── relanzamiento-web.md
├── docs/
│   └── temario.pdf
└── tareas/`,
		darkHeading: ['Archivos normales.', 'Sin ataduras.'],
		darkBody:
			'Tu carpeta guarda la fuente real de tus datos: notas Markdown planas junto a archivos PDF e imágenes estándar que puedes llevar a cualquier parte.',
		darkFacts: [
			'Legibles en cualquier editor de texto o gestor de archivos en cualquier sistema.',
			'Mover o renombrar archivos conserva los enlaces entre notas y tareas.',
			'Compatible con copias de seguridad mediante Time Machine, rsync o Git.',
		],
		faqs: [
			{
				question: '¿Noura convierte mis PDF o saca archivos de mi carpeta?',
				answer:
					'No. Tus PDF, imágenes y notas permanecen exactamente donde los pusiste dentro de tu carpeta.',
			},
			{
				question: '¿Puedo guardar PDF grandes en un espacio sincronizado?',
				answer:
					'Los planes Gratis y Estándar admiten archivos de hasta 5 MB, y Plus admite archivos individuales de hasta 200 MB.',
			},
			{
				question: '¿Qué pasa si edito un archivo en otra app mientras Noura está abierto?',
				answer:
					'Noura vigila los cambios en el disco y recarga de inmediato las pestañas sin cambios locales, o te pide revisar cuando ambos editores modificaron el archivo.',
			},
		],
		related: ['notes', 'search', 'sync'],
	},
	search: {
		slug: 'search',
		name: 'Búsqueda de texto completo',
		shortSummary:
			'Paleta instantánea para nombres de archivo, notas y tareas.',
		title: 'Búsqueda local de texto completo · Noura',
		description:
			'Busca nombres de archivo, notas Markdown, tareas, tableros de proyecto y transcripciones en milisegundos sin conexión desde la paleta de comandos.',
		category: 'Espacio de trabajo',
		heading: ['Encuentra cualquier archivo o línea', 'en milisegundos.'],
		intro:
			'Escribe una palabra en la paleta de comandos para ver los archivos que coinciden junto a cada nota, tarea y proyecto donde aparece, al instante y sin conexión.',
		visual: { kind: 'part', name: 'palette' },
		pillars: [
			{
				title: 'Nombres y texto completo',
				body: 'Encuentra títulos de archivo, rutas de carpeta, párrafos de notas, descripciones de tareas y resúmenes de proyectos en una sola lista.',
			},
			{
				title: 'Corre sin conexión en tu equipo',
				body: 'La búsqueda se ejecuta en tu propio equipo sin peticiones a internet ni esperas de indexación en la nube.',
			},
			{
				title: 'Al día con ediciones externas',
				body: 'Añade o edita archivos fuera de Noura y la búsqueda recoge los cambios automáticamente.',
			},
		],
		howHeading: ['Resultados inmediatos,', 'sin ataduras.'],
		howIntro:
			'Buscar rápido no exige encerrar tu trabajo en una base de datos remota.',
		steps: [
			{
				title: 'Abre la paleta',
				body: 'Lanza la búsqueda desde cualquier parte de la aplicación para saltar entre notas, tareas y proyectos.',
			},
			{
				title: 'Filtra por nombre o contenido',
				body: 'Los resultados muestran primero los archivos que coinciden y luego cada nota o tarea con tus términos.',
			},
			{
				title: 'Detecta ediciones externas',
				body: 'Los archivos añadidos o editados fuera de Noura aparecen en la búsqueda al instante.',
			},
		],
		darkHeading: ['La búsqueda se queda', 'en tu equipo.'],
		darkBody:
			'La sincronización alojada nunca indexa tus archivos en nuestros servidores. Cada búsqueda permanece privada en tu propio equipo.',
		darkFacts: [
			'Cero llamadas a servidores para buscar texto completo.',
			'Maneja signos de puntuación y palabras parciales con precisión.',
			'Se actualiza de inmediato tras mover archivos o cambiar de rama en Git.',
		],
		faqs: [
			{
				question: '¿Noura envía mis archivos a un servidor de búsqueda?',
				answer:
					'No. Toda la indexación y las consultas se quedan de forma privada en tu equipo.',
			},
			{
				question: '¿La búsqueda funciona sin conexión?',
				answer:
					'Sí. La búsqueda de texto completo funciona completamente sin internet en macOS, Windows y Linux.',
			},
			{
				question: '¿También puedo buscar dentro de tareas y proyectos?',
				answer:
					'Sí. Una sola búsqueda recorre el texto de notas, nombres de archivo, tareas y proyectos en todo el espacio.',
			},
		],
		related: ['notes', 'files', 'tasks'],
	},
	tasks: {
		slug: 'tasks',
		name: 'Tareas y bandeja',
		shortSummary:
			'Prioridades, fechas límite y enlaces a la nota de origen en Markdown.',
		title: 'Plugin de tareas y bandeja en Markdown · Noura',
		description:
			'Captura tareas en una bandeja de entrada, define prioridades y fechas límite, y enlaza entregables a tus notas. Cada tarea es un archivo Markdown legible.',
		category: 'Planificación',
		heading: ['Tareas ligadas a tus notas.', 'Guardadas en Markdown.'],
		intro:
			'Captura pendientes en una bandeja de entrada, asigna prioridades y fechas límite, y vincula cada tarea con la minuta o el documento de proyecto donde nació. Cada tarea es su propio archivo en el disco.',
		visual: {
			kind: 'screen',
			file: 'tasks',
			alt: 'Vista de Tareas en Noura agrupando tareas por fecha límite junto al panel de detalles',
		},
		pillars: [
			{
				title: 'De la bandeja al trabajo programado',
				body: 'Anota pendientes rápidos en la bandeja y luego asigna fechas límite, prioridades y proyecto cuando planifiques tu semana.',
			},
			{
				title: 'Enlaces a la nota de origen',
				body: 'Salta directo desde una tarea a la nota Markdown donde se tomó la decisión.',
			},
			{
				title: 'Detalles en panel lateral',
				body: 'Revisa y edita descripciones, fechas y responsables en un panel dividido sin perder de vista la lista.',
			},
		],
		howHeading: ['Convierte tus notas en', 'pasos concretos.'],
		howIntro:
			'Tareas viene como plugin integrado. Actívalo en los espacios que requieran seguimiento y mantenlo apagado en carpetas solo de archivo.',
		steps: [
			{
				title: 'Activa Tareas en Settings > Plugins',
				body: 'Enciende Tareas para un espacio. Si lo desactivas después, oculta la interfaz y deja intactos todos los archivos de tareas.',
			},
			{
				title: 'Captura a mano o con IA',
				body: 'Añade tareas tú mismo, pide al chat de IA extraer pendientes de una nota o deja que un Orb cree seguimientos.',
			},
			{
				title: 'Sigue el avance por fecha o proyecto',
				body: 'Agrupa tareas por vencimiento en la vista de Tareas o revísalas directo en el Calendario.',
			},
		],
		darkHeading: ['Cada tarea es un archivo', 'que puedes leer.'],
		darkBody:
			'Sin tablas ocultas. Cada tarea guarda su estado, prioridad y fecha límite dentro de un archivo Markdown legible.',
		darkFacts: [
			'Activa o desactiva Tareas por espacio sin perder datos.',
			'Las tareas con fecha aparecen automáticamente en el plugin Calendario.',
			'Accesible para asistentes de IA de confianza por MCP o chat de IA.',
		],
		darkPart: 'task-rows',
		faqs: [
			{
				question: '¿Las tareas funcionan si desactivo el plugin Proyectos?',
				answer:
					'Sí. Tareas, Proyectos y Calendario son plugins independientes que se integran cuando los activas juntos.',
			},
			{
				question: '¿Dónde se guardan las tareas?',
				answer:
					'Cada tarea se guarda como un archivo Markdown legible dentro de la carpeta de tu espacio.',
			},
			{
				question: '¿Puedo desactivar Tareas en mi diario personal?',
				answer:
					'Sí. Abre Settings > Plugins en ese espacio y apaga Tareas.',
			},
		],
		related: ['projects', 'calendar', 'ai'],
	},
	projects: {
		slug: 'projects',
		name: 'Tableros de proyecto',
		shortSummary: 'Agrupa entregables y sigue el avance sobre tus archivos.',
		title: 'Plugin local de tableros de proyecto · Noura',
		description:
			'Organiza tareas, notas e hitos en tableros de proyecto dentro de tu espacio Markdown local, con control de plugins por carpeta.',
		category: 'Planificación',
		heading: ['Tableros de proyecto', 'sobre archivos planos.'],
		intro:
			'Agrupa tareas relacionadas, sigue cada etapa desde el arranque hasta el lanzamiento y mantén los documentos junto a los entregables. Activa el plugin Proyectos en espacios donde equipos o semestres llevan trabajo por etapas.',
		visual: {
			kind: 'screen',
			file: 'tasks',
			alt: 'Tablero de proyecto y lista de tareas agrupadas en Noura',
		},
		pillars: [
			{
				title: 'Tableros sin duplicación',
				body: 'Proyectos organiza tus archivos de tareas existentes en lugar de copiarlos a una base de datos aparte.',
			},
			{
				title: 'Notas junto a los entregables',
				body: 'Mantén especificaciones, minutas y tareas activas dentro de una misma carpeta.',
			},
			{
				title: 'Vistas divididas ágiles',
				body: 'Revisa columnas del tablero, listas agrupadas y detalles de tareas en una sola ventana de escritorio.',
			},
		],
		howHeading: ['Del documento inicial', 'al entregable listo.'],
		howIntro:
			'Proyectos conecta tus notas Markdown y tareas individuales en una sola vista ordenada.',
		steps: [
			{
				title: 'Activa Proyectos por espacio',
				body: 'Enciende Proyectos junto a Tareas en Settings > Plugins para carpetas de equipo o estudio.',
			},
			{
				title: 'Crea un archivo de proyecto',
				body: 'Define alcance, fechas objetivo y estado en el archivo Markdown del proyecto.',
			},
			{
				title: 'Sigue y actualiza tareas',
				body: 'Mueve tareas entre etapas o abre una tarea en el panel lateral para cambiar fechas límite y notas.',
			},
		],
		darkHeading: ['Avance compartido,', 'velocidad local.'],
		darkBody:
			'Cada cambio en un tablero se guarda primero en tu disco. Comparte la carpeta hasta con 20 personas mediante sincronización cifrada de extremo a extremo.',
		darkFacts: [
			'Los planes Estándar y Plus admiten hasta 20 miembros por espacio.',
			'El plan Gratis admite 1 espacio y hasta 4 miembros.',
			'Plus ofrece hasta 10 espacios sincronizados para separar clientes o áreas.',
		],
		faqs: [
			{
				question: '¿Desactivar Proyectos borra mis tareas?',
				answer:
					'No. Ocultar el plugin Proyectos deja intactos todos los archivos Markdown de proyectos y tareas en tu disco.',
			},
			{
				question: '¿El chat de IA o MCP pueden actualizar tareas de proyecto?',
				answer:
					'Sí. Tanto el chat de IA integrado (con controles de aprobación) como herramientas MCP externas pueden crear y actualizar tareas.',
			},
			{
				question: '¿Una empresa pequeña puede separar proyectos por espacio?',
				answer:
					'Sí. Los espacios locales no tienen límite y la sincronización Plus incluye hasta 10 espacios sincronizados.',
			},
		],
		related: ['tasks', 'calendar', 'sync'],
	},
	calendar: {
		slug: 'calendar',
		name: 'Calendario',
		shortSummary:
			'Vistas de mes, semana y día que reúnen eventos y tareas con vencimiento.',
		title: 'Plugin de calendario y fechas límite sin conexión · Noura',
		description:
			'Consulta eventos programados y vencimientos de tareas juntos en vistas de mes, semana y día dentro de un espacio de escritorio sin conexión.',
		category: 'Planificación',
		heading: ['Eventos y vencimientos', 'en un mismo calendario.'],
		intro:
			'Cambia entre vistas de mes, semana y día para organizar tu agenda en torno a reuniones y entregas próximas. Todo funciona sin conexión en macOS, Windows y Linux.',
		visual: {
			kind: 'screen',
			file: 'calendar',
			alt: 'Vista mensual del calendario de Noura mostrando eventos y tareas en su fecha límite',
		},
		pillars: [
			{
				title: 'Vistas de mes, semana y día',
				body: 'Aleja la vista para ver semanas de exámenes o lanzamientos en el mes, o acércate a un solo día.',
			},
			{
				title: 'Tareas en su fecha límite',
				body: 'Cuando Tareas y Calendario están activos, las tareas con fecha aparecen automáticamente el día que vencen.',
			},
			{
				title: 'Activación por espacio',
				body: 'Enciende Calendario para planificar trabajo o estudios y déjalo apagado en carpetas de archivo.',
			},
		],
		howHeading: ['Planifica tu semana', 'junto a tu trabajo.'],
		howIntro:
			'Ten las fechas límite a la vista sin cambiar a otra pestaña del navegador.',
		steps: [
			{
				title: 'Activa Calendario',
				body: 'Enciende el plugin Calendario en Settings > Plugins para el espacio que estás planificando.',
			},
			{
				title: 'Asigna fechas a tus tareas',
				body: 'Pon fechas límite en Tareas o desde el chat de IA para verlas al instante en la cuadrícula del calendario.',
			},
			{
				title: 'Revisa día a día',
				body: 'Abre la vista de Día cada mañana para ver las reuniones y entregas de hoy juntas.',
			},
		],
		darkHeading: ['Agenda sin conexión,', 'siempre rápida.'],
		darkBody:
			'Calendario lee directamente tus archivos locales, así que cambiar de mes o abrir un día responde al instante sin internet.',
		darkFacts: [
			'Funciona sin conexión en portátiles, vuelos y aulas.',
			'Se sincroniza entre dispositivos al activar la sincronización cifrada.',
			'Corre como plugin WebAssembly aislado en Wasmtime.',
		],
		darkPart: 'calendar-day',
		faqs: [
			{
				question: '¿Tengo que copiar las tareas a mano para verlas en el calendario?',
				answer:
					'No. Cualquier tarea con fecha límite en el espacio aparece en el día correspondiente del Calendario.',
			},
			{
				question: '¿El calendario funciona sin conexión?',
				answer:
					'Sí. Todas las vistas leen y guardan datos en los archivos locales del espacio.',
			},
			{
				question: '¿Puedo desactivar Calendario en un espacio y mantenerlo en otro?',
				answer: 'Sí. La selección de plugins se guarda por cada espacio.',
			},
		],
		related: ['tasks', 'projects', 'orbs'],
	},
	ai: {
		slug: 'ai',
		name: 'Chat de IA',
		shortSummary:
			'Gestiona tu carpeta Markdown con más de 300 proveedores, Ollama o ChatGPT.',
		title: 'Chat de IA local para tu espacio de trabajo · Noura',
		description:
			'Como cada nota, tarea y proyecto es Markdown plano, la IA gestiona tu segundo cerebro o carpeta de empresa con más de 300 proveedores, Ollama o ChatGPT.',
		category: 'IA y voz',
		heading: ['Todo es Markdown.', 'La IA gestiona toda tu carpeta.'],
		intro:
			'Los modelos de IA leen y escriben Markdown de forma nativa. Como todo tu segundo cerebro o espacio de empresa vive en Markdown plano dentro de una carpeta, la IA puede crear y asignar tareas, redactar documentación, actualizar proyectos y guardar lo que quieras que recuerde. Conecta claves de más de 300 proveedores, usa Ollama en local o inicia sesión con ChatGPT Plus o Pro.',
		visual: {
			kind: 'screen',
			file: 'ai',
			alt: 'Chat de IA en Noura listando tareas pendientes y creando una tarea nueva desde notas',
		},
		pillars: [
			{
				title: 'Más de 300 proveedores, Ollama y ChatGPT',
				body: 'Elige entre más de 300 proveedores como OpenAI, Anthropic, Google Gemini, Groq, DeepSeek, xAI y Mistral, usa Ollama en local o elige Continue with ChatGPT (plan Plus o Pro). Cada proveedor muestra sus modelos con un interruptor individual.',
			},
			{
				title: 'Seguridad con el gestor de credenciales del sistema',
				body: 'Las claves API permanecen en el llavero o gestor de credenciales de tu sistema operativo, nunca en archivos del espacio, SQLite ni copias de sincronización.',
			},
			{
				title: 'Aprobaciones en Auto o Ask',
				body: 'Los chats nuevos inician en Auto: Noura pregunta antes de borrar un archivo, salir del alcance de la tarea o actuar en un sitio nuevo. Activa Ask before the AI changes your workspace en la página del plugin de IA para confirmar cada cambio.',
			},
		],
		howHeading: ['Markdown plano en una carpeta,', 'control en tus manos.'],
		howIntro:
			'Cada nota, tarea, proyecto y chat vive como Markdown en la misma carpeta, así que la IA lee contexto real y devuelve archivos limpios que puedes editar tú mismo.',
		steps: [
			{
				title: 'Conecta un proveedor',
				body: 'Abre Settings > Plugins > AI, elige tu proveedor, Ollama o Continue with ChatGPT, y guarda tu clave en el gestor de credenciales del sistema.',
			},
			{
				title: 'Gestiona notas, tareas y documentación',
				body: 'Pide a la IA crear y asignar tareas tras una reunión, redactar o actualizar documentación de proyecto, resumir pendientes o guardar detalles que debe recordar después.',
			},
			{
				title: 'Decide qué pide aprobación',
				body: 'Quédate en Auto y aprueba solo las acciones que pidan confirmación, o activa Ask para aprobar cada cambio. Una aprobación puede durar una llamada, esa ejecución, una hora o el día. El historial se guarda en Markdown.',
			},
		],
		darkHeading: ['Archivos Markdown planos.', 'Límites de permiso claros.'],
		darkBody:
			'Notas, tareas, contexto guardado e historial de chats viven como archivos Markdown planos dentro de tu carpeta. Los servidores de sincronización nunca leen texto sin cifrar.',
		darkFacts: [
			'En el chat, la IA envía solo lo que lee al proveedor que elegiste.',
			'Puedes desactivar por completo el plugin de IA en cualquier espacio.',
			'Los modelos locales con Ollama mantienen la inferencia en tu equipo.',
			'La búsqueda web no necesita clave y muestra las fuentes de cada respuesta.',
		],
		darkPart: 'ai-chat',
		faqs: [
			{
				question: '¿Qué proveedores de IA son compatibles?',
				answer:
					'Claves de más de 300 proveedores mediante models.dev, incluidos OpenAI, Anthropic, Google Gemini, Groq, DeepSeek, xAI, Mistral, Cohere y OpenRouter, además de modelos locales con Ollama, un servidor en la dirección que indiques y Continue with ChatGPT (plan Plus o Pro).',
			},
			{
				question: '¿Qué puede gestionar la IA dentro de mi carpeta?',
				answer:
					'Como notas, tareas, proyectos y archivos de plugins son Markdown plano, la IA puede leer tu carpeta, crear y asignar tareas, redactar o actualizar documentación y guardar datos que quieres que recuerde. También puedes pedir a un Orb que cree un plugin nuevo para tu espacio.',
			},
			{
				question: '¿La búsqueda web necesita una clave API?',
				answer:
					'No. Noura busca a través de tu proveedor si incluye búsqueda, o usa un grupo sin clave en caso contrario. Cada respuesta muestra sus fuentes y puedes apagar Web search en la página del plugin de IA en Settings > Plugins.',
			},
			{
				question: '¿Dónde se guardan las claves API?',
				answer:
					'En el gestor de credenciales de tu sistema operativo. Noura nunca escribe claves en archivos Markdown, SQLite ni registros.',
			},
			{
				question: '¿La IA puede editar archivos sin preguntar?',
				answer:
					'Los chats nuevos inician en Auto: las ediciones dentro del alcance de la tarea se ejecutan y Noura pregunta antes de borrar archivos, salir de ese alcance o actuar en un sitio nuevo. Activa Ask before the AI changes your workspace en la página del plugin de IA en Settings > Plugins para confirmar cada cambio.',
			},
		],
		related: ['orbs', 'mcp', 'dictation'],
	},
	orbs: {
		slug: 'orbs',
		name: 'Orbs',
		shortSummary:
			'Agentes en archivos para rutinas, seguimientos de reuniones y nuevos plugins.',
		title: 'Orbs: agentes de IA definidos en archivos · Noura',
		description:
			'Define agentes de espacio en archivos simples. Ejecuta Orbs desde Inicio, con horario o tras una reunión, o úsalos para personalizar Noura creando plugins nuevos.',
		category: 'IA y voz',
		heading: ['Agentes definidos', 'en archivos simples.'],
		intro:
			'Un Orb es un agente de IA descrito en un archivo plano del espacio. Inícialo desde el Inicio de Orbs con una pregunta, prográmalo de lunes a viernes a las 8:30 o dispáralo al terminar una reunión. Además de rutinas recurrentes, los Orbs te ayudan a adaptar Noura creando nuevos plugins para tu espacio. Cada Orb solo puede usar las herramientas listadas en su archivo.',
		visual: { kind: 'part', name: 'ai-chat' },
		pillars: [
			{
				title: 'Guardados como archivos legibles',
				body: 'Cada Orb vive en la carpeta de tu espacio, listo para leerlo, editarlo o llevar su historial en Git.',
			},
			{
				title: 'Rutinas, disparadores y plugins nuevos',
				body: 'Lanza cualquier Orb desde Inicio con una pregunta, revisa tareas vencidas cada mañana laboral o genera seguimientos al terminar una reunión. También puedes pedir a un Orb que te ayude a crear un plugin nuevo para tu carpeta.',
			},
			{
				title: 'Lista exacta de herramientas permitidas',
				body: 'Cada archivo Orb declara las herramientas exactas que puede llamar, como leer notas, escribir archivos o crear tareas. El modo Auto pregunta antes de cualquier acción fuera de su alcance.',
			},
		],
		howHeading: ['Agentes que puedes', 'auditar en segundos.'],
		howIntro:
			'Noura guarda cada Orb dentro de tu carpeta en lugar de un panel oculto en la nube, ya sea para una revisión matutina o para crear un nuevo plugin.',
		steps: [
			{
				title: 'Escribe las instrucciones del Orb',
				body: 'Define el objetivo, el horario o disparador y las herramientas permitidas dentro de un archivo Orb.',
			},
			{
				title: 'Ejecuta desde Inicio, por horario o por evento',
				body: 'Lanza el Orb desde el Inicio de Orbs para responder una consulta o crear un plugin propio, ejecútalo a una hora fija o al terminar una transcripción.',
			},
			{
				title: 'Revisa los resultados en tu espacio',
				body: 'Inspecciona resúmenes generados, tareas actualizadas, archivos de plugins nuevos y registros en tu carpeta Markdown. Undo run revierte los archivos cambiados por una ejecución.',
			},
		],
		codeTitle: 'Ejemplo de archivo Orb',
		code: `---
id: orb_01jd8x3k9q2m7v4c6b1n0p5r8t
type: orb
tools:
- tasks__list
- tasks__create
approval: auto
triggers:
- schedule 30 8 * * 1-5
- event transcription.finished
---
Turn meetings into follow-ups. When a transcription ends,
create a task for each commitment.`,
		darkHeading: ['Trabajo automatizado', 'con límites claros.'],
		darkBody:
			'Un Orb usa solo las herramientas listadas en su archivo y envía contexto únicamente al proveedor de IA configurado en tu equipo.',
		darkFacts: [
			'Desactiva Orbs o edita sus herramientas permitidas cuando quieras.',
			'Funciona con tu proveedor elegido o con modelos locales en Ollama.',
			'Sirve tanto para rutinas periódicas como para adaptar Noura con nuevos plugins.',
		],
		faqs: [
			{
				question: '¿Los Orbs piden confirmación antes de llamar herramientas?',
				answer:
					'Solo ante acciones sensibles. En Auto, las lecturas y ediciones dentro del alcance del Orb se ejecutan, y Noura pregunta antes de borrar archivos, salir del alcance o actuar por primera vez en un sitio. Pon el Orb en modo Ask para confirmar cada cambio.',
			},
			{
				question: '¿Los Orbs pueden ayudarme a personalizar Noura?',
				answer:
					'Sí. Como todo más allá de los archivos y el editor Markdown es un plugin, puedes trabajar con un Orb para crear un plugin nuevo para tu espacio, como un temporizador Pomodoro, un registro o una herramienta interna.',
			},
			{
				question: '¿Puedo ejecutar Orbs con un modelo local de Ollama?',
				answer:
					'Sí. Los Orbs usan el proveedor de IA que tengas configurado, incluidos modelos locales mediante Ollama.',
			},
			{
				question: '¿Dónde se guardan las definiciones de Orbs?',
				answer:
					'Viven como archivos dentro de tu carpeta de trabajo junto a tus notas y tareas.',
			},
		],
		related: ['ai', 'transcription', 'tasks'],
	},
	dictation: {
		slug: 'dictation',
		name: 'Dictado local',
		shortSummary: 'Voz a texto en tu equipo dentro de Noura u otras aplicaciones.',
		title: 'Plugin de dictado por voz en tu equipo · Noura',
		description:
			'Dicta notas y mensajes en macOS, Windows y Linux con modelos de voz a texto que corren directamente en tu equipo.',
		category: 'IA y voz',
		heading: ['Dicta rápido.', 'Mantén tu voz en tu equipo.'],
		intro:
			'Activa el plugin Dictado para descargar modelos de voz a texto directamente en tu equipo. Dicta dentro de tus notas en Noura o pega el texto transcrito en otras aplicaciones.',
		visual: { kind: 'part', name: 'plugins' },
		pillars: [
			{
				title: 'Modelos de voz locales',
				body: 'El reconocimiento de voz corre dentro del motor nativo de Noura usando modelos guardados en tu propio equipo.',
			},
			{
				title: 'Pega en cualquier aplicación',
				body: 'Usa el dictado dentro de tus notas en Noura o envía el texto reconocido directo al correo, chat o editores de código.',
			},
			{
				title: 'Ajustes por dispositivo',
				body: 'La selección de micrófono y modelos de voz se guarda en la carpeta de datos de la app de tu dispositivo sin llenar tu espacio de archivos.',
			},
		],
		howHeading: ['Habla con naturalidad,', 'captura texto limpio.'],
		howIntro:
			'La voz corre en el núcleo nativo de escritorio para que la captura responda rápido y permanezca privada.',
		steps: [
			{
				title: 'Activa Dictado en Plugins',
				body: 'Abre Settings > Plugins y activa Dictado.',
			},
			{
				title: 'Descarga un modelo del catálogo',
				body: 'Elige un modelo de voz a texto acorde a tu equipo; Noura lo guarda en local.',
			},
			{
				title: 'Dicta en Noura o en otra app',
				body: 'Activa el dictado con tu atajo, habla y ve el texto aparecer en tu nota o aplicación activa.',
			},
		],
		darkHeading: ['Tu audio nunca pasa', 'por servidores de Noura.'],
		darkBody:
			'El audio del micrófono se queda en tu equipo. Dictado no sube grabaciones a nuestra nube ni requiere cuenta.',
		darkFacts: [
			'Funciona sin conexión en cuanto descargas un modelo de voz.',
			'Las preferencias de audio quedan fuera de las carpetas sincronizadas.',
			'Corre como plugin WebAssembly sobre el motor de voz nativo.',
		],
		faqs: [
			{
				question: '¿Dictado requiere conexión a internet?',
				answer:
					'Solo para descargar un modelo la primera vez. Después funciona localmente sin conexión.',
			},
			{
				question: '¿Puedo pegar texto dictado fuera de Noura?',
				answer:
					'Sí. El motor de voz permite pegar el texto reconocido en otras aplicaciones de tu equipo.',
			},
			{
				question: '¿Los modelos de voz se sincronizan entre mis espacios?',
				answer:
					'No. Los modelos y ajustes de audio viven en el directorio local de datos de la app, no en tus carpetas de trabajo.',
			},
		],
		related: ['transcription', 'notes', 'ai'],
	},
	transcription: {
		slug: 'transcription',
		name: 'Transcripción de reuniones',
		shortSummary:
			'Captura micrófono y audio del sistema con modelos locales.',
		title: 'Plugin local de transcripción de reuniones · Noura',
		description:
			'Graba micrófono y audio del sistema en tu equipo y transcribe reuniones o clases localmente a notas Markdown.',
		category: 'IA y voz',
		heading: ['Transcribe llamadas y clases', 'en tu propio hardware.'],
		intro:
			'Activa Transcripción para capturar tanto tu micrófono como el audio del sistema durante llamadas, entrevistas o clases. Los modelos locales convierten el audio en transcripciones Markdown dentro de tu espacio.',
		visual: { kind: 'part', name: 'plugins' },
		pillars: [
			{
				title: 'Micrófono y audio del sistema',
				body: 'Captura ambos lados de una llamada o clase directo desde el audio de tu equipo sin invitar bots externos a la reunión.',
			},
			{
				title: 'Procesamiento en tu dispositivo',
				body: 'El audio pasa por los modelos locales descargados en el motor de voz nativo de Noura.',
			},
			{
				title: 'Listo para Orbs y tareas',
				body: 'Dispara un Orb al terminar la transcripción para resumir acuerdos y crear tareas de seguimiento en tu espacio.',
			},
		],
		howHeading: ['Sin bots en tus llamadas.', 'Solo notas Markdown limpias.'],
		howIntro:
			'Graba clases o llamadas de equipo en segundo plano en tu portátil y convierte las transcripciones en pendientes.',
		steps: [
			{
				title: 'Activa Transcripción en Plugins',
				body: 'Enciende Transcripción en Settings > Plugins y elige un modelo local.',
			},
			{
				title: 'Captura micrófono y audio del sistema',
				body: 'Inicia una sesión desde el panel de Transcripción durante tu llamada o clase.',
			},
			{
				title: 'Revisa o resume con un Orb',
				body: 'Lee la transcripción en Markdown, enlaza tareas o deja que un Orb extraiga los siguientes pasos.',
			},
		],
		darkHeading: ['Tus grabaciones se quedan', 'dentro de tu equipo.'],
		darkBody:
			'Transcripción captura el audio localmente y escribe texto Markdown directo en tu carpeta sin enviar audio a bots de terceros.',
		darkFacts: [
			'Sirve para clases presenciales, videollamadas y grabaciones.',
			'Cero bots uniéndose a tus llamadas con clientes o equipo.',
			'Se combina con tu proveedor de IA elegido o Ollama local para resúmenes.',
		],
		faqs: [
			{
				question: '¿Se une algún bot a mis llamadas de Zoom o Meet?',
				answer:
					'No. Noura captura el micrófono y el audio del sistema localmente en tu equipo.',
			},
			{
				question: '¿La transcripción funciona sin conexión?',
				answer:
					'Sí. Una vez descargado un modelo de voz, la transcripción corre localmente sin acceso a internet.',
			},
			{
				question:
					'¿Un Orb puede resumir una reunión automáticamente al detener la grabación?',
				answer:
					'Sí. Configura un Orb para dispararse al terminar la transcripción y define qué herramientas puede usar.',
			},
		],
		related: ['dictation', 'orbs', 'notes'],
	},
	plugins: {
		slug: 'plugins',
		name: 'Plugins WebAssembly',
		shortSummary:
			'Plugins Wasm en Markdown creados con TypeScript, Rust o con Orbs.',
		title: 'Plugins WebAssembly aislados (TS y Rust) · Noura',
		description:
			'Todo más allá de los archivos y el editor Markdown es un plugin. Empieza con seis plugins integrados y suma Pomodoro, chat de equipo, llamadas o herramientas propias en Markdown.',
		category: 'Plataforma',
		heading: ['Todo es un plugin.', 'Empieza con seis, añade lo que quieras.'],
		intro:
			'Tus archivos y el editor Markdown forman un pequeño núcleo en Rust. Todo lo demás es un plugin WebAssembly que guarda datos en Markdown plano en la misma carpeta. Tareas, Proyectos, Calendario, IA, Dictado y Transcripción vienen integrados para empezar. Añade temporizadores Pomodoro, chat de equipo, llamadas o herramientas internas mediante plugins de la comunidad, tu código en TypeScript o Rust, o un Orb.',
		visual: { kind: 'part', name: 'plugins' },
		pillars: [
			{
				title: 'Seis plugins integrados para empezar',
				body: 'Tareas, Proyectos, Calendario, IA, Dictado y Transcripción se activan carpeta por carpeta. Desactivar un plugin oculta su vista y deja intactos sus archivos Markdown.',
			},
			{
				title: 'Una app que crece con tu carpeta',
				body: 'Cada plugin lee y escribe Markdown en tu espacio y expone sus herramientas a tu IA con permisos explícitos. Añade temporizadores Pomodoro, chat de equipo, llamadas o herramientas internas sin repartir tus datos entre distintas apps.',
			},
			{
				title: 'Creados por ti, la comunidad o un Orb',
				body: 'Los plugins integrados y los propios comparten exactamente la misma interfaz WIT dentro de Wasmtime. Escribe plugins en TypeScript o Rust, instálalos desde una carpeta o GitHub, o pide a un Orb que te ayude a crear uno.',
			},
		],
		howHeading: ['Un solo kit de widgets,', 'integrado en la interfaz nativa.'],
		howIntro:
			'Los plugins dibujan pantallas nativas en egui mediante un kit tipado en lugar de cargar navegadores aparte, y cada plugin guarda su estado durable en Markdown.',
		steps: [
			{
				title: 'Activa o apaga los seis plugins integrados',
				body: 'Enciende o apaga Tareas, Proyectos, Calendario, IA, Dictado y Transcripción por espacio en Settings > Plugins.',
			},
			{
				title: 'Instala plugins de la comunidad o de tu empresa',
				body: 'Instala plugins WebAssembly desde una carpeta o GitHub para sumar temporizadores Pomodoro, chat de equipo o llamadas, revisando cada permiso solicitado.',
			},
			{
				title: 'Crea los tuyos o pídelo a un Orb',
				body: 'Desarrolla vistas y herramientas de IA en TypeScript o Rust (probados contra kit-host), o trabaja con un Orb para crear un plugin nuevo para tu carpeta.',
			},
		],
		codeTitle: 'Instala la plantilla de plugin en TypeScript',
		code: `npx @noura/create-plugin mi-plugin
cd mi-plugin
npm run build`,
		darkHeading: ['Los plugins guardan datos', 'en archivos Markdown.'],
		darkBody:
			'Por arquitectura, cada plugin guarda su estado durable como Markdown dentro de tu carpeta a través de APIs verificadas del anfitrión. Los plugins no tienen tablas privadas ni acceden a secretos, así que tus datos siguen legibles en cualquier editor y listos para tu IA.',
		darkFacts: [
			'Los secretos permanecen en el gestor de credenciales del sistema y nunca pasan a plugins.',
			'Cada ruta que cruza el límite del plugin se valida.',
			'El código fuente y las especificaciones WIT son abiertos bajo licencia MIT.',
		],
		faqs: [
			{
				question: '¿Qué tipos de plugins se pueden añadir a Noura?',
				answer:
					'Todo lo que encaje en una carpeta de trabajo. Noura incluye Tareas, Proyectos, Calendario, IA, Dictado y Transcripción, y la misma arquitectura admite temporizadores Pomodoro, chat de equipo, llamadas o herramientas internas guardadas en Markdown. Puedes instalar plugins de la comunidad, programar los tuyos o pedir a un Orb que te ayude a construir uno.',
			},
			{
				question: '¿En qué lenguajes puedo escribir un plugin de Noura?',
				answer:
					'Rust (mediante plugin-sdk) y TypeScript (mediante sdk/typescript con la cadena jco).',
			},
			{
				question: '¿Un plugin puede leer mis claves API de IA?',
				answer:
					'No. Las credenciales permanecen en el gestor de credenciales del sistema operativo y nunca se entregan a plugins.',
			},
			{
				question: '¿Qué pasa si desactivo un plugin?',
				answer:
					'Noura oculta su interfaz en ese espacio y deja todos sus archivos Markdown intactos en el disco.',
			},
		],
		related: ['mcp', 'orbs', 'sync'],
	},
	mcp: {
		slug: 'mcp',
		name: 'Servidor MCP',
		shortSummary: 'Expone notas y tareas a herramientas externas de IA.',
		title: 'Servidor MCP integrado para herramientas de IA · Noura',
		description:
			'Conecta Claude Desktop, Cursor u otras herramientas de Model Context Protocol directo a tu espacio local de Noura usando los mismos servicios en Rust.',
		category: 'Plataforma',
		heading: ['Conecta herramientas de IA', 'mediante MCP.'],
		intro:
			'Copia tu configuración MCP desde los ajustes de Noura para que asistentes de escritorio y agentes de código externos lean y actualicen notas y tareas a través de los mismos servicios centrales en Rust que usa la app.',
		visual: { kind: 'part', name: 'mcp' },
		pillars: [
			{
				title: 'Servicios centrales compartidos en Rust',
				body: 'mcp-server llama directamente a local-core sin duplicar lógica de negocio, manteniendo intactas las validaciones y escrituras atómicas.',
			},
			{
				title: 'Actualizaciones en vivo',
				body: 'Los cambios realizados por un cliente MCP externo se escriben directo en tus archivos Markdown y se recargan en la aplicación.',
			},
			{
				title: 'Aviso de confianza explícito',
				body: 'Noura no muestra diálogos de aprobación por cada llamada MCP, así que conecta únicamente asistentes y agentes en los que confíes.',
			},
		],
		howHeading: ['Copia una vez.', 'Lee y edita en local.'],
		howIntro:
			'Da a tus herramientas de código acceso estructurado a tareas y notas sin exportar tu espacio a una API en la nube.',
		steps: [
			{
				title: 'Abre los ajustes de MCP en Noura',
				body: 'Copia desde Settings el comando del servidor y los argumentos de tu espacio listos para pegar.',
			},
			{
				title: 'Agrégalo a tu cliente MCP',
				body: 'Pega la configuración en Claude Desktop, Cursor o cualquier otro cliente compatible con MCP.',
			},
			{
				title: 'Trabaja sobre archivos y tareas',
				body: 'Deja que tu asistente lea especificaciones, liste tareas y guarde avances directamente en tus archivos Markdown locales.',
			},
		],
		codeTitle: 'Copia desde Settings en Noura',
		code: `{
  "mcpServers": {
    "noura": {
      "command": "/ruta/a/noura-mcp",
      "args": ["--workspace", "/ruta/a/tu-carpeta"]
    }
  }
}`,
		darkHeading: ['Un solo núcleo valida', 'cada ruta y escritura.'],
		darkBody:
			'Ya venga una edición del editor de escritorio, de un Orb o de un cliente MCP externo, local-core valida las rutas y escribe bytes durables al disco.',
		darkFacts: [
			'No requiere base de datos en la nube para exponer el contexto del espacio a agentes.',
			'Comprueba recorridos de ruta, enlaces simbólicos y metadatos mal formados.',
			'Escapa las consultas de texto completo antes de consultar el SQLite local.',
		],
		faqs: [
			{
				question: '¿Noura pide aprobación en cada llamada de herramienta MCP?',
				answer:
					'No. Las herramientas externas conectadas por MCP corren sin confirmación por llamada, así que conecta solo herramientas de confianza.',
			},
			{
				question: '¿MCP requiere sincronización alojada?',
				answer:
					'No. El servidor MCP opera directamente sobre tu carpeta local en el disco.',
			},
			{
				question: '¿Cómo se mantiene al día Noura cuando una herramienta MCP escribe una nota?',
				answer:
					'Las escrituras pasan por los servicios compartidos y la vigilancia del sistema de archivos para refrescar la aplicación de inmediato.',
			},
		],
		related: ['plugins', 'ai', 'files'],
	},
	sync: {
		slug: 'sync',
		name: 'Sincronización cifrada',
		shortSummary:
			'Sincronización de conocimiento cero entre dispositivos o autoalojamiento MIT.',
		title: 'Sincronización cifrada de extremo a extremo y autoalojamiento · Noura',
		description:
			'Sincroniza espacios entre macOS, Windows y Linux con cifrado de extremo a extremo hasta para 20 miembros, o aloja el servidor MIT por tu cuenta.',
		category: 'Plataforma',
		heading: ['Cifrada de extremo a extremo.', 'Alojada o en tu servidor.'],
		intro:
			'Los espacios locales de Noura no necesitan cuenta. Cuando quieras mantener tus espacios al día en todos tus equipos o compartirlos con hasta 20 personas, activa la sincronización cifrada o ejecuta tú mismo el servidor de código abierto.',
		visual: {
			kind: 'screen',
			file: 'files',
			alt: 'Espacio de trabajo de Noura sincronizado entre dispositivos con cifrado de extremo a extremo',
		},
		pillars: [
			{
				title: 'Cifrada antes de subir',
				body: 'Tus dispositivos cifran cada archivo antes de enviarlo. Las claves de cifrado permanecen en tus dispositivos y en los de tus miembros.',
			},
			{
				title: 'Gratis, Estándar y Plus',
				body: 'Empieza gratis con 1 espacio, 100 MB, dispositivos ilimitados y 4 miembros. Sube a Estándar ($4 USD/mes anual) o Plus ($8 USD/mes anual) cuando crezcas.',
			},
			{
				title: 'Autoalojamiento MIT',
				body: 'Ejecuta sync-server en tu propia infraestructura con SQLite o PostgreSQL bajo licencia MIT.',
			},
		],
		howHeading: ['Elige sincronización alojada', 'o tu propio servidor.'],
		howIntro:
			'Las funciones locales nunca dependen de nuestra nube. La sincronización es completamente opcional.',
		steps: [
			{
				title: 'Empieza con un espacio local',
				body: 'Usa Noura sin conexión todo el tiempo que quieras sin crear cuenta.',
			},
			{
				title: 'Activa la sincronización en una carpeta',
				body: 'Inicia sesión con llave de acceso o correo para sincronizar un espacio gratis (100 MB, 4 miembros), o amplía hasta 100 GB y 20 miembros.',
			},
			{
				title: 'O despliega sync-server por tu cuenta',
				body: 'Autoaloja el servidor bajo licencia MIT en tu propia máquina sin límites de suscripción.',
			},
		],
		codeTitle: 'Autoaloja el servidor MIT',
		code: `git clone https://github.com/lobbystack/noura.git
cd noura
cargo run -p sync-server -- --help`,
		darkHeading: ['El texto sin cifrar nunca', 'toca nuestros servidores.'],
		darkBody:
			'El servidor de sincronización guarda solo texto cifrado y los metadatos mínimos para sincronizar dispositivos, como tamaños de archivo y miembros del espacio.',
		darkFacts: [
			'Estándar: $4 USD/mes anual ($5 mensual), 1 espacio, 1 GB, 20 miembros.',
			'Plus: $8 USD/mes anual ($10 mensual), 10 espacios, 10 GB (o 100 GB por $16 USD/mes anual), archivos hasta 200 MB, 20 miembros.',
			'Reembolso completo en 14 días y cancelación inmediata prorrateada en Quebec.',
		],
		faqs: [
			{
				question: '¿Su equipo puede leer mi espacio sincronizado?',
				answer:
					'No. Los archivos se cifran en tus dispositivos antes de subirlos y las claves nunca salen de los dispositivos de los miembros.',
			},
			{
				question: '¿Se sincronizan los índices locales de SQLite?',
				answer:
					'No. Los índices de búsqueda locales en SQLite nunca se sincronizan; cada equipo reconstruye su propio índice desde los archivos sincronizados.',
			},
			{
				question: '¿Puedo pasar de la sincronización alojada al autoalojamiento?',
				answer:
					'Sí. Tu espacio sigue siendo una carpeta de archivos Markdown normales en tu equipo.',
			},
		],
		related: ['files', 'notes', 'plugins'],
	},
};

export const productPages: Record<
	ProductSlug,
	Record<Locale, ProductDetailData>
> = Object.fromEntries(
	productSlugs.map((slug) => [slug, { en: en[slug], fr: fr[slug], es: es[slug] }]),
) as Record<ProductSlug, Record<Locale, ProductDetailData>>;
