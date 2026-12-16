/**
 * Dedicated Solution detail pages (EN and FR), one entry per menu item.
 * Grounded strictly in shipped Noura features and sync plans.
 */
import type { PartName } from '$lib/components/AppPart.svelte';
import type { Locale } from '$lib/i18n';

export const solutionSlugs = [
	'students',
	'small-business',
	'solo',
	'developers',
	'linux',
	'course-notes',
	'team-projects',
	'voice-workflows',
	'local-ai',
	'privacy',
] as const;

export type SolutionSlug = (typeof solutionSlugs)[number];

export interface SolutionDetailData {
	slug: SolutionSlug;
	name: string;
	shortSummary: string;
	title: string;
	description: string;
	category: string;
	heading: [string, string];
	intro: string;
	setupNote: string;
	plugins: ReadonlyArray<string>;
	syncSummary: string;
	visual:
		| {
				kind: 'screen';
				file: 'files' | 'tasks' | 'calendar' | 'ai';
				alt: string;
		  }
		| { kind: 'part'; name: PartName };
	workflowsHeading: [string, string];
	workflowsIntro: string;
	workflows: ReadonlyArray<{ title: string; body: string }>;
	stepsHeading: [string, string];
	steps: ReadonlyArray<{ title: string; body: string }>;
	guarantees: ReadonlyArray<{ value: string; title: string; body: string }>;
	faqs: ReadonlyArray<{ question: string; answer: string }>;
	related: ReadonlyArray<SolutionSlug>;
}

const en: Record<SolutionSlug, SolutionDetailData> = {
	students: {
		slug: 'students',
		name: 'Students',
		shortSummary: 'Offline course notes, PDFs, deadlines, and 4-member sync.',
		title: 'Offline Workspace for Students & Group Projects · Noura',
		description:
			'Organize course notes, syllabus PDFs, exam deadlines, and 4-person group projects in offline Markdown folders for $0 with free encrypted sync.',
		category: 'Audiences',
		heading: ['Every course in one folder.', 'Free through graduation.'],
		intro:
			'Campus Wi-Fi drops and student budgets stay tight. Noura runs offline on macOS, Windows, and Linux for $0, keeps syllabus PDFs beside your Markdown notes, and leaves you with files you own years later.',
		setupNote: 'Typical student workspace',
		plugins: ['Tasks', 'Calendar', 'Transcription', 'AI (optional)'],
		syncSummary: 'Free app + Free sync (1 workspace, 100 MB, up to 4 members)',
		visual: {
			kind: 'screen',
			file: 'files',
			alt: 'Noura showing course notes beside organized semester folders',
		},
		workflowsHeading: ['Built for lectures,', 'labs, and group projects.'],
		workflowsIntro:
			'Turn on Tasks, Calendar, and Transcription inside your semester workspace while keeping unrelated folders uncluttered.',
		workflows: [
			{
				title: 'Lecture notes beside syllabus PDFs',
				body: 'Open slides and assigned readings in tabs next to your Markdown notes, then search across every class in milliseconds.',
			},
			{
				title: 'One calendar for exams and labs',
				body: 'Enter syllabus due dates as tasks and view every deadline alongside class blocks on the month or week calendar.',
			},
			{
				title: 'Group projects up to 4 classmates',
				body: 'Share a project workspace on the Free sync plan (100 MB, 4 members) to divide tasks and draft reports together.',
			},
			{
				title: 'On-device lecture transcription',
				body: 'Use local speech-to-text models on your laptop to transcribe study reviews without uploading audio to a third-party cloud.',
			},
		],
		stepsHeading: ['Start your semester', 'in three minutes.'],
		steps: [
			{
				title: 'Create a semester folder',
				body: 'Add one subfolder per course for Markdown lecture notes, slides, and reading PDFs.',
			},
			{
				title: 'Enable Tasks and Calendar',
				body: 'Switch both plugins on in Settings > Plugins so exam dates appear across lists and calendar grids.',
			},
			{
				title: 'Share group workspaces free',
				body: 'Invite up to 3 teammates on Free sync when a team project starts, or keep individual courses offline.',
			},
		],
		guarantees: [
			{
				value: '$0',
				title: 'Desktop app and 4-member sync',
				body: 'The desktop app is free forever. Free sync covers 1 workspace, 100 MB, unlimited devices, and up to 4 members.',
			},
			{
				value: '100%',
				title: 'Plain Markdown you keep',
				body: 'After graduation, every note and reference PDF stays readable in Finder, Explorer, Git, or any text editor.',
			},
		],
		faqs: [
			{
				question: 'Do I need a university email to use Noura free?',
				answer:
					'No. The desktop app and Free sync plan cost $0 for everyone with no academic verification.',
			},
			{
				question: 'Does Noura work during exams or flights without Wi-Fi?',
				answer:
					'Yes. All notes, tasks, calendars, search, and local speech models run offline on your laptop.',
			},
			{
				question: 'What if our group project needs more than 100 MB?',
				answer:
					'Standard sync ($4/mo yearly) expands one workspace to 1 GB and up to 20 members.',
			},
		],
		related: ['course-notes', 'voice-workflows', 'solo'],
	},
	'small-business': {
		slug: 'small-business',
		name: 'Small businesses',
		shortSummary: 'Shared workspaces, boards, and encrypted sync up to 20.',
		title: 'Noura for small businesses · Noura',
		description:
			'Unite meeting notes, project boards, calendars, and end-to-end encrypted sync for teams up to 20 from $4 a month per person yearly.',
		category: 'Audiences',
		heading: ['Notes, boards, and sync', 'for small teams.'],
		intro:
			'Small companies lose hours jumping between wikis, task trackers, and scattered call summaries. Keep client briefs, project boards, and schedules in one encrypted workspace for up to 20 people.',
		setupNote: 'Typical team workspace',
		plugins: ['Projects', 'Tasks', 'Calendar', 'AI & Orbs', 'Transcription'],
		syncSummary:
			'Standard ($4/mo yearly, 1 GB, 20 members) or Plus ($8/mo yearly, 10 workspaces, up to 100 GB)',
		visual: {
			kind: 'screen',
			file: 'tasks',
			alt: 'Team project tasks grouped by due date in Noura',
		},
		workflowsHeading: ['Replace tool sprawl', 'with one shared folder.'],
		workflowsIntro:
			'Turn meeting transcripts into assigned tasks and keep every client deliverable visible to the people invited.',
		workflows: [
			{
				title: 'Meeting notes tied to boards',
				body: 'Write notes during client calls, turn open questions into tasks, and track progress on project boards in the same workspace.',
			},
			{
				title: 'End-to-end encrypted sharing',
				body: 'Files encrypt on each employee’s computer before upload. Sync servers store ciphertext and cannot read client files.',
			},
			{
				title: 'Weekday status Orbs',
				body: 'Run an Orb on weekday mornings to list overdue tasks or summarize call transcripts using your company’s approved AI provider.',
			},
			{
				title: 'Hosted plans or MIT self-hosting',
				body: 'Start on Standard ($4/mo yearly) or Plus ($8/mo yearly for 10 workspaces and up to 100 GB), or run sync-server on company hardware.',
			},
		],
		stepsHeading: ['Set up a team workspace', 'without an onboarding call.'],
		steps: [
			{
				title: 'Create company or client workspaces',
				body: 'Run one shared hub on Standard or separate up to 10 client workspaces on Plus.',
			},
			{
				title: 'Turn on Projects, Tasks, and Calendar',
				body: 'Give teammates one place for briefs, due dates, and weekly schedules.',
			},
			{
				title: 'Invite up to 20 members',
				body: 'Add teammates with end-to-end encrypted sync, or self-host the MIT sync server.',
			},
		],
		guarantees: [
			{
				value: '$4',
				title: 'Per person monthly (billed yearly)',
				body: 'Standard gives 1 GB and 20 members at $4/mo yearly ($5 monthly). Plus gives 10 workspaces and 10 GB at $8/mo yearly.',
			},
			{
				value: '20',
				title: 'Members per workspace',
				body: 'Invite colleagues and clients with zero-knowledge encryption across macOS, Windows, and Linux.',
			},
		],
		faqs: [
			{
				question: 'Can we separate workspaces by client or department?',
				answer:
					'Yes. Plus includes 10 synced workspaces (with an optional 100 GB upgrade at $16/mo yearly), and local workspaces are unlimited.',
			},
			{
				question: 'Can we host sync on our own servers?',
				answer:
					'Yes. The MIT-licensed sync server runs on SQLite or PostgreSQL on your own infrastructure.',
			},
			{
				question: 'How does cancellation work for business plans?',
				answer:
					'Cancel any time in your account at sync.noura.app. Full refunds apply within 14 days of a charge, and Québec customers can end immediately with a prorated refund.',
			},
		],
		related: ['team-projects', 'privacy', 'students'],
	},
	solo: {
		slug: 'solo',
		name: 'Solo & researchers',
		shortSummary: 'Long-lived Markdown archive with local voice and search.',
		title: 'Noura for solo makers and researchers · Noura',
		description:
			'Build a personal research archive of PDFs, Markdown notes, local dictation, and rebuildable full-text search with zero vendor lock-in.',
		category: 'Audiences',
		heading: ['A research library', 'readable ten years from now.'],
		intro:
			'Keep papers, long-form drafts, and daily schedules in one folder you can back up with Time Machine, rsync, or Git. Dictate ideas offline and query your notes with local or cloud models.',
		setupNote: 'Typical solo workspace',
		plugins: ['Dictation', 'Calendar', 'AI'],
		syncSummary:
			'Offline (no account) or Free / Standard sync across your computers',
		visual: { kind: 'part', name: 'calendar-day' },
		workflowsHeading: ['Focus on writing', 'and deep reading.'],
		workflowsIntro:
			'Leave team boards turned off when you work alone so your interface stays quiet.',
		workflows: [
			{
				title: 'PDFs right beside synthesis notes',
				body: 'Open reference PDFs and images in tabs next to your Markdown drafts inside one folder.',
			},
			{
				title: 'Hands-free local dictation',
				body: 'Download on-device speech models to dictate notes into Noura or paste transcribed text into other apps.',
			},
			{
				title: 'Instant palette search',
				body: 'Search across hundreds of papers and notes in milliseconds via a local SQLite index you can rebuild anytime.',
			},
			{
				title: 'Your choice of AI provider',
				body: 'Keep inference completely local with Ollama, or paste your own key for any of 300+ providers.',
			},
		],
		stepsHeading: ['Start with your', 'existing notes folder.'],
		steps: [
			{
				title: 'Open your archive folder',
				body: 'Noura indexes Markdown files and PDFs without moving them into a proprietary vault.',
			},
			{
				title: 'Keep only needed plugins on',
				body: 'Enable Dictation, Calendar, or AI while keeping Tasks and Projects hidden.',
			},
			{
				title: 'Back up normally',
				body: 'Keep using Time Machine, rsync, Git, or optional Free / Standard encrypted sync across devices.',
			},
		],
		guarantees: [
			{
				value: '0',
				title: 'Account required locally',
				body: 'Install Noura and work offline indefinitely without signing in.',
			},
			{
				value: '100%',
				title: 'Portable Markdown + YAML',
				body: 'Every note remains standard Markdown you can open in any editor.',
			},
		],
		faqs: [
			{
				question: 'Can I import an existing folder of Markdown files?',
				answer:
					'Yes. Open your existing folder directly as a Noura workspace without converting your files.',
			},
			{
				question: 'Will Noura modify notes I never open or edit?',
				answer:
					'No. Opening and viewing a note leaves it byte-for-byte identical on disk.',
			},
			{
				question: 'Can I use local AI with zero cloud traffic?',
				answer:
					'Yes. Connect Ollama in AI settings and use downloaded local speech models for dictation.',
			},
		],
		related: ['local-ai', 'voice-workflows', 'privacy'],
	},
	developers: {
		slug: 'developers',
		name: 'Developers & AI builders',
		shortSummary: 'Git-friendly files, built-in MCP, and Wasmtime plugins.',
		title: 'Noura for developers and AI builders · Noura',
		description:
			'Work with Git-friendly Markdown, a shared-core MCP server, Wasmtime plugins in TypeScript or Rust, and an MIT-licensed sync server.',
		category: 'Audiences',
		heading: ['Git-friendly files.', 'MCP and Wasm inside.'],
		intro:
			'Edit specs and tasks in Vim, VS Code, or scripts while Noura watches disk updates. Expose notes and tasks to coding agents over MCP, or extend Noura with sandboxed TypeScript and Rust plugins.',
		setupNote: 'Typical developer workspace',
		plugins: ['AI', 'Tasks', 'Projects', 'Custom Wasm plugins'],
		syncSummary:
			'Git, Plus sync, or self-hosted MIT sync server (SQLite / PostgreSQL)',
		visual: { kind: 'part', name: 'mcp' },
		workflowsHeading: ['Built on open protocols', 'and Rust core services.'],
		workflowsIntro:
			'No opaque cloud wrappers: the desktop app, plugins, and MCP server call the same local-core services.',
		workflows: [
			{
				title: 'External editors and Git',
				body: 'Specs and tasks use plain Markdown + YAML frontmatter. Edit from any terminal or IDE and review overlapping changes safely.',
			},
			{
				title: 'Built-in MCP server',
				body: 'Connect Claude Desktop, Cursor, or custom coding agents directly to your local folder with zero duplicated logic.',
			},
			{
				title: 'Wasmtime plugin SDK',
				body: 'Build sandboxed views and tools in TypeScript (@noura packages via jco) or Rust (plugin-sdk) with explicit user capabilities.',
			},
			{
				title: 'Self-hostable MIT sync server',
				body: 'Run sync-server against SQLite or PostgreSQL and inspect the full wire protocol in the repository.',
			},
		],
		stepsHeading: ['Extend and automate', 'in minutes.'],
		steps: [
			{
				title: 'Point Noura at a repo or project folder',
				body: 'Keep architecture notes and task lists committed right beside source code if you want.',
			},
			{
				title: 'Copy the MCP config',
				body: 'Expose notes and tasks to trusted coding agents running on your machine.',
			},
			{
				title: 'Ship a TypeScript or Rust plugin',
				body: 'Test against kit-host or cargo test and load your .wasm component from a local folder.',
			},
		],
		guarantees: [
			{
				value: 'MIT',
				title: 'Open source app, SDK, and server',
				body: 'Desktop app, workspace-format crate, plugin SDK, and sync server are MIT licensed.',
			},
			{
				value: 'Wasm',
				title: 'Sandboxed capability model',
				body: 'Plugins run inside Wasmtime and never receive raw OS credentials.',
			},
		],
		faqs: [
			{
				question: 'Can I keep a Noura workspace inside a Git repository?',
				answer:
					'Yes. Notes, tasks, projects, and .noura/workspace.yaml are plain text files designed for diffing and version control.',
			},
			{
				question: 'How does TypeScript plugin testing work?',
				answer:
					'The TypeScript kit tests directly against crates/kit-host over stdio using the same host service.',
			},
			{
				question: 'Can I run Noura from source?',
				answer:
					'Yes. Install the pinned Rust toolchain, add wasm32-wasip2, build shipped plugins, and run cargo run -p desktop.',
			},
		],
		related: ['local-ai', 'privacy', 'team-projects'],
	},
	linux: {
		slug: 'linux',
		name: 'Linux users',
		shortSummary:
			'MIT open-source Markdown notes, free Tasks, and Calendar written in Rust.',
		title: 'Open-Source Notes, Tasks & Calendar for Linux · Noura',
		description:
			'Run a native Rust workspace on Linux for plain Markdown notes, free Tasks, and Calendar with MIT open-source cross-device sync across Linux, macOS, and Windows.',
		category: 'Audiences',
		heading: ['Built on Linux first.', 'MIT open source and local files.'],
		intro:
			'Linux has great text editors, yet it lacked an open-source app with plain Markdown folders, a free native task manager, and a real calendar that syncs across Linux, Mac, and Windows. Noura was created to fill that gap in fast native Rust.',
		setupNote: 'Typical Linux setup',
		plugins: ['Tasks', 'Projects', 'Calendar', 'AI & MCP'],
		syncSummary:
			'Free hosted E2EE sync (100 MB, unlimited devices) or self-hosted MIT server on SQLite/PostgreSQL',
		visual: {
			kind: 'screen',
			file: 'calendar',
			alt: 'Noura native Calendar and Tasks interface running from plain Markdown workspace files',
		},
		workflowsHeading: [
			'Built the Linux way:',
			'native binary and plain files.',
		],
		workflowsIntro:
			'No Electron memory tax, no closed-source vendor sync lock-in, and full freedom for Neovim, Helix, VS Code, or Git.',
		workflows: [
			{
				title: 'Free native Tasks and Calendar on Linux',
				body: 'Stop gluing to-do scripts and separate calendar apps together. Toggle built-in Tasks, Projects, and Calendar Wasm plugins directly in any folder.',
			},
			{
				title: 'Fast Rust binary, zero Electron bloat',
				body: 'Compiled natively with Rust and egui so switching folders, filtering tasks, and searching notes stay instant with lower RAM usage.',
			},
			{
				title: 'Sync across Linux, Mac, and Windows',
				body: 'Keep your home Linux workstation and laptop in sync with Free end-to-end encrypted hosted sync, or self-host the MIT sync server yourself.',
			},
			{
				title: 'Plain Markdown folders for any editor',
				body: 'Edit notes in Neovim, Helix, or VS Code and track changes with Git. Delete index.sqlite anytime and Noura rebuilds state from disk.',
			},
		],
		stepsHeading: ['Start on Linux', 'in two minutes.'],
		steps: [
			{
				title: 'Open any Markdown folder',
				body: 'Download the native Linux release or build from MIT source and point Noura at a local directory.',
			},
			{
				title: 'Switch on Tasks, Calendar, and Projects',
				body: 'Enable the built-in plugins you want per folder while leaving simple note directories untouched.',
			},
			{
				title: 'Pick Free E2EE or self-hosted sync',
				body: 'Sync unlimited devices on Free (100 MB), Standard ($4/mo yearly), or run sync-server on your own Linux box.',
			},
		],
		guarantees: [
			{
				value: 'MIT',
				title: 'Open-source app and sync server',
				body: 'Inspect, package, build from source, and self-host both the Rust desktop app and sync server.',
			},
			{
				value: 'Rust',
				title: 'Native speed without Electron',
				body: 'Runs offline directly from your filesystem with lower memory overhead and instant search.',
			},
		],
		faqs: [
			{
				question: 'Why does Noura focus so strongly on Linux?',
				answer:
					'Noura started on Linux because free, MIT open-source desktop apps pairing plain Markdown folders with native Tasks, Calendar, and multi-device sync were missing there.',
			},
			{
				question: 'Can I self-host Noura sync on my own Linux server?',
				answer:
					'Yes. The official sync-server crate is MIT licensed and runs on SQLite or PostgreSQL, storing end-to-end encrypted ciphertext only.',
			},
			{
				question: 'Can I edit the same Markdown notes from Neovim or Vim?',
				answer:
					'Yes. Noura watches external filesystem changes, preserves unchanged notes byte-for-byte, and tracks moves with stable object IDs.',
			},
		],
		related: ['developers', 'privacy', 'local-ai'],
	},
	'course-notes': {
		slug: 'course-notes',
		name: 'Course notes & deadlines',
		shortSummary: 'Pair lecture Markdown notes, PDFs, and exam calendars.',
		title: 'Course Notes, Syllabus PDFs & Exam Deadlines · Noura',
		description:
			'Keep lecture notes, syllabus PDFs, reading lists, and exam deadlines connected in one offline Markdown semester workspace you keep after graduation.',
		category: 'Workflows',
		heading: ['Lectures, PDFs, and exams', 'in one semester folder.'],
		intro:
			'Stop scattering class notes across slides, browser PDFs, and phone reminders. Open your syllabus beside your Markdown lecture notes and map every assignment onto one calendar.',
		setupNote: 'Course workflow setup',
		plugins: ['Tasks', 'Calendar', 'Transcription'],
		syncSummary: 'Offline or Free sync across your laptop and lab computer',
		visual: {
			kind: 'screen',
			file: 'calendar',
			alt: 'Calendar view displaying exam dates and assignment deadlines',
		},
		workflowsHeading: ['From syllabus PDF', 'to finished semester.'],
		workflowsIntro:
			'Everything for a single term stays searchable in one place and portable afterward.',
		workflows: [
			{
				title: 'Syllabus PDFs in the next tab',
				body: 'Keep reading lists and slide decks open right beside the note where you summarize them.',
			},
			{
				title: 'Syllabus dates turned into tasks',
				body: 'Enter midterm dates, lab hand-ins, and paper drafts as dated tasks linked back to course notes.',
			},
			{
				title: 'Search across all courses',
				body: 'Look up a theorem or term in the command palette to find both the lecture note and the handout.',
			},
			{
				title: 'Local voice review',
				body: 'Transcribe recorded study groups locally into Markdown for fast exam review.',
			},
		],
		stepsHeading: ['Organize a term', 'in three steps.'],
		steps: [
			{
				title: 'Folder per course',
				body: 'Drop PDFs and weekly Markdown notes into course subfolders inside your semester workspace.',
			},
			{
				title: 'Log every deadline once',
				body: 'Add assignments in Tasks with due dates so they automatically populate the Calendar.',
			},
			{
				title: 'Review weekly in Day or Week view',
				body: 'Spot stacked deadlines ahead of midterms without switching apps.',
			},
		],
		guarantees: [
			{
				value: '100%',
				title: 'Works offline in lecture halls',
				body: 'No Wi-Fi needed to open PDFs, search notes, or check upcoming deadlines.',
			},
			{
				value: '$0',
				title: 'Free for every semester',
				body: 'Install on macOS, Windows, or Linux with zero subscription cost.',
			},
		],
		faqs: [
			{
				question: 'Can I archive a semester once finals end?',
				answer:
					'Yes. Your semester is a normal folder you can keep anywhere on your computer or external drive.',
			},
			{
				question: 'Can AI help turn a syllabus note into tasks?',
				answer:
					'Yes. Ask the AI chat to extract deadlines from a course note into Tasks. New chats start in Auto; turn on Ask to confirm each creation.',
			},
			{
				question: 'Does search read inside Markdown notes?',
				answer:
					'Yes. Full-text search indexes filenames, note contents, tasks, and projects locally.',
			},
		],
		related: ['students', 'voice-workflows', 'solo'],
	},
	'team-projects': {
		slug: 'team-projects',
		name: 'Team projects & boards',
		shortSummary: 'Connect meeting briefs, task boards, and E2EE sync.',
		title: 'Shared Team Projects & Task Boards · Noura',
		description:
			'Keep client briefs, project task boards, due dates, and end-to-end encrypted team sync in one plain-file workspace for teams up to 20 members.',
		category: 'Workflows',
		heading: ['From meeting brief', 'to shipped project.'],
		intro:
			'When project notes live in one app and task boards live in another, context gets copied twice and goes stale. Keep briefs, tasks, and boards in the same encrypted workspace folder.',
		setupNote: 'Team project setup',
		plugins: ['Projects', 'Tasks', 'Calendar', 'AI & Orbs'],
		syncSummary: 'Standard ($4/mo yearly) or Plus ($8/mo yearly), 20 members',
		visual: {
			kind: 'screen',
			file: 'tasks',
			alt: 'Team project tasks grouped by due date with task details open',
		},
		workflowsHeading: ['One workspace', 'for specs and execution.'],
		workflowsIntro:
			'Give every teammate the same files, boards, and calendar without duplicating context.',
		workflows: [
			{
				title: 'Specs linked to tasks',
				body: 'Create deliverables straight from open questions in a project brief.',
			},
			{
				title: 'Grouped tasks and boards',
				body: 'Switch between due-date lists and project boards backed by the same Markdown files.',
			},
			{
				title: 'Automated morning summaries',
				body: 'Schedule a weekday Orb to surface overdue deliverables without manual status chasing.',
			},
			{
				title: 'Encrypted across 20 members',
				body: 'Sync updates end-to-end across macOS, Windows, and Linux for teams up to 20.',
			},
		],
		stepsHeading: ['Launch a shared board', 'in minutes.'],
		steps: [
			{
				title: 'Turn on Projects, Tasks, and Calendar',
				body: 'Configure plugins once in the shared workspace manifest.',
			},
			{
				title: 'Draft the brief and link deliverables',
				body: 'Write the kickoff note and create tasks tied directly to it.',
			},
			{
				title: 'Enable encrypted sync',
				body: 'Invite teammates up to 20 members or run the MIT sync server internally.',
			},
		],
		guarantees: [
			{
				value: '20',
				title: 'Members per synced workspace',
				body: 'Included on both Standard ($4/mo yearly) and Plus ($8/mo yearly).',
			},
			{
				value: '10',
				title: 'Synced workspaces on Plus',
				body: 'Separate clients or departments with 10 GB (or 100 GB) of encrypted storage.',
			},
		],
		faqs: [
			{
				question: 'Do team members need the same operating system?',
				answer:
					'No. Teammates can mix macOS, Windows, and Linux inside the same synced workspace.',
			},
			{
				question: 'What happens if two teammates edit a file simultaneously?',
				answer:
					'Noura tracks revisions and surfaces overlapping changes for review instead of silently discarding edits.',
			},
			{
				question: 'Can we self-host instead of paying per seat?',
				answer:
					'Yes. Run our MIT-licensed sync server on your own machine with SQLite or PostgreSQL.',
			},
		],
		related: ['small-business', 'privacy', 'developers'],
	},
	'voice-workflows': {
		slug: 'voice-workflows',
		name: 'Voice & meeting notes',
		shortSummary: 'Dictate offline and transcribe calls with local models.',
		title: 'Offline Voice Dictation & Meeting Notes · Noura',
		description:
			'Dictate notes locally, capture microphone and system audio on your computer, and summarize meeting transcripts with Orbs inside your Noura folder.',
		category: 'Workflows',
		heading: ['Capture speech locally.', 'Turn calls into tasks.'],
		intro:
			'Skip intrusive meeting bots. Capture microphone and system audio with speech-to-text models running on your computer, dictate into any app, and let an Orb draft follow-up tasks.',
		setupNote: 'Voice workflow setup',
		plugins: ['Dictation', 'Transcription', 'AI & Orbs', 'Tasks'],
		syncSummary:
			'Speech models stay on device; Markdown transcripts sync optionally',
		visual: { kind: 'part', name: 'plugins' },
		workflowsHeading: ['From spoken word', 'to structured Markdown.'],
		workflowsIntro:
			'Speech capture runs inside Noura’s native kernel, keeping raw audio on your computer.',
		workflows: [
			{
				title: 'Dictate into Noura or other apps',
				body: 'Speak quick drafts into notes or paste dictated text straight into email and chat.',
			},
			{
				title: 'Record mic and system audio',
				body: 'Transcribe both sides of online calls, interviews, and lectures using local models.',
			},
			{
				title: 'Post-meeting Orb summaries',
				body: 'Trigger an Orb when transcription ends to summarize action items and log tasks.',
			},
			{
				title: 'Device-only model storage',
				body: 'Downloaded speech models and microphone choices stay in your device app data directory.',
			},
		],
		stepsHeading: ['Start transcribing', 'with zero cloud audio bots.'],
		steps: [
			{
				title: 'Turn on Dictation and Transcription',
				body: 'Enable both speech plugins in Settings > Plugins.',
			},
			{
				title: 'Download a local model',
				body: 'Choose a speech model from the catalog onto your computer.',
			},
			{
				title: 'Connect an optional post-meeting Orb',
				body: 'Extract decisions and tasks from finished transcripts into Markdown.',
			},
		],
		guarantees: [
			{
				value: '0',
				title: 'Meeting bots joining calls',
				body: 'Audio captures locally via microphone and system audio without third-party call participants.',
			},
			{
				value: 'Local',
				title: 'On-device speech engine',
				body: 'Audio recognition executes on your own machine offline.',
			},
		],
		faqs: [
			{
				question: 'Do speech models count against my sync storage?',
				answer:
					'No. Speech models and device settings stay in your local app data folder, separate from workspace sync.',
			},
			{
				question: 'Can I summarize transcripts with a local LLM?',
				answer:
					'Yes. Pair Transcription with Ollama so neither audio nor transcript text leaves your computer.',
			},
			{
				question: 'Does Dictation work outside Noura?',
				answer:
					'Yes. Noura can paste recognized speech into other desktop applications.',
			},
		],
		related: ['students', 'solo', 'local-ai'],
	},
	'local-ai': {
		slug: 'local-ai',
		name: 'Local AI & MCP',
		shortSummary: 'Ollama, OS-stored API keys, Orbs, and MCP on local files.',
		title: 'Local AI with Ollama, Orbs & MCP · Noura',
		description:
			'Run Ollama models on your device, keep API keys in your OS credential store, automate with file-based Orbs, and connect MCP agents.',
		category: 'Workflows',
		heading: ['AI on your terms.', 'Keys stay in your keychain.'],
		intro:
			'Work with Ollama locally, bring your own API key for 300+ providers, or sign in with ChatGPT Plus or Pro. Keep credentials inside your OS credential store, automate with file-defined Orbs, and expose tasks via MCP.',
		setupNote: 'AI & MCP setup',
		plugins: ['AI', 'Tasks', 'Projects'],
		syncSummary: 'Works fully offline with Ollama, or with any sync plan',
		visual: {
			kind: 'screen',
			file: 'ai',
			alt: 'AI chat in Noura reading tasks and writing updates to the workspace',
		},
		workflowsHeading: ['Built for clear', 'AI permissions.'],
		workflowsIntro:
			'Every integration makes data flow explicit so you always know which model sees what.',
		workflows: [
			{
				title: 'Fully local with Ollama',
				body: 'Point Noura at Ollama on your machine so notes and prompts never leave your hardware.',
			},
			{
				title: '300+ providers plus ChatGPT',
				body: 'Choose from 300+ providers, including OpenAI, Anthropic, Google Gemini, Mistral, DeepSeek and xAI, or Continue with ChatGPT (Plus or Pro plan). Answers can search the web and cite their sources.',
			},
			{
				title: 'File-defined Orbs',
				body: 'Start agents from Orbs Home or on a schedule, in workspace files with an explicit list of tools they may run.',
			},
			{
				title: 'Shared-core MCP server',
				body: 'Let Claude Desktop or Cursor read and edit notes and tasks through local-core.',
			},
		],
		stepsHeading: ['Connect AI', 'without handing over keys.'],
		steps: [
			{
				title: 'Select Ollama or add an API key',
				body: 'API keys store inside macOS Keychain, Windows Credential Manager, or Linux secret storage.',
			},
			{
				title: 'Review tool approvals',
				body: 'Turn on Ask to confirm every change while testing prompts, or stay in Auto and approve only the calls that ask.',
			},
			{
				title: 'Connect trusted MCP tools',
				body: 'Copy the MCP config from settings when you want external coding agents to read your folder.',
			},
		],
		guarantees: [
			{
				value: 'OS',
				title: 'System credential storage',
				body: 'Secrets never write to workspace files, SQLite tables, logs, or sync snapshots.',
			},
			{
				value: '300+',
				title: 'Providers, Ollama, and ChatGPT',
				body: 'Switch providers anytime without changing a single note or task file.',
			},
		],
		faqs: [
			{
				question: 'Does Noura see my API keys or sell AI credits?',
				answer:
					'No. Keys stay in your OS credential store and requests go directly to your chosen provider or Ollama.',
			},
			{
				question: 'Are chat logs saved in my workspace?',
				answer:
					'Yes. Chat history saves as readable Markdown files inside your folder.',
			},
			{
				question: 'Do MCP tools ask for confirmation on every edit?',
				answer:
					'No. MCP runs without per-call prompts, so connect only tools you trust.',
			},
		],
		related: ['developers', 'voice-workflows', 'privacy'],
	},
	privacy: {
		slug: 'privacy',
		name: 'Privacy & file ownership',
		shortSummary:
			'Local Markdown files, cookie-free site counts, and encrypted sync.',
		title: 'Plain-File Privacy & Zero-Knowledge Sync · Noura',
		description:
			'Plain Markdown files you own on disk, no app telemetry, cookie-free site visit counts, MIT open-source code, and optional end-to-end encrypted or self-hosted sync.',
		category: 'Ownership',
		heading: ['Plain files first.', 'Encrypted sync optional.'],
		intro:
			'Every local feature works offline without our servers. Your folder holds ordinary Markdown files, and optional sync encrypts everything before upload.',
		setupNote: 'Core architectural guarantees',
		plugins: ['Works with any plugin combination'],
		syncSummary: 'Optional E2EE hosted sync or MIT self-hosted sync-server',
		visual: { kind: 'part', name: 'file-tree' },
		workflowsHeading: ['Architecture built', 'for permanent ownership.'],
		workflowsIntro:
			'These invariants are enforced across the desktop client, plugins, MCP server, and sync protocol.',
		workflows: [
			{
				title: 'Plain files on your disk',
				body: 'Your notes, tasks, and projects stay ordinary Markdown files you can back up or edit anywhere.',
			},
			{
				title: 'No analytics or crash tracking in the app',
				body: 'The desktop app sends no analytics or telemetry. noura.app counts visits without cookies.',
			},
			{
				title: 'End-to-end encrypted sync',
				body: 'Devices encrypt files locally before upload. Hosted servers cannot read your workspace.',
			},
			{
				title: 'Open source under MIT',
				body: 'Inspect the desktop client, plugin runtime, and sync server on GitHub or run your own build.',
			},
		],
		stepsHeading: ['Verify ownership', 'on your own machine.'],
		steps: [
			{
				title: 'Inspect your workspace folder',
				body: 'Open any note, task, or project in TextEdit, Notepad, or Vim and see standard Markdown.',
			},
			{
				title: 'Keep external backups easily',
				body: 'Back up your folder with Time Machine, rsync, or Git whenever you want.',
			},
			{
				title: 'Audit or self-host sync',
				body: 'Review the sync-protocol and sync-server crates on GitHub under the MIT license.',
			},
		],
		guarantees: [
			{
				value: '0',
				title: 'Telemetry and analytics in the app',
				body: 'Zero analytics or crash reporting in the desktop app. The website counts visits without cookies.',
			},
			{
				value: 'MIT',
				title: 'App and sync server license',
				body: 'Read, audit, modify, and self-host without proprietary server locks.',
			},
		],
		faqs: [
			{
				question: 'Can Noura read my workspace if I turn on hosted sync?',
				answer:
					'No. Your devices encrypt files before upload, and decryption keys remain on your devices and invited members’ devices.',
			},
			{
				question: 'What happens if Noura shuts down hosted sync?',
				answer:
					'Your files are already on your computer in plain Markdown, and you can self-host the open-source sync server.',
			},
			{
				question: 'Where are legal terms and privacy details published?',
				answer:
					'Our Privacy policy, Terms, and Cookie policy are published in English and French right in the site footer.',
			},
		],
		related: ['small-business', 'developers', 'solo'],
	},
};

const fr: Record<SolutionSlug, SolutionDetailData> = {
	students: {
		slug: 'students',
		name: 'Étudiants',
		shortSummary: 'Notes de cours hors ligne, PDF, remises et synchro à 4.',
		title: 'Noura pour les étudiants · Noura',
		description:
			'Organisez cours, PDF de syllabus, dates d’examens et travaux d’équipe jusqu’à 4 personnes dans des dossiers Markdown hors ligne à 0\u00a0$.',
		category: 'Profils',
		heading: ['Chaque cours dans un dossier.', 'Gratuit après le diplôme.'],
		intro:
			'Le Wi-Fi du campus coupe et le budget étudiant reste serré. Noura tourne hors ligne sur macOS, Windows et Linux pour 0\u00a0$, garde vos PDF à côté de vos notes Markdown et vous laisse des fichiers durables après vos études.',
		setupNote: 'Espace étudiant type',
		plugins: ['Tâches', 'Calendrier', 'Transcription', 'IA (facultative)'],
		syncSummary:
			'Application gratuite + synchro Gratuite (1 espace, 100\u00a0Mo, jusqu’à 4 membres)',
		visual: {
			kind: 'screen',
			file: 'files',
			alt: 'Notes de cours en Markdown ouvertes dans Noura à côté des dossiers de session',
		},
		workflowsHeading: [
			'Conçu pour les cours,',
			'laboratoires et travaux d’équipe.',
		],
		workflowsIntro:
			'Activez Tâches, Calendrier et Transcription dans votre espace de session tout en gardant vos autres dossiers épurés.',
		workflows: [
			{
				title: 'Notes de cours à côté des PDF',
				body: 'Ouvrez diapositives et lectures obligatoires dans un onglet voisin de vos notes Markdown, puis cherchez dans toute la session en millisecondes.',
			},
			{
				title: 'Un calendrier pour examens et remises',
				body: 'Inscrivez les dates du plan de cours en tâches datées pour les voir avec vos blocs horaires en vue mois ou semaine.',
			},
			{
				title: 'Travaux d’équipe jusqu’à 4 étudiants',
				body: 'Partagez un dossier sur le forfait Gratuit (100\u00a0Mo, 4 membres) pour répartir les tâches et rédiger ensemble.',
			},
			{
				title: 'Transcription locale sur l’appareil',
				body: 'Exécutez des modèles vocaux locaux sur votre ordinateur pour transcrire vos séances d’étude sans envoyer d’audio vers un nuage tiers.',
			},
		],
		stepsHeading: ['Préparez votre session', 'en trois minutes.'],
		steps: [
			{
				title: 'Créer un dossier de session',
				body: 'Ajoutez un sous-dossier par cours pour vos notes Markdown, diapositives et PDF.',
			},
			{
				title: 'Activer Tâches et Calendrier',
				body: 'Allumez les deux extensions dans Paramètres > Extensions pour voir vos examens sur la grille.',
			},
			{
				title: 'Partager gratuitement en équipe',
				body: 'Invitez jusqu’à 3 coéquipiers sur la synchro Gratuite pour un projet de cours, ou restez hors ligne.',
			},
		],
		guarantees: [
			{
				value: '0\u00a0$',
				title: 'Application et synchro à 4 membres',
				body: 'L’application de bureau est gratuite. La synchro Gratuite couvre 1 espace, 100\u00a0Mo, appareils illimités et jusqu’à 4 membres.',
			},
			{
				value: '100\u00a0%',
				title: 'Fichiers Markdown à vous',
				body: 'Après la collation des grades, chaque note et PDF reste lisible dans le Finder, Git ou tout éditeur.',
			},
		],
		faqs: [
			{
				question: 'Faut-il une adresse courriel universitaire ?',
				answer:
					'Non. L’application de bureau et le forfait Gratuit sont à 0\u00a0$ pour tous sans vérification.',
			},
			{
				question:
					'Noura fonctionne-t-il en classe ou dans le métro sans Internet ?',
				answer:
					'Oui. Notes, tâches, calendrier, recherche et modèles vocaux locaux tournent hors ligne.',
			},
			{
				question: 'Et si notre travail d’équipe dépasse 100\u00a0Mo ?',
				answer:
					'Le forfait Standard (4\u00a0$ US/mois annuel) fait passer un espace à 1\u00a0Go et jusqu’à 20 membres.',
			},
		],
		related: ['course-notes', 'voice-workflows', 'solo'],
	},
	'small-business': {
		slug: 'small-business',
		name: 'Petites entreprises',
		shortSummary: 'Espaces partagés, tableaux et synchro chiffrée jusqu’à 20.',
		title: 'Noura pour les petites entreprises · Noura',
		description:
			'Réunissez comptes rendus, tableaux de projet, calendriers et synchro chiffrée jusqu’à 20 membres dès 4\u00a0$ US par mois par personne (annuel).',
		category: 'Profils',
		heading: ['Notes, tableaux et synchro', 'pour petites équipes.'],
		intro:
			'Les petites entreprises perdent des heures entre wikis, suivis de tâches et résumés d’appels épars. Réunissez dossiers clients, tableaux de projet et horaires dans un seul espace chiffré jusqu’à 20 personnes.',
		setupNote: 'Espace d’entreprise type',
		plugins: ['Projets', 'Tâches', 'Calendrier', 'IA et Orbs', 'Transcription'],
		syncSummary:
			'Standard (4\u00a0$ US/mois annuel, 1\u00a0Go, 20 membres) ou Plus (8\u00a0$ US/mois annuel, 10 espaces, jusqu’à 100\u00a0Go)',
		visual: {
			kind: 'screen',
			file: 'tasks',
			alt: 'Tâches de projet d’équipe groupées par date d’échéance dans Noura',
		},
		workflowsHeading: [
			'Remplacez la dispersion d’outils',
			'par un dossier partagé.',
		],
		workflowsIntro:
			'Transformez vos comptes rendus en tâches assignées tout en gardant vos livrables visibles pour chaque personne invitée.',
		workflows: [
			{
				title: 'Comptes rendus liés aux tableaux',
				body: 'Prenez des notes pendant les appels clients, convertissez les questions ouvertes en tâches et suivez l’avancement dans le même espace.',
			},
			{
				title: 'Partage chiffré de bout en bout',
				body: 'Chaque poste chiffre les fichiers avant l’envoi. Les serveurs stockent des données chiffrées et ne peuvent lire vos dossiers clients.',
			},
			{
				title: 'Bilans matinaux par Orbs',
				body: 'Lancez un Orb les matins de semaine pour relever les retards ou résumer les appels avec le fournisseur IA autorisé par votre entreprise.',
			},
			{
				title: 'Forfaits hébergés ou serveur MIT',
				body: 'Choisissez Standard (4\u00a0$ US/mois annuel) ou Plus (8\u00a0$ US/mois annuel pour 10 espaces et jusqu’à 100\u00a0Go), ou hébergez sync-server chez vous.',
			},
		],
		stepsHeading: [
			'Démarrez un espace d’équipe',
			'sans appel de configuration.',
		],
		steps: [
			{
				title: 'Organiser les espaces clients ou internes',
				body: 'Utilisez un espace commun sur Standard ou séparez jusqu’à 10 clients sur Plus.',
			},
			{
				title: 'Activer Projets, Tâches et Calendrier',
				body: 'Offrez à l’équipe un seul endroit pour cahiers des charges, échéances et horaires.',
			},
			{
				title: 'Inviter jusqu’à 20 membres',
				body: 'Ajoutez vos collègues avec chiffrement de bout en bout, ou hébergez le serveur MIT à l’interne.',
			},
		],
		guarantees: [
			{
				value: '4\u00a0$',
				title: 'US par personne/mois (annuel)',
				body: 'Standard offre 1\u00a0Go et 20 membres à 4\u00a0$ US/mois annuel (5\u00a0$ mensuel). Plus offre 10 espaces et 10\u00a0Go à 8\u00a0$ US/mois annuel.',
			},
			{
				value: '20',
				title: 'Membres par espace',
				body: 'Collaborez sur macOS, Windows et Linux avec chiffrement à connaissance nulle.',
			},
		],
		faqs: [
			{
				question: 'Pouvons-nous séparer les espaces par client ou service ?',
				answer:
					'Oui. Plus inclut 10 espaces synchronisés (extensible à 100\u00a0Go pour 16\u00a0$ US/mois annuel), et les espaces locaux sont illimités.',
			},
			{
				question: 'Pouvons-nous héberger la synchro sur nos propres serveurs ?',
				answer:
					'Oui. Le serveur MIT tourne sur SQLite ou PostgreSQL sur votre propre infrastructure.',
			},
			{
				question: 'Comment fonctionne la résiliation ?',
				answer:
					'Résiliez à tout moment depuis votre compte sur sync.noura.app. Remboursement intégral sous 14 jours, et fin immédiate avec remboursement au prorata au Québec.',
			},
		],
		related: ['team-projects', 'privacy', 'students'],
	},
	solo: {
		slug: 'solo',
		name: 'Autonomes et recherche',
		shortSummary: 'Archive Markdown durable avec voix et recherche locales.',
		title: 'Noura pour travailleurs autonomes et recherche · Noura',
		description:
			'Bâtissez une archive de recherche avec PDF, notes Markdown, dictée locale et recherche plein texte reconstructible sans enfermement.',
		category: 'Profils',
		heading: ['Une bibliothèque de recherche', 'lisible dans dix ans.'],
		intro:
			'Gardez articles, brouillons et horaires dans un dossier que vous sauvegardez avec Time Machine, rsync ou Git. Dictez hors ligne et interrogez vos notes en local ou via votre fournisseur IA.',
		setupNote: 'Espace autonome type',
		plugins: ['Dictée', 'Calendrier', 'IA'],
		syncSummary:
			'Hors ligne (sans compte) ou synchro Gratuite / Standard entre vos ordinateurs',
		visual: { kind: 'part', name: 'calendar-day' },
		workflowsHeading: ['Écrivez et lisez', 'sans distraction.'],
		workflowsIntro:
			'Laissez les tableaux d’équipe éteints lorsque vous travaillez seul afin de garder une interface calme.',
		workflows: [
			{
				title: 'PDF près de vos notes de synthèse',
				body: 'Ouvrez vos PDF de référence et images dans des onglets à côté de vos brouillons Markdown.',
			},
			{
				title: 'Dictée vocale hors ligne',
				body: 'Téléchargez des modèles locaux pour dicter dans Noura ou coller le texte dans vos autres logiciels.',
			},
			{
				title: 'Recherche plein texte immédiate',
				body: 'Retrouvez citations et articles en millisecondes grâce à un index SQLite local reconstructible.',
			},
			{
				title: 'Votre choix de modèle IA',
				body: 'Gardez l’inférence sur votre machine avec Ollama ou branchez votre clé pour plus de 300 fournisseurs.',
			},
		],
		stepsHeading: ['Partez de votre dossier', 'de notes existant.'],
		steps: [
			{
				title: 'Ouvrir votre dossier d’archives',
				body: 'Noura indexe notes Markdown et PDF sans les enfermer dans un coffre propriétaire.',
			},
			{
				title: 'Allumer les seuls modules utiles',
				body: 'Activez Dictée, Calendrier ou IA tout en gardant Tâches et Projets masqués.',
			},
			{
				title: 'Sauvegarder comme d’habitude',
				body: 'Continuez avec Time Machine, rsync, Git ou la synchro chiffrée Gratuite / Standard.',
			},
		],
		guarantees: [
			{
				value: '0',
				title: 'Compte requis en local',
				body: 'Installez Noura et travaillez hors ligne indéfiniment sans créer de compte.',
			},
			{
				value: '100\u00a0%',
				title: 'Markdown + YAML portables',
				body: 'Chaque note reste du Markdown standard lisible dans tout éditeur.',
			},
		],
		faqs: [
			{
				question: 'Puis-je ouvrir un dossier de notes Markdown existant ?',
				answer:
					'Oui. Ouvrez directement ce dossier comme espace Noura sans convertir vos fichiers.',
			},
			{
				question: 'Noura modifie-t-il des notes que je ne fais que consulter ?',
				answer:
					'Non. Une note inchangée reste identique octet pour octet sur votre disque.',
			},
			{
				question: 'Puis-je utiliser l’IA et la voix sans trafic infonuagique ?',
				answer:
					'Oui. Connectez Ollama dans les réglages IA et téléchargez des modèles vocaux locaux.',
			},
		],
		related: ['local-ai', 'voice-workflows', 'privacy'],
	},
	developers: {
		slug: 'developers',
		name: 'Développeurs et IA',
		shortSummary:
			'Fichiers prêts pour Git, MCP intégré et extensions Wasmtime.',
		title: 'Noura pour développeurs et bâtisseurs IA · Noura',
		description:
			'Travaillez avec du Markdown compatible Git, un serveur MCP sur le noyau Rust, des extensions Wasmtime en TypeScript ou Rust et un serveur MIT.',
		category: 'Profils',
		heading: ['Fichiers prêts pour Git.', 'MCP et Wasm intégrés.'],
		intro:
			'Modifiez spécifications et tâches dans Vim, VS Code ou des scripts pendant que Noura recharge le disque. Exposez vos notes aux agents via MCP ou créez des extensions isolées en TypeScript ou Rust.',
		setupNote: 'Espace développeur type',
		plugins: ['IA', 'Tâches', 'Projets', 'Extensions Wasm'],
		syncSummary:
			'Git, synchro Plus ou serveur MIT auto-hébergé (SQLite / PostgreSQL)',
		visual: { kind: 'part', name: 'mcp' },
		workflowsHeading: ['Fondé sur des protocoles ouverts', 'et un noyau Rust.'],
		workflowsIntro:
			'Aucune logique dupliquée : l’application, les extensions et le serveur MCP passent par les mêmes services local-core.',
		workflows: [
			{
				title: 'Éditeurs externes et Git',
				body: 'Spécifications et tâches utilisent du Markdown + YAML propre. Éditez depuis votre IDE ou terminal et révisez les conflits.',
			},
			{
				title: 'Serveur MCP intégré',
				body: 'Branchez Claude Desktop, Cursor ou vos propres agents directement à votre dossier local.',
			},
			{
				title: 'SDK d’extensions Wasmtime',
				body: 'Créez des vues isolées en TypeScript (@noura via jco) ou en Rust (plugin-sdk) avec permissions approuvées.',
			},
			{
				title: 'Serveur de synchro MIT',
				body: 'Déployez sync-server sur SQLite ou PostgreSQL et consultez le protocole complet dans le dépôt.',
			},
		],
		stepsHeading: ['Étendez et automatisez', 'en quelques minutes.'],
		steps: [
			{
				title: 'Ouvrir un dépôt ou dossier projet',
				body: 'Gardez notes d’architecture et tâches juste à côté du code source si vous le souhaitez.',
			},
			{
				title: 'Copier la configuration MCP',
				body: 'Donnez aux agents de confiance accès à vos notes et tâches locales.',
			},
			{
				title: 'Publier une extension TS ou Rust',
				body: 'Validez avec kit-host ou cargo test et chargez votre composant .wasm depuis un dossier.',
			},
		],
		guarantees: [
			{
				value: 'MIT',
				title: 'Application, SDK et serveur libres',
				body: 'L’application, workspace-format, plugin-sdk et sync-server sont publiés sous licence MIT.',
			},
			{
				value: 'Wasm',
				title: 'Modèle de capacités isolées',
				body: 'Les extensions tournent dans Wasmtime sans jamais accéder aux secrets du système.',
			},
		],
		faqs: [
			{
				question: 'Puis-je placer un espace Noura dans un dépôt Git ?',
				answer:
					'Oui. Notes, tâches, projets et .noura/workspace.yaml sont des fichiers texte conçus pour le suivi de version.',
			},
			{
				question: 'Comment tester une extension TypeScript ?',
				answer:
					'Le kit TypeScript pilote directement crates/kit-host via stdio sur le vrai service hôte.',
			},
			{
				question: 'Puis-je compiler Noura depuis les sources ?',
				answer:
					'Oui. Installez la chaîne Rust épinglée, ajoutez wasm32-wasip2, compilez les extensions et lancez cargo run -p desktop.',
			},
		],
		related: ['local-ai', 'privacy', 'team-projects'],
	},
	linux: {
		slug: 'linux',
		name: 'Utilisateurs Linux',
		shortSummary:
			'Notes Markdown, tâches et calendrier gratuits sous licence MIT en Rust.',
		title: 'Notes Markdown, tâches et calendrier libres pour Linux · Noura',
		description:
			'Lancez un espace natif en Rust sur Linux avec notes Markdown en dossiers, tâches et calendrier gratuits, licence MIT et synchro chiffrée multi-appareils.',
		category: 'Profils',
		heading: ['Né sur Linux.', 'Libre sous licence MIT et fichiers locaux.'],
		intro:
			'Linux regorge d’excellents éditeurs de texte, mais manquait d’un logiciel libre réunissant dossiers Markdown, gestionnaire de tâches et vrai calendrier synchronisés entre Linux, Mac et Windows. Noura a été conçu en Rust pour combler ce manque.',
		setupNote: 'Configuration Linux type',
		plugins: ['Tâches', 'Projets', 'Calendrier', 'IA et MCP'],
		syncSummary:
			'Synchro chiffrée Gratuite (100 Mo, appareils illimités) ou serveur MIT auto-hébergé (SQLite/PostgreSQL)',
		visual: {
			kind: 'screen',
			file: 'calendar',
			alt: 'Interface native Calendrier et Tâches de Noura appuyée sur des fichiers Markdown locaux',
		},
		workflowsHeading: [
			'Pensé à la manière Linux :',
			'binaire natif et fichiers clairs.',
		],
		workflowsIntro:
			'Sans la lourdeur d’Electron ni serveur fermé : toute la liberté de travailler avec Neovim, Helix, VS Code ou Git.',
		workflows: [
			{
				title: 'Tâches et calendrier gratuits sur Linux',
				body: 'Cessez de bricoler des scripts et des applications séparées. Activez Tâches, Projets et Calendrier dans n’importe quel dossier.',
			},
			{
				title: 'Binaire Rust vif, sans Electron',
				body: 'Compilé nativement avec Rust et egui pour garder une ouverture rapide, une recherche instantanée et une faible empreinte mémoire.',
			},
			{
				title: 'Synchronisation Linux, Mac et Windows',
				body: 'Gardez poste fixe et portable synchronisés avec notre forfait Gratuit chiffré de bout en bout, ou hébergez le serveur MIT.',
			},
			{
				title: 'Dossiers Markdown ouverts à tout éditeur',
				body: 'Éditez vos notes dans Neovim, Helix ou VS Code et versionnez avec Git. Supprimez index.sqlite : Noura le reconstruit du disque.',
			},
		],
		stepsHeading: ['Démarrer sur Linux', 'en deux minutes.'],
		steps: [
			{
				title: 'Ouvrir un dossier Markdown',
				body: 'Téléchargez la version Linux ou compilez les sources MIT et pointez Noura vers votre répertoire.',
			},
			{
				title: 'Activer Tâches, Calendrier et Projets',
				body: 'Allumez les extensions voulues dossier par dossier tout en gardant vos dossiers simples intacts.',
			},
			{
				title: 'Choisir Gratuit ou auto-hébergé',
				body: 'Synchronisez des appareils illimités gratuitement (100 Mo) ou lancez sync-server sur votre propre machine Linux.',
			},
		],
		guarantees: [
			{
				value: 'MIT',
				title: 'Client et serveur ouverts',
				body: 'Consultez, empaquetez, compilez et auto-hébergez librement l’application Rust comme le serveur de synchro.',
			},
			{
				value: 'Rust',
				title: 'Vitesse native sans Electron',
				body: 'Fonctionne hors ligne sur votre système de fichiers avec faible RAM et recherche immédiate.',
			},
		],
		faqs: [
			{
				question: 'Pourquoi Linux occupe-t-il une si grande place dans Noura ?',
				answer:
					'Noura est né d’un besoin concret sur Linux : disposer d’une application libre sous licence MIT combinant dossiers Markdown, tâches, calendrier natif et synchronisation simple.',
			},
			{
				question:
					'Puis-je auto-héberger la synchronisation sur mon serveur Linux ?',
				answer:
					'Oui. Le serveur officiel sync-server sous licence MIT fonctionne avec SQLite ou PostgreSQL et ne conserve que des données chiffrées de bout en bout.',
			},
			{
				question: 'Puis-je modifier les mêmes fichiers dans Neovim ou Vim ?',
				answer:
					'Oui. Noura surveille les modifications externes, laisse les notes inchangées identiques octet pour octet et garde des identifiants stables.',
			},
		],
		related: ['developers', 'privacy', 'local-ai'],
	},
	'course-notes': {
		slug: 'course-notes',
		name: 'Notes de cours et examens',
		shortSummary:
			'Reliez notes de cours Markdown, PDF et calendrier d’examens.',
		title: 'Notes de cours, PDF et examens hors ligne · Noura',
		description:
			'Réunissez notes de cours, PDF de syllabus, lectures et dates d’examens dans un seul dossier Markdown hors ligne que vous gardez après vos études.',
		category: 'Usages',
		heading: ['Cours, PDF et examens', 'dans un dossier de session.'],
		intro:
			'Évitez d’éparpiller vos notes entre diapositives, PDF ouverts dans le navigateur et rappels épars. Gardez votre plan de cours à côté de vos notes Markdown et chaque remise sur un seul calendrier.',
		setupNote: 'Configuration de session',
		plugins: ['Tâches', 'Calendrier', 'Transcription'],
		syncSummary:
			'Hors ligne ou synchro Gratuite entre portable et ordinateur fixe',
		visual: {
			kind: 'screen',
			file: 'calendar',
			alt: 'Calendrier Noura affichant examens et dates de remise',
		},
		workflowsHeading: ['Du plan de cours', 'à la fin de session.'],
		workflowsIntro:
			'Tout le matériel d’un trimestre reste indexé au même endroit et réutilisable ensuite.',
		workflows: [
			{
				title: 'Plans de cours dans l’onglet voisin',
				body: 'Lisez diaporamas et articles à côté de votre note de synthèse.',
			},
			{
				title: 'Dates du syllabus converties en tâches',
				body: 'Saisissez examens, laboratoires et travaux comme tâches datées reliées à vos cours.',
			},
			{
				title: 'Recherche sur toute la session',
				body: 'Trouvez théorème ou auteur via la palette dans l’ensemble de vos cours.',
			},
			{
				title: 'Révision par transcription locale',
				body: 'Transcrivez vos séances de révision sur votre poste en Markdown clair.',
			},
		],
		stepsHeading: ['Organisez une session', 'en trois étapes.'],
		steps: [
			{
				title: 'Un dossier par cours',
				body: 'Rangez PDF et notes hebdomadaires en sous-dossiers dans votre espace de session.',
			},
			{
				title: 'Inscrire chaque remise une fois',
				body: 'Ajoutez vos travaux avec échéance dans Tâches pour remplir le Calendrier.',
			},
			{
				title: 'Planifier chaque semaine',
				body: 'Repérez les semaines chargées avant les intra en vue Semaine ou Jour.',
			},
		],
		guarantees: [
			{
				value: '100\u00a0%',
				title: 'Hors ligne en amphithéâtre',
				body: 'Aucun Wi-Fi requis pour lire PDF, chercher vos notes ou vérifier vos échéances.',
			},
			{
				value: '0\u00a0$',
				title: 'Gratuit à chaque trimestre',
				body: 'Disponible sur macOS, Windows et Linux sans abonnement.',
			},
		],
		faqs: [
			{
				question: 'Puis-je archiver une session après les examens finaux ?',
				answer:
					'Oui. Votre session est un dossier standard que vous pouvez déplacer ou archiver librement.',
			},
			{
				question: 'L’IA peut-elle extraire les remises d’un plan de cours ?',
				answer:
					'Oui. Demandez au clavardage IA de créer les tâches depuis la note du cours et validez chaque ajout.',
			},
			{
				question: 'La recherche cherche-t-elle dans toutes les notes ?',
				answer:
					'Oui. L’index SQLite local couvre titres de fichiers, corps Markdown, tâches et projets.',
			},
		],
		related: ['students', 'voice-workflows', 'solo'],
	},
	'team-projects': {
		slug: 'team-projects',
		name: 'Projets d’équipe',
		shortSummary: 'Reliez cahiers des charges, tableaux et synchro chiffrée.',
		title: 'Projets d’équipe et tableaux partagés · Noura',
		description:
			'Gardez cahiers des charges, tableaux de tâches, échéances et synchronisation chiffrée dans un seul espace partagé.',
		category: 'Usages',
		heading: ['Du compte rendu', 'au projet livré.'],
		intro:
			'Quand les notes vivent dans un outil et les tableaux dans un autre, le contexte se copie deux fois et vieillit vite. Réunissez documents, tâches et tableaux dans le même dossier chiffré.',
		setupNote: 'Configuration projet d’équipe',
		plugins: ['Projets', 'Tâches', 'Calendrier', 'IA et Orbs'],
		syncSummary:
			'Standard (4\u00a0$ US/mois annuel) ou Plus (8\u00a0$ US/mois annuel), 20 membres',
		visual: {
			kind: 'screen',
			file: 'tasks',
			alt: 'Tâches d’équipe groupées par échéance avec panneau de détail ouvert',
		},
		workflowsHeading: ['Un seul espace', 'pour décider et livrer.'],
		workflowsIntro:
			'Donnez à chaque membre les mêmes fichiers, tableaux et calendriers sans recopier le contexte.',
		workflows: [
			{
				title: 'Cahiers reliés aux tâches',
				body: 'Créez des livrables directement à partir des points ouverts d’une note.',
			},
			{
				title: 'Listes groupées et tableaux',
				body: 'Passez de la liste par échéance aux tableaux de projet sur les mêmes fichiers Markdown.',
			},
			{
				title: 'Bilans matinaux automatisés',
				body: 'Programmez un Orb chaque matin de semaine pour signaler les retards.',
			},
			{
				title: 'Chiffré jusqu’à 20 membres',
				body: 'Synchronisez vos équipes sur macOS, Windows et Linux jusqu’à 20 personnes.',
			},
		],
		stepsHeading: ['Lancez un tableau partagé', 'en quelques minutes.'],
		steps: [
			{
				title: 'Activer Projets, Tâches et Calendrier',
				body: 'Réglez les extensions une fois dans le manifeste de l’espace partagé.',
			},
			{
				title: 'Rédiger le brief et créer les tâches',
				body: 'Écrivez la note de départ et attachez-y les actions à suivre.',
			},
			{
				title: 'Activer la synchro chiffrée',
				body: 'Invitez jusqu’à 20 coéquipiers ou hébergez le serveur MIT à l’interne.',
			},
		],
		guarantees: [
			{
				value: '20',
				title: 'Membres par espace synchronisé',
				body: 'Inclus avec Standard (4\u00a0$ US/mois annuel) et Plus (8\u00a0$ US/mois annuel).',
			},
			{
				value: '10',
				title: 'Espaces synchronisés sur Plus',
				body: 'Séparez clients ou services avec 10\u00a0Go (ou 100\u00a0Go) de stockage chiffré.',
			},
		],
		faqs: [
			{
				question: 'Tous les membres doivent-ils utiliser le même système ?',
				answer:
					'Non. L’équipe peut mêler macOS, Windows et Linux dans le même espace synchronisé.',
			},
			{
				question:
					'Que se passe-t-il si deux personnes modifient un fichier ensemble ?',
				answer:
					'Noura suit les révisions et vous demande de réviser les modifications qui se chevauchent sans écrasement silencieux.',
			},
			{
				question: 'Pouvons-nous auto-héberger au lieu de payer par siège ?',
				answer:
					'Oui. Déployez notre serveur libre sous licence MIT sur SQLite ou PostgreSQL.',
			},
		],
		related: ['small-business', 'privacy', 'developers'],
	},
	'voice-workflows': {
		slug: 'voice-workflows',
		name: 'Dictée et réunions locales',
		shortSummary: 'Dictez hors ligne et transcrivez avec des modèles locaux.',
		title: 'Dictée et réunions locales · Noura',
		description:
			'Dictez vos notes, captez microphone et audio système localement et résumez vos réunions avec des Orbs dans Noura.',
		category: 'Usages',
		heading: ['Captez la voix en local.', 'Convertissez en tâches.'],
		intro:
			'Évitez les robots intrusifs dans vos appels. Captez microphone et audio système avec des modèles vocaux exécutés sur votre ordinateur, dictez partout et laissez un Orb préparer les suivis.',
		setupNote: 'Configuration vocale',
		plugins: ['Dictée', 'Transcription', 'IA et Orbs', 'Tâches'],
		syncSummary:
			'Les modèles restent sur l’appareil ; les notes Markdown se synchronisent au choix',
		visual: { kind: 'part', name: 'plugins' },
		workflowsHeading: ['De la parole', 'au Markdown structuré.'],
		workflowsIntro:
			'La capture vocale tourne dans le noyau natif pour garder l’audio brut sur votre ordinateur.',
		workflows: [
			{
				title: 'Dicter dans Noura ou ailleurs',
				body: 'Dictez vos idées dans une note ou collez le texte reconnu dans vos courriels et messageries.',
			},
			{
				title: 'Enregistrer micro et audio système',
				body: 'Transcrivez les deux interlocuteurs d’un appel, d’une entrevue ou d’un cours avec des modèles locaux.',
			},
			{
				title: 'Résumés par Orb après appel',
				body: 'Déclenchez un Orb sitôt l’enregistrement terminé pour extraire décisions et tâches.',
			},
			{
				title: 'Stockage local des modèles',
				body: 'Les modèles téléchargés et choix audio restent dans les données de votre appareil.',
			},
		],
		stepsHeading: ['Transcrivez', 'sans robot externe dans vos appels.'],
		steps: [
			{
				title: 'Allumer Dictée et Transcription',
				body: 'Activez les deux extensions vocales dans Paramètres > Extensions.',
			},
			{
				title: 'Télécharger un modèle vocal',
				body: 'Choisissez un modèle dans le catalogue directement sur votre poste.',
			},
			{
				title: 'Relier un Orb optionnel',
				body: 'Extrayez automatiquement les tâches des transcriptions terminées.',
			},
		],
		guarantees: [
			{
				value: '0',
				title: 'Robot rejoignant vos appels',
				body: 'Capture locale via microphone et audio système sans participant tiers.',
			},
			{
				value: 'Local',
				title: 'Moteur vocal sur l’appareil',
				body: 'La reconnaissance tourne hors ligne sur votre propre machine.',
			},
		],
		faqs: [
			{
				question: 'Les modèles vocaux réduisent-ils mon quota de synchro ?',
				answer:
					'Non. Modèles et réglages audio restent dans le dossier local d’application de votre ordinateur.',
			},
			{
				question: 'Puis-je résumer une transcription avec un modèle local ?',
				answer:
					'Oui. Associez Transcription à Ollama afin que ni l’audio ni le texte ne sortent de votre poste.',
			},
			{
				question: 'La dictée marche-t-elle hors de Noura ?',
				answer:
					'Oui. Noura colle le texte dicté dans d’autres applications sur votre ordinateur.',
			},
		],
		related: ['students', 'solo', 'local-ai'],
	},
	'local-ai': {
		slug: 'local-ai',
		name: 'IA locale et MCP',
		shortSummary: 'Ollama, trousseau système, Orbs et serveur MCP local.',
		title: 'IA locale avec Ollama, Orbs et MCP · Noura',
		description:
			'Exécutez Ollama sur votre machine, gardez vos clés API dans le trousseau du système, automatisez par Orbs et branchez des agents MCP.',
		category: 'Usages',
		heading: ['L’IA selon vos règles.', 'Clés gardées dans votre trousseau.'],
		intro:
			'Travaillez en local avec Ollama, utilisez votre propre clé pour plus de 300 fournisseurs, ou connectez-vous avec ChatGPT Plus ou Pro. Gardez vos clés dans le trousseau du système, automatisez avec des Orbs et ouvrez vos tâches via MCP.',
		setupNote: 'Configuration IA et MCP',
		plugins: ['IA', 'Tâches', 'Projets'],
		syncSummary:
			'Fonctionne hors ligne avec Ollama ou avec tout forfait de synchro',
		visual: {
			kind: 'screen',
			file: 'ai',
			alt: 'Clavardage IA dans Noura lisant les tâches et mettant à jour le dossier',
		},
		workflowsHeading: ['Des permissions IA', 'transparentes.'],
		workflowsIntro:
			'Chaque intégration explicite ce qui reste sur votre ordinateur et ce qui part vers votre fournisseur.',
		workflows: [
			{
				title: '100\u00a0% local avec Ollama',
				body: 'Branchez Ollama sur votre machine afin que notes et requêtes ne quittent jamais votre poste.',
			},
			{
				title: 'Plus de 300 fournisseurs et ChatGPT',
				body: 'Choisissez parmi plus de 300 fournisseurs, dont OpenAI, Anthropic, Google Gemini, Mistral, DeepSeek et xAI, ou Continuer avec ChatGPT (forfait Plus ou Pro). Les réponses peuvent chercher sur le web et citer leurs sources.',
			},
			{
				title: 'Orbs décrits en fichiers',
				body: 'Lancez des agents depuis l’accueil des Orbs ou selon un horaire, dans des fichiers de l’espace avec une liste exacte des outils autorisés.',
			},
			{
				title: 'Serveur MCP sur noyau partagé',
				body: 'Laissez Claude Desktop ou Cursor lire et éditer notes et tâches via local-core.',
			},
		],
		stepsHeading: ['Branchez l’IA', 'en protégeant vos clés.'],
		steps: [
			{
				title: 'Choisir Ollama ou ajouter une clé API',
				body: 'Les clés sont rangées dans le trousseau macOS, Windows ou Linux.',
			},
			{
				title: 'Régler les approbations',
				body: 'Activez Ask pour confirmer chaque changement pendant vos essais, ou restez en mode Auto et n’approuvez que les appels qui le demandent.',
			},
			{
				title: 'Connecter des outils MCP fiables',
				body: 'Copiez la configuration MCP depuis les paramètres pour vos assistants de code.',
			},
		],
		guarantees: [
			{
				value: 'OS',
				title: 'Trousseau du système',
				body: 'Aucun secret n’est jamais écrit dans vos fichiers, SQLite, journaux ou instantanés.',
			},
			{
				value: '300+',
				title: 'Fournisseurs, Ollama et ChatGPT',
				body: 'Changez de fournisseur à tout moment sans modifier une seule note.',
			},
		],
		faqs: [
			{
				question: 'Noura voit-il mes clés API ou revend-il des crédits IA ?',
				answer:
					'Non. Les clés restent dans le trousseau de votre système et vos requêtes vont directement vers le fournisseur choisi ou Ollama.',
			},
			{
				question: 'Les échanges IA sont-ils conservés dans l’espace ?',
				answer:
					'Oui. L’historique des conversations s’enregistre en fichiers Markdown lisibles dans votre dossier.',
			},
			{
				question: 'Les outils MCP demandent-ils confirmation à chaque action ?',
				answer:
					'Non. MCP exécute les appels sans invite : ne connectez que des outils de confiance.',
			},
		],
		related: ['developers', 'voice-workflows', 'privacy'],
	},
	privacy: {
		slug: 'privacy',
		name: 'Propriété et confidentialité',
		shortSummary:
			'Fichiers Markdown locaux, comptage sans témoins et synchro chiffrée.',
		title: 'Propriété et confidentialité · Noura',
		description:
			'Des fichiers Markdown ordinaires à vous, aucune télémétrie dans l’application, un comptage des visites du site sans témoins et une synchronisation chiffrée de bout en bout sous licence MIT.',
		category: 'Confiance',
		heading: ['Des fichiers simples en premier.', 'Synchro chiffrée au choix.'],
		intro:
			'Toutes les fonctions locales tournent hors ligne sans nos serveurs. Votre dossier contient de simples fichiers Markdown, et la synchro optionnelle chiffre chaque envoi.',
		setupNote: 'Garanties d’architecture',
		plugins: ['Valable avec toutes les extensions'],
		syncSummary:
			'Synchro hébergée E2EE facultative ou serveur MIT auto-hébergé',
		visual: { kind: 'part', name: 'file-tree' },
		workflowsHeading: ['Une architecture pensée', 'pour votre souveraineté.'],
		workflowsIntro:
			'Ces principes s’appliquent à l’application de bureau, aux extensions, au serveur MCP et au protocole de synchronisation.',
		workflows: [
			{
				title: 'Fichiers simples sur votre disque',
				body: 'Vos notes, tâches et projets restent des fichiers Markdown ordinaires lisibles et sauvegardables partout.',
			},
			{
				title: 'Aucune analytique ni suivi de plantage dans l’application',
				body: 'L’application de bureau n’envoie aucune télémétrie. Le site noura.app compte les visites sans témoins.',
			},
			{
				title: 'Synchronisation chiffrée de bout en bout',
				body: 'Vos appareils chiffrent chaque fichier avant l’envoi. Nos serveurs ne peuvent lire votre espace.',
			},
			{
				title: 'Code ouvert sous licence MIT',
				body: 'Inspectez l’application, l’environnement d’extensions et le serveur de synchronisation sur GitHub.',
			},
		],
		stepsHeading: ['Vérifiez la propriété', 'directement sur votre poste.'],
		steps: [
			{
				title: 'Ouvrir votre dossier de travail',
				body: 'Consultez n’importe quelle note, tâche ou projet dans TextEdit, Bloc-notes ou Vim.',
			},
			{
				title: 'Sauvegarder avec vos propres outils',
				body: 'Copiez votre dossier avec Time Machine, rsync ou Git à votre rythme.',
			},
			{
				title: 'Auditer ou auto-héberger la synchro',
				body: 'Lisez les crates sync-protocol et sync-server sur GitHub sous licence MIT.',
			},
		],
		guarantees: [
			{
				value: '0',
				title: 'Pistage ou analytique dans l’application',
				body: 'Zéro analytique et zéro rapport de plantage dans l’application de bureau. Le site compte les visites sans témoins.',
			},
			{
				value: 'MIT',
				title: 'Licence de l’app et du serveur',
				body: 'Lisez, auditez, modifiez et auto-hébergez sans dépendance propriétaire.',
			},
		],
		faqs: [
			{
				question:
					'Noura peut-il lire mon espace si j’active la synchro hébergée ?',
				answer:
					'Non. Vos appareils chiffrent les fichiers avant l’envoi et les clés restent sur vos appareils et ceux de vos membres.',
			},
			{
				question: 'Qu’arrive-t-il si le service hébergé s’arrête un jour ?',
				answer:
					'Vos fichiers sont déjà sur votre ordinateur en Markdown ordinaire, et vous pouvez auto-héberger le serveur libre.',
			},
			{
				question:
					'Où consulter vos politiques juridiques et de confidentialité ?',
				answer:
					'Nos politiques de confidentialité, conditions générales et politique sur les témoins sont publiées en français et en anglais dans le pied de page.',
			},
		],
		related: ['small-business', 'developers', 'solo'],
	},
};

export const solutionPages: Record<
	SolutionSlug,
	Record<Locale, SolutionDetailData>
> = Object.fromEntries(
	solutionSlugs.map((slug) => [slug, { en: en[slug], fr: fr[slug] }]),
) as Record<SolutionSlug, Record<Locale, SolutionDetailData>>;
